use std::io::{self, Write};

use clap::Parser;

#[derive(Parser)]
#[command(version, about = "Print a greeting to standard output")]
struct Cli;

fn main() -> io::Result<()> {
    Cli::parse();
    writeln!(io::stdout(), "{}", seed_core::greeting())
}
