// Copyright (C) 2024-2026 Dave Mollen
// From dm-Vibrato, https://github.com/davemollen/dm-Vibrato
// SPDX-License-Identifier: GPL-3.0-only

pub struct Delta {
  z: f32,
}

impl Delta {
  pub fn new() -> Self {
    Self {
      z: 1., // forces a trigger on initial load
    }
  }

  pub fn reset(&mut self) {
    self.z = 1.; // forces a trigger on initial load
  }

  pub fn process(&mut self, input: f32) -> f32 {
    let output = input - self.z;
    self.z = input;
    output
  }
}
