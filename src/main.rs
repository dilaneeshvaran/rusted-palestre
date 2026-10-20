#![forbid(unsafe_code)]

use std::io::Read;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{fmt, fs, io};

use palestre::env::{EnvironmentError, LocalEnvironment};
use palestre::fault::Fault;
use palestre::net::{execute_remote, ClientError};
use palestre::pbc::Program;
use palestre::vm::{Machine, TurnResult, DEFAULT_GAS_BUDGET, MEMORY_SIZE};

use clap::{Parser, Subcommand};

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
    }
    ExitCode::SUCCESS
}

#[derive(Debug)]
enum RunError {
    Io(io::Error),
    Load(Fault),
    Environment(EnvironmentError),
    Client(ClientError),
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "{error}"),
            Self::Load(fault) => write!(formatter, "{fault}"),
            Self::Environment(error) => write!(formatter, "{error}"),
            Self::Client(error) => write!(formatter, "{error}"),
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
