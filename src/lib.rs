// tapzoned — turn a single-finger touchpad tap into a left, right, or middle
// click chosen by where the finger lands, mirroring libinput's `button_areas`
// but on a tap instead of a physical press.
//
// SEE: <https://wayland.freedesktop.org/libinput/doc/latest/clickpad-softbuttons.html>

use std::error::Error;
use std::io;
use std::time::{Duration, Instant};

use evdev::{AbsoluteAxisType, InputEventKind, Key};

pub mod click;
pub mod config;
pub mod pad;
pub mod zone;

use click::make_clicker;
use config::Config;
use pad::{find_pad, pad_from};

pub type Fallible<T> = Result<T, Box<dyn Error>>;

// Event loop
// ----------

pub fn run() -> Fallible<()> {
  let dry_run = std::env::args().any(|arg| arg == "--dry-run" || arg == "-n");

  let cfg = Config::load();
  let mut pad = pad_from(find_pad().ok_or_else(|| {
    io::Error::new(io::ErrorKind::NotFound, "no clickpad touchpad found")
  })?)?;
  let mut clicker = make_clicker(dry_run)?;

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
              clicker.click(zone::resolve(&cfg, nx, ny))?;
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
