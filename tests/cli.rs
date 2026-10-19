use std::io;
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
fn run_accepts_a_path_with_spaces_without_loading_it() -> io::Result<()> {
    let output = palestre(&["run", "test files/missing.pbc"])?;
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("test files/missing.pbc"));
    assert!(stdout.contains("not implemented yet"));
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
