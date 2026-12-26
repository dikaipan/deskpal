package com.laksa.deskpal.audio

import java.nio.ByteBuffer
import java.nio.ByteOrder

fun main() {
    val head = byteArrayOf(79,112,117,115,72,101,97,100,1,2,0,0,0x80.toByte(),0xbb.toByte(),0,0,0,0,0)
    check(AudioWire.opusHead(head).contentEquals(head))
    check(AudioWire.opusHead("AOPUSHDR".toByteArray() + ByteArray(8) + head + ByteArray(16)).contentEquals(head))
    check(runCatching { AudioWire.opusHead(ByteArray(19)) }.isFailure)
    check(runCatching { AudioWire.opusHead(head.copyOf().apply { this[9] = 1 }) }.isFailure)
    check(runCatching { AudioWire.header(2, 65537, 0) }.isFailure)
    check(runCatching { AudioWire.header(2, 0, 0) }.isFailure)
    check(runCatching { AudioWire.header(4, 3, 0) }.isFailure)
    check(runCatching { AudioWire.header(2, 3, -1) }.isFailure)
    val header = ByteBuffer.wrap(AudioWire.header(2, 3840, 123456)).order(ByteOrder.LITTLE_ENDIAN)
    check(header.get().toInt() == 2 && header.get().toInt() == 0 && header.short.toInt() == 0)
    check(header.int == 3840 && header.long == 123456L && !header.hasRemaining())
    val config = ByteBuffer.wrap(AudioWire.config(head)).order(ByteOrder.LITTLE_ENDIAN)
    check(config.int == 48000 && config.short.toInt() == 2 && config.short.toInt() == 960 && config.short.toInt() == 19)
    check(ByteArray(19).also(config::get).contentEquals(head) && !config.hasRemaining())
    println("M8 JVM checks passed: Opus CSD, stereo mapping, audio framing, packet bounds, timestamps")
}
