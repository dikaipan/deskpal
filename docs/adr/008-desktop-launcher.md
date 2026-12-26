# ADR-008: Desktop launcher & pengelolaan jendela (M5)

- **Status:** Accepted untuk M5 (menunggu verifikasi Han)
- **Tanggal:** 2026-09-27
- **Milestone:** M5
- **Disetujui oleh:** — (tidak mengubah PLAN §1)

## Context
PLAN §5.8: taskbar, Start menu, wallpaper di layar virtual; launcher = Activity biasa kita, bukan home app HP. M5: list/fokus/minimize/tutup jendela, sinkron taskbar, cascade, app non-resizable.

Temuan di Fold5 (One UI 8.5):
- `am start --display N --windowingMode 5` menghasilkan jendela pop-up Samsung (handle di atas, bisa digeser dengan mouse).
- One UI menjaga jendela freeform **di atas** task fullscreen, walau task fullscreen diklik.
- Tidak ada launcher/taskbar bawaan di layar virtual.

## Options
Lapisan desktop:
1. Semua (wallpaper, taskbar, Start) dalam satu Activity fullscreen. Masalah: jendela app menutupi taskbar & Start menu.
2. Wallpaper = Activity fullscreen di bawah; taskbar & Start menu = **overlay window** (`TYPE_APPLICATION_OVERLAY`) di layar virtual, selalu di atas jendela app.
3. Menjadi home app (`CATEGORY_HOME`/`SECONDARY_HOME`). Mengubah perilaku HP (pemilihan launcher), ditolak.

Minimize:
1. `WindowContainerTransaction.setHidden(token, true)` lewat `IWindowOrganizerController` (hidden, butuh `MANAGE_ACTIVITY_TASKS` — dimiliki shell).
2. Geser jendela ke luar layar. Cadangan bila 1 tidak ada.

Sinkron taskbar:
1. `ITaskStackListener` (event). Butuh mengimplementasikan Stub AIDL hidden di proses app; tanpa kelas hidden saat compile, tidak praktis.
2. Polling `listTasks` tiap 700 ms (PLAN mengizinkan sebagai fallback).

## Decision
- Lapisan desktop opsi 2. Izin overlay (`SYSTEM_ALERT_WINDOW`) diberikan proses privileged dengan `appops set` hanya untuk paket pemanggil (AIDL `allowOverlay` = 15).
- Task API lewat `IActivityTaskManager` (reflection): `getTasks(..., displayId)`, `setFocusedTask`, `removeTask`, `resizeTask`. AIDL 10–14.
- Minimize opsi 1 (jalan di Fold5). Task yang di-minimize tetap tampil di taskbar (redup); klik = tampil + fokus.
- Sinkron opsi 2 (polling 700 ms, di thread latar). Event-driven dievaluasi lagi bila polling terasa lambat.
- Klik ikon taskbar: jendela teratas → minimize; lainnya → fokus. **Klik kanan → tutup** (PLAN §5.8).
- Tombol Win ditekan sendiri → buka/tutup Start menu (dideteksi di `LinkInput`).
- Cascade: jendela baru 60%×68% layar, mulai (6%, 5%), bergeser 4% tinggi layar per jendela, berulang tiap 5.
- App non-resizable / orientasi terkunci: tetap diluncurkan freeform; kalau `resizeTask` ditolak, app memakai ukuran dari sistem (dicatat di log). Perilaku detail per app diverifikasi Han.
- Sesi: tanpa `--launch` client hanya melihat desktop. Dengan `--launch`, app dibuka sebagai jendela di atas desktop. Probe latency (`--probe`) tetap memakai pola uji fullscreen.

## Consequences
- LELANA memegang izin tampil di atas app lain (diberikan saat sesi). Overlay hanya dibuat di layar virtual.
- Maximize jendela dapat menutupi area di bawah taskbar (taskbar tetap di atas, tapi bagian bawah app tertutup). Inset layar dievaluasi nanti.
- Resize dengan mouse bergantung pada dekorasi jendela pop-up Samsung; ROM lain berbeda (uji HP ke-2).

## Update 2026-09-27: snap & split screen
- **One UI mengubah jendela freeform yang menempel tepi layar menjadi split screen Samsung dan memindahkannya ke layar HP** (diuji: `resizeTask` ke 0,0,960,1028 → task pindah ke display HP, `mode=multi-window stage=side`). Dengan jarak 4 px dari tepi, jendela tetap freeform di layar virtual. Snap LELANA (Win+←/→/↑, menu klik kanan) memakai jarak 4 px.
- Menyeret jendela ke tepi layar dengan handle Samsung, atau memilih split dari menu handle, tetap memicu split Samsung ke HP. Belum bisa dicegah; ditulis di petunjuk Han.
- Klik area Wi-Fi/baterai/jam membuka panel cepat: jam & tanggal, jaringan, baterai, volume media HP, tombol pengaturan Wi-Fi/Baterai/Pengaturan (dibuka sebagai jendela). Wi-Fi sengaja tidak bisa dimatikan dari panel (sesi bisa lewat Wi-Fi).
- 5+ jendela: strip bergeser 3 kolom (jendela di luar layar di-minimize; One UI tidak mengizinkan jendela freeform seluruhnya di luar layar — dipaksa tetap ±48 px terlihat).
- Taskbar harus selalu bisa dipakai (Han): task fullscreen di layar virtual diubah ke freeform maksimal lewat `WindowContainerTransaction.setWindowingMode/setBounds` (AIDL `makeFreeform` = 16); jendela freeform yang menutupi taskbar dua polling berturut-turut digeser naik.
