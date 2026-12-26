# ADR-014 — Distribusi Windows per pengguna

## Context
PLAN §5.7 mewajibkan installer exe di M9. Han meminta distribusi Windows dan peluncuran tanpa terminal. UI Windows lengkap tetap Phase 2; signing key belum diputuskan. Tidak boleh menambah dependensi pihak ketiga tanpa persetujuan.

## Decision
- Installer C++20/Win32 milik sendiri, memakai resource RCDATA untuk menyertakan client Release dan NOTICE. Tidak menyertakan ADB, SDK, DLL pihak ketiga, atau artefak debug.
- Pasang di `%LOCALAPPDATA%\Programs\LELANA`, shortcut Start Menu pengguna, dan registrasi uninstall HKCU. Tanpa elevasi/admin, autostart, atau perubahan firewall. Nama tampilan installer berasal dari konstanta produk client.
- Build Release selalu mematikan LELANA_DEV_BUILD. MSVC runtime ditautkan statis, termasuk target uji, sehingga tidak memerlukan unduhan redistributable.
- Uninstall menggunakan PowerShell bawaan Windows: konfirmasi, hapus hanya file aplikasi yang dikenal dan shortcut; jangan menghapus data identitas/trust di direktori terpisah. Jika client sedang berjalan, gagal dengan petunjuk menutupnya. Tidak ada penghentian paksa proses atau penghapusan rekursif.
- `package.ps1` membangun Release, menjalankan CTest, memeriksa ekstraksi resource dan hash, parse uninstall, serta penolakan jalur insecure. Menghasilkan kandidat unsigned dan SHA256SUMS untuk uji lokal. Tidak membuat/memilih signing key dan tidak memublikasikan artefak.

## Consequences
Kandidat unsigned belum siap rilis publik. Code signing tetap keputusan Han. Kebijakan organisasi yang memblokir PowerShell dapat menghalangi uninstall. Installer melakukan staging sebelum mengganti executable; kegagalan setelah executable diganti memerlukan menjalankan setup ulang, bukan rollback otomatis. Ekstraksi otomatis tidak membuktikan UI install/uninstall; penerimaan manual Windows dan laptop kedua tetap diperlukan. Client masih memiliki console log Phase 1 walau dibuka dari shortcut; UI pemilihan perangkat lengkap ditunda ke Phase 2. Tidak ada perubahan video/input dalam tahap ini, tetapi runtime Release tetap membutuhkan pengukuran perangkat sebelum klaim performa.
