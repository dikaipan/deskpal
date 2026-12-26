$ErrorActionPreference = 'Stop'
<#
.SYNOPSIS
    M4 test helper: drives the Deskpal client window with real Windows input (SendInput) and
    captures the window, so input forwarding can be checked without a person at the keyboard.

.EXAMPLE
    . .\tools\scripts\m4-drive.ps1
    Focus-Client; Click-Video 960 60; Type-Text "hello"; Save-Client logs\m4\shot.png
#>

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class M4Input {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Sequential)] public struct KEYBDINPUT { public ushort wVk, wScan; public uint dwFlags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Explicit)] public struct INPUT {
        [FieldOffset(0)] public uint type;
        [FieldOffset(8)] public MOUSEINPUT mi;
        [FieldOffset(8)] public KEYBDINPUT ki;
    }
    [DllImport("user32.dll")] public static extern uint SendInput(uint n, INPUT[] inputs, int size);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);

    public static void Key(ushort vk, bool up, bool unicode = false, ushort scan = 0) {
        var i = new INPUT[1];
        i[0].type = 1;
        i[0].ki.wVk = unicode ? (ushort)0 : vk;
        i[0].ki.wScan = scan;
        i[0].ki.dwFlags = (up ? 2u : 0u) | (unicode ? 4u : 0u) | ((vk == 0xA3 || vk == 0xA5 || (vk >= 0x21 && vk <= 0x2E)) ? 1u : 0u);
        SendInput(1, i, Marshal.SizeOf(typeof(INPUT)));
    }
    public static void Mouse(uint flags, uint data = 0) {
        var i = new INPUT[1];
        i[0].type = 0;
        i[0].mi.dwFlags = flags;
        i[0].mi.mouseData = data;
        SendInput(1, i, Marshal.SizeOf(typeof(INPUT)));
    }
}
"@

# Screen coordinates must be physical pixels on a scaled display.
[void][M4Input]::SetProcessDPIAware()
$script:hwnd = (Get-Process deskpal-client -ErrorAction SilentlyContinue | Select-Object -First 1).MainWindowHandle

# A background process may only take the foreground right after keyboard input; tap Alt first.
function Focus-Client { [M4Input]::Key(0x12, $false); [M4Input]::Key(0x12, $true); [void][M4Input]::SetForegroundWindow($script:hwnd); [void][M4Input]::SetWindowPos($script:hwnd, [IntPtr](-1), 0, 0, 0, 0, 0x3); Start-Sleep -Milliseconds 300; Assert-Client }
# Never send input when the client is not the foreground window: it would land in another app.
function Assert-Client { if ($script:hwnd -eq [IntPtr]::Zero -or [M4Input]::GetForegroundWindow() -ne $script:hwnd) { throw "Deskpal client window is not in front; input not sent" } }

# Video pixel (1920x1080 desktop) -> screen point, using the client's letterbox.
function Get-ScreenPoint([int]$vx, [int]$vy, [int]$vw = 1920, [int]$vh = 1080) {
    $r = New-Object M4Input+RECT
    [void][M4Input]::GetClientRect($script:hwnd, [ref]$r)
    $scale = [Math]::Min($r.Right / $vw, $r.Bottom / $vh)
    $p = New-Object M4Input+POINT
    $p.X = [int](($r.Right - $vw * $scale) / 2 + $vx * $scale)
    $p.Y = [int](($r.Bottom - $vh * $scale) / 2 + $vy * $scale)
    [void][M4Input]::ClientToScreen($script:hwnd, [ref]$p)
    $p
}

function Move-Video([int]$vx, [int]$vy) { Assert-Client; $p = Get-ScreenPoint $vx $vy; [void][M4Input]::SetCursorPos($p.X, $p.Y); Start-Sleep -Milliseconds 30 }

# Button: Left, Right, Middle
function Click-Video([int]$vx, [int]$vy, [string]$Button = "Left") {
    $flags = @{ Left = 0x2, 0x4; Right = 0x8, 0x10; Middle = 0x20, 0x40 }[$Button]
    Move-Video $vx $vy
    [M4Input]::Mouse($flags[0]); Start-Sleep -Milliseconds 50; [M4Input]::Mouse($flags[1]); Start-Sleep -Milliseconds 100
}

function Drag-Video([int]$x1, [int]$y1, [int]$x2, [int]$y2, [int]$Steps = 20) {
    Move-Video $x1 $y1
    [M4Input]::Mouse(0x2)
    try {
        for ($i = 1; $i -le $Steps; $i++) { Move-Video ($x1 + ($x2 - $x1) * $i / $Steps) ($y1 + ($y2 - $y1) * $i / $Steps) }
    } finally {
        [M4Input]::Mouse(0x4)
    }
    Start-Sleep -Milliseconds 100
}

function Alt-Drag-Video([int]$x1, [int]$y1, [int]$x2, [int]$y2, [int]$Steps = 20) {
    Assert-Client
    [M4Input]::Key(0xA4, $false)
    try {
        Drag-Video $x1 $y1 $x2 $y2 $Steps
    } finally {
        [M4Input]::Key(0xA4, $true)
    }
}

# Positive = up. 120 = one notch.
function Scroll-Video([int]$vx, [int]$vy, [int]$Delta) { Move-Video $vx $vy; [M4Input]::Mouse(0x800, [BitConverter]::ToUInt32([BitConverter]::GetBytes([int]$Delta), 0)); Start-Sleep -Milliseconds 50 }

# Types text as Unicode keystrokes (reach the window as WM_CHAR, like an IME would).
function Type-Text([string]$Text) { Assert-Client
    foreach ($ch in $Text.ToCharArray()) {
        [M4Input]::Key(0, $false, $true, [uint16]$ch); [M4Input]::Key(0, $true, $true, [uint16]$ch)
        Start-Sleep -Milliseconds 40
    }
}

# Key chord by virtual-key codes, e.g. Send-Chord 0x11,0x41 (Ctrl+A).
function Send-Chord([int[]]$Vks) { Assert-Client
    # 30 ms apart like a person: keys the grab hook reposts would otherwise overtake the ones before them.
    foreach ($vk in $Vks) { [M4Input]::Key([uint16]$vk, $false); Start-Sleep -Milliseconds 30 }
    Start-Sleep -Milliseconds 50
    [array]::Reverse($Vks)
    foreach ($vk in $Vks) { [M4Input]::Key([uint16]$vk, $true) }
    Start-Sleep -Milliseconds 100
}

function Save-Client([string]$Path) {
    $r = New-Object M4Input+RECT
    [void][M4Input]::GetClientRect($script:hwnd, [ref]$r)
    $p = New-Object M4Input+POINT
    [void][M4Input]::ClientToScreen($script:hwnd, [ref]$p)
    $bmp = New-Object System.Drawing.Bitmap $r.Right, $r.Bottom
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($p.X, $p.Y, 0, 0, $bmp.Size)
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
}
