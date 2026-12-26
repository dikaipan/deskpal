//! Keluaran speaker WASAPI shared mode: float 48 kHz stereo, antrean perangkat 60 ms.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient,
    IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

use crate::error::{Error, Result, win};
use crate::link::now_us;

/// `WAVE_FORMAT_IEEE_FLOAT` (mmreg.h).
const FORMAT_FLOAT: u16 = 3;

pub struct WasapiOutput {
    client: IAudioClient,
    render: IAudioRenderClient,
    ready: HANDLE,
    buffer_frames: u32,
    playing: bool,
}

impl Drop for WasapiOutput {
    fn drop(&mut self) {
        // SAFETY: client valid; event milik objek ini dan ditutup sekali.
        unsafe {
            let _ = self.client.Stop();
            let _ = CloseHandle(self.ready);
        }
    }
}

impl WasapiOutput {
    /// COM harus sudah diinisialisasi di thread pemanggil.
    pub fn new() -> Result<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: FORMAT_FLOAT,
            nChannels: 2,
            nSamplesPerSec: 48_000,
            nAvgBytesPerSec: 48_000 * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        // SAFETY: parameter valid; OS mengonversi ke format perangkat.
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(win("MMDeviceEnumerator"))?;
            let endpoint = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(win("speaker tidak tersedia"))?;
            let client: IAudioClient = endpoint
                .Activate(CLSCTX_ALL, None)
                .map_err(win("IMMDevice::Activate"))?;
            client
                .Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                        | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
                        | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                    600_000, // 60 ms dalam satuan 100 ns
                    0,
                    &format,
                    None,
                )
                .map_err(win("IAudioClient::Initialize"))?;
            let buffer_frames = client.GetBufferSize().map_err(win("GetBufferSize"))?;
            let render: IAudioRenderClient = client.GetService().map_err(win("GetService"))?;
            let ready =
                CreateEventW(None, false, false, None).map_err(win("CreateEventW(audio)"))?;
            let output = Self {
                client,
                render,
                ready,
                buffer_frames,
                playing: false,
            };
            output
                .client
                .SetEventHandle(ready)
                .map_err(win("SetEventHandle"))?;
            Ok(output)
        }
    }

    pub fn queued_frames(&self) -> u32 {
        // SAFETY: client valid.
        unsafe { self.client.GetCurrentPadding() }.unwrap_or(0)
    }

    /// Membuang antrean (dipakai saat audio tertinggal).
    pub fn discard(&mut self) {
        // SAFETY: client valid; Reset hanya sah saat berhenti.
        unsafe {
            let _ = self.client.Stop();
            let _ = self.client.Reset();
        }
        self.playing = false;
    }

    /// Menulis PCM berselang-seling; menunggu ruang paling lama 200 ms.
    pub fn write(&mut self, stereo: &[f32], cancelled: &dyn Fn() -> bool) -> Result<()> {
        if !stereo.len().is_multiple_of(2) || stereo.iter().any(|s| !s.is_finite()) {
            return Err(Error::Protocol("PCM audio tidak valid".into()));
        }
        let total = stereo.len() / 2;
        let mut frame = 0;
        let deadline = now_us() + 200_000;
        while frame < total && !cancelled() {
            // SAFETY: client valid.
            let padding =
                unsafe { self.client.GetCurrentPadding() }.map_err(win("GetCurrentPadding"))?;
            let room = self.buffer_frames.saturating_sub(padding) as usize;
            let count = room.min(total - frame);
            if count == 0 {
                if now_us() >= deadline {
                    return Err(Error::Refused("speaker tidak mengosongkan antrean".into()));
                }
                // SAFETY: event milik objek ini.
                unsafe { WaitForSingleObject(self.ready, 20) };
                continue;
            }
            // SAFETY: GetBuffer memberi ruang `count` frame x 2 kanal float.
            unsafe {
                let data = self
                    .render
                    .GetBuffer(count as u32)
                    .map_err(win("GetBuffer"))?;
                std::ptr::copy_nonoverlapping(
                    stereo[frame * 2..].as_ptr().cast::<u8>(),
                    data,
                    count * 8,
                );
                self.render
                    .ReleaseBuffer(count as u32, 0)
                    .map_err(win("ReleaseBuffer"))?;
                if !self.playing {
                    self.client.Start().map_err(win("IAudioClient::Start"))?;
                    self.playing = true;
                }
            }
            frame += count;
        }
        Ok(())
    }
}
