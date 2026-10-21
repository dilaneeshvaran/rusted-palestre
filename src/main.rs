#![forbid(unsafe_code)]

use std::io::Read;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{fmt, fs, io};

use palestre::arena::{self, MatchError, Setup, World};
use palestre::env::{EnvironmentError, LocalEnvironment};
use palestre::fault::Fault;
use palestre::net::{execute_remote, ClientError};
use palestre::pbc::Program;
use palestre::vm::{Machine, TurnResult, DEFAULT_GAS_BUDGET, MEMORY_SIZE};

use clap::{Parser, Subcommand};
use sha2::{Digest, Sha256};

#[derive(Parser)]
#[command(
    name = "palestre",
    version,
    about = "Deterministic PBC virtual machine"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// serve remote execution requests over blocking TCP connections
    Exec {
        #[arg(long, value_name = "ADDR")]
        listen: SocketAddr,
    },
    /// run one turn in an isolated one cell world with no resources and seed 1
    Run {
        #[arg(value_name = "FILE")]
        file: PathBuf,
    },
    /// run one remote turn with the same isolated environment as run
    Client {
        #[arg(value_name = "ADDR")]
        address: SocketAddr,
        #[arg(value_name = "FILE")]
        file: PathBuf,
    },
    /// play a local match between two programs on the fixed demonstration world
    Match {
        #[arg(value_name = "FIRST")]
        first: PathBuf,
        #[arg(value_name = "SECOND")]
        second: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Command::Exec { listen } => {
            let result = TcpListener::bind(listen).and_then(|listener| {
                println!("listening on {}", listener.local_addr()?);
                palestre::net::serve(listener)
            });
            if let Err(error) = result {
                eprintln!("exec: {error}");
                return ExitCode::FAILURE;
            }
        }
        Command::Run { file } => match run_file(&file) {
            Ok(result) => {
                print_report(&result);
                if result.fault.is_some() {
                    return ExitCode::FAILURE;
                }
            }
            Err(error) => {
                eprintln!("{}: {error}", file.display());
                return ExitCode::FAILURE;
            }
        },
        Command::Client { address, file } => match run_remote_file(address, &file) {
            Ok(result) => {
                print_report(&result);
                if result.fault.is_some() {
                    return ExitCode::FAILURE;
                }
            }
            Err(error) => {
                eprintln!("client: {error}");
                return ExitCode::FAILURE;
            }
        },
        Command::Match { first, second } => {
            let files = load_file(&first)
                .map_err(|error| (&first, error))
                .and_then(|a| {
                    load_file(&second)
                        .map(|b| [a, b])
                        .map_err(|error| (&second, error))
                });
            let files = match files {
                Ok(files) => files,
                Err((path, error)) => {
                    eprintln!("{}: {error}", path.display());
                    return ExitCode::FAILURE;
                }
            };
            match match_report(&first, &second, &files) {
                Ok(report) => print!("{report}"),
                Err(error) => {
                    eprintln!("match: {error}");
                    return ExitCode::FAILURE;
                }
            }
        }
    }
    ExitCode::SUCCESS
}

#[derive(Debug)]
enum RunError {
    Io(io::Error),
    Load(Fault),
    Environment(EnvironmentError),
    Client(ClientError),
    Match(MatchError),
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "{error}"),
            Self::Load(fault) => write!(formatter, "{fault}"),
            Self::Environment(error) => write!(formatter, "{error}"),
            Self::Client(error) => write!(formatter, "{error}"),
            Self::Match(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for RunError {}

fn read_program(path: &Path) -> Result<Vec<u8>, RunError> {
    const MAX_FILE_SIZE: u64 = 8 + 4095 * 8 + 4 + 65535;
    let mut bytes = Vec::new();
    // one extra byte lets the loader reject oversized files without reading them fully
    fs::File::open(path)
        .map_err(RunError::Io)?
        .take(MAX_FILE_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(RunError::Io)?;
    Ok(bytes)
}

fn run_remote_file(address: SocketAddr, path: &Path) -> Result<TurnResult, RunError> {
    let bytes = read_program(path)?;
    let stream = TcpStream::connect(address).map_err(RunError::Io)?;
    execute_remote(
        stream,
        &bytes,
        &[0; MEMORY_SIZE],
        DEFAULT_GAS_BUDGET,
        &mut LocalEnvironment::default(),
    )
    .map_err(RunError::Client)
}

fn run_file(path: &Path) -> Result<TurnResult, RunError> {
    let bytes = read_program(path)?;
    let program = Program::load(&bytes).map_err(RunError::Load)?;
    Machine::new()
        .run_turn(
            &program,
            &mut [0; MEMORY_SIZE],
            DEFAULT_GAS_BUDGET,
            &mut LocalEnvironment::default(),
        )
        .map_err(RunError::Environment)
}

fn load_file(path: &Path) -> Result<(Vec<u8>, Program), RunError> {
    let bytes = read_program(path)?;
    let program = Program::load(&bytes).map_err(RunError::Load)?;
    Ok((bytes, program))
}

fn match_report(
    first: &Path,
    second: &Path,
    files: &[(Vec<u8>, Program); 2],
) -> Result<String, RunError> {
    let setup = Setup::demo();
    let world = World::new(&setup).map_err(RunError::Match)?;
    let report = arena::play(&setup, [&files[0].1, &files[1].1]).map_err(RunError::Match)?;
    // the digest covers everything after the file names, which depend on the machine
    let mut body = format!("{setup}{world}");
    for (agent, (bytes, _)) in files.iter().enumerate() {
        body.push_str(&format!(
            "agent {agent}: sha256 {:x}\n",
            Sha256::digest(bytes)
        ));
    }
    body.push_str(&report.to_string());
    let digest = Sha256::digest(body.as_bytes());
    Ok(format!(
        "match: {} vs {}\n{body}transcript sha256: {digest:x}\n",
        first.display(),
        second.display()
    ))
}

fn print_report(result: &TurnResult) {
    println!("environment: one cell, no resources, energy 1, seed 1");
    println!("gas_used: {}", result.gas_used);
    match result.fault {
        Some(fault) => println!("fault: {fault}"),
        None => println!("fault: null"),
    }
    match result.act {
        Some(action) => println!(
            "act: {} arg={} ok={}",
            action.kind.as_str(),
            action.arg,
            action.ok
        ),
        None => println!("act: null"),
    }
    println!("trace: {:?}", result.trace);
    println!("mem: {:?}", result.mem);
}
