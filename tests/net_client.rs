use std::io;
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use palestre::env::{ActionKind, Environment, EnvironmentError, LocalEnvironment};
use palestre::fault::Fault;
use palestre::net::frame::{read_frame, write_frame, CLIENT_PAYLOAD_MAX, SERVER_PAYLOAD_MAX};
use palestre::net::messages::*;
use palestre::net::{execute_remote, serve_connection, ClientError, RemoteSession};
use palestre::vm::{TurnResult, MEMORY_SIZE};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn pbc(code: &[u8]) -> Vec<u8> {
    let mut bytes = b"PBC1\x01\x00\x00\x00".to_vec();
    bytes.extend_from_slice(&(code.len() as u32).to_be_bytes());
    bytes.extend_from_slice(code);
    bytes
}

fn sockets() -> io::Result<(TcpStream, TcpStream)> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let client = TcpStream::connect(listener.local_addr()?)?;
    let (server, _) = listener.accept()?;
    for stream in [&client, &server] {
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    }
    Ok((client, server))
}

struct Replies {
    fault: bool,
    broken: bool,
    calls: Vec<&'static str>,
}

impl Environment for Replies {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError> {
        assert_eq!(sensor, 2);
        self.calls.push("SENSE");
        if self.broken {
            Err(EnvironmentError::Io(io::ErrorKind::BrokenPipe.into()))
        } else if self.fault {
            Err(EnvironmentError::Fault(Fault::BadSensor))
        } else {
            Ok(i64::MAX)
        }
    }

    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError> {
        assert_eq!((kind, arg), (ActionKind::Take, 7));
        self.calls.push("ACT");
        Ok(true)
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        self.calls.push("RAND");
        Ok(i64::MIN)
    }
}

#[test]
fn real_client_uses_its_environment_for_values_faults_and_failures() -> io::Result<()> {
    let program = pbc(&[
        0x02, 0, 9, 0x02, 0, 0, 0x31, 0x70, 0xF0, 0x02, 0, 7, 0x61, 1, 0xF0, 0x60, 2, 0xF0, 0,
    ]);
    for (fault, broken) in [(false, false), (true, false), (false, true)] {
        let (client, server) = sockets()?;
        let worker = thread::spawn(move || serve_connection(server));
        let mut environment = Replies {
            fault,
            broken,
            calls: vec![],
        };
        let result = execute_remote(client, &program, &[3; MEMORY_SIZE], 1000, &mut environment);
        assert_eq!(environment.calls, ["RAND", "ACT", "SENSE"]);
        if broken {
            assert!(matches!(
                result,
                Err(ClientError::Environment(EnvironmentError::Io(_)))
            ));
        } else {
            let mut memory = [3; MEMORY_SIZE];
            if !fault {
                memory[0] = 9;
            }
            let mut trace = vec![i64::MIN, 1];
            if !fault {
                trace.push(i64::MAX);
            }
            let result = result.unwrap();
            assert_eq!(result.mem, memory);
            assert_eq!(result.trace, trace);
            assert_eq!(result.gas_used, if fault { 35 } else { 36 });
            assert_eq!(
                result.fault,
                if fault { Some(Fault::BadSensor) } else { None }
            );
            assert!(result.act.unwrap().ok);
        }
        let outcome = worker.join().unwrap();
        if let Err(error) = outcome {
            assert!(broken);
            assert!(matches!(
                error.kind(),
                io::ErrorKind::UnexpectedEof
                    | io::ErrorKind::ConnectionReset
                    | io::ErrorKind::ConnectionAborted
            ));
        }
    }
    Ok(())
}

fn receive(stream: &mut TcpStream, expected: u8) -> Vec<u8> {
    let mut payload = Vec::new();
    assert_eq!(
        read_frame(stream, &mut payload, CLIENT_PAYLOAD_MAX).unwrap(),
        Some(expected)
    );
    payload
}

fn send(stream: &mut TcpStream, kind: u8, message: Value) {
    write_frame(
        stream,
        kind,
        &serde_json::to_vec(&message).unwrap(),
        SERVER_PAYLOAD_MAX,
    )
    .unwrap();
}

fn greeting(stream: &mut TcpStream, session: &str) {
    receive(stream, OPEN);
    // the transport version is independent of the announced specification revision
    send(
        stream,
        READY,
        json!({"proto": 1, "spec": "PBC1", "spec_version": "future", "sessions_max": 1}),
    );
    let program = receive(stream, SUBMIT);
    send(
        stream,
        SESSION,
        json!({"session": session, "pbc_sha256": format!("{:x}", Sha256::digest(&program)), "code_len": program.len() - 12}),
    );
    let exec: Value = serde_json::from_slice(&receive(stream, EXEC)).unwrap();
    assert_eq!(exec["session"], session);
    assert_eq!(exec["mem"], json!(vec![3; MEMORY_SIZE]));
    assert_eq!(exec["budget"], 1000);
}

fn empty_result() -> Value {
    json!({"mem": vec![3; MEMORY_SIZE], "gas_used": 0, "fault": null, "act": null, "trace": []})
}

#[test]
fn client_preserves_opaque_session_and_accepts_another_spec_revision() -> io::Result<()> {
    // digits are not a number, and both length bounds of K.4 come back verbatim
    let longest = "z".repeat(64);
    for session in ["Ab_09-Z", "007", "-", longest.as_str()] {
        let (client, mut server) = sockets()?;
        let expected = session.to_string();
        let worker = thread::spawn(move || {
            greeting(&mut server, &expected);
            send(&mut server, RESULT, empty_result());
        });
        let result = execute_remote(
            client,
            &pbc(&[0]),
            &[3; MEMORY_SIZE],
            1000,
            &mut LocalEnvironment::default(),
        )
        .unwrap();
        assert_eq!(
            result,
            TurnResult {
                mem: [3; MEMORY_SIZE],
                gas_used: 0,
                fault: None,
                act: None,
                trace: vec![]
            }
        );
        worker.join().unwrap();
    }
    Ok(())
}

#[test]
fn client_executes_one_session_again_without_resubmitting() -> io::Result<()> {
    let (client, mut server) = sockets()?;
    let worker = thread::spawn(move || {
        greeting(&mut server, "Ab_09-Z");
        send(&mut server, RESULT, empty_result());
        // the next frame is another EXEC on the same session, with no new OPEN or SUBMIT
        let exec: Value = serde_json::from_slice(&receive(&mut server, EXEC)).unwrap();
        assert_eq!(exec["session"], "Ab_09-Z");
        send(&mut server, RESULT, empty_result());
        let mut payload = Vec::new();
        assert_eq!(
            read_frame(&mut server, &mut payload, CLIENT_PAYLOAD_MAX).unwrap(),
            None
        );
    });
    let mut session = RemoteSession::open(client, &pbc(&[0])).unwrap();
    assert_eq!(session.id(), "Ab_09-Z");
    for _ in 0..2 {
        let result = session
            .exec(&[3; MEMORY_SIZE], 1000, &mut LocalEnvironment::default())
            .unwrap();
        assert_eq!(result.mem, [3; MEMORY_SIZE]);
    }
    drop(session);
    worker.join().unwrap();
    Ok(())
}

#[test]
fn real_client_reuses_a_session_with_memory_carried_by_the_caller() -> io::Result<()> {
    let (client, server) = sockets()?;
    let worker = thread::spawn(move || serve_connection(server));
    // mem[0] += 1, traced, so each turn shows the memory the client sent
    let program = pbc(&[
        0x02, 0, 0, 0x30, 0x02, 0, 1, 0x10, 0x04, 0xF0, 0x02, 0, 0, 0x31, 0,
    ]);
    let mut session = RemoteSession::open(client, &program).unwrap();
    let mut memory = [0; MEMORY_SIZE];
    for expected in 1..=3 {
        let result = session
            .exec(&memory, 1000, &mut LocalEnvironment::default())
            .unwrap();
        assert_eq!(result.fault, None);
        assert_eq!(result.trace, [expected]);
        memory = result.mem;
    }
    // a turn fault ends the turn, not the session
    let result = session
        .exec(&memory, 1, &mut LocalEnvironment::default())
        .unwrap();
    assert_eq!(result.fault, Some(Fault::OutOfGas));
    assert_eq!(result.mem, memory);
    let result = session
        .exec(&memory, 1000, &mut LocalEnvironment::default())
        .unwrap();
    assert_eq!(result.trace, [4]);
    drop(session);
    assert!(worker.join().unwrap().is_ok());
    Ok(())
}

#[test]
fn client_returns_no_report_after_disconnect_error_or_unexpected_message() -> io::Result<()> {
    for response in [None, Some(OPEN), Some(ERROR)] {
        let (client, mut server) = sockets()?;
        let worker = thread::spawn(move || {
            greeting(&mut server, "Ab_09-Z");
            if let Some(kind) = response {
                send(
                    &mut server,
                    kind,
                    json!({"code": "bad_frame", "message": "test failure"}),
                );
            }
        });
        let result = execute_remote(
            client,
            &pbc(&[0]),
            &[3; MEMORY_SIZE],
            1000,
            &mut LocalEnvironment::default(),
        );
        if response == Some(ERROR) {
            assert!(matches!(result, Err(ClientError::Remote { code, .. }) if code == "bad_frame"));
        } else {
            assert!(matches!(result, Err(ClientError::Protocol(_))));
        }
        worker.join().unwrap();
    }
    Ok(())
}

#[test]
fn client_rejects_invalid_results() -> io::Result<()> {
    let valid = empty_result();
    for (field, value) in [
        ("mem", json!(vec![0; 255])),
        ("gas_used", json!(1001)),
        ("fault", json!("BadHeader")),
        ("fault", json!("Unknown")),
        ("trace", json!([1])),
        ("act", json!({"kind": "UNKNOWN", "arg": 0, "ok": true})),
    ] {
        let (client, mut server) = sockets()?;
        let mut message = valid.clone();
        message[field] = value;
        let worker = thread::spawn(move || {
            greeting(&mut server, "Ab_09-Z");
            send(&mut server, RESULT, message);
        });
        assert!(execute_remote(
            client,
            &pbc(&[0]),
            &[3; MEMORY_SIZE],
            1000,
            &mut LocalEnvironment::default()
        )
        .is_err());
        worker.join().unwrap();
    }
    Ok(())
}

#[test]
fn client_rejects_invalid_session_attestations() -> io::Result<()> {
    for (field, value) in [
        ("session", json!("invalid session")),
        ("pbc_sha256", json!("0".repeat(64))),
        ("code_len", json!(0)),
        ("code_len", json!(65536)),
    ] {
        let (client, mut server) = sockets()?;
        let worker = thread::spawn(move || {
            receive(&mut server, OPEN);
            send(
                &mut server,
                READY,
                json!({"proto": 1, "spec": "PBC1", "spec_version": "1.8.0", "sessions_max": 1}),
            );
            let program = receive(&mut server, SUBMIT);
            let mut session = json!({"session": "Ab_09-Z", "pbc_sha256": format!("{:x}", Sha256::digest(&program)), "code_len": 1});
            session[field] = value;
            send(&mut server, SESSION, session);
        });
        assert!(matches!(
            execute_remote(
                client,
                &pbc(&[0]),
                &[3; MEMORY_SIZE],
                1000,
                &mut LocalEnvironment::default()
            ),
            Err(ClientError::Protocol("invalid SESSION"))
        ));
        worker.join().unwrap();
    }
    Ok(())
}

#[test]
fn real_client_accepts_a_result_larger_than_the_client_to_server_limit() -> io::Result<()> {
    let (client, server) = sockets()?;
    let worker = thread::spawn(move || serve_connection(server));
    let code = [0x43, 0x01, 0, 0, 0xF0, 0x40, 0xFF, 0xF8];
    let mut program = b"PBC1\x01\x00\x00\x01".to_vec();
    program.extend_from_slice(&i64::MIN.to_be_bytes());
    program.extend_from_slice(&(code.len() as u32).to_be_bytes());
    program.extend_from_slice(&code);
    let result = execute_remote(
        client,
        &program,
        &[3; MEMORY_SIZE],
        65535,
        &mut LocalEnvironment::default(),
    )
    .unwrap();
    assert_eq!(result.fault, Some(Fault::OutOfGas));
    assert_eq!(result.gas_used, 65535);
    assert!(result.trace.len() * 20 > CLIENT_PAYLOAD_MAX);
    assert!(result.trace.iter().all(|value| *value == i64::MIN));
    assert!(worker.join().unwrap().is_ok());
    Ok(())
}
