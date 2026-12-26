package com.laksa.deskpal.link

import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

private fun awaitCondition(message: String, condition: () -> Boolean) {
    val deadline = System.nanoTime() + 5_000_000_000L
    while (!condition() && System.nanoTime() < deadline) Thread.sleep(10)
    check(condition()) { message }
}

fun main() {
    // Messages are asserted in Indonesian, whatever the build machine speaks.
    java.util.Locale.setDefault(java.util.Locale.forLanguageTag("id"))
    listOf("../secret", "a/b", "a\\b", ".", "..", "", "\u0000bad", "é".repeat(121)).forEach {
        check(!TransferRules.validName(it)) { "accepted unsafe filename" }
    }
    check(TransferRules.validName("laporan-é-你好.txt"))
    check(TransferRules.validName("test.txt"))
    check(runCatching { TransferRules.checkChunk(65537, 100000) }.isFailure)
    check(runCatching { TransferRules.checkChunk(-1, 100000) }.isFailure)
    check(runCatching { TransferRules.checkChunk(10, 9) }.isFailure)
    check(runCatching { TransferRules.checkComplete(99, 100) }.isFailure)
    TransferRules.checkComplete(0, 0)
    TransferRules.checkChunk(65536, 65536)

    val clipboard = AtomicReference<String?>("existing private text")
    val allowed = AtomicBoolean(false)
    val sends = CopyOnWriteArrayList<Pair<Int, ByteArray>>()
    val engine = ClipboardSync(clipboard::get, clipboard::set, allowed::get, {}, { type, payload -> sends.add(type to payload) })
    try {
        engine.start()
        engine.request(true)
        awaitCondition("missing disabled state") { sends.any { it.first == LinkProtocol.CLIPBOARD_STATE && it.second[0] == 0.toByte() } }
        allowed.set(true)
        awaitCondition("missing enabled state") { sends.any { it.first == LinkProtocol.CLIPBOARD_STATE && it.second[0] == 1.toByte() } }
        check(sends.none { it.first == LinkProtocol.CLIPBOARD_TEXT }) { "sent clipboard from before activation" }
        clipboard.set("copy é 你好 😀")
        awaitCondition("phone copy not sent") { sends.any { it.first == LinkProtocol.CLIPBOARD_TEXT } }
        val textCount = sends.count { it.first == LinkProtocol.CLIPBOARD_TEXT }
        clipboard.set(null) // inaccessible/non-text/temporary input clipboard must not reset deduplication
        Thread.sleep(550)
        clipboard.set("copy é 你好 😀")
        Thread.sleep(550)
        check(sends.count { it.first == LinkProtocol.CLIPBOARD_TEXT } == textCount) { "temporary clipboard access caused echo" }
        engine.receive("from Windows")
        awaitCondition("Windows copy not applied") { clipboard.get() == "from Windows" }
        Thread.sleep(550)
        check(sends.count { it.first == LinkProtocol.CLIPBOARD_TEXT } == textCount) { "clipboard echoed" }
        check(runCatching { engine.receive("x".repeat(60001)) }.isFailure)
        allowed.set(false)
        awaitCondition("HP disable not reported") { sends.last().first == LinkProtocol.CLIPBOARD_STATE && sends.last().second[0] == 0.toByte() }
        engine.receive("must not overwrite")
        Thread.sleep(550)
        check(clipboard.get() == "from Windows") { "disabled clipboard changed" }
    } finally { engine.close() }

    val failures = CopyOnWriteArrayList<String>()
    val unsupported = ClipboardSync({ error("unsupported hidden API") }, {}, { true }, failures::add, { _, _ -> })
    try {
        unsupported.request(true)
        unsupported.start()
        awaitCondition("missing compatibility fallback") { failures.any { "tidak tersedia" in it } }
    } finally { unsupported.close() }
    println("M7 JVM checks passed: names, chunk bounds, truncation, clipboard opt-in, Unicode, no echo, disable, API failure")
}
