//! Deskpal Link sisi client: koneksi, pairing, dan sesi control + video.

mod channel;
mod client;
mod policy;

pub use channel::DataChannel;
pub(crate) use client::tcp_connect;
pub use client::{
    ConnectOptions, Event, LinkClient, LinkSender, Security, VideoPacket, host_error_text, now_us,
};
pub use policy::{HostDecision, PinPolicy, decide_host};
