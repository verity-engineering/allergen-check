//! Allergen matching, shared by the desktop app (`main.rs`) and the WebAssembly build
//! used by the web page version (`wasm.rs`).

pub mod analysis;

#[cfg(target_arch = "wasm32")]
mod wasm;
