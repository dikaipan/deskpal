# Kompatibilitas

Dua bagian: (A) hidden API / flag yang kita pakai dan versi Android yang mendukungnya, (B) log uji per perangkat (format PLAN §7).

## A. Hidden API & flag

| Item | Sumber | Syarat versi | Diuji di | Catatan |
|---|---|---|---|---|
| `wm user-rotation -d ID lock 0`, `wm fixed-to-user-rotation -d ID enabled` + baca balik | `hidden/DesktopRotation` (ADR-015) | Deteksi runtime; API30–35 belum diuji | iQOO I2401 A16/API36 ✓ | Hanya display virtual ID>0. Sebelum launch, logical display landscape tetap; portrait app memakai letterbox. Gagal/unsupported → release display + error jelas, tidak mengubah display0. |
| `VIRTUAL_DISPLAY_FLAG_PUBLIC \| PRESENTATION \| OWN_CONTENT_ONLY \| SUPPORTS_TOUCH \| ROTATES_WITH_CONTENT` | scrcpy v4.1 `NewDisplayCapture` | API 30+ (dipakai scrcpy tanpa cek versi) | — | |
| `SHOULD_SHOW_SYSTEM_DECORATIONS` | scrcpy v4.1 | API 30+ | — | dimatikan oleh `--no-vd-system-decorations` |
| `TRUSTED \| OWN_DISPLAY_GROUP \| ALWAYS_UNLOCKED \| TOUCH_FEEDBACK_DISABLED` (bit 10, 11, 12, …) | scrcpy v4.1 | **API 33+** | — | tanpa `ALWAYS_UNLOCKED`, perilaku saat HP terkunci di API 30–32 belum diketahui (uji E6) |
| `OWN_FOCUS \| DEVICE_DISPLAY_GROUP` | scrcpy v4.1 | **API 34+** | — | |
| settings global `enable_freeform_support`, `force_resizable_activities`, `force_desktop_mode_on_external_displays` | Developer options | bervariasi per ROM | — | kemungkinan butuh reboot |
| display IME policy (`--display-ime-policy=local`) | scrcpy v4.1 | cek di M0 | — | |
| `android.os.ServiceManager.getService(String)` (reflection) | `privileged/hidden/HiddenApi.kt` | API 30+ | Fold5 A16 ✓ | dipakai untuk semua service di bawah |
| `IWindowManager.Stub.asInterface` (service `window`) | `HiddenApi.probe()` (M1) | API 30+ | Fold5 A16 ✓ | M2: IME policy, display |
| `IActivityTaskManager.Stub.asInterface` (service `activity_task`) | `HiddenApi.probe()` (M1) | API 30+ | Fold5 A16 ✓ | M2/M5: launch di display, task |
| `IInputManager.Stub.asInterface` (service `input`) | `HiddenApi.probe()` (M1) | API 30+ | Fold5 A16 ✓ | M4: inject input |
| `DisplayManagerGlobal.getInstance()` | `HiddenApi.probe()` (M1) | API 30+ | Fold5 A16 ✓ | |
| konstruktor `DisplayManager(Context)` (reflection) | `HiddenApi.newDisplayManager` (M2) | API 30+ | Fold5 A16 ✓ | dipakai dengan `ShellContext` (paket `com.android.shell`) → `createVirtualDisplay` publik |
| `DisplayManager.createVirtualDisplay` dengan Surface dari proses app | `DisplayController` (M2) | API 30+ | Fold5 A16 ✓ | flag `0x7dc9` diterima penuh (lihat ADR-005) |
| `VIRTUAL_DISPLAY_FLAG_OWN_DISPLAY_GROUP` benar-benar membuat display group sendiri | `DisplayController` (M2) | API 33+ | Fold5 A16 ✗ | One UI tetap memasang group 0 → layar virtual tidur bersama HP |
| `PowerManager.newWakeLock(int, String, int displayId)` (hidden) | `hidden/DisplayWakeLock` (M2) | API 33+ | Fold5 A16: terpasang, tanpa efek | hanya berguna bila display punya power group sendiri |
| `am start --display N --windowingMode 5` | `TaskController` (M2) | API 28+ | Fold5 A16 ✓ | freeform muncul walau `enable_freeform_support`=null |
| `IActivityTaskManager.startActivity` (11 parameter, `com.android.shell`) + `ActivityOptions.setLaunchBounds`/`setLaunchWindowingMode` | `ActivityLauncher` | API 30+ | I2405 A17 ✓ | jendela muncul di posisi tujuan sejak layar pembuka; gagal → `am start` |
| MediaCodec `KEY_REPEAT_PREVIOUS_FRAME_AFTER` | `VideoEncoder` (M2) | API 19+ | Fold5 A16: ±10 ulangan lalu berhenti | cache GOP di M3 |
| `IActivityManager.getContentProviderExternal` + `IContentProvider.call(AttributionSource, authority, method, arg, Bundle)` (reflection) | `privileged/hidden/BinderDelivery.kt` (M3.5) | API 30+ (bentuk `call` berubah antar rilis; dipilih overload dengan parameter terbanyak) | Fold5 A16 ✓ | menyerahkan Binder proses privileged ke `BinderProvider` app; ada overload default `(String,String,String,Bundle)` yang salah dipilih kalau memakai `firstOrNull` |
| `ActivityThread.systemMain().getSystemContext()` (reflection) | `PrivilegedMain` (M3.5) | API 30+ | Fold5 A16 ✓ | Context untuk `app_process` tanpa Shizuku |
| `ActivityManager.getRunningAppProcesses()` dari uid shell | `PrivilegedMain.watchAppProcess` (M3.5) | API 30+ | Fold5 A16 ✓ | melihat proses app lain; daemon mengirim ulang Binder saat pid app berubah |
| `IInputManager.injectInputEvent(InputEvent, int)` (reflection) | `privileged/hidden/InputInjector` (M4) | API 30+ | Fold5 A16 ✓ | mode async (0); mouse & keyboard ke layar virtual |
| `InputEvent.setDisplayId(int)` (hidden) | `InputInjector` (M4) | API 29+ | Fold5 A16 ✓ | event masuk ke layar virtual, bukan layar HP |
| `MotionEvent.setActionButton(int)` (hidden) | `InputInjector` (M4) | API 23+ | Fold5 A16 ✓ | wajib untuk `ACTION_BUTTON_PRESS/RELEASE` (klik kanan/tengah) |
| `IWindowManager.setDisplayImePolicy(int, HIDE=2)` (reflection) | `privileged/hidden/ImePolicy` (M4) | API 31+ (API 30: `setShouldShowIme(int, false)`) | Fold5 A16 ✓ | keyboard layar tidak muncul di layar virtual |
| Inject `KeyEvent.ACTION_MULTIPLE` (teks dalam key event) | — (dicoba M4) | — | Fold5 A16 ✗ | ditolak InputDispatcher; tidak dipakai |
| Clipboard saat HP terkunci (`ClipboardService.isDeviceLocked`) | `LinkInput` fallback teks (M4) | semua versi (perilaku AOSP) | Fold5 A16 ✗ | app tidak bisa membaca clipboard selama HP terkunci → Ctrl+C/V & teks non-ASCII tidak jalan |
| `IActivityTaskManager.getTasks(int, boolean, boolean, int displayId)` (reflection) | `privileged/hidden/TaskApi` (M5) | API 33+ (API 31–32 `getTasks(int,bool,bool)`, API 30 `getFilteredTasks`) | Fold5 A16 ✓ | `displayId`, `token`, `configuration.windowConfiguration` dibaca lewat reflection |
| `IActivityTaskManager.setFocusedTask(int)` / `removeTask(int)` | `TaskApi` (M5) | API 30+ | Fold5 A16 ✓ | fokus & tutup jendela |
| `IActivityTaskManager.resizeTask(int, Rect, int)` | `TaskApi` (M5) | API 30+ | Fold5 A16 ✓ | A16 mengembalikan void (sebelumnya boolean) |
| `WindowContainerTransaction.setHidden` + `IWindowOrganizerController.applyTransaction` | `TaskApi` (M5) | API 30+ | Fold5 A16 ✓ | minimize jendela |
| `appops set <pkg> SYSTEM_ALERT_WINDOW allow` dari shell | `PrivilegedService.allowOverlay` (M5) | semua | Fold5 A16 ✓ | overlay taskbar di layar virtual |
| One UI: freeform tetap di atas task fullscreen | — (M5) | — | Fold5 A16 ✓ | wallpaper Activity fullscreen tidak menutupi jendela |
| Soket abstrak app → proses shell | — | — | Fold5 A16 ✗ (`Permission denied`, SELinux) | tidak bisa dipakai; shell → shell (daemon baru → lama) bisa |
| `IWindowManager.setWindowingMode(int displayId, FREEFORM)` (reflection) | `privileged/hidden/TaskApi.makeFreeform` | hanya display virtual ID>0, bila task tetap bukan freeform sesudah transaksi | I2405 A17 ✓ | tanpa ini transaksi per-task diabaikan (jendela tetap fullscreen menutupi taskbar). Efek samping: task desktop ikut menjadi jendela kecil; `DesktopShell.keepTaskbarFree` mengembalikannya ke fullscreen. Merek lain: belum diuji. Gagal → dicatat di log `DeskpalTaskApi`, tidak crash. |

Kolom "Diuji di" diisi dari layar "Laporan kemampuan" app (baris *Hidden API*: `semua OK` atau daftar yang gagal).

## B. Log uji

### Audio iQOO diperbaiki (2026-11-03)
Pada APK26/27, RemoteSubmix membungkus ContextImpl shell dengan ShellContext sehingga opPackageName/AttributionSource menjadi UID2000/com.android.shell, bukan UID2000/android. Probe asli gagal AudioRecord; sesudah pembungkus initialized/recording sukses. Client nyata Audio laptop aktif, dan Han mengonfirmasi nada uji terdengar **laptop saja**. Ini bukti capture/routing dasar di iQOO API36; A/V sync/performa/YouTube panjang serta ROM/API lain belum diterima. Detail measurements/m9-ui-audio.md. Catatan M8 belum diuji di bagian lama adalah riwayat sebelum perbaikan ini.

### M9 — Resume, thermal, dan baterai (2026-11-03)
M9 tidak menambah hidden API. PowerManager.currentThermalStatus/isIgnoringBatteryOptimizations dan Surface.setFrameRate memakai API publik (minSdk30). OEM dapat mengabaikan hint frame-rate; bitrate encoder runtime dapat ditolak dan ditampilkan sebagai error. Pengaturan baterai dibuka lewat intent publik aplikasi/optimasi baterai dengan fallback pesan bila tidak ada handler. Panduan merek mencakup Samsung, Xiaomi/Redmi/Poco, Oppo/realme/OnePlus, vivo/iQOO; kecocokan nama menu belum diverifikasi pada setiap ROM.

Resume hanya build kedua sisi M9, TLS dan laptop dipercaya. Build0.9.0-m9 versionCode21 belum diuji pada iQOO/Fold5/Redmi; angka M3 lama tidak dipakai sebagai bukti performa M9. Matriks dan gap di docs/m9-test-matrix.md, bukti lokal di measurements/m9.md.

### M8 — REMOTE_SUBMIX (2026-11-03, belum diuji di HP)
`privileged/hidden/RemoteSubmix` memakai AudioRecord source8 (REMOTE_SUBMIX), shell package context, PCM16 stereo48k. Wrapper mendeteksi `AudioRecord.Builder.setContext(Context)`; jika tidak tersedia, mendeteksi constructor tersembunyi AudioAttributes/AudioFormat/buffer/session/Context dengan 0–2 argumen int tambahan (diisi0). Capture preset internal juga dibungkus di wrapper. Signature yang tidak didukung/permission ditolak menghasilkan pesan audio tidak tersedia, tanpa fallback mikrofon.

Timestamp memakai `AudioRecord.getTimestamp(TIMEBASE_MONOTONIC)` (API publik); fallback anchor monotonic + jumlah frame bila timestamp belum tersedia. AIDL21/22 dan daemon version20. Token Binder mengikat lifetime capture ke app; stop memakai token yang sama agar sesi lama tidak menghentikan capture baru. Semua capture/constructor ini **belum diverifikasi** pada iQOO/Fold5/Redmi atau API30–36; hanya build yang lulus. Windows lokal telah berhasil decode Opus dan render WASAPI hening (lihat measurements/m8.md).

### M7 — Clipboard shell (implementasi 2026-11-02, belum diuji di HP)
`privileged/hidden/ClipboardApi` membungkus `IClipboard.getPrimaryClip`/`setPrimaryClip` melalui reflection. Bentuk argumen yang dikenali: package + user (API 30), package + attribution + user, atau tambahan deviceId (default 0). Bentuk yang tidak dikenali menghasilkan error `unsupported on API …`; sinkronisasi dinonaktifkan dengan pesan di HP/Windows tanpa menutup desktop. Caller package shell, user mengikuti UID daemon. Tidak ada bypass saat HP terkunci. Sampel sementara fallback input berlabel `lelana-text` diabaikan.

API 30–36 dan iQOO/Fold5/Redmi **belum diverifikasi untuk wrapper ini**. Build dan uji JVM tidak membuktikan izin akses clipboard aktual di ROM. `IPrivilegedService` mendapat transaksi 19/20 dan versionCode 19 agar Starter mengganti daemon lama. MediaStore Downloads/IS_PENDING memakai API publik (minSdk 30), tanpa izin penyimpanan umum.

| Tanggal | HP | Android | Build (kita) | Skenario | Hasil | Catatan |
|---|---|---|---|---|---|---|
| 2026-12-23 | iQOO I2405 | 17 | 0.9.0-m9 versionCode32 | POS Hitachi pada desktop 1920×1080 di 160/200/240/288 dpi | 240 dipakai | 160: header sangat besar; 200–288 ringkas. Jendela freeform di atas taskbar sesudah layar virtual dijadikan freeform. |
| 2026-11-03 | iQOO I2401 | 16 API36 | APK22 0.9.0-m9 + Windows Release | Probe USB100 sesudah rotasi tetap | FPS singkat59,4; latency belum target | p50 97,7ms/p95 106,6ms/p99 108,3ms,0hilang. Pembanding APK21 58,8fps/p95 109,7ms. Thermal berbeda, bukan bukti speedup kausal atau performa Wi-Fi. |
| 2026-11-03 | iQOO I2401 | 16 API36, PD2408GF_EX_A_16.1.24.1.W20 | APK22 0.9.0-m9 + Windows Release | Portrait non-resizable, display/input landscape | Target debug lolos; aplikasi nyata menunggu Han | APK21 mereproduksi rotation3/1080×1920. APK22 otomatis lock0/fixed enabled: logical1920×1080, app608×1080 tegak, klik Windows meningkatkan penghitung. Display0 tetap lock0/fixed default. |
| 2026-11-03 | iQOO I2401 | 16 API36 | APK21 0.9.0-m9 + Windows Release | Starter, TLS USB, pairing ulang nama, reconnect, probe100, audio | Parsial; audio gagal | Starter shell UID2000/probe hiddenApiErrors0. Nama I2401 dikonfirmasi Han, trust disimpan dan reconnect tanpa pairing. USB58,8fps, p95 109,7ms (belum target). Audio Cannot create AudioRecord walau izin shell granted. Wi-Fi kemudian tersambung tetapi heartbeat loss, resume10detik belum lulus. |
| 2026-11-03 | iQOO I2401 (manufacturer vivo) | 16 API36, PD2408GF_EX_A_16.1.24.1.W20 | 0.9.0-m9 versionCode21 debug | Upgrade in-place dan preflight Starter/Link | Upgrade lolos; desktop tertunda | Install -r dari18 sukses, Host/Link TLS aktif, overlay allow. Starter belum dipasangkan, daemon belum aktif; Han diminta aktivasi. Wi-Fi TCP47800 gagal/discovery kosong; nama trust lama Redmi Pad2 belum diperbarui. Belum ada hasil resume/audio/clipboard/performa M9. |
| 2026-10-01 | Samsung Galaxy Z Fold5 (SM-F946B) | 16 (API 36), One UI 8.5 | 0.6.0-m6 debug | Wireless debugging setelah jaringan belum disetujui | Menunggu izin Han | Android membuka port TLS lalu mengembalikan `adb_wifi_enabled` ke 0 dan membuka `WifiDebuggingActivity`; entri mDNS lama menolak koneksi. Lelana Starter kini memberi pesan izin jaringan. Lelana Link TLS ke HP tetap berjalan melalui port produk. |
| 2026-10-01 | Samsung Galaxy Z Fold5 (SM-F946B) | 16 (API 36), One UI 8.5 | 0.6.0-m6 debug | POS Hitachi pada display virtual 1920×1080 | Parsial | 160 dpi membuat label/tombol bertumpuk saat task hampir memenuhi layar; uji override 288 dpi membuat tampilan mode jendela lebih teratur. Layar penuh dan aplikasi lain menunggu Han. |
| 2026-10-01 | Samsung Galaxy Z Fold5 (SM-F946B) | 16 (API 36), One UI 8.5 | APK debug 0.6.0-m6 dengan perbaikan Back | Back menutup app terakhir, lalu 3× Back di desktop | Lolos uji task; visual menunggu Han | `DesktopActivity` tetap aktif dan fokus pada display 1; tidak ada event finish desktop. APK dipasang via USB karena port Wireless debugging menolak koneksi. |
| 2026-09-30 | Redmi Pad 2 (25040RP0AG) | 16 (API 36), HyperOS 3.0 | 0.6.0-m6 terpasang; APK perbaikan belum terpasang | Back berulang sampai desktop | Gagal pada build lama; perbaikan menunggu uji | Log event menunjukkan `DesktopActivity` ikut selesai 106 ms setelah aplikasi terakhir. APK baru memakai `OnBackInvokedCallback`; pemasangan USB dibatalkan perangkat. |
| 2026-09-30 | Redmi Pad 2 (25040RP0AG) | 16 (API 36), HyperOS 3.0 | LELANA 0.6.0-m6 + client Windows | discovery, TLS/video, buka aplikasi Laksa di desktop virtual | Parsial | Task freeform terkonfirmasi. Pegangan geser HyperOS tidak tampil dan geseran caption tidak memindahkan task; `resizeTask` berhasil. 160 dpi membuat isi Laksa sangat kecil; 240 dpi menghasilkan layout app terpotong; 288 dpi lebih terbaca tetapi perlu scroll. Pengaturan fullscreen dapat menutup taskbar; `setWindowingMode(FREEFORM)` tidak mengubah mode Pengaturan, sementara minimize memulihkan desktop. Build Alt+tarik terpasang, menunggu uji manual Han. |
| 2026-09-26 | Samsung Galaxy Z Fold5 (SM-F946B) | 16 (API 36), One UI | scrcpy v4.1 (M0, USB) | layar virtual 1920×1080 + Chrome | OK | tidak ada launcher/navbar di layar virtual; DPI 160 memberi layout desktop; single-instance pindah display |
| 2026-09-27 | Samsung Galaxy Z Fold5 (SM-F946B) | 16 (API 36), One UI 8.5 | LELANA 0.3.0-m3 + lelana-client (Win11, AX201) | M3: stream Wi-Fi 5 GHz 1080p60, probe latency, 15 menit, mode layar redup | OK | p50 47,6 / p95 62,0 ms; 59,8 fps 15 menit tanpa putus; tombol power → layar menyala lagi < 1 s; detail `docs/measurements/m3.md` |
| 2026-09-27 | Samsung Galaxy Z Fold5 (SM-F946B) | 16 (API 36), One UI 8.5 | LELANA 0.2.0-m2 | M2: encoder app → Surface → layar virtual shell; rekam pola uji / Pengaturan (freeform) / Chrome | OK | `c2.qti.avc.encoder` High L4.2; createDisplay 10–28 ms; am start ±110 ms; **HP dikunci → app di layar virtual berhenti sampai layar menyala** (group 0); detail `docs/measurements/m2.md` |
| 2026-09-27 | Samsung Galaxy Z Fold5 (SM-F946B) | 16 (API 36), One UI | LELANA 0.1.1-m1 | M1: Shizuku (shell, API 13) + daemon privileged + laporan kemampuan | OK | uid 2000, ping 0,4–0,9 ms; semua hidden API OK; izin shell CAPTURE_VIDEO_OUTPUT/INJECT_EVENTS/MANAGE_ACTIVITY_TASKS/WRITE_SECURE_SETTINGS = ya; `Settings.Global` via ContentResolver dari proses shell → SecurityException, fallback `settings get` OK; `Process.getStartElapsedRealtime()` = 0 di app_process; naik versionCode → daemon diganti otomatis |
| 2026-09-27 | Samsung Galaxy Z Fold5 (SM-F946B) | 16 (API 36), One UI 8.5 | LELANA 0.35.0-m3.5 (versionCode 11) | M3.5: pairing kode 6 digit dari notifikasi, ADB-over-TLS ke localhost, daemon `app_process` (shell), Binder via provider, rebind, ganti daemon versi lama, `pm grant WRITE_SECURE_SETTINGS`, Wireless debugging dinyalakan app sendiri, rekaman 10 s lewat daemon baru | OK | pairing berhasil percobaan pertama; koneksi TLS pertama sesaat setelah pairing ditolak (`CERTIFICATE_UNKNOWN`), percobaan ulang berhasil; dialog pairing tertutup bila user pindah app → kode diketik lewat notifikasi (RemoteInput); start ADB harus menahan stream ±2 s agar proses tidak ikut mati; uji reboot belum |
| 2026-09-27 | Samsung Galaxy Z Fold5 (SM-F946B) | 16 (API 36), One UI 8.5 | LELANA 0.35.0-m3.5 (versionCode 11) | M3.5: reboot tanpa membuka app | OK | BOOT_COMPLETED → HostService FGS connectedDevice → Wireless debugging dinyalakan app → daemon hidup 4 s setelah boot; connect langsung dari receiver (tanpa FGS) gagal karena proses app dibekukan |

## Clipboard di Android 17 / API 37 (2026-12-23, I2405, varian vivo/iQOO)

Versi 30 gagal dengan `IClipboard.getPrimaryClip unsupported on API 37`. Tanda tangan di `framework.jar` HP, dengan
arti argumen dibaca dari bytecode `ClipboardManager` HP:

- `getPrimaryClip(opPackageName, appName, privacyStack, attributionTag, userId, deviceId, isUserOperation)`
- `setPrimaryClip(clip, opPackageName, attributionTag, userId, deviceId, isUserOperation)`

`ClipboardApi.vivoArguments` mengisi: paket `com.android.shell`, nama `Shell`, privacy stack dan attribution null,
device 0, `isUserOperation = false`. Bila ditolak, clipboard menampilkan pesan gagal (tidak crash).
Diuji di HP (versionCode 31): laptop → HP dan HP → laptop berhasil. Belum diuji di Android atau merek lain.

## Mode Mirror (R6, 2026-12-24) — kedua jalur diuji di iQOO I2405

| Item | Sumber | Syarat versi | Diuji di | Catatan |
|---|---|---|---|---|
| `DisplayManager.createVirtualDisplay(name, w, h, displayIdToMirror, Surface)` (system API, reflection) | `privileged/hidden/MirrorDisplay` | API 34+, izin `CAPTURE_VIDEO_OUTPUT` (shell) | iQOO I2405 A17/API37 ✓ | Gagal atau API <34 → aplikasi memakai MediaProjection (dialog persetujuan muncul). |
| Inject sentuhan/tombol ke display 0 (`injectInputEvent`) | `mirror/MirrorShellInput` | sama dengan baris M4 | iQOO I2405 A17/API37 ✓ | |
| `MediaProjection` + `createScreenCaptureIntent(MediaProjectionConfig.createConfigForDefaultDisplay())` | `mirror/MirrorConsentActivity` | config API 34+; API 30–33 dialog biasa | iQOO I2405 A17/API37 ✓ | Android 15 QPR1+ menghentikan capture saat HP dikunci → notifikasi "Lanjutkan". Di vivo ada layar tambahan "Perlindungan berbagi layar" yang dapat menyembunyikan aplikasi pribadi. |
| `AccessibilityService.dispatchGesture`, `ACTION_SET_TEXT`, `ACTION_IME_ENTER` | `mirror/MirrorControlService` | API 30+ | iQOO I2405 A17/API37 ✓ | APK yang dipasang di luar Play Store pada Android 13+ perlu "Izinkan setelan terbatas" sebelum layanan bisa diaktifkan. Di I2405 (dipasang lewat adb) tidak ditolak. `AccessibilityNodeInfo.refresh()` wajib sebelum membaca teks. Pasang ulang APK mematikan layanan. |
| `Presentation` pada virtual display milik sendiri, di Surface encoder | `mirror/MirrorCapture` | API 30+ | iQOO I2405 A17/API37 ✓ | Layar "Menunggu persetujuan". Surface dipakai bergantian dengan MediaProjection; bila gagal hanya dicatat di log. |
| `PowerManager.SCREEN_DIM_WAKE_LOCK` (usang) | `mirror/MirrorSession` | semua | — | Mencegah layar mati otomatis selama sesi Mirror. |
