package com.laksa.deskpal.audio

import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Bounded audio framing and Opus CSD extraction; independent of Android for JVM checks. */
object AudioWire {
    const val MAX_PACKET = 65536
    const val PCM_FRAME_BYTES = 3840
    fun header(kind: Int, size: Int, ptsUs: Long): ByteArray {
        require(kind in 1..3 && size in 1..MAX_PACKET && ptsUs >= 0)
        return ByteBuffer.allocate(16).order(ByteOrder.LITTLE_ENDIAN)
            .put(kind.toByte()).put(0).putShort(0).putInt(size).putLong(ptsUs).array()
    }
    fun opusHead(csd: ByteArray): ByteArray {
        val marker = "OpusHead".toByteArray(Charsets.US_ASCII)
        require(csd.size in 19..MAX_PACKET) { "Opus CSD size invalid" }
        for (index in 0..csd.size - 19) {
            if (marker.indices.all { csd[index + it] == marker[it] }) {
                val result = csd.copyOfRange(index, index + 19)
                require(result[8].toInt() == 1 && result[9].toInt() == 2 && result[18].toInt() == 0) { "Opus stereo mapping unsupported" }
                return result
            }
        }
        error("Opus identification header missing")
    }
    fun config(head: ByteArray): ByteArray {
        val valid = opusHead(head)
        return ByteBuffer.allocate(10 + valid.size).order(ByteOrder.LITTLE_ENDIAN)
            .putInt(48000).putShort(2).putShort(960).putShort(valid.size.toShort()).put(valid).array()
    }
}
