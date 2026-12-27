// Copyright (C) 2024-2026 Dave Mollen
// From dm-Vibrato, https://github.com/davemollen/dm-Vibrato
// Modified in 2026 for the LoopPad, Copyright (C) 2026 Robert Amstadt
// SPDX-License-Identifier: GPL-3.0-only

use std::f32::consts::PI;

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum Interpolation {
  Step,
  Linear,
  Cosine,
  Cubic,
  Spline,
}

#[derive(Clone)]
pub struct DelayLine {
  buffer: Vec<f32>,
  write_pointer: usize,
  sample_rate: f32,
  wrap: usize,
  // How many samples have been written since the last reset, up to the buffer length.
  written: usize,
}

impl DelayLine {
  pub fn new(length: usize, sample_rate: f32) -> Self {
    let size = length.next_power_of_two();
    Self {
      buffer: vec![0.0; size],
      write_pointer: 0,
      sample_rate,
      wrap: size - 1,
      written: 0,
    }
  }

  /// Forget everything written so far. This runs in the audio thread when the plugin leaves
  /// bypass, so it doesn't clear the buffer (256 KB per channel at 48 kHz). Samples from before the
  /// reset read as silence instead, see `sample`.
  pub fn reset(&mut self) {
    self.written = 0;
  }

  fn sample(&self, index: usize) -> f32 {
    // 1 is the sample written last, and buffer.len() is the oldest one.
    let age = (self.write_pointer.wrapping_sub(index + 1) & self.wrap) + 1;
    if age > self.written {
      0.
    } else {
      self.buffer[index & self.wrap]
    }
  }

  pub fn read(&self, time: f32, interp: Interpolation) -> f32 {
    match interp {
      Interpolation::Step => self.step_interp(time),
      Interpolation::Linear => self.linear_interp(time),
      Interpolation::Cosine => self.cosine_interp(time),
      Interpolation::Cubic => self.cubic_interp(time),
      Interpolation::Spline => self.spline_interp(time),
    }
  }

  pub fn write(&mut self, value: f32) {
    self.buffer[self.write_pointer] = value;
    self.write_pointer = self.write_pointer + 1 & self.wrap;
    self.written = (self.written + 1).min(self.buffer.len());
  }

  fn step_interp(&self, time: f32) -> f32 {
    let read_pointer =
      (self.write_pointer + self.buffer.len()) as f32 - (self.mstosamps(time) - 0.5).max(1.);
    let index = read_pointer.trunc() as usize;

    self.sample(index)
  }

  fn linear_interp(&self, time: f32) -> f32 {
    let read_pointer =
      (self.write_pointer + self.buffer.len()) as f32 - self.mstosamps(time).max(1.);
    let rounded_read_pointer = read_pointer.trunc();
    let mix = read_pointer - rounded_read_pointer;
    let index = rounded_read_pointer as usize;

    let x = self.sample(index);
    let y = self.sample(index + 1);
    x + (y - x) * mix
  }

  fn cosine_interp(&self, time: f32) -> f32 {
    let read_pointer =
      (self.write_pointer + self.buffer.len()) as f32 - self.mstosamps(time).max(1.);
    let rounded_read_pointer = read_pointer.trunc();
    let mix = read_pointer - rounded_read_pointer;
    let index = rounded_read_pointer as usize;

    let cosine_mix = (1. - (mix * PI).cos()) / 2.;
    let x = self.sample(index);
    let y = self.sample(index + 1);
    x + (y - x) * cosine_mix
  }

  fn cubic_interp(&self, time: f32) -> f32 {
    let read_pointer =
      (self.write_pointer + self.buffer.len()) as f32 - self.mstosamps(time).max(2.);
    let rounded_read_pointer = read_pointer.trunc();
    let mix = read_pointer - rounded_read_pointer;
    let index = rounded_read_pointer as usize;

    let w = self.sample(index);
    let x = self.sample(index + 1);
    let y = self.sample(index + 2);
    let z = self.sample(index + 3);

    let a1 = 1. + mix;
    let aa = mix * a1;
    let b = 1. - mix;
    let b1 = 2. - mix;
    let bb = b * b1;
    let fw = -0.1666667 * bb * mix;
    let fx = 0.5 * bb * a1;
    let fy = 0.5 * aa * b1;
    let fz = -0.1666667 * aa * b;
    w * fw + x * fx + y * fy + z * fz
  }

  fn spline_interp(&self, time: f32) -> f32 {
    let read_pointer =
      (self.write_pointer + self.buffer.len()) as f32 - self.mstosamps(time).max(2.);
    let rounded_read_pointer = read_pointer.trunc();
    let mix = read_pointer - rounded_read_pointer;
    let index = rounded_read_pointer as usize;

    let w = self.sample(index);
    let x = self.sample(index + 1);
    let y = self.sample(index + 2);
    let z = self.sample(index + 3);

    let c0 = x;
    let c1 = (0.5) * (y - w);
    let c2 = w - (2.5) * x + y + y - (0.5) * z;
    let c3 = (0.5) * (z - w) + (1.5) * (x - y);
    ((c3 * mix + c2) * mix + c1) * mix + c0
  }

  fn mstosamps(&self, time: f32) -> f32 {
    time * 0.001 * self.sample_rate
  }
}

#[cfg(test)]
mod tests {
  use super::{DelayLine, Interpolation};

  // At 1000 Hz a millisecond is a sample.
  fn filled(length: usize) -> DelayLine {
    let mut delay_line = DelayLine::new(length, 1000.);
    for i in 0..length * 3 {
      delay_line.write(i as f32 + 1.);
    }
    delay_line
  }

  #[test]
  fn reads_the_whole_buffer() {
    let delay_line = filled(16);
    for time in 1..=16 {
      assert_eq!(delay_line.read(time as f32, Interpolation::Step), 49. - time as f32);
    }
  }

  #[test]
  fn is_silent_before_the_reset() {
    let mut delay_line = filled(16);
    delay_line.reset();
    for written in 0..16 {
      for time in 1..=16 {
        let expected = if time <= written { 1. } else { 0. };
        assert_eq!(delay_line.read(time as f32, Interpolation::Step), expected);
      }
      delay_line.write(1.);
    }
  }
}
