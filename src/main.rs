use clap::Parser;
use rdd::*;

#[derive(Clone, Parser)]
pub struct Options {}

fn main() {
    let options = Options::parse();
    println!("Hello, world!");
}
