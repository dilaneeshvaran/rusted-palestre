use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use palestre::net::frame::{read_frame, write_frame, CLIENT_PAYLOAD_MAX, SERVER_PAYLOAD_MAX};
use palestre::net::messages::*;
use palestre::net::{serve_connection, SESSIONS_MAX};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

struct Peer {
    stream: TcpStream,
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl Peer {
    fn new() -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let stream = TcpStream::connect(listener.local_addr()?)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        let (server, _) = listener.accept()?;
        server.set_read_timeout(Some(Duration::from_secs(5)))?;
        let worker = thread::spawn(move || serve_connection(server));
        Ok(Self {
            stream,
            worker: Some(worker),
        })
    }

    fn send(&mut self, kind: u8, payload: &[u8]) {
        write_frame(&mut self.stream, kind, payload, CLIENT_PAYLOAD_MAX).unwrap();
    }

    fn json(&mut self, kind: u8, message: Value) {
        self.send(kind, &serde_json::to_vec(&message).unwrap());
    }

    fn receive_raw(&mut self, expected: u8) -> Vec<u8> {
        let mut payload = Vec::new();
        assert_eq!(
            read_frame(&mut self.stream, &mut payload, SERVER_PAYLOAD_MAX).unwrap(),
            Some(expected)
        );
        payload
    }

    fn receive(&mut self, expected: u8) -> Value {
        serde_json::from_slice(&self.receive_raw(expected)).unwrap()
    }

    fn open(&mut self) {
        self.json(
            OPEN,
            json!({"proto": 1, "client": "socket-tests", "spec_version": "future"}),
        );
        assert_eq!(
            self.receive(READY),
            json!({"proto": 1, "spec": "PBC1", "spec_version": "1.8.0", "sessions_max": SESSIONS_MAX})
        );
    }

    fn submit(&mut self, code: &[u8]) -> String {
        let bytes = pbc(code);
        self.send(SUBMIT, &bytes);
        let session = self.receive(SESSION);
        assert_eq!(
            session["pbc_sha256"],
            format!("{:x}", Sha256::digest(&bytes))
        );
        assert_eq!(session["code_len"], code.len());
        let id = session["session"].as_str().unwrap();
        assert!(valid_session(id));
        assert_eq!(session["pbc_sha256"].as_str().unwrap().len(), 64);
        id.to_owned()
    }

    fn exec(&mut self, session: &str, memory: Vec<i64>, budget: u64) {
        self.json(
            EXEC,
            json!({"session": session, "mem": memory, "budget": budget}),
        );
    }

    fn error(&mut self, code: &str, closes: bool) {
        let error = self.receive(ERROR);
        assert_eq!(error["code"], code);
        assert!(!error["message"].as_str().unwrap().is_empty());
        if closes {
            self.closed();
        }
    }

    fn closed(&mut self) {
        let mut byte = [0];
        match self.stream.read(&mut byte) {
            Ok(0) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
                ) => {}
            other => panic!("expected closed connection, got {other:?}"),
        }
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn pbc(code: &[u8]) -> Vec<u8> {
    let mut bytes = b"PBC1\x01\x00\x00\x00".to_vec();
    bytes.extend_from_slice(&(code.len() as u32).to_be_bytes());
    bytes.extend_from_slice(code);
    bytes
}

#[test]
fn halt_can_be_executed_repeatedly_with_new_memory_and_exact_results() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let session = peer.submit(&[0]);
    for budget in [1, 1000, 65535] {
        let mut memory = vec![i64::MIN; 256];
        memory[255] = i64::MAX;
        peer.exec(&session, memory.clone(), budget);
        let first = peer.receive_raw(RESULT);
        assert_eq!(
            serde_json::from_slice::<Value>(&first).unwrap(),
            json!({"mem": memory, "gas_used": 0, "fault": null, "act": null, "trace": []})
        );
        peer.exec(&session, memory, budget);
        assert_eq!(peer.receive_raw(RESULT), first);
    }
    Ok(())
}

#[test]
fn sessions_are_retained_but_execution_memory_is_not() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let session = peer.submit(&[0x02, 0, 42, 0x02, 0, 0, 0x31, 0]);
    for initial in [0, 9] {
        peer.exec(&session, vec![initial; 256], 1000);
        let result = peer.receive(RESULT);
        assert_eq!(result["mem"][0], 42);
        assert_eq!(result["mem"][1], initial);
        assert_eq!(result["fault"], Value::Null);
    }
    Ok(())
}

#[test]
fn unknown_session_keeps_connection_open_and_existing_session_usable() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let session = peer.submit(&[0]);
    peer.exec("missing-session", vec![0; 256], 1000);
    peer.error("no_such_session", false);
    peer.exec(&session, vec![0; 256], 1000);
    peer.receive(RESULT);
    Ok(())
}

#[test]
fn session_limit_keeps_all_existing_sessions_and_connection_open() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let mut sessions = Vec::new();
    for _ in 0..SESSIONS_MAX {
        sessions.push(peer.submit(&[0]));
    }
    peer.send(SUBMIT, &pbc(&[0]));
    peer.error("too_many_sessions", false);
    for session in sessions {
        peer.exec(&session, vec![0; 256], 1);
        peer.receive(RESULT);
    }
    Ok(())
}

#[test]
fn two_connections_have_independent_greetings_sessions_and_limits() -> io::Result<()> {
    let mut first = Peer::new()?;
    let mut second = Peer::new()?;
    first.open();
    let foreign = first.submit(&[0]);
    second.open();
    let local = second.submit(&[0]);
    assert_ne!(foreign, local);
    second.exec(&foreign, vec![0; 256], 1000);
    second.error("no_such_session", false);
    second.exec(&local, vec![0; 256], 1000);
    second.receive(RESULT);
    for _ in 1..SESSIONS_MAX {
        first.submit(&[0]);
    }
    second.submit(&[0]);
    drop(first);
    second.exec(&local, vec![0; 256], 1000);
    second.receive(RESULT);
    Ok(())
}

#[test]
fn bad_proto_bad_program_bad_memory_and_bad_budget_close_connections() -> io::Result<()> {
    for proto in [json!(0), json!(2), json!(-1), json!(1.5)] {
        let mut peer = Peer::new()?;
        peer.json(OPEN, json!({"proto": proto}));
        peer.error("bad_proto", true);
    }
    let mut peer = Peer::new()?;
    peer.open();
    peer.send(SUBMIT, b"not a pbc file");
    peer.error("bad_program", true);
    for size in [0, 255, 257] {
        let mut peer = Peer::new()?;
        peer.open();
        let session = peer.submit(&[0]);
        peer.exec(&session, vec![0; size], 1);
        peer.error("bad_memory", true);
    }
    for budget in [json!(0), json!(65536), json!(-1), json!(1.5)] {
        let mut peer = Peer::new()?;
        peer.open();
        let session = peer.submit(&[0]);
        peer.json(
            EXEC,
            json!({"session": session, "mem": vec![0; 256], "budget": budget}),
        );
        peer.error("bad_budget", true);
    }
    Ok(())
}

#[test]
fn invalid_sessions_are_bad_frames() -> io::Result<()> {
    for session in [
        "".to_owned(),
        "x".repeat(65),
        "space here".to_owned(),
        "é".to_owned(),
        "1/2".to_owned(),
    ] {
        let mut peer = Peer::new()?;
        peer.open();
        peer.exec(&session, vec![0; 256], 1000);
        peer.error("bad_frame", true);
    }
    Ok(())
}

#[test]
fn malformed_json_fields_and_types_close_connections() -> io::Result<()> {
    for (kind, payload) in [
        (OPEN, b"{".as_slice()),
        (OPEN, b"{}"),
        (OPEN, b"{\"proto\":\"1\"}"),
        (OPEN, b"{\"proto\":1} garbage"),
    ] {
        let mut peer = Peer::new()?;
        peer.send(kind, payload);
        peer.error("bad_frame", true);
    }
    for payload in [
        json!({"session": 1, "mem": vec![0; 256], "budget": 1}),
        json!({"session": "s", "mem": [1, "x"], "budget": 1}),
        json!({"session": "s", "mem": vec![0; 256]}),
    ] {
        let mut peer = Peer::new()?;
        peer.open();
        peer.json(EXEC, payload);
        peer.error("bad_frame", true);
    }
    Ok(())
}

#[test]
fn forbidden_messages_in_greeting_and_idle_close_connections() -> io::Result<()> {
    for kind in [SUBMIT, EXEC, SENSED, ACTED, DREW, READY, RESULT, ERROR] {
        let mut peer = Peer::new()?;
        peer.send(kind, if kind == SUBMIT { &[0] } else { b"{}" });
        peer.error("unexpected_message", true);
    }
    for kind in [
        OPEN, READY, SENSE, SENSED, ACT, ACTED, RAND, DREW, RESULT, ERROR,
    ] {
        let mut peer = Peer::new()?;
        peer.open();
        peer.send(kind, b"{}");
        peer.error("unexpected_message", true);
    }
    Ok(())
}

#[test]
fn oversized_unknown_and_truncated_frames_are_bad_frames() -> io::Result<()> {
    for header in [[OPEN, 0, 1, 128, 4], [0x10, 0, 0, 0, 0], [0x1E, 0, 0, 0, 0]] {
        let mut peer = Peer::new()?;
        peer.stream.write_all(&header)?;
        peer.error("bad_frame", true);
    }
    for bytes in [vec![OPEN, 0, 0], vec![OPEN, 0, 0, 0, 2, b'{']] {
        let mut peer = Peer::new()?;
        peer.stream.write_all(&bytes)?;
        peer.stream.shutdown(Shutdown::Write)?;
        peer.error("bad_frame", true);
    }
    Ok(())
}

#[test]
fn callbacks_follow_the_vm_order_and_replay_the_same_result_bytes() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let session = peer.submit(&[0x60, 2, 0xF0, 0x02, 0, 0, 0x61, 0, 0xF0, 0x70, 0xF0, 0]);
    let mut previous = None;
    for _ in 0..2 {
        peer.exec(&session, vec![0; 256], 1000);
        assert_eq!(peer.receive(SENSE), json!({"k": 2}));
        peer.json(SENSED, json!({"value": 7}));
        assert_eq!(peer.receive(ACT), json!({"kind": "MOVE", "arg": 0}));
        peer.json(ACTED, json!({"ok": false}));
        assert_eq!(peer.receive(RAND), json!({}));
        peer.json(DREW, json!({"value": i64::MIN}));
        let result = peer.receive_raw(RESULT);
        let message: Value = serde_json::from_slice(&result)?;
        assert_eq!(message["trace"], json!([7, 0, i64::MIN]));
        assert_eq!(
            message["act"],
            json!({"kind": "MOVE", "arg": 0, "ok": false})
        );
        if let Some(previous) = &previous {
            assert_eq!(&result, previous);
        }
        previous = Some(result);
    }
    Ok(())
}

#[test]
fn each_callback_accepts_only_its_exact_reply() -> io::Result<()> {
    for (code, callback, reply) in [
        (vec![0x60, 2, 0], SENSE, SENSED),
        (vec![0x02, 0, 0, 0x61, 0, 0], ACT, ACTED),
        (vec![0x70, 0], RAND, DREW),
    ] {
        for wrong in [OPEN, SUBMIT, EXEC, SENSED, ACTED, DREW, RESULT] {
            if wrong == reply {
                continue;
            }
            let mut peer = Peer::new()?;
            peer.open();
            let session = peer.submit(&code);
            peer.exec(&session, vec![0; 256], 1000);
            peer.receive(callback);
            peer.send(wrong, b"{}");
            peer.error("unexpected_message", true);
        }
    }
    Ok(())
}

#[test]
fn invalid_callback_replies_close_without_result() -> io::Result<()> {
    for reply in [
        json!({}),
        json!({"fault": "BadHeader"}),
        json!({"fault": "Unknown"}),
        json!({"value": 1, "fault": "BadSensor"}),
        json!({"value": 1, "fault": null}),
        json!({"value": 1.5}),
        json!({"value": "7"}),
    ] {
        let mut peer = Peer::new()?;
        peer.open();
        let session = peer.submit(&[0x60, 2, 0]);
        peer.exec(&session, vec![0; 256], 1000);
        peer.receive(SENSE);
        peer.json(SENSED, reply);
        peer.error("bad_frame", true);
    }
    for (code, callback, reply, body) in [
        (vec![0x70, 0], RAND, DREW, json!({"value": null})),
        (vec![0x02, 0, 0, 0x61, 0, 0], ACT, ACTED, json!({"ok": 1})),
    ] {
        let mut peer = Peer::new()?;
        peer.open();
        let session = peer.submit(&code);
        peer.exec(&session, vec![0; 256], 1000);
        peer.receive(callback);
        peer.json(reply, body);
        peer.error("bad_frame", true);
    }
    Ok(())
}

#[test]
fn callback_fault_is_a_result_and_restores_memory_while_retaining_trace() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let session = peer.submit(&[0x02, 0, 9, 0x02, 0, 0, 0x31, 0x02, 0, 7, 0xF0, 0x60, 2, 0]);
    peer.exec(&session, vec![3; 256], 1000);
    peer.receive(SENSE);
    peer.json(SENSED, json!({"fault": "BadSensor"}));
    let result = peer.receive(RESULT);
    assert_eq!(result["fault"], "BadSensor");
    assert_eq!(result["mem"], json!(vec![3; 256]));
    assert_eq!(result["trace"], json!([7]));
    peer.exec(&session, vec![0; 256], 1);
    assert_eq!(peer.receive(RESULT)["fault"], "OutOfGas");
    Ok(())
}

#[test]
fn disconnect_during_callback_never_sends_result() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let session = peer.submit(&[0x70, 0]);
    peer.exec(&session, vec![0; 256], 1000);
    peer.receive(RAND);
    peer.stream.shutdown(Shutdown::Write)?;
    peer.closed();
    Ok(())
}

#[test]
fn binary_submit_during_a_callback_is_an_unexpected_message() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let session = peer.submit(&[0x70, 0]);
    peer.exec(&session, vec![0; 256], 1000);
    peer.receive(RAND);
    peer.send(SUBMIT, &pbc(&[0]));
    peer.error("unexpected_message", true);
    Ok(())
}

#[test]
fn callback_accepts_a_maximum_length_frame_and_escaped_field_names() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let session = peer.submit(&[0x70, 0xF0, 0]);
    peer.exec(&session, vec![0; 256], 1000);
    peer.receive(RAND);
    let mut payload = br#"{"\u0076alue":-9223372036854775808}"#.to_vec();
    payload.resize(CLIENT_PAYLOAD_MAX, b' ');
    peer.send(DREW, &payload);
    assert_eq!(peer.receive(RESULT)["trace"], json!([i64::MIN]));
    Ok(())
}

#[test]
fn callbacks_are_refused_before_sending_when_the_budget_is_insufficient() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let session = peer.submit(&[0x70, 0xF0, 0]);
    peer.exec(&session, vec![0; 256], 4);
    let result = peer.receive(RESULT);
    assert_eq!(result["fault"], "OutOfGas");
    assert_eq!(result["gas_used"], 0);
    peer.exec(&session, vec![0; 256], 5);
    peer.receive(RAND);
    peer.json(DREW, json!({"value": 42}));
    let result = peer.receive(RESULT);
    assert_eq!(result["fault"], "OutOfGas");
    assert_eq!(result["trace"], json!([]));
    assert_eq!(result["gas_used"], 5);
    Ok(())
}

#[test]
fn large_trace_result_uses_the_server_frame_limit_and_survives_a_fault() -> io::Result<()> {
    let mut peer = Peer::new()?;
    peer.open();
    let code = [0x43, 0x01, 0, 0, 0xF0, 0x40, 0xFF, 0xF8];
    let mut bytes = b"PBC1\x01\x00\x00\x01".to_vec();
    bytes.extend_from_slice(&i64::MIN.to_be_bytes());
    bytes.extend_from_slice(&(code.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&code);
    peer.send(SUBMIT, &bytes);
    let session = peer.receive(SESSION)["session"]
        .as_str()
        .unwrap()
        .to_owned();
    peer.exec(&session, vec![0; 256], 65535);
    let payload = peer.receive_raw(RESULT);
    assert!(payload.len() > CLIENT_PAYLOAD_MAX);
    assert!(payload.len() <= SERVER_PAYLOAD_MAX);
    let result: Value = serde_json::from_slice(&payload)?;
    assert_eq!(result["fault"], "OutOfGas");
    let trace = result["trace"].as_array().unwrap();
    assert!(trace.len() > 4096);
    assert!(trace.iter().all(|value| value == i64::MIN));
    Ok(())
}
