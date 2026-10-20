use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Output};

fn palestre(args: &[&str]) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_palestre"))
        .args(args)
        .output()
}

#[test]
fn exec_accepts_ipv4_and_ipv6() -> io::Result<()> {
    for address in ["127.0.0.1:9000", "[::1]:9000"] {
        let output = palestre(&["exec", "--listen", address])?;
        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains(address));
        assert!(stdout.contains("not implemented yet"));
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
    ];

    for args in cases {
        let output = palestre(args)?;
        assert_eq!(output.status.code(), Some(2), "arguments: {args:?}");
        assert!(!output.stderr.is_empty(), "arguments: {args:?}");
    }
    Ok(())
}
