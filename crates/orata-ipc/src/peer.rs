//! Satu ujung sambungan: handshake, permintaan, balasan, event, dan pembatalan.
//!
//! Setiap ujung punya thread pembaca dan penulis, supaya batas waktu tetap
//! berlaku walau lawan berhenti membaca.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde::{Serialize, de::DeserializeOwned};

use crate::{IpcError, Kind, MAX_PENDING, decode, encode, encode_frame, read_frame};

/// Yang diterima dari lawan.
pub enum Message {
    Request(Request),
    /// Satu arah, dibaca dengan [`decode`].
    Event(Vec<u8>),
    /// Pesan terakhir: kenapa sambungan berakhir.
    Closed(IpcError),
}

/// Tipe dan isi balasan yang ditunggu [`Call`].
type Answer = (Kind, Vec<u8>);

struct Shared {
    /// `None` setelah sambungan ditutup. Penulis berhenti kalau pengirim ini dibuang.
    out: Mutex<Option<SyncSender<Vec<u8>>>>,
    /// Permintaan kita yang menunggu balasan. `None` setelah pembaca berhenti.
    calls: Mutex<Option<HashMap<u32, SyncSender<Answer>>>>,
    /// Permintaan lawan yang belum dibalas, beserta tanda batalnya.
    serving: Mutex<HashMap<u32, Arc<AtomicBool>>>,
}

impl Shared {
    /// Tidak pernah memblokir, supaya satu lawan yang macet tidak menahan broker.
    fn send(&self, kind: Kind, id: u32, body: &[u8]) -> Result<(), IpcError> {
        let frame = encode_frame(kind, id, body)?;
        match lock(&self.out)
            .as_ref()
            .ok_or(IpcError::Closed)?
            .try_send(frame)
        {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(IpcError::Busy),
            Err(TrySendError::Disconnected(_)) => Err(IpcError::Closed),
        }
    }

    fn refuse(&self, id: u32, reason: &str) {
        if let Ok(body) = encode(reason) {
            // Kalau antrean penuh, lawan memang tidak membaca.
            let _ = self.send(Kind::Error, id, &body);
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Handle {
    shared: Arc<Shared>,
    next: AtomicU32,
}

impl Drop for Handle {
    fn drop(&mut self) {
        lock(&self.shared.out).take();
    }
}

/// Sisi kirim sebuah sambungan. Boleh disalin ke thread lain; sambungan ditutup
/// setelah salinan terakhir dibuang.
#[derive(Clone)]
pub struct Peer(Arc<Handle>);

impl Peer {
    /// Sisi aplikasi: mengirim `Hello` lalu menunggu `Welcome`.
    pub fn connect(
        input: impl Read + Send + 'static,
        output: impl Write + Send + 'static,
        timeout: Duration,
    ) -> Result<(Peer, Receiver<Message>), IpcError> {
        open(input, output, timeout, Kind::Welcome)
    }

    /// Sisi broker: menunggu `Hello` lalu membalas `Welcome`.
    pub fn accept(
        input: impl Read + Send + 'static,
        output: impl Write + Send + 'static,
        timeout: Duration,
    ) -> Result<(Peer, Receiver<Message>), IpcError> {
        open(input, output, timeout, Kind::Hello)
    }

    /// Mengirim permintaan tanpa menunggu.
    pub fn call<T: Serialize + ?Sized>(&self, value: &T) -> Result<Call, IpcError> {
        let body = encode(value)?;
        let shared = self.0.shared.clone();
        let id = self.0.next.fetch_add(1, Ordering::Relaxed);
        let (sender, reply) = sync_channel(1);
        lock(&shared.calls)
            .as_mut()
            .ok_or(IpcError::Closed)?
            .insert(id, sender);
        if let Err(error) = shared.send(Kind::Request, id, &body) {
            if let Some(calls) = lock(&shared.calls).as_mut() {
                calls.remove(&id);
            }
            return Err(error);
        }
        Ok(Call { shared, id, reply })
    }

    /// [`Peer::call`] lalu [`Call::wait`].
    pub fn request<T: Serialize + ?Sized, R: DeserializeOwned>(
        &self,
        value: &T,
        timeout: Duration,
    ) -> Result<R, IpcError> {
        self.call(value)?.wait(timeout)
    }

    /// Pesan satu arah.
    pub fn event<T: Serialize + ?Sized>(&self, value: &T) -> Result<(), IpcError> {
        self.0.shared.send(Kind::Event, 0, &encode(value)?)
    }
}

/// Permintaan kita yang belum dibalas. Membuangnya membatalkan permintaan itu.
pub struct Call {
    shared: Arc<Shared>,
    id: u32,
    reply: Receiver<Answer>,
}

impl Call {
    /// Menunggu balasan. Batas waktu yang habis membatalkan permintaan.
    pub fn wait<R: DeserializeOwned>(self, timeout: Duration) -> Result<R, IpcError> {
        match self.reply.recv_timeout(timeout) {
            Ok((Kind::Reply, body)) => decode(&body),
            Ok((_, body)) => Err(IpcError::Rejected(decode(&body)?)),
            Err(RecvTimeoutError::Timeout) => Err(IpcError::Timeout),
            Err(RecvTimeoutError::Disconnected) => Err(IpcError::Closed),
        }
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        let unanswered = lock(&self.shared.calls)
            .as_mut()
            .is_some_and(|calls| calls.remove(&self.id).is_some());
        if unanswered {
            let _ = self.shared.send(Kind::Cancel, self.id, &[]);
        }
    }
}

/// Permintaan dari lawan. Dibuang tanpa dibalas berarti ditolak.
pub struct Request {
    shared: Arc<Shared>,
    id: u32,
    body: Vec<u8>,
    cancelled: Arc<AtomicBool>,
    answered: bool,
}

impl Request {
    pub fn body<T: DeserializeOwned>(&self) -> Result<T, IpcError> {
        decode(&self.body)
    }

    /// Lawan sudah tidak menunggu, jadi pekerjaannya boleh dihentikan.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub fn reply<T: Serialize + ?Sized>(mut self, value: &T) -> Result<(), IpcError> {
        let body = encode(value)?;
        self.answer(Kind::Reply, &body)
    }

    pub fn reject(mut self, reason: &str) -> Result<(), IpcError> {
        let body = encode(reason)?;
        self.answer(Kind::Error, &body)
    }

    fn answer(&mut self, kind: Kind, body: &[u8]) -> Result<(), IpcError> {
        // Slot dilepas sebelum mengirim, karena lawan bisa langsung meminta lagi.
        lock(&self.shared.serving).remove(&self.id);
        if !self.is_cancelled() {
            self.shared.send(kind, self.id, body)?;
        }
        self.answered = true;
        Ok(())
    }
}

impl Drop for Request {
    fn drop(&mut self) {
        if !self.answered {
            lock(&self.shared.serving).remove(&self.id);
            if !self.is_cancelled() {
                self.shared
                    .refuse(self.id, "permintaan ditutup tanpa balasan");
            }
        }
    }
}

fn open(
    mut input: impl Read + Send + 'static,
    mut output: impl Write + Send + 'static,
    timeout: Duration,
    expected: Kind,
) -> Result<(Peer, Receiver<Message>), IpcError> {
    let (out, queued) = sync_channel::<Vec<u8>>(2 * MAX_PENDING);
    thread::spawn(move || {
        for frame in queued {
            if output
                .write_all(&frame)
                .and_then(|()| output.flush())
                .is_err()
            {
                break;
            }
        }
    });
    let shared = Arc::new(Shared {
        out: Mutex::new(Some(out)),
        calls: Mutex::new(Some(HashMap::new())),
        serving: Mutex::default(),
    });
    let peer = Peer(Arc::new(Handle {
        shared: shared.clone(),
        next: AtomicU32::new(0),
    }));
    if expected == Kind::Welcome {
        shared.send(Kind::Hello, 0, &[])?;
    }

    let (greeted, greeting) = sync_channel(1);
    let (sender, messages) = sync_channel(MAX_PENDING);
    // shortcut: kedua thread baru selesai setelah transport ditutup. Transport di
    // orata-sandbox harus menutup pipe untuk memutus lawan yang diam.
    thread::spawn(move || {
        let first = read_frame(&mut input).and_then(|frame| {
            if frame.kind == expected {
                Ok(())
            } else {
                Err(IpcError::Malformed("pesan sebelum handshake"))
            }
        });
        // Versi yang beda tetap dibalas, supaya lawan tahu versi kita.
        if expected == Kind::Hello && matches!(first, Ok(()) | Err(IpcError::Version(_))) {
            let _ = shared.send(Kind::Welcome, 0, &[]);
        }
        let ok = first.is_ok();
        if greeted.send(first).is_ok() && ok {
            read_loop(&shared, input, &sender);
        }
    });
    greeting
        .recv_timeout(timeout)
        .map_err(|_| IpcError::Timeout)??;
    Ok((peer, messages))
}

/// shortcut: kalau penerima pesan tidak dibaca dan penuh, balasan juga tertahan.
/// Pisahkan antrean event kalau ada ujung yang butuh keduanya sekaligus.
fn read_loop(shared: &Arc<Shared>, mut input: impl Read, sender: &SyncSender<Message>) {
    let reason = loop {
        let frame = match read_frame(&mut input) {
            Ok(frame) => frame,
            Err(error) => break error,
        };
        match frame.kind {
            Kind::Request => {
                let cancelled = Arc::new(AtomicBool::new(false));
                let mut serving = lock(&shared.serving);
                if serving.len() >= MAX_PENDING {
                    drop(serving);
                    shared.refuse(frame.id, "terlalu banyak permintaan tertunda");
                    continue;
                }
                if serving.insert(frame.id, cancelled.clone()).is_some() {
                    break IpcError::Malformed("ID permintaan dipakai dua kali");
                }
                drop(serving);
                // Kalau penerima sudah dibuang, Drop milik Request menolaknya.
                let _ = sender.send(Message::Request(Request {
                    shared: shared.clone(),
                    id: frame.id,
                    body: frame.body,
                    cancelled,
                    answered: false,
                }));
            }
            Kind::Event => {
                let _ = sender.send(Message::Event(frame.body));
            }
            Kind::Reply | Kind::Error => {
                let call = lock(&shared.calls)
                    .as_mut()
                    .and_then(|calls| calls.remove(&frame.id));
                if let Some(call) = call {
                    let _ = call.send((frame.kind, frame.body));
                }
            }
            Kind::Cancel => {
                if let Some(cancelled) = lock(&shared.serving).get(&frame.id) {
                    cancelled.store(true, Ordering::Relaxed);
                }
            }
            Kind::Hello | Kind::Welcome => break IpcError::Malformed("handshake diulang"),
        }
    };
    lock(&shared.calls).take();
    lock(&shared.out).take();
    // Ditutup sebelum `send`, yang bisa menunggu, supaya lawan langsung terputus.
    drop(input);
    let _ = sender.send(Message::Closed(reason));
}
