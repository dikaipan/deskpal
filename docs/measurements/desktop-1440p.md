# Desktop 2560x1440 @ 432 dpi (I2405, Wi-Fi, 2026-12-26)

Client Rust build debug, `--probe 60`, APK debug hari itu.

- Latensi klik ke gambar ter-decode: p50 107,5 ms, p95 118,6 ms, p99 124,9 ms, 0 hilang (klik sampai digambar di HP p50 13,1 ms).
- FPS selama probe: 57-61 (rata-rata 57,6 termasuk awal sesi).
- Pembanding: belum ada ukuran 1920x1080 pada kondisi yang sama hari ini. Rentang p95 di r4.md (1080p) 84-123 ms.
- Belum diukur: USB, suhu, pemakaian lama.

## 3456x1944 @ 432 dpi (sesudah Han: "terlalu besar")

Kondisi dan cara sama: p50 104,8 ms, p95 117,4 ms, p99 119,6 ms, 0 hilang; FPS 56-60 (rata-rata 57,7 termasuk awal sesi). Umur frame +-53 ms (2560x1440: +-38 ms).
