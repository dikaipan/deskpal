# Sistem desain Deskpal

Berlaku untuk aplikasi HP, desktop Android (dilihat di laptop), dan jendela Windows.

## Warna
| Token | Nilai | Dipakai |
|---|---|---|
| Teal | #0B7A6A | tombol utama, pilihan aktif |
| Night | #0C2A25 | latar gelap: kartu status, rel, taskbar, bilah judul |
| NightSoft | #14493F | gradasi latar gelap |
| Glow | #7BE0C3 | penanda di atas latar gelap |
| Mint | #D9F2EA | sorotan terpilih di latar terang |
| Paper / Panel | #F3F6F5 / #FFFFFF | latar halaman / kartu |
| Ink / Muted | #10231F / #5A6B66 | teks utama / teks kedua |
| Line | #E2E9E6 | garis tepi |
| Amber / Danger | #8A5300 / #B3261E | perlu perhatian / tindakan menutup |

## Huruf
HP dan desktop Android: Outfit (judul), Manrope (isi). Windows: Segoe UI, karena GDI tidak bisa memilih
ketebalan dari berkas font variabel yang dipakai di HP.

## Jarak, sudut, tinggi
- Jarak: 4, 8, 12, 16, 24.
- Sudut: kecil 10, kontrol 14 (Windows 10), kartu 20 (Windows 12), besar 28.
- Tombol HP setinggi minimal 52 dp; tombol desktop 36 dp.
- Kartu datar dengan garis tepi 1 px, tanpa bayangan. Hanya tombol utama yang berbayang.

## Sumber di kode
- HP: `ui/DeskpalTheme.kt` (`WorkspacePalette`, `Space`, `Radius`), `ui/Components.kt`.
- Desktop Android: `desktop/DeskTokens.kt`.
- Windows: `rust/crates/client-win/src/app/theme.rs`.
