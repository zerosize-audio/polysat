# egui-baseview

[![Documentation](https://docs.rs/egui-baseview/badge.svg)](https://docs.rs/egui-baseview)
[![Crates.io](https://img.shields.io/crates/v/egui-baseview.svg)](https://crates.io/crates/egui-baseview)
[![License](https://img.shields.io/crates/l/egui-baseview.svg)](https://codeberg.org/RustAudio/iced_baseview/src/branch/main/LICENSE-APACHE)

A [baseview](https://github.com/RustAudio/baseview) backend for [egui](https://github.com/emilk/egui)

This is used by the [nice-plug](https://codeberg.org/RustAudio/nice-plug) framework, but it can also be used in your own custom audio plugin framework (i.e. with [clack-plugin](https://crates.io/crates/clack-plugin)).

## Prerequisites

### Linux

Install dependencies, e.g.,

```sh
sudo apt-get install libx11-dev libxcursor-dev libxcb-dri2-0-dev libxcb-icccm4-dev libx11-xcb-dev mesa-common-dev libgl1-mesa-dev libglu1-mesa-dev
```

## Local patch: a host that dispatches messages inside a frame

This is egui-baseview 0.9.0 from crates.io, without its examples and screenshot. One change, in
`src/window.rs`: a window callback that arrives while a frame is being drawn waits for the next one.

A VST3 host is told of a parameter change while the editor draws, and it may dispatch the editor's own
window messages before it returns. The window was then drawn, resized or sent an event while its state
was borrowed, and panicked with `RefCell already borrowed` inside a native callback, which ends the
host. Picking a preset, which sets many parameters in one frame, could do it. Now the events are queued
and delivered in order, the last size is kept, and a nested frame is skipped and asked for again.

`[patch.crates-io]` in the workspace's `Cargo.toml` puts this copy in place. It can go when a release of
egui-baseview does the same.
