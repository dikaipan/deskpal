//! Soket data: ATTACH, paket video/audio, dan file drop.

use crate::wire::{DecodeError, EncodeError, Reader, Writer};
use crate::{MAGIC, MAX_FILE_SIZE, MAX_VIDEO_PACKET};

/// Jenis soket yang dibuka sesudah WELCOME.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Video = 1,
    File = 2,
    Audio = 3,
}

/// `ATTACH`: `u32 magic`, `u32 session_id`, `u8 stream` (9 byte).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attach {
    pub session_id: u32,
    pub stream: Stream,
}

impl Attach {
    pub const SIZE: usize = 9;

    pub fn encode(&self) -> [u8; Self::SIZE] {
        let mut w = Writer::new();
        w.u32(MAGIC).u32(self.session_id).u8(self.stream as u8);
        w.as_bytes().try_into().expect("ATTACH selalu 9 byte")
    }

    pub fn decode(bytes: &[u8; Self::SIZE]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(bytes);
        if r.u32()? != MAGIC {
            return Err(DecodeError::Invalid("ATTACH magic"));
        }
        let session_id = r.u32()?;
        let stream = match r.u8()? {
            1 => Stream::Video,
            2 => Stream::File,
            3 => Stream::Audio,
            _ => return Err(DecodeError::Invalid("ATTACH stream")),
        };
        Ok(Self { session_id, stream })
    }
}

/// Jenis paket video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoKind {
    /// SPS/PPS.
    Config,
    Frame,
    /// Jenis baru dari host versi lebih baru; dilewati.
    Other(u8),
}

/// Header paket video 16 byte. Data H.264 Annex-B mengikuti sebanyak `length`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoHeader {
    pub kind: VideoKind,
    pub keyframe: bool,
    pub length: u32,
    /// `host_time_us` saat frame ditangkap.
    pub pts_us: u64,
}

impl VideoHeader {
    pub const SIZE: usize = 16;

    pub fn encode(&self) -> [u8; Self::SIZE] {
        let kind = match self.kind {
            VideoKind::Config => 1,
            VideoKind::Frame => 2,
            VideoKind::Other(k) => k,
        };
        let mut w = Writer::new();
        w.u8(kind)
            .u8(u8::from(self.keyframe))
            .u16(0)
            .u32(self.length)
            .u64(self.pts_us);
        w.as_bytes()
            .try_into()
            .expect("header video selalu 16 byte")
    }

    /// Panjang di atas 16 MiB ditolak, sama seperti client C++.
    pub fn decode(bytes: &[u8; Self::SIZE]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(bytes);
        let kind = match r.u8()? {
            1 => VideoKind::Config,
            2 => VideoKind::Frame,
            k => VideoKind::Other(k),
        };
        let keyframe = r.u8()? & 1 != 0;
        let _reserved = r.u16()?;
        let length = r.u32()?;
        let pts_us = r.u64()?;
        if length > MAX_VIDEO_PACKET {
            return Err(DecodeError::TooLarge {
                length: length.into(),
                max: MAX_VIDEO_PACKET.into(),
            });
        }
        Ok(Self {
            kind,
            keyframe,
            length,
            pts_us,
        })
    }
}

/// Jenis paket audio (M8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioKind {
    Config = 1,
    Opus = 2,
    Error = 3,
}

/// Header paket audio 16 byte. Diperiksa seketat `ParseAudioHeader` di client C++.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioHeader {
    pub kind: AudioKind,
    /// 1..=65536.
    pub length: u32,
    /// Monotonik host; 0 untuk config/error.
    pub pts_us: u64,
}

impl AudioHeader {
    pub const SIZE: usize = 16;
    pub const MAX_LENGTH: u32 = 65_536;

    pub fn encode(&self) -> [u8; Self::SIZE] {
        let mut w = Writer::new();
        w.u8(self.kind as u8)
            .u8(0)
            .u16(0)
            .u32(self.length)
            .u64(self.pts_us);
        w.as_bytes()
            .try_into()
            .expect("header audio selalu 16 byte")
    }

    pub fn decode(bytes: &[u8; Self::SIZE]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(bytes);
        let kind = match r.u8()? {
            1 => AudioKind::Config,
            2 => AudioKind::Opus,
            3 => AudioKind::Error,
            _ => return Err(DecodeError::Invalid("jenis paket audio")),
        };
        let flags = r.u8()?;
        let reserved = r.u16()?;
        let length = r.u32()?;
        let pts_us = r.u64()?;
        if flags != 0 || reserved != 0 {
            return Err(DecodeError::Invalid("flags/reserved audio"));
        }
        if length == 0 || length > Self::MAX_LENGTH {
            return Err(DecodeError::Invalid("panjang paket audio"));
        }
        // C++ membaca pts sebagai int64 dan menolak nilai negatif.
        if pts_us > i64::MAX as u64 {
            return Err(DecodeError::Invalid("pts audio"));
        }
        Ok(Self {
            kind,
            length,
            pts_us,
        })
    }
}

/// Payload config audio (29 byte): 48 kHz, stereo, 960 sampel/frame, OpusHead 19 byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioConfig {
    pub opus_head: [u8; 19],
}

impl AudioConfig {
    pub const SIZE: usize = 29;
    pub const SAMPLE_RATE: u32 = 48_000;
    pub const CHANNELS: u16 = 2;
    pub const FRAME_SAMPLES: u16 = 960;

    pub fn encode(&self) -> [u8; Self::SIZE] {
        let mut w = Writer::new();
        w.u32(Self::SAMPLE_RATE)
            .u16(Self::CHANNELS)
            .u16(Self::FRAME_SAMPLES)
            .u16(19)
            .raw(&self.opus_head);
        w.as_bytes()
            .try_into()
            .expect("config audio selalu 29 byte")
    }

    /// Hanya format yang didukung client yang diterima.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        if bytes.len() != Self::SIZE {
            return Err(DecodeError::Invalid("ukuran config audio"));
        }
        let mut r = Reader::new(bytes);
        let supported = r.u32()? == Self::SAMPLE_RATE
            && r.u16()? == Self::CHANNELS
            && r.u16()? == Self::FRAME_SAMPLES
            && r.u16()? == 19;
        if !supported {
            return Err(DecodeError::Invalid("format audio tidak didukung"));
        }
        Ok(Self {
            opus_head: r.array()?,
        })
    }
}

/// Memeriksa nama file drop seperti client C++ dan PROTOCOL.md: 1–240 byte, bukan path, tanpa
/// karakter kontrol, bukan `.`/`..`.
pub fn validate_file_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty() || name.len() > 240 {
        return Err("nama file harus 1–240 byte");
    }
    if name == "." || name == ".." {
        return Err("nama file tidak boleh . atau ..");
    }
    if name.contains(['/', '\\']) {
        return Err("nama file tidak boleh berisi pemisah path");
    }
    if name.bytes().any(|b| b < 32) {
        return Err("nama file tidak boleh berisi karakter kontrol");
    }
    Ok(())
}

/// Langkah 1 file drop (C→H): nama dan ukuran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileOffer {
    pub name: String,
    pub size: u64,
}

impl FileOffer {
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.str(&self.name)?.u64(self.size);
        Ok(w.into_bytes())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(bytes);
        let offer = Self {
            name: r.str()?,
            size: r.u64()?,
        };
        validate_file_name(&offer.name).map_err(DecodeError::Invalid)?;
        if offer.size > MAX_FILE_SIZE {
            return Err(DecodeError::TooLarge {
                length: offer.size,
                max: MAX_FILE_SIZE,
            });
        }
        Ok(offer)
    }
}

/// Balasan host pada file drop (langkah 2 dan 4): `u8 success`, string pesan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileReply {
    pub success: bool,
    pub message: String,
}

impl FileReply {
    /// Pesan lebih panjang dari ini ditolak client C++.
    pub const MAX_MESSAGE: usize = 1024;

    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u8(u8::from(self.success)).str(&self.message)?;
        Ok(w.into_bytes())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(bytes);
        let success = r.u8()? == 1;
        let message = r.str()?;
        if message.len() > Self::MAX_MESSAGE {
            return Err(DecodeError::Invalid("pesan balasan file terlalu panjang"));
        }
        Ok(Self { success, message })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attach_round_trip_and_checks() {
        let a = Attach {
            session_id: 42,
            stream: Stream::Audio,
        };
        assert_eq!(Attach::decode(&a.encode()).unwrap(), a);
        let mut bad = a.encode();
        bad[8] = 9;
        assert!(Attach::decode(&bad).is_err());
        bad[0] = 0;
        assert_eq!(
            Attach::decode(&bad),
            Err(DecodeError::Invalid("ATTACH magic"))
        );
    }

    #[test]
    fn video_header_limits() {
        let h = VideoHeader {
            kind: VideoKind::Frame,
            keyframe: true,
            length: MAX_VIDEO_PACKET,
            pts_us: 5,
        };
        assert_eq!(VideoHeader::decode(&h.encode()).unwrap(), h);
        let big = VideoHeader {
            length: MAX_VIDEO_PACKET + 1,
            ..h
        };
        assert!(VideoHeader::decode(&big.encode()).is_err());
    }

    #[test]
    fn audio_header_is_strict() {
        let h = AudioHeader {
            kind: AudioKind::Opus,
            length: 300,
            pts_us: 1,
        };
        assert_eq!(AudioHeader::decode(&h.encode()).unwrap(), h);
        let mut flags = h.encode();
        flags[1] = 1;
        assert!(AudioHeader::decode(&flags).is_err());
        let empty = AudioHeader { length: 0, ..h };
        assert!(AudioHeader::decode(&empty.encode()).is_err());
        let negative = AudioHeader {
            pts_us: u64::MAX,
            ..h
        };
        assert!(AudioHeader::decode(&negative.encode()).is_err());
    }

    #[test]
    fn audio_config_round_trip() {
        let c = AudioConfig {
            opus_head: *b"OpusHead\x01\x02\x38\x01\x80\xbb\0\0\0\0\0",
        };
        assert_eq!(AudioConfig::decode(&c.encode()).unwrap(), c);
        let mut mono = c.encode();
        mono[4] = 1;
        assert!(AudioConfig::decode(&mono).is_err());
    }

    #[test]
    fn file_names_follow_protocol() {
        for ok in ["laporan.pdf", "foto liburan.jpg", "ñ.txt"] {
            assert!(validate_file_name(ok).is_ok(), "{ok}");
        }
        let long = "a".repeat(241);
        for bad in ["", ".", "..", "a/b", "a\\b", "a\tb", long.as_str()] {
            assert!(validate_file_name(bad).is_err(), "{bad:?}");
        }
        let offer = FileOffer {
            name: "x.bin".into(),
            size: MAX_FILE_SIZE + 1,
        };
        assert!(FileOffer::decode(&offer.encode().unwrap()).is_err());
    }
}
