// tapzoned — turn a single-finger touchpad tap into a left, right, or middle
// click chosen by where the finger lands, mirroring libinput's `button_areas`
// but on a tap instead of a physical press.
//
// SEE: <https://wayland.freedesktop.org/libinput/doc/latest/clickpad-softbuttons.html>

use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use evdev::{
  uinput::{VirtualDevice, VirtualDeviceBuilder},
  AbsoluteAxisType, AttributeSet, Device, EventType, InputEvent,
  InputEventKind, Key, PropType, RelativeAxisType,
};

// Config
// ------
// The whole tuning surface: the tap window plus the zone fractions. Loaded
// from TOML, but every field falls back to `Default`, so the file is
// optional and may be partial.

#[derive(serde::Deserialize)]
#[serde(default)]
struct Config {
  tap_max_ms: u64,
  move_tolerance_mm: f32,
  zone_height: f32,
  right_width: f32,
  middle_width: f32,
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
  // when it is absent or unparseable.
  fn load() -> Self {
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

// Touchpad
// --------
// The pad we listen on, plus the axis ranges that turn a raw coordinate into
// a 0..=1 fraction. `res_x` is device units per millimetre, or 0 when the pad
// reports no resolution.

struct Pad {
  device: Device,
  min_x: f32,
  range_x: f32,
  min_y: f32,
  range_y: f32,
  res_x: f32,
}

// Pick the first device that looks like a clickpad: a pointer with an
// integrated button and absolute X/Y axes.
fn find_pad() -> Option<Device> {
  evdev::enumerate().map(|(_path, dev)| dev).find(|dev| {
    let props = dev.properties();
    let clickpad =
      props.contains(PropType::POINTER) && props.contains(PropType::BUTTONPAD);
    let has_xy = dev.supported_absolute_axes().is_some_and(|axes| {
      axes.contains(AbsoluteAxisType::ABS_X)
        && axes.contains(AbsoluteAxisType::ABS_Y)
    });
    clickpad && has_xy
  })
}

fn pad_from(device: Device) -> io::Result<Pad> {
  let abs = device.get_abs_state()?;
  let x = abs[AbsoluteAxisType::ABS_X.0 as usize];
  let y = abs[AbsoluteAxisType::ABS_Y.0 as usize];
  Ok(Pad {
    min_x: x.minimum as f32,
    range_x: (x.maximum - x.minimum).max(1) as f32,
    min_y: y.minimum as f32,
    range_y: (y.maximum - y.minimum).max(1) as f32,
    res_x: x.resolution as f32,
    device,
  })
}

// Zones
// -----

// The button a tap at the normalized point `(nx, ny)` should fire. `ny` grows
// downward, so the right/middle band sits at the high-`ny` edge; everything
// else — including the whole upper pad — is a left click.
fn zone(cfg: &Config, nx: f32, ny: f32) -> Key {
  if ny >= 1.0 - cfg.zone_height {
    if nx >= 1.0 - cfg.right_width {
      return Key::BTN_RIGHT;
    }
    if (nx - 0.5).abs() <= cfg.middle_width / 2.0 {
      return Key::BTN_MIDDLE;
    }
  }
  Key::BTN_LEFT
}

// Clicker
// -------

// A uinput pointer that only ever clicks. It advertises relative axes it
// never emits so libinput classifies it as a mouse and lets the buttons
// through; a button-only node would be ignored.
fn build_clicker() -> io::Result<VirtualDevice> {
  let mut keys = AttributeSet::<Key>::new();
  keys.insert(Key::BTN_LEFT);
  keys.insert(Key::BTN_RIGHT);
  keys.insert(Key::BTN_MIDDLE);

  let mut axes = AttributeSet::<RelativeAxisType>::new();
  axes.insert(RelativeAxisType::REL_X);
  axes.insert(RelativeAxisType::REL_Y);

  VirtualDeviceBuilder::new()?
    .name("tapzoned")
    .with_keys(&keys)?
    .with_relative_axes(&axes)?
    .build()
}

fn click(clicker: &mut VirtualDevice, button: Key) -> io::Result<()> {
  clicker.emit(&[InputEvent::new(EventType::KEY, button.0, 1)])?;
  clicker.emit(&[InputEvent::new(EventType::KEY, button.0, 0)])?;
  Ok(())
}

// Event loop
// ----------

fn run() -> io::Result<()> {
  let cfg = Config::load();
  let mut pad = pad_from(find_pad().ok_or_else(|| {
    io::Error::new(io::ErrorKind::NotFound, "no clickpad touchpad found")
  })?)?;
  let mut clicker = build_clicker()?;

  let tap_max = Duration::from_millis(cfg.tap_max_ms);
  let tolerance = if pad.res_x > 0.0 {
    cfg.move_tolerance_mm * pad.res_x
  } else {
    0.05 * pad.range_x
  };

  // Per-contact candidate-tap state.
  let (mut x, mut y) = (0.0_f32, 0.0_f32);
  let (mut start_x, mut start_y) = (0.0_f32, 0.0_f32);
  let mut down_at: Option<Instant> = None;
  let mut moved = false;
  let mut multi = false;

  loop {
    for event in pad.device.fetch_events()? {
      match event.kind() {
        InputEventKind::AbsAxis(axis) => {
          if axis == AbsoluteAxisType::ABS_X {
            x = event.value() as f32;
            if (x - start_x).abs() > tolerance {
              moved = true;
            }
          } else if axis == AbsoluteAxisType::ABS_Y {
            y = event.value() as f32;
            if (y - start_y).abs() > tolerance {
              moved = true;
            }
          }
        }

        // NOTE: a frame may deliver BTN_TOUCH before its ABS_X/ABS_Y, so the
        //       start point can lag one contact; harmless for a still tap.
        InputEventKind::Key(key) if key == Key::BTN_TOUCH => {
          if event.value() == 1 {
            // Contact down: arm a fresh candidate tap.
            down_at = Some(Instant::now());
            start_x = x;
            start_y = y;
            moved = false;
            multi = false;
          } else if let Some(down) = down_at.take() {
            // Contact up: fire if it stayed single, brief, and still.
            if down.elapsed() <= tap_max && !moved && !multi {
              let nx = ((x - pad.min_x) / pad.range_x).clamp(0.0, 1.0);
              let ny = ((y - pad.min_y) / pad.range_y).clamp(0.0, 1.0);
              click(&mut clicker, zone(&cfg, nx, ny))?;
            }
          }
        }

        // A second finger disqualifies the contact: that is a scroll or a
        // gesture, which libinput still owns.
        InputEventKind::Key(key)
          if event.value() == 1
            && (key == Key::BTN_TOOL_DOUBLETAP
              || key == Key::BTN_TOOL_TRIPLETAP
              || key == Key::BTN_TOOL_QUADTAP) =>
        {
          multi = true;
        }

        _ => {}
      }
    }
  }
}

fn main() {
  if let Err(err) = run() {
    eprintln!("tapzoned: {err}");
    std::process::exit(1);
  }
}
