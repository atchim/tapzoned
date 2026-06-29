// Three ways to deliver the click: XTEST when an X server is reachable, a
// uinput virtual mouse otherwise, and a dry run that only logs — enough to
// check zones with no injection privileges at all.

use std::io;

use clap::ValueEnum;
use evdev::{
  uinput::{VirtualDevice, VirtualDeviceBuilder},
  AttributeSet, EventType, InputEvent, Key, RelativeAxisType,
};

use crate::zone::Button;
use crate::Fallible;

pub trait Clicker {
  fn click(&mut self, button: Button) -> Fallible<()>;
}

/// Which click backend delivers the synthesized button.
#[derive(
  Clone, Copy, Debug, Default, ValueEnum, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Backend {
  /// XTEST under X11, uinput otherwise.
  #[default]
  Auto,
  /// X11 XTEST fake button; needs a reachable X server.
  Xtest,
  /// uinput virtual pointer; needs the uinput module and access to it.
  Uinput,
  /// Log taps instead of clicking; needs no injection privileges.
  DryRun,
}

// Resolve the chosen backend and build it. `Auto` picks XTEST under X11 and
// uinput otherwise; an explicit backend that cannot initialize is a hard
// error — only `Auto` ever falls back.
pub fn make_clicker(backend: Backend) -> Fallible<Box<dyn Clicker>> {
  match backend {
    Backend::DryRun => Ok(Box::new(DryRun)),
    Backend::Xtest => Ok(Box::new(Xtest::new()?)),
    Backend::Uinput => Ok(Box::new(Uinput::new()?)),
    Backend::Auto => {
      if std::env::var_os("DISPLAY").is_some() {
        log::debug!("auto-selected xtest (DISPLAY set)");
        Ok(Box::new(Xtest::new()?))
      } else {
        log::debug!("auto-selected uinput (no DISPLAY)");
        Ok(Box::new(Uinput::new()?))
      }
    }
  }
}

struct DryRun;

impl Clicker for DryRun {
  fn click(&mut self, button: Button) -> Fallible<()> {
    println!("tap → {}", button.name());
    Ok(())
  }
}

struct Uinput(VirtualDevice);

impl Uinput {
  // A virtual pointer that only clicks. It advertises relative axes it never
  // emits so libinput classifies it as a mouse and passes the buttons
  // through; a button-only node would be ignored.
  fn new() -> io::Result<Self> {
    let mut keys = AttributeSet::<Key>::new();
    keys.insert(Key::BTN_LEFT);
    keys.insert(Key::BTN_RIGHT);
    keys.insert(Key::BTN_MIDDLE);

    let mut axes = AttributeSet::<RelativeAxisType>::new();
    axes.insert(RelativeAxisType::REL_X);
    axes.insert(RelativeAxisType::REL_Y);

    let device = VirtualDeviceBuilder::new()?
      .name("tapzoned")
      .with_keys(&keys)?
      .with_relative_axes(&axes)?
      .build()?;
    Ok(Self(device))
  }
}

impl Clicker for Uinput {
  fn click(&mut self, button: Button) -> Fallible<()> {
    let code = button.evdev().0;
    self.0.emit(&[InputEvent::new(EventType::KEY, code, 1)])?;
    self.0.emit(&[InputEvent::new(EventType::KEY, code, 0)])?;
    Ok(())
  }
}

struct Xtest {
  conn: x11rb::rust_connection::RustConnection,
  root: x11rb::protocol::xproto::Window,
}

impl Xtest {
  fn new() -> Fallible<Self> {
    use x11rb::connection::Connection as _;
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    Ok(Self { conn, root })
  }
}

impl Clicker for Xtest {
  fn click(&mut self, button: Button) -> Fallible<()> {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT};
    use x11rb::protocol::xtest::ConnectionExt as _;

    let detail = button.x11();
    let time = x11rb::CURRENT_TIME;
    let edges = [BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT];
    for edge in edges {
      self
        .conn
        .xtest_fake_input(edge, detail, time, self.root, 0, 0, 0)?
        .ignore_error();
    }
    self.conn.flush()?;
    Ok(())
  }
}
