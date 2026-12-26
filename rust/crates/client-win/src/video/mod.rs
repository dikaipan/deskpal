//! Dekode H.264 (Media Foundation + DXVA) dan render (D3D11), sama dengan `windows-client/src/video`.

mod decoder;
mod renderer;
#[cfg(test)]
pub(crate) mod test_encoder;
#[cfg(test)]
mod tests;

pub(crate) use decoder::MediaFoundation;
pub use decoder::{DecodedFrame, H264Decoder};
pub use renderer::{ProbeReader, Renderer, create_device};
