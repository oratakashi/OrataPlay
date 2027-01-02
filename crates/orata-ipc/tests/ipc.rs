use std::io::{PipeReader, PipeWriter, Read, Write, pipe};
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use orata_ipc::{
    IpcError, Kind, MAX_FRAME, MAX_PENDING, Message, Peer, Request, VERSION, decode, read_frame,
};

const LONG: Duration = Duration::from_secs(10);
const SHORT: Duration = Duration::from_millis(100);

type End = (Peer, Receiver<Message>);

fn pair() -> (End, End) {
    let (broker_in, app_out) = pipe().unwrap();
    let (app_in, broker_out) = pipe().unwrap();
    let broker = thread::spawn(move || Peer::accept(broker_in, broker_out, LONG));
    let app = Peer::connect(app_in, app_out, LONG).unwrap();
    (app, broker.join().unwrap().unwrap())
}

fn request(messages: &Receiver<Message>) -> Request {
    match messages.recv_timeout(LONG).unwrap() {
        Message::Request(request) => request,
        _ => panic!("bukan permintaan"),
    }
}

fn closed(messages: &Receiver<Message>) -> IpcError {
    match messages.recv_timeout(LONG).unwrap() {
        Message::Closed(reason) => reason,
        _ => panic!("sambungan belum ditutup"),
    }
}

fn frame(version: u16, kind: Kind, id: u32, body: &[u8]) -> Vec<u8> {
    let mut frame = (7 + body.len() as u32).to_le_bytes().to_vec();
    frame.extend(version.to_le_bytes());
    frame.push(kind as u8);
    frame.extend(id.to_le_bytes());
    frame.extend(body);
    frame
}

/// Broker yang diajak bicara dengan byte mentah, setelah membaca `first`.
fn raw_broker(first: &[u8]) -> (Result<End, IpcError>, PipeWriter, PipeReader) {
    let (broker_in, mut out) = pipe().unwrap();
    let (input, broker_out) = pipe().unwrap();
    out.write_all(first).unwrap();
    (Peer::accept(broker_in, broker_out, LONG), out, input)
}

#[test]
fn requests_replies_and_events_round_trip() {
    let ((app, app_messages), (broker, broker_messages)) = pair();
    let call = app.call(&("buka", 7u32)).unwrap();
    let incoming = request(&broker_messages);
    assert_eq!(
        incoming.body::<(String, u32)>().unwrap(),
        ("buka".into(), 7)
    );
    incoming.reply(&"ok").unwrap();
    assert_eq!(call.wait::<String>(LONG).unwrap(), "ok");

    let call = app.call(&1u8).unwrap();
    request(&broker_messages)
        .reject("android.os.IFoo.bar belum ada")
        .unwrap();
    assert!(
        matches!(call.wait::<u8>(LONG), Err(IpcError::Rejected(reason)) if reason.contains("IFoo"))
    );

    let call = app.call(&1u8).unwrap();
    drop(request(&broker_messages));
    assert!(matches!(call.wait::<u8>(LONG), Err(IpcError::Rejected(_))));

    broker.event(&99u16).unwrap();
    match app_messages.recv_timeout(LONG).unwrap() {
        Message::Event(body) => assert_eq!(decode::<u16>(&body).unwrap(), 99),
        _ => panic!("bukan event"),
    }
}

#[test]
fn timeout_and_dropped_call_cancel_the_request() {
    let ((app, _app_messages), (_broker, broker_messages)) = pair();
    for give_up in [true, false] {
        let call = app.call(&0u8).unwrap();
        let incoming = request(&broker_messages);
        assert!(!incoming.is_cancelled());
        if give_up {
            assert!(matches!(call.wait::<u8>(SHORT), Err(IpcError::Timeout)));
        } else {
            drop(call);
        }
        let limit = Instant::now() + LONG;
        while !incoming.is_cancelled() {
            assert!(Instant::now() < limit, "pembatalan tidak sampai");
            thread::yield_now();
        }
        incoming.reply(&1u8).unwrap();
    }
}

#[test]
fn pending_requests_are_limited() {
    let ((app, _app_messages), (_broker, broker_messages)) = pair();
    let calls: Vec<_> = (0..MAX_PENDING).map(|n| app.call(&n).unwrap()).collect();
    let held: Vec<_> = (0..MAX_PENDING)
        .map(|_| request(&broker_messages))
        .collect();
    let extra = app.request::<_, u8>(&0u8, LONG);
    assert!(matches!(extra, Err(IpcError::Rejected(reason)) if reason.contains("tertunda")));

    for incoming in held {
        incoming.reply(&0u8).unwrap();
    }
    for call in calls {
        call.wait::<u8>(LONG).unwrap();
    }
    let call = app.call(&0u8).unwrap();
    request(&broker_messages).reply(&5u8).unwrap();
    assert_eq!(call.wait::<u8>(LONG).unwrap(), 5);
}

#[test]
fn closing_one_side_ends_the_other() {
    let ((app, app_messages), (broker, broker_messages)) = pair();
    let call = app.call(&0u8).unwrap();
    let _unanswered = request(&broker_messages);
    drop(broker);
    assert!(matches!(closed(&app_messages), IpcError::Closed));
    assert!(matches!(call.wait::<u8>(LONG), Err(IpcError::Closed)));
    assert!(matches!(app.call(&0u8), Err(IpcError::Closed)));
}

#[test]
fn another_version_is_reported_by_both_sides() {
    let (broker, _out, mut input) = raw_broker(&frame(VERSION + 1, Kind::Hello, 0, &[]));
    assert!(matches!(broker, Err(IpcError::Version(theirs)) if theirs == VERSION + 1));
    let welcome = read_frame(&mut input).unwrap();
    assert_eq!(welcome.kind, Kind::Welcome);

    let (app_in, mut broker_out) = pipe().unwrap();
    let (mut broker_in, app_out) = pipe().unwrap();
    broker_out
        .write_all(&frame(VERSION - 1, Kind::Welcome, 0, &[]))
        .unwrap();
    let app = Peer::connect(app_in, app_out, LONG);
    assert!(matches!(app, Err(IpcError::Version(theirs)) if theirs == VERSION - 1));
    let mut hello = Vec::new();
    broker_in.read_to_end(&mut hello).unwrap();
    assert_eq!(hello, frame(VERSION, Kind::Hello, 0, &[]));
}

#[test]
fn messages_before_the_handshake_are_refused() {
    let (broker, ..) = raw_broker(&frame(VERSION, Kind::Request, 1, &[0]));
    assert!(matches!(broker, Err(IpcError::Malformed(_))));

    let (broker_in, _app_out) = pipe().unwrap();
    let (_app_in, broker_out) = pipe().unwrap();
    let silent = Peer::accept(broker_in, broker_out, SHORT);
    assert!(matches!(silent, Err(IpcError::Timeout)));
}

#[test]
fn oversized_frames_are_refused_before_allocation() {
    // Hanya field panjang yang ada: kalau sempat membaca lebih jauh, hasilnya Closed.
    let result = read_frame(&mut &u32::MAX.to_le_bytes()[..]);
    assert!(matches!(result, Err(IpcError::TooLarge(_))));

    let mut hello = frame(VERSION, Kind::Hello, 0, &[]);
    hello.extend((MAX_FRAME as u32 + 1).to_le_bytes());
    let (broker, _out, _input) = raw_broker(&hello);
    let (_broker, messages) = broker.unwrap();
    assert!(matches!(closed(&messages), IpcError::TooLarge(_)));

    let ((app, _app_messages), (_broker, broker_messages)) = pair();
    assert!(matches!(
        app.event(&vec![0u8; MAX_FRAME]),
        Err(IpcError::TooLarge(_))
    ));
    let call = app.call(&0u8).unwrap();
    let too_big = request(&broker_messages).reply(&vec![0u8; MAX_FRAME]);
    assert!(matches!(too_big, Err(IpcError::TooLarge(_))));
    assert!(matches!(call.wait::<u8>(LONG), Err(IpcError::Rejected(_))));
}

#[test]
fn a_peer_that_stops_reading_never_blocks_the_sender() {
    let mut hello = frame(VERSION, Kind::Hello, 0, &[]);
    hello.extend(frame(VERSION, Kind::Event, 0, &[]));
    let (broker, _out, _input) = raw_broker(&hello);
    let (broker, _messages) = broker.unwrap();
    let body = vec![0u8; 64 * 1024];
    let busy = (0..10_000).any(|_| matches!(broker.event(&body), Err(IpcError::Busy)));
    assert!(busy);
}

#[test]
fn trailing_bytes_and_broken_frames_are_errors() {
    assert!(matches!(decode::<u8>(&[1, 2]), Err(IpcError::Malformed(_))));
    assert!(matches!(decode::<String>(&[200]), Err(IpcError::Codec(_))));
    assert!(matches!(
        read_frame(&mut &[1, 0, 0, 0, 0][..]),
        Err(IpcError::Malformed(_))
    ));
    let truncated = frame(VERSION, Kind::Event, 0, &[1, 2, 3]);
    let result = read_frame(&mut &truncated[..truncated.len() - 1]);
    assert!(matches!(result, Err(IpcError::Closed)));
}
