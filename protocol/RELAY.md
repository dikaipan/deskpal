# Deskpal Relay — Wire Protocol (R7, ADR-022)

Status: **v1**. Server, HP (Android), dan client Windows sudah dibuat; diuji bersama di loopback, **belum** di HP sungguhan atau lewat internet.

Relay hanya mempertemukan HP dan laptop lalu meneruskan byte. Di dalam pipa berjalan Deskpal Link biasa (`PROTOCOL.md`) dengan TLS 1.3 mutual dan sidik jari yang di-pin, jadi ada dua lapis TLS: lapis luar ke relay, lapis dalam dari laptop ke HP.

## Lapis luar

TCP + **TLS 1.3** ke satu port relay, tanpa sertifikat client. HP dan laptop tidak memakai CA: mereka hanya menerima sertifikat yang SHA-256-nya ada di kode sambungan. Sertifikat buatan sendiri cukup, dan domain tidak wajib.

## Kredensial

Dibuat di server dengan `deskpal-relay enroll`:

| Nilai | Panjang | Dipegang | Dipakai untuk |
|---|---|---|---|
| id perangkat | 16 byte | HP dan laptop | menunjuk HP |
| kunci HP | 32 byte | HP saja | mendaftar dan menjawab panggilan |
| kunci laptop | 32 byte | laptop | memanggil |

Relay hanya menyimpan SHA-256 kedua kunci.

`enroll` mencetak dua kode, masing-masing satu baris:

```
deskpal-hp/<host>/<port>/<id>/<kunci HP>/<sha256 sertifikat relay>
deskpal-laptop/<host>/<port>/<id>/<kunci laptop>/<sha256 sertifikat relay>
```

Kode HP ditempel di HP (Pengaturan > Jaringan lain). Kode laptop ditempel sekali di kotak "Ketik alamat HP" client; client menyimpannya di `%LOCALAPPDATA%\Deskpal\relay.txt` dan menampilkan baris **HP lewat internet**. Sertifikat relay yang diganti berarti kedua kode harus dibuat ulang.

## Hello (perangkat → relay, 56 byte)

```
u8[4]  magic    "LLRY"
u8     version  1
u8     role     1 = HOST, 2 = DIAL, 3 = ACCEPT
u16    reserved 0
u8[16] id perangkat
u8[32] kunci    (HOST dan ACCEPT: kunci HP; DIAL: kunci laptop)
```

Lalu, sesuai peran: DIAL menambah `u8 stream` (1 = control 47800, 2 = video/file 47801, 3 = audio 47802); ACCEPT menambah `u8[16] tiket`.

## Jawaban (relay → perangkat, 1 byte)

| Kode | Arti |
|---|---|
| 0 | OK |
| 1 | id atau kunci salah |
| 2 | HP tidak sedang terdaftar |
| 3 | melewati batas (kegagalan dari alamat ini, atau aliran per HP) |
| 4 | HP tidak menjawab, atau tiket tidak berlaku |
| 5 | hello atau stream tidak dikenal |

Selain 0, relay menutup koneksi.

## Alur

1. HP membuka koneksi HOST. Setelah OK koneksi ini tetap terbuka. Pendaftaran baru untuk id yang sama menggantikan yang lama.
2. HP mengirim `PING` (1 byte, nilai 1); relay membalas `PONG` (2). Tanpa PING 90 detik, pendaftaran dibuang. Saran: PING tiap 30 detik.
3. Laptop membuka koneksi DIAL.
4. Relay mengirim ke koneksi HOST: `u8 3 (OPEN)`, `u8[16] tiket`, `u8 stream`.
5. HP membuka koneksi baru ACCEPT dengan tiket itu, dan menyambungkannya ke port Deskpal Link sesuai `stream`.
6. Relay mengirim 0 ke keduanya. Byte berikutnya diteruskan apa adanya.

## Batas bawaan

| Batas | Nilai |
|---|---|
| Koneksi total / per alamat | 256 / 32 |
| Kegagalan autentikasi per alamat | 10 per menit |
| Aliran aktif per HP | 8 |
| TLS + hello | 10 detik |
| HP menjawab panggilan | 10 detik |
| Pipa tanpa lalu lintas | 15 menit |
| Arah lain setelah satu arah berakhir | 10 detik |

## Pencabutan

`deskpal-relay revoke` menghapus baris perangkat. Server memeriksa berkas tiap 2 detik lalu memutus pendaftaran dan semua pipa perangkat itu. Berkas yang rusak atau hilang tidak mengubah daftar yang sedang berlaku (lihat log).

## Menjalankan

```
deskpal-relay enroll --devices devices.txt --address relay.contoh:443 --cert fullchain.pem --name "HP Han"
deskpal-relay serve --listen 0.0.0.0:443 --cert fullchain.pem --key privkey.pem --devices devices.txt
```

Sertifikat yang diperbarui baru terpakai setelah server dijalankan ulang, dan kode sambungan harus dibuat ulang. Karena itu pakai sertifikat berumur panjang.

Untuk mencoba di jaringan lokal: `tools\scripts\r7-relay-lokal.ps1`. Uji otomatis HP+client+relay di satu PC: `tools\scripts\r7-e2e.ps1`.

## Perilaku HP dan client

- HP **tidak melayani pairing** lewat relay (`ERROR 4`). Laptop dipasangkan dulu lewat jaringan lokal.
- Client juga menolak HP yang belum dipercaya lewat jalur ini.
- HP meneruskan tiap aliran ke port Deskpal Link di loopback, jadi trust store dan pencabutan tetap berlaku.
- Lewat relay, bitrate video dibatasi 4 Mbps.
