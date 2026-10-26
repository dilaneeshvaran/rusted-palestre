use std::fs;
use std::io::{self, BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;

use palestre::net::frame::{read_frame, write_frame, CLIENT_PAYLOAD_MAX, SERVER_PAYLOAD_MAX};
use palestre::net::messages::{EXEC, OPEN, READY, RESULT, SESSION, SUBMIT};
use serde_json::{json, Value};

struct ServerProcess(Child);

impl Drop for ServerProcess {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn palestre(args: &[&str]) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_palestre"))
        .args(args)
        .output()
}

#[test]
fn exec_serves_multiple_connections_on_ipv4_and_ipv6() -> io::Result<()> {
    for address in ["127.0.0.1:0", "[::1]:0"] {
        let child = Command::new(env!("CARGO_BIN_EXE_palestre"))
            .args(["exec", "--listen", address])
            .stdout(Stdio::piped())
            .spawn()?;
        let mut server = ServerProcess(child);
        let stdout = server.0.stdout.take().unwrap();
        let mut line = String::new();
        BufReader::new(stdout).read_line(&mut line)?;
        let bound = line.trim().strip_prefix("listening on ").unwrap();
        let first = TcpStream::connect(bound)?;
        // a client waiting in Greeting must not block the next connection
        let mut second = TcpStream::connect(bound)?;
        second.set_read_timeout(Some(Duration::from_secs(5)))?;
        write_frame(&mut second, OPEN, b"{\"proto\":1}", CLIENT_PAYLOAD_MAX)?;
        let mut payload = Vec::new();
        assert_eq!(
            read_frame(&mut second, &mut payload, SERVER_PAYLOAD_MAX).unwrap(),
            Some(READY)
        );
        write_frame(&mut second, SUBMIT, &pbc(&[0]), CLIENT_PAYLOAD_MAX)?;
        assert_eq!(
            read_frame(&mut second, &mut payload, SERVER_PAYLOAD_MAX).unwrap(),
            Some(SESSION)
        );
        let session: Value = serde_json::from_slice(&payload)?;
        let memory = vec![42; 256];
        let request = serde_json::to_vec(
            &json!({"session": session["session"], "mem": memory, "budget": 1000}),
        )?;
        write_frame(&mut second, EXEC, &request, CLIENT_PAYLOAD_MAX)?;
        assert_eq!(
            read_frame(&mut second, &mut payload, SERVER_PAYLOAD_MAX).unwrap(),
            Some(RESULT)
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&payload)?,
            json!({"mem": memory, "gas_used": 0, "fault": null, "act": null, "trace": []})
        );
        drop(first);
    }
    Ok(())
}

#[test]
fn exec_reports_a_bind_error() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let output = palestre(&["exec", "--listen", &listener.local_addr()?.to_string()])?;
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("exec:"));
    Ok(())
}

#[test]
fn real_client_and_server_match_local_reports_on_ipv4_and_ipv6() -> io::Result<()> {
    for address in ["127.0.0.1:0", "[::1]:0"] {
        let child = Command::new(env!("CARGO_BIN_EXE_palestre"))
            .args(["exec", "--listen", address])
            .stdout(Stdio::piped())
            .spawn()?;
        let mut server = ServerProcess(child);
        let mut line = String::new();
        BufReader::new(server.0.stdout.take().unwrap()).read_line(&mut line)?;
        let bound = line.trim().strip_prefix("listening on ").unwrap();
        for action in 0..4 {
            for end in [0, 0xFF] {
                let file = PbcFile::create(
                    "remote callbacks with spaces",
                    &pbc(&[
                        0x60, 2, 0xF0, 0x70, 0xF0, 0x02, 0, 0, 0x61, action, 0xF0, 0x70, 0xF0, end,
                    ]),
                )?;
                let local = file.run()?;
                let remote = Command::new(env!("CARGO_BIN_EXE_palestre"))
                    .args(["client", bound])
                    .arg(&file.0)
                    .output()?;
                assert_eq!(
                    remote.status.code(),
                    local.status.code(),
                    "{}",
                    String::from_utf8_lossy(&remote.stderr)
                );
                assert_eq!(remote.stdout, local.stdout);
                assert_eq!(remote.stderr, local.stderr);
            }
        }
        let bad = PbcFile::create("remote bad header", b"not a program")?;
        let output = Command::new(env!("CARGO_BIN_EXE_palestre"))
            .args(["client", bound])
            .arg(&bad.0)
            .output()?;
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("bad_program"));
    }
    Ok(())
}

#[test]
fn run_reports_a_missing_file() -> io::Result<()> {
    let output = palestre(&["run", "test files/missing.pbc"])?;
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("test files/missing.pbc"));
    Ok(())
}

struct PbcFile(PathBuf);

impl PbcFile {
    fn create(label: &str, bytes: &[u8]) -> io::Result<Self> {
        let path =
            std::env::temp_dir().join(format!("palestre {} {label}.pbc", std::process::id()));
        fs::write(&path, bytes)?;
        Ok(Self(path))
    }

    fn run(&self) -> io::Result<Output> {
        Command::new(env!("CARGO_BIN_EXE_palestre"))
            .arg("run")
            .arg(&self.0)
            .output()
    }
}

impl Drop for PbcFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn pbc(code: &[u8]) -> Vec<u8> {
    let mut bytes = b"PBC1\x01\x00\x00\x00".to_vec();
    bytes.extend_from_slice(&(code.len() as u32).to_be_bytes());
    bytes.extend_from_slice(code);
    bytes
}

#[test]
fn run_loads_a_real_file_with_spaces_and_prints_its_execution_report() -> io::Result<()> {
    let file = PbcFile::create(
        "success with spaces",
        &pbc(&[
            0x02, 0, 42, 0x02, 0, 3, 0x31, 0x02, 0, 3, 0x30, 0xF0, 0x60, 2, 0xF0, 0x02, 0, 0, 0x61,
            0, 0xF0, 0,
        ]),
    )?;
    let output = file.run()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("gas_used: 36"));
    assert!(stdout.contains("fault: null"));
    assert!(stdout.contains("act: MOVE arg=0 ok=false"));
    assert!(stdout.contains("trace: [42, 1, 0]"));
    assert!(stdout.contains("mem: [0, 0, 0, 42,"));
    Ok(())
}

#[test]
fn run_reports_runtime_fault_and_restored_memory() -> io::Result<()> {
    let file = PbcFile::create(
        "runtime fault",
        &pbc(&[0x02, 0, 42, 0x02, 0, 0, 0x31, 0x02, 0, 7, 0xF0, 0xFF]),
    )?;
    let output = file.run()?;
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("fault: BadOpcode"));
    assert!(stdout.contains("gas_used: 9"));
    assert!(stdout.contains("trace: [7]"));
    assert!(stdout.contains("mem: [0, 0, 0,"));
    Ok(())
}

#[test]
fn run_rejects_bad_header_before_printing_a_turn_report() -> io::Result<()> {
    for (label, bytes) in [("bad header", vec![0; 13]), ("oversized", vec![0; 98308])] {
        let file = PbcFile::create(label, &bytes)?;
        let output = file.run()?;
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr).contains("BadHeader"));
        assert!(output.stdout.is_empty());
    }
    Ok(())
}

#[test]
fn run_repeats_the_same_random_trace_from_the_fixed_seed() -> io::Result<()> {
    let file = PbcFile::create("random", &pbc(&[0x70, 0xF0, 0x70, 0xF0, 0]))?;
    let first = file.run()?;
    let second = file.run()?;
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
    Ok(())
}

#[test]
fn help_and_version_succeed() -> io::Result<()> {
    let output = palestre(&["--help"])?;
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("exec"));
    assert!(help.contains("run"));
    assert!(help.contains("client"));
    assert!(help.contains("match"));

    let output = palestre(&["--version"])?;
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains(env!("CARGO_PKG_VERSION")));
    Ok(())
}

#[test]
fn invalid_arguments_are_rejected() -> io::Result<()> {
    let cases: &[&[&str]] = &[
        &[],
        &["unknown"],
        &["exec"],
        &["exec", "--listen"],
        &["exec", "--listen", "not-an-address"],
        &["exec", "--listen", "127.0.0.1:65536"],
        &["exec", "--listen", "127.0.0.1:9000", "--unknown"],
        &["run"],
        &["run", "one.pbc", "two.pbc"],
        &["client"],
        &["client", "127.0.0.1:9000"],
        &["client", "invalid", "program.pbc"],
        &["match"],
        &["match", "one.pbc"],
        &["match", "one.pbc", "two.pbc", "three.pbc"],
        &["run", "one.pbc", "--repeat", "0"],
        &["client", "127.0.0.1:9000", "one.pbc", "--repeat", "x"],
    ];

    for args in cases {
        let output = palestre(args)?;
        assert_eq!(output.status.code(), Some(2), "arguments: {args:?}");
        assert!(!output.stderr.is_empty(), "arguments: {args:?}");
    }
    Ok(())
}

#[test]
fn match_prints_the_setup_and_winner_and_replays_with_the_same_digest() -> io::Result<()> {
    let root = env!("CARGO_MANIFEST_DIR");
    let idler = format!("{root}/agents/idler.pbc");
    let harvester = format!("{root}/agents/harvester.pbc");
    let first = palestre(&["match", &idler, &harvester])?;
    let second = palestre(&["match", &idler, &harvester])?;
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(first.stdout, second.stdout);
    // other path spellings only change the first line, which the digest leaves out
    let relative = Command::new(env!("CARGO_BIN_EXE_palestre"))
        .current_dir(root)
        .args(["match", "agents/idler.pbc", "agents/harvester.pbc"])
        .output()?;
    let body = |output: &Output| {
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .skip(1)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(body(&first), body(&relative));
    // the replay scripts read the same recorded digest
    let recorded = fs::read_to_string(format!("{root}/agents/demo-match.sha256"))?;
    let digest = format!("transcript sha256: {}", recorded.trim());
    let stdout = String::from_utf8_lossy(&first.stdout);
    assert_eq!(stdout.lines().last(), Some(digest.as_str()));
    for line in [
        "setup: grid 7x5, energy 40, turns_max 500, gas_budget 1000, eat_rate 10, seed 1",
        "end: turn 40, 1 agent(s) alive",
        "agent 1: alive, at (2,3), energy 9, carried 14",
        "winner: agent 1",
    ] {
        assert!(stdout.lines().any(|candidate| candidate == line), "{line}");
    }
    Ok(())
}

#[test]
fn match_rejects_a_bad_program_before_printing_anything() -> io::Result<()> {
    let bad = PbcFile::create("match bad header", b"not a program")?;
    let good = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("agents/idler.pbc");
    for files in [[&good, &bad.0], [&bad.0, &good]] {
        let output = Command::new(env!("CARGO_BIN_EXE_palestre"))
            .arg("match")
            .args(files)
            .output()?;
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("BadHeader"));
        assert!(stderr.contains(&bad.0.display().to_string()));
    }
    Ok(())
}

#[test]
fn match_rolls_back_a_faulting_agent_until_both_die_in_a_draw() -> io::Result<()> {
    // MOVE south, TRACE its outcome, then POP an empty stack, against the idler
    let faulting = PbcFile::create("match fault", &pbc(&[0x02, 0, 2, 0x61, 0, 0xF0, 0x03]))?;
    let idler = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("agents/idler.pbc");
    let output = Command::new(env!("CARGO_BIN_EXE_palestre"))
        .arg("match")
        .args([&faulting.0, &idler])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    // the move is reported but undone: agent 0 stays on (0,0) and only loses the turn energy
    for line in [
        "turn 1, agent 0: gas 15, fault StackUnderflow, act MOVE arg=2 ok=true, trace [1], at (0,0), energy 39, carried 0",
        "turn 40, agent 0: gas 15, fault StackUnderflow, act MOVE arg=2 ok=true, trace [1], at (0,0), energy 0, carried 0, dead",
        "turn 40, agent 1: gas 0, fault null, act null, trace [], at (6,4), energy 0, carried 0, dead",
        "end: turn 40, 0 agent(s) alive",
        "winner: null (draw)",
    ] {
        assert!(stdout.lines().any(|candidate| candidate == line), "{line}");
    }
    Ok(())
}

#[test]
fn client_repeats_executions_and_records_the_same_transcript_as_run() -> io::Result<()> {
    let child = Command::new(env!("CARGO_BIN_EXE_palestre"))
        .args(["exec", "--listen", "127.0.0.1:0"])
        .stdout(Stdio::piped())
        .spawn()?;
    let mut server = ServerProcess(child);
    let mut line = String::new();
    BufReader::new(server.0.stdout.take().unwrap()).read_line(&mut line)?;
    let bound = line
        .trim()
        .strip_prefix("listening on ")
        .unwrap()
        .to_owned();
    // every callback kind, then a counter kept in mem[0] from one execution to the next
    let callbacks = PbcFile::create(
        "interop callbacks",
        &pbc(&[
            0x60, 2, 0xF0, 0x70, 0xF0, 0x02, 0, 0, 0x61, 0, 0xF0, 0x70, 0xF0, 0,
        ]),
    )?;
    let counter = PbcFile::create(
        "interop counter",
        &pbc(&[
            0x02, 0, 0, 0x30, 0x02, 0, 1, 0x10, 0x04, 0xF0, 0x02, 0, 0, 0x31, 0,
        ]),
    )?;
    for (file, expected) in [
        (
            &callbacks,
            [
                "callback SENSE 2 -> 1",
                "callback RAND -> 6364136223846793006",
                "callback ACT MOVE 0 -> false",
            ],
        ),
        (&counter, ["turn 1/3", "trace: [2]", "trace: [3]"]),
    ] {
        let local = Command::new(env!("CARGO_BIN_EXE_palestre"))
            .arg("run")
            .arg(&file.0)
            .args(["--repeat", "3", "--transcript"])
            .output()?;
        let remote = Command::new(env!("CARGO_BIN_EXE_palestre"))
            .args(["client", &bound])
            .arg(&file.0)
            .args(["--repeat", "3", "--transcript"])
            .output()?;
        assert!(
            remote.status.success(),
            "{}",
            String::from_utf8_lossy(&remote.stderr)
        );
        assert_eq!(remote.status.code(), local.status.code());
        assert_eq!(remote.stdout, local.stdout);
        let stdout = String::from_utf8_lossy(&local.stdout);
        assert!(stdout.lines().any(|line| line == "turn 3/3"));
        for expected in expected {
            assert!(stdout.lines().any(|line| line == expected), "{expected}");
        }
        // the session goes to stderr and our server never uses a number for it
        let stderr = String::from_utf8_lossy(&remote.stderr);
        let session = stderr
            .lines()
            .find_map(|line| line.strip_prefix("session "))
            .unwrap();
        assert!(
            !session.bytes().all(|byte| byte.is_ascii_digit()),
            "{session}"
        );
    }
    Ok(())
}
