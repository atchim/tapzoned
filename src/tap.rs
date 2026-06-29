// The Contact state machine. It observes touchpad events and, when a contact
// proves to be a single-finger tap — brief, still, and single — returns the
// Button its landing point resolves to. Everything that decides "was that a
// tap, and where?" lives behind `observe`.

use std::time::{Duration, SystemTime};

use evdev::{AbsoluteAxisType, InputEvent, InputEventKind, Key};

use crate::config::Config;
use crate::pad::Geometry;
use crate::zone::{self, Button};

pub struct TapRecognizer {
  geom: Geometry,
  cfg: Config,
  tap_max: Duration,
  tolerance: f32,

  // Per-contact candidate-tap state.
  x: f32,
  y: f32,
  start_x: f32,
  start_y: f32,
  down_at: Option<SystemTime>,
  moved: bool,
  multi: bool,
}

impl TapRecognizer {
  pub fn new(geom: Geometry, cfg: Config) -> Self {
    let tap_max = Duration::from_millis(cfg.tap_max_ms);
    let tolerance = geom.tolerance(cfg.move_tolerance_mm as f32);
    Self {
      geom,
      cfg,
      tap_max,
      tolerance,
      x: 0.0,
      y: 0.0,
      start_x: 0.0,
      start_y: 0.0,
      down_at: None,
      moved: false,
      multi: false,
    }
  }

  // Feed one event. Returns the Button to click when a contact has just
  // lifted as a valid tap-zone click, and None for every other event.
  pub fn observe(&mut self, event: &InputEvent) -> Option<Button> {
    match event.kind() {
      InputEventKind::AbsAxis(axis) => {
        if axis == AbsoluteAxisType::ABS_X {
          self.x = event.value() as f32;
          if (self.x - self.start_x).abs() > self.tolerance {
            self.moved = true;
          }
        } else if axis == AbsoluteAxisType::ABS_Y {
          self.y = event.value() as f32;
          if (self.y - self.start_y).abs() > self.tolerance {
            self.moved = true;
          }
        }
        None
      }

      // NOTE: a frame may deliver BTN_TOUCH before its ABS_X/ABS_Y, so the
      //       start point can lag one contact; harmless for a still tap.
      InputEventKind::Key(key) if key == Key::BTN_TOUCH => {
        if event.value() == 1 {
          // Contact down: arm a fresh candidate tap.
          self.down_at = Some(event.timestamp());
          self.start_x = self.x;
          self.start_y = self.y;
          self.moved = false;
          self.multi = false;
          None
        } else if let Some(down) = self.down_at.take() {
          // Contact up: fire if it stayed single, brief, and still. Timing is
          // measured from the kernel event timestamps, not the wall clock, so
          // it tracks the real gesture and stays immune to processing lag.
          let held = event
            .timestamp()
            .duration_since(down)
            .unwrap_or(Duration::ZERO);
          if held <= self.tap_max && !self.moved && !self.multi {
            let (nx, ny) = self.geom.normalize(self.x, self.y);
            Some(zone::resolve(&self.cfg, nx, ny))
          } else {
            None
          }
        } else {
          None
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
        self.multi = true;
        None
      }

      _ => None,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use evdev::EventType;

  // A pad spanning 0..=1000 on both axes with no reported resolution, so the
  // move tolerance falls back to 0.05 * 1000 = 50 units.
  fn unit_geom() -> Geometry {
    Geometry::new(0.0, 1000.0, 0.0, 1000.0, 0.0)
  }

  fn abs(axis: AbsoluteAxisType, value: i32) -> InputEvent {
    InputEvent::new(EventType::ABSOLUTE, axis.0, value)
  }

  fn key(code: Key, value: i32) -> InputEvent {
    InputEvent::new(EventType::KEY, code.0, value)
  }

  // Re-stamp an event's `timeval`, so a test can set the gap between a
  // contact's touch-down and touch-up.
  fn at(event: InputEvent, offset: Duration) -> InputEvent {
    let mut raw: libc::input_event = *event.as_ref();
    raw.time = libc::timeval {
      tv_sec: offset.as_secs() as libc::time_t,
      tv_usec: i64::from(offset.subsec_micros()) as libc::suseconds_t,
    };
    raw.into()
  }

  // Replay a sequence, returning the last Button the recognizer fired.
  fn replay(rec: &mut TapRecognizer, events: &[InputEvent]) -> Option<Button> {
    let mut fired = None;
    for event in events {
      if let Some(button) = rec.observe(event) {
        fired = Some(button);
      }
    }
    fired
  }

  // A still single-finger tap that lands at raw `(x, y)`.
  fn tap_at(x: i32, y: i32) -> [InputEvent; 4] {
    [
      abs(AbsoluteAxisType::ABS_X, x),
      abs(AbsoluteAxisType::ABS_Y, y),
      key(Key::BTN_TOUCH, 1),
      key(Key::BTN_TOUCH, 0),
    ]
  }

  #[test]
  fn still_tap_in_corner_fires_right() {
    let mut rec = TapRecognizer::new(unit_geom(), Config::default());
    let fired = replay(&mut rec, &tap_at(950, 950));
    assert!(matches!(fired, Some(Button::Right)));
  }

  #[test]
  fn still_tap_in_upper_pad_fires_left() {
    let mut rec = TapRecognizer::new(unit_geom(), Config::default());
    let fired = replay(&mut rec, &tap_at(950, 100));
    assert!(matches!(fired, Some(Button::Left)));
  }

  #[test]
  fn still_tap_in_bottom_center_fires_middle() {
    let mut rec = TapRecognizer::new(unit_geom(), Config::default());
    let fired = replay(&mut rec, &tap_at(500, 950));
    assert!(matches!(fired, Some(Button::Middle)));
  }

  #[test]
  fn contact_that_moves_past_tolerance_does_not_fire() {
    let mut rec = TapRecognizer::new(unit_geom(), Config::default());
    let events = [
      abs(AbsoluteAxisType::ABS_X, 900),
      abs(AbsoluteAxisType::ABS_Y, 950),
      key(Key::BTN_TOUCH, 1),
      abs(AbsoluteAxisType::ABS_X, 980), // 80 units > 50 tolerance
      key(Key::BTN_TOUCH, 0),
    ];
    assert!(replay(&mut rec, &events).is_none());
  }

  #[test]
  fn second_finger_disqualifies_the_tap() {
    let mut rec = TapRecognizer::new(unit_geom(), Config::default());
    let events = [
      abs(AbsoluteAxisType::ABS_X, 950),
      abs(AbsoluteAxisType::ABS_Y, 950),
      key(Key::BTN_TOUCH, 1),
      key(Key::BTN_TOOL_DOUBLETAP, 1),
      key(Key::BTN_TOUCH, 0),
    ];
    assert!(replay(&mut rec, &events).is_none());
  }

  #[test]
  fn contact_within_tap_max_fires() {
    let mut rec = TapRecognizer::new(unit_geom(), Config::default());
    // Default tap_max is 180 ms; lift after 100.
    let events = [
      abs(AbsoluteAxisType::ABS_X, 950),
      abs(AbsoluteAxisType::ABS_Y, 950),
      at(key(Key::BTN_TOUCH, 1), Duration::ZERO),
      at(key(Key::BTN_TOUCH, 0), Duration::from_millis(100)),
    ];
    assert!(matches!(replay(&mut rec, &events), Some(Button::Right)));
  }

  #[test]
  fn contact_held_past_tap_max_does_not_fire() {
    let mut rec = TapRecognizer::new(unit_geom(), Config::default());
    // Hold for a full second, well past the 180 ms window.
    let events = [
      abs(AbsoluteAxisType::ABS_X, 950),
      abs(AbsoluteAxisType::ABS_Y, 950),
      at(key(Key::BTN_TOUCH, 1), Duration::ZERO),
      at(key(Key::BTN_TOUCH, 0), Duration::from_secs(1)),
    ];
    assert!(replay(&mut rec, &events).is_none());
  }
}
