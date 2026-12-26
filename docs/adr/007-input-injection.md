# ADR-007: Input dari laptop ke layar virtual (inject event vs UHID)

- **Status:** Accepted untuk M4 (menunggu verifikasi Han)
- **Tanggal:** 2026-09-27
- **Milestone:** M4
- **Disetujui oleh:** — (tidak mengubah PLAN §1)

## Context
PLAN §6 M4 meminta mouse lengkap, keyboard dengan shortcut Android, teks non-ASCII, keyboard grab, dan keyboard virtual yang tidak muncul di layar virtual. Untuk keyboard, PLAN meminta evaluasi UHID vs inject key event. UHID lebih disukai kalau membuat Android memperlakukannya sebagai keyboard fisik (layout, shortcut native).

Fakta di Fold5 (Android 16, One UI 8.5):
- uid shell punya `INJECT_EVENTS` dan grup `uhid` (`/dev/uhid` = `crw-rw---- uhid uhid`). Dua jalur sama-sama mungkin.
- Layar virtual kita memakai `OWN_FOCUS` (API 34+). Fokus layar virtual terpisah dari fokus layar HP.

## Options
Keyboard:
1. **Inject `KeyEvent`** lewat `IInputManager.injectInputEvent`, dengan `displayId` layar virtual (`InputEvent.setDisplayId`, hidden).
2. **Keyboard UHID**: proses privileged membuka `/dev/uhid` dan membuat perangkat HID keyboard. Android melihatnya sebagai keyboard fisik eksternal.

Teks (karakter yang tidak ada di keymap virtual: é, 你, emoji):
1. Clipboard + Ctrl+V.
2. `KeyEvent` `ACTION_MULTIPLE` berisi string.
3. IME milik sendiri yang menerima teks dari Lelana Link.

## Decision
**Keyboard: opsi 1 (inject KeyEvent).** Alasan:
- Tujuannya pasti: event memakai `displayId` layar virtual. Event dari keyboard fisik (UHID) dikirim ke *display yang fokus paling atas*. Dengan `OWN_FOCUS` itu bisa layar HP, dan kita tidak mengendalikannya.
- Keyboard fisik mengubah perilaku seluruh HP: keyboard layar HP ikut tersembunyi, dan Android meminta user memilih layout keyboard fisik.
- Layout sudah diurus oleh Windows. Client mengirim karakter hasil layout Windows sebagai TEXT, jadi layout apa pun (termasuk AltGr dan IME Windows) langsung benar. Hanya shortcut dan tombol non-karakter yang dikirim sebagai kode tombol.
- UHID dievaluasi ulang kalau ada app penting yang butuh keyboard fisik sungguhan (misalnya game). Belum diimplementasikan.

**Mouse:** inject `MotionEvent` `SOURCE_MOUSE` / `TOOL_TYPE_MOUSE`. Urutannya seperti mouse asli: `DOWN` + `BUTTON_PRESS`, `MOVE`/`HOVER_MOVE`, `BUTTON_RELEASE` + `UP`, `SCROLL` (nilai pecahan untuk scroll halus touchpad). `actionButton` di-set di proses privileged (hidden). Tombol samping (back/forward) menjadi `KEYCODE_BACK`/`KEYCODE_FORWARD`, seperti yang dilakukan InputReader untuk mouse asli.

**Modifier** (Shift, Ctrl kiri, Alt, Win) dikirim sebagai key event sungguhan *dan* sebagai meta state di setiap event. Awalnya hanya meta state, tapi Task Switcher Android (Alt+Tab) menunggu Alt dilepas. AltGr (Ctrl kiri palsu + Alt kanan dari Windows) tidak diteruskan karena hanya dipakai untuk membuat karakter.

**Keyboard grab:** hook `WH_KEYBOARD_LL`, hanya aktif saat jendela client di depan dan grab menyala. Kombinasi yang biasanya diambil Windows (Win, Alt+Tab, Alt+Esc, Alt+Space, Ctrl+Esc) diteruskan ke Android. **Ctrl kanan = host key**: ditekan sendiri → grab on/off; Ctrl kanan + F = layar penuh; Ctrl kanan + I = statistik. Ctrl+Alt+Del dan Win+L tetap milik Windows (tidak bisa di-hook).

**IME policy:** `IWindowManager.setDisplayImePolicy(displayId, HIDE)` (API 31+), `setShouldShowIme(false)` di API 30. Dipasang saat layar virtual dibuat.

**Teks non-ASCII: opsi 1 (clipboard + Ctrl+V)** sebagai fallback, dengan batasan besar:
- **Android tidak memberi isi clipboard ke app mana pun saat HP terkunci** (`ClipboardService` memeriksa `isDeviceLocked`). Keputusan Han (ADR-005, opsi a): HP tetap terkunci selama sesi. Akibatnya, dalam kondisi itu Ctrl+C/Ctrl+V di app Android dan teks non-ASCII tidak jalan. Bukti di Fold5: `dumpsys trust` = `deviceLocked=1`; Ctrl+C/V di EditText biasa tidak berefek walau event Ctrl sampai dengan benar (Ctrl+A berfungsi); app kita sendiri juga membaca clipboard kosong. Uji pembanding dengan HP tidak terkunci **menunggu Han** (butuh PIN).
- Opsi 2 ditolak: `InputDispatcher` hanya menerima inject `ACTION_DOWN`/`ACTION_UP` (dicoba di Fold5, teks tidak masuk).
- Opsi 3 butuh user mengganti keyboard HP ke keyboard LELANA (berlaku global, juga untuk mengetik di HP). Disimpan sebagai jalan keluar bila Han memutuskan demikian.

## Consequences
- Menambah AIDL `injectMotion` = 8, `injectKey` = 9 (oneway, urutan terjaga per proxy). versionCode 12.
- Hidden API baru dicatat di `docs/compat.md`: `IInputManager.injectInputEvent`, `InputEvent.setDisplayId`, `MotionEvent.setActionButton`, `IWindowManager.setDisplayImePolicy` / `setShouldShowIme`.
- Protokol Lelana Link bertambah `MOUSE`, `KEY`, `TEXT` (`protocol/PROTOCOL.md`).
- **Keputusan Han (2026-09-27):** HP tidak boleh terkunci selama sesi, hanya redup. `SessionScreenActivity` meminta PIN sekali (`requestDismissKeyguard`) lalu menjaga layar tetap menyala, jadi clipboard dan teks non-ASCII bisa jalan. Menekan tombol power tetap mengunci; PIN diminta lagi.
- Kunci keyboard Windows yang di-hook dan dikirim ulang lewat `PostMessage` bisa mendahului tombol yang ditekan < ±10 ms sebelumnya (antrean posted diproses lebih dulu). Tidak terasa saat mengetik biasa.
- **Catatan masa depan (permintaan Han, 2026-09-27):** untuk smart TV / layar tambahan (PLAN Phase 3–4), keyboard & mouse fisik yang tersambung langsung ke HP wajib berfungsi. Event perangkat fisik diarahkan Android ke display yang fokus paling atas, jadi fitur itu harus mengatur fokus display (dan mungkin pointer display) — dievaluasi saat milestone tersebut, bersama UHID.
- WhatsApp: Enter dari keyboard fisik = baris baru, kecuali setelan WhatsApp "Enter untuk kirim" aktif. Bukan bug LELANA.
