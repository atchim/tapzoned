// The whole tuning surface: the tap window plus the zone fractions. Loaded
// from TOML, but every field falls back to `Default`, so the file is
// optional and may be partial.

use std::path::PathBuf;

#[derive(serde::Deserialize)]
#[serde(default)]
pub struct Config {
  pub tap_max_ms: u64,
  pub move_tolerance_mm: f32,
  pub zone_height: f32,
  pub right_width: f32,
  pub middle_width: f32,
}

impl Default for Config {
  fn default() -> Self {
    Self {
      tap_max_ms: 180,
      move_tolerance_mm: 2.0,
      zone_height: 0.25,
      right_width: 0.25,
      middle_width: 0.15,
    }
  }
}

impl Config {
  // Read `$XDG_CONFIG_HOME/tapzoned/config.toml`, falling back to defaults
  // when it is absent or unparsable.
  pub fn load() -> Self {
    config_path()
      .and_then(|path| std::fs::read_to_string(path).ok())
      .and_then(|text| toml::from_str(&text).ok())
      .unwrap_or_default()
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
