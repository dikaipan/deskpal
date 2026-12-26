# ADR-022: Relay internet (R7)

- **Status:** Accepted; belum diverifikasi di HP sungguhan
- **Tanggal:** 2026-12-26
- **Milestone:** R7
- **Disetujui oleh:** Han meminta relay dibangun (2026-12-26). Rincian di bawah dipilih Claude dan belum ditinjau Han.

## Context
Han meminta mode Mirror bisa dipakai dari jaringan lain. ADR-018 sudah menetapkan relay Rust berupa rendezvous + pipa byte buta. R6 belum diverifikasi Han saat pekerjaan ini dimulai; Han memilih tetap membangun relay.

## Options
Pendaftaran perangkat:
1. Kode pairing lewat internet (seperti AirDesk lama): nyaman, tetapi ada endpoint pendaftaran terbuka yang harus dilindungi.
2. Pendaftaran hanya oleh pemilik server (`enroll`): tidak ada endpoint pendaftaran; kunci harus dipindahkan ke HP dan laptop.

Kripto TLS:
1. `aws-lc-rs` (bawaan rustls, ada pertukaran kunci pasca-kuantum): build butuh CMake dan/atau NASM.
2. `ring`: cukup kompiler C, tetapi ditandai usang oleh rustls 0.23.48+.

## Decision
- Pendaftaran opsi 2. Dua kunci terpisah (HP dan laptop); server menyimpan hash SHA-256 saja.
- `ring`, fitur rustls minimal (`ring`, `std`), TLS 1.3 saja. Lapis dalam tetap TLS end-to-end.
- HP dan client mem-pin sertifikat relay lewat kode sambungan, tanpa CA. Ini membuat domain (D6) tidak wajib; VPS tetap perlu.
- Kredensial dipindahkan dengan dua kode yang ditempel. Alternatif yang ditunda: HP mengirim kode laptop sendiri lewat sesi LAN (butuh pesan protokol baru).
- HP dan client memakai jembatan loopback, sehingga AirDesk Link tidak berubah. Tidak ada dependensi baru di HP maupun client.
- Framing di `link-proto::relay` supaya client Windows memakai definisi yang sama. Spesifikasi: `protocol/RELAY.md`.
- Fitur tokio: `rt-multi-thread`, `macros`, `net`, `io-util`, `time`, `sync`.
- Turunan `tokio`/`rustls`/`tokio-rustls` (termasuk `ring`) ikut disetujui bersama induknya dan dicatat di NOTICE.

## Consequences
- Relay tidak bisa membaca isi, tetapi tahu alamat IP, waktu, dan jumlah data.
- Batas kegagalan per alamat bisa ikut memblokir pengguna lain di balik NAT operator yang sama.
- Batas koneksi total masih bisa dihabiskan dari banyak alamat (DoS); belum ada perlindungan di luar batas bawaan.
- `ring` perlu ditinjau ulang bila rustls menghapusnya.
- Sertifikat baru butuh server dijalankan ulang dan kode baru di HP dan laptop.
- Kode laptop disimpan apa adanya di profil pengguna Windows, kode HP di preferensi privat aplikasi. Kode saja tidak cukup untuk membuka sesi: TLS ke HP tetap butuh laptop yang dipercaya.
- HP yang tidur lama (Doze) mungkin terlambat menjawab; belum diuji.
- Belum dibangun untuk Linux, belum dipasang di server, belum ada domain/VPS (D6).
