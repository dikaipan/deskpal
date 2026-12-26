# Deskpal Link — Wire Protocol

Status: **v1 + ekstensi M7** — TLS 1.3 mutual, pairing, discovery (ADR-009), clipboard dan file (ADR-011). Tanpa TLS hanya di build debug dengan `--insecure-dev` (CLAUDE.md, PLAN §5.5); formatnya sama, hanya tanpa lapisan TLS dan tanpa pairing.

Semua bilangan **little-endian**. String = `u16 panjang` + byte UTF-8 (tanpa nul).

## Koneksi

| Port | Nama | Arah utama |
|---|---|---|
| 47800 | control | dua arah, pesan kecil |
| 47801 | video | HP → client |
| 47802 | audio | HP → client, Opus (M8) |

Urutan:
1. Client membuka TCP + **TLS 1.3** ke control (lihat "Keamanan"), memeriksa sidik jari HP, lalu mengirim `HELLO`.
2. HP memeriksa sidik jari sertifikat client. Tepercaya (dan client tidak meminta pairing) → langsung ke 3. Selain itu → pairing (lihat "Pairing").
3. HP membuat sesi (layar virtual + encoder), lalu membalas `WELCOME` (atau `ERROR`, lalu menutup koneksi).
4. Client membuka TCP + TLS ke video (sertifikat client harus sama dengan di control; sertifikat HP juga harus sama) dan mengirim `ATTACH`.
5. HP mengirim cache GOP (config + keyframe terakhir + frame sesudahnya), lalu stream langsung.
6. Legacy/plain atau sesi tak dipercaya berakhir saat control ditutup. M9 dapat menyimpan sesi TLS dipercaya selama5menit setelah putus tak terduga (lihat Resume).

Hanya **satu client** dalam satu waktu. Client kedua menerima `ERROR busy`.

Semua socket memakai `TCP_NODELAY`.

## Control: framing

```
u16 type
u16 flags      (selalu 0)
u32 length     (panjang payload, maks 65536)
u8  payload[length]
```

| Type | Nama | Arah | Payload |
|---|---|---|---|
| 0x0001 | HELLO | C→H | `u32 magic` = `0x4B4E4C4C` ("LLNK"), `u16 version` = 1, `u16 reserved`, `string client_name`, `string launch` (komponen Android untuk dibuka sebagai jendela di desktop; kosong = desktop saja), `u16 fps` (fps yang diminta; 0 = 60), `u8 flags` (bit0 = client belum mempercayai HP ini → HP wajib pairing walau ia mempercayai client; bit1 = resume; bit2 = minta mode Desktop, bit3 = minta mode Cermin, tanpa keduanya = pilihan di HP, ADR-027) |
| 0x0002 | WELCOME | H→C | `u32 session_id`, `u16 width`, `u16 height`, `u16 dpi`, `u8 codec` (1 = H.264), `u8 reserved`, `u64 host_time_us`, `u16 fps` (opsional, M5: fps yang dipilih HP) |
| 0x0003 | ERROR | H→C | `u32 code`, `string message`. Kode: 1 = versi tidak didukung, 2 = busy, 3 = gagal membuat sesi, 4 = pairing ditolak di HP, 5 = pairing habis waktu (60 s), 6 = laptop lain sedang pairing, 7 = sesi yang diminta untuk resume sudah tidak ada (lihat Resume) |
| 0x0004 | PAIRING_REQUIRED | H→C | `string phone_name`, `u8[32] commitment` |
| 0x0005 | PAIR_NONCE | C→H | `u8[32] client_nonce` |
| 0x0006 | PAIR_REVEAL | H→C | `u8[32] host_nonce` |
| 0x0007 | PAIR_CONFIRM | C→H | `u8 same` (1 = orang di laptop melihat kode yang sama) |
| 0x0008 | PAIR_RESULT | H→C | `u8 result` (1 = dipercaya, disimpan; 2 = izinkan sekali). Lalu `WELCOME` |
| 0x0010 | PING | C→H | `u32 seq`, `u64 client_time_us` |
| 0x0011 | PONG | H→C | `u32 seq`, `u64 client_time_us` (gema), `u64 host_time_us` (saat PING diterima) |
| 0x0020 | REQUEST_KEYFRAME | C→H | kosong |
| 0x0030 | PROBE_CLICK | C→H | `u32 probe_id`, `u64 client_time_us` |
| 0x0031 | PROBE_ACK | H→C | `u32 probe_id`, `u64 host_time_us` (saat pola uji menggambar perubahan) |
| 0x0040 | LAUNCH_APP | C→H | `string component`, `u8 freeform` |
| 0x0042 | SHOW_DESKTOP | C→H | `u8 open_start` (0 = tampilkan desktop, 1 = tampilkan desktop lalu menu Start) |
| 0x0041 | STATS | H→C | tiap 1 detik: `u32 frames_encoded`, `u32 bytes_sent`, `u32 frames_dropped` (sejak STATS sebelumnya) |
| 0x0050 | MOUSE | C→H | `u8 action`, `u8 button`, `u16 buttons`, `u16 x`, `u16 y`, `u32 meta`, `f32 scroll_h`, `f32 scroll_v` (20 byte; lihat "Input") |
| 0x0051 | KEY | C→H | `u8 action` (0 = down, 1 = up), `u8 reserved`, `u16 repeat`, `u32 keycode` (Android `KEYCODE_*`), `u32 meta` (12 byte) |
| 0x0052 | TEXT | C→H | `string text` (UTF-8, hasil layout/IME Windows) |
| 0x0060 | CLIPBOARD_ENABLE | C→H | `u8 enabled` (0/1); permintaan client untuk sesi ini |
| 0x0061 | CLIPBOARD_TEXT | dua arah | `string text`, maksimal 60.000 byte UTF-8; hanya ketika kedua pihak mengaktifkan sinkronisasi |
| 0x0062 | CLIPBOARD_STATE | H→C | `u8 active`, `string message`; status efektif dan alasan ketika tidak tersedia |
| 0x0063 | RELAY_OFFER | C→H | `string code`: kode HP relay (`deskpal-hp/…`, RELAY.md). Rahasia. Hanya dari laptop tepercaya lewat jaringan lokal (ADR-025) |
| 0x0064 | RELAY_RESULT | H→C | `u8 status`: 1 = tersimpan, 2 = ditolak pemakai atau kode tidak sah, 3 = tidak diizinkan (laptop tidak tepercaya atau lewat relay) |
| 0x0070 | GOODBYE | C→H | kosong, akhiri sesi segera tanpa grace (M9) |

Tipe yang tidak dikenal **diabaikan** (dilewati sesuai `length`), supaya versi baru bisa menambah pesan.

Ekstensi WELCOME M7–M9: setelah `u16 fps`, host dapat menambahkan `u32 capabilities` (bit0 clipboard, bit1 file drop, bit2 audio, bit3 resume, bit4 pemasangan relay). Tidak ada field ini berarti 0: client tidak memakai ekstensi. Bit2 hanya diumumkan bila listener audio tersedia. Client lama mengabaikan trailing bytes; versi protokol tetap1.

## Resume (M9, ADR-013)
HELLO diperluas secara opsional: pada byte flags, bit0 masih meminta pairing, **bit1 menyatakan dukungan resume**. Setelah flags ada `u32 resume_session_id` (0=sesi baru). Host lama mengabaikan trailing bytes dan tidak menawarkan capability bit3. Client baru tetap dapat bekerja dengan host lama tanpa reconnect otomatis.

Hanya sesi TLS yang menegosiasikan bit1 dan laptop masih dipercaya yang memiliki lease. Setelah5detik control tidak menerima pesan/heartbeat, host detach socket dan menahan virtual display, encoder, app serta tata letak maksimal300detik. Audio/clipboard/video sender ditutup, file parsial dibatalkan dan input tertahan dilepas. Stats/thermal tetap berjalan lokal, tetapi control output kosong selama detached.

Client baru reconnect ke alamat yang sama menggunakan sertifikat dan fingerprint host asli; HELLO berisi resume_session_id lama dan launch kosong. Host menerima hanya bila trust masih berlaku, fingerprint client sama, id cocok, belum ada control aktif, dan lease belum expired. Resume tidak menjalankan launch baru. WELCOME dikirim sebelum output async diaktifkan; session_id/resolusi/display tetap sama, video attach mengirim config/GOP dan meminta keyframe. Codec Windows dapat diinisialisasi ulang; jendela video Windows dapat dibuat ulang.

Resume yang ditolak tidak membuka sesi baru diam-diam dan tidak melakukan pairing otomatis. Host membedakan dua penolakan:

- ERROR_SESSION (3), **boleh dicoba lagi**: sesi itu milik laptop ini tetapi koneksi control lama masih dianggap hidup (HP belum sadar koneksi putus), atau proses privileged sedang tidak tersambung.
- ERROR_SESSION_GONE (7), **tidak akan pernah berhasil**: tidak ada sesi (mis. proses aplikasi HP mulai ulang, sesi diakhiri di HP, server dihentikan), id atau sertifikat tidak cocok, lease sudah expired, atau trust laptop sudah dicabut. Client berhenti mencoba dan menampilkan penjelasan.

Host lama hanya mengirim 3, sehingga client baru tetap mencoba sampai jendela waktunya habis. Client lama memperlakukan 7 seperti kesalahan lain. Versi protokol tetap 1.

Client mencoba ulang selama sekitar290detik setelah deteksi putus, dengan jeda2detik dan timeout connect/TLS/control5detik. Pairing manusia menggunakan timeout65detik. Client memakai watchdog PONG5detik sehingga STATS saja tidak menyembunyikan control heartbeat mati; video statis tidak dianggap timeout.

Tutup jendela client yang tersambung → GOODBYE, sesi langsung dibersihkan. Tutup jendela recovery → hentikan retry; lease HP tetap berakhir otomatis. Stop server/revoke menghapus sesi aktif maupun detached. HP/app restart, perubahan IP, AllowOnce, dan plain debug tidak mendapat resume. Setelah resume, clipboard perlu diaktifkan ulang, file harus dikirim ulang; pilihan audio Windows tetap. CSV melanjutkan append dengan waktu relatif yang mulai lagi pada segmen baru.

## Audio (M8, ADR-012)

Host mengiklankan capability bit2 bila port audio tersedia. Client membuka TLS ke **47802**, memeriksa fingerprint HP sama dengan control, lalu mengirim ATTACH (`u32 magic`, `u32 session_id`, `u8 stream=3`). Host menuntut fingerprint client sama dengan sesi. Hanya satu attachment audio per sesi; endpoint ini tidak menerima input mikrofon.

Host mengirim paket dengan header16 byte yang terpisah dari stream video:
```
u8 kind       1=config, 2=Opus frame, 3=error audio
u8 flags      0
u16 reserved  0
u32 length    1..65536
u64 pts_us    monotonik host; 0 untuk config/error
u8 data[length]
```

Config: `u32 sample_rate=48000`, `u16 channels=2`, `u16 frame_samples=960`, `u16 head_length=19`, `u8 OpusHead[19]` (version1, mapping family0). Paket frame berisi satu access unit Opus dari MediaCodec (target20ms, 128kb/s). Preskip/gain dibawa dalam OpusHead. Payload error adalah UTF-8 alasan; socket audio ditutup, sesi desktop tetap berjalan. Client menolak frame sebelum config, config ganda, ukuran/mapping yang tak didukung.

Capture lokal daemon → app menggunakan pipe PFD: berulang `u64 pts_us`, `u32 size=3840`, PCM16 little-endian stereo (960 frames). Pipe bukan endpoint network dan tidak diekspos ke Windows. Timestamp memakai AudioTimestamp monotonic, fallback anchor + penghitung frame. Encoding Opus dan TLS tidak berjalan di proses shell.

Output Windows: Media Foundation → float PCM stereo48k → WASAPI shared mode dengan buffer60ms dan konversi endpoint oleh OS. Offset PING/PONG memetakan PTS; output direset bila estimasi umur + antrean >120ms dan PCM dari paket berumur >100ms tidak diputar. Ambang ini bukan bukti sinkronisasi A/V terukur.

Menutup socket audio menghentikan capture; monitor peer EOF/sakelar HP memeriksa paling lambat sekitar200ms, ditambah waktu API sistem untuk stop. Akhir sesi/revoke menutup audio. Binder lifetime token menghentikan capture bila app mati. Audio gagal (decoder/encoder/permission/endpoint/port) tidak menutup desktop. Tidak ada fallback mikrofon atau library codec pihak ketiga.

## Clipboard (M7)

Default nonaktif. HP menyimpan sakelar izin; Windows meminta aktivasi per sesi melalui menu jendela **Clipboard dua arah**. Host menyatakan status efektif sebelum teks disinkronkan. HP terkunci atau API tidak mendukung → nonaktif dengan pesan; desktop tetap tersambung. Buka kunci/ubah sakelar untuk mencoba lagi. Baseline diambil saat aktivasi; clipboard yang sudah ada tidak otomatis diekspor. Sampel null (akses tidak tersedia/nonteks) tidak menghapus baseline. Teks sementara berlabel `deskpal-text` milik fallback input M4 tidak diekspor.

Polling Android 500 ms; Windows memeriksa perubahan pada loop UI sekitar 100 ms. Beri waktu sekitar satu detik setelah menyalin sebelum menguji paste. Teks dari peer tidak dikirim balik sebagai gema. Clipboard gambar/file dan penghapusan clipboard nonteks tidak disinkronkan. Tidak ada isi clipboard dalam log.

## File drop (M7)
Client membuka socket baru ke **47801**, TLS memakai sertifikat client yang sama dengan control dan fingerprint host yang sama. Tidak memakai antrean control/video. ATTACH sama dengan video tetapi `stream=2`; host memeriksa session id dan fingerprint client. Satu socket untuk satu file; satu transfer aktif per sesi.

1. C→H: `string basename` (UTF-8 1–240 byte), `u64 size` (0–2 GiB). Nama bukan path; separator, karakter kontrol, nama kosong, `.`/`..`, UTF-8 rusak ditolak.
2. H→C: `u8 success`, `string message` (1 = file sementara siap; 0 = gagal).
3. C→H berulang: `u32 length` (1–65536), `u8 bytes[length]`. Jumlah byte tidak boleh melampaui size. Client membatasi laju sekitar 8 MiB/s; progres belum mencapai 100%.
4. C→H: `u32 length=0`. Host menuntut jumlah byte tepat size, menutup output, mempublikasikan MediaStore Downloads, lalu H→C: `u8 success`, `string message`. Hanya balasan sukses final berarti selesai (100%).
5. Socket ditutup. Error/timeout 15 detik/akhir sesi: hapus item pending. Setelah proses mati, item pending yang tercatat dibersihkan saat server berikutnya mulai; file yang sudah dipublikasikan tidak dihapus. Untuk celah crash sebelum URI tercatat, MediaStore juga mengelola expiry pending bawaan sistem (DATE_EXPIRES adalah read-only; aplikasi tidak mengaturnya).

Nama sama tidak menimpa path yang ditentukan client: pembuatan dan pemilihan nama akhir ditangani MediaStore. Antrean Windows maksimal 16 file; folder tidak didukung. Tidak ada resume file parsial. Balasan final yang hilang dapat berarti file sudah tersimpan; periksa Download sebelum mengirim ulang.

### Waktu
- `host_time_us` = jam monotonik HP (`System.nanoTime()/1000`). Ini jam yang sama dengan `presentationTimeUs` frame dari MediaCodec input surface.
- `client_time_us` = jam monotonik client (`QueryPerformanceCounter`).
- Offset jam: client menghitung `offset = host_time_us - (t_send + t_recv)/2` dari PONG dengan RTT terkecil di jendela terakhir. Dengan offset ini, PTS frame bisa dipetakan ke jam client untuk mengukur umur frame.

## Keamanan (ADR-009)
- TLS 1.3 saja, di soket control dan video. HP: kunci EC P-256 di Android Keystore, sertifikat self-signed. Client: kunci ECDSA P-256 di CNG (per user Windows), sertifikat self-signed. Client **wajib** mengirim sertifikat (tanpa itu HP memutus: `certificate required`).
- Tidak ada CA. Identitas = **sidik jari** = SHA-256 dari DER sertifikat. Validasi rantai dimatikan di kedua sisi; keputusan diambil dari sidik jari:
  - HP: sidik jari client ada di daftar tepercaya → sesi; tidak ada → pairing.
  - Client: sidik jari HP ada di daftar tepercaya → lanjut dengan flag 0. Tidak ada, tetapi client mengharapkan HP tertentu (dipilih dari discovery / alamat yang dikenal) → **ditolak** (kecuali `--pair`). Tidak ada dan tidak ada harapan → HELLO dengan flag pairing.
- HP mencabut laptop → koneksi berikutnya mendapat `PAIRING_REQUIRED`; sesi berjalan dari laptop itu diputus saat dicabut.

### Pairing
`fp_hp`, `fp_client` = sidik jari (32 byte) yang dilihat masing-masing sisi di handshake TLS.
1. HP memilih `Nh` (32 byte acak), mengirim `PAIRING_REQUIRED` dengan `commitment = SHA-256("LLNK-commit" ‖ fp_hp ‖ fp_client ‖ Nh)`.
2. Client memilih `Nc` (32 byte acak), mengirim `PAIR_NONCE`.
3. HP mengirim `PAIR_REVEAL {Nh}`. Client memeriksa komitmen; salah → putus.
4. Keduanya menghitung `kode = (u32 big-endian dari 4 byte pertama SHA-256("LLNK-code" ‖ fp_hp ‖ fp_client ‖ Nh ‖ Nc)) mod 1 000 000`, 6 digit dengan nol di depan.
5. HP menampilkan kode + nama laptop: Percayai / Izinkan sekali / Tolak. Laptop menampilkan kode: Ya / Tidak → `PAIR_CONFIRM`.
6. Keduanya setuju → `PAIR_RESULT`, lalu `WELCOME`. Tolak di HP → `ERROR 4` (bisa datang kapan saja selama pairing). 60 s tanpa jawaban → `ERROR 5`.

Label string adalah ASCII tanpa nul. HP terikat ke `Nh` sebelum melihat `Nc`, jadi penyerang di tengah tidak bisa mencari sertifikat yang membuat kedua kode sama (peluang 1 : 10⁶ per percobaan).

## Discovery
HP mengiklankan DNS-SD `_deskpal._tcp` port 47800 (nama instance = nama HP). TXT: `id` (8 hex awal sidik jari), `name`, `proto` (versi protokol), `fp` (16 hex awal sidik jari). `fp` hanya untuk memilih HP; keamanan dari sidik jari penuh di TLS. Client: tanpa `--host` mencari 2,5 s, memilih HP tepercaya, atau HP pertama (pairing). Tidak ada jawaban → alamat terakhir HP tepercaya.

## Mode Mirror (R6, ADR-021)
Tidak ada perubahan format. Bila HP memilih mode Mirror: `width`/`height` di `WELCOME` mengikuti layar HP (bisa potret), `LAUNCH_APP` diabaikan, `SHOW_DESKTOP` menekan Beranda, dan capability clipboard/audio tidak diumumkan bila sesi berjalan tanpa Starter. Video bisa berisi layar "Menunggu persetujuan di HP"; selama itu input diabaikan.

## Video: framing

Client mengirim sekali setelah connect:
```
ATTACH: u32 magic (0x4B4E4C4C), u32 session_id, u8 stream (1 = video)
```

Lalu HP mengirim paket:
```
u8  kind       1 = config (SPS/PPS), 2 = frame
u8  flags      bit0 = keyframe
u16 reserved
u32 length
u64 pts_us     (host_time_us saat frame ditangkap)
u8  data[length]   H.264 Annex-B (start code 00 00 00 01)
```

Header 16 byte. Kalau client lambat (antrean kirim penuh), HP membuang frame non-keyframe sampai keyframe berikutnya dan meminta keyframe ke encoder.

## Pengukur latency (M3)
1. Client mengirim `PROBE_CLICK` dan mencatat `t0`.
2. Pola uji di layar virtual membalik warna kotak ukur (kiri atas, 160×160 px, hitam ↔ putih), lalu HP mengirim `PROBE_ACK`.
3. Client memeriksa luma (Y) kotak itu pada tiap frame yang selesai di-decode. Saat warnanya berubah, `t1` dicatat; latency = `t1 - t0` (jam client saja, tidak butuh sinkronisasi jam).

## Input (M4, ADR-007)
- Koordinat `x`, `y` dalam piksel video (= piksel layar virtual). Client memetakan posisi jendela ke video dengan letterbox yang sama seperti renderer.
- `MOUSE.action`: 0 = move, 1 = down, 2 = up, 3 = scroll, 4 = leave (pointer keluar dari gambar).
- `button` (tombol yang berubah) dan `buttons` (tombol yang tertahan setelah event) memakai nilai Android: 1 = kiri, 2 = kanan, 4 = tengah, 8 = back, 16 = forward. Back/forward menjadi `KEYCODE_BACK`/`KEYCODE_FORWARD` di HP.
- `scroll_h`/`scroll_v`: 1.0 = satu notch roda (positif = kanan / atas). Nilai pecahan = scroll halus.
- `meta`: flag `KeyEvent.META_*` Android (Shift/Ctrl/Alt/Meta kiri-kanan, Caps Lock, Num Lock).
- Tombol yang menghasilkan karakter dikirim sebagai `TEXT`, kecuali saat Ctrl/Alt/Win ditekan (shortcut) → `KEY`. Tombol modifier dikirim sebagai `KEY` juga.
- HP mengubah `TEXT` menjadi key event bila keymap virtual Android punya karakternya; selain itu lewat clipboard + Ctrl+V (tidak jalan saat HP terkunci, ADR-007).
- Semua pesan input diproses berurutan di satu thread di HP.
