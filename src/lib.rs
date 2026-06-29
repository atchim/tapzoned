// tapzoned — turn a single-finger touchpad tap into a left, right, or middle
// click chosen by where the finger lands, mirroring libinput's `button_areas`
// but on a tap instead of a physical press.
//
// SEE: <https://wayland.freedesktop.org/libinput/doc/latest/clickpad-softbuttons.html>

use std::error::Error;
use std::io;

pub mod cli;
pub mod click;
pub mod config;
pub mod pad;
pub mod tap;
pub mod zone;

use click::make_clicker;
use config::Config;
use pad::{find_pad, pad_from};
use tap::TapRecognizer;

pub type Fallible<T> = Result<T, Box<dyn Error>>;

// Event loop
// ----------
// Read the pad passively and forward every event to the recognizer; when it
// reports a tap, deliver the click. libinput keeps owning motion and scroll.

pub fn run(cfg: Config) -> Fallible<()> {
  let device = find_pad().ok_or_else(|| {
    io::Error::new(io::ErrorKind::NotFound, "no clickpad touchpad found")
  })?;
  log::info!("listening on {}", device.name().unwrap_or("touchpad"));
  let mut pad = pad_from(device)?;
  let mut clicker = make_clicker(cfg.backend)?;
  let mut recognizer = TapRecognizer::new(pad.geom, cfg);

  loop {
    for event in pad.device.fetch_events()? {
      if let Some(button) = recognizer.observe(&event) {
        clicker.click(button)?;
      }
    }
  }
}
