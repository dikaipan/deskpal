# ADR-009: Keamanan Lelana Link — TLS, pairing, discovery (M6)

- **Status:** Accepted untuk M6 (menunggu verifikasi Han)
- **Tanggal:** 2026-09-28
- **Milestone:** M6
- **Disetujui oleh:** — (mengikuti PLAN §5.5/§5.6; satu penguatan pada rumus kode pairing, lihat Decision 3)

## Context
PLAN §5.5/§5.6/M6: laptop menemukan HP sendiri (DNS-SD), pairing dengan kode 6 digit (numeric comparison), koneksi berikutnya mTLS dengan fingerprint yang di-pin, daftar trusted device + revoke di HP, jalur tanpa TLS hilang dari build release. Tanpa dependensi baru (ADR-002, Han tidak mau bergantung produk lain).

## Decision
1. **Identitas.**
   - HP: kunci EC P-256 di **Android Keystore** (alias `lelana_link_identity`, tidak bisa diekspor). Sertifikat self-signed dibuat oleh Keystore sendiri. TLS server = `SSLContext` bawaan Android (Conscrypt) + `X509ExtendedKeyManager` kecil yang mengembalikan kunci Keystore.
   - Client Windows: kunci ECDSA P-256 di **CNG Microsoft Software Key Storage Provider** (per user; bahan kunci dilindungi DPAPI oleh Windows, tidak bisa diekspor), sertifikat self-signed dari `CertCreateSelfSignCertificate`, DER disimpan di `%LOCALAPPDATA%\LELANA\client.cer`.
   - Fingerprint = SHA-256 dari DER sertifikat.
2. **TLS.** TLS 1.3 saja, mutual (HP `setNeedClientAuth(true)`). Kedua sisi **tidak** memakai rantai CA: TrustManager/validasi manual menerima sertifikat apa pun saat handshake, lalu keputusan dibuat di lapisan aplikasi berdasarkan fingerprint (trusted → sesi; tidak dikenal → pairing; client: fingerprint HP harus sama dengan yang di-pin). Windows: **Schannel** (`SCH_CREDENTIALS`, `SCH_CRED_MANUAL_CRED_VALIDATION`). Ketiga soket (control, video; audio M8) memakai TLS; soket video harus membawa sertifikat client yang sama dengan soket control sesinya.
3. **Pairing (numeric comparison dengan komitmen).** PLAN menulis kode = `SHA-256(cert_hp || cert_client)`. Rumus itu saja bisa dibobol penyerang di tengah (MITM): ia cukup mencoba ±1 juta sertifikat buatannya sampai kode di kedua sisi sama. Jadi ditambah komitmen nonce (pola Bluetooth SSP):
   1. HP → `PAIR_COMMIT {SHA-256("LLNK-commit" || fp_hp || fp_client || Nh)}`
   2. Client → `PAIR_NONCE {Nc}` (32 byte acak)
   3. HP → `PAIR_REVEAL {Nh}`; client memeriksa komitmen.
   4. Kode = `u32(SHA-256("LLNK-code" || fp_hp || fp_client || Nh || Nc)[0..4]) mod 1 000 000`, ditampilkan di kedua sisi.
   Karena HP terikat ke `Nh` sebelum melihat `Nc`, penyerang hanya punya peluang 1 : 1 000 000 per percobaan. Fingerprint yang dipakai adalah yang dilihat masing-masing sisi di handshake TLS, jadi MITM membuat kode berbeda.
   - HP: layar pairing (kode + nama laptop) dengan **Percayai / Izinkan sekali / Tolak**, batas waktu 60 detik.
   - Laptop: jendela konfirmasi "Apakah HP menampilkan kode ini?" **Ya / Tidak**. Keduanya harus setuju.
   - *Percayai*: fingerprint disimpan di kedua sisi. *Izinkan sekali*: sesi jalan, tidak disimpan di HP (laptop juga tidak menyimpan).
4. **Trust store.** HP: `SharedPreferences` privat app (fingerprint + nama + waktu; bukan rahasia, hanya bisa ditulis app). Layar "Laptop tepercaya" + tombol Cabut; mencabut juga memutus sesi yang sedang berjalan dari laptop itu. Laptop: `%LOCALAPPDATA%\LELANA\trusted.dat`, dilindungi DPAPI (`CryptProtectData`, per user) supaya tidak bisa diubah/dibaca user lain.
5. **Discovery.** HP: `NsdManager` mengiklankan `_lelana._tcp` port 47800, TXT `id` (8 hex awal fingerprint), `name`, `proto`, `fp` (16 hex awal fingerprint). Laptop: `DnsServiceBrowse` + `DnsServiceResolve` (windns, Windows 10 1903+). Fallback `--host <ip>`; HP tetap menampilkan IP.
   - Laptop memilih HP tepercaya yang terlihat; bila tidak ada, HP pertama yang ditemukan (pairing). `--host` melewati discovery. TXT `fp` hanya untuk memilih; keamanan tetap dari fingerprint penuh di TLS.
6. **Server selalu hidup bersama `HostService`** (yang sudah menyala setelah boot, M3.5), jadi laptop bisa menemukan HP tanpa membuka app. Bisa dimatikan dari app.
7. **Jalur tanpa TLS.** HP: hanya `BuildConfig.DEBUG` + `--insecure-dev` (port sama; server TLS dimatikan saat mode ini). Client: hanya bila `LELANA_DEV_BUILD` dan konfigurasi bukan `Release`.
8. Protokol naik ke **versi 1** (`protocol/PROTOCOL.md`). HP menolak versi 0 lewat TLS.

## Consequences
- Tidak ada dependensi baru. Kode kriptografi hanya memanggil API platform (Keystore/Conscrypt, CNG/Schannel/DPAPI); tidak ada primitif kripto yang ditulis sendiri selain rumus kode di atas.
- Enkripsi menambah kerja CPU di jalur video: diukur di `docs/measurements/m6.md`.
- Menghapus data app di HP atau menghapus `%LOCALAPPDATA%\LELANA` = identitas baru; pairing ulang.
- Mengganti HP/laptop: laptop yang HP-nya dicabut mendapat `PAIRING_REQUIRED` (bukan akses).
- Belum: rotasi kunci, resume sesi setelah putus (M9), UI daftar HP di laptop (Phase 2).
