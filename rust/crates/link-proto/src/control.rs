//! Pesan di soket control (port 47800).

use crate::wire::{DecodeError, EncodeError, Reader, Writer};
use crate::{MAGIC, MAX_CLIPBOARD, MAX_CONTROL_PAYLOAD, PAIR_NONCE_SIZE};

/// Nomor tipe pesan control (`u16 type` di header frame).
pub mod msg_type {
    pub const HELLO: u16 = 0x0001;
    pub const WELCOME: u16 = 0x0002;
    pub const ERROR: u16 = 0x0003;
    pub const PAIRING_REQUIRED: u16 = 0x0004;
    pub const PAIR_NONCE: u16 = 0x0005;
    pub const PAIR_REVEAL: u16 = 0x0006;
    pub const PAIR_CONFIRM: u16 = 0x0007;
    pub const PAIR_RESULT: u16 = 0x0008;
    pub const PING: u16 = 0x0010;
    pub const PONG: u16 = 0x0011;
    pub const REQUEST_KEYFRAME: u16 = 0x0020;
    pub const PROBE_CLICK: u16 = 0x0030;
    pub const PROBE_ACK: u16 = 0x0031;
    pub const LAUNCH_APP: u16 = 0x0040;
    pub const STATS: u16 = 0x0041;
    pub const SHOW_DESKTOP: u16 = 0x0042;
    pub const MOUSE: u16 = 0x0050;
    pub const KEY: u16 = 0x0051;
    pub const TEXT: u16 = 0x0052;
    pub const CLIPBOARD_ENABLE: u16 = 0x0060;
    pub const CLIPBOARD_TEXT: u16 = 0x0061;
    pub const CLIPBOARD_STATE: u16 = 0x0062;
    pub const RELAY_OFFER: u16 = 0x0063;
    pub const RELAY_RESULT: u16 = 0x0064;
    pub const GOODBYE: u16 = 0x0070;
}

/// Header frame control: `u16 type`, `u16 flags` (selalu 0, diabaikan saat dibaca), `u32 length`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub msg_type: u16,
    pub length: u32,
}

impl FrameHeader {
    pub const SIZE: usize = 8;
}

/// Membaca header frame; panjang di atas 65536 ditolak.
pub fn decode_frame_header(bytes: &[u8; FrameHeader::SIZE]) -> Result<FrameHeader, DecodeError> {
    let mut r = Reader::new(bytes);
    let msg_type = r.u16()?;
    let _flags = r.u16()?;
    let length = r.u32()?;
    if length > MAX_CONTROL_PAYLOAD {
        return Err(DecodeError::TooLarge {
            length: length.into(),
            max: MAX_CONTROL_PAYLOAD.into(),
        });
    }
    Ok(FrameHeader { msg_type, length })
}

/// Menyusun satu frame control lengkap (header + payload).
pub fn encode_frame(msg_type: u16, payload: &[u8]) -> Result<Vec<u8>, EncodeError> {
    let max = MAX_CONTROL_PAYLOAD as usize;
    if payload.len() > max {
        return Err(EncodeError::TooLarge {
            length: payload.len(),
            max,
        });
    }
    let mut w = Writer::new();
    w.u16(msg_type)
        .u16(0)
        .u32(payload.len() as u32)
        .raw(payload);
    Ok(w.into_bytes())
}

/// `HELLO` (C→H).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    pub version: u16,
    pub client_name: String,
    /// Komponen Android yang dibuka sebagai jendela; kosong = desktop saja.
    pub launch: String,
    /// FPS yang diminta; 0 = 60.
    pub fps: u16,
    /// Lihat [`crate::hello_flag`].
    pub flags: u8,
    /// Sesi yang ingin dipulihkan; 0 = sesi baru.
    pub resume_session_id: u32,
}

/// `WELCOME` (H→C). Field opsional tidak ada pada host lama.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Welcome {
    pub session_id: u32,
    pub width: u16,
    pub height: u16,
    pub dpi: u16,
    pub codec: u8,
    pub host_time_us: u64,
    /// FPS yang dipilih HP (M5).
    pub fps: Option<u16>,
    /// Lihat [`crate::capability`] (M7–M9). Hanya ada bila `fps` ada.
    pub capabilities: Option<u32>,
}

/// `MOUSE` (C→H), 20 byte. Nilai tombol memakai konstanta Android (1 kiri, 2 kanan, 4 tengah,
/// 8 back, 16 forward).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mouse {
    /// 0 move, 1 down, 2 up, 3 scroll, 4 leave.
    pub action: u8,
    pub button: u8,
    pub buttons: u16,
    pub x: u16,
    pub y: u16,
    /// Flag `KeyEvent.META_*` Android.
    pub meta: u32,
    pub scroll_h: f32,
    pub scroll_v: f32,
}

/// `KEY` (C→H), 12 byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// 0 down, 1 up.
    pub action: u8,
    pub repeat: u16,
    /// Android `KEYCODE_*`.
    pub keycode: u32,
    pub meta: u32,
}

/// Semua pesan control v1 + ekstensi M7–M9.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Hello(Hello),
    Welcome(Welcome),
    Error {
        code: u32,
        message: String,
    },
    PairingRequired {
        phone_name: String,
        commitment: [u8; 32],
    },
    PairNonce([u8; PAIR_NONCE_SIZE]),
    PairReveal([u8; PAIR_NONCE_SIZE]),
    /// `true` = orang di laptop melihat kode yang sama.
    PairConfirm {
        same: bool,
    },
    /// Lihat [`crate::pair_result`].
    PairResult(u8),
    Ping {
        seq: u32,
        client_time_us: u64,
    },
    Pong {
        seq: u32,
        client_time_us: u64,
        host_time_us: u64,
    },
    RequestKeyframe,
    ProbeClick {
        probe_id: u32,
        client_time_us: u64,
    },
    ProbeAck {
        probe_id: u32,
        host_time_us: u64,
    },
    LaunchApp {
        component: String,
        freeform: bool,
    },
    Stats {
        frames_encoded: u32,
        bytes_sent: u32,
        frames_dropped: u32,
    },
    ShowDesktop {
        open_start: bool,
    },
    Mouse(Mouse),
    Key(Key),
    Text(String),
    ClipboardEnable(bool),
    ClipboardText(String),
    /// Kode HP relay (C→H, ADR-025). Rahasia.
    RelayOffer(String),
    /// Jawaban HP (H→C).
    RelayResult(u8),
    ClipboardState {
        active: bool,
        message: String,
    },
    Goodbye,
    /// Tipe yang tidak dikenal: dibawa apa adanya agar bisa dilewati.
    Unknown {
        msg_type: u16,
        payload: Vec<u8>,
    },
}

impl Message {
    pub fn msg_type(&self) -> u16 {
        use msg_type as t;
        match self {
            Self::Hello(_) => t::HELLO,
            Self::Welcome(_) => t::WELCOME,
            Self::Error { .. } => t::ERROR,
            Self::PairingRequired { .. } => t::PAIRING_REQUIRED,
            Self::PairNonce(_) => t::PAIR_NONCE,
            Self::PairReveal(_) => t::PAIR_REVEAL,
            Self::PairConfirm { .. } => t::PAIR_CONFIRM,
            Self::PairResult(_) => t::PAIR_RESULT,
            Self::Ping { .. } => t::PING,
            Self::Pong { .. } => t::PONG,
            Self::RequestKeyframe => t::REQUEST_KEYFRAME,
            Self::ProbeClick { .. } => t::PROBE_CLICK,
            Self::ProbeAck { .. } => t::PROBE_ACK,
            Self::LaunchApp { .. } => t::LAUNCH_APP,
            Self::Stats { .. } => t::STATS,
            Self::ShowDesktop { .. } => t::SHOW_DESKTOP,
            Self::Mouse(_) => t::MOUSE,
            Self::Key(_) => t::KEY,
            Self::Text(_) => t::TEXT,
            Self::ClipboardEnable(_) => t::CLIPBOARD_ENABLE,
            Self::ClipboardText(_) => t::CLIPBOARD_TEXT,
            Self::ClipboardState { .. } => t::CLIPBOARD_STATE,
            Self::Goodbye => t::GOODBYE,
            Self::RelayOffer(_) => t::RELAY_OFFER,
            Self::RelayResult(_) => t::RELAY_RESULT,
            Self::Unknown { msg_type, .. } => *msg_type,
        }
    }

    /// Payload saja, tanpa header frame.
    pub fn encode_payload(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        match self {
            Self::Hello(h) => {
                w.u32(MAGIC).u16(h.version).u16(0);
                w.str(&h.client_name)?.str(&h.launch)?;
                w.u16(h.fps).u8(h.flags).u32(h.resume_session_id);
            }
            Self::Welcome(m) => {
                w.u32(m.session_id).u16(m.width).u16(m.height).u16(m.dpi);
                w.u8(m.codec).u8(0).u64(m.host_time_us);
                if let Some(fps) = m.fps {
                    w.u16(fps);
                    if let Some(caps) = m.capabilities {
                        w.u32(caps);
                    }
                }
            }
            Self::Error { code, message } => {
                w.u32(*code).str(message)?;
            }
            Self::PairingRequired {
                phone_name,
                commitment,
            } => {
                w.str(phone_name)?.raw(commitment);
            }
            Self::PairNonce(n) | Self::PairReveal(n) => {
                w.raw(n);
            }
            Self::PairConfirm { same } => {
                w.u8(u8::from(*same));
            }
            Self::PairResult(r) => {
                w.u8(*r);
            }
            Self::Ping {
                seq,
                client_time_us,
            } => {
                w.u32(*seq).u64(*client_time_us);
            }
            Self::Pong {
                seq,
                client_time_us,
                host_time_us,
            } => {
                w.u32(*seq).u64(*client_time_us).u64(*host_time_us);
            }
            Self::RequestKeyframe | Self::Goodbye => {}
            Self::ProbeClick {
                probe_id,
                client_time_us: t,
            }
            | Self::ProbeAck {
                probe_id,
                host_time_us: t,
            } => {
                w.u32(*probe_id).u64(*t);
            }
            Self::LaunchApp {
                component,
                freeform,
            } => {
                w.str(component)?.u8(u8::from(*freeform));
            }
            Self::Stats {
                frames_encoded,
                bytes_sent,
                frames_dropped,
            } => {
                w.u32(*frames_encoded).u32(*bytes_sent).u32(*frames_dropped);
            }
            Self::ShowDesktop { open_start } => {
                w.u8(u8::from(*open_start));
            }
            Self::Mouse(m) => {
                w.u8(m.action).u8(m.button).u16(m.buttons).u16(m.x).u16(m.y);
                w.u32(m.meta).f32(m.scroll_h).f32(m.scroll_v);
            }
            Self::Key(k) => {
                w.u8(k.action)
                    .u8(0)
                    .u16(k.repeat)
                    .u32(k.keycode)
                    .u32(k.meta);
            }
            Self::RelayOffer(code) => {
                w.str(code)?;
            }
            Self::RelayResult(status) => {
                w.u8(*status);
            }
            Self::Text(s) => {
                w.str(s)?;
            }
            Self::ClipboardEnable(on) => {
                w.u8(u8::from(*on));
            }
            Self::ClipboardText(s) => {
                if s.len() > MAX_CLIPBOARD {
                    return Err(EncodeError::TooLarge {
                        length: s.len(),
                        max: MAX_CLIPBOARD,
                    });
                }
                w.str(s)?;
            }
            Self::ClipboardState { active, message } => {
                w.u8(u8::from(*active)).str(message)?;
            }
            Self::Unknown { payload, .. } => {
                w.raw(payload);
            }
        }
        Ok(w.into_bytes())
    }

    /// Frame lengkap siap dikirim.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        encode_frame(self.msg_type(), &self.encode_payload()?)
    }

    /// Membaca payload satu frame. Byte sisa di akhir diabaikan.
    pub fn decode(ty: u16, payload: &[u8]) -> Result<Self, DecodeError> {
        use msg_type as t;
        let mut r = Reader::new(payload);
        let flag = |v: u8| v != 0;
        Ok(match ty {
            t::HELLO => {
                if r.u32()? != MAGIC {
                    return Err(DecodeError::Invalid("HELLO magic"));
                }
                let version = r.u16()?;
                let _reserved = r.u16()?;
                let client_name = r.str()?;
                // Field berikut ditambahkan bertahap; host Kotlin menerima bila tidak ada.
                let launch = r.optional(1, Reader::str)?.unwrap_or_default();
                let fps = r.optional(2, Reader::u16)?.unwrap_or(0);
                let flags = r.optional(1, Reader::u8)?.unwrap_or(0);
                let resume_session_id = r.optional(4, Reader::u32)?.unwrap_or(0);
                Self::Hello(Hello {
                    version,
                    client_name,
                    launch,
                    fps,
                    flags,
                    resume_session_id,
                })
            }
            t::WELCOME => {
                let session_id = r.u32()?;
                let width = r.u16()?;
                let height = r.u16()?;
                let dpi = r.u16()?;
                let codec = r.u8()?;
                let _reserved = r.u8()?;
                let host_time_us = r.u64()?;
                let fps = r.optional(2, Reader::u16)?;
                let capabilities = if fps.is_some() {
                    r.optional(4, Reader::u32)?
                } else {
                    None
                };
                Self::Welcome(Welcome {
                    session_id,
                    width,
                    height,
                    dpi,
                    codec,
                    host_time_us,
                    fps,
                    capabilities,
                })
            }
            t::ERROR => Self::Error {
                code: r.u32()?,
                message: r.str()?,
            },
            t::PAIRING_REQUIRED => Self::PairingRequired {
                phone_name: r.str()?,
                commitment: r.array()?,
            },
            t::PAIR_NONCE | t::PAIR_REVEAL => {
                // Host Kotlin menuntut tepat 32 byte.
                if payload.len() != PAIR_NONCE_SIZE {
                    return Err(DecodeError::Invalid("panjang nonce pairing"));
                }
                let nonce = r.array()?;
                if ty == t::PAIR_NONCE {
                    Self::PairNonce(nonce)
                } else {
                    Self::PairReveal(nonce)
                }
            }
            t::PAIR_CONFIRM => Self::PairConfirm { same: r.u8()? == 1 },
            t::PAIR_RESULT => Self::PairResult(r.u8()?),
            t::PING => Self::Ping {
                seq: r.u32()?,
                client_time_us: r.u64()?,
            },
            t::PONG => Self::Pong {
                seq: r.u32()?,
                client_time_us: r.u64()?,
                host_time_us: r.u64()?,
            },
            t::REQUEST_KEYFRAME => Self::RequestKeyframe,
            t::PROBE_CLICK => Self::ProbeClick {
                probe_id: r.u32()?,
                client_time_us: r.u64()?,
            },
            t::PROBE_ACK => Self::ProbeAck {
                probe_id: r.u32()?,
                host_time_us: r.u64()?,
            },
            t::LAUNCH_APP => Self::LaunchApp {
                component: r.str()?,
                freeform: r.optional(1, Reader::u8)?.is_some_and(flag),
            },
            t::STATS => Self::Stats {
                frames_encoded: r.u32()?,
                bytes_sent: r.u32()?,
                frames_dropped: r.u32()?,
            },
            t::SHOW_DESKTOP => Self::ShowDesktop {
                open_start: r.optional(1, Reader::u8)?.is_some_and(flag),
            },
            t::MOUSE => Self::Mouse(Mouse {
                action: r.u8()?,
                button: r.u8()?,
                buttons: r.u16()?,
                x: r.u16()?,
                y: r.u16()?,
                meta: r.u32()?,
                scroll_h: r.f32()?,
                scroll_v: r.f32()?,
            }),
            t::KEY => {
                let action = r.u8()?;
                let _reserved = r.u8()?;
                Self::Key(Key {
                    action,
                    repeat: r.u16()?,
                    keycode: r.u32()?,
                    meta: r.u32()?,
                })
            }
            t::TEXT => Self::Text(r.str()?),
            t::CLIPBOARD_ENABLE => Self::ClipboardEnable(flag(r.u8()?)),
            t::CLIPBOARD_TEXT => {
                let text = r.str()?;
                if text.len() > MAX_CLIPBOARD {
                    return Err(DecodeError::TooLarge {
                        length: text.len() as u64,
                        max: MAX_CLIPBOARD as u64,
                    });
                }
                Self::ClipboardText(text)
            }
            t::CLIPBOARD_STATE => Self::ClipboardState {
                active: flag(r.u8()?),
                message: r.str()?,
            },
            t::GOODBYE => Self::Goodbye,
            t::RELAY_OFFER => Self::RelayOffer(r.str()?),
            t::RELAY_RESULT => Self::RelayResult(r.u8()?),
            other => Self::Unknown {
                msg_type: other,
                payload: payload.to_vec(),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_messages_round_trip() {
        for message in [
            Message::RelayOffer("deskpal-hp/x".into()),
            Message::RelayResult(2),
        ] {
            let payload = message.encode_payload().unwrap();
            assert_eq!(
                Message::decode(message.msg_type(), &payload).unwrap(),
                message
            );
        }
    }

    #[test]
    fn frame_header_rejects_oversized_length() {
        let mut h = [0u8; 8];
        h[4..].copy_from_slice(&65_537u32.to_le_bytes());
        assert!(matches!(
            decode_frame_header(&h),
            Err(DecodeError::TooLarge { .. })
        ));
        h[4..].copy_from_slice(&65_536u32.to_le_bytes());
        assert_eq!(decode_frame_header(&h).unwrap().length, 65_536);
    }

    #[test]
    fn old_host_welcome_has_no_optional_fields() {
        let full = Welcome {
            session_id: 7,
            width: 1920,
            height: 1080,
            dpi: 160,
            codec: crate::CODEC_H264,
            host_time_us: 99,
            fps: None,
            capabilities: None,
        };
        let payload = Message::Welcome(full.clone()).encode_payload().unwrap();
        assert_eq!(payload.len(), 20);
        assert_eq!(
            Message::decode(msg_type::WELCOME, &payload).unwrap(),
            Message::Welcome(full)
        );
    }

    #[test]
    fn minimal_hello_from_old_client_gets_defaults() {
        let mut w = Writer::new();
        w.u32(MAGIC).u16(1).u16(0).str("old").unwrap();
        let Message::Hello(h) = Message::decode(msg_type::HELLO, w.as_bytes()).unwrap() else {
            panic!("bukan HELLO");
        };
        assert_eq!(
            (h.launch.as_str(), h.fps, h.flags, h.resume_session_id),
            ("", 0, 0, 0)
        );
    }

    #[test]
    fn hello_with_wrong_magic_is_rejected() {
        let mut w = Writer::new();
        w.u32(0).u16(1).u16(0).str("x").unwrap();
        assert_eq!(
            Message::decode(msg_type::HELLO, w.as_bytes()),
            Err(DecodeError::Invalid("HELLO magic"))
        );
    }

    #[test]
    fn pair_nonce_must_be_exactly_32_bytes() {
        assert!(Message::decode(msg_type::PAIR_NONCE, &[0; 31]).is_err());
        assert!(Message::decode(msg_type::PAIR_NONCE, &[0; 33]).is_err());
        assert_eq!(
            Message::decode(msg_type::PAIR_NONCE, &[7; 32]).unwrap(),
            Message::PairNonce([7; 32])
        );
    }

    #[test]
    fn unknown_type_round_trips_and_trailing_bytes_are_ignored() {
        let m = Message::decode(0x7777, &[1, 2, 3]).unwrap();
        assert_eq!(
            m.encode().unwrap(),
            vec![0x77, 0x77, 0, 0, 3, 0, 0, 0, 1, 2, 3]
        );
        let ping = Message::decode(msg_type::PING, &[1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 9, 9]);
        assert_eq!(
            ping.unwrap(),
            Message::Ping {
                seq: 1,
                client_time_us: 2
            }
        );
    }

    #[test]
    fn clipboard_text_is_bounded() {
        let big = "a".repeat(MAX_CLIPBOARD + 1);
        assert!(Message::ClipboardText(big.clone()).encode().is_err());
        let mut w = Writer::new();
        w.str(&big).unwrap();
        assert!(Message::decode(msg_type::CLIPBOARD_TEXT, w.as_bytes()).is_err());
    }

    #[test]
    fn truncated_payload_is_an_error() {
        assert_eq!(
            Message::decode(msg_type::MOUSE, &[0; 19]),
            Err(DecodeError::Truncated)
        );
    }
}
