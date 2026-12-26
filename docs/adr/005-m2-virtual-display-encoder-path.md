# ADR-005: Jalur layar virtual + encoder (hasil validasi PLAN §3.2-A)

- **Status:** Accepted (divalidasi di Fold5; HP uji lain menyusul)
- **Tanggal:** 2026-09-27
- **Milestone:** M2
- **Disetujui oleh:** — (tidak mengubah PLAN §1)

## Context
PLAN §3.2-A: encoder dan network ada di proses app, sedangkan proses privileged hanya membuat VirtualDisplay dari `Surface` yang dikirim lewat AIDL. Risiko di PLAN §10: surface lintas proses mungkin tidak bisa dipakai. M2 harus membuktikannya dan memilih cara membuat display serta meluncurkan app.

## Options
Membuat display dari proses shell:
1. `DisplayManager.createVirtualDisplay(name, w, h, dpi, surface, flags)` (API publik), dengan `DisplayManager` yang dibuat untuk Context ber-paket `com.android.shell`.
2. `IDisplayManager.createVirtualDisplay(...)` lewat reflection. Signature-nya berubah hampir di setiap versi Android.

Meluncurkan app ke display:
1. Perintah `am start --display N [--windowingMode 5]`. CLI terdokumentasi, stabil, dan jalan sebagai shell. Butuh ±110 ms karena men-spawn proses.
2. `IActivityTaskManager.startActivity*` lewat reflection. Lebih cepat, tapi signature-nya berubah antarversi.

File debug:
1. Hanya `.h264` (PLAN).
2. `.h264` + `.mp4` (MediaMuxer, API framework) sekaligus. File `.mp4` bisa diputar Han tanpa ffplay.

## Decision
- **Display:** opsi 1. `ShellContext` (ContextWrapper) melaporkan `getPackageName`/`getOpPackageName`/`getAttributionSource` = `com.android.shell`, supaya lolos pemeriksaan "paket milik uid pemanggil" di DisplayManagerService. Satu-satunya hidden API yang dipakai adalah konstruktor `DisplayManager(Context)` (`HiddenApi.newDisplayManager`).
- **Flag** dipilih di proses privileged per versi. App hanya mengirim `DisplayOptions` (bitmask milik kita). Kalau flag yang diperluas ditolak (`SecurityException`), otomatis dicoba ulang dengan flag dasar, dan alasannya dilaporkan di `CreatedDisplay.fallbackReason`.
- **Display terikat ke token Binder app.** Kalau proses app mati, display dilepas (linkToDeath).
- **Launch:** opsi 1 (`am start`) untuk M2. Jalur Binder dievaluasi di M5, dengan `am start` sebagai fallback.
- **File debug:** opsi 2. Juga `<nama>.txt` berisi statistik (fps per detik, jeda frame maksimum, bitrate, flag display, encoder).
- **Verifikasi rekaman tanpa FFmpeg:** `tools/scripts/video-frames.ps1` mengambil frame dari MP4 lewat Media Foundation/WinRT bawaan Windows.

## Hasil validasi (Fold5, Android 16, One UI 8.5)
- **Surface lintas proses: berhasil.** Encoder `c2.qti.avc.encoder` (High profile, level 4.2) di proses app, display di proses shell, dan gambar pola uji, Pengaturan, serta Chrome terekam dengan benar.
- Flag diterima penuh: `0x7dc9` = PUBLIC | OWN_CONTENT_ONLY | SUPPORTS_TOUCH | ROTATES_WITH_CONTENT | DESTROY_CONTENT_ON_REMOVAL | TRUSTED | OWN_DISPLAY_GROUP | ALWAYS_UNLOCKED | TOUCH_FEEDBACK_DISABLED | OWN_FOCUS. Tidak perlu fallback.
- `createDisplay` 10–28 ms; `am start` ±110 ms.
- Detail angka: `docs/measurements/m2.md`.

## Consequences
- Keputusan §3.2-A dipertahankan. Fallback "encoder di proses privileged" tidak dibutuhkan (setidaknya di Fold5).
- **Temuan yang harus ditangani di milestone berikutnya:**
  1. **HP dikunci → app di layar virtual berhenti** (Fold5). One UI mengabaikan `OWN_DISPLAY_GROUP` (log sistem: `Setting new display group 0 for display 16 ... flags: 0`), jadi layar virtual ikut tidur bersama layar HP. Wake lock per display (`DisplayWakeLock`) sudah dipasang tapi tidak berpengaruh di Fold5; masih perlu diuji di HP non-Samsung. App jalan lagi begitu layar HP menyala, walau masih di lockscreen. **Keputusan Han (2026-09-27): opsi (a)** — selama sesi, layar HP tetap menyala redup/hitam di atas lockscreen (HP tetap terkunci, desktop tetap jalan). Dikerjakan di **M3**, karena uji GO "tidak putus 15 menit" gagal kalau layar HP mati di tengah uji. Rancangan: activity hitam `setShowWhenLocked(true)` + `FLAG_KEEP_SCREEN_ON` + kecerahan minimum di layar HP selama sesi; tidak membuka kunci HP. Tetap diuji di HP non-Samsung (mungkin tidak perlu di sana; bila layar virtual punya display group sendiri, cukup `DisplayWakeLock`).
  2. **Pengulangan frame dibatasi:** `KEY_REPEAT_PREVIOUS_FRAME_AFTER` hanya mengulang ±10 frame (±1 detik), lalu encoder diam selama layar statis. Di M3, client baru atau permintaan keyframe saat layar diam dilayani dari cache GOP terakhir (keyframe terakhir + frame sesudahnya) di app.
  3. vsync layar virtual mengikuti layar HP (120 Hz saat menyala). Encoder dibatasi 60 fps oleh `KEY_MAX_FPS_TO_ENCODER` (terbukti: tanpa batas ini, 120 fps).

## Update 2026-09-27 (M4, keputusan Han)
Opsi (a) diubah: layar HP tetap menyala redup/hitam, **tapi HP tidak terkunci** selama sesi. Alasan: Android tidak memberi clipboard ke app saat HP terkunci (ADR-007). `SessionScreenActivity` meminta PIN sekali di awal sesi, lalu `FLAG_KEEP_SCREEN_ON` mencegah HP terkunci karena timeout.
