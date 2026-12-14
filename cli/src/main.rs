use clap::Parser;
use rdd_cli::Options;
use std::process::ExitCode;

fn main() -> ExitCode {
    Options::parse().run()
}
