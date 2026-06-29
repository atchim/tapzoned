use clap::Parser;

use tapzoned::cli::Cli;
use tapzoned::config::Config;

fn main() {
  let cli = Cli::parse();

  // -v/-q set the base level; RUST_LOG overrides it when present.
  env_logger::Builder::new()
    .filter_level(cli.verbose.log_level_filter())
    .parse_default_env()
    .init();

  // defaults < config file < CLI flags.
  let mut cfg = Config::load(cli.config.as_deref());
  cli.merge_into(&mut cfg);

  if cli.print_config {
    match cfg.to_toml() {
      Ok(text) => print!("{text}"),
      Err(err) => {
        log::error!("{err}");
        std::process::exit(1);
      }
    }
    return;
  }

  if let Err(err) = tapzoned::run(cfg) {
    log::error!("{err}");
    std::process::exit(1);
  }
}
