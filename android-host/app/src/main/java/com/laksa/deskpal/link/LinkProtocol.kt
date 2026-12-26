package com.laksa.deskpal.link

import java.io.DataInputStream
import java.io.EOFException
import java.io.IOException
import java.io.OutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Deskpal Link wire constants and framing (protocol/PROTOCOL.md, v1). */
object LinkProtocol {
    const val MAGIC = 0x4B4E4C4C // "LLNK" little-endian
    const val VERSION = 1

    const val PORT_CONTROL = 47800
    const val PORT_VIDEO = 47801
    const val PORT_AUDIO = 47802

    const val MAX_CONTROL_PAYLOAD = 65536

    // Control message types
    const val HELLO = 0x0001
    const val WELCOME = 0x0002
    const val ERROR = 0x0003
    // Pairing (v1, ADR-009)
    const val PAIRING_REQUIRED = 0x0004
    const val PAIR_NONCE = 0x0005
    const val PAIR_REVEAL = 0x0006
    const val PAIR_CONFIRM = 0x0007
    const val PAIR_RESULT = 0x0008
    const val PING = 0x0010
    const val PONG = 0x0011
    const val REQUEST_KEYFRAME = 0x0020
    const val PROBE_CLICK = 0x0030
    const val PROBE_ACK = 0x0031
    const val LAUNCH_APP = 0x0040
    const val STATS = 0x0041
    const val SHOW_DESKTOP = 0x0042
    const val MOUSE = 0x0050
    const val KEY = 0x0051
    const val TEXT = 0x0052
    const val CLIPBOARD_ENABLE = 0x0060
    const val CLIPBOARD_TEXT = 0x0061
    const val CLIPBOARD_STATE = 0x0062
    const val MAX_CLIPBOARD = 60000
    const val RELAY_OFFER = 0x0063
    const val RELAY_RESULT = 0x0064
    const val CAPABILITIES = 31 // bit0 clipboard, bit1 file drop, bit2 audio, bit3 resume, bit4 relay setup
    const val STREAM_FILE = 2
    const val STREAM_AUDIO = 3
    const val FILE_CHUNK = 65536
    const val MAX_FILE_SIZE = 2L * 1024 * 1024 * 1024

    const val ERROR_VERSION = 1
    const val ERROR_BUSY = 2
    const val ERROR_SESSION = 3
    const val ERROR_PAIRING_REJECTED = 4
    const val ERROR_PAIRING_TIMEOUT = 5
    const val ERROR_PAIRING_BUSY = 6
    const val ERROR_SESSION_GONE = 7 // resume only: never succeeds, the laptop must stop retrying

    const val HELLO_FLAG_PAIR = 1
    const val HELLO_FLAG_RESUME = 2
    /** The laptop asks for this mode for one session; neither bit = the mode chosen on the phone. */
    const val HELLO_FLAG_DESKTOP = 4
    const val HELLO_FLAG_MIRROR = 8
    const val GOODBYE = 0x0070
    const val PAIR_RESULT_TRUSTED = 1
    const val PAIR_RESULT_ONCE = 2

    /** DNS-SD service type advertised by the phone (PLAN 5.6). */
    const val SERVICE_TYPE = "_deskpal._tcp"

    const val CODEC_H264 = 1
    const val STREAM_VIDEO = 1

    // Video packet
    const val VIDEO_HEADER_SIZE = 16
    const val KIND_CONFIG = 1
    const val KIND_FRAME = 2
    const val FLAG_KEYFRAME = 1

    /** Host clock for every host_time_us field: same base as MediaCodec surface timestamps. */
    fun hostTimeUs(): Long = System.nanoTime() / 1000

    fun buffer(size: Int): ByteBuffer = ByteBuffer.allocate(size).order(ByteOrder.LITTLE_ENDIAN)
}

class ControlMessage(val type: Int, val payload: ByteBuffer)

/** Reads one control message; throws EOFException when the peer closed the connection. */
fun DataInputStream.readControlMessage(): ControlMessage {
    val header = ByteArray(8)
    readFully(header)
    val h = ByteBuffer.wrap(header).order(ByteOrder.LITTLE_ENDIAN)
    val type = h.short.toInt() and 0xFFFF
    h.short // flags, unused in v0
    val length = h.int
    if (length < 0 || length > LinkProtocol.MAX_CONTROL_PAYLOAD) throw IOException("bad control length $length")
    val payload = ByteArray(length)
    readFully(payload)
    return ControlMessage(type, ByteBuffer.wrap(payload).order(ByteOrder.LITTLE_ENDIAN))
}

fun OutputStream.writeControlMessage(type: Int, payload: ByteArray = ByteArray(0)) {
    val header = LinkProtocol.buffer(8).putShort(type.toShort()).putShort(0).putInt(payload.size)
    write(header.array())
    write(payload)
    flush()
}

fun ByteBuffer.getLinkString(): String {
    if (remaining() < 2) throw EOFException("string length missing")
    val length = short.toInt() and 0xFFFF
    if (remaining() < length) throw EOFException("string truncated")
    val bytes = ByteArray(length)
    get(bytes)
    return String(bytes, Charsets.UTF_8)
}

fun ByteBuffer.putLinkString(value: String): ByteBuffer {
    val bytes = value.toByteArray(Charsets.UTF_8)
    putShort(bytes.size.toShort())
    put(bytes)
    return this
}

fun linkStringSize(value: String) = 2 + value.toByteArray(Charsets.UTF_8).size
