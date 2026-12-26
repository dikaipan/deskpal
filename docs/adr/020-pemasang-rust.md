# ADR-020 — Pemasang Windows untuk client Rust

Status: diterima (2026-12-23, Han: "R5 oke").

## Context
MERGE-PLAN R5: installer per pengguna setara ADR-014, upgrade dari client C++ 0.9.0-m9 tanpa kehilangan pairing, tanpa dependensi baru.

## Decision
- Satu executable untuk dua peran. Bila nama berkasnya `airdesk-setup-...` dan dijalankan tanpa argumen, ia memasang salinan dirinya; selain itu ia client. `--extract-only <folder>` dipakai `rust\package.ps1` untuk memeriksa isi paket.
- Lokasi, nama executable terpasang (`airdesk-client.exe`), pintasan Start Menu, kunci uninstall (`Laksa.AirDesk`), dan skrip uninstall sama dengan ADR-014, sehingga pemasang Rust menggantikan versi C++ di tempat. Data di `%LOCALAPPDATA%\AirDesk` tidak disentuh.
- Runtime MSVC ditautkan statis (`rust/.cargo/config.toml`). Manifest (asInvoker, Common Controls 6) ditanam `build.rs`.
- Build release memakai subsystem Windows (tanpa terminal); bila dijalankan dari terminal, keluarannya menempel ke terminal itu. Build debug tetap console.
- Versi mulai 0.10.0 (versi workspace Rust), di atas 0.9.0-m9.

## Consequences
Paket masih unsigned; code signing tetap keputusan Han. Karena pemasang dikenali dari nama berkas, mengganti nama unduhan membuatnya berjalan sebagai client. PowerShell tidak menunggu program subsystem Windows: untuk opsi CLI (`--list` dsb.) dari terminal pakai build debug. `windows-client/` baru dihapus lewat ADR terpisah setelah DoD R5 lulus.
