// Copyright (C) 2024-2026 Dave Mollen
// From dm-Vibrato, https://github.com/davemollen/dm-Vibrato
// Modified in 2026 for the LoopPad, Copyright (C) 2026 Robert Amstadt
// SPDX-License-Identifier: GPL-3.0-only

mod smooth;
pub use smooth::{LinearSmooth, Smoother};
use {crate::{MAX_DEPTH, MAX_LAG}, smooth::LogarithmicSmooth};

#[derive(Clone, Copy)]
pub enum LfoShape {
  Sine,
  Triangle,
  SawUp,
  SawDown,
  Rectangle,
  SampleAndHold,
  Random,
  CurvedRandom,
}

pub struct Params {
  pub freq: LogarithmicSmooth,
  pub depth: f32,
  pub shape: LfoShape,
  pub chance: f32,
  /// How far the right LFO runs behind the left one, in cycles.
  pub lag: LinearSmooth,
  /// One per channel.
  pub time: [LinearSmooth; 2],
  is_initialized: bool,
}

impl Params {
  pub fn new(sample_rate: f32) -> Self {
    Self {
      freq: LogarithmicSmooth::new(sample_rate, 0.25),
      depth: 0.,
      shape: LfoShape::Sine,
      chance: 0.,
      lag: LinearSmooth::new(sample_rate, 4.),
      time: [0, 1].map(|_| LinearSmooth::new(sample_rate, 30.)),
      is_initialized: false,
    }
  }

  pub fn reset(&mut self) {
    self.is_initialized = false;
  }

  pub fn set(&mut self, freq: f32, depth: f32, shape: i32, chance: f32, spread: f32) {
    let lag = spread.clamp(0., 1.) * MAX_LAG;
    self.depth = depth * depth * MAX_DEPTH;
    self.shape = match shape {
      0 => LfoShape::Sine,
      1 => LfoShape::Triangle,
      2 => LfoShape::SawUp,
      3 => LfoShape::SawDown,
      4 => LfoShape::Rectangle,
      5 => LfoShape::SampleAndHold,
      6 => LfoShape::Random,
      7 => LfoShape::CurvedRandom,
      // Not a panic: this runs in the audio thread, where that would take the host down.
      _ => LfoShape::Sine,
    };
    self.chance = chance;

    if self.is_initialized {
      self.freq.set_target(freq);
      self.lag.set_target(lag);
    } else {
      self.freq.reset(freq);
      self.lag.reset(lag);
      self.is_initialized = true;
    }
  }
}
