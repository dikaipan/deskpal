# PLAN.md — Deskpal (Universal Android Workspace)

> **Nama produk: Deskpal** (ADR-019) — *"Your PC goes with you."*
> Nama ini **belum final** (menunggu trademark clearance). Semua nama produk di kode harus diambil dari satu konstanta/resource, jangan di-hardcode, agar mudah diganti.

> Dokumen ini adalah rencana implementasi lengkap untuk AI coder (Claude Code).
> Baca seluruhnya sebelum menulis kode. Kerjakan **satu milestone per waktu**, berurutan.
> Status progres dicatat di `docs/STATUS.md`. Keputusan teknis dicatat sebagai ADR di `docs/adr/`.

---

## 1. Ringkasan Produk

**Visi:** HP Android menjadi komputer utama. Saat butuh layar besar, user membuka aplikasi di laptop Windows, dan seluruh desktop Android (semua aplikasi Android dalam jendela) tampil di laptop secara **wireless** — seperti Samsung DeX, tetapi untuk semua HP Android dan tanpa kabel.

**Cara kerja inti:**
1. HP membuat **layar virtual** (VirtualDisplay) 1920×1080 yang tidak terlihat di layar HP.
2. Di layar virtual berjalan **desktop launcher** buatan kita (taskbar, start menu). Aplikasi Android dibuka di sana sebagai **jendela freeform**.
3. Isi layar virtual di-encode H.264 oleh hardware encoder HP, dikirim lewat Wi-Fi ke **Windows client native**.
4. Mouse, keyboard, dan clipboard dari Windows dikirim balik ke HP.

**Keputusan yang sudah dikunci (jangan diubah tanpa persetujuan Han):**
| Topik | Keputusan |
|---|---|
| Client | **Native Windows**. Tidak ada web client (dikonfirmasi ulang 2026-12-21, ADR-018 D2). |
| Koneksi | Wireless (LAN Wi-Fi) adalah jalur utama. USB opsional di akhir. |
| Hak akses sistem | Hak shell tanpa root lewat **Deskpal Starter** milik sendiri (Wireless debugging ke HP sendiri, ADR-004), dikerjakan di M3.5 setelah M3 = GO. Sampai itu **Shizuku** dipakai sementara untuk pengembangan. |
| Android host | Kotlin + Jetpack Compose + Android API native. Bukan Flutter. |
| Minimum Android | Android 11 (API 30) — syarat Wireless Debugging (Deskpal Starter / Shizuku). |
| Kepemilikan kode | **Semua kode ditulis sendiri** (ADR-002). Tidak ada kode scrcpy di repo. scrcpy hanya boleh dibaca sebagai referensi perilaku Android, disimpan di luar repo (`D:\lelana-ref`). |
| Windows client | **Rust native** (ADR-018, 2026-12-21): Win32 + Direct3D 11 + Media Foundation + Schannel + WASAPI lewat crate `windows`. Tanpa SDL/FFmpeg. Client C++ (`windows-client/`, ADR-002) dibekukan dan tetap dipakai sampai paritas R5 lolos. Rencana: `docs/MERGE-PLAN.md`. |
| Dependensi pihak ketiga | Komponen OS (Android SDK, Windows SDK) dan yang disetujui lewat ADR. Rust (ADR-018): `windows` untuk client; `tokio`, `rustls`, `tokio-rustls` hanya untuk relay. Dependensi baru wajib lewat ADR. |

---

## 2. Aturan Kerja untuk AI Coder

1. **Kerjakan milestone berurutan.** Jangan mulai milestone berikutnya sebelum Definition of Done (DoD) milestone saat ini terpenuhi dan diverifikasi Han.
2. **AI tidak bisa memegang HP.** Setiap milestone punya bagian *Verifikasi Manual (Han)*. Tulis langkah uji yang jelas, lalu tunggu hasil dari Han sebelum menandai selesai.
3. **Hidden API Android berbeda per versi.** Setiap pemanggilan hidden API wajib: dibungkus wrapper, punya fallback atau error yang jelas, dan dicatat di `docs/compat.md` (versi Android yang sudah diuji).
4. **Kode privileged sekecil mungkin.** Hanya hal yang benar-benar butuh hak shell yang boleh berada di modul `privileged`. Semua logika lain (network, TLS, encoder, UI) di proses aplikasi biasa.
5. **Jangan pernah mengekspos ADB ke laptop client** dalam produk. ADB dari laptop hanya boleh untuk eksperimen M0.
6. **Ukur, jangan menebak.** Setiap perubahan pada jalur video/input harus disertai angka latency sebelum dan sesudah di `docs/measurements/`.
7. **Lisensi / kode sendiri:** jangan menyalin atau mengadaptasi kode dari proyek lain (termasuk scrcpy). Boleh membaca untuk memahami perilaku API Android, lalu menulis implementasi sendiri. Dependensi pihak ketiga yang disetujui dicatat di `NOTICE`.
8. **Jangan asumsikan hal berikut, tanyakan ke Han:** nama produk final (Deskpal belum lolos cek merek), package name (`applicationId`), signing key, port default final, dan apa pun yang mengubah keputusan di tabel bagian 1.
9. Jika menemukan bahwa suatu pendekatan tidak mungkin (misalnya API diblokir di versi Android tertentu), **berhenti dan laporkan** dengan bukti (log, versi Android, merek HP), beserta alternatif yang diusulkan.

---

## 3. Arsitektur

### 3.1 Gambaran Proses

```
┌──────────────────────── ANDROID PHONE ─────────────────────────┐
│                                                                 │
│  [App process — uid aplikasi biasa]                             │
│   ├─ HostService (Foreground Service, WifiLock low-latency)     │
│   ├─ NetworkServer (TCP + TLS 1.3, mDNS advertise)              │
│   ├─ VideoEncoder (MediaCodec H.264, input Surface)  ──┐        │
│   ├─ AudioEncoder (Opus)                               │        │
│   ├─ PairingManager + TrustStore (Android Keystore)    │ Surface│
│   ├─ DesktopLauncher (Activity di layar virtual)       │ via    │
│   └─ Phone UI (Compose): status, pairing, pengaturan   │ AIDL   │
│            │ AIDL (Binder)                             │        │
│            ▼                                           ▼        │
│  [Privileged process — uid shell via Shizuku UserService]       │
│   ├─ DisplayController: createVirtualDisplay(surface dari app)  │
│   ├─ InputInjector: inject mouse/key, UHID keyboard             │
│   ├─ TaskController: launch app di displayId, freeform,         │
│   │                  daftar task, focus, minimize, close        │
│   ├─ ClipboardBridge                                            │
│   ├─ AudioCapture (Android 11+)                                 │
│   └─ SettingsController (enable freeform, dsb.)                 │
└─────────────────────────────────────────────────────────────────┘
                 │  Wi-Fi LAN — TCP + TLS 1.3 (mTLS, pinned)
                 ▼
┌──────────────────────── WINDOWS CLIENT ────────────────────────┐
│  Discovery (DNS-SD) → Pairing → 3 koneksi: control/video/audio  │
│  Decode H.264 (Media Foundation, HW) → render (Direct3D 11)     │
│  Input capture (termasuk Win key / Alt+Tab via keyboard grab)   │
│  Audio Opus → speaker                                           │
└─────────────────────────────────────────────────────────────────┘
```

### 3.2 Keputusan Desain Penting

**A. Encoder dan network di proses aplikasi, bukan di proses privileged.**
Aplikasi membuat `MediaCodec` + `createInputSurface()`, lalu mengirim `Surface` (Parcelable) lewat AIDL ke proses privileged. Proses privileged membuat VirtualDisplay dengan surface tersebut. Alasannya:
- Proses shell tidak bisa memakai Android Keystore milik aplikasi, jadi TLS harus di proses aplikasi.
- Permukaan kode ber-hak shell tetap kecil (lebih aman).
- Foreground service, WifiLock, dan lifecycle aplikasi normal berlaku.
Validasi keputusan ini di M2. Jika gagal (misalnya display privileged tidak bisa memakai surface dari proses lain di versi tertentu), buat ADR dan laporkan.

**B. Tiga koneksi TCP terpisah** (control, video, audio), masing-masing TLS, seperti pola scrcpy. Mencegah head-of-line blocking antara video besar dan input kecil.

**C. Protokol wire milik sendiri (Deskpal Link).** Framing paket video/audio dan pesan control dirancang sendiri dan didokumentasikan di `protocol/PROTOCOL.md` (draf di M3). Prinsip: header biner kecil (tipe, panjang, PTS, flag keyframe), little-endian, versi protokol di handshake, rentang tipe pesan yang bisa diperluas.

**D. Shizuku UserService dalam mode daemon**, agar proses privileged tidak ikut mati saat proses UI aplikasi di-kill. HostService bertanggung jawab re-bind jika koneksi Binder putus.

---

## 4. Struktur Repository

```
/
├─ CLAUDE.md
├─ PLAN.md
├─ NOTICE                      # atribusi dependensi pihak ketiga (Shizuku, dsb.)
├─ android-host/               # Gradle project (Kotlin)
│  ├─ app/                     # HostService, network, encoder, UI, launcher
│  ├─ privileged/              # kode yang berjalan di Shizuku UserService
│  └─ aidl/                    # interface AIDL app <-> privileged
├─ windows-client/             # C++ native (Win32 + D3D11 + Media Foundation), CMake
├─ protocol/
│  └─ PROTOCOL.md              # spesifikasi wire: handshake, framing, pesan
├─ tools/
│  ├─ latency-probe/           # alat ukur click-to-photon (lihat M3)
│  └─ scripts/                 # build, deploy, collect logs
└─ docs/
   ├─ STATUS.md                # milestone aktif, checklist, blocker
   ├─ compat.md                # matriks versi Android / merek yang sudah diuji
   ├─ adr/                     # Architecture Decision Records
   └─ measurements/            # hasil ukur latency, fps, suhu, baterai
```

---

## 5. Spesifikasi Teknis per Komponen

### 5.1 Android Host — Umum
- `minSdk 30`, `targetSdk` terbaru yang stabil.
- Dependensi: Shizuku API + provider (`dev.rikka.shizuku`), Jetpack Compose, Kotlin Coroutines.
- Hidden API: wrapper berbasis reflection per service, ditulis sendiri. Jika diperlukan dari proses aplikasi, pertimbangkan library bypass hidden API; catat di ADR.
- **HostService:** foreground service. Android 14+ mewajibkan `foregroundServiceType`. Kandidat: `connectedDevice`. Verifikasi prasyarat izinnya dan jangan gunakan `dataSync` (dibatasi waktu di Android 15). Catat pilihan final di ADR.
- **WifiLock:** `WIFI_MODE_FULL_LOW_LATENCY` selama session aktif. Tanpa ini, power-save Wi-Fi menyebabkan lonjakan latency.
- **Thermal:** pantau `PowerManager.getCurrentThermalStatus()`. Saat status naik, turunkan fps/bitrate secara bertahap.

### 5.2 Privileged Module (Shizuku UserService)
Interface AIDL (draf, boleh disempurnakan dengan ADR):
```
interface IPrivilegedService {
  int  createDisplay(in Surface surface, int width, int height, int dpi, int flags);
  void resizeDisplay(int displayId, int width, int height, int dpi);
  void destroyDisplay(int displayId);

  oneway void injectMotion(in MotionEventData e);   // mouse move/click/scroll
  oneway void injectKey(in KeyEventData e);
  boolean     uhidKeyboardOpen();                    // evaluasi di M4
  oneway void uhidKeyboardReport(in byte[] report);

  boolean launchApp(String component, int displayId, boolean freeform);
  List<TaskInfoData> listTasks(int displayId);
  void focusTask(int taskId);
  void minimizeTask(int taskId);
  void closeTask(int taskId);

  String getClipboard();
  void   setClipboard(String text);

  ParcelFileDescriptor startAudioCapture(int sampleRate, int channels);
  void stopAudioCapture();

  CapabilityReport probeCapabilities();   // versi Android, freeform, flags display yg didukung
  boolean enableFreeform();               // settings global terkait freeform
  void ping();
}
```
Catatan implementasi:
- **Flags VirtualDisplay:** gunakan flags publik + hidden yang relevan (system decorations, trusted, own display group, always unlocked, own focus) sesuai dokumentasi AOSP; syarat versi awal tercatat di `docs/compat.md`. Deteksi dukungan per versi di `probeCapabilities()`.
- **Freeform:** aktifkan lewat settings global yang relevan (`enable_freeform_support`, `force_resizable_activities`). Di sebagian versi/ROM perubahan ini mungkin butuh reboot — deteksi dan tampilkan instruksi ke user. Buka aplikasi dengan `ActivityOptions.setLaunchDisplayId()` + windowing mode freeform (hidden). Cek juga apakah desktop windowing bawaan Android versi terbaru bisa aktif di layar virtual; jika bisa, catat di ADR karena bisa menghemat pekerjaan window manager.
- **IME:** keyboard virtual Android tidak boleh muncul untuk layar virtual. Gunakan display IME policy (`WindowManager` hidden API `setDisplayImePolicy`) untuk layar virtual.
- **Perilaku saat HP terkunci:** ini risiko besar. Uji apakah aplikasi di layar virtual tetap berjalan saat layar HP mati/terkunci, dan flag apa yang dibutuhkan (misalnya always-unlocked di versi yang mendukung).

### 5.3 Video Pipeline
- `MediaCodec` H.264, input dari `Surface`.
- Default awal: 1920×1080, maks 60 fps, 8 Mbps, profile High jika didukung, tanpa B-frame.
- Low latency: `KEY_LOW_LATENCY` (API 30+) jika didukung encoder, `KEY_PRIORITY` realtime, `KEY_REPEAT_PREVIOUS_FRAME_AFTER` agar layar statis tetap punya frame berkala, request sync frame saat client baru terhubung atau paket hilang.
- Batasi fps ke encoder (`KEY_MAX_FPS_TO_ENCODER` bila didukung, atau pembatasan frame sendiri).
- Setiap frame membawa PTS berbasis waktu capture (untuk pengukuran latency).
- H.265: opsional, hanya jika encoder HP dan decoder laptop mendukung. Jangan kerjakan di Phase 1 kecuali Han minta.

### 5.4 Protokol (detail ditulis di `protocol/PROTOCOL.md` pada M3/M6)
- **Nama komponen:** fitur pairing & koneksi disebut *Deskpal Link* di UI.
- **Port:** 47800 (control), 47801 (video), 47802 (audio) — disetujui Han 2026-09-27.
- **Handshake control:** TLS → `HELLO {proto_version, client_id, client_name}` → server cek trust → `WELCOME {session_id, display_size, codec, capabilities}` atau `PAIRING_REQUIRED`.
- **Video/audio socket:** TLS → `ATTACH {session_id, stream_type}` → aliran paket Deskpal Link.
- **Control messages:** format sendiri: inject key/text/mouse/scroll, clipboard, dsb., plus pesan workspace, misalnya: `LAUNCH_APP`, `LIST_TASKS`, `RESIZE_DISPLAY`, `PING/PONG` (sinkronisasi jam untuk pengukuran), `STATS`.
- **Heartbeat** tiap 1 detik; timeout 5 detik → client masuk mode reconnect, server mempertahankan display & aplikasi selama grace period (default 5 menit) agar session bisa di-resume.

### 5.5 Keamanan
- **Identitas perangkat:** HP dan client masing-masing punya keypair dan sertifikat self-signed. HP menyimpannya di Android Keystore. Client menyimpannya dengan Windows DPAPI.
- **Pairing (numeric comparison):**
  1. Client terhubung TLS tanpa pin (first contact), keduanya saling kirim sertifikat.
  2. Keduanya menghitung kode 6 digit dari `SHA-256(cert_hp || cert_client)`.
  3. HP menampilkan kode + nama client + tombol *Allow Once / Trust Device / Reject*. Client menampilkan kode yang sama.
  4. Jika user menyetujui, fingerprint disimpan di kedua sisi.
- **Koneksi berikutnya:** mTLS dengan fingerprint yang di-pin. *Trust Device* → langsung terhubung. *Allow Once* → tidak disimpan.
- HP punya daftar trusted device dengan tombol cabut (revoke).
- Semua koneksi tanpa TLS **hanya** boleh lewat flag debug build (`--insecure-dev`), tidak pernah di build release.

### 5.6 Discovery
- HP: `NsdManager` mengiklankan `_deskpal._tcp`. TXT record: `id` (hash pendek), `name`, `proto`, `fp` (prefix fingerprint).
- Windows: DNS-SD API bawaan Windows 10+ untuk browse. Fallback: input IP manual.
- HP juga menampilkan IP + port di layar untuk troubleshooting.

### 5.7 Windows Client (C++ native)
Stack: C++20, CMake, MSVC (Visual Studio Build Tools). Win32 window, Direct3D 11 render, Media Foundation H.264 decoder (DXVA/hardware), WASAPI audio. Installer `.exe` di M9.
1. Koneksi langsung TCP + TLS memakai **Schannel** (TLS bawaan Windows) — tanpa OpenSSL/mbedTLS. Tidak ada ADB.
2. Tambah discovery, pairing, dan penyimpanan trust.
3. Keyboard grab (low-level keyboard hook `WH_KEYBOARD_LL`) agar Win key, Alt+Tab, Ctrl+W diteruskan ke Android saat jendela fokus. Sediakan hotkey untuk melepas grab (misalnya Ctrl+Alt+Shift).
4. Mode fullscreen borderless dan windowed.
5. Overlay statistik (toggle): fps, bitrate, RTT, decode time, estimasi latency.
6. UI Phase 1 boleh sederhana (CLI + satu jendela Win32). UI lengkap (daftar perangkat, pengaturan) ada di Phase 2.

### 5.8 Desktop Launcher (Activity di layar virtual)
- Taskbar bawah: tombol Start, ikon aplikasi yang berjalan di display ini, jam, baterai, Wi-Fi.
- Start menu: grid aplikasi (dari `PackageManager`, kategori LAUNCHER) + pencarian.
- Klik ikon taskbar → focus / minimize (toggle). Klik kanan → close.
- Tombol Win (META) → buka Start menu. Alt+Tab → task switcher buatan launcher (jika tidak ditangani sistem).
- Wallpaper sederhana. Resolusi & DPI mengikuti display.
- Launcher adalah Activity biasa di aplikasi kita yang diluncurkan ke `displayId` layar virtual; tidak perlu menjadi default home app HP.

---

## 6. Milestones Phase 1

Estimasi untuk 1 developer. Total ± 18–20 minggu.

### M0 — Eksperimen & Setup (1 minggu)
**Tujuan:** membuktikan konsep dasar dengan scrcpy asli sebelum menulis kode.
Tugas:
- [x] Buat struktur repo (bagian 4), `docs/STATUS.md`, template ADR.
- [ ] Build client scrcpy untuk Windows dari source (versi rilis stabil terbaru), catat versinya di ADR-001. *(Alat eksperimen saja, di luar repo — ADR-002.)*
- [ ] Tulis panduan eksperimen untuk Han: scrcpy via ADB wireless + layar virtual baru (`--new-display=1920x1080`) + `--start-app`, dengan freeform diaktifkan.
- Catatan ADR-002: eksperimen yang belum selesai dengan scrcpy (terutama perilaku saat HP terkunci) diuji ulang di M2 dengan kode kita sendiri.
**Verifikasi Manual (Han):** jalankan eksperimen di 3 HP (Pixel, Samsung, Xiaomi/Oppo). Catat: apakah jendela freeform muncul, latency subjektif, stabilitas 15 menit, perilaku saat HP dikunci.
**DoD:** hasil eksperimen tercatat di `docs/measurements/m0.md` dan `docs/compat.md`.

### M1 — Android Host Skeleton + Shizuku (1–2 minggu)
Tugas:
- [x] Project Gradle: modul `app`, `privileged`, `aidl`.
- [x] Alur onboarding Shizuku: deteksi terpasang/berjalan, minta izin, tampilkan instruksi jika belum aktif.
- [x] Bind UserService (mode daemon), `ping()`, `probeCapabilities()`.
- [x] HostService foreground + notifikasi + WifiLock.
- [x] Layar status di HP: Shizuku OK/tidak, versi Android, capability report.
**DoD:** di 3 HP uji, status menunjukkan Shizuku terhubung dan capability report tampil. Proses privileged tetap hidup setelah aplikasi di-swipe dari recents.

### M2 — Layar Virtual + Encoder (2 minggu)
Tugas:
- [x] `VideoEncoder` di proses app, `Surface` dikirim ke `createDisplay()`.
- [x] `launchApp()` ke display tersebut (freeform bila didukung).
- [x] Mode debug: tulis stream H.264 ke file selama 30 detik.
- [x] Validasi keputusan desain 3.2-A; tulis ADR hasilnya.
**Verifikasi Manual (Han):** ambil file `.h264`, putar dengan ffplay, pastikan aplikasi terlihat dan bergerak.
**DoD:** file video valid di minimal 2 dari 3 HP uji; masalah di HP ketiga terdokumentasi.

### M3 — Jaringan + Windows Client Video (2–3 minggu) → **GO/NO-GO**
Tugas:
- [x] NetworkServer (sementara tanpa TLS, hanya build debug dengan `--insecure-dev`).
- [x] Framing Deskpal Link (draf `protocol/PROTOCOL.md`); Windows client C++: koneksi langsung ke IP:port, decode Media Foundation, render D3D11.
- [x] PING/PONG + sinkronisasi offset jam; overlay statistik.
- [x] Mode "layar HP redup" selama sesi (keputusan Han 2026-09-27, ADR-005): activity hitam di atas lockscreen + keep screen on + kecerahan minimum, agar desktop tetap jalan saat HP terkunci. HP tetap terkunci.
- [x] `tools/latency-probe`: Activity uji di layar virtual yang mengubah warna blok saat menerima klik; client mengirim klik bertimestamp dan mendeteksi perubahan warna pada frame yang di-decode → hitung click-to-decoded-frame latency otomatis (p50/p95/p99).
**Target GO:** p95 < 80 ms di Wi-Fi 5 GHz, 1080p stabil ≥ 55 fps saat ada gerakan, tidak putus 15 menit.
**DoD:** laporan `docs/measurements/m3.md` + rekomendasi GO/NO-GO. **Berhenti dan tunggu keputusan Han.** → **GO (Han, 2026-09-27).**

### M3.5 — Deskpal Starter: pengganti Shizuku (2–3 minggu, hanya jika M3 = GO) — ADR-004
Tugas:
- [x] Pairing Wireless debugging dari dalam app (kode 6 digit lewat notifikasi; protokol pairing ADB/SPAKE2 ditulis sendiri).
- [x] Klien ADB-over-TLS ke HP sendiri (mDNS untuk port, kunci RSA milik app).
- [x] Menjalankan proses privileged via `app_process` sebagai shell + serah-terima Binder ke app; mode daemon + rebind seperti sekarang.
- [x] Evaluasi start otomatis setelah reboot (app memberi dirinya `WRITE_SECURE_SETTINGS`, lalu menyalakan Wireless debugging sendiri) per merek. Fold5 OK; merek lain menyusul.
- [x] Hapus Shizuku dari Gradle, onboarding, dan `NOTICE`.
**DoD:** di HP uji, Deskpal mendapat hak shell tanpa app lain terpasang; daemon bertahan seperti DoD M1; perilaku setelah reboot terdokumentasi.

### M4 — Input Lengkap (2 minggu)
Tugas:
- [ ] Mouse: move/hover, klik kiri/kanan/tengah, drag, scroll (termasuk scroll halus).
- [ ] Keyboard: evaluasi UHID keyboard vs inject key event (ADR). UHID lebih disukai jika membuat Android memperlakukannya sebagai keyboard fisik (layout, shortcut native).
- [ ] Input teks non-ASCII (fallback via clipboard jika perlu).
- [ ] Keyboard grab di client + hotkey lepas grab.
- [ ] IME policy: keyboard virtual tidak muncul untuk layar virtual.
**DoD:** bisa mengetik dokumen di Google Docs dan chat di WhatsApp dari laptop, shortcut Ctrl+C/V/Z/A berfungsi di aplikasi Android.

### M5 — Desktop Launcher + Freeform (3 minggu)
Tugas:
- [ ] Launcher sesuai 5.8.
- [ ] `listTasks/focusTask/minimizeTask/closeTask` + sinkronisasi taskbar (event-driven bila memungkinkan, polling ringan sebagai fallback).
- [ ] Posisi & ukuran default jendela yang wajar (cascade).
- [ ] Penanganan aplikasi non-resizable / orientasi terkunci.
**DoD:** 5 aplikasi uji (Chrome, WhatsApp, Google Docs, aplikasi POS milik Han, Termux) bisa dibuka, digeser, di-resize, di-minimize, dan ditutup dari taskbar.

### M6 — Discovery + Pairing + TLS (2 minggu)
Tugas:
- [ ] Implementasi 5.5 dan 5.6 penuh. Hapus jalur tanpa TLS dari build release.
- [ ] Layar trusted devices + revoke di HP.
- [ ] `protocol/PROTOCOL.md` final untuk handshake.
**DoD:** laptop baru menemukan HP otomatis, pairing dengan kode < 30 detik, koneksi berikutnya otomatis. Uji negatif: device yang dicabut tidak bisa terhubung; sertifikat berbeda ditolak.

### M7 — Clipboard + File Drop (2 minggu)
- [ ] Clipboard teks dua arah otomatis (bisa dimatikan).
- [ ] Drag & drop file dari Windows ke jendela → tersimpan di `Download/` HP, dengan progres.
**DoD:** copy di Windows → paste di aplikasi Android dan sebaliknya; file 100 MB terkirim tanpa mengganggu kelancaran video.

### M8 — Audio (1–2 minggu)
- [ ] Capture audio (`AudioPlaybackCapture`/`REMOTE_SUBMIX` via hak shell, Android 11+), encode Opus (MediaCodec), decode Opus di Windows (Media Foundation bila tersedia; jika tidak, ADR untuk libopus), putar via WASAPI.
**DoD:** video YouTube di Chrome terdengar di laptop dengan sinkronisasi yang masuk akal (< 150 ms selisih).

### M9 — Hardening & Uji Menyeluruh (2 minggu)
- [ ] Reconnect & resume session (Wi-Fi putus 10 detik → kembali ke kondisi sama).
- [ ] Manajemen thermal (5.1).
- [ ] Onboarding optimasi baterai per merek (Samsung, Xiaomi, Oppo).
- [ ] Matriks uji bagian 7.
**DoD:** semua kriteria sukses bagian 8 terpenuhi atau gap-nya terdokumentasi.

### M10 (opsional) — Mode USB
- [ ] Koneksi lewat USB sebagai alternatif (latency lebih rendah + charging). Rancang tanpa mengekspos ADB umum ke client; buat ADR.

---

## 7. Matriks Uji

| Dimensi | Variasi |
|---|---|
| HP | Pixel (Android stock), Samsung (One UI), Xiaomi/Oppo (ROM agresif) |
| Versi Android | minimal satu di 11–13 dan satu di 14+ |
| Jaringan | Wi-Fi 5 GHz router rumah, 2.4 GHz, hotspot HP → laptop |
| Laptop | minimal 2: satu dengan GPU terintegrasi lama, satu modern |
| Skenario | idle 2 jam, video YouTube 30 menit, mengetik 30 menit, 5 jendela terbuka, HP dikunci saat session, Wi-Fi putus-sambung, HP restart (alur aktivasi ulang Shizuku) |

Setiap hasil uji dicatat di `docs/compat.md` dengan format: tanggal, HP, versi Android, versi build, skenario, hasil, catatan.

---

## 8. Kriteria Sukses Phase 1

- 5 aplikasi uji bisa dipakai normal sebagai jendela.
- Latency click-to-decoded-frame p95 < 80 ms di Wi-Fi 5 GHz.
- 1080p stabil ~60 fps saat ada gerakan.
- Session 2 jam tanpa putus dan tanpa dimatikan sistem, di 3 merek HP.
- Pairing perangkat baru < 30 detik; koneksi berikutnya otomatis.
- Suhu HP dan konsumsi baterai tercatat dan dapat diterima (target awal ditentukan setelah M3).

---

## 9. Keterbatasan yang Sudah Diketahui (bukan bug)

- Aplikasi dengan perlindungan layar (`FLAG_SECURE`: banyak aplikasi banking, sebagian aplikasi video berbayar) tampil hitam di layar virtual.
- Aplikasi dengan orientasi terkunci / non-resizable tampil dengan ukuran tetap.
- Aplikasi single-instance (misalnya WhatsApp) pindah dari layar HP ke desktop, tidak tampil di dua tempat.
- Setelah HP restart, Shizuku perlu diaktifkan ulang oleh user (kecuali root).
- Perilaku freeform berbeda antar ROM.
- Encoding terus-menerus menambah panas dan konsumsi baterai.

---

## 10. Risiko & Mitigasi

| Risiko | Dampak | Mitigasi | Dicek di |
|---|---|---|---|
| Aplikasi di layar virtual berhenti saat HP terkunci | Tinggi | flags display, wake lock, uji per versi | M0, M2 |
| Surface lintas proses tidak bisa dipakai display privileged | Sedang | fallback: encoder di proses privileged + stream via pipe | M2 |
| Latency Wi-Fi tidak stabil | Tinggi | WifiLock low-latency, rekomendasi 5 GHz, bitrate adaptif | M3 |
| Freeform tidak tersedia/berbeda di ROM tertentu | Sedang | capability probe, fallback jendela maximized | M0, M5 |
| ROM mematikan proses | Tinggi | FGS, Shizuku daemon, onboarding baterai, reconnect | M1, M9 |
| Thermal throttling | Sedang | adaptasi fps/bitrate | M9 |

---

## 11. Setelah Phase 1 (garis besar, jangan dikerjakan sekarang)

- **Phase 2 — Produk Harian:** UI client Windows lengkap (daftar perangkat & pengaturan), notifikasi Android di desktop, workspace resume, Work Profiles, Control Deck di HP (trackpad, media).
- **Phase 3 — Integrasi Lanjutan:** multi-monitor, file manager terintegrasi, kamera & mikrofon, continuity HP ↔ desktop, klien macOS/Linux.
- **Phase 4 — Ekosistem:** akses remote via internet (WebRTC/QUIC), AI workspace assistant, universal search, privacy mode, proximity lock, dukungan TV (Miracast/Chromecast).
