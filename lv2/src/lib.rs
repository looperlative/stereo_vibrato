// Copyright (C) 2024-2026 Dave Mollen
// From dm-Vibrato, https://github.com/davemollen/dm-Vibrato
// Modified in 2026 for the LoopPad, Copyright (C) 2026 Robert Amstadt
// SPDX-License-Identifier: GPL-3.0-only

extern crate lv2;
extern crate vibrato;
use lv2::prelude::*;
use vibrato::{Bypass, Params, Vibrato};

#[derive(PortCollection)]
struct Ports {
  freq: InputPort<InPlaceControl>,
  depth: InputPort<InPlaceControl>,
  shape: InputPort<InPlaceControl>,
  chance: InputPort<InPlaceControl>,
  in_l: InputPort<InPlaceAudio>,
  in_r: InputPort<InPlaceAudio>,
  out_l: OutputPort<InPlaceAudio>,
  out_r: OutputPort<InPlaceAudio>,
  enabled: InputPort<InPlaceControl>,
  spread: InputPort<InPlaceControl>,
}

#[uri("http://looperlative.com/plugins/stereo_vibrato")]
struct StereoVibrato {
  vibrato: Vibrato,
  params: Params,
  bypass: Bypass,
}

impl Plugin for StereoVibrato {
  // Tell the framework which ports this plugin has.
  type Ports = Ports;

  // We don't need any special host features; We can leave them out.
  type InitFeatures = ();
  type AudioFeatures = ();

  // Create a new instance of the plugin; Trivial in this case.
  fn new(plugin_info: &PluginInfo, _features: &mut ()) -> Option<Self> {
    let sample_rate = plugin_info.sample_rate() as f32;

    Some(Self {
      vibrato: Vibrato::new(sample_rate),
      params: Params::new(sample_rate),
      bypass: Bypass::new(sample_rate),
    })
  }

  /// Reset the internal state of the plugin.
  fn activate(&mut self, _features: &mut Self::InitFeatures) {
    self.vibrato.reset();
    self.params.reset();
    self.bypass.reset();
  }

  // Process a chunk of audio. The audio ports are dereferenced to slices, which the plugin
  // iterates over.
  fn run(&mut self, ports: &mut Ports, _features: &mut (), _sample_count: u32) {
    self.bypass.set_enabled(ports.enabled.get() == 0., || {
      self.vibrato.reset();
      self.params.reset();
    });

    let inputs = ports.in_l.iter().zip(ports.in_r.iter());
    let outputs = ports.out_l.iter().zip(ports.out_r.iter());

    if self.bypass.is_done_activating() {
      // Both inputs are read before either output is written, here and below, because a host may
      // use the same buffer for an input and an output.
      for ((in_l, in_r), (out_l, out_r)) in inputs.zip(outputs) {
        let (left, right) = (in_l.get(), in_r.get());
        out_l.set(left);
        out_r.set(right);
      }
      return;
    }

    self.params.set(
      ports.freq.get(),
      ports.depth.get() * 0.01,
      ports.shape.get() as i32 - 1,
      ports.chance.get() * 0.01,
      ports.spread.get() * 0.01,
    );

    for ((in_l, in_r), (out_l, out_r)) in inputs.zip(outputs) {
      let dry = [in_l.get(), in_r.get()];
      let wet = self.vibrato.process(dry, &mut self.params);
      let [left, right] = self.bypass.process(dry, wet);
      out_l.set(left);
      out_r.set(right);
    }
  }
}

// Generate the plugin descriptor function which exports the plugin to the outside world.
lv2_descriptors!(StereoVibrato);
