#![forbid(unsafe_code)]

use std::io::Read;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{fmt, fs, io};

use palestre::arena::{self, MatchError, Setup, World};
use palestre::env::{ActionKind, Environment, EnvironmentError, LocalEnvironment};
use palestre::fault::Fault;
use palestre::net::{ClientError, RemoteSession};
use palestre::pbc::Program;
use palestre::vm::{Machine, TurnResult, DEFAULT_GAS_BUDGET, MEMORY_SIZE};

use clap::{Args, Parser, Subcommand};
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
    /// run turns in an isolated one cell world with no resources and seed 1
    Run {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[command(flatten)]
        options: TurnOptions,
    },
    /// run the same turns on a remote server, answering its callbacks like run
    Client {
        #[arg(value_name = "ADDR")]
        address: SocketAddr,
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[command(flatten)]
        options: TurnOptions,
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
        Command::Run { file, options } => match run_file(&file, &options) {
            Ok(faulted) => {
                if faulted {
                    return ExitCode::FAILURE;
                }
            }
            Err(error) => {
                eprintln!("{}: {error}", file.display());
                return ExitCode::FAILURE;
            }
        },
        Command::Client {
            address,
            file,
            options,
        } => match run_remote_file(address, &file, &options) {
            Ok(faulted) => {
                if faulted {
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

/// options shared by run and client, so a local and a remote output compare line for line
#[derive(Args)]
struct TurnOptions {
    /// run this many turns, each one starting from the memory left by the previous one
    #[arg(
        long,
        value_name = "N",
        default_value_t = 1,
        value_parser = clap::value_parser!(u16).range(1..)
    )]
    repeat: u16,
    /// print every SENSE, ACT and RAND callback with its answer, in order
    #[arg(long)]
    transcript: bool,
}

/// answers like the wrapped environment and keeps one line per callback
struct Recorder<'a> {
    inner: &'a mut dyn Environment,
    lines: Vec<String>,
}

impl Environment for Recorder<'_> {
    fn sense(&mut self, sensor: u8) -> Result<i64, EnvironmentError> {
        let answer = self.inner.sense(sensor);
        self.lines
            .push(format!("callback SENSE {sensor} -> {}", describe(&answer)));
        answer
    }

    fn act(&mut self, kind: ActionKind, arg: i64) -> Result<bool, EnvironmentError> {
        let answer = self.inner.act(kind, arg);
        self.lines.push(format!(
            "callback ACT {} {arg} -> {}",
            kind.as_str(),
            describe(&answer)
        ));
        answer
    }

    fn rand(&mut self) -> Result<i64, EnvironmentError> {
        let answer = self.inner.rand();
        self.lines
            .push(format!("callback RAND -> {}", describe(&answer)));
        answer
    }
}

fn describe<T: fmt::Display>(answer: &Result<T, EnvironmentError>) -> String {
    match answer {
        Ok(value) => value.to_string(),
        Err(error) => format!("error {error}"),
    }
}

/// prints each turn as soon as it ends and reports whether one of them faulted
fn run_turns(
    options: &TurnOptions,
    mut turn: impl FnMut(&[i64; MEMORY_SIZE], &mut dyn Environment) -> Result<TurnResult, RunError>,
) -> Result<bool, RunError> {
    let mut environment = LocalEnvironment::default();
    let mut memory = [0; MEMORY_SIZE];
    let mut faulted = false;
    for number in 1..=options.repeat {
        let mut recorder = Recorder {
            inner: &mut environment,
            lines: Vec::new(),
        };
        let result = turn(&memory, &mut recorder)?;
        if options.repeat > 1 {
            println!("turn {number}/{}", options.repeat);
        }
        if options.transcript {
            for line in &recorder.lines {
                println!("{line}");
            }
        }
        print_report(&result);
        faulted |= result.fault.is_some();
        memory = result.mem;
    }
    Ok(faulted)
}

fn run_remote_file(
    address: SocketAddr,
    path: &Path,
    options: &TurnOptions,
) -> Result<bool, RunError> {
    let bytes = read_program(path)?;
    let stream = TcpStream::connect(address).map_err(RunError::Io)?;
    let mut session = RemoteSession::open(stream, &bytes).map_err(RunError::Client)?;
    if options.transcript {
        // stderr keeps stdout identical to run, which has no session
        eprintln!("session {}", session.id());
    }
    run_turns(options, |memory, environment| {
        session
            .exec(memory, DEFAULT_GAS_BUDGET, environment)
            .map_err(RunError::Client)
    })
}

fn run_file(path: &Path, options: &TurnOptions) -> Result<bool, RunError> {
    let bytes = read_program(path)?;
    let program = Program::load(&bytes).map_err(RunError::Load)?;
    let mut machine = Machine::new();
    run_turns(options, |memory, environment| {
        let mut memory = *memory;
        machine
            .run_turn(&program, &mut memory, DEFAULT_GAS_BUDGET, environment)
            .map_err(RunError::Environment)
    })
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
