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
  // A missing or unparsable file falls back to defaults.
  pub fn load(path: Option<&Path>) -> Self {
    let path = path.map(Path::to_path_buf).or_else(config_path);
    path
      .and_then(|path| std::fs::read_to_string(path).ok())
      .and_then(|text| toml::from_str(&text).ok())
      .unwrap_or_default()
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
