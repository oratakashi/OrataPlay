//! Satu instance per user lewat named pipe. Satu sambungan membawa satu perintah:
//! frame `Request` berisi argumen, dibalas `Reply` atau `Error`.

use std::io::{self, Read, Write};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use orata_ipc::{IpcError, Kind, decode, encode, encode_frame, read_frame};
use orata_sandbox::{PipeServer, connect_pipe};

use crate::apps::Event;

/// Batas menunggu instance lain, baik untuk tersambung maupun membalas.
const TIMEOUT: Duration = Duration::from_secs(30);
const ERROR_PIPE_BUSY: i32 = 231;

pub(crate) enum Instance {
    Primary(PipeServer),
    Forwarded(Result<(), String>),
}

/// Menjadi instance utama, atau meneruskan `args` ke yang sudah ada.
pub(crate) fn claim(name: &str, args: &[String]) -> io::Result<Instance> {
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        match connect_pipe(name) {
            Ok(pipe) => match exchange(pipe, args) {
                Ok(result) => return Ok(Instance::Forwarded(result)),
                // Instance utama keluar sebelum membalas, jadi coba lagi.
                Err(IpcError::Closed) => {}
                Err(error) => return Err(io::Error::other(error)),
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match PipeServer::new(name, true) {
                    Ok(server) => return Ok(Instance::Primary(server)),
                    // Proses lain baru saja mendahului.
                    Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {}
                    Err(error) => return Err(error),
                }
            }
            Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY) => {}
            Err(error) => return Err(error),
        }
        thread::sleep(Duration::from_millis(20));
    }
    Err(io::ErrorKind::TimedOut.into())
}

fn exchange(
    mut pipe: impl Read + Write + Send + 'static,
    args: &[String],
) -> Result<Result<(), String>, IpcError> {
    let frame = encode_frame(Kind::Request, 0, &encode(args)?)?;
    let (sender, answer) = sync_channel(1);
    // Thread terpisah, karena baca pada pipe sinkron tidak punya batas waktu.
    thread::spawn(move || {
        let answer = pipe
            .write_all(&frame)
            .map_err(|_| IpcError::Closed)
            .and_then(|()| read_frame(&mut pipe));
        let _ = sender.send(answer);
    });
    let frame = answer
        .recv_timeout(TIMEOUT)
        .map_err(|_| IpcError::Timeout)??;
    match frame.kind {
        Kind::Reply => Ok(Ok(())),
        Kind::Error => Ok(Err(decode(&frame.body)?)),
        _ => Err(IpcError::Malformed("balasan bukan Reply atau Error")),
    }
}

/// Menerima perintah di thread sendiri sampai proses berakhir.
pub(crate) fn serve(name: String, first: PipeServer, events: SyncSender<Event>) {
    thread::spawn(move || {
        let mut server = Some(first);
        loop {
            let Some(current) = server.take() else {
                thread::sleep(Duration::from_millis(100));
                server = PipeServer::new(&name, false).ok();
                continue;
            };
            let client = current.accept();
            // Instance berikutnya dibuat setelah yang ini terpakai, supaya klien
            // tidak tersambung ke instance yang belum ditunggu.
            server = PipeServer::new(&name, false).ok();
            if let Ok(client) = client {
                let events = events.clone();
                thread::spawn(move || answer(client, &events));
            }
        }
    });
}

fn answer(mut pipe: impl Read + Write, events: &SyncSender<Event>) {
    let args = read_frame(&mut pipe).and_then(|frame| match frame.kind {
        Kind::Request => decode::<Vec<String>>(&frame.body),
        _ => Err(IpcError::Malformed("bukan perintah")),
    });
    let result = match args {
        Ok(args) => {
            let (reply, result) = sync_channel(1);
            if events.send(Event::Command { args, reply }).is_err() {
                return;
            }
            // Broker keluar tanpa menjalankannya: tutup, supaya klien mencoba lagi.
            let Ok(result) = result.recv() else { return };
            result
        }
        Err(error) => Err(error.to_string()),
    };
    let frame = match result {
        Ok(()) => encode_frame(Kind::Reply, 0, &[]),
        Err(reason) => encode(&reason).and_then(|body| encode_frame(Kind::Error, 0, &body)),
    };
    if let Ok(frame) = frame {
        let _ = pipe.write_all(&frame);
    }
}
