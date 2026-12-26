package com.laksa.deskpal.link

import com.laksa.deskpal.tr
import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import java.io.DataInputStream
import java.io.OutputStream
import java.net.Socket
import java.util.concurrent.atomic.AtomicBoolean

/** Receives one file on a dedicated socket. Only a complete file is published in Downloads. */
class FileInbox(private val context: Context) {
    private val busy = AtomicBoolean(false)
    private val socketLock = Any()
    private var closed = false
    private var current: Socket? = null

    fun receive(socket: Socket) {
        if (!busy.compareAndSet(false, true)) { socket.close(); return }
        var uri: Uri? = null
        try {
            synchronized(socketLock) {
                check(!closed) { "session closed" }
                current = socket
            }
            socket.soTimeout = 15000
            val input = DataInputStream(socket.getInputStream())
            val output = socket.getOutputStream()
            val nameSize = (input.readUnsignedByte() or (input.readUnsignedByte() shl 8))
            require(nameSize in 1..240) { "invalid filename length" }
            val nameBytes = ByteArray(nameSize).also { input.readFully(it) }
            val name = nameBytes.toString(Charsets.UTF_8)
            require(TransferRules.validName(name)) { "invalid filename" }
            val sizeBytes = ByteArray(8).also { input.readFully(it) }
            val size = LinkProtocol.buffer(8).put(sizeBytes).also { it.flip() }.long
            require(size in 0..LinkProtocol.MAX_FILE_SIZE) { "file exceeds 2 GiB" }
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, name)
                put(MediaStore.Downloads.MIME_TYPE, "application/octet-stream")
                put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
                put(MediaStore.Downloads.IS_PENDING, 1)
            }
            uri = requireNotNull(context.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values))
            addPending(context, uri)
            val destination = requireNotNull(context.contentResolver.openOutputStream(uri))
            destination.use { file ->
                reply(output, true, tr("Siap", "Ready"))
                var received = 0L
                var lastPercent = -1L
                val data = ByteArray(LinkProtocol.FILE_CHUNK)
                val header = ByteArray(4)
                while (true) {
                    input.readFully(header)
                    val count = LinkProtocol.buffer(4).put(header).also { it.flip() }.int
                    if (count == 0) break
                    TransferRules.checkChunk(count, size - received)
                    input.readFully(data, 0, count)
                    file.write(data, 0, count)
                    received += count
                    val percent = if (size == 0L) 0 else received * 100 / size
                    if (percent != lastPercent) {
                        ExchangeState.file("$name: $percent%")
                        lastPercent = percent
                    }
                }
                TransferRules.checkComplete(received, size)
                file.flush()
            }
            val complete = ContentValues().apply {
                put(MediaStore.Downloads.IS_PENDING, 0)
            }
            check(context.contentResolver.update(uri, complete, null, null) == 1) { "cannot publish file" }
            val completed = uri
            uri = null
            removePending(context, completed)
            ExchangeState.file(tr("Tersimpan di Download: $name", "Saved in Download: $name"))
            reply(output, true, tr("Tersimpan di Download: $name", "Saved in Download: $name"))
        } catch (e: Exception) {
            ExchangeState.file(tr("Pengiriman gagal: ${e.message.orEmpty().take(120)}", "Transfer failed: ${e.message.orEmpty().take(120)}"))
            runCatching { reply(socket.getOutputStream(), false, e.message.orEmpty().take(160)) }
        } finally {
            val partial = uri
            if (partial != null) {
                val deleted = runCatching { context.contentResolver.delete(partial, null, null) }.isSuccess
                if (deleted) removePending(context, partial)
            }
            runCatching { socket.close() }
            synchronized(socketLock) { current = null }
            busy.set(false)
        }
    }

    fun close() {
        synchronized(socketLock) {
            closed = true
            runCatching { current?.close() }
        }
    }

    companion object {
        private fun pending(context: Context) = context.getSharedPreferences("pending_download", Context.MODE_PRIVATE)
        @Synchronized private fun addPending(context: Context, uri: Uri) {
            val entries = pending(context).getStringSet("uris", emptySet()).orEmpty().toMutableSet()
            entries.add(uri.toString())
            check(pending(context).edit().putStringSet("uris", entries).commit()) { "cannot record pending file" }
        }
        @Synchronized private fun removePending(context: Context, uri: Uri) {
            val entries = pending(context).getStringSet("uris", emptySet()).orEmpty().toMutableSet()
            entries.remove(uri.toString())
            pending(context).edit().putStringSet("uris", entries).commit()
        }
        fun cleanup(context: Context) {
            pending(context).getStringSet("uris", emptySet()).orEmpty().toSet().forEach { value ->
                // Check pending state: a crash after publication must not delete a complete user file.
                val uri = Uri.parse(value)
                runCatching {
                    context.contentResolver.query(uri, arrayOf(MediaStore.Downloads.IS_PENDING), null, null, null)?.use {
                        if (it.moveToFirst() && it.getInt(0) == 1) context.contentResolver.delete(uri, null, null)
                    }
                }.onSuccess { removePending(context, uri) }
            }
        }
        private fun reply(output: OutputStream, success: Boolean, message: String) {
            output.write(LinkProtocol.buffer(1 + linkStringSize(message)).put(if (success) 1.toByte() else 0.toByte())
                .putLinkString(message).array())
            output.flush()
        }
    }
}
