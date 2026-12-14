use rdd_cli::Options;
use std::process::ExitCode;

fn main() -> ExitCode {
    Options::parse_args().run()
}
