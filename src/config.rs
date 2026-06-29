// The whole tuning surface: the click backend, the tap window, and the zone
// fractions. Loaded from TOML, but every field falls back to `Default`, so
// the file is optional and may be partial.

use std::path::{Path, PathBuf};

use crate::click::Backend;
use crate::Fallible;

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Config {
  pub backend: Backend,
  pub tap_max_ms: u64,
  pub move_tolerance_mm: f64,
  pub zone_height: f64,
  pub right_width: f64,
  pub middle_width: f64,
}

impl Default for Config {
  fn default() -> Self {
    Self {
      backend: Backend::Auto,
      tap_max_ms: 180,
      move_tolerance_mm: 2.0,
      zone_height: 0.25,
      right_width: 0.25,
      middle_width: 0.15,
    }
  }
}

impl Config {
  // Load from `path`, or `$XDG_CONFIG_HOME/tapzoned/config.toml` when None.
  // Loading is resilient: a missing or unparsable file is logged and the
  // chain falls back to defaults rather than aborting. An absent default file
  // is the normal zero-config case (debug); anything else is a warning.
  pub fn load(path: Option<&Path>) -> Self {
    let (path, explicit) = match path {
      Some(p) => (p.to_path_buf(), true),
      None => match config_path() {
        Some(p) => (p, false),
        None => return Self::default(),
      },
    };

    let text = match std::fs::read_to_string(&path) {
      Ok(text) => text,
      Err(err) => {
        let msg = format!("config {}: {err}; using defaults", path.display());
        if explicit {
          log::warn!("{msg}");
        } else {
          log::debug!("{msg}");
        }
        return Self::default();
      }
    };

    toml::from_str(&text).unwrap_or_else(|err| {
      log::warn!("config {}: {err}; using defaults", path.display());
      Self::default()
    })
  }

  // Serialize the resolved config back to TOML, for `--print-config`.
  pub fn to_toml(&self) -> Fallible<String> {
    Ok(toml::to_string_pretty(self)?)
  }
}

fn config_path() -> Option<PathBuf> {
  let base = std::env::var_os("XDG_CONFIG_HOME")
    .map(PathBuf::from)
    .or_else(|| {
      std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"))
    })?;
  Some(base.join("tapzoned").join("config.toml"))
}
