# Polysat, the plugin

![The SOUND page: the unit with its lid off, the curve and its harmonics, the meters and the knobs](docs/sound.png)

Polysat is a saturator for a DAW, with three types of saturation: a polynomial that cannot alias below
20 kHz, `tanh`, and `tanh` on three bands. It is the [library in this repository](../README.md) with an
editor: the same sound, sample for sample.

It is a CLAP and VST3 plugin for macOS, Windows and Linux, and an Audio Unit on macOS. If something
is off, [say so](https://github.com/zerosize-audio/polysat/issues).

The **[user guide](https://zerosize-audio.github.io/polysat/)** has all of this with drawings you can play with and a demo to listen to. The **?** in
the header opens it at the part about what you see. It is [`docs/index.html`](../docs/index.html), and a test keeps
its tables in step with the code.

## Install

The easy way is [Zerosize Audio Manager](https://github.com/zerosize-audio/manager#install), a free app that installs and updates
Zerosize plugins. Or take the file for your system from the [latest release](https://github.com/zerosize-audio/polysat/releases/latest), or
[build it](#building), and put the format that your DAW uses here:

| System | Folder |
| --- | --- |
| macOS 11 or newer | `CLAP`, `VST3` and `Components` (Audio Unit) in `~/Library/Audio/Plug-Ins` |
| Windows 10 or newer | `C:\Program Files\Common Files\CLAP` and `C:\Program Files\Common Files\VST3` |
| Linux, x86-64, glibc 2.35 or newer | `~/.clap` and `~/.vst3` |

The macOS build is not notarized. If your DAW refuses to load it, clear the download flag:

```sh
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/Polysat.vst3
```

## Using it

Behind the pages is the unit that Polysat would be on your table, with its lid off. Its knobs stand where
yours do, its meter shows what the saturation takes, and its tubes glow with the part of the curve that is in
use.

### SOUND

**TYPE** chooses the saturator:

| Type | |
| --- | --- |
| POLYNOMIAL | A leveller holds the sound inside a polynomial curve, which cannot alias below 20 kHz at any drive |
| TANH | The classic, oversampled. It has no leveller, so it distorts more the louder the sound. It aliases when driven hard |
| TANH 3-BAND | `tanh` on the lows, the middle and the highs apart, so that a loud bass does not bury or modulate what is above it. It aliases as TANH does |

[![TANH 3-BAND: a curve for each band](docs/sound-bands.png)](docs/sound-bands.png)

These knobs are there for every type:

| Knob | Range | |
| --- | --- | --- |
| DRIVE | -24.0 dB to +60.0 dB | Gain into the curve. It is taken off again behind it, so the colour changes and quiet sounds keep their level |
| BALANCE | 0 % to 100 % | From the dry sound, delayed to match, to the saturated one |
| OUTPUT | -24.0 dB to +24.0 dB | Gain of everything that comes out |

POLYNOMIAL has four more:

| Knob | Range | |
| --- | --- | --- |
| ODD | 0 % to 100 % | From a straight line to the full curve: how strong the odd harmonics are |
| EVEN | -50 % to +50 % | Moves the sound off the middle of the curve, which adds even harmonics. The sign is their polarity |
| CUTOFF | OFF to 10.00 kHz | Only what is above it is saturated |
| SAT GAIN | -24.0 dB to +24.0 dB | Gain of the saturated band |

TANH 3-BAND has three more:

| Knob | Range | |
| --- | --- | --- |
| LOW | -24.0 dB to +24.0 dB | More or less drive for the low band |
| MID | -24.0 dB to +24.0 dB | More or less drive for the middle band |
| HIGH | -24.0 dB to +24.0 dB | More or less drive for the high band |

- **CHANNELS:** STEREO has one set of knobs, and one leveller for both sides, so a loud side does not move the
  image. MID/SIDE has a set for each, and EDIT chooses the one you see.
- **ORDER:** how hard the curve bends at its top: 3 is soft, 15 is hard. None of them aliases. For POLYNOMIAL
  only.
- **RATE:** how many times the sample rate `tanh` runs at. More aliases less and costs more: at 8x, +12 dB of
  drive leaves the aliasing of sines below -150 dB, and +36 dB at about -50 dB ([measured](../MATH_SPEC.md)).
- **AUTO LEVEL** gives back the level that the saturation takes, so that DRIVE does not change the loudness. For
  POLYNOMIAL it follows the sound. For `tanh` it is a fixed gain: what a sound with peaks at -6 dB needs.
- **The curve** is lit as far as the sound reaches now, and there is one for each band. Below it are the
  harmonics that it makes of a sine that reaches as far.
- **Knobs:** drag, or turn the wheel. Double-click to type a value, such as `-6 dB` or `200 Hz`. The line above
  the tabs says what the knob under the pointer does.
- **Presets:** click the name for the list. SAVE FILE and LOAD FILE at its end keep a sound outside the project.
- **UNDO** and REDO: Ctrl or Cmd with Z, and with Shift.

### XMOD

![The XMOD page](docs/xmod.png)

All Zerosize plugins that run on the computer see each other, in any host. Pick a cell of the grid, then
+ ROUTE, to let something in one move something in another. The project keeps the routes.

| | |
| --- | --- |
| Others can use | the level of the input, how far the leveller or `tanh` turns down, how much of the curve is in use, the four macros, and the output as audio |
| Others can move | every knob of both voices, OUTPUT, and the input as audio |
| Not shared | TYPE and the other switches, and what is on SETUP, which take another saturator |

A plugin that is moved by another waits for it, and reports the wait as latency. While others move Polysat, its
output stays below +24 dB.

### SETUP

![The SETUP page](docs/setup.png)

| Setting | Range | |
| --- | --- | --- |
| WINDOW | 0.5 ms to 100 ms | What the leveller averages over. Longer is cleaner on dense sounds, and half of it is latency |
| MARGIN | 0.0 dB to +24.0 dB | How far below the top of the curve the leveller holds a loud sine |
| SPLIT LOW | 60 Hz to 1.00 kHz | Where the low band ends and the middle one begins |
| SPLIT HIGH | 1.00 kHz to 10.00 kHz | Where the middle band ends and the high one begins |

The first two are there for POLYNOMIAL, the other two for TANH 3-BAND. The latency is 113 samples at 48 kHz to
begin with. TYPE, ORDER, RATE and WINDOW change it, and no knob on SOUND does.
ZOOM, the size of the window, is the same for every Polysat on the computer. Whether the device is behind the
pages is saved with the project.

## Building

You need [Rust](https://rustup.rs) 1.97 or newer, and libclang for XMOD.

- **Linux:** `sudo apt install libclang-dev libgl-dev libx11-xcb-dev libxcb1-dev libxcb-dri2-0-dev libxcb-icccm4-dev libxcb-shape0-dev libxcb-xfixes0-dev libxcursor-dev libxkbcommon-x11-dev libwayland-dev` (Debian and Ubuntu)
- **Windows:** [LLVM](https://releases.llvm.org) and the Visual Studio build tools
- **macOS:** the Xcode command line tools

```sh
cd plugin
cargo xtask bundle --release              # for this computer
cargo xtask bundle-universal --release    # for both kinds of Mac
```

The plugins land in `plugin/target/bundled`. Without a DAW:

```sh
cargo run --example snapshot -- target/snapshots 2    # every page as a PNG, without a window
cargo run --example window                            # the real editor in a small CLAP host (Linux, X11)
```

## How it is put together

| | |
| --- | --- |
| `src/engine.rs` | The three saturators for the plugin: blocks, meters, and the crossfade to another one when TYPE or another switch, or a setting on SETUP, changes |
| `src/spec.rs` | The knobs: names, ranges and units |
| `src/params.rs` | The host's parameters |
| `src/presets.rs` | The presets and the `.polysat.json` files |
| `src/shared.rs` | What editor, host and audio thread exchange |
| `src/xmod` | What other plugins can hear and move. `ids.txt` has the ids, which projects store |
| `src/ui` | The editor. `device.rs` has the model of the unit and `backdrop.rs` draws it |

The audio thread never allocates, frees or waits; debug builds, and so the tests, abort if it allocates. Ids of
parameters and of XMOD ports never change.

## License and credits

[MIT](../LICENSE-MIT) or [Apache 2.0](../LICENSE-APACHE), as you prefer. The libraries it uses keep their own
licenses. It is built on [nice-plug](https://crates.io/crates/nice-plug),
[egui](https://github.com/emilk/egui), [zerosize-ui](https://github.com/zerosize-audio/ui) with the Geist fonts
(SIL OFL 1.1), and [XMOD](https://github.com/zerosize-audio/mod). VST is a trademark of Steinberg Media
Technologies GmbH.
