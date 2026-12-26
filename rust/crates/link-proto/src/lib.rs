//! Deskpal Link: framing dan pesan wire. Sumber kebenaran: `protocol/PROTOCOL.md`.
//!
//! Crate ini murni (tanpa I/O, tanpa `unsafe`, tanpa dependensi). Encoding diuji bit per bit
//! terhadap fixture yang dihasilkan client C++ (`windows-client/src/link/Protocol.h`) dan host
//! Kotlin (`LinkProtocol.kt`), lihat `fixtures/` dan `tests/fixtures.rs`.
//!
//! Aturan wire: semua bilangan little-endian; string = `u16` panjang + byte UTF-8.
//! Byte tambahan di akhir payload diabaikan (ekstensi versi baru), tipe pesan yang tidak dikenal
//! dilewati.
#![forbid(unsafe_code)]

mod control;
pub mod relay;
mod stream;
mod wire;

pub use control::{
    FrameHeader, Hello, Key, Message, Mouse, Welcome, decode_frame_header, encode_frame, msg_type,
};
pub use stream::{
    Attach, AudioConfig, AudioHeader, AudioKind, FileOffer, FileReply, Stream, VideoHeader,
    VideoKind, validate_file_name,
};
pub use wire::{DecodeError, EncodeError, Reader, Writer};

/// `HELLO.magic` dan `ATTACH.magic`, terbaca "LLNK" di wire.
pub const MAGIC: u32 = 0x4B4E_4C4C;
/// Versi protokol yang dikirim di `HELLO.version`.
pub const VERSION: u16 = 1;
/// Batas panjang payload satu frame control.
pub const MAX_CONTROL_PAYLOAD: u32 = 65_536;
/// Batas paket video yang diterima client (sama dengan `kMaxVideoPacket` C++).
pub const MAX_VIDEO_PACKET: u32 = 16 * 1024 * 1024;
/// Batas teks clipboard dalam byte UTF-8.
pub const MAX_CLIPBOARD: usize = 60_000;
/// Ukuran potongan file maksimal.
pub const FILE_CHUNK: u32 = 65_536;
/// Ukuran file maksimal (2 GiB).
pub const MAX_FILE_SIZE: u64 = 2 * 1024 * 1024 * 1024;
/// Ukuran nonce pairing.
pub const PAIR_NONCE_SIZE: usize = 32;
/// Codec video di `WELCOME.codec`.
pub const CODEC_H264: u8 = 1;
/// Layanan DNS-SD yang diiklankan HP.
pub const SERVICE_TYPE: &str = "_deskpal._tcp";

/// Port default Deskpal Link (disetujui Han 2026-09-27).
pub mod port {
    pub const CONTROL: u16 = 47_800;
    pub const VIDEO: u16 = 47_801;
    pub const AUDIO: u16 = 47_802;
}

/// Kode `ERROR`.
pub mod error_code {
    pub const VERSION: u32 = 1;
    pub const BUSY: u32 = 2;
    pub const SESSION: u32 = 3;
    pub const PAIRING_REJECTED: u32 = 4;
    pub const PAIRING_TIMEOUT: u32 = 5;
    pub const PAIRING_BUSY: u32 = 6;
    /// Hanya untuk resume: sesi tidak akan pernah bisa dipulihkan.
    pub const SESSION_GONE: u32 = 7;
}

/// Bit `HELLO.flags`.
pub mod hello_flag {
    /// Laptop belum mempercayai HP ini: HP wajib pairing.
    pub const PAIR: u8 = 1;
    /// Client mendukung resume (M9); `resume_session_id` mengikuti.
    pub const RESUME: u8 = 2;
    /// Laptop meminta mode Desktop untuk sesi ini; tanpa kedua bit = pilihan di HP (ADR-027).
    pub const DESKTOP: u8 = 4;
    /// Laptop meminta mode Cermin untuk sesi ini.
    pub const MIRROR: u8 = 8;
}

/// Bit `WELCOME.capabilities`.
pub mod capability {
    pub const CLIPBOARD: u32 = 1;
    pub const FILE_DROP: u32 = 2;
    pub const AUDIO: u32 = 4;
    pub const RESUME: u32 = 8;
    /// HP menerima `RELAY_OFFER` (ADR-025).
    pub const RELAY_SETUP: u32 = 16;
}

/// Nilai `PAIR_RESULT`.
pub mod pair_result {
    pub const TRUSTED: u8 = 1;
    pub const ONCE: u8 = 2;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_reads_llnk_on_the_wire() {
        assert_eq!(&MAGIC.to_le_bytes(), b"LLNK");
    }
}
