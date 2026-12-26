# AGENTS.md

## Proyek
Deskpal (nama belum lolos cek merek) — Universal Android Workspace: desktop Android seperti Samsung DeX, ditampilkan wireless di Windows client native. Rencana lengkap ada di `PLAN.md` — baca sebelum mengerjakan apa pun.

## Sebelum mulai setiap sesi
1. Baca `docs/STATUS.md` untuk milestone aktif dan blocker, lalu `docs/HANDOFF.md` jika ada (konteks sesi sebelumnya, jebakan teknis, rencana berikutnya).
2. Kerjakan hanya milestone aktif. Jangan lompat ke milestone berikutnya.
3. Setelah selesai, perbarui `docs/STATUS.md` dan tulis langkah Verifikasi Manual untuk Han. Tunggu hasilnya sebelum menandai milestone selesai.

## Aturan keras
- Tidak ada web client. Client = native Windows dalam **Rust** (ADR-018: crate `windows` untuk Win32 + D3D11 + Media Foundation + Schannel + WASAPI), target `x86_64-pc-windows-msvc`. Client C++ di `windows-client/` dibekukan: hanya perbaikan kritis sampai paritas R5. Rencana gabungan AirDesk (proyek lama) + Rust: `docs/MERGE-PLAN.md`.
- **Semua kode ditulis sendiri (ADR-002).** Jangan menyalin/mengadaptasi kode scrcpy atau proyek lain. scrcpy di `D:\lelana-ref\` hanya alat eksperimen / bahan baca perilaku API Android.
- Dependensi pihak ketiga baru wajib lewat ADR dan dicatat di `NOTICE`. Yang sudah disetujui: AndroidX/Compose, Kotlin (Shizuku sudah dihapus di M3.5); Rust: `windows` (client), `tokio`/`rustls`/`tokio-rustls` (relay saja).
- Android host: Kotlin + Jetpack Compose. minSdk 30. Hak sistem via Deskpal Starter milik sendiri (ADR-004, ADR-006).
- Kode di modul `privileged` hanya untuk hal yang butuh hak shell. Network, TLS, encoder, UI tetap di proses aplikasi.
- Semua hidden API dibungkus wrapper + fallback, dan dicatat di `docs/compat.md`.
- ADB tidak boleh diekspos ke laptop client di produk.
- Koneksi tanpa TLS hanya di build debug dengan flag `--insecure-dev`.
- Perubahan pada jalur video/input wajib disertai hasil ukur di `docs/measurements/`.
- Keputusan arsitektur baru → ADR di `docs/adr/NNN-judul.md` (Context, Decision, Consequences).

## Penamaan
- Port default Deskpal Link: 47800 control, 47801 video, 47802 audio (disetujui Han 2026-09-27).
- Nama produk: **Deskpal** (ADR-019). Perusahaan: Laksa. **applicationId / package: `com.laksa.deskpal`** (ditetapkan Han 2026-09-27). Modul turunan pakai prefix yang sama (mis. `com.laksa.deskpal.privileged`).
- Nama produk di kode/UI wajib lewat satu konstanta/resource (bisa diganti setelah trademark clearance).
- Fitur pairing/koneksi: Deskpal Link.

## Tanyakan ke Han, jangan asumsikan
Nama produk, `applicationId`, signing key, port default, dan perubahan apa pun terhadap keputusan yang dikunci di `PLAN.md` bagian 1.

## Jika buntu
Berhenti dan laporkan: apa yang dicoba, bukti (log, versi Android, merek HP), dan alternatif yang diusulkan.

## Lingkungan Han
Windows + PowerShell. Tulis script build/deploy yang jalan di PowerShell (atau jelaskan jika butuh WSL untuk cross-compile).

## Catatan repo
- `windows-client/` = client C++ milik sendiri (dimulai M3).
- `D:\lelana-ref\scrcpy-v4.1\` (di luar repo) = scrcpy hasil build M0, hanya untuk eksperimen. `tools/scripts/m0-experiment.ps1` memakainya.
