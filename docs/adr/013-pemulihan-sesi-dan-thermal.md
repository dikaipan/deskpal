# ADR-013 — Pemulihan sesi, thermal, dan baterai

## Context
Han meminta lanjut setelah implementasi M8, 2026-11-03. Verifikasi perangkat M6–M8 belum selesai. M9 membutuhkan pemulihan setelah Wi-Fi putus10detik, manajemen thermal, onboarding baterai, dan matriks uji.

## Decision
- Negosiasi HELLO flag bit1 menyatakan dukungan resume dan u32 resume_session_id opsional setelah flags. WELCOME capability bit3. Hanya sesi TLS dengan laptop masih dipercaya yang dapat disimpan selama5menit. Tidak ada resume pada mode plain debug atau Allow Once.
- Resume memerlukan fingerprint sertifikat kedua sisi yang sama, session id tepat, grace belum habis, serta sesi sudah detached. Tidak membuat desktop baru diam-diam ketika resume ditolak. Socket lama tidak boleh menghapus sesi yang sudah dimiliki handler baru.
- Heartbeat control timeout5detik. Putus tak terduga menghentikan audio, clipboard, transfer parsial dan sender video, tetapi mempertahankan virtual display, aplikasi, dan encoder. Client mencoba ulang alamat yang sama selama maksimum grace; jendela video Windows dapat dibuat ulang, desktop Android tetap sama. Tombol Tutup mengirim GOODBYE agar sesi dihapus segera. Restart HP/app tidak dapat dipulihkan.
- Thermal memakai API publik PowerManager, bitrate encoder diturunkan bertahap (moderate75%, severe50%, critical25%, min1Mbps) dan pulih setelah30detik stabil. Permintaan frame-rate Surface mengikuti batas60/30/15 jika didukung; ini petunjuk compositor, bukan jaminan FPS. Tidak membuang frame H.264 sembarangan karena merusak reference chain.
- Panduan baterai berdasarkan merek plus tombol pengaturan aplikasi/baterai publik, tanpa mengubah setting sistem otomatis. Tidak ada dependensi baru.

## Consequences
Wi-Fi berubah IP belum otomatis ditemukan ulang pada retry; tetap alamat yang dipilih untuk mencegah pindah HP. Grace memakan encoder/daya maksimal5menit; listener stop/revoke membatalkan lease. Clipboard harus diaktifkan ulang setelah pemulihan, file harus dikirim ulang; tidak ada resume file. Batas waktu TCP/TLS dipakai agar retry tidak menunggu tanpa batas. Klaim kompatibilitas dan FPS/latency/suhu wajib menunggu pengukuran HP. M9 belum dianggap selesai hanya dari build.
