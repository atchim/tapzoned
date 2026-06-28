// The pad we listen on, plus the axis ranges that turn a raw coordinate into
// a 0..=1 fraction. `res_x` is device units per millimetre, or 0 when the pad
// reports no resolution.

use std::io;

use evdev::{AbsoluteAxisType, Device, PropType};

pub struct Pad {
  pub device: Device,
  pub min_x: f32,
  pub range_x: f32,
  pub min_y: f32,
  pub range_y: f32,
  pub res_x: f32,
}

// Pick the first device that looks like a clickpad: a pointer with an
// integrated button and absolute X/Y axes.
pub fn find_pad() -> Option<Device> {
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

pub fn pad_from(device: Device) -> io::Result<Pad> {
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
