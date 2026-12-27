// Copyright (C) 2024-2026 Dave Mollen
// From dm-Vibrato, https://github.com/davemollen/dm-Vibrato
// Modified in 2026 for the LoopPad, Copyright (C) 2026 Robert Amstadt
// SPDX-License-Identifier: GPL-3.0-only

mod delta;
mod phasor;
use {
  crate::{params::LfoShape, shared::float_ext::FloatExt},
  delta::Delta,
  phasor::Phasor,
  std::f32::consts::{PI, TAU},
};

/// What is decided once per cycle, at its start.
#[derive(Clone, Copy)]
struct Cycle {
  is_enabled: bool,
  origin: f32,
  target: f32,
}

impl Cycle {
  /// A cycle that does nothing.
  const REST: Self = Self {
    is_enabled: false,
    origin: 0.,
    target: 0.,
  };

  fn next(self, shape: LfoShape, chance: f32) -> Self {
    let is_enabled = fastrand::f32() <= chance;
    let mut next = Self { is_enabled, ..self };

    if let LfoShape::Random | LfoShape::CurvedRandom = shape {
      next.origin = self.target;
    }
    if let LfoShape::SampleAndHold | LfoShape::Random | LfoShape::CurvedRandom = shape {
      next.target = if is_enabled { fastrand::f32() } else { 0. };
    }
    next
  }

  fn value(&self, phase: f32, shape: LfoShape) -> f32 {
    match shape {
      LfoShape::SampleAndHold => self.target,
      LfoShape::Random => self.interp(phase),
      LfoShape::CurvedRandom => self.interp((1. - (phase * PI).fast_cos()) * 0.5),
      _ if !self.is_enabled => 0.,
      LfoShape::Sine => ((phase + 0.75) * TAU).fast_sin() * 0.5 + 0.5,
      LfoShape::Triangle => {
        let phase = Self::wrap(phase + 0.25);
        if phase > 0.5 {
          (phase - 0.5) * -2. + 1.
        } else {
          phase * 2.
        }
      }
      LfoShape::SawUp => 1. - phase,
      LfoShape::SawDown => phase,
      LfoShape::Rectangle => {
        if phase > 0.5 {
          1.
        } else {
          0.
        }
      }
    }
  }

  fn interp(&self, mix: f32) -> f32 {
    self.origin + (self.target - self.origin) * mix
  }

  fn wrap(x: f32) -> f32 {
    if x >= 1. {
      x - 1.
    } else {
      x
    }
  }
}

pub struct Lfo {
  phasor: Phasor,
  delta: Delta,
  current: Cycle,
  previous: Cycle,
}

impl Lfo {
  pub fn new(sample_rate: f32) -> Self {
    Self {
      phasor: Phasor::new(sample_rate),
      delta: Delta::new(),
      current: Cycle::REST,
      previous: Cycle::REST,
    }
  }

  pub fn reset(&mut self) {
    self.phasor.reset();
    self.delta.reset();
    self.current = Cycle::REST;
    self.previous = Cycle::REST;
  }

  /// Returns the LFO now, and the same LFO `lag` cycles ago. `lag` is at least 0 and less than 1,
  /// so that is never further back than the previous cycle.
  pub fn process(&mut self, freq: f32, shape: LfoShape, chance: f32, lag: f32) -> [f32; 2] {
    let phase = self.phasor.process(freq);
    // This also happens on the first sample after a reset.
    if self.delta.process(phase) < 0. {
      self.previous = self.current;
      self.current = self.current.next(shape, chance);
    }

    let lagging_phase = phase - lag;
    let lagging = if lagging_phase >= 0. {
      self.current.value(lagging_phase, shape)
    } else {
      self.previous.value(lagging_phase + 1., shape)
    };
    [self.current.value(phase, shape), lagging]
  }
}
