//! FlowerPod runs natively on the ARM64 phone. Host builds exercise the very
//! same parsers, decoder, persistent state and UI without any device bindings.
#![cfg_attr(
    not(all(target_os = "linux", target_arch = "aarch64")),
    allow(dead_code)
)]
mod audio;
mod feed;
mod model;
mod net;
mod offline;
mod source;
mod storage;
mod stretch;
mod timeline;
mod verification;
#[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
use flowerpod_canvas::canvas;
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
use violet::canvas;
mod app;
mod app_icon;
mod art;
mod bloom;
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
mod device;
mod gesture;
mod jobs;
mod paint;
#[cfg(test)]
mod preview;
#[cfg(test)]
mod tests;
mod transition;
mod ui;
#[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
fn main() {
    println!("FlowerPod runs on VioletOS. See README.md for installation.");
}
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn main() -> std::io::Result<()> {
    device::run()
}
