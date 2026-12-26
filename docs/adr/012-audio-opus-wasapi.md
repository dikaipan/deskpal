# ADR-012 — Audio Opus dan WASAPI

## Context
Han meminta tahap berikutnya setelah implementasi M7 pada 2026-11-02. Verifikasi HP M6/M7 belum selesai. PLAN M8 menetapkan capture playback Android, Opus, dan WASAPI, tetap memakai API OS dan port audio 47802.

## Decision
- Windows diperiksa langsung: `Microsoft Opus Audio Decoder MFT` tersedia (MFTEnumEx sukses, 1 decoder), endpoint playback default tersedia. Gunakan Media Foundation; tidak menambah libopus atau dependensi pihak ketiga.
- Capture REMOTE_SUBMIX (source 8), PCM16 stereo 48 kHz, di proses shell. Wrapper mendeteksi API context/constructor, fallback atau error jelas. Tidak ada capture mikrofon. AIDL mengembalikan pipe PCM bertimestamp dan memakai Binder lifetime token agar capture berhenti bila app mati.
- Encoder Opus MediaCodec 48 kHz, 2 kanal, 128 kb/s di proses aplikasi. TLS/socket tetap di aplikasi. Paket 20 ms; audio memakai koneksi sendiri port 47802, ATTACH stream 3 terikat session id dan sertifikat kedua sisi.
- WELCOME capability bit2 menyatakan ekstensi audio. Client lama tidak attach audio; host lama tidak menerima permintaan audio client baru. Gagal audio tidak menutup desktop/video/input.
- Config audio menyampaikan OpusHead, sample rate dan kanal. Packet audio bertimestamp monotonik host, batas panjang 64 KiB. Windows decode MFT ke PCM, output WASAPI shared mode, konversi sample-rate oleh OS bila perlu. Antrean output dibatasi; audio tua dibuang agar backlog tidak terus bertambah.
- Sakelar audio di HP dan menu jendela Windows. Capture hanya hidup selama socket audio terpasang dan izin fitur aktif. Setiap sesi ditutup/revoked → capture dan socket dihentikan.

## Consequences
Capture adalah campuran audio perangkat yang diizinkan sistem, tidak terbatas satu aplikasi/jendela. Konten yang menolak capture dapat hening. REMOTE_SUBMIX dapat mengalihkan playback dari speaker HP; perilaku OEM harus diuji. Ketersediaan MFT di laptop ini bukan jaminan semua Windows. API Android lama/OEM yang tak cocok menghasilkan pesan fitur tidak tersedia. Sinkronisasi A/V <150 ms dan kelancaran bersama video wajib diuji di HP; build dan uji decoder lokal bukan DoD M8.
