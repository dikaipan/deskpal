<div align="center">

<img src="docs/assets/logo.png" width="128" alt="Deskpal logo">

# Deskpal

**Use your Android phone as a computer, from your Windows PC.**

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
![Android](https://img.shields.io/badge/Android-11%2B-3DDC84?logo=android&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-11-0078D4)
![Kotlin](https://img.shields.io/badge/Kotlin-Compose-7F52FF?logo=kotlin&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-native-000000?logo=rust&logoColor=white)
![Status](https://img.shields.io/badge/status-early%20development-orange)

[Features](#what-you-can-do) · [Download](https://github.com/dikaipan/deskpal/releases) · [Using it](#using-it) · [Build](#building-it-yourself) · [Contributing](#contributing)

</div>

Deskpal opens a second screen inside the phone that you can't see, puts a taskbar and Start menu on it, and shows it in a window on your PC. You type and click on the PC, and the apps run on the phone. You can keep using the phone's own screen for something else in the meantime.

The control only goes one way: the PC controls the phone. Deskpal does not control your PC from the phone.

It works over your local Wi-Fi or a USB cable. No root, no account, and nothing goes through our servers because we don't have any.

<div align="center">

<img src="docs/assets/desktop.png" width="820" alt="Android apps side by side in windows on a PC, with a taskbar">

<sub>Desktop mode on the PC (app contents blurred)</sub>

| Home | Settings | Help |
|:---:|:---:|:---:|
| <img src="docs/assets/android-app.png" width="240" alt="Deskpal home screen on Android"> | <img src="docs/assets/android-settings.png" width="240" alt="Deskpal settings on Android"> | <img src="docs/assets/android-help.png" width="240" alt="Deskpal help page on Android"> |

<img src="docs/assets/windows-client.png" width="420" alt="The Deskpal window on Windows, asking you to choose a phone">

<sub>The Windows app</sub>

</div>

## Before you try it

This is early software. I build and test it mostly on an iQOO phone, so other brands may well behave differently. If it breaks on yours, please open an issue with the model and Android version.

You need Android 11 or newer and 64-bit Windows 11.

## What you can do

| | Feature | What it does |
|---|---|---|
| 🖥️ | **A real desktop** | Run several Android apps side by side in windows, in landscape or portrait. |
| 📡 | **Wireless** | Works over your local Wi-Fi, and the PC finds the phone by itself. |
| 🔌 | **USB cable** | Plug the phone in and pick it on the USB tab. No addresses or commands. |
| 🔒 | **Paired and encrypted** | TLS 1.3 both ways. You compare a code once, on both screens. |
| 🔊 | **Audio** | App sound plays on the PC. The microphone is not recorded. |
| 📋 | **Clipboard and files** | Share the clipboard both ways if you turn it on, and drag a file onto the window to send it. |
| 🔁 | **Reconnects** | A short Wi-Fi drop doesn't cost you your open windows. |
| 🪞 | **Mirror mode** | See and control the phone's real screen instead. Choose Desktop or Mirror on the PC. |
| 🌏 | **Two languages** | English and Indonesian. |

Two things are experimental: showing the desktop on a TV, and connecting from another network through a relay that you host yourself.

## Using it

1. Install the APK from [Releases](https://github.com/dikaipan/deskpal/releases) on the phone, open it, and follow the steps it shows you.
2. Install Deskpal on the PC, using the installer from [Releases](https://github.com/dikaipan/deskpal/releases). It isn't signed, so Windows will probably warn you (More info, then Run anyway).
3. Put both on the same Wi-Fi, open Deskpal on the PC, pick your phone, and choose Desktop or Mirror.
4. The first time, check that both screens show the same code before you accept.

**Over USB:** turn on USB debugging on the phone, plug in the cable, tap Allow, then open the USB cable tab on the PC. This uses `adb` from Google's Platform Tools; if the PC doesn't have it, the app offers to install it with winget.

`Right Ctrl + F` toggles full screen and `Win + R` rotates the desktop. After restarting the phone, open Deskpal there and tap "Activate again".

The app asks you to enable developer options and Wireless debugging. It needs them to create the second screen and send input, using the phone's own ADB rather than root. That is a powerful permission, so switch it off if you stop using Deskpal.

## Building it yourself

For the Windows side you need [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools. For the phone, JDK 17 and the Android SDK (API 36).

```powershell
git clone https://github.com/dikaipan/deskpal.git
cd deskpal
```

Windows client, relay, and installer (ends up in `rust/out/`):

```powershell
.\rust\package.ps1
```

Phone app (set `ANDROID_HOME` first):

```powershell
cd android-host; .\gradlew.bat assembleDebug
```

## Where things are

- `android-host/`: the phone app, in Kotlin
- `rust/`: the Windows client and the relay
- `windows-client/`: the older C++ client, no longer developed
- `protocol/`: how the two sides [talk to each other](protocol/PROTOCOL.md)
- `docs/`: design decisions and measurements, mostly in Indonesian

## Contributing

Issues and pull requests are welcome, in English or Indonesian. Right now, reports from phones I don't own help the most. For Rust changes, run `.\rust\build.ps1` first. If you want to add a dependency, let's talk about it before you write the code.

## License

[Apache 2.0](LICENSE). Third-party components are listed in [NOTICE](NOTICE).

Made by [Handika Juliansyah](https://github.com/dikaipan).
