# MERGE-PLAN — Penggabungan AirDesk ke LELANA + migrasi Rust

- **Status:** DISETUJUI Han 2026-12-21. Semua keputusan D1–D7 di §7 mengikuti kolom "Usulan".
- **Tanggal:** 2026-12-21
- **ADR terkait:** [ADR-018](adr/018-gabung-airdesk-dan-rust.md) (Accepted)
- **Urutan (D3):** M9 ditutup setelah uji minimal (resume Wi-Fi 10 detik + baseline latency/FPS client C++); sisa M9 pindah ke R4/R5. R0–R1 tidak menyentuh jalur video/input, jadi boleh dikerjakan sementara Han menjalankan uji M9 minimal. R3 baru boleh ditutup setelah baseline M9 ada.

---

## 1. Ringkasan

Dua proyek milik Han punya inti yang sama: streaming layar Android ke PC, kontrol input, pairing, dan transfer file.

| | AirDesk (`D:\Proyek-E\AirDesk`) | LELANA (repo ini) |
|---|---|---|
| Fokus | Remote/bantuan jarak jauh lewat internet | Desktop Android (ala DeX) di laptop lewat LAN |
| Android | Kotlin ±870 baris; MediaProjection + AccessibilityService; WebRTC | Kotlin/Compose besar; Lelana Starter (shell), VirtualDisplay, H.264, Opus |
| Sisi PC | Dashboard web vanilla JS + relay Node.js (±300 baris) | Client native C++20 ±5.500 baris (D3D11, MF, Schannel, WASAPI) |
| Kematangan | Prototipe tahap 1, belum diuji lewat internet | M9: sebagian besar fitur sudah diuji di iQOO I2401 |

**Usulan:** satu produk dan satu repo dengan **LELANA sebagai basis**. AirDesk diarsipkan setelah fiturnya dipindahkan.
- **Rust** untuk semua yang berjalan di luar HP: client Windows, relay internet, dan crate protokol/keamanan bersama.
- **Kotlin tetap untuk Android.** MediaProjection, AccessibilityService, MediaCodec, Compose, dan hidden API hanya tersedia dari JVM. Rust di Android (JNI) **tidak** termasuk rencana ini (lihat §6).
- **Protokol Lelana Link tidak berubah.** `protocol/PROTOCOL.md` tetap menjadi sumber kebenaran. Client Rust harus bit-identik dengan client C++.

## 2. Bentuk produk setelah digabung

Satu APK `com.laksa.lelana` dengan dua mode:

1. **Workspace** (fitur LELANA sekarang): layar virtual 1920×1080, desktop launcher, jendela freeform. Membutuhkan Lelana Starter.
2. **Mirror / Bantuan** (dari AirDesk): menampilkan dan mengendalikan layar fisik HP.
   - Dengan Starter: capture display 0 dan input injection lewat modul `privileged`.
   - Tanpa Starter (HP orang lain yang dibantu): MediaProjection + AccessibilityService, seperti AirDesk. Android tetap meminta persetujuan capture setiap sesi baru. **Jangan dijanjikan bisa dilewati** (sudah terbukti di Android 16: projection berakhir saat HP dikunci).

Dua jalur koneksi:

1. **LAN langsung**: Lelana Link TLS 1.3 mutual, port 47800–47802 (sekarang).
2. **Internet lewat relay**: HP dan client sama-sama membuka koneksi keluar ke relay. Relay hanya menyambungkan dua aliran byte (rendezvous + pipa buta). TLS mutual Lelana Link tetap **end-to-end** di dalam pipa, sehingga relay tidak bisa membaca layar, input, atau file. Pairing dan trust store tidak berubah.

## 3. Struktur repo target

```
lelana/
├─ android-host/            Kotlin (tetap)
│  ├─ app/                  + mode Mirror, klien relay keluar
│  ├─ privileged/           + capture display 0 (mode Mirror dengan Starter)
│  └─ aidl/
├─ rust/                    BARU — cargo workspace
│  ├─ Cargo.toml
│  └─ crates/
│     ├─ link-proto/        framing & pesan Lelana Link (pengganti Protocol.h)
│     ├─ link-security/     identitas client, trust store, komitmen pairing
│     ├─ client-win/        aplikasi Windows (pengganti windows-client/)
│     └─ relay/             server relay internet (pengganti AirDesk/server)
├─ protocol/PROTOCOL.md     + bagian Relay
├─ windows-client/          C++ — DIBEKUKAN, dihapus setelah R5 lolos
├─ deploy/                  Docker/Caddy untuk relay (dari AirDesk/deploy)
└─ docs/
```

## 4. Apa yang diambil dari AirDesk

AirDesk adalah kode milik Han sendiri, jadi tidak melanggar ADR-002. Kode tetap ditinjau ulang, bukan disalin mentah.

| Dari AirDesk | Ke mana | Catatan |
|---|---|---|
| `CaptureService.kt`, alur persetujuan MediaProjection, notifikasi "Lanjutkan berbagi layar" | `android-host/app` mode Mirror | Video diganti H.264 MediaCodec lewat port video Lelana Link, bukan WebRTC |
| `ControlService.kt` (AccessibilityService: tap, swipe, Home/Back/Recents) | `android-host/app` mode Mirror tanpa Starter | Hanya dipakai bila `privileged` tidak tersedia |
| `FileTransfers.kt` (SAF, pendingID tahan rotasi) | Dibandingkan dengan `link/FileInbox.kt` | Ambil perbaikan rotasi bila lebih baik |
| `server/relay.js` + `test/relay.test.js` (12 skenario) | `rust/crates/relay` | Skenario tes dipindahkan sebagai tes Rust |
| Temuan audit 2026-11-01 (`timingSafeEqual`, race kuota file, ownership kontrol) | Checklist R7 | Jangan diulang di relay Rust |
| `deploy/` (Docker + Caddy HTTPS) | `deploy/` | Belum pernah dibangun; domain/VPS belum ada |
| Dashboard web `web/` | **Tergantung D2** | Usulan: tidak dibawa |

## 5. Tahapan (milestone R)

Aturan PLAN.md tetap berlaku: satu milestone per waktu, verifikasi manual Han sebelum ditutup, dan angka ukur di `docs/measurements/` untuk setiap perubahan jalur video/input. Pengecualian: R6 (Kotlin) boleh berjalan paralel dengan R2–R5 (Rust) karena berkas dan prosesnya terpisah (D7, disetujui).

### R0 — Persiapan
- ADR-018 diterima. NOTICE diperbarui dengan crate yang disetujui (D4).
- Toolchain: `rustup target add x86_64-pc-windows-msvc`. Saat ini hanya `x86_64-pc-windows-gnu` yang terpasang (rustc 1.100.0); MSVC dibutuhkan agar sejalan dengan Build Tools yang sudah dipakai C++.
- Cargo workspace kosong + `rust/build.ps1` (build, test, clippy).
- AirDesk dibekukan: tidak ada fitur baru, hanya dibaca sebagai referensi.
- **DoD:** `rust/build.ps1` lulus di PowerShell. Client C++ masih bisa dibangun.

### R1 — Crate protokol dan keamanan
- `link-proto`: semua tipe pesan control (HELLO…GOODBYE, clipboard, file, resume), framing video/audio, little-endian, batas payload 65536.
- `link-security`: membaca **format identitas dan trust store milik client C++** apa adanya, agar pairing lama tidak hilang.
- Tes fixture: byte pesan dibuat dari implementasi C++ (`Protocol.h`) dan Kotlin (`LinkProtocol.kt`), lalu dicocokkan dengan hasil Rust.
- **DoD:** semua fixture cocok bit per bit. `PROTOCOL.md` tidak berubah.

### R2 — Client Rust tanpa tampilan
- TCP + TLS 1.3 mutual, HELLO/WELCOME, pairing, PING/PONG, ATTACH video, menulis stream H.264 ke berkas.
- **DoD (Han):** sesi ke iQOO lewat forward USB memakai trust yang dibuat client C++, **tanpa** pairing ulang. Stream yang tersimpan bisa diputar.

### R3 — Video dan input
- Decode H.264 Media Foundation, render D3D11, `InputForwarder`/`KeyMap`, latency probe.
- **DoD:** p95 latency USB **tidak lebih buruk** dari baseline C++ (106,6 ms, APK22) dan FPS setara, diukur dengan `tools/latency-probe` di HP yang sama. Hasil di `docs/measurements/r3.md`.

### R4 — Fitur sesi lainnya
- Audio (Opus MF + WASAPI), clipboard, file, resume + heartbeat, discovery DNS-SD.
- Padanan tes CTest: TrustStore, FileTransfer, ResumeClient (mock loopback), AudioProbe.
- **DoD:** semua tes lulus. Han mengulang verifikasi audio "Laptop saja", clipboard, dan file di HP nyata.

### R5 — UI dan distribusi
- Pemilih perangkat (setara ADR-016), installer per-pengguna (setara ADR-014).
- Upgrade dari versi C++ mempertahankan pairing.
- **DoD (Han):** pasang, upgrade dari 0.9.0-m9, dan uninstall di laptop utama + laptop kedua. Setelah itu ADR baru menghapus `windows-client/`.

### R6 — Mode Mirror di Android (Kotlin, bisa paralel)
- Pindahkan alur AirDesk ke `android-host` (lihat §4). Pemilihan mode di UI HP. Capture display 0 lewat `privileged` bila Starter aktif.
- **DoD (Han):** mirror + kontrol pada iQOO dengan dan tanpa Starter. Persetujuan Android muncul di setiap sesi tanpa Starter. Kunci HP lalu buka kembali → alur "Lanjutkan" berfungsi.

### R7 — Relay internet (Rust)
- Rendezvous berdasarkan ID perangkat + token pendaftaran, lalu pipa byte buta. TLS untuk koneksi ke relay itu sendiri (lapisan luar).
- HP mempertahankan koneksi keluar ke relay saat mode internet diaktifkan pemiliknya.
- Cabut akses, batas sesi, dan batas laju sesuai temuan audit AirDesk.
- **DoD (Han):** sesi dari jaringan berbeda (misalnya hotspot HP lain). Bukti bahwa relay tidak bisa membaca isi: tangkapan lalu lintas di relay hanya berisi TLS. Pencabutan akses memutus sesi.
- Butuh domain + VPS (D6). Tidak ada akun/layanan dibuat tanpa persetujuan Han.

### R8 — Dashboard web (hanya bila D2 = pertahankan)
- Gateway WebRTC di relay atau di HP. Desain dibuat ulang lewat ADR tersendiri.

## 6. Di luar rencana ini
- **Rust di Android lewat JNI.** Implementasi Kotlin sudah diuji di perangkat. Memindahkannya hanya menambah risiko. Kesamaan perilaku dijaga dengan fixture tes bersama (R1), bukan dengan berbagi kode.
- Mengganti nama produk. "LELANA" tetap codename sampai trademark clearance.
- macOS/Linux client. Rust memudahkan, tetapi bukan target sekarang.

## 7. Keputusan Han (2026-12-21: semua sesuai kolom "Usulan")

| # | Pertanyaan | Usulan |
|---|---|---|
| D1 | Setuju client Windows dan relay ditulis dalam Rust? Ini mengubah PLAN §1 dan ADR-002. | Ya |
| D2 | Dashboard web AirDesk dipertahankan? Browser tidak bisa memakai Lelana Link, jadi perlu gateway WebRTC terpisah. | **Tidak** untuk sekarang. Sesuai aturan "tidak ada web client". Bisa ditambahkan nanti di R8. |
| D3 | M9 diselesaikan dulu atau dibekukan? | Selesaikan **minimal** uji resume Wi-Fi 10 detik dan pengukuran latency/FPS, sebagai baseline pembanding client Rust. Sisanya dipindah ke R4/R5. |
| D4 | Crate pihak ketiga yang diizinkan? | `windows` (Microsoft, MIT/Apache-2.0) untuk Win32/D3D11/MF/WASAPI/Schannel di client. `tokio` + `rustls` (+ `tokio-rustls`) hanya di relay. Lainnya wajib ADR. |
| D5 | Repo dan nama? | Repo `lelana` menjadi basis. AirDesk diarsipkan (read-only) setelah R6/R7. |
| D6 | Hosting relay? | Ditunda sampai R7. Butuh domain + VPS milik Han. |
| D7 | R6 boleh dikerjakan paralel dengan R2–R5? | Ya |

## 8. Risiko
- **Penulisan ulang ±5.500 baris C++.** Semua verifikasi perangkat untuk client harus diulang. Client C++ tetap dipakai sampai R5 lolos.
- **`unsafe` di Rust untuk COM/D3D11/Media Foundation.** Manfaat keamanan memori terbesar ada pada parsing protokol, jaringan, dan relay, bukan pada lapisan grafis.
- **Kompatibilitas trust store.** Jika format identitas tidak dapat dibaca persis, semua laptop harus pairing ulang. R1 wajib membuktikannya lebih dulu.
- **Relay menambah permukaan serangan dan biaya hosting.** Desain pipa buta membatasi dampaknya, tetapi tetap ada risiko penyalahgunaan dan DoS yang harus dibatasi.
- **Wi-Fi 10060** (STATUS M9) masih terbuka dan tidak terselesaikan oleh migrasi ini.
