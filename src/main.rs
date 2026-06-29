use clap::Parser;

use tapzoned::cli::Cli;
use tapzoned::config::Config;

fn main() {
  let cli = Cli::parse();

  // defaults < config file < CLI flags.
  let mut cfg = Config::load(cli.config.as_deref());
  cli.merge_into(&mut cfg);

  if cli.print_config {
    match cfg.to_toml() {
      Ok(text) => print!("{text}"),
      Err(err) => {
        eprintln!("tapzoned: {err}");
        std::process::exit(1);
      }
    }
    return;
  }

  if let Err(err) = tapzoned::run(cfg) {
    eprintln!("tapzoned: {err}");
    std::process::exit(1);
  }
}
