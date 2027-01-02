//! Proses aplikasi, dijalankan broker di AppContainer dengan `--ipc <masuk> <keluar>`.
//!
//! Semua path diturunkan dari letak exe: `apps\<paket>\code` berisi exe dan `base.apk`,
//! `apps\<paket>\data` bisa ditulis, dan `image\` berisi system image.

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let status = match start(&args) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("orata-runtime: {error}");
            1
        }
    };
    std::process::exit(status);
}

#[cfg(windows)]
fn start(args: &[String]) -> Result<i32, String> {
    use std::io::{PipeReader, PipeWriter};
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use std::time::Duration;

    use orata_ipc::{AppRequest, BrokerEvent, Message, Peer};
    use orata_sandbox::{from_arg, from_value};
    use orata_vm::ClipboardCall;
    use orata_window::Frame;
    use windows_sys::Win32::System::Console::{STD_ERROR_HANDLE, SetStdHandle};

    const TIMEOUT: Duration = Duration::from_secs(10);
    const FAILED: &str = "folder aplikasi tidak dikenal";

    let [flag, input, output] = args else {
        return Err("pemakaian: orata-runtime --ipc <masuk> <keluar>".into());
    };
    if flag != "--ipc" {
        return Err("argumen pertama harus --ipc".into());
    }
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let code = exe.parent().ok_or(FAILED)?;
    let app = code.parent().ok_or(FAILED)?;
    let root = app.parent().and_then(Path::parent).ok_or(FAILED)?;
    let data = app.join("data");

    // Proses ini tidak punya console, jadi kesalahan disimpan di folder datanya.
    let log = std::fs::File::create(data.join("runtime.log")).map_err(|error| error.to_string())?;
    // SAFETY: `log` hidup sampai proses keluar, karena tidak pernah dibuang.
    unsafe { SetStdHandle(STD_ERROR_HANDLE, log.as_raw_handle()) };
    std::mem::forget(log);

    // SAFETY: nilai dari broker, diwariskan ke proses ini dan dibuka sekali.
    let input = unsafe { from_arg(input) }.map_err(|error| error.to_string())?;
    // SAFETY: sama seperti di atas.
    let output = unsafe { from_arg(output) }.map_err(|error| error.to_string())?;
    let (peer, messages) =
        Peer::connect(PipeReader::from(input), PipeWriter::from(output), TIMEOUT)
            .map_err(|error| error.to_string())?;
    // Thread ini juga mengosongkan antrean, supaya balasan tidak tertahan.
    let (inputs, input_events) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for message in messages {
            // shortcut: pesan dari aplikasi lain belum dipakai.
            if let Message::Event(body) = message
                && let Ok(BrokerEvent::Input(input)) = orata_ipc::decode(&body)
            {
                let _ = inputs.send(input);
            }
        }
    });

    let peer = std::sync::Arc::new(peer);
    let host = peer.clone();
    let clipboard = move |call| {
        match call {
            ClipboardCall::Read => host.request(&AppRequest::ClipboardRead, TIMEOUT),
            ClipboardCall::Write(text) => host
                .request(&AppRequest::ClipboardWrite { text }, TIMEOUT)
                .map(|sequence| (sequence, None)),
        }
        .map_err(text)
    };
    let image = root.join("image");
    let window = peer.clone();
    let pointer = peer.clone();
    let mut frame: Option<Frame> = None;
    let present = move |width: u32, height: u32, pixels: &[u8]| {
        // Ukuran baru berarti section baru dari broker.
        let frame = match &mut frame {
            Some(frame) if frame.size() == (width, height) => frame,
            stale => {
                let request = AppRequest::Window { width, height };
                let handle: u64 = window.request(&request, TIMEOUT).map_err(text)?;
                // SAFETY: broker menduplikasi handle ini khusus untuk proses ini.
                let section = unsafe { from_value(handle) }.map_err(text)?;
                stale.insert(Frame::open(section, width, height).map_err(text)?)
            }
        };
        if !frame.write(pixels) {
            return Err("ukuran frame berubah".to_string());
        }
        window
            .request::<_, ()>(&AppRequest::Present, TIMEOUT)
            .map_err(text)
    };
    let options = orata_vm::Options {
        present: Some(Box::new(present)),
        input: Some(input_events),
        heap: orata_vm::HeapConfig::default().limit,
        trace: false,
        gc_stress: false,
        boot: vec![image.join("boot")],
        data: Some(data),
        system: Some(image),
        apk: Some(code.join("base.apk")),
        host: Some(Box::new(move |request| {
            if let Err(error) = pointer.request::<_, ()>(&request, TIMEOUT) {
                eprintln!("orata-runtime: permintaan window: {error}");
            }
        })),
        clipboard: Some(Box::new(clipboard)),
        activity: Some(Box::new(move |component, state| {
            let request = AppRequest::Activity {
                component: component.to_owned(),
                state,
            };
            if let Err(error) = peer.request::<_, ()>(&request, TIMEOUT) {
                eprintln!("orata-runtime: lapor activity: {error}");
            }
        })),
    };
    orata_vm::run(None, "orata.AppMain", options)
}

#[cfg(windows)]
fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(not(windows))]
fn main() {}
