use std::fs;
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use palestre::env::{ActionKind, Environment, EnvironmentError};
use palestre::fault::Fault;
use palestre::net::messages::ResultMessage;
use palestre::pbc::Program;
use palestre::vm::Machine;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
struct Callback {
    kind: u8,
    request: Value,
    reply_kind: u8,
    reply: Value,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    program: String,
    budget: u16,
    mem: Vec<i64>,
    callbacks: Vec<Callback>,
    expected: Value,
}

#[derive(Deserialize)]
struct ProtocolCase {
    id: String,
    stage: String,
    raw: Option<String>,
    kind: Option<u8>,
    body: Option<Value>,
    #[serde(default)]
    half_close: bool,
    error: String,
    closes: bool,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(text.len() % 2, 0);
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn check(condition: bool, message: impl Into<String>) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

struct Peer {
    stream: TcpStream,
    worker: Option<JoinHandle<io::Result<()>>>,
    wire: Vec<Value>,
    sessions_max: usize,
}

impl Peer {
    fn new(target: Option<SocketAddr>) -> Result<Self, String> {
        let timeout = Duration::from_secs(5);
        let (stream, worker) = if let Some(address) = target {
            (
                TcpStream::connect_timeout(&address, timeout).map_err(|e| e.to_string())?,
                None,
            )
        } else {
            let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let stream = TcpStream::connect(listener.local_addr().map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            let (server, _) = listener.accept().map_err(|e| e.to_string())?;
            server
                .set_read_timeout(Some(timeout))
                .map_err(|e| e.to_string())?;
            server
                .set_write_timeout(Some(timeout))
                .map_err(|e| e.to_string())?;
            let worker = thread::spawn(move || palestre::net::serve_connection(server));
            (stream, Some(worker))
        };
        stream
            .set_read_timeout(Some(timeout))
            .map_err(|e| e.to_string())?;
        stream
            .set_write_timeout(Some(timeout))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            stream,
            worker,
            wire: Vec::new(),
            sessions_max: 0,
        })
    }

    fn raw(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.wire
            .push(json!({"direction":"client_to_server","hex":hex(bytes)}));
        self.stream.write_all(bytes).map_err(|e| e.to_string())
    }

    fn send(&mut self, kind: u8, bytes: &[u8]) -> Result<(), String> {
        let mut frame = vec![kind];
        frame.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
        frame.extend_from_slice(bytes);
        self.raw(&frame)
    }

    fn json(&mut self, kind: u8, body: &Value) -> Result<(), String> {
        self.send(kind, &serde_json::to_vec(body).map_err(|e| e.to_string())?)
    }

    fn receive(&mut self, expected: u8) -> Result<Value, String> {
        let mut header = [0u8; 5];
        self.stream
            .read_exact(&mut header)
            .map_err(|e| format!("header: {e}"))?;
        let length = u32::from_be_bytes(header[1..].try_into().unwrap()) as usize;
        check(
            length <= 4194304,
            format!("oversized server frame: {length}"),
        )?;
        let mut payload = vec![0; length];
        self.stream
            .read_exact(&mut payload)
            .map_err(|e| format!("payload: {e}"))?;
        let mut frame = header.to_vec();
        frame.extend_from_slice(&payload);
        self.wire
            .push(json!({"direction":"server_to_client","hex":hex(&frame)}));
        check(
            header[0] == expected,
            format!("expected type {expected:02x}, received {:02x}", header[0]),
        )?;
        serde_json::from_slice(&payload).map_err(|e| e.to_string())
    }

    fn open(&mut self) -> Result<(), String> {
        self.json(
            0x11,
            &json!({"proto":1,"client":"interop-pack","spec_version":"future"}),
        )?;
        let ready = self.receive(0x12)?;
        check(
            ready["proto"] == 1 && ready["spec"] == "PBC1",
            "invalid READY",
        )?;
        let version = ready["spec_version"]
            .as_str()
            .ok_or("missing spec_version")?;
        check(
            version.split('.').take(2).eq(["1", "8"]),
            format!("comparison requires spec 1.8.x; server reports {version}"),
        )?;
        self.sessions_max = ready["sessions_max"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("invalid sessions_max")?;
        check(self.sessions_max > 0, "invalid sessions_max")
    }

    fn submit(&mut self, bytes: &[u8]) -> Result<String, String> {
        self.send(0x13, bytes)?;
        let session = self.receive(0x14)?;
        let id = session["session"]
            .as_str()
            .ok_or("session is not a string")?;
        check(
            (1..=64).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
            "invalid session identifier",
        )?;
        check(
            session["pbc_sha256"] == format!("{:x}", Sha256::digest(bytes)),
            "wrong program hash",
        )?;
        let program = Program::load(bytes).map_err(|e| e.to_string())?;
        check(session["code_len"] == program.code.len(), "wrong code_len")?;
        Ok(id.to_owned())
    }

    fn closed(&mut self) -> Result<(), String> {
        let mut byte = [0];
        let outcome = self.stream.read(&mut byte);
        self.wire
            .push(json!({"event":"connection_close_check","observed":format!("{outcome:?}")}));
        match outcome {
            Ok(0) => Ok(()),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
                ) =>
            {
                Ok(())
            }
            other => Err(format!("expected connection close, got {other:?}")),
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

struct Script<'a> {
    callbacks: &'a [Callback],
    position: usize,
}

impl Script<'_> {
    fn reply(&mut self, kind: u8, request: Value) -> Result<&Value, EnvironmentError> {
        let expected = self
            .callbacks
            .get(self.position)
            .ok_or(EnvironmentError::InvalidResponse)?;
        if expected.kind != kind || expected.request != request {
            return Err(EnvironmentError::InvalidResponse);
        }
        self.position += 1;
        Ok(&expected.reply)
    }
}

impl Environment for Script<'_> {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError> {
        let reply = self.reply(0x16, json!({"k":sensor}))?;
        if reply["fault"] == "BadSensor" {
            return Err(EnvironmentError::Fault(Fault::BadSensor));
        }
        reply["value"]
            .as_i64()
            .ok_or(EnvironmentError::InvalidResponse)
    }
    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError> {
        self.reply(0x18, json!({"kind":kind.as_str(),"arg":arg}))?["ok"]
            .as_bool()
            .ok_or(EnvironmentError::InvalidResponse)
    }
    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        self.reply(0x1A, json!({}))?["value"]
            .as_i64()
            .ok_or(EnvironmentError::InvalidResponse)
    }
}

fn local(case: &Case, bytes: &[u8]) -> Result<Value, String> {
    let program = Program::load(bytes).map_err(|e| e.to_string())?;
    let mut memory = case
        .mem
        .as_slice()
        .try_into()
        .map_err(|_| "invalid fixture memory")?;
    let mut script = Script {
        callbacks: &case.callbacks,
        position: 0,
    };
    let result = Machine::new()
        .run_turn(&program, &mut memory, case.budget, &mut script)
        .map_err(|e| e.to_string())?;
    check(
        script.position == case.callbacks.len(),
        "missing local callbacks",
    )?;
    check(result.mem == memory, "local memory/report mismatch")?;
    serde_json::to_value(ResultMessage::from(&result)).map_err(|e| e.to_string())
}

fn remote(peer: &mut Peer, case: &Case, bytes: &[u8]) -> Result<Value, String> {
    peer.open()?;
    let id = peer.submit(bytes)?;
    let request = json!({"session":id,"mem":case.mem,"budget":case.budget});
    let mut first_wire = None;
    let mut last = Value::Null;
    for _ in 0..2 {
        peer.json(0x15, &request)?;
        for callback in &case.callbacks {
            let actual = peer.receive(callback.kind)?;
            check(
                actual == callback.request,
                format!(
                    "callback mismatch: expected {}, received {actual}",
                    callback.request
                ),
            )?;
            peer.json(callback.reply_kind, &callback.reply)?;
        }
        last = peer.receive(0x1C)?;
        check(last == case.expected, format!("RESULT mismatch: {last}"))?;
        let raw = peer.wire.last().unwrap()["hex"].clone();
        if let Some(first) = &first_wire {
            check(first == &raw, "repeated RESULT changed bytes")?;
        }
        first_wire = Some(raw);
    }
    Ok(last)
}

fn capacity_program(index: usize) -> Vec<u8> {
    let mut bytes = b"PBC1\x01\x00\x00\x01".to_vec();
    bytes.extend_from_slice(&(index as i64).to_be_bytes());
    bytes.extend_from_slice(&[0, 0, 0, 1, 0]);
    bytes
}

fn protocol(peer: &mut Peer, case: &ProtocolCase) -> Result<Value, String> {
    let halt = b"PBC1\x01\x00\x00\x00\x00\x00\x00\x01\x00";
    let mut session = String::new();
    if case.stage != "greeting" {
        peer.open()?;
        let sense = b"PBC1\x01\x00\x00\x00\x00\x00\x00\x03\x60\x07\x00";
        if case.stage == "capacity" {
            check(
                peer.sessions_max <= 256,
                "capacity above 256: manual capacity comparison required",
            )?;
            for index in 0..peer.sessions_max {
                session = peer.submit(&capacity_program(index))?;
            }
        } else {
            session = peer.submit(if case.stage == "callback" {
                sense
            } else {
                halt
            })?;
        }
        if case.stage == "callback" {
            peer.json(
                0x15,
                &json!({"session":session,"mem":vec![0;256],"budget":100}),
            )?;
            check(peer.receive(0x16)? == json!({"k":7}), "unexpected SENSE")?;
        }
    }
    if case.stage == "capacity" {
        peer.send(0x13, &capacity_program(peer.sessions_max))?;
    } else if let Some(raw) = &case.raw {
        peer.raw(&unhex(raw))?;
    } else {
        let mut body = case.body.clone().ok_or("missing request body")?;
        if body["session"] == "$session" {
            body["session"] = json!(session);
        }
        if body["session"] == "$unknown" {
            body["session"] = json!(if session == "A_01-z" {
                "B_02-z"
            } else {
                "A_01-z"
            });
        }
        peer.json(case.kind.ok_or("missing request kind")?, &body)?;
    }
    if case.half_close {
        peer.stream
            .shutdown(Shutdown::Write)
            .map_err(|e| e.to_string())?;
    }
    let error = peer.receive(0x1D)?;
    check(
        error["code"] == case.error,
        format!("expected {}, received {error}", case.error),
    )?;
    check(
        error["message"].as_str().is_some_and(|s| !s.is_empty()),
        "missing error message",
    )?;
    if case.closes {
        peer.closed()?;
    } else {
        peer.json(
            0x15,
            &json!({"session":session,"mem":vec![0;256],"budget":1}),
        )?;
        let result = peer.receive(0x1C)?;
        check(
            result == json!({"mem":vec![0;256],"gas_used":0,"fault":null,"act":null,"trace":[]}),
            "connection or session was not reusable after recoverable error",
        )?;
    }
    Ok(error)
}

fn record(
    reports: &mut Vec<Value>,
    id: &str,
    mode: &str,
    expected: &Value,
    result: Result<Value, String>,
    wire: &[Value],
) {
    let (actual, error) = match result {
        Ok(actual) if &actual == expected => (actual, None),
        Ok(actual) => (actual, Some("result differs from expected".to_string())),
        Err(error) => (Value::Null, Some(error)),
    };
    println!(
        "{mode}/{id}: {}",
        if error.is_none() { "ok" } else { "FAILED" }
    );
    reports.push(
        json!({"id":id,"mode":mode,"expected":expected,"actual":actual,"error":error,"wire":wire}),
    );
}

#[test]
fn exchange_pack_matches_local_vm_and_server() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/interop");
    let cases: Vec<Case> =
        serde_json::from_slice(&fs::read(root.join("execution.json")).unwrap()).unwrap();
    let protocol_cases: Vec<ProtocolCase> =
        serde_json::from_slice(&fs::read(root.join("protocol.json")).unwrap()).unwrap();
    let target = std::env::var("PALESTRE_INTEROP_ADDR")
        .ok()
        .map(|address| address.parse::<SocketAddr>().unwrap());
    let mut reports = Vec::new();
    for case in &cases {
        let bytes = fs::read(root.join(&case.program)).unwrap();
        record(
            &mut reports,
            &case.id,
            "vm",
            &case.expected,
            local(case, &bytes),
            &[],
        );
        match Peer::new(target) {
            Ok(mut peer) => {
                let result = remote(&mut peer, case, &bytes);
                record(
                    &mut reports,
                    &case.id,
                    "server",
                    &case.expected,
                    result,
                    &peer.wire,
                );
            }
            Err(error) => record(
                &mut reports,
                &case.id,
                "server",
                &case.expected,
                Err(error),
                &[],
            ),
        }
    }
    for case in &protocol_cases {
        let expected = json!({"code":case.error,"closes":case.closes});
        match Peer::new(target) {
            Ok(mut peer) => {
                let result = protocol(&mut peer, case).map(|_| expected.clone());
                record(
                    &mut reports,
                    &case.id,
                    "protocol",
                    &expected,
                    result,
                    &peer.wire,
                );
            }
            Err(error) => record(
                &mut reports,
                &case.id,
                "protocol",
                &expected,
                Err(error),
                &[],
            ),
        }
    }
    let failures: Vec<_> = reports
        .iter()
        .filter(|r| !r["error"].is_null())
        .cloned()
        .collect();
    let output = std::env::var_os("PALESTRE_INTEROP_REPORT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(if target.is_some() {
                "target/interop-remote.json"
            } else {
                "target/interop-local.json"
            })
        });
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).unwrap();
    }
    let report = json!({"spec_version":"1.8.0","target":target.map(|a| a.to_string()),
        "unix_time":SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs(),"results":reports});
    fs::write(&output, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    println!("report: {}", output.display());
    assert!(
        failures.is_empty(),
        "{} divergence(s): {failures:#?}",
        failures.len()
    );
}
