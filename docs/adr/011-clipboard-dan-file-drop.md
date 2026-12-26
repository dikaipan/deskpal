# ADR-011 — Clipboard dan File Drop

## Context
Han meminta melanjutkan M7 pada 2026-11-02. Clipboard app Android dibatasi saat app tidak fokus; hak shell hanya dipakai untuk akses clipboard. File tidak boleh mengantre bersama input atau video. Dependensi dan port tetap mengikuti PLAN.

## Decision
- Tambah kemampuan opsional pada WELCOME setelah fps: u32 bit0 clipboard, bit1 file drop. Client lama mengabaikan tambahan; client baru tidak mengirim fitur M7 ke host lama.
- Clipboard teks maksimal 60.000 byte UTF-8. Aktif hanya setelah diizinkan dari Windows dan sakelar Android aktif (default mati). Hanya perubahan setelah aktivasi yang dikirim, bukan isi lama. Poll shell 500 ms, deduplikasi gema. Kegagalan API menonaktifkan sinkronisasi dengan pesan, bukan memutus desktop.
- Wrapper IClipboard mendeteksi bentuk argumen package/attribution/user/device saat runtime. API tidak dikenal memberi error eksplisit. AIDL 19/20, versionCode 19.
- File memakai socket TLS terpisah pada listener 47801 dengan ATTACH stream 2, session id dan fingerprint yang sama. Satu transfer aktif per sesi, potongan maksimal 64 KiB, batas file 2 GiB, laju kirim client maksimal sekitar 8 MiB/s. Tidak ada port atau dependensi baru.
- Satu file per socket, nama dasar tanpa separator, MediaStore Downloads dengan IS_PENDING. Ukuran harus persis sebelum publikasi; putus/gagal menghapus item pending. Progres di Windows dan Android; pengiriman berhenti saat desktop ditutup. Maksimal 16 file dalam antrean Windows.

## Consequences
M7 bekerja hanya jika kedua sisi mengiklankan dukungan. Clipboard saat HP terkunci tetap tidak didukung. TLS/plain debug mengikuti kebijakan yang sudah ada. Kompatibilitas shell dan kelancaran transfer 100 MB bersama video harus dibuktikan pada HP; build bukan bukti DoD. MediaStore mencegah penimpaan file pengguna dengan path buatan client. File parsial akibat proses aplikasi dibunuh OS ditangani melalui pembersihan item pending milik aplikasi saat startup berikutnya.
