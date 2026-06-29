// The command-line interface: parses argv into overrides that layer on top
// of the config file (defaults < file < flags).

use std::path::PathBuf;

use clap::Parser;
use clap_verbosity_flag::{Verbosity, WarnLevel};

use crate::click::Backend;
use crate::config::Config;

#[derive(Parser)]
#[command(version, about)]
pub struct Cli {
  /// Click backend: how a tap-zone click reaches the system [default: auto].
  #[arg(short, long, value_enum)]
  pub backend: Option<Backend>,

  /// Shorthand for `--backend dry-run`: log taps instead of clicking.
  #[arg(short = 'n', long, conflicts_with = "backend")]
  pub dry_run: bool,

  /// Longest contact, in milliseconds, that still counts as a tap.
  #[arg(short = 't', long)]
  pub tap_max_ms: Option<u64>,

  /// Furthest a contact may drift, in millimetres, and still tap.
  #[arg(short = 'm', long)]
  pub move_tolerance_mm: Option<f64>,

  /// Height of the bottom zone band, as a fraction of pad height.
  #[arg(short = 'z', long)]
  pub zone_height: Option<f64>,

  /// Width of the right-click corner, as a fraction of pad width.
  #[arg(short = 'r', long)]
  pub right_width: Option<f64>,

  /// Width of the middle-click patch, as a fraction of pad width.
  #[arg(short = 'w', long)]
  pub middle_width: Option<f64>,

  /// Read config from this file instead of the default XDG path.
  #[arg(short = 'c', long, value_name = "PATH")]
  pub config: Option<PathBuf>,

  /// Print the resolved config (defaults < file < flags) and exit.
  #[arg(short = 'p', long)]
  pub print_config: bool,

  #[command(flatten)]
  pub verbose: Verbosity<WarnLevel>,
}

impl Cli {
  // Overlay the present flags onto `cfg`; each set flag wins. `-n` and
  // `--backend` (mutually exclusive) resolve the backend.
  pub fn merge_into(&self, cfg: &mut Config) {
    if self.dry_run {
      cfg.backend = Backend::DryRun;
    } else if let Some(backend) = self.backend {
      cfg.backend = backend;
    }
    if let Some(v) = self.tap_max_ms {
      cfg.tap_max_ms = v;
    }
    if let Some(v) = self.move_tolerance_mm {
      cfg.move_tolerance_mm = v;
    }
    if let Some(v) = self.zone_height {
      cfg.zone_height = v;
    }
    if let Some(v) = self.right_width {
      cfg.right_width = v;
    }
    if let Some(v) = self.middle_width {
      cfg.middle_width = v;
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn present_flags_override_config() {
    let cli = Cli::parse_from([
      "tapzoned",
      "--tap-max-ms",
      "250",
      "--backend",
      "xtest",
    ]);
    let mut cfg = Config {
      right_width: 0.4,
      ..Config::default()
    };
    cli.merge_into(&mut cfg);
    assert_eq!(cfg.tap_max_ms, 250); // overridden by the flag
    assert_eq!(cfg.right_width, 0.4); // no flag, left as-is
    assert!(matches!(cfg.backend, Backend::Xtest));
  }

  #[test]
  fn dry_run_flag_forces_dry_run_backend() {
    let cli = Cli::parse_from(["tapzoned", "-n"]);
    let mut cfg = Config::default();
    cli.merge_into(&mut cfg);
    assert!(matches!(cfg.backend, Backend::DryRun));
  }

  #[test]
  fn absent_flags_leave_config_untouched() {
    let cli = Cli::parse_from(["tapzoned"]);
    let mut cfg = Config {
      tap_max_ms: 99,
      ..Config::default()
    };
    cli.merge_into(&mut cfg);
    assert_eq!(cfg.tap_max_ms, 99);
    assert!(matches!(cfg.backend, Backend::Auto));
  }
}
