# ADR-004: Lelana Starter menggantikan Shizuku (dijadwalkan setelah M3 = GO)

- **Status:** Accepted
- **Tanggal:** 2026-09-27
- **Milestone:** M2 (keputusan), dikerjakan di milestone baru "M3.5 — Lelana Starter"
- **Disetujui oleh:** Han (2026-09-27, dalam sesi: "saya tetap ingin kita tidak bergantung, saya mau lelana memiliki semua itu"; waktu dipilih: setelah M3 GO)

## Context
Proses privileged (layar virtual, meluncurkan app, input, clipboard, audio) butuh hak shell (uid 2000). Sampai M2, hak itu didapat lewat Shizuku, sebuah app pihak ketiga yang harus dipasang dan dinyalakan user. Kekurangannya:
- User harus memasang app kedua dan menyalakannya lagi setiap kali HP restart.
- Produk bergantung pada proyek luar (kelanjutan, perubahan API, perilaku antarversi).
- Onboarding jadi lebih panjang, dan nama produk lain muncul di alur utama.

ADR-002 sudah menyebut penggantian Shizuku sebagai opsi Phase 2. Han meminta LELANA memiliki mekanisme ini sendiri.

## Options
1. **Tetap Shizuku.** Tidak ada pekerjaan tambahan, tapi semua kekurangan di atas tetap ada.
2. **Root.** Tidak realistis untuk user umum.
3. **Lelana Starter (kode sendiri):** app menjadi klien Wireless debugging untuk HP-nya sendiri, lalu menjalankan proses privileged kita lewat `app_process` sebagai shell. Alurnya:
   - Pairing sekali: user menyalakan Wireless debugging dan memasukkan kode pairing 6 digit di app. Protokol pairing ADB (SPAKE2 di atas TLS) diimplementasikan sendiri.
   - Koneksi: ADB-over-TLS ke `localhost:<port>` (port ditemukan lewat mDNS `_adb-tls-connect._tcp`), autentikasi RSA dengan kunci milik app.
   - Menjalankan `app_process` dengan dex/APK kita sebagai shell. Binder proses privileged dikirim ke app (mis. lewat `ContentProvider.call` milik app).
   - Mungkin juga: setelah hak shell pertama didapat, app memberi dirinya `WRITE_SECURE_SETTINGS` (izin development, bertahan setelah reboot). Dengan izin itu, app bisa menyalakan Wireless debugging sendiri setelah HP restart, jadi tidak perlu tindakan user. **Harus diverifikasi per merek.**

## Decision
Opsi 3. Waktunya: **setelah M3 menghasilkan GO**, sebagai milestone "M3.5 — Lelana Starter", sebelum M4. Kalau M3 = NO-GO, pekerjaan ini tidak dikerjakan (tidak ada kerja terbuang). Sampai saat itu, Shizuku tetap dipakai **hanya untuk pengembangan**.

Aturan sampai M3.5:
- Semua kode privileged harus tetap tidak tahu siapa yang menyalakannya. Antarmukanya hanya `IPrivilegedService` (AIDL). Kode khusus Shizuku terbatas di `PrivilegedConnection` dan `ShizukuMonitor`.
- Kriptografi pairing (SPAKE2/Curve25519, HKDF, AES-GCM) ditulis sendiri atau memakai API platform (`javax.crypto`, `android.net.ssl.SSLSockets.exportKeyingMaterial`, API 29+). Library kripto pihak ketiga baru butuh ADR tersendiri.

## Consequences
- PLAN §1 diperbarui: "Hak akses sistem" jadi Lelana Starter (Shizuku sementara sampai M3.5), Shizuku dihapus dari daftar dependensi jangka panjang.
- Perkiraan kerja M3.5: 2–3 minggu. Risiko: perbedaan Wireless debugging antar-ROM, keharusan tersambung Wi-Fi saat start (Wireless debugging butuh Wi-Fi), dan kode kripto yang sensitif keamanan (wajib ditinjau).
- Setelah M3.5: dependensi Shizuku (API + provider) dihapus dari `NOTICE` dan Gradle.
- minSdk 30 tetap (Wireless debugging ada sejak Android 11).
