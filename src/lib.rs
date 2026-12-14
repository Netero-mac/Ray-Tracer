//! # raytracer
//!
//! Um ray tracer escrito do zero em Rust, inspirado no livro gratuito
//! *Ray Tracing in One Weekend* (Peter Shirley).
//!
//! A mesma biblioteca é usada de dois jeitos:
//! - pelo programa de terminal (`src/main.rs`), que renderiza em paralelo com `rayon`
//!   e salva um PNG;
//! - pela versão web (`src/wasm.rs`), compilada para WebAssembly e desenhada num
//!   `<canvas>` do navegador.

pub mod bvh;
pub mod camera;
pub mod hittable;
pub mod material;
pub mod quad;
pub mod random;
pub mod ray;
pub mod render;
pub mod scene;
pub mod texture;
pub mod vec3;

// Só existe quando compilamos para o navegador.
#[cfg(target_arch = "wasm32")]
mod wasm;
