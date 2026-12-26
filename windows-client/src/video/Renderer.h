#pragma once

#include "video/Frame.h"

#include <d2d1_1.h>
#include <d3d11_1.h>
#include <dwrite.h>
#include <dxgi1_2.h>

#include <map>
#include <string>

namespace deskpal {

// Owns the D3D11 device (shared with the Media Foundation decoder), the swap chain, an
// ID3D11VideoProcessor that converts/scales decoder NV12 textures into the back buffer, and a
// Direct2D/DirectWrite text overlay for statistics.
class Renderer {
public:
    bool Init(HWND hwnd, std::string& error);
    ID3D11Device* device() const { return device_.Get(); }

    void Resize(UINT width, UINT height);
    // Draws [frame] (letterboxed) or black when null, plus [overlay] text when non-empty, then presents.
    void Present(const DecodedFrame* frame, const std::wstring& overlay);

    // Average luma (0–255) of a small block inside the latency-probe square (top-left of the
    // picture). Reads back through a staging texture; call only in probe mode.
    bool ProbeLuma(const DecodedFrame& frame, int& luma);

private:
    bool CreateSizeDependent(std::string& error);
    void ReleaseSizeDependent();
    bool EnsureVideoProcessor(UINT inWidth, UINT inHeight);
    ID3D11VideoProcessorInputView* InputView(ID3D11Texture2D* texture, UINT slice);
    void DrawOverlay(const std::wstring& text);

    HWND hwnd_ = nullptr;
    ComPtr<ID3D11Device> device_;
    ComPtr<ID3D11DeviceContext> context_;
    ComPtr<IDXGISwapChain1> swapChain_;
    bool allowTearing_ = false;
    UINT width_ = 0, height_ = 0;

    ComPtr<ID3D11VideoDevice> videoDevice_;
    ComPtr<ID3D11VideoContext> videoContext_;
    ComPtr<ID3D11VideoProcessorEnumerator> vpEnum_;
    ComPtr<ID3D11VideoProcessor> vp_;
    UINT vpInWidth_ = 0, vpInHeight_ = 0, vpOutWidth_ = 0, vpOutHeight_ = 0;
    ComPtr<ID3D11VideoProcessorOutputView> outputView_;
    // Decoder textures are a small fixed pool; cache one input view per (texture, slice).
    std::map<std::pair<ID3D11Texture2D*, UINT>, ComPtr<ID3D11VideoProcessorInputView>> inputViews_;

    ComPtr<ID2D1Factory1> d2dFactory_;
    ComPtr<ID2D1Device> d2dDevice_;
    ComPtr<ID2D1DeviceContext> d2dContext_;
    ComPtr<ID2D1Bitmap1> d2dTarget_;
    ComPtr<ID2D1SolidColorBrush> textBrush_, boxBrush_;
    ComPtr<IDWriteFactory> dwFactory_;
    ComPtr<IDWriteTextFormat> textFormat_;

    ComPtr<ID3D11Texture2D> probeStaging_;
};

}  // namespace deskpal
