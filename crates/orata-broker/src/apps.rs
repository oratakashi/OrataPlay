//! Tabel proses aplikasi dan mesin statusnya. Semuanya milik satu thread: thread
//! lain hanya mengirim [`Event`] ke sana.
//!
//! `Starting` → `Running` setelah handshake → hilang dari tabel saat proses mati.
//! `Stopping` menandai proses yang kita matikan, supaya tidak dihitung crash.

use std::collections::HashMap;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::SyncSender;
use std::thread;
use std::time::{Duration, Instant};

use orata_ipc::{
    ActivityState, AppRequest, BrokerEvent, Input, IpcError, Message, OpenMode, Peer, Request,
};
use orata_sandbox::{Child, DataRoot, Profile, spawn};
use orata_window::{Frame, Window, clipboard};

use crate::files;
use crate::log::Log;

const HANDSHAKE: Duration = Duration::from_secs(10);
/// Waktu untuk keluar sendiri setelah sambungannya tertutup.
const EXIT_GRACE: Duration = Duration::from_secs(5);
/// Panjang nama component terbesar yang disimpan. Nilainya dari aplikasi.
const COMPONENT_LIMIT: usize = 512;
const CRASH_LIMIT: usize = 3;
const CRASH_WINDOW: Duration = Duration::from_secs(60);

/// Yang terjadi pada satu proses, dikirim thread pengawasnya.
pub(crate) enum AppEvent {
    Connected(Peer),
    Message(Message),
    /// Pengguna menutup window-nya.
    WindowClosed,
    /// Mouse, keyboard, atau fokus di window-nya.
    Input(Input),
    /// Kode keluar, atau `None` kalau tidak bisa dibaca.
    Exited(Option<u32>),
}

pub(crate) enum Event {
    Command {
        args: Vec<String>,
        reply: SyncSender<Result<(), String>>,
    },
    App {
        package: String,
        generation: u64,
        event: AppEvent,
    },
}

enum State {
    Starting,
    Running(Peer),
    Stopping,
}

struct App {
    /// Kejadian dari proses lama dengan package sama diabaikan.
    generation: u64,
    child: Arc<Child>,
    state: State,
    /// Activity terakhir yang dilaporkan aplikasi, beserta state-nya.
    activity: Option<(String, ActivityState)>,
    window: Option<Window>,
    /// Jenis pesan tak dikenal yang sudah dicatat.
    reported: Vec<&'static str>,
}

/// Semua proses aplikasi yang sedang ada.
pub struct Apps {
    root: DataRoot,
    log: Log,
    events: SyncSender<Event>,
    table: HashMap<String, App>,
    crashes: Crashes,
    generation: u64,
}

impl Apps {
    pub(crate) fn new(root: DataRoot, log: Log, events: SyncSender<Event>) -> Self {
        Self {
            root,
            log,
            events,
            table: HashMap::new(),
            crashes: Crashes::default(),
            generation: 0,
        }
    }

    pub(crate) fn log(&self) -> &Log {
        &self.log
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.table.is_empty()
    }

    /// Menjalankan `exe` di sandbox milik `package`. Tidak berbuat apa-apa kalau
    /// sudah jalan. `exe` harus terbaca aplikasinya, jadi ada di `code` atau `image`.
    pub fn start(&mut self, package: &str, exe: &Path) -> Result<(), String> {
        match self.table.get(package).map(|app| &app.state) {
            Some(State::Stopping) => return Err("aplikasi sedang berhenti".into()),
            Some(_) => return Ok(()),
            None => {}
        }
        if self.crashes.blocked(package, Instant::now()) {
            return Err("terlalu sering crash, coba lagi nanti".into());
        }
        self.generation += 1;
        let child = self
            .launch(package, exe)
            .map_err(|error| error.to_string())?;
        self.log.write(
            "app_start",
            &[("package", package), ("pid", &child.id().to_string())],
        );
        self.table.insert(
            package.to_owned(),
            App {
                generation: self.generation,
                child,
                state: State::Starting,
                activity: None,
                window: None,
                reported: Vec::new(),
            },
        );
        Ok(())
    }

    fn launch(&self, package: &str, exe: &Path) -> io::Result<Arc<Child>> {
        let profile = Profile::create(package)?;
        self.root.app(&profile)?;
        let (from_app, app_output) = io::pipe()?;
        let (app_input, to_app) = io::pipe()?;
        let input = (app_input.as_raw_handle() as usize).to_string();
        let output = (app_output.as_raw_handle() as usize).to_string();
        let handles = vec![app_input.into(), app_output.into()];
        let child = Arc::new(spawn(&profile, exe, &["--ipc", &input, &output], handles)?);

        let (events, watched, package) = (self.events.clone(), child.clone(), package.to_owned());
        let generation = self.generation;
        thread::spawn(move || {
            let send = |event| {
                let package = package.clone();
                let _ = events.send(Event::App {
                    package,
                    generation,
                    event,
                });
            };
            match Peer::accept(from_app, to_app, HANDSHAKE) {
                Ok((peer, messages)) => {
                    send(AppEvent::Connected(peer));
                    for message in messages {
                        let closed = matches!(message, Message::Closed(_));
                        send(AppEvent::Message(message));
                        if closed {
                            break;
                        }
                    }
                }
                Err(_) => {
                    let _ = watched.kill();
                }
            }
            let mut code = watched.wait(EXIT_GRACE);
            if matches!(code, Ok(None)) {
                let _ = watched.kill();
                code = watched.wait(EXIT_GRACE);
            }
            send(AppEvent::Exited(code.ok().flatten()));
        });
        Ok(child)
    }

    /// Mematikan proses. Hilang dari tabel setelah benar-benar mati.
    pub fn stop(&mut self, package: &str) -> Result<(), String> {
        let app = self.table.get_mut(package).ok_or("aplikasi tidak jalan")?;
        app.state = State::Stopping;
        app.child.kill().map_err(|error| error.to_string())
    }

    /// Mengirim pesan ke aplikasi. `from` harus dari broker, bukan dari pesan.
    pub fn send(&mut self, from: &str, to: &str, data: Vec<u8>) -> Result<(), String> {
        let Some(App {
            state: State::Running(peer),
            ..
        }) = self.table.get(to)
        else {
            return Err("aplikasi tujuan tidak siap".into());
        };
        let event = BrokerEvent::Message {
            from: from.to_owned(),
            data,
        };
        match peer.event(&event) {
            Ok(()) => Ok(()),
            // Penerima tidak dimatikan: pengirim lain bisa membanjirinya.
            Err(IpcError::Busy) => Err("aplikasi tujuan sibuk".into()),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Membuka file milik `package` dan menduplikasi handle-nya ke prosesnya.
    fn open(&self, package: &str, path: &str, mode: OpenMode) -> Result<u64, String> {
        let app = self.table.get(package).ok_or("aplikasi tidak jalan")?;
        let (file, access) = files::open(&self.root, package, path, mode)?;
        app.child
            .give(&file, access)
            .map_err(|error| error.to_string())
    }

    /// Membuat window `package` dan memberi prosesnya handle frame-nya.
    fn window(&mut self, package: &str, width: u32, height: u32) -> Result<u64, String> {
        let events = self.events.clone();
        let app = self.table.get_mut(package).ok_or("aplikasi tidak jalan")?;
        let failed = |error: io::Error| error.to_string();
        let frame = Frame::create(width, height).map_err(failed)?;
        let handle = app.child.give_section(frame.section()).map_err(failed)?;
        let (closed, generation) = (package.to_owned(), app.generation);
        // Sesudah ukurannya berubah, aplikasi meminta lagi: window-nya sama, framenya baru.
        if let Some(window) = app.window.as_mut() {
            window.resize(frame);
            return Ok(handle);
        }
        // `try_send`: thread ini bisa sedang ditunggu thread broker.
        // shortcut: antrean penuh membuang kejadiannya, termasuk lepas tombol mouse.
        let send = move |event| {
            let _ = events.try_send(Event::App {
                package: closed.clone(),
                generation,
                event,
            });
        };
        let (close, input) = (send.clone(), send);
        let window = Window::open(
            package,
            frame,
            move || close(AppEvent::WindowClosed),
            move |event| input(AppEvent::Input(event)),
        )
        .map_err(failed)?;
        app.window = Some(window);
        Ok(handle)
    }

    /// Perintah yang hanya mengubah window milik `package`.
    fn with_window(&mut self, package: &str, act: impl FnOnce(&Window)) -> Result<(), String> {
        let app = self.table.get(package).ok_or("aplikasi tidak jalan")?;
        act(app.window.as_ref().ok_or("window belum ada")?);
        Ok(())
    }

    fn present(&mut self, package: &str) -> Result<(), String> {
        let app = self.table.get(package).ok_or("aplikasi tidak jalan")?;
        app.window.as_ref().ok_or("window belum ada")?.present();
        self.report(package, "window_present");
        Ok(())
    }

    /// Clipboard Windows, hanya selama window `package` fokus. Diperiksa di sini, karena
    /// aplikasi tidak dipercaya.
    fn clipboard_read(&mut self, package: &str) -> Result<(u32, Option<String>), String> {
        let app = self.table.get(package).ok_or("aplikasi tidak jalan")?;
        if !app.window.as_ref().is_some_and(Window::focused) {
            self.report(package, "clipboard_denied");
            return Err("window aplikasi tidak fokus".into());
        }
        self.report(package, "clipboard_read");
        clipboard::read().map_err(|error| error.to_string())
    }

    fn clipboard_write(&mut self, package: &str, text: Option<&str>) -> Result<u32, String> {
        self.report(package, "clipboard_write");
        clipboard::write(text).map_err(|error| error.to_string())
    }

    /// Mencatat state activity. Log hanya sekali per state per proses, seperti [`Apps::report`].
    fn activity(
        &mut self,
        package: &str,
        component: String,
        state: ActivityState,
    ) -> Result<(), String> {
        if component.len() > COMPONENT_LIMIT {
            return Err("nama component terlalu panjang".into());
        }
        let app = self.table.get_mut(package).ok_or("aplikasi tidak jalan")?;
        app.activity = Some((component, state));
        self.report(
            package,
            match state {
                ActivityState::Resumed => "activity_resumed",
                ActivityState::Paused => "activity_paused",
                ActivityState::Stopped => "activity_stopped",
                ActivityState::Destroyed => "activity_destroyed",
            },
        );
        Ok(())
    }

    pub(crate) fn handle(&mut self, package: &str, generation: u64, event: AppEvent) {
        let Some(app) = self
            .table
            .get_mut(package)
            .filter(|app| app.generation == generation)
        else {
            return;
        };
        match event {
            AppEvent::Connected(peer) => {
                if matches!(app.state, State::Starting) {
                    app.state = State::Running(peer);
                }
            }
            AppEvent::Message(Message::Request(request)) => self.request(package, request),
            // shortcut: menutup window mematikan prosesnya. Nanti menjadi `finish` activity.
            AppEvent::WindowClosed => {
                let _ = self.stop(package);
            }
            AppEvent::Message(Message::Event(_)) => self.report(package, "app_event_unknown"),
            AppEvent::Message(Message::Closed(reason)) => {
                self.log.write(
                    "app_disconnect",
                    &[("package", package), ("reason", &reason.to_string())],
                );
            }
            AppEvent::Input(input) => {
                // Aplikasi yang tidak membaca kehilangan kejadiannya.
                if let State::Running(peer) = &app.state {
                    let _ = peer.event(&BrokerEvent::Input(input));
                }
            }
            AppEvent::Exited(code) => {
                let stopped = matches!(app.state, State::Stopping);
                let activity = app
                    .activity
                    .take()
                    .map_or(String::new(), |(component, state)| {
                        format!("{component} {state:?}")
                    });
                self.table.remove(package);
                let code_text = code.map_or("?".to_owned(), |code| code.to_string());
                let event = if stopped || code == Some(0) {
                    "app_exit"
                } else {
                    self.crashes.record(package, Instant::now());
                    "app_crash"
                };
                self.log.write(
                    event,
                    &[
                        ("package", package),
                        ("code", &code_text),
                        ("activity", &activity),
                    ],
                );
            }
        }
    }

    /// Dicatat sekali per proses, supaya aplikasi yang membanjiri tidak bisa
    /// membuang riwayat log lewat rotasi.
    fn report(&mut self, package: &str, event: &'static str) {
        if let Some(app) = self.table.get_mut(package)
            && !app.reported.contains(&event)
        {
            app.reported.push(event);
            self.log.write(event, &[("package", package)]);
        }
    }

    fn request(&mut self, from: &str, request: Request) {
        let result = match request.body::<AppRequest>() {
            Ok(AppRequest::Send { to, data }) => match self.send(from, &to, data) {
                Ok(()) => request.reply(&()),
                Err(reason) => request.reject(&reason),
            },
            Ok(AppRequest::Open { path, mode }) => match self.open(from, &path, mode) {
                Ok(handle) => request.reply(&handle),
                Err(reason) => request.reject(&reason),
            },
            Ok(AppRequest::Activity { component, state }) => {
                match self.activity(from, component, state) {
                    Ok(()) => request.reply(&()),
                    Err(reason) => request.reject(&reason),
                }
            }
            Ok(AppRequest::Window { width, height }) => match self.window(from, width, height) {
                Ok(handle) => request.reply(&handle),
                Err(reason) => request.reject(&reason),
            },
            Ok(AppRequest::TextInput { ime, x, y, height }) => {
                match self.with_window(from, |window| window.set_text_input(ime, x, y, height)) {
                    Ok(()) => request.reply(&()),
                    Err(reason) => request.reject(&reason),
                }
            }
            Ok(AppRequest::SoftKeyboard { show }) => {
                match self.with_window(from, |window| window.set_soft_keyboard(show)) {
                    Ok(()) => request.reply(&()),
                    Err(reason) => request.reject(&reason),
                }
            }
            Ok(AppRequest::Cursor { kind }) => match self.with_window(from, |w| w.set_cursor(kind))
            {
                Ok(()) => request.reply(&()),
                Err(reason) => request.reject(&reason),
            },
            Ok(AppRequest::Present) => match self.present(from) {
                Ok(()) => request.reply(&()),
                Err(reason) => request.reject(&reason),
            },
            Ok(AppRequest::ClipboardRead) => match self.clipboard_read(from) {
                Ok(clip) => request.reply(&clip),
                Err(reason) => request.reject(&reason),
            },
            Ok(AppRequest::ClipboardWrite { text }) => {
                match self.clipboard_write(from, text.as_deref()) {
                    Ok(sequence) => request.reply(&sequence),
                    Err(reason) => request.reject(&reason),
                }
            }
            Err(_) => {
                self.report(from, "app_request_unknown");
                request.reject("permintaan tidak dikenal")
            }
        };
        // Aplikasi yang tidak membaca balasannya diputus.
        if matches!(result, Err(IpcError::Busy)) {
            let _ = self.stop(from);
        }
    }
}

/// Waktu crash terakhir tiap package, untuk membatasi start ulang.
#[derive(Default)]
struct Crashes(HashMap<String, Vec<Instant>>);

impl Crashes {
    fn record(&mut self, package: &str, now: Instant) {
        let times = self.0.entry(package.to_owned()).or_default();
        times.retain(|&time| now.duration_since(time) < CRASH_WINDOW);
        times.push(now);
    }

    fn blocked(&self, package: &str, now: Instant) -> bool {
        self.0.get(package).is_some_and(|times| {
            let recent = times
                .iter()
                .filter(|&&time| now.duration_since(time) < CRASH_WINDOW);
            recent.count() >= CRASH_LIMIT
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_limit_expires() {
        let mut crashes = Crashes::default();
        let start = Instant::now();
        for second in 0..CRASH_LIMIT as u64 {
            assert!(!crashes.blocked("a.b", start));
            crashes.record("a.b", start + Duration::from_secs(second));
        }
        assert!(crashes.blocked("a.b", start + Duration::from_secs(3)));
        assert!(!crashes.blocked("c.d", start + Duration::from_secs(3)));
        assert!(!crashes.blocked("a.b", start + CRASH_WINDOW));
    }
}
