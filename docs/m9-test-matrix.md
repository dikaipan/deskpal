# Matriks penerimaan Phase 1 — M9

Status 2026-11-03: implementasi M9 tersedia, **belum lulus penerimaan**. Hasil historis M3–M6 tidak otomatis berlaku pada build0.9.0-m9. Isi hasil baru pada docs/compat.md dan measurements/m9.md, tautkan log di logs lokal; media pribadi tidak masuk repo.

| Area | Kriteria | Bukti build terbaru |
|---|---|---|
| Perangkat | Samsung, Xiaomi/Oppo, dan merek lain; termasuk iQOO yang tersedia | iQOO API36 diuji parsial pada APK21/22; merek lain build terbaru belum |
| Android | Minimal satu API30–33 dan satu API34+ | Belum diuji |
| Laptop | GPU terintegrasi lama dan laptop modern, minimal2 | Satu Windows hanya uji lokal decoder/render hening |
| Jaringan | Wi-Fi5GHz, 2.4GHz, hotspot | Belum diuji |
| Pairing | Temukan otomatis, kode<30detik, reconnect dipercaya, revoke dan sertifikat beda ditolak | M6 manual tetap terbuka |
| Desktop | Chrome, WhatsApp, Docs, POS, Termux: buka/geser/resize/minimize/tutup | M5 historis parsial; build terbaru belum diuji |
| Input | Ketik30menit, shortcut, Unicode, tidak ada modifier tertahan setelah reconnect | Belum diuji |
| Video | 1080p bergerak ≥55fps, p95 click-to-decoded<80ms | iQOO USB sebelum/sesudah APK21→22:58,8→59,4fps, p95 109,7→106,6ms/100probe; belum target latency; Wi-Fi penerimaan belum diukur |
| Clipboard | Dua arah, izin/nonaktif, tidak ada gema/fallback input bocor | JVM lulus; HP belum |
| File | 100MB utuh sambil video, error/cancel tanpa file parsial | Loopback lulus; HP/video belum |
| Audio | YouTube Chrome terdengar, A/V<150ms, stop/restart dan revoke | iQOO nyata gagal membuat AudioRecord; video tetap hidup; belum terdengar/AV belum diukur |
| Resume | Putus10detik kembali ke session/display/app/teks/layout sama | Policy JVM/mock client lulus; HP belum |
| Session | Idle2jam dan pemakaian2jam di3merek tanpa mati sistem | Belum diuji |
| Media | YouTube30menit dengan audio, tanpa drift/backlog | Belum diuji |
| Layar HP | PIN awal, redup selama sesi, tombol power sesuai keputusan M4 | Build terbaru belum diuji |
| Thermal | Eskalasi pembatasan, recovery30detik, FPS/bitrate/suhu tercatat | iQOO moderate2: log bitrate8→6Mbps; sensor38,6→38,5°C selama51s USBcharging; recovery dalam sesi dan konsumsi belum diuji |
| Baterai | Panduan merek sesuai menu HP, background/reboot, konsumsi tercatat | Belum diuji |
| Reboot | Starter pulih dan error jelas; app/HP restart tidak diklaim resume | Belum diuji pada build terbaru |
| Distribusi | Installer per pengguna, shortcut, install/upgrade/uninstall, laptop tanpa SDK | Kandidat unsigned Release dan uji ekstraksi/hash/insecure gate tersedia; UI install/uninstall/laptop kedua belum diuji; signing key belum diputuskan |

## Mencatat satu pengujian
Tanggal; build/versionCode; model/ROM/API; laptop/GPU; jaringan/band; skenario/durasi; hasil; angka; log; langkah reproduksi. Untuk setiap kegagalan, catat apa yang dicoba dan alternatif sebelum mengubah keputusan arsitektur terkunci. Manual Han tetap menjadi gate penutupan milestone.
