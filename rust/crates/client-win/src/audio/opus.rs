//! Opus -> PCM float 48 kHz stereo lewat MFT dekoder Opus bawaan Windows (ADR-012).

use std::mem::ManuallyDrop;

use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFSample, IMFTransform, MF_E_NOTACCEPTING, MF_E_TRANSFORM_NEED_MORE_INPUT,
    MF_E_TRANSFORM_STREAM_CHANGE, MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_NUM_CHANNELS,
    MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_MT_USER_DATA,
    MFAudioFormat_Float, MFAudioFormat_Opus, MFAudioFormat_PCM, MFCreateMediaType,
    MFCreateMemoryBuffer, MFCreateSample, MFMediaType_Audio, MFT_CATEGORY_AUDIO_DECODER,
    MFT_ENUM_FLAG_SORTANDFILTER, MFT_ENUM_FLAG_SYNCMFT, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,
    MFT_MESSAGE_NOTIFY_START_OF_STREAM, MFT_OUTPUT_DATA_BUFFER, MFT_OUTPUT_STREAM_PROVIDES_SAMPLES,
    MFT_REGISTER_TYPE_INFO, MFTEnumEx,
};
use windows::Win32::System::Com::CoTaskMemFree;

use crate::error::{Error, Result, win};
use crate::video::MediaFoundation;

/// Paling banyak satu detik PCM stereo per paket masuk.
const MAX_SAMPLES: usize = 48_000 * 2;

pub struct OpusDecoder {
    // Urutan field = urutan drop.
    mft: IMFTransform,
    floating: bool,
    output_size: u32,
    provides_samples: bool,
    _mf: MediaFoundation,
}

/// OpusHead versi 1, stereo, mapping family 0.
fn valid_head(head: &[u8; 19]) -> bool {
    head.starts_with(b"OpusHead") && head[8] == 1 && head[9] == 2 && head[18] == 0
}

fn find_decoder() -> Result<IMFTransform> {
    let input = MFT_REGISTER_TYPE_INFO {
        guidMajorType: MFMediaType_Audio,
        guidSubtype: MFAudioFormat_Opus,
    };
    let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    // SAFETY: MFTEnumEx mengalokasikan larik `count` elemen; tiap elemen diambil (lalu dilepas)
    // dan lariknya dibebaskan dengan CoTaskMemFree.
    unsafe {
        MFTEnumEx(
            MFT_CATEGORY_AUDIO_DECODER,
            MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER,
            Some(&input),
            None,
            &mut list,
            &mut count,
        )
        .map_err(win("MFTEnumEx(Opus)"))?;
        let mut found = None;
        for i in 0..count as usize {
            if let Some(activate) = std::ptr::read(list.add(i))
                && found.is_none()
            {
                found = activate.ActivateObject::<IMFTransform>().ok();
            }
        }
        CoTaskMemFree(Some(list.cast()));
        found.ok_or_else(|| Error::Refused("dekoder Opus Windows tidak tersedia".into()))
    }
}

impl OpusDecoder {
    /// COM (MTA) harus sudah diinisialisasi di thread pemanggil.
    pub fn new(head: &[u8; 19]) -> Result<Self> {
        if !valid_head(head) {
            return Err(Error::Protocol("konfigurasi Opus tidak valid".into()));
        }
        let mf = MediaFoundation::start()?;
        let mft = find_decoder()?;
        // SAFETY: tipe media dan MFT valid selama panggilan.
        unsafe {
            let input = MFCreateMediaType().map_err(win("MFCreateMediaType"))?;
            input
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                .map_err(win("SetGUID"))?;
            input
                .SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Opus)
                .map_err(win("SetGUID"))?;
            input
                .SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)
                .map_err(win("SetUINT32"))?;
            input
                .SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000)
                .map_err(win("SetUINT32"))?;
            input
                .SetBlob(&MF_MT_USER_DATA, head)
                .map_err(win("SetBlob(OpusHead)"))?;
            mft.SetInputType(0, &input, 0)
                .map_err(win("SetInputType(Opus)"))?;
        }
        let mut decoder = Self {
            mft,
            floating: false,
            output_size: 0,
            provides_samples: false,
            _mf: mf,
        };
        decoder.set_output_type()?;
        // SAFETY: MFT valid.
        unsafe {
            decoder
                .mft
                .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
                .map_err(win("BEGIN_STREAMING"))?;
            decoder
                .mft
                .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
                .map_err(win("START_OF_STREAM"))?;
        }
        Ok(decoder)
    }

    fn set_output_type(&mut self) -> Result<()> {
        for index in 0.. {
            // SAFETY: MFT valid; indeks di luar daftar menghasilkan galat.
            unsafe {
                let Ok(kind) = self.mft.GetOutputAvailableType(0, index) else {
                    break;
                };
                let subtype = kind.GetGUID(&MF_MT_SUBTYPE).unwrap_or_default();
                let rate = kind.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).unwrap_or(0);
                let channels = kind.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(0);
                let bits = kind.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE).unwrap_or(0);
                let floating = subtype == MFAudioFormat_Float && bits == 32;
                if rate != 48_000
                    || channels != 2
                    || !(floating || (subtype == MFAudioFormat_PCM && bits == 16))
                    || self.mft.SetOutputType(0, &kind, 0).is_err()
                {
                    continue;
                }
                let info = self
                    .mft
                    .GetOutputStreamInfo(0)
                    .map_err(win("GetOutputStreamInfo"))?;
                self.floating = floating;
                // Cukup untuk paket Opus terpanjang (120 ms).
                self.output_size = info.cbSize.max(48_000 * 2 * 4 * 120 / 1000);
                self.provides_samples =
                    info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0;
                return Ok(());
            }
        }
        Err(Error::Refused(
            "dekoder Opus tidak menyediakan PCM stereo 48 kHz".into(),
        ))
    }

    /// Mendekode satu paket; hasilnya PCM berselang-seling kiri/kanan.
    pub fn decode(&mut self, packet: &[u8], pts_us: i64) -> Result<Vec<f32>> {
        let size = u32::try_from(packet.len())
            .ok()
            .filter(|&n| (1..=65_536).contains(&n))
            .ok_or_else(|| Error::Protocol("paket Opus tidak valid".into()))?;
        // SAFETY: buffer dikunci, diisi tepat `size` byte, lalu dibuka.
        let sample = unsafe {
            let buffer = MFCreateMemoryBuffer(size).map_err(win("MFCreateMemoryBuffer"))?;
            let mut data = std::ptr::null_mut();
            buffer.Lock(&mut data, None, None).map_err(win("Lock"))?;
            std::ptr::copy_nonoverlapping(packet.as_ptr(), data, packet.len());
            buffer.Unlock().map_err(win("Unlock"))?;
            buffer
                .SetCurrentLength(size)
                .map_err(win("SetCurrentLength"))?;
            let sample = MFCreateSample().map_err(win("MFCreateSample"))?;
            sample.AddBuffer(&buffer).map_err(win("AddBuffer"))?;
            sample
                .SetSampleTime(pts_us.saturating_mul(10))
                .map_err(win("SetSampleTime"))?;
            sample
                .SetSampleDuration(200_000)
                .map_err(win("SetSampleDuration"))?;
            sample
        };
        let mut pcm = Vec::new();
        // SAFETY: MFT dan sample valid.
        let mut fed = unsafe { self.mft.ProcessInput(0, &sample, 0) };
        if fed.as_ref().is_err_and(|e| e.code() == MF_E_NOTACCEPTING) {
            self.drain(&mut pcm)?;
            // SAFETY: sama seperti di atas.
            fed = unsafe { self.mft.ProcessInput(0, &sample, 0) };
        }
        fed.map_err(win("ProcessInput(Opus)"))?;
        self.drain(&mut pcm)?;
        Ok(pcm)
    }

    fn new_output_sample(&self) -> Result<IMFSample> {
        // SAFETY: alokasi biasa.
        unsafe {
            let sample = MFCreateSample().map_err(win("MFCreateSample"))?;
            let buffer =
                MFCreateMemoryBuffer(self.output_size).map_err(win("MFCreateMemoryBuffer"))?;
            sample.AddBuffer(&buffer).map_err(win("AddBuffer"))?;
            Ok(sample)
        }
    }

    fn drain(&mut self, pcm: &mut Vec<f32>) -> Result<()> {
        for _ in 0..16 {
            let mut out = [MFT_OUTPUT_DATA_BUFFER::default()];
            if !self.provides_samples {
                out[0].pSample = ManuallyDrop::new(Some(self.new_output_sample()?));
            }
            let mut status = 0;
            // SAFETY: satu buffer keluaran.
            let result = unsafe { self.mft.ProcessOutput(0, &mut out, &mut status) };
            let [out] = out;
            // Ambil alih referensi COM agar selalu dilepas.
            let sample = ManuallyDrop::into_inner(out.pSample);
            drop(ManuallyDrop::into_inner(out.pEvents));
            match result {
                Ok(()) => {}
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(()),
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    self.set_output_type()?;
                    continue;
                }
                Err(e) => return Err(win("ProcessOutput(Opus)")(e)),
            }
            let Some(sample) = sample else { continue };
            // SAFETY: buffer dikunci selama dibaca; `length` byte valid.
            unsafe {
                let buffer = sample
                    .ConvertToContiguousBuffer()
                    .map_err(win("ConvertToContiguousBuffer"))?;
                let mut data = std::ptr::null_mut();
                let mut length = 0;
                buffer
                    .Lock(&mut data, None, Some(&mut length))
                    .map_err(win("Lock"))?;
                let bytes = std::slice::from_raw_parts(data, length as usize);
                if self.floating {
                    pcm.extend(
                        bytes
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|&c| f32::from_le_bytes(c)),
                    );
                } else {
                    pcm.extend(
                        bytes
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|&c| f32::from(i16::from_le_bytes(c)) / 32768.0),
                    );
                }
                buffer.Unlock().map_err(win("Unlock"))?;
            }
            if pcm.len() > MAX_SAMPLES {
                return Err(Error::Protocol("keluaran Opus terlalu besar".into()));
            }
        }
        Err(Error::Protocol("keluaran Opus tidak berhenti".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    pub(crate) const HEAD: [u8; 19] = *b"OpusHead\x01\x02\x38\x01\x80\xbb\0\0\0\0\0";

    #[test]
    fn decodes_silent_packets_with_the_windows_decoder() {
        // SAFETY: COM dibiarkan aktif sampai thread tes selesai.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .unwrap();
        let mut decoder = OpusDecoder::new(&HEAD).unwrap();
        // CELT fullband stereo 20 ms berisi hening (TOC 0xFC).
        let mut samples = 0;
        for i in 0..10 {
            let pcm = decoder.decode(&[0xFC, 0xFF, 0xFE], i * 20_000).unwrap();
            assert!(pcm.len().is_multiple_of(2));
            assert!(pcm.iter().all(|s| s.abs() < 0.01));
            samples += pcm.len();
        }
        assert!(samples >= 960 * 2 * 8, "hanya {samples} sampel");
    }

    #[test]
    fn rejects_other_heads() {
        let mut mono = HEAD;
        mono[9] = 1;
        assert!(!valid_head(&mono));
        assert!(valid_head(&HEAD));
    }
}
