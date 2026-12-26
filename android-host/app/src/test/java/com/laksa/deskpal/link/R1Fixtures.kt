package com.laksa.deskpal.link

import com.laksa.deskpal.audio.AudioWire
import com.laksa.deskpal.link.security.PairingCode
import java.io.ByteArrayOutputStream
import java.io.File

/**
 * Fixture R1 (docs/MERGE-PLAN.md): byte pesan sisi HP yang disusun dengan helper ASLI host
 * (LinkProtocol, writeControlMessage, putLinkString, PairingCode, VideoPacket, AudioWire).
 * Urutan field mengikuti pengirimnya (file:baris dicantumkan). Crate Rust `link-proto` harus
 * menghasilkan byte yang sama.
 *
 * Jalankan: `.\gradlew :app:r1Fixtures --args=<path output>` (lihat rust/fixtures/generate.ps1).
 */
private val lines = StringBuilder()

private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it.toInt() and 0xFF) }
private fun emit(label: String, bytes: ByteArray) { lines.append(label).append(' ').append(hex(bytes)).append('\n') }
private fun frame(type: Int, payload: ByteArray = ByteArray(0)): ByteArray =
    ByteArrayOutputStream().also { it.writeControlMessage(type, payload) }.toByteArray()
private fun range(start: Int) = ByteArray(32) { (start + it).toByte() }

fun main(args: Array<String>) {
    // LinkServer.kt:265-275 (host_time_us tetap agar deterministik).
    emit("welcome", frame(LinkProtocol.WELCOME,
        LinkProtocol.buffer(4 + 2 + 2 + 2 + 1 + 1 + 8 + 2 + 4)
            .putInt(0x0A0B0C0D)
            .putShort(1920.toShort()).putShort(1080.toShort()).putShort(160.toShort())
            .put(LinkProtocol.CODEC_H264.toByte()).put(0)
            .putLong(0x0102030405060708L)
            .putShort(60.toShort())
            .putInt(LinkProtocol.CAPABILITIES and 4.inv())
            .array()))
    // LinkServer.kt:476-477
    val message = "gagal membuat sesi ✓"
    emit("error-session", frame(LinkProtocol.ERROR,
        LinkProtocol.buffer(4 + linkStringSize(message)).putInt(LinkProtocol.ERROR_SESSION).putLinkString(message).array()))
    // LinkServer.kt:334-353 dengan input tetap yang sama dengan generator C++.
    val hostFp = range(0x00); val clientFp = range(0x20); val hostNonce = range(0x40); val clientNonce = range(0x60)
    val phone = "iQOO I2401"
    emit("pairing-required", frame(LinkProtocol.PAIRING_REQUIRED,
        LinkProtocol.buffer(linkStringSize(phone) + 32).putLinkString(phone)
            .put(PairingCode.commitment(hostFp, clientFp, hostNonce)).array()))
    emit("pair-reveal", frame(LinkProtocol.PAIR_REVEAL, hostNonce))
    lines.append("pair-code ").append(PairingCode.code(hostFp, clientFp, hostNonce, clientNonce)).append('\n')
    lines.append("pair-code-2 ").append(PairingCode.code(hostFp, clientFp, hostNonce, range(0x61))).append('\n')
    // LinkServer.kt:381-385
    emit("pair-result-trusted", frame(LinkProtocol.PAIR_RESULT, byteArrayOf(LinkProtocol.PAIR_RESULT_TRUSTED.toByte())))
    emit("pair-result-once", frame(LinkProtocol.PAIR_RESULT, byteArrayOf(LinkProtocol.PAIR_RESULT_ONCE.toByte())))
    // LinkSession.kt:110
    emit("pong", frame(LinkProtocol.PONG, LinkProtocol.buffer(20).putInt(7).putLong(0x1122334455667788L).putLong(99L).array()))
    // LinkSession.kt:96
    emit("probe-ack", frame(LinkProtocol.PROBE_ACK, LinkProtocol.buffer(12).putInt(9).putLong(123456789L).array()))
    // LinkSession.kt:171-177
    emit("stats", frame(LinkProtocol.STATS, LinkProtocol.buffer(12).putInt(60).putInt(1_000_000).putInt(2).array()))
    // ClipboardSync.kt:30-31, 62
    val state = "HP terkunci"
    emit("clipboard-state", frame(LinkProtocol.CLIPBOARD_STATE,
        LinkProtocol.buffer(1 + linkStringSize(state)).put(0.toByte()).putLinkString(state).array()))
    val copied = "salin ✓"
    emit("clipboard-text-host", frame(LinkProtocol.CLIPBOARD_TEXT,
        LinkProtocol.buffer(linkStringSize(copied)).putLinkString(copied).array()))
    // VideoStream.kt:16-23
    emit("video-config", VideoPacket(LinkProtocol.KIND_CONFIG, false, 0L, ByteArray(25)).header())
    emit("video-keyframe", VideoPacket(LinkProtocol.KIND_FRAME, true, 0x0102030405L, ByteArray(70000)).header())
    // AudioWire.kt
    emit("audio-header", AudioWire.header(2, 300, 0x0A0B0CL))
    val opusHead = "OpusHead".toByteArray() + byteArrayOf(1, 2, 0x38, 1, 0x80.toByte(), 0xBB.toByte(), 0, 0, 0, 0, 0)
    emit("audio-config", AudioWire.config(opusHead))
    // FileInbox.kt:126-127
    val reply = "Tersimpan di Download"
    emit("file-reply-ok", LinkProtocol.buffer(1 + linkStringSize(reply)).put(1.toByte()).putLinkString(reply).array())

    val out = args.firstOrNull() ?: error("usage: R1Fixtures <output file>")
    File(out).writeText(lines.toString())
    println("R1 fixtures (Kotlin) -> $out")
}
