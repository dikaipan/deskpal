#include "video/Renderer.h"

#include <dxgi1_5.h>

#include <algorithm>

namespace deskpal {

namespace {
constexpr DXGI_FORMAT kBackBufferFormat = DXGI_FORMAT_B8G8R8A8_UNORM;
constexpr UINT kProbeBlock = 32;   // read a 32×32 block ...
constexpr UINT kProbeOffset = 32;  // ... starting 32 px inside the 160×160 probe square
}  // namespace

bool Renderer::Init(HWND hwnd, std::string& error) {
    hwnd_ = hwnd;
    UINT flags = D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT;
#ifdef _DEBUG
    flags |= D3D11_CREATE_DEVICE_DEBUG;
#endif
    const D3D_FEATURE_LEVEL levels[] = {D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0};
    HRESULT hr = D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, flags, levels, ARRAYSIZE(levels),
                                   D3D11_SDK_VERSION, &device_, nullptr, &context_);
#ifdef _DEBUG
    if (FAILED(hr)) {  // debug layer not installed
        flags &= ~D3D11_CREATE_DEVICE_DEBUG;
        hr = D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, flags, levels, ARRAYSIZE(levels),
                               D3D11_SDK_VERSION, &device_, nullptr, &context_);
    }
#endif
    if (FAILED(hr)) {
        error = "D3D11CreateDevice failed " + HrToString(hr);
        return false;
    }
    // The decoder (video thread) and the renderer (UI thread) share this device.
    ComPtr<ID3D10Multithread> mt;
    if (SUCCEEDED(device_.As(&mt))) mt->SetMultithreadProtected(TRUE);

    if (FAILED(device_.As(&videoDevice_)) || FAILED(context_.As(&videoContext_))) {
        error = "GPU has no D3D11 video support";
        return false;
    }

    ComPtr<IDXGIDevice> dxgiDevice;
    device_.As(&dxgiDevice);
    ComPtr<IDXGIAdapter> adapter;
    dxgiDevice->GetAdapter(&adapter);
    ComPtr<IDXGIFactory2> factory;
    adapter->GetParent(IID_PPV_ARGS(&factory));

    ComPtr<IDXGIFactory5> factory5;
    if (SUCCEEDED(factory.As(&factory5))) {
        BOOL tearing = FALSE;
        if (SUCCEEDED(factory5->CheckFeatureSupport(DXGI_FEATURE_PRESENT_ALLOW_TEARING, &tearing, sizeof(tearing))))
            allowTearing_ = tearing == TRUE;
    }

    RECT rc;
    GetClientRect(hwnd, &rc);
    width_ = std::max<UINT>(1, rc.right - rc.left);
    height_ = std::max<UINT>(1, rc.bottom - rc.top);

    DXGI_SWAP_CHAIN_DESC1 sc{};
    sc.Width = width_;
    sc.Height = height_;
    sc.Format = kBackBufferFormat;
    sc.SampleDesc.Count = 1;
    // RENDER_TARGET_OUTPUT is what the video processor output view needs.
    sc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sc.BufferCount = 2;
    sc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD;
    sc.Flags = allowTearing_ ? DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING : 0;
    hr = factory->CreateSwapChainForHwnd(device_.Get(), hwnd, &sc, nullptr, nullptr, &swapChain_);
    if (FAILED(hr)) {
        error = "CreateSwapChainForHwnd failed " + HrToString(hr);
        return false;
    }
    factory->MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);

    // Direct2D + DirectWrite for the statistics overlay.
    D2D1_FACTORY_OPTIONS d2dOptions{};
    if (FAILED(D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, __uuidof(ID2D1Factory1), &d2dOptions,
                                 reinterpret_cast<void**>(d2dFactory_.GetAddressOf()))) ||
        FAILED(d2dFactory_->CreateDevice(dxgiDevice.Get(), &d2dDevice_)) ||
        FAILED(d2dDevice_->CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE, &d2dContext_)) ||
        FAILED(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory),
                                   reinterpret_cast<IUnknown**>(dwFactory_.GetAddressOf()))) ||
        FAILED(dwFactory_->CreateTextFormat(L"Consolas", nullptr, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                                            DWRITE_FONT_STRETCH_NORMAL, 15.0f, L"en-us", &textFormat_)) ||
        FAILED(d2dContext_->CreateSolidColorBrush(D2D1::ColorF(D2D1::ColorF::White), &textBrush_)) ||
        FAILED(d2dContext_->CreateSolidColorBrush(D2D1::ColorF(0, 0, 0, 0.6f), &boxBrush_))) {
        error = "Direct2D/DirectWrite init failed";
        return false;
    }

    return CreateSizeDependent(error);
}

bool Renderer::CreateSizeDependent(std::string& error) {
    ComPtr<ID3D11Texture2D> backBuffer;
    HRESULT hr = swapChain_->GetBuffer(0, IID_PPV_ARGS(&backBuffer));
    if (FAILED(hr)) {
        error = "GetBuffer failed " + HrToString(hr);
        return false;
    }
    ComPtr<IDXGISurface> surface;
    backBuffer.As(&surface);
    const D2D1_BITMAP_PROPERTIES1 props = D2D1::BitmapProperties1(
        D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        D2D1::PixelFormat(kBackBufferFormat, D2D1_ALPHA_MODE_IGNORE));
    hr = d2dContext_->CreateBitmapFromDxgiSurface(surface.Get(), &props, &d2dTarget_);
    if (FAILED(hr)) {
        error = "CreateBitmapFromDxgiSurface failed " + HrToString(hr);
        return false;
    }
    d2dContext_->SetTarget(d2dTarget_.Get());
    return true;
}

void Renderer::ReleaseSizeDependent() {
    d2dContext_->SetTarget(nullptr);
    d2dTarget_.Reset();
    outputView_.Reset();
    vp_.Reset();
    vpEnum_.Reset();
    vpOutWidth_ = vpOutHeight_ = 0;
    inputViews_.clear();
}

void Renderer::Resize(UINT width, UINT height) {
    if (!swapChain_ || width == 0 || height == 0 || (width == width_ && height == height_)) return;
    ReleaseSizeDependent();
    context_->ClearState();
    context_->Flush();
    HRESULT hr = swapChain_->ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN,
                                           allowTearing_ ? DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING : 0);
    if (FAILED(hr)) {
        DESKPAL_LOG("ResizeBuffers failed %s", HrToString(hr).c_str());
        return;
    }
    width_ = width;
    height_ = height;
    std::string error;
    if (!CreateSizeDependent(error)) DESKPAL_LOG("%s", error.c_str());
}

bool Renderer::EnsureVideoProcessor(UINT inWidth, UINT inHeight) {
    if (vp_ && inWidth == vpInWidth_ && inHeight == vpInHeight_ && width_ == vpOutWidth_ && height_ == vpOutHeight_)
        return true;
    vp_.Reset();
    vpEnum_.Reset();
    outputView_.Reset();
    inputViews_.clear();

    D3D11_VIDEO_PROCESSOR_CONTENT_DESC desc{};
    desc.InputFrameFormat = D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE;
    desc.InputWidth = inWidth;
    desc.InputHeight = inHeight;
    desc.OutputWidth = width_;
    desc.OutputHeight = height_;
    desc.Usage = D3D11_VIDEO_USAGE_PLAYBACK_NORMAL;
    if (FAILED(videoDevice_->CreateVideoProcessorEnumerator(&desc, &vpEnum_)) ||
        FAILED(videoDevice_->CreateVideoProcessor(vpEnum_.Get(), 0, &vp_))) {
        DESKPAL_LOG("video processor creation failed");
        return false;
    }
    ComPtr<ID3D11Texture2D> backBuffer;
    swapChain_->GetBuffer(0, IID_PPV_ARGS(&backBuffer));
    D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC ov{};
    ov.ViewDimension = D3D11_VPOV_DIMENSION_TEXTURE2D;
    if (FAILED(videoDevice_->CreateVideoProcessorOutputView(backBuffer.Get(), vpEnum_.Get(), &ov, &outputView_))) {
        DESKPAL_LOG("video processor output view failed");
        return false;
    }

    // Android's encoder input is BT.709 limited range for HD; the back buffer is full-range RGB.
    D3D11_VIDEO_PROCESSOR_COLOR_SPACE in{};
    in.YCbCr_Matrix = 1;
    in.Nominal_Range = D3D11_VIDEO_PROCESSOR_NOMINAL_RANGE_16_235;
    videoContext_->VideoProcessorSetStreamColorSpace(vp_.Get(), 0, &in);
    D3D11_VIDEO_PROCESSOR_COLOR_SPACE out{};
    out.Nominal_Range = D3D11_VIDEO_PROCESSOR_NOMINAL_RANGE_0_255;
    videoContext_->VideoProcessorSetOutputColorSpace(vp_.Get(), &out);
    videoContext_->VideoProcessorSetStreamFrameFormat(vp_.Get(), 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
    // Tell the driver not to do its own frame-rate conversion / auto processing.
    videoContext_->VideoProcessorSetStreamAutoProcessingMode(vp_.Get(), 0, FALSE);

    // Letterbox: keep the picture's aspect ratio inside the window.
    const double scale = std::min(static_cast<double>(width_) / inWidth, static_cast<double>(height_) / inHeight);
    const LONG w = static_cast<LONG>(inWidth * scale), h = static_cast<LONG>(inHeight * scale);
    const LONG x = (static_cast<LONG>(width_) - w) / 2, y = (static_cast<LONG>(height_) - h) / 2;
    RECT src{0, 0, static_cast<LONG>(inWidth), static_cast<LONG>(inHeight)};
    RECT dst{x, y, x + w, y + h};
    RECT target{0, 0, static_cast<LONG>(width_), static_cast<LONG>(height_)};
    videoContext_->VideoProcessorSetStreamSourceRect(vp_.Get(), 0, TRUE, &src);
    videoContext_->VideoProcessorSetStreamDestRect(vp_.Get(), 0, TRUE, &dst);
    videoContext_->VideoProcessorSetOutputTargetRect(vp_.Get(), TRUE, &target);
    D3D11_VIDEO_COLOR black{};
    black.RGBA = {0, 0, 0, 1};
    videoContext_->VideoProcessorSetOutputBackgroundColor(vp_.Get(), FALSE, &black);

    vpInWidth_ = inWidth;
    vpInHeight_ = inHeight;
    vpOutWidth_ = width_;
    vpOutHeight_ = height_;
    return true;
}

ID3D11VideoProcessorInputView* Renderer::InputView(ID3D11Texture2D* texture, UINT slice) {
    auto key = std::make_pair(texture, slice);
    if (auto it = inputViews_.find(key); it != inputViews_.end()) return it->second.Get();
    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC iv{};
    iv.ViewDimension = D3D11_VPIV_DIMENSION_TEXTURE2D;
    iv.Texture2D.ArraySlice = slice;
    ComPtr<ID3D11VideoProcessorInputView> view;
    if (FAILED(videoDevice_->CreateVideoProcessorInputView(texture, vpEnum_.Get(), &iv, &view))) return nullptr;
    if (inputViews_.size() > 64) inputViews_.clear();  // decoder switched to a new texture pool
    return (inputViews_[key] = view).Get();
}

void Renderer::Present(const DecodedFrame* frame, const std::wstring& overlay) {
    bool drawn = false;
    if (frame && frame->texture && EnsureVideoProcessor(frame->width, frame->height)) {
        if (auto* input = InputView(frame->texture.Get(), frame->subresource)) {
            D3D11_VIDEO_PROCESSOR_STREAM stream{};
            stream.Enable = TRUE;
            stream.pInputSurface = input;
            drawn = SUCCEEDED(videoContext_->VideoProcessorBlt(vp_.Get(), outputView_.Get(), 0, 1, &stream));
        }
    }
    if (!drawn) {
        d2dContext_->BeginDraw();
        d2dContext_->Clear(D2D1::ColorF(D2D1::ColorF::Black));
        d2dContext_->EndDraw();
    }
    if (!overlay.empty()) DrawOverlay(overlay);
    swapChain_->Present(0, allowTearing_ ? DXGI_PRESENT_ALLOW_TEARING : 0);
}

void Renderer::DrawOverlay(const std::wstring& text) {
    ComPtr<IDWriteTextLayout> layout;
    if (FAILED(dwFactory_->CreateTextLayout(text.c_str(), static_cast<UINT32>(text.size()), textFormat_.Get(), 800.0f,
                                            600.0f, &layout)))
        return;
    DWRITE_TEXT_METRICS m{};
    layout->GetMetrics(&m);
    d2dContext_->BeginDraw();
    d2dContext_->FillRectangle(D2D1::RectF(8, 8, 8 + m.width + 16, 8 + m.height + 12), boxBrush_.Get());
    d2dContext_->DrawTextLayout(D2D1::Point2F(16, 14), layout.Get(), textBrush_.Get());
    d2dContext_->EndDraw();
}

bool Renderer::ProbeLuma(const DecodedFrame& frame, int& luma) {
    if (!probeStaging_) {
        D3D11_TEXTURE2D_DESC d{};
        d.Width = kProbeBlock;
        d.Height = kProbeBlock;
        d.MipLevels = 1;
        d.ArraySize = 1;
        d.Format = DXGI_FORMAT_NV12;
        d.SampleDesc.Count = 1;
        d.Usage = D3D11_USAGE_STAGING;
        d.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
        if (FAILED(device_->CreateTexture2D(&d, nullptr, &probeStaging_))) return false;
    }
    D3D11_BOX box{kProbeOffset, kProbeOffset, 0, kProbeOffset + kProbeBlock, kProbeOffset + kProbeBlock, 1};
    context_->CopySubresourceRegion(probeStaging_.Get(), 0, 0, 0, 0, frame.texture.Get(), frame.subresource, &box);
    D3D11_MAPPED_SUBRESOURCE mapped{};
    if (FAILED(context_->Map(probeStaging_.Get(), 0, D3D11_MAP_READ, 0, &mapped))) return false;
    // NV12: the Y plane comes first, one byte per pixel.
    uint64_t sum = 0;
    const auto* base = static_cast<const uint8_t*>(mapped.pData);
    for (UINT y = 0; y < kProbeBlock; ++y)
        for (UINT x = 0; x < kProbeBlock; ++x) sum += base[y * mapped.RowPitch + x];
    context_->Unmap(probeStaging_.Get(), 0);
    luma = static_cast<int>(sum / (kProbeBlock * kProbeBlock));
    return true;
}

}  // namespace deskpal
