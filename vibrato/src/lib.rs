// Copyright (C) 2024-2026 Dave Mollen
// From dm-Vibrato, https://github.com/davemollen/dm-Vibrato
// Modified in 2026 for the LoopPad, Copyright (C) 2026 Robert Amstadt
// SPDX-License-Identifier: GPL-3.0-only

mod bypass;
mod delay_line;
mod lfo;
mod params;
mod shared {
  pub mod float_ext;
  pub mod macros;
}
pub use {bypass::Bypass, params::Params};
use {
  delay_line::{DelayLine, Interpolation},
  lfo::Lfo,
  params::Smoother,
};

pub const MIN_LFO_FREQ: f32 = 0.1;
const MAX_DEPTH: f32 = 100.;
const DEPTH_OFFSET: f32 = 2.;
// Half a cycle: the sides bend in opposite directions.
const MAX_LAG: f32 = 0.5;

pub struct Vibrato {
  delay_lines: [DelayLine; 2],
  lfo: Lfo,
}

impl Vibrato {
  pub fn new(sample_rate: f32) -> Self {
    Self {
      delay_lines: [0, 1].map(|_| {
        DelayLine::new(
          ((MIN_LFO_FREQ.recip() * MAX_DEPTH + DEPTH_OFFSET) / 1000. * sample_rate) as usize,
          sample_rate,
        )
      }),
      lfo: Lfo::new(sample_rate),
    }
  }

  pub fn reset(&mut self) {
    self.delay_lines.iter_mut().for_each(DelayLine::reset);
    self.lfo.reset();
  }

  /// Both channels share one LFO, also with the random shapes. Spread makes the right one lag.
  pub fn process(&mut self, input: [f32; 2], params: &mut Params) -> [f32; 2] {
    let Params {
      shape,
      chance,
      depth,
      ..
    } = *params;
    let freq = params.freq.next();

    let lag = params.lag.next();

    let lfo = self.lfo.process(freq, shape, chance, lag);

    [0, 1].map(|channel| {
      let time = &mut params.time[channel];
      time.set_target(lfo[channel] * freq.recip() * depth + DEPTH_OFFSET);
      let time = time.next();
      let output = self.delay_lines[channel].read(time, Interpolation::Cubic);
      self.delay_lines[channel].write(input[channel]);
      output
    })
  }
}
