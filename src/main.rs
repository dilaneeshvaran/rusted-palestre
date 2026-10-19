#![forbid(unsafe_code)]

use std::net::SocketAddr;
use std::path::PathBuf;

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
    /// parse the address for the remote execution server
    Exec {
        #[arg(long, value_name = "ADDR")]
        listen: SocketAddr,
    },
    /// parse the path for a local PBC execution
    Run {
        #[arg(value_name = "FILE")]
        file: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Exec { listen } => {
            println!("Parsed exec --listen {listen}. The server is not implemented yet.");
        }
        Command::Run { file } => {
            println!(
                "Parsed run {}. Local execution is not implemented yet.",
                file.display()
            );
        }
    }
}
