//! H.264 Annex-B -> tekstur NV12 lewat MFT dekoder bawaan Windows (DXVA, low latency).
//! Satu thread yang memberi masukan.

use std::mem::ManuallyDrop;

use link_proto::VideoKind;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D};
use windows::Win32::Media::MediaFoundation::{
    CMSH264DecoderMFT, IMFDXGIBuffer, IMFDXGIDeviceManager, IMFSample, IMFTransform,
    MF_E_NOTACCEPTING, MF_E_TRANSFORM_NEED_MORE_INPUT, MF_E_TRANSFORM_STREAM_CHANGE,
    MF_LOW_LATENCY, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE,
    MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_SUBTYPE, MF_SA_D3D11_AWARE, MF_VERSION,
    MFCreateDXGIDeviceManager, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample,
    MFMediaType_Video, MFSTARTUP_LITE, MFSampleExtension_CleanPoint, MFShutdown, MFStartup,
    MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, MFT_MESSAGE_NOTIFY_END_STREAMING,
    MFT_MESSAGE_NOTIFY_START_OF_STREAM, MFT_MESSAGE_SET_D3D_MANAGER, MFT_OUTPUT_DATA_BUFFER,
    MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES, MFT_OUTPUT_STREAM_PROVIDES_SAMPLES, MFVideoArea,
    MFVideoFormat_H264, MFVideoFormat_NV12, MFVideoInterlace_Progressive,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::Interface;

use crate::error::{Error, Result, win};
use crate::link::{VideoPacket, now_us};

/// Satu gambar hasil dekode di tekstur milik dekoder. Selama `sample` dipegang, dekoder tidak
/// memakai ulang teksturnya.
pub struct DecodedFrame {
    _sample: IMFSample,
    pub texture: ID3D11Texture2D,
    pub subresource: u32,
    pub width: u32,
    pub height: u32,
    /// Jam HP (waktu tangkap).
    pub pts_us: i64,
    pub received_us: i64,
    pub decoded_us: i64,
}

// SAFETY: sample Media Foundation dan tekstur D3D11 bersifat free-threaded; device-nya dibuat
// dengan proteksi multithread (lihat `renderer::create_device`).
unsafe impl Send for DecodedFrame {}

/// Menjaga pasangan `MFStartup`/`MFShutdown`. Harus dibuang paling akhir.
pub(crate) struct MediaFoundation;

impl MediaFoundation {
    pub(crate) fn start() -> Result<Self> {
        // SAFETY: tanpa prasyarat; dipasangkan dengan MFShutdown di Drop.
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }.map_err(win("MFStartup"))?;
        Ok(Self)
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        // SAFETY: MFStartup berhasil saat objek dibuat.
        let _ = unsafe { MFShutdown() };
    }
}

pub struct H264Decoder {
    // Urutan field = urutan drop.
    mft: IMFTransform,
    _manager: IMFDXGIDeviceManager,
    width: u32,
    height: u32,
    /// SPS/PPS, ditaruh di depan keyframe berikutnya.
    config: Vec<u8>,
    _mf: MediaFoundation,
}

// SAFETY: dibuat di thread MTA lalu dipindahkan sekali ke thread video; MFT free-threaded.
unsafe impl Send for H264Decoder {}

impl Drop for H264Decoder {
    fn drop(&mut self) {
        // SAFETY: mft valid sampai drop field.
        let _ = unsafe { self.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0) };
    }
}

impl H264Decoder {
    /// COM harus sudah diinisialisasi (MTA) di thread pemanggil.
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        let mf = MediaFoundation::start()?;
        // SAFETY: semua pointer keluaran dikelola pembungkus `windows`; manager hidup selama MFT.
        unsafe {
            let mft: IMFTransform =
                CoCreateInstance(&CMSH264DecoderMFT, None, CLSCTX_INPROC_SERVER)
                    .map_err(win("dekoder H.264 tidak tersedia"))?;
            let attributes = mft
                .GetAttributes()
                .map_err(win("IMFTransform::GetAttributes"))?;
            if attributes.GetUINT32(&MF_SA_D3D11_AWARE).unwrap_or(0) == 0 {
                return Err(no_dxva());
            }
            // Keluarkan gambar begitu selesai didekode (HP tidak mengirim B-frame).
            attributes
                .SetUINT32(&MF_LOW_LATENCY, 1)
                .map_err(win("MF_LOW_LATENCY"))?;

            let mut token = 0;
            let mut manager = None;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)
                .map_err(win("MFCreateDXGIDeviceManager"))?;
            let manager = manager.ok_or_else(no_dxva)?;
            manager
                .ResetDevice(device, token)
                .map_err(win("ResetDevice"))?;
            mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager.as_raw() as usize)
                .map_err(|_| no_dxva())?;

            let input = MFCreateMediaType().map_err(win("MFCreateMediaType"))?;
            input
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(win("SetGUID"))?;
            input
                .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)
                .map_err(win("SetGUID"))?;
            input
                .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(win("SetUINT32"))?;
            mft.SetInputType(0, &input, 0)
                .map_err(win("SetInputType(H264)"))?;

            let mut decoder = Self {
                mft,
                _manager: manager,
                width: 0,
                height: 0,
                config: Vec::new(),
                _mf: mf,
            };
            decoder.set_output_type()?;
            let info = decoder
                .mft
                .GetOutputStreamInfo(0)
                .map_err(win("GetOutputStreamInfo"))?;
            let provides =
                MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0;
            if info.dwFlags & provides as u32 == 0 {
                return Err(no_dxva());
            }
            decoder
                .mft
                .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
                .map_err(win("BEGIN_STREAMING"))?;
            decoder
                .mft
                .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
                .map_err(win("START_OF_STREAM"))?;
            Ok(decoder)
        }
    }

    /// Memilih keluaran NV12 dan ukuran yang terlihat (mis. 1080 di dalam permukaan 1088).
    fn set_output_type(&mut self) -> Result<()> {
        for index in 0.. {
            // SAFETY: MFT valid; aperture dibaca ke buffer seukuran MFVideoArea.
            unsafe {
                let kind = self
                    .mft
                    .GetOutputAvailableType(0, index)
                    .map_err(win("tidak ada keluaran NV12"))?;
                if kind.GetGUID(&MF_MT_SUBTYPE).map_err(win("GetGUID"))? != MFVideoFormat_NV12 {
                    continue;
                }
                self.mft
                    .SetOutputType(0, &kind, 0)
                    .map_err(win("SetOutputType"))?;
                let size = kind.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
                (self.width, self.height) = ((size >> 32) as u32, size as u32);
                let mut area = [0u8; size_of::<MFVideoArea>()];
                if kind
                    .GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut area, None)
                    .is_ok()
                {
                    let area: MFVideoArea = std::ptr::read_unaligned(area.as_ptr().cast());
                    (self.width, self.height) = (area.Area.cx as u32, area.Area.cy as u32);
                }
                return Ok(());
            }
        }
        unreachable!("GetOutputAvailableType gagal sebelum indeks habis")
    }

    /// Memberi satu paket (config atau frame); `on_frame` dipanggil untuk tiap gambar keluar.
    pub fn decode(
        &mut self,
        packet: &VideoPacket,
        on_frame: &mut dyn FnMut(DecodedFrame),
    ) -> Result<()> {
        match packet.kind {
            VideoKind::Config => {
                self.config.clone_from(&packet.data);
                return Ok(());
            }
            VideoKind::Other(_) => return Ok(()),
            VideoKind::Frame => {}
        }
        // Keyframe selalu didahului SPS/PPS agar bisa didekode sendiri.
        let prefix: &[u8] = if packet.keyframe { &self.config } else { &[] };
        let size = u32::try_from(prefix.len() + packet.data.len())
            .map_err(|_| Error::Protocol("paket video terlalu besar".into()))?;
        // SAFETY: buffer dikunci, diisi tepat `size` byte, lalu dibuka.
        let sample = unsafe {
            let buffer = MFCreateMemoryBuffer(size).map_err(win("MFCreateMemoryBuffer"))?;
            let mut data = std::ptr::null_mut();
            buffer.Lock(&mut data, None, None).map_err(win("Lock"))?;
            std::ptr::copy_nonoverlapping(prefix.as_ptr(), data, prefix.len());
            std::ptr::copy_nonoverlapping(
                packet.data.as_ptr(),
                data.add(prefix.len()),
                packet.data.len(),
            );
            buffer.Unlock().map_err(win("Unlock"))?;
            buffer
                .SetCurrentLength(size)
                .map_err(win("SetCurrentLength"))?;
            let sample = MFCreateSample().map_err(win("MFCreateSample"))?;
            sample.AddBuffer(&buffer).map_err(win("AddBuffer"))?;
            sample
                .SetSampleTime(packet.pts_us as i64 * 10) // satuan 100 ns
                .map_err(win("SetSampleTime"))?;
            if packet.keyframe {
                sample
                    .SetUINT32(&MFSampleExtension_CleanPoint, 1)
                    .map_err(win("CleanPoint"))?;
            }
            sample
        };
        // SAFETY: MFT dan sample valid.
        let mut fed = unsafe { self.mft.ProcessInput(0, &sample, 0) };
        if fed.as_ref().is_err_and(|e| e.code() == MF_E_NOTACCEPTING) {
            // Ada keluaran tertunda: kuras dulu, coba sekali lagi.
            self.drain(packet.received_us, on_frame)?;
            // SAFETY: sama seperti di atas.
            fed = unsafe { self.mft.ProcessInput(0, &sample, 0) };
        }
        fed.map_err(win("ProcessInput"))?;
        self.drain(packet.received_us, on_frame)
    }

    fn drain(&mut self, received_us: i64, on_frame: &mut dyn FnMut(DecodedFrame)) -> Result<()> {
        loop {
            let mut out = [MFT_OUTPUT_DATA_BUFFER::default()];
            let mut status = 0;
            // SAFETY: satu buffer keluaran; MFT yang mengalokasikan sample.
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
                Err(e) => return Err(win("ProcessOutput")(e)),
            }
            let Some(sample) = sample else { continue };
            // SAFETY: GetResource menulis satu referensi ID3D11Texture2D ke `texture`.
            let frame = unsafe {
                let buffer: IMFDXGIBuffer = sample
                    .GetBufferByIndex(0)
                    .and_then(|b| b.cast())
                    .map_err(win("keluaran dekoder bukan tekstur D3D11"))?;
                let mut texture: Option<ID3D11Texture2D> = None;
                buffer
                    .GetResource(
                        &ID3D11Texture2D::IID,
                        std::ptr::from_mut(&mut texture).cast(),
                    )
                    .map_err(win("IMFDXGIBuffer::GetResource"))?;
                let texture = texture
                    .ok_or_else(|| Error::Protocol("dekoder tidak memberi tekstur".into()))?;
                DecodedFrame {
                    texture,
                    subresource: buffer
                        .GetSubresourceIndex()
                        .map_err(win("GetSubresourceIndex"))?,
                    width: self.width,
                    height: self.height,
                    pts_us: sample.GetSampleTime().unwrap_or(0) / 10,
                    received_us,
                    decoded_us: now_us(),
                    _sample: sample,
                }
            };
            on_frame(frame);
        }
    }
}

fn no_dxva() -> Error {
    Error::Refused("PC ini tidak mendukung dekode H.264 perangkat keras (DXVA)".into())
}
