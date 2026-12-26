<div align="center">

<img src="docs/assets/logo.png" width="128" alt="Deskpal logo">

# Deskpal

**Your phone is the computer. Your laptop is just the screen.**

A desktop for your Android phone, shown wirelessly on your Windows PC.<br>
No root. No cable. No account. No cloud.

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
![Android](https://img.shields.io/badge/Android-11%2B-3DDC84?logo=android&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-11-0078D4)
![Kotlin](https://img.shields.io/badge/Kotlin-Compose-7F52FF?logo=kotlin&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-native-000000?logo=rust&logoColor=white)
![Status](https://img.shields.io/badge/status-early%20development-orange)

[Features](#-features) · [Windows app](#-deskpal-for-windows) · [How it works](#-how-it-works) · [Build](#-build-from-source) · [Use it](#-getting-started) · [Contribute](#-contributing)

</div>

---

Deskpal creates a second, hidden screen inside your phone, runs a real desktop on it (taskbar, Start menu, freeform windows), and streams that desktop to a native Windows app. Your mouse and keyboard go back to the phone. The phone's own screen stays yours.

Think of desktop mode, but without a dock or a cable, and not tied to one phone brand.

## ✨ Features

| | |
|---|---|
| 🖥️ **A real desktop** | Taskbar, Start menu, and your Android apps side by side in windows. Landscape or portrait. |
| 📡 **Wireless first** | Works over your local Wi-Fi. The PC finds the phone by itself. |
| 🔒 **Private by design** | Mutual TLS 1.3 with pinned certificates. You compare a code once, on both screens. |
| 🔊 **Audio** | App sound plays on the PC. The microphone is never recorded. |
| 📋 **Clipboard and files** | Opt-in two-way clipboard. Drag a file onto the window to send it to the phone. |
| 🔁 **Survives hiccups** | If Wi-Fi drops briefly, your windows are still there when it comes back. |
| 🪞 **Mirror mode** | Show and control the phone's actual screen instead of a separate desktop. |
| 🌏 **Two languages** | English and Bahasa Indonesia. |
| 🧪 **Experimental** | Desktop on a TV, and access from another network through a relay **you** host. |

## 💻 Deskpal for Windows

Deskpal has two halves: the app on your phone, and a **native Windows app** that shows its desktop. It is written in Rust, with no Electron and no browser.

<div align="center">
<img src="docs/assets/windows-client.png" width="420" alt="The Deskpal window on Windows, asking you to choose your phone">
</div>

- **Finds your phone** on the local network, remembers the ones you trust, and also accepts a typed address.
- **Full mouse and keyboard.** `Right Ctrl + F` switches between window and full screen, `Win + R` rotates the desktop.
- **Side rail** for navigation and rotation, without covering your apps.
- **Drag and drop** a file onto the window to send it to the phone.
- **Audio and clipboard** can be switched on and off while connected.
- **Per-user installer**, so no administrator rights are needed to install.
- **Your own internet server:** the Windows app can also set up the relay for reaching your phone from another network.

## 🧠 How it works

```
 ┌────────────── Android phone ───────────────┐                ┌──── Windows PC ────┐
 │  Virtual display ─► Desktop shell + apps   │                │  Deskpal client    │
 │        │                                   │   TLS 1.3      │                    │
 │        └─► H.264 hardware encoder ─────────┼──── video ────►│  Media Foundation  │
 │  Playback capture ─► Opus ─────────────────┼──── audio ────►│  WASAPI            │
 │  Input injection ◄─────────────────────────┼─── control ────┤  Mouse + keyboard  │
 └────────────────────────────────────────────┘                └────────────────────┘
```

Creating displays and injecting input needs shell-level permission. Deskpal gets it through its own **Starter**, which connects to the phone's built-in *Wireless debugging*. No root, no PC-side ADB, and no third-party helper app.

The wire protocol is documented in [`protocol/PROTOCOL.md`](protocol/PROTOCOL.md) and [`protocol/RELAY.md`](protocol/RELAY.md).

## 🚧 Project status

Deskpal is **early software**. It is developed and tested mostly on one phone (iQOO), with some earlier measurements on other devices. Android vendors change a lot under the hood, so expect rough edges on yours. There are no signed releases yet: you build it yourself.

Compatibility notes live in [`docs/compat.md`](docs/compat.md). Reports from other phones are very welcome.

## 🔨 Build from source

**You need**

- Windows 11, 64-bit
- [Rust](https://rustup.rs) (the toolchain version is pinned in `rust/rust-toolchain.toml`) and the Visual Studio C++ Build Tools
- JDK 17 or newer and the Android SDK (API 36)

```powershell
git clone https://github.com/dikaipan/deskpal.git
cd deskpal
```

**Windows client and relay**

```powershell
.\rust\build.ps1 -Release
```

**Windows installer** (writes `deskpal-setup-<version>-x64.exe` under `rust/out/`)

```powershell
.\rust\package.ps1
```

**Android app** (set `ANDROID_HOME`, or create `android-host/local.properties`)

```powershell
cd android-host; .\gradlew.bat assembleDebug
```

The APK is written to `android-host/app/build/outputs/apk/debug/app-debug.apk`.

## 🚀 Getting started

1. **Phone:** install the APK, open Deskpal, and follow the four steps on screen.
2. **PC:** run the installer. It is not signed yet, so Windows may warn you: choose **More info**, then **Run anyway**.
3. Put the phone and the PC on the same Wi-Fi.
4. Open Deskpal on the PC, pick your phone, and press **Connect**.
5. The first time, check that both screens show the same code, then trust the PC.

After a phone restart, open Deskpal and tap **Activate again**.

The full guide (in Indonesian) is in [`docs/panduan-pengguna.md`](docs/panduan-pengguna.md). To run your own relay, see [`docs/RELAY-KANTOR.md`](docs/RELAY-KANTOR.md).

> [!NOTE]
> Deskpal asks you to turn on Android's developer options and Wireless debugging. Understand what they allow before enabling them, and turn them off if you stop using the app.

## 🗂️ Repository layout

| Path | What is inside |
|---|---|
| `android-host/` | Phone app (Kotlin, Jetpack Compose) and the privileged process |
| `rust/` | Windows client, relay server, and shared protocol and security crates |
| `windows-client/` | The original C++ client, frozen and kept for reference |
| `protocol/` | Wire protocol specifications |
| `docs/` | Decisions (`adr/`), measurements, design notes, and guides |
| `tools/` | Build, test, and latency tooling |

Most internal documents are written in Indonesian.

## 🤝 Contributing

Issues and pull requests are welcome, in English or Indonesian.

- **Testing on your phone** is the most useful help right now. Include the model, Android version, and what you saw.
- Run `.\rust\build.ps1` before sending Rust changes (format, lint, tests).
- Discuss new dependencies first: each one is recorded as a decision in `docs/adr/`.
- Contribute only code you wrote or are allowed to license under Apache-2.0.

## 📄 License

[Apache License 2.0](LICENSE). Third-party components are listed in [`NOTICE`](NOTICE).

<div align="center">
<sub>Made by <a href="https://github.com/dikaipan">Handika Juliansyah</a>. If Deskpal helps you, a ⭐ means a lot.</sub>
</div>
