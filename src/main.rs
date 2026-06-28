// tapzoned — turn a single-finger touchpad tap into a left, right, or middle
// click chosen by where the finger lands, mirroring libinput's `button_areas`
// but on a tap instead of a physical press.
//
// SEE: <https://wayland.freedesktop.org/libinput/doc/latest/clickpad-softbuttons.html>

use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use evdev::{
  uinput::{VirtualDevice, VirtualDeviceBuilder},
  AbsoluteAxisType, AttributeSet, Device, EventType, InputEvent,
  InputEventKind, Key, PropType, RelativeAxisType,
};

type Fallible<T> = Result<T, Box<dyn Error>>;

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

// Buttons and zones
// -----------------

// The pointer button a tap resolves to, kept backend-neutral: uinput speaks
// `BTN_*` codes, XTEST speaks 1/2/3, and the two disagree on order.
#[derive(Clone, Copy)]
enum Button {
  Left,
  Right,
  Middle,
}

impl Button {
  fn evdev(self) -> Key {
    match self {
      Button::Left => Key::BTN_LEFT,
      Button::Right => Key::BTN_RIGHT,
      Button::Middle => Key::BTN_MIDDLE,
    }
  }

  fn x11(self) -> u8 {
    match self {
      Button::Left => 1,
      Button::Middle => 2,
      Button::Right => 3,
    }
  }

  fn name(self) -> &'static str {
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
fn zone(cfg: &Config, nx: f32, ny: f32) -> Button {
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

// Clickers
// --------
// Three ways to deliver the click: XTEST when an X server is reachable, a
// uinput virtual mouse otherwise, and a dry run that only logs — enough to
// check zones with no injection privileges at all.

trait Clicker {
  fn click(&mut self, button: Button) -> Fallible<()>;
}

// `--dry-run` always wins; otherwise XTEST under X11, falling back to a
// uinput virtual pointer when there is no display.
fn make_clicker(dry_run: bool) -> Fallible<Box<dyn Clicker>> {
  if dry_run {
    Ok(Box::new(DryRun))
  } else if std::env::var_os("DISPLAY").is_some() {
    Ok(Box::new(Xtest::new()?))
  } else {
    Ok(Box::new(Uinput::new()?))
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

// Event loop
// ----------

fn run() -> Fallible<()> {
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
              clicker.click(zone(&cfg, nx, ny))?;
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
