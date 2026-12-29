# Stereo Vibrato

![Stereo Vibrato pedal](modgui/screenshot-stereo-vibrato.png)

A stereo version of Dave Mollen's [dm-Vibrato](https://github.com/davemollen/dm-Vibrato)
for the LoopPad / MOD device. It installs alongside dm-Vibrato, not over it: the
URI, bundle and `.so` names are all different. Sibling of
[`../stereo_repeat`](../stereo_repeat) and [`../stereo_reverse`](../stereo_reverse),
with the same build.

| | |
|---|---|
| URI | `http://looperlative.com/plugins/stereo_vibrato` |
| Audio | 2 in, 2 out |
| License | GPL-3.0, inherited from dm-Vibrato |

## Where the code comes from

Forked on 2026-12-27 from dm-Vibrato commit
`788c77c28acdd68c1c2b8062b63879e97d126ee2` (30 Oct 2026). That is newer than the
`d5bbb8e6` LoopPad's `plugins.list` builds; it adds a bypass fade and resets the
effect when the plugin is activated. The LV2 plugin and its DSP are here; the
VST3/CLAP wrapper and the profiling tool are not.

`vendor/` holds the exact dependencies of that commit, so the build needs
nothing from the network.

## What was changed

* **Two channels, one LFO.** Left and right have their own delay lines and bend
  together, unless Spread is up. That includes the random shapes and Chance, where two mono pedals
  would each go their own way.
* **Spread.** The right side reads the same LFO up to half a cycle late. The LFO
  remembers its previous cycle for that, so the random shapes and Chance come
  out the same on both sides, just later on the right. dm-Vibrato has no such
  control. Its port comes after `enabled`, so the others kept their index.
* **Cheap un-bypass.** dm-Vibrato clears its buffer in the audio callback when it
  leaves bypass. Here old samples are marked stale instead. The same fix is in
  `delay_line.rs` of both siblings; **keep the three in step.**
* **An unknown Shape is a sine.** dm-Vibrato panics, which would take mod-host
  down with it.

Otherwise each side is sample for sample what dm-Vibrato outputs, the right one
as long as Spread is 0. That was
checked for shapes 1-5; the random ones are different on every run.

## Controls

| Port | Range | Default | |
|---|---|---|---|
| Freq | 0.1 - 30 Hz | 5 | Speed. Logarithmic. |
| Depth | 0 - 100 % | 33 | How far the pitch bends |
| Shape | 8 choices | Sine | Sine, triangle, saw up/down, rectangle, sample & hold, random, curved random |
| Chance | 0 - 100 % | 100 | How likely each LFO cycle is to do anything |
| Spread | 0 - 100 % | 0 | How far right runs behind left. 50 % is a quarter cycle, 100 % is opposite. |

With Spread up, summing the outputs to mono gives a chorus or flanger sound.

The output is always at least 2 ms behind the input, as in dm-Vibrato.

## Building

```sh
make test       # unit tests, then checks through the real LV2 entry points
make verify     # build the native bundle and load it with lilv
make images     # regenerate the modgui screenshot and thumbnail

./build-mod.sh                      # cross-build for the device, tarball
./build-mod.sh --deploy root@HOST   # ...and install into /data/mod/lv2
```

After deploying, restart mod-host before mod-ui, or reboot.

The Rust toolchain is borrowed from `~/Sources/LoopPad_Unified/plugins/build/rust`
(set `LOOPPAD_ROOT` if the tree is elsewhere).

To compare with dm-Vibrato, build it natively at the commit above and run:

```sh
./build-test/test-plugin build-test/target/release/libstereo_vibrato.so path/to/libdm_vibrato.so
```

## Building without the LoopPad system tree

`make` and `build-mod.sh` borrow the Rust toolchain from the LoopPad system's
own build tree, which is not public. You can use a public one instead. These
steps were tested on Ubuntu 24.04.

### Getting cargo

Install `rustup`, then the nightly Rust this pedal is tested with. The ARM target
is only needed for the ARM build below.

```sh
sudo apt install make gcc lv2-dev rustup
rustup toolchain install nightly-2026-08-08 --profile minimal \
    --no-self-update --target aarch64-unknown-linux-gnu
```

If your system has no `rustup` package, get it from <https://rustup.rs>.

### For an ordinary PC

```sh
make CARGO="cargo +nightly-2026-08-08" \
    RUSTUP_HOME="$HOME/.rustup"
```

The finished bundle is `stereo_vibrato.lv2/`. `make test` and `make verify` take
the same settings (`make verify` also needs `python3-lilv`).

### For 64-bit ARM Linux

Ubuntu's own ARM cross-compiler does the linking:

```sh
sudo apt install gcc-aarch64-linux-gnu
export CARGO_BUILD_TARGET=aarch64-unknown-linux-gnu
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
make CARGO="cargo +nightly-2026-08-08" \
    RUSTUP_HOME="$HOME/.rustup" \
    ARTIFACT=build-test/target/aarch64-unknown-linux-gnu/release/libstereo_vibrato.so
unset CARGO_BUILD_TARGET CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER
```

This replaces any PC build in `stereo_vibrato.lv2/`. Copy that directory to
`~/.lv2/` on the ARM computer. Built on Ubuntu 24.04, the plugin needs glibc
2.34 or newer there. It has not been tried on a LoopPad; `build-mod.sh` is still
the way to build for that.

## Credits

This pedal is a modified version of **[dm-Vibrato](https://github.com/davemollen/dm-Vibrato)
by Dave Mollen**. The original plugin, its sound and its pedal artwork are their
work. Please see the original project, and support it if you like the pedal.
The changes made here are Robert Amstadt's, and any faults in them are not Dave
Mollen's.

Some of the pictures, such as the footswitch, also appear in
[MOD Audio's mod-ui](https://github.com/mod-audio/mod-ui).

## License

Copyright (C) 2024-2026 Dave Mollen (dm-Vibrato)\
Modifications Copyright (C) 2026 Robert Amstadt

GPL-3.0, the license of dm-Vibrato. This program is free software: you can redistribute
it and/or modify it under the terms of version 3 of the GNU General Public
License, as published by the Free Software Foundation. It comes with NO
WARRANTY. See [LICENSE](LICENSE). Each source file says whether it is unchanged
from dm-Vibrato, modified, or new; the copyright notices at the top of the files were
added here.

The Rust crates in `vendor/` belong to their authors and keep their own
licenses: MIT or Apache-2.0, plus Unicode-3.0 for `unicode-ident`. Most carry
their license files. `lv2-log`, `lv2-patch` and `mod-license` don't; they are part
of [rust-lv2](https://github.com/davemollen/rust-lv2), whose license files are in
[`licenses/rust-lv2`](licenses/rust-lv2).
[`CREDITS.txt`](CREDITS.txt) lists the ones inside the compiled plugin.
