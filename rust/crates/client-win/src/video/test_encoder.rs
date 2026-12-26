//! Hanya untuk tes: membuat aliran H.264 Annex-B polos (hitam/putih) dengan encoder perangkat
//! lunak bawaan Windows, agar jalur dekode + render teruji tanpa HP.

use std::mem::ManuallyDrop;

use windows::Win32::Media::MediaFoundation::{
    CMSH264EncoderMFT, IMFSample, IMFTransform, MF_E_TRANSFORM_NEED_MORE_INPUT, MF_LOW_LATENCY,
    MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE,
    MF_MT_SUBTYPE, MF_VERSION, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample,
    MFMediaType_Video, MFSTARTUP_LITE, MFSampleExtension_CleanPoint, MFStartup,
    MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, MFT_OUTPUT_DATA_BUFFER, MFVideoFormat_H264,
    MFVideoFormat_NV12, MFVideoInterlace_Progressive,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};

pub(crate) const BLACK_LUMA: u8 = 16;
pub(crate) const WHITE_LUMA: u8 = 235;

pub(crate) struct TestEncoder {
    mft: IMFTransform,
    size: (u32, u32),
    frame: i64,
}

impl TestEncoder {
    pub(crate) fn new(width: u32, height: u32) -> Self {
        // SAFETY: urutan standar MFT encoder; semua objek dikelola pembungkus `windows`.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_LITE).unwrap();
            let mft: IMFTransform =
                CoCreateInstance(&CMSH264EncoderMFT, None, CLSCTX_INPROC_SERVER).unwrap();
            mft.GetAttributes()
                .unwrap()
                .SetUINT32(&MF_LOW_LATENCY, 1)
                .unwrap();
            let media_type = |subtype| {
                let t = MFCreateMediaType().unwrap();
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
                t.SetGUID(&MF_MT_SUBTYPE, subtype).unwrap();
                t.SetUINT64(
                    &MF_MT_FRAME_SIZE,
                    u64::from(width) << 32 | u64::from(height),
                )
                .unwrap();
                t.SetUINT64(&MF_MT_FRAME_RATE, 60 << 32 | 1).unwrap();
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                    .unwrap();
                t
            };
            let output = media_type(&MFVideoFormat_H264);
            output.SetUINT32(&MF_MT_AVG_BITRATE, 4_000_000).unwrap();
            mft.SetOutputType(0, &output, 0).unwrap();
            mft.SetInputType(0, &media_type(&MFVideoFormat_NV12), 0)
                .unwrap();
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
                .unwrap();
            Self {
                mft,
                size: (width, height),
                frame: 0,
            }
        }
    }

    /// Satu gambar polos; mengembalikan paket yang keluar beserta tanda keyframe.
    pub(crate) fn encode(&mut self, luma: u8) -> Vec<(Vec<u8>, bool)> {
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        let total = w * h * 3 / 2;
        // SAFETY: buffer diisi tepat `total` byte selama terkunci; sample keluaran dialokasikan
        // di sini dan hasilnya disalin sebelum dilepas.
        unsafe {
            let buffer = MFCreateMemoryBuffer(total as u32).unwrap();
            let mut data = std::ptr::null_mut();
            buffer.Lock(&mut data, None, None).unwrap();
            std::ptr::write_bytes(data, luma, w * h);
            std::ptr::write_bytes(data.add(w * h), 128, w * h / 2);
            buffer.Unlock().unwrap();
            buffer.SetCurrentLength(total as u32).unwrap();
            let sample = MFCreateSample().unwrap();
            sample.AddBuffer(&buffer).unwrap();
            sample.SetSampleTime(self.frame * 166_667).unwrap();
            sample.SetSampleDuration(166_667).unwrap();
            self.frame += 1;
            self.mft.ProcessInput(0, &sample, 0).unwrap();

            let mut packets = Vec::new();
            loop {
                let size = self.mft.GetOutputStreamInfo(0).unwrap().cbSize;
                let out_sample: IMFSample = MFCreateSample().unwrap();
                out_sample
                    .AddBuffer(&MFCreateMemoryBuffer(size.max(1 << 20)).unwrap())
                    .unwrap();
                let mut out = [MFT_OUTPUT_DATA_BUFFER {
                    pSample: ManuallyDrop::new(Some(out_sample)),
                    ..Default::default()
                }];
                let mut status = 0;
                let result = self.mft.ProcessOutput(0, &mut out, &mut status);
                let [out] = out;
                let produced = ManuallyDrop::into_inner(out.pSample);
                drop(ManuallyDrop::into_inner(out.pEvents));
                match result {
                    Ok(()) => {}
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                    Err(e) => panic!("encoder: {e}"),
                }
                let produced = produced.unwrap();
                let keyframe = produced
                    .GetUINT32(&MFSampleExtension_CleanPoint)
                    .unwrap_or(0)
                    != 0;
                let joined = produced.ConvertToContiguousBuffer().unwrap();
                let (mut data, mut len) = (std::ptr::null_mut(), 0);
                joined.Lock(&mut data, None, Some(&mut len)).unwrap();
                packets.push((
                    std::slice::from_raw_parts(data, len as usize).to_vec(),
                    keyframe,
                ));
                joined.Unlock().unwrap();
            }
            packets
        }
    }
}
