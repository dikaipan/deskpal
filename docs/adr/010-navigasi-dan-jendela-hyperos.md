# ADR-010: Kendali jendela dan navigasi pada HyperOS

- **Status:** Implemented untuk uji M6; menunggu verifikasi Han
- **Tanggal:** 2026-09-30
- **Milestone:** M6 (kompatibilitas perangkat kedua)

## Context

Redmi Pad 2 (Android 16, HyperOS 3.0) menerima VirtualDisplay LELANA 1920×1080 dan membuka Laksa sebagai task freeform. Namun HyperOS tidak menampilkan pegangan geser yang bisa dipakai. API `resizeTask` berhasil memindahkan task. Task Pengaturan fullscreen tetap fullscreen meski `WindowContainerTransaction.setWindowingMode(FREEFORM)` berhasil dikirim; task itu menutupi DesktopActivity dan taskbar LELANA. Pada 160 dpi isi Laksa terlalu kecil. Uji sementara 288 dpi membuat isi terbaca, meski halaman panjang perlu digulir.

## Decision

1. Untuk model Redmi Pad 2 `25040RP0AG`, VirtualDisplay memakai 288 dpi. Perangkat lain tetap 160 dpi hingga hasil uji lain tersedia. Resolusi video tetap 1920×1080.
2. Alt kiri + tarik klik kiri pada isi task freeform memindahkan task melalui `resizeTask`. Batas gerak menjaga jendela tetap di atas taskbar. Ini memakai pesan `MOUSE` yang sudah ada, tanpa AIDL atau hak shell baru.
3. Client Windows native menampilkan rel tombol Kembali, Desktop, dan Start **di luar tepi kanan jendela video**; bila jendela digeser ke tepi kanan monitor, rel berpindah ke sisi kiri. Ikon bersumber dari geometri SVG sederhana dan digambar dengan GDI Win32. Tombol Kembali mengirim `KEYCODE_BACK`. Desktop dan Start mengirim `SHOW_DESKTOP` (pesan control 0x0042): host memfokuskan task DesktopActivity; Start kemudian membuka menu. Kontrol Windows tetap tersedia saat task Android fullscreen menutupi taskbar dalam video.

## Consequences

- Pengguna Redmi tidak bergantung pada dekorasi jendela HyperOS untuk memindahkan task atau kembali ke desktop. Tidak ada dependensi pihak ketiga baru.
- Aplikasi Android yang menolak freeform, seperti Pengaturan HyperOS pada uji ini, masih dapat menutupi taskbar dalam video; tombol client Windows memberi jalan kembali ke desktop. Tampilan aplikasi semacam itu belum menjadi jendela yang bisa diatur.
- DPI khusus model ini adalah kompatibilitas awal, bukan aturan umum Xiaomi. Tampilan Laksa dan tombol navigasi menunggu verifikasi manual Han; ukuran aplikasi lain perlu diuji.
- Perubahan input harus dicatat hasil ukurnya di `docs/measurements/m6-redmi.md` setelah uji gerak selesai.
