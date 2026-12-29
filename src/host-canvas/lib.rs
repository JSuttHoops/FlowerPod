//! Compile the SDK's actual canvas and colour mapping for desktop previews.
//! Keeping them in a library isolates their device-only test dependencies.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../build/sdk/apps/lib/violet/src/canvas.rs"]
pub mod canvas;
pub use canvas::Color;
#[rustfmt::skip]
#[path = "../../build/sdk/apps/lib/violet/src/dusk.rs"]
pub mod dusk;
