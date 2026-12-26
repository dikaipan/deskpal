# ADR-019 — Nama produk menjadi AirDesk

Status: Accepted (Han, 2026-12-22).

## Keputusan

Nama yang terlihat pengguna menjadi **AirDesk** (fitur koneksi: **AirDesk Link**), menggantikan LELANA.

## Yang berubah

Resource `product_name`/`link_name` Android, konstanta `kProductName`/`kLinkName` (C++) dan `PRODUCT_NAME` (Rust), serta teks UI yang menulis nama langsung. Installer memakai nama baru untuk shortcut dan folder `Programs\AirDesk`.

## Tambahan (Han, 2026-12-22: "ganti semuanya")

Nama internal ikut diganti: `applicationId`/package `com.laksa.airdesk`, folder `%LOCALAPPDATA%\AirDesk`, kunci CNG, entropy DPAPI, subject sertifikat, namespace, nama binari (`airdesk-client`, `airdesk-client-rs`, `airdesk-relay`, `airdesk-setup`), dan layanan mDNS `_airdesk._tcp` (`protocol/PROTOCOL.md` ikut diubah; format pesan, port, magic, dan string komitmen/kode pairing tidak berubah).

Akibatnya: HP menganggap aplikasi baru (hapus aplikasi lama, pasang, aktifkan Starter) dan perlu pairing sekali. Tidak ada migrasi: data lama di `%LOCALAPPDATA%\LELANA` dibiarkan.

Tidak diubah: folder proyek `D:\Proyek-E\lelana` (nama `AirDesk` sudah dipakai proyek beku), `D:\lelana-ref`, ADR/pengukuran/log lama. Cadangan sebelum ganti nama: `D:\Proyek-E\lelana-backup-20261222`.

Nama belum melalui pemeriksaan merek dagang.
