#pragma once

#include "link/LinkClient.h"
#include "util/Common.h"

#include <cstdint>
#include <functional>
#include <map>

namespace deskpal {

// Forwards the window's mouse and keyboard to the Android desktop as Deskpal Link MOUSE / KEY /
// TEXT messages (M4, ADR-007), and owns keyboard grab.
//
// Keyboard: keys that produce characters travel as TEXT (after the Windows layout and IME), so
// any language works; keys without a character, every key pressed with Ctrl/Alt/Win (the
// shortcuts), and the modifier keys themselves travel as Android key events. Modifiers are real
// key events because Android reacts to their release (Alt+Tab switcher closes on Alt up).
// AltGr (a fake Left Ctrl + Right Alt on Windows) is not forwarded: it only makes characters.
//
// Grab (on by default): system shortcuts (Win, Alt+Tab, Alt+Esc, Ctrl+Esc) go to Android instead
// of Windows, through a low-level keyboard hook that is active only while this window is in
// front. Tapping Right Ctrl alone toggles grab; Right Ctrl is the "host key" and is never
// forwarded. Right Ctrl + F = fullscreen, Right Ctrl + I = statistics overlay.
class InputForwarder {
public:
    std::function<void()> onToggleFullscreen;
    std::function<void()> onToggleOverlay;
    std::function<void(bool grabbed)> onGrabChanged;

    ~InputForwarder();
    void Init(HWND hwnd, LinkClient* link, uint16_t videoWidth, uint16_t videoHeight);

    // Returns true when [msg] was consumed; [result] is then the window procedure's return value.
    bool HandleMessage(UINT msg, WPARAM wParam, LPARAM lParam, LRESULT& result);

    bool grabbed() const { return grab_; }

private:
    static LRESULT CALLBACK HookProc(int code, WPARAM wParam, LPARAM lParam);
    void OnKey(unsigned vk, bool down, bool extended, bool autoRepeat, unsigned scanCode = 0);
    bool NextKeyIsAltGr() const;
    void OnChar(wchar_t ch);
    void OnMouseButton(uint8_t button, bool down, LPARAM lParam);
    void OnMouseMove(LPARAM lParam);
    void OnWheel(WPARAM wParam, LPARAM lParam, bool horizontal);
    bool MapPoint(int cx, int cy, uint16_t& x, uint16_t& y) const;
    uint32_t MetaState() const;
    bool AltGrDown() const;
    void SetGrab(bool on);
    void ReleaseAll();  // key-up / button-up for everything Android still thinks is held

    HWND hwnd_ = nullptr;
    LinkClient* link_ = nullptr;
    uint16_t videoWidth_ = 0, videoHeight_ = 0;
    HHOOK hook_ = nullptr;
    bool grab_ = true;

    bool hostKeyDown_ = false, hostKeyUsed_ = false;
    bool winDown_ = false;                // Win is swallowed by the hook, so GetKeyState misses it
    bool altGrCtrl_ = false;              // the fake Left Ctrl of an AltGr press is down
    struct HeldKey { uint32_t code; uint16_t repeat; };
    std::map<unsigned, HeldKey> keysDown_;  // vk sent as KEY down
    wchar_t highSurrogate_ = 0;

    uint16_t buttons_ = 0;
    uint16_t lastX_ = 0, lastY_ = 0;
    bool trackingLeave_ = false, pointerInside_ = false;

    static InputForwarder* hookOwner_;
};

}  // namespace deskpal
