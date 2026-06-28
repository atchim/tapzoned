// The pointer button a tap resolves to, plus the geometry that maps a
// normalized landing point to one.

use evdev::Key;

use crate::config::Config;

// The pointer button a tap resolves to, kept backend-neutral: uinput speaks
// `BTN_*` codes, XTEST speaks 1/2/3, and the two disagree on order.
#[derive(Clone, Copy)]
pub enum Button {
  Left,
  Right,
  Middle,
}

impl Button {
  pub fn evdev(self) -> Key {
    match self {
      Button::Left => Key::BTN_LEFT,
      Button::Right => Key::BTN_RIGHT,
      Button::Middle => Key::BTN_MIDDLE,
    }
  }

  pub fn x11(self) -> u8 {
    match self {
      Button::Left => 1,
      Button::Middle => 2,
      Button::Right => 3,
    }
  }

  pub fn name(self) -> &'static str {
    match self {
      Button::Left => "left",
      Button::Right => "right",
      Button::Middle => "middle",
    }
  }
}

// The button a tap at the normalized point `(nx, ny)` fires. `ny` grows
// downward, so the right/middle band sits at the high-`ny` edge; everything
// else — including the whole upper pad — is a left click.
pub fn resolve(cfg: &Config, nx: f32, ny: f32) -> Button {
  if ny >= 1.0 - cfg.zone_height {
    if nx >= 1.0 - cfg.right_width {
      return Button::Right;
    }
    if (nx - 0.5).abs() <= cfg.middle_width / 2.0 {
      return Button::Middle;
    }
  }
  Button::Left
}
