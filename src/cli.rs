// The command-line interface. Parses argv into the choices that drive a run;
// later layered on top of the config file.

use clap::Parser;

use crate::click::Backend;

#[derive(Parser)]
#[command(version, about)]
pub struct Cli {
  /// Click backend: how a tap-zone click reaches the system [default: auto].
  #[arg(short, long, value_enum)]
  pub backend: Option<Backend>,

  /// Shorthand for `--backend dry-run`: log taps instead of clicking.
  #[arg(short = 'n', long, conflicts_with = "backend")]
  pub dry_run: bool,
}

impl Cli {
  // The effective backend: `-n` forces dry-run, else `--backend`, else auto.
  pub fn backend(&self) -> Backend {
    if self.dry_run {
      Backend::DryRun
    } else {
      self.backend.unwrap_or_default()
    }
  }
}
