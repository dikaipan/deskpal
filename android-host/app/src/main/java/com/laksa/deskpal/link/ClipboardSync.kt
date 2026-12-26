package com.laksa.deskpal.link

import com.laksa.deskpal.tr
import java.util.concurrent.ArrayBlockingQueue

/** Polls from one worker; no Binder or network I/O on the Compose thread. */
class ClipboardSync(
    private val read: () -> String?,
    private val write: (String) -> Unit,
    private val isAllowed: () -> Boolean,
    private val status: (String) -> Unit,
    private val send: (Int, ByteArray) -> Unit,
) {
    @Volatile private var requested: Boolean? = null
    @Volatile private var closed = false
    @Volatile private var active = false
    private var last: String? = null
    private var failed = false
    private val incoming = ArrayBlockingQueue<String>(8)
    private val worker = Thread(::loop, "deskpal-clipboard")
    fun start() = worker.start()
    fun request(value: Boolean) { requested = value }
    fun receive(text: String) {
        require(text.toByteArray(Charsets.UTF_8).size <= LinkProtocol.MAX_CLIPBOARD)
        if (active && isAllowed()) {
            if (!incoming.offer(text)) { incoming.clear(); incoming.offer(text) }
        }
    }
    private fun state(enabled: Boolean, message: String) {
        status(message)
        send(LinkProtocol.CLIPBOARD_STATE,
            LinkProtocol.buffer(1 + linkStringSize(message)).put(if (enabled) 1.toByte() else 0.toByte()).putLinkString(message).array())
    }
    private fun loop() {
        var previousRequest: Boolean? = null
        var previousAllowed = false
        while (!closed) {
            try {
                val req = requested
                val allowed = isAllowed()
                if (req != previousRequest || allowed != previousAllowed) {
                    failed = false
                    previousRequest = req
                    previousAllowed = allowed
                    active = req == true && allowed
                    incoming.clear()
                    last = if (active) read() else null // baseline: never send pre-existing content
                    if (req != null) state(active, if (active) tr("Clipboard dua arah aktif", "Two-way clipboard on") else tr("Clipboard nonaktif; aktifkan di HP dan Windows", "Clipboard off; turn it on on the phone and Windows"))
                }
                if (active && !failed) {
                    var text = incoming.poll()
                    while (text != null) {
                        if (isAllowed() && requested == true) {
                            write(text)
                            last = text
                        }
                        text = incoming.poll()
                    }
                    val current = read()
                    if (current != null && current != last) {
                        last = current
                        if (current.toByteArray(Charsets.UTF_8).size <= LinkProtocol.MAX_CLIPBOARD) {
                            send(LinkProtocol.CLIPBOARD_TEXT, LinkProtocol.buffer(linkStringSize(current)).putLinkString(current).array())
                        }
                    }
                }
                Thread.sleep(500)
            } catch (_: InterruptedException) { return }
            catch (e: Exception) {
                active = false
                failed = true
                state(false, tr("Clipboard tidak tersedia: ${e.message.orEmpty().take(160)}", "Clipboard unavailable: ${e.message.orEmpty().take(160)}"))
                try { Thread.sleep(500) } catch (_: InterruptedException) { return }
            }
        }
    }
    fun close() {
        closed = true
        active = false
        incoming.clear()
        worker.interrupt()
        status(tr("Clipboard nonaktif", "Clipboard off"))
    }
}
