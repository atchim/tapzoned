use clap::Parser;

use tapzoned::cli::Cli;

fn main() {
  let cli = Cli::parse();
  if let Err(err) = tapzoned::run(cli.backend()) {
    eprintln!("tapzoned: {err}");
    std::process::exit(1);
  }
}
