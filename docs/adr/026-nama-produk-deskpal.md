# ADR-026 — Nama produk menjadi Deskpal

Status: Accepted (Han, 2026-12-26). Menggantikan nama pada ADR-019.

## Keputusan

Nama produk menjadi **Deskpal** (fitur koneksi: **Deskpal Link**), karena nama AirDesk sudah dipakai software lain.

## Yang berubah

Nama yang terlihat dan nama internal, seperti cakupan ADR-019: `applicationId`/package `com.laksa.deskpal`, folder `%LOCALAPPDATA%\Deskpal`, kunci CNG, entropy DPAPI, subject sertifikat, nama binari, mDNS `_deskpal._tcp`, awalan kode relay (`deskpal-hp/`, `deskpal-laptop/`), dan ekstensi undangan `.deskpal`.

Akibatnya: hapus aplikasi lama di HP dan laptop, pasang yang baru, pairing sekali. Relay yang sudah terpasang perlu dipasang ulang dan kode/undangannya dibuat ulang. Tidak ada migrasi data.

Tidak diubah: folder proyek, ADR/pengukuran/catatan lama, dan isi `dist/` serta `rust/out/` (hasil build lama). Cadangan sebelum ganti nama: `D:\Proyek-E\lelana-backup-20261226`.

Nama hanya disaring lewat pencarian web; Play Store, domain, dan merek dagang belum diperiksa.
