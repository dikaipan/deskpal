package com.laksa.deskpal.adb

import java.io.Closeable
import java.io.DataInputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Minimal ADB-over-TLS client (Wireless debugging) to this phone's own adbd: connect, upgrade to
 * TLS (A_STLS), then run one-shot `shell:` commands. Only what Deskpal Starter needs.
 */
class AdbConnection private constructor(
    private val socket: Socket,
    private val input: InputStream,
    private val output: OutputStream,
) : Closeable {

    private class Message(val command: Int, val arg0: Int, val arg1: Int, val data: ByteArray)

    private var nextLocalId = 1

    /** Runs `shell:<command>` and returns its combined output once adbd closes the stream. */
    fun shell(command: String, timeoutMs: Int = 15_000): String {
        socket.soTimeout = timeoutMs
        val localId = nextLocalId++
        send(A_OPEN, localId, 0, (SHELL_PREFIX + command).toByteArray() + 0)
        var remoteId = 0
        val out = java.io.ByteArrayOutputStream()
        while (true) {
            val msg = read()
            when (msg.command) {
                A_OKAY -> remoteId = msg.arg0
                A_WRTE -> {
                    out.write(msg.data)
                    send(A_OKAY, localId, msg.arg0, ByteArray(0))
                }
                A_CLSE -> {
                    if (remoteId != 0 || msg.arg0 != 0) send(A_CLSE, localId, msg.arg0, ByteArray(0))
                    return out.toString(Charsets.UTF_8)
                }
                else -> Unit
            }
        }
    }

    override fun close() {
        runCatching { socket.close() }
    }

    private fun send(command: Int, arg0: Int, arg1: Int, data: ByteArray) {
        val header = ByteBuffer.allocate(HEADER_SIZE).order(ByteOrder.LITTLE_ENDIAN)
            .putInt(command).putInt(arg0).putInt(arg1)
            .putInt(data.size).putInt(0).putInt(command.inv())
        output.write(header.array())
        output.write(data)
        output.flush()
    }

    private fun read(): Message = readMessage(input)

    companion object {
        const val A_SYNC = 0x434e5953
        const val A_CNXN = 0x4e584e43
        const val A_STLS = 0x534c5453
        const val A_OPEN = 0x4e45504f
        const val A_OKAY = 0x59414b4f
        const val A_WRTE = 0x45545257
        const val A_CLSE = 0x45534c43
        const val A_AUTH = 0x48545541

        private const val HEADER_SIZE = 24
        private const val A_VERSION_SKIP_CHECKSUM = 0x01000001
        private const val A_STLS_VERSION = 0x01000000
        private const val MAX_DATA = 256 * 1024
        private const val SHELL_PREFIX = "shell:"
        private const val CONNECT_TIMEOUT_MS = 5_000

        private fun readMessage(input: InputStream): Message {
            val din = DataInputStream(input)
            val raw = ByteArray(HEADER_SIZE)
            din.readFully(raw)
            val h = ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN)
            val command = h.getInt()
            val arg0 = h.getInt()
            val arg1 = h.getInt()
            val length = h.getInt()
            if (length < 0 || length > MAX_DATA * 4) throw IOException("Ukuran paket ADB tidak wajar: $length")
            val data = ByteArray(length)
            din.readFully(data)
            return Message(command, arg0, arg1, data)
        }

        /** Connects to [host]:[port] (an adbd TLS port), authenticates with [key] and returns the session. */
        fun connect(host: String, port: Int, key: AdbKey): AdbConnection {
            val plain = Socket()
            try {
                plain.connect(InetSocketAddress(host, port), CONNECT_TIMEOUT_MS)
                plain.soTimeout = 10_000
                plain.tcpNoDelay = true

                fun sendPlain(command: Int, arg0: Int, arg1: Int, data: ByteArray) {
                    val header = ByteBuffer.allocate(HEADER_SIZE).order(ByteOrder.LITTLE_ENDIAN)
                        .putInt(command).putInt(arg0).putInt(arg1)
                        .putInt(data.size).putInt(0).putInt(command.inv())
                    plain.getOutputStream().write(header.array() + data)
                    plain.getOutputStream().flush()
                }

                sendPlain(A_CNXN, A_VERSION_SKIP_CHECKSUM, MAX_DATA, "host::\u0000".toByteArray())
                val first = readMessage(plain.getInputStream())
                if (first.command != A_STLS) {
                    throw IOException("adbd tidak meminta TLS (perintah 0x${first.command.toString(16)}); Wireless debugging belum dipasangkan?")
                }
                sendPlain(A_STLS, A_STLS_VERSION, 0, ByteArray(0))

                val tls = AdbTls.handshake(plain, key)
                val connection = AdbConnection(tls, tls.inputStream, tls.outputStream.buffered())
                // adbd answers the handshake with its own CNXN.
                var msg = connection.read()
                while (msg.command != A_CNXN) {
                    if (msg.command == A_AUTH) throw IOException("adbd meminta AUTH RSA: kunci belum terpasang/dipasangkan")
                    msg = connection.read()
                }
                return connection
            } catch (e: Exception) {
                runCatching { plain.close() }
                throw e
            }
        }
    }
}
