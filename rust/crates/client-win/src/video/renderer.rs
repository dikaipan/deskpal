//! Swap chain D3D11: video processor mengubah NV12 milik dekoder ke back buffer (letterbox),
//! lalu Direct2D/DirectWrite menggambar teks overlay.

use std::collections::HashMap;
use std::mem::ManuallyDrop;

use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_MULTI_THREADED, D2D1CreateFactory, ID2D1Bitmap1, ID2D1DeviceContext,
    ID2D1Factory1, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11_VIDEO_COLOR, D3D11_VIDEO_COLOR_0,
    D3D11_VIDEO_COLOR_RGBA, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
    D3D11_VIDEO_PROCESSOR_COLOR_SPACE, D3D11_VIDEO_PROCESSOR_CONTENT_DESC,
    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC,
    D3D11_VIDEO_PROCESSOR_STREAM, D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
    D3D11_VPIV_DIMENSION_TEXTURE2D, D3D11_VPOV_DIMENSION_TEXTURE2D, D3D11CreateDevice,
    ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D, ID3D11VideoContext,
    ID3D11VideoDevice, ID3D11VideoProcessor, ID3D11VideoProcessorEnumerator,
    ID3D11VideoProcessorInputView, ID3D11VideoProcessorOutputView,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL, DWRITE_TEXT_METRICS,
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_NV12, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_FEATURE_PRESENT_ALLOW_TEARING, DXGI_MWA_NO_ALT_ENTER, DXGI_PRESENT,
    DXGI_PRESENT_ALLOW_TEARING, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactory2, IDXGIFactory5, IDXGISurface,
    IDXGISwapChain1,
};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows::core::{BOOL, Interface, w};

use super::DecodedFrame;
use crate::error::{Error, Result, win};
use crate::input::Letterbox;

/// Blok yang dibaca pengukur latensi di dalam kotak uji 160×160 di kiri atas.
const PROBE_BLOCK: u32 = 32;
const PROBE_OFFSET: u32 = 32;

/// Device D3D11 bersama dekoder (thread video) dan renderer (thread UI).
pub fn create_device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let mut device = None;
    let mut context = None;
    // SAFETY: pointer keluaran valid; flag dan level konstan.
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
    }
    .map_err(win("D3D11CreateDevice"))?;
    let (Some(device), Some(context)) = (device, context) else {
        return Err(Error::Refused("D3D11 tidak tersedia".into()));
    };
    let mt: ID3D11Multithread = device.cast().map_err(win("ID3D11Multithread"))?;
    // SAFETY: antarmuka valid.
    let _ = unsafe { mt.SetMultithreadProtected(true) };
    Ok((device, context))
}

struct VideoPipe {
    enumerator: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    output: ID3D11VideoProcessorOutputView,
    input_size: (u32, u32),
    /// Dekoder memakai sekumpulan kecil tekstur; simpan satu view per (tekstur, slice).
    inputs: HashMap<(usize, u32), ID3D11VideoProcessorInputView>,
}

pub struct Renderer {
    // Urutan field = urutan drop: objek turunan dulu, device terakhir.
    pipe: Option<VideoPipe>,
    target: Option<ID2D1Bitmap1>,
    text_brush: ID2D1SolidColorBrush,
    box_brush: ID2D1SolidColorBrush,
    text_format: IDWriteTextFormat,
    dwrite: IDWriteFactory,
    d2d: ID2D1DeviceContext,
    swap_chain: IDXGISwapChain1,
    video_context: ID3D11VideoContext,
    video_device: ID3D11VideoDevice,
    context: ID3D11DeviceContext,
    allow_tearing: bool,
    size: (u32, u32),
}

const WHITE: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
const BLACK: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

impl Renderer {
    pub fn new(hwnd: HWND, device: &ID3D11Device, context: &ID3D11DeviceContext) -> Result<Self> {
        // SAFETY: semua objek dibuat dari device yang sama; struktur deskripsi hidup selama
        // panggilan; `hwnd` jendela hidup milik thread ini.
        unsafe {
            let video_device: ID3D11VideoDevice = device
                .cast()
                .map_err(win("GPU tanpa dukungan video D3D11"))?;
            let video_context: ID3D11VideoContext = context
                .cast()
                .map_err(win("GPU tanpa dukungan video D3D11"))?;
            let dxgi: IDXGIDevice = device.cast().map_err(win("IDXGIDevice"))?;
            let factory: IDXGIFactory2 = dxgi
                .GetAdapter()
                .and_then(|a| a.GetParent())
                .map_err(win("IDXGIFactory2"))?;

            let mut tearing = BOOL(0);
            let allow_tearing = factory.cast::<IDXGIFactory5>().is_ok_and(|f| {
                f.CheckFeatureSupport(
                    DXGI_FEATURE_PRESENT_ALLOW_TEARING,
                    std::ptr::from_mut(&mut tearing).cast(),
                    size_of::<BOOL>() as u32,
                )
                .is_ok()
                    && tearing.as_bool()
            });

            let size = client_size(hwnd);
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0,
                Height: size.1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                // Dibutuhkan output view video processor.
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                Flags: swap_flags(allow_tearing).0 as u32,
                ..Default::default()
            };
            let swap_chain = factory
                .CreateSwapChainForHwnd(device, hwnd, &desc, None, None)
                .map_err(win("CreateSwapChainForHwnd"))?;
            let _ = factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);

            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)
                    .map_err(win("D2D1CreateFactory"))?;
            let d2d = d2d_factory
                .CreateDevice(&dxgi)
                .and_then(|d| d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE))
                .map_err(win("Direct2D"))?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(win("DWriteCreateFactory"))?;
            let text_format = dwrite
                .CreateTextFormat(
                    w!("Consolas"),
                    None,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    15.0,
                    w!("en-us"),
                )
                .map_err(win("CreateTextFormat"))?;
            let text_brush = d2d
                .CreateSolidColorBrush(&WHITE, None)
                .map_err(win("CreateSolidColorBrush"))?;
            let box_brush = d2d
                .CreateSolidColorBrush(&D2D1_COLOR_F { a: 0.6, ..BLACK }, None)
                .map_err(win("CreateSolidColorBrush"))?;

            let mut renderer = Self {
                pipe: None,
                target: None,
                text_brush,
                box_brush,
                text_format,
                dwrite,
                d2d,
                swap_chain,
                video_context,
                video_device,
                context: context.clone(),
                allow_tearing,
                size,
            };
            renderer.create_target()?;
            Ok(renderer)
        }
    }

    fn create_target(&mut self) -> Result<()> {
        // SAFETY: back buffer milik swap chain yang hidup.
        unsafe {
            let surface: IDXGISurface = self.swap_chain.GetBuffer(0).map_err(win("GetBuffer"))?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let target = self
                .d2d
                .CreateBitmapFromDxgiSurface(&surface, Some(&props))
                .map_err(win("CreateBitmapFromDxgiSurface"))?;
            self.d2d.SetTarget(&target);
            self.target = Some(target);
        }
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        if width == 0 || height == 0 || (width, height) == self.size {
            return Ok(());
        }
        // SAFETY: semua referensi ke back buffer dilepas sebelum ResizeBuffers.
        unsafe {
            self.d2d.SetTarget(None);
            self.target = None;
            self.pipe = None;
            self.context.ClearState();
            self.context.Flush();
            self.swap_chain
                .ResizeBuffers(
                    0,
                    width,
                    height,
                    DXGI_FORMAT_UNKNOWN,
                    swap_flags(self.allow_tearing),
                )
                .map_err(win("ResizeBuffers"))?;
        }
        self.size = (width, height);
        self.create_target()
    }

    fn create_pipe(&self, input: (u32, u32)) -> windows::core::Result<VideoPipe> {
        let (width, height) = self.size;
        let desc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputWidth: input.0,
            InputHeight: input.1,
            OutputWidth: width,
            OutputHeight: height,
            Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
            ..Default::default()
        };
        // SAFETY: deskripsi dan rect hidup selama panggilan; objek dari device yang sama.
        unsafe {
            let enumerator = self.video_device.CreateVideoProcessorEnumerator(&desc)?;
            let processor = self.video_device.CreateVideoProcessor(&enumerator, 0)?;
            let back: ID3D11Texture2D = self.swap_chain.GetBuffer(0)?;
            let view = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                ..Default::default()
            };
            let mut output = None;
            self.video_device.CreateVideoProcessorOutputView(
                &back,
                &enumerator,
                &view,
                Some(&mut output),
            )?;
            let output = output.ok_or_else(windows::core::Error::empty)?;

            let context = &self.video_context;
            // Encoder Android memberi BT.709 rentang terbatas; back buffer RGB rentang penuh.
            // Bit: YCbCr_Matrix = bit 2, Nominal_Range = bit 4–5 (1 = 16..235, 2 = 0..255).
            let stream_space = D3D11_VIDEO_PROCESSOR_COLOR_SPACE {
                _bitfield: (1 << 2) | (1 << 4),
            };
            context.VideoProcessorSetStreamColorSpace(&processor, 0, &stream_space);
            let output_space = D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 2 << 4 };
            context.VideoProcessorSetOutputColorSpace(&processor, &output_space);
            context.VideoProcessorSetStreamFrameFormat(
                &processor,
                0,
                D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            );
            // Jangan biarkan driver melakukan pemrosesan otomatis.
            context.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);

            let signed = (width as i32, height as i32);
            let target = RECT {
                left: 0,
                top: 0,
                right: signed.0,
                bottom: signed.1,
            };
            let source = RECT {
                left: 0,
                top: 0,
                right: input.0 as i32,
                bottom: input.1 as i32,
            };
            let lb = Letterbox::new(signed, input).ok_or_else(windows::core::Error::empty)?;
            let dest = RECT {
                left: lb.x as i32,
                top: lb.y as i32,
                right: lb.x as i32 + lb.width as i32,
                bottom: lb.y as i32 + lb.height as i32,
            };
            context.VideoProcessorSetStreamSourceRect(&processor, 0, true, Some(&source));
            context.VideoProcessorSetStreamDestRect(&processor, 0, true, Some(&dest));
            context.VideoProcessorSetOutputTargetRect(&processor, true, Some(&target));
            let black = D3D11_VIDEO_COLOR {
                Anonymous: D3D11_VIDEO_COLOR_0 {
                    RGBA: D3D11_VIDEO_COLOR_RGBA {
                        R: 0.0,
                        G: 0.0,
                        B: 0.0,
                        A: 1.0,
                    },
                },
            };
            context.VideoProcessorSetOutputBackgroundColor(&processor, false, &black);
            Ok(VideoPipe {
                enumerator,
                processor,
                output,
                input_size: input,
                inputs: HashMap::new(),
            })
        }
    }

    fn draw_video(&mut self, frame: &DecodedFrame) -> windows::core::Result<()> {
        let size = (frame.width, frame.height);
        if self.pipe.as_ref().is_none_or(|p| p.input_size != size) {
            self.pipe = None;
            self.pipe = Some(self.create_pipe(size)?);
        }
        let Some(pipe) = self.pipe.as_mut() else {
            return Err(windows::core::Error::empty());
        };
        let key = (frame.texture.as_raw() as usize, frame.subresource);
        if !pipe.inputs.contains_key(&key) {
            let mut desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                ..Default::default()
            };
            desc.Anonymous.Texture2D.ArraySlice = frame.subresource;
            let mut view = None;
            // SAFETY: tekstur dari device yang sama; view menahan referensi teksturnya sehingga
            // alamat pada kunci tidak dipakai ulang selama view ada.
            unsafe {
                self.video_device.CreateVideoProcessorInputView(
                    &frame.texture,
                    &pipe.enumerator,
                    &desc,
                    Some(&mut view),
                )?;
            }
            if pipe.inputs.len() > 64 {
                pipe.inputs.clear(); // dekoder pindah ke kumpulan tekstur baru
            }
            pipe.inputs
                .insert(key, view.ok_or_else(windows::core::Error::empty)?);
        }
        let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: true.into(),
            pInputSurface: ManuallyDrop::new(pipe.inputs.get(&key).cloned()),
            ..Default::default()
        };
        // SAFETY: stream dan view hidup selama panggilan.
        let result = unsafe {
            self.video_context.VideoProcessorBlt(
                &pipe.processor,
                &pipe.output,
                0,
                std::slice::from_ref(&stream),
            )
        };
        // SAFETY: referensi hasil clone di atas dilepas tepat sekali.
        unsafe { ManuallyDrop::drop(&mut stream.pInputSurface) };
        result
    }

    /// Menggambar `frame` (letterbox) atau hitam, lalu `overlay` bila ada, lalu present.
    pub fn present(&mut self, frame: Option<&DecodedFrame>, overlay: &str) {
        self.compose(frame, overlay);
        self.show();
    }

    /// Menyusun gambar di back buffer tanpa menampilkannya.
    fn compose(&mut self, frame: Option<&DecodedFrame>, overlay: &str) {
        let drawn = frame.is_some_and(|f| self.draw_video(f).is_ok());
        if !drawn {
            // SAFETY: konteks D2D dengan target yang sudah dipasang.
            unsafe {
                self.d2d.BeginDraw();
                self.d2d.Clear(Some(&BLACK));
                let _ = self.d2d.EndDraw(None, None);
            }
        }
        if !overlay.is_empty() {
            let _ = self.draw_overlay(overlay);
        }
    }

    fn show(&self) {
        // SAFETY: swap chain valid.
        let _ = unsafe {
            self.swap_chain.Present(
                0,
                if self.allow_tearing {
                    DXGI_PRESENT_ALLOW_TEARING
                } else {
                    DXGI_PRESENT(0)
                },
            )
        };
    }

    /// Tes: menyusun gambar lalu membaca piksel BGRA pada titik yang diminta.
    #[cfg(test)]
    pub(crate) fn compose_and_read<const N: usize>(
        &mut self,
        frame: Option<&DecodedFrame>,
        overlay: &str,
        points: [(u32, u32); N],
    ) -> [[u8; 4]; N] {
        self.compose(frame, overlay);
        // SAFETY: back buffer disalin ke staging seukurannya, lalu dipetakan untuk dibaca; titik
        // berada di dalam ukuran jendela tes.
        unsafe {
            let back: ID3D11Texture2D = self.swap_chain.GetBuffer(0).unwrap();
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            desc.Usage = D3D11_USAGE_STAGING;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.BindFlags = 0;
            desc.MiscFlags = 0;
            let device = self.context.GetDevice().unwrap();
            let mut staging = None;
            device
                .CreateTexture2D(&desc, None, Some(&mut staging))
                .unwrap();
            let staging = staging.unwrap();
            self.context.CopyResource(&staging, &back);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .unwrap();
            let pixels = points.map(|(x, y)| {
                let offset = (y * mapped.RowPitch + x * 4) as usize;
                std::ptr::read(mapped.pData.cast::<u8>().add(offset).cast::<[u8; 4]>())
            });
            self.context.Unmap(&staging, 0);
            pixels
        }
    }

    fn draw_overlay(&self, text: &str) -> windows::core::Result<()> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: semua objek dari factory/konteks ini; `wide` hidup selama panggilan.
        unsafe {
            let layout = self
                .dwrite
                .CreateTextLayout(&wide, &self.text_format, 800.0, 600.0)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m)?;
            self.d2d.BeginDraw();
            self.d2d.FillRectangle(
                &D2D_RECT_F {
                    left: 8.0,
                    top: 8.0,
                    right: 24.0 + m.width,
                    bottom: 20.0 + m.height,
                },
                &self.box_brush,
            );
            self.d2d.DrawText(
                &wide,
                &self.text_format,
                &D2D_RECT_F {
                    left: 16.0,
                    top: 14.0,
                    right: 16.0 + m.width + 1.0,
                    bottom: 14.0 + m.height + 1.0,
                },
                &self.text_brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            self.d2d.EndDraw(None, None)
        }
    }
}

fn swap_flags(tearing: bool) -> DXGI_SWAP_CHAIN_FLAG {
    if tearing {
        DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING
    } else {
        DXGI_SWAP_CHAIN_FLAG(0)
    }
}

/// Ukuran area klien, minimal 1×1.
fn client_size(hwnd: HWND) -> (u32, u32) {
    let mut rc = RECT::default();
    // SAFETY: rc valid; hwnd boleh jendela apa pun.
    let _ = unsafe { GetClientRect(hwnd, &mut rc) };
    (
        (rc.right - rc.left).max(1) as u32,
        (rc.bottom - rc.top).max(1) as u32,
    )
}

/// Membaca kecerahan kotak uji latensi lewat tekstur staging (hanya mode probe).
pub struct ProbeReader {
    staging: ID3D11Texture2D,
    context: ID3D11DeviceContext,
}

// SAFETY: konteks immediate dipakai dari thread video sementara thread UI merender; device dibuat
// dengan proteksi multithread.
unsafe impl Send for ProbeReader {}

impl ProbeReader {
    pub fn new(device: &ID3D11Device, context: &ID3D11DeviceContext) -> Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: PROBE_BLOCK,
            Height: PROBE_BLOCK,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_NV12,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..Default::default()
        };
        let mut staging = None;
        // SAFETY: deskripsi valid.
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut staging)) }
            .map_err(win("CreateTexture2D(staging)"))?;
        Ok(Self {
            staging: staging.ok_or_else(|| Error::Refused("tekstur staging gagal".into()))?,
            context: context.clone(),
        })
    }

    /// Rata-rata luma (0–255) blok di dalam kotak uji.
    pub fn luma(&self, frame: &DecodedFrame) -> Option<i32> {
        let region = D3D11_BOX {
            left: PROBE_OFFSET,
            top: PROBE_OFFSET,
            front: 0,
            right: PROBE_OFFSET + PROBE_BLOCK,
            bottom: PROBE_OFFSET + PROBE_BLOCK,
            back: 1,
        };
        // SAFETY: tekstur sumber dan staging dari device yang sama; data yang dibaca berada di
        // dalam bidang Y (PROBE_BLOCK baris × RowPitch) selama resource dipetakan.
        unsafe {
            self.context.CopySubresourceRegion(
                &self.staging,
                0,
                0,
                0,
                0,
                &frame.texture,
                frame.subresource,
                Some(&region),
            );
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .ok()?;
            let base = mapped.pData.cast::<u8>();
            let mut sum = 0u64;
            for y in 0..PROBE_BLOCK {
                let row = std::slice::from_raw_parts(
                    base.add((y * mapped.RowPitch) as usize),
                    PROBE_BLOCK as usize,
                );
                sum += row.iter().map(|&v| u64::from(v)).sum::<u64>();
            }
            self.context.Unmap(&self.staging, 0);
            Some((sum / u64::from(PROBE_BLOCK * PROBE_BLOCK)) as i32)
        }
    }
}
