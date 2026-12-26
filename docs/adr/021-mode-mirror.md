# ADR-021: Mode Mirror / Bantuan (R6)

- Status: Diterapkan di kode, menunggu verifikasi perangkat
- Tanggal: 2026-12-23
- Terkait: MERGE-PLAN §2, §5 R6; ADR-004, ADR-007, ADR-018

## Context
Fitur AirDesk lama (menampilkan dan mengendalikan layar fisik HP) dipindahkan ke host Android tanpa WebRTC, lewat AirDesk Link. Sebagian HP tidak memakai AirDesk Starter.

## Decision
- Mode (Workspace atau Mirror) dipilih di HP dan berlaku untuk sesi berikutnya. Protokol tidak berubah: `WELCOME` sudah membawa ukuran video, dan capability diisi sesuai yang bisa dilayani.
- Ukuran video ditetapkan saat sesi dibuat (bentuk layar HP, sisi panjang maks. 1920). Rotasi ditampilkan Android dengan bilah hitam; HP menghitung balik koordinat.
- Dengan Starter (Android 14+): proses shell membuat display cermin display 0 (`DisplayOptions.MIRROR` pada `createDisplay` yang sudah ada), input di-inject ke display 0 sebagai sentuhan.
- Tanpa Starter, atau cermin Starter gagal, atau saklar "Pakai Starter" mati: MediaProjection dengan dialog persetujuan Android setiap sesi; kontrol lewat AccessibilityService milik aplikasi. Saat Android menghentikan capture (mis. HP dikunci), sesi laptop tetap tersambung dan HP menawarkan "Lanjutkan".
- Input ditolak selama capture tidak aktif, sehingga laptop tidak bisa menyetujui dialognya sendiri.

## Consequences
- Izin baru: `FOREGROUND_SERVICE_MEDIA_PROJECTION` dan layanan Aksesibilitas (`BIND_ACCESSIBILITY_SERVICE`, diaktifkan pengguna di Pengaturan).
- Tanpa Starter: tidak ada audio dan clipboard; drag baru dijalankan saat tombol mouse dilepas; kolom kata sandi tidak bisa diisi dari laptop.
- Pesan "menunggu persetujuan" digambar di HP ke dalam video, karena protokol tidak punya pesan status untuk itu.
- `FileTransfers.kt` AirDesk (arah HP → PC, tahan rotasi) tidak diambil: `FileInbox` hanya menerima file dan tidak punya pemilih file yang hilang saat rotasi.
