//! Client Windows Deskpal dalam Rust (pengganti `windows-client/`, ADR-018).
//!
//! R2: TLS 1.3 Schannel, pinning, pairing, sesi control + video.
//! R3: dekode Media Foundation, render D3D11, jendela, input, pengukur latensi.

pub mod app;
pub mod audio;
pub mod brand;
pub mod cert;
pub mod discovery;
pub mod error;
pub mod identity;
pub mod input;
pub mod invite;
pub mod lang;
pub mod link;
pub mod probe;
pub mod relay;
pub mod security;
pub mod session;
pub mod setup;
pub mod share;
pub mod tls;
pub mod usb;
pub mod video;

#[cfg(test)]
mod loopback;
