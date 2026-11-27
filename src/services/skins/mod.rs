//! Skin texture acquisition and decoding.
//!
//! Microsoft profile responses carry a `skins[].url` pointing at a PNG. The
//! launcher downloads it once into its cache and decodes it to RGBA for the
//! native renderer. No third-party skin APIs are used.
//!
//! Supported PNG sizes are the modern 64x64 atlas, the HD square atlases
//! (128, 256, 512) that OptiFine-style skins use, and the legacy pre-1.8 64x32
//! format. HD atlases share the 64x64 UV layout scaled uniformly, and the
//! renderer downsamples every atlas to 64x64 before shading. Legacy skins are
//! converted to the modern 64x64 layout during decoding.

pub mod cache;
pub mod decode;
pub mod legacy;
#[cfg(test)]
mod tests;

/// Largest skin texture we are willing to decode (HD skins are 128x128).
pub(crate) const MAX_SKIN_DIM: u32 = 512;
pub(crate) const MAX_SKIN_BYTES: u64 = 4 * 1024 * 1024;

pub(crate) const SKIN_W: u32 = 64;
pub(crate) const SKIN_H: u32 = 64;
pub(crate) const LEGACY_W: u32 = 64;
pub(crate) const LEGACY_H: u32 = 32;
pub(crate) const SUPPORTED_SIZES: &str = "64x64, 128x128, 256x256, 512x512, or legacy 64x32";

pub use cache::{cache_skin_from_url, skin_cache_path};
pub use decode::{decode_skin_png, load_skin_file};
pub use legacy::convert_legacy_skin_64x32;
