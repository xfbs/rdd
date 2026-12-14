use clap::Parser;
use rdd_cli::*;

fn main() {
    let options = Options::parse();
    options.run();
}
