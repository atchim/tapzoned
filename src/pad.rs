// The pad we listen on, plus the geometry that turns a raw touchpad
// coordinate into a 0..=1 fraction of the pad.

use std::io;

use evdev::{AbsoluteAxisType, Device, PropType};

// The axis ranges that map a raw touchpad coordinate onto the 0..=1 unit
// square. `res_x` is device units per millimetre, or 0 when the pad reports
// no resolution. Owns the arithmetic so callers never touch the raw ranges.
#[derive(Clone, Copy)]
pub struct Geometry {
  min_x: f32,
  range_x: f32,
  min_y: f32,
  range_y: f32,
  res_x: f32,
}

impl Geometry {
  pub fn new(
    min_x: f32,
    range_x: f32,
    min_y: f32,
    range_y: f32,
    res_x: f32,
  ) -> Self {
    Self {
      min_x,
      range_x,
      min_y,
      range_y,
      res_x,
    }
  }

  // Map a raw `(x, y)` onto the 0..=1 unit square, clamped at the edges.
  pub fn normalize(&self, x: f32, y: f32) -> (f32, f32) {
    let nx = ((x - self.min_x) / self.range_x).clamp(0.0, 1.0);
    let ny = ((y - self.min_y) / self.range_y).clamp(0.0, 1.0);
    (nx, ny)
  }

  // The move budget, in device units, for a contact to still count as a tap:
  // `mm` millimetres when the pad reports resolution, otherwise a fraction of
  // the pad width.
  pub fn tolerance(&self, mm: f32) -> f32 {
    if self.res_x > 0.0 {
      mm * self.res_x
    } else {
      0.05 * self.range_x
    }
  }
}

pub struct Pad {
  pub device: Device,
  pub geom: Geometry,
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
  let geom = Geometry::new(
    x.minimum as f32,
    (x.maximum - x.minimum).max(1) as f32,
    y.minimum as f32,
    (y.maximum - y.minimum).max(1) as f32,
    x.resolution as f32,
  );
  Ok(Pad { device, geom })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn normalize_maps_and_clamps_to_unit_square() {
    let g = Geometry::new(0.0, 1000.0, 0.0, 1000.0, 0.0);
    assert_eq!(g.normalize(500.0, 250.0), (0.5, 0.25));
    assert_eq!(g.normalize(-100.0, 5000.0), (0.0, 1.0));
  }

  #[test]
  fn tolerance_scales_mm_by_resolution() {
    let g = Geometry::new(0.0, 1000.0, 0.0, 1000.0, 12.0);
    assert_eq!(g.tolerance(2.0), 24.0);
  }

  #[test]
  fn tolerance_falls_back_to_pad_fraction_without_resolution() {
    let g = Geometry::new(0.0, 1000.0, 0.0, 1000.0, 0.0);
    assert_eq!(g.tolerance(2.0), 50.0);
  }
}
