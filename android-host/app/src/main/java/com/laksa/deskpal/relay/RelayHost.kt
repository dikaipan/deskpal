package com.laksa.deskpal.relay

import com.laksa.deskpal.tr
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.ConcurrentHashMap
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.X509TrustManager

/** The "deskpal-hp" code printed by `deskpal-relay enroll` (protocol/RELAY.md). Secret: never log it. */
class RelayCode(val host: String, val port: Int, val device: ByteArray, val key: ByteArray, val pin: ByteArray) {
    companion object {
        private const val PREFIX = "deskpal-hp"

        fun parse(text: String): RelayCode? {
            val parts = text.trim().split('/')
            if (parts.size != 6 || parts[0] != PREFIX) return null
            val host = parts[1]
            if (host.isEmpty() || host.length > 253 || !host.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' || it in ".-:_" }) return null
            val port = parts[2].toIntOrNull()?.takeIf { it in 1..65535 } ?: return null
            return RelayCode(host, port, unhex(parts[3], 16) ?: return null, unhex(parts[4], 32) ?: return null,
                unhex(parts[5], 32) ?: return null)
        }

        private fun unhex(text: String, size: Int): ByteArray? {
            if (text.length != size * 2 || !text.all { Character.digit(it, 16) >= 0 }) return null
            return ByteArray(size) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() }
        }
    }
}

/**
 * The phone's side of the internet relay (R7). Keeps one outgoing control connection registered
 * and, for every call, joins a new relay connection to Deskpal Link on loopback. The bytes inside
 * stay Deskpal Link's own end-to-end TLS. No Android classes, so R7Checks can run it on a PC.
 */
class RelayHost(
    private val code: RelayCode,
    private val localPort: (stream: Int) -> Int,
    private val status: (String) -> Unit,
    private val pingMillis: Long = 30_000,
) {
    @Volatile private var stopped = false
    private val sockets: MutableSet<Socket> = ConcurrentHashMap.newKeySet()
    private val loopbackPorts: MutableSet<Int> = ConcurrentHashMap.newKeySet()
    private val control = Thread(::run, "deskpal-relay")

    fun start() = control.start()

    /** Closes every connection. Writes TLS close_notify, so not on Android's main thread. */
    fun stop() {
        stopped = true
        control.interrupt()
        sockets.forEach { runCatching { it.close() } }
    }

    /** True when a connection accepted on loopback was opened by this relay bridge. */
    fun isRelayPeer(address: InetAddress?, port: Int): Boolean = address?.isLoopbackAddress == true && port in loopbackPorts

    private fun run() {
        var wait = 2_000L
        while (!stopped) {
            try {
                status(tr("Menghubungi server…", "Contacting the server…"))
                register { wait = 2_000L }
            } catch (e: Refused) {
                status(e.message!!)
                wait = 60_000L
            } catch (e: IOException) {
                if (!stopped) status(tr("Server tidak terjangkau; mencoba lagi. (${e.message})", "Server unreachable; retrying. (${e.message})"))
            }
            if (stopped) break
            try {
                Thread.sleep(wait)
            } catch (_: InterruptedException) {
                break
            }
            wait = minOf(wait * 2, 60_000L)
        }
    }

    private class Refused(message: String) : IOException(message)

    private fun register(registered: () -> Unit) {
        val socket = open(HOST)
        val output = socket.outputStream
        // A silent relay (dead mobile network) ends the read and re-registers.
        socket.soTimeout = (pingMillis * 3).toInt()
        val pinger = Thread({
            try {
                while (!stopped && !socket.isClosed) {
                    Thread.sleep(pingMillis)
                    synchronized(output) {
                        output.write(PING)
                        output.flush()
                    }
                }
            } catch (_: InterruptedException) {
            } catch (_: IOException) {
                runCatching { socket.close() }
            }
        }, "deskpal-relay-ping")
        try {
            registered()
            status(tr("Siap dihubungi dari internet", "Reachable from the internet"))
            pinger.start()
            val input = socket.inputStream
            while (!stopped) {
                when (input.readByte()) {
                    PONG -> Unit
                    OPEN -> {
                        val ticket = input.readExactly(16)
                        val stream = input.readByte()
                        Thread({ answer(ticket, stream) }, "deskpal-relay-pipe").start()
                    }
                    else -> throw IOException("unknown relay message")
                }
            }
        } finally {
            pinger.interrupt()
            drop(socket)
        }
    }

    private fun answer(ticket: ByteArray, stream: Int) {
        var remote: Socket? = null
        var local: Socket? = null
        var bridgePort = 0
        try {
            if (stream !in 1..3) return
            val relay = open(ACCEPT, ticket).also { remote = it }
            relay.soTimeout = 0
            val link = Socket().also { local = it; sockets.add(it) }
            link.connect(InetSocketAddress(InetAddress.getByName("127.0.0.1"), localPort(stream)), 5_000)
            link.tcpNoDelay = true
            // Recorded before any byte is forwarded, so LinkServer always sees the origin.
            bridgePort = link.localPort
            loopbackPorts.add(bridgePort)
            val up = Thread({ forward(link.inputStream, relay.outputStream, link, relay) }, "deskpal-relay-up")
            up.start()
            forward(relay.inputStream, link.outputStream, link, relay)
            up.join()
        } catch (_: IOException) {
        } catch (_: InterruptedException) {
        } finally {
            remote?.let(::drop)
            local?.let(::drop)
            loopbackPorts.remove(bridgePort)
        }
    }

    /** Copies until either side ends, then closes both so the other direction ends too. */
    private fun forward(from: InputStream, to: OutputStream, a: Socket, b: Socket) {
        try {
            val buffer = ByteArray(16 * 1024)
            while (true) {
                val n = from.read(buffer)
                if (n < 0) break
                to.write(buffer, 0, n)
                to.flush()
            }
        } catch (_: IOException) {
        } finally {
            runCatching { a.close() }
            runCatching { b.close() }
        }
    }

    /** TLS 1.3 to the relay with its certificate pinned, hello, and the status byte. */
    private fun open(role: Int, extra: ByteArray = ByteArray(0)): SSLSocket {
        val context = SSLContext.getInstance("TLSv1.3")
        context.init(null, arrayOf(PinnedRelay(code.pin)), null)
        val tcp = Socket()
        sockets.add(tcp)
        var socket: SSLSocket? = null
        try {
            tcp.connect(InetSocketAddress(code.host, code.port), 10_000)
            tcp.tcpNoDelay = true
            tcp.soTimeout = 15_000
            val tls = context.socketFactory.createSocket(tcp, code.host, code.port, true) as SSLSocket
            socket = tls
            sockets.add(tls)
            sockets.remove(tcp)
            if (stopped) throw IOException("stopped")
            tls.enabledProtocols = arrayOf("TLSv1.3")
            tls.startHandshake()
            val hello = byteArrayOf('L'.code.toByte(), 'L'.code.toByte(), 'R'.code.toByte(), 'Y'.code.toByte(), 1, role.toByte(), 0, 0) +
                code.device + code.key + extra
            tls.outputStream.write(hello)
            tls.outputStream.flush()
            when (val answer = tls.inputStream.readByte()) {
                0 -> return tls
                1 -> throw Refused(tr("Kode ditolak server. Akses mungkin sudah dicabut.", "The server rejected the code. Access may have been revoked."))
                3 -> throw Refused(tr("Server membatasi sambungan; mencoba lagi nanti.", "The server is limiting connections; retrying later."))
                else -> throw IOException("relay status $answer")
            }
        } catch (e: IOException) {
            drop(socket ?: tcp)
            throw e
        }
    }

    private fun drop(socket: Socket) {
        runCatching { socket.close() }
        sockets.remove(socket)
    }

    private fun InputStream.readByte(): Int = read().also { if (it < 0) throw IOException("connection closed") }

    private fun InputStream.readExactly(size: Int): ByteArray {
        val out = ByteArray(size)
        var at = 0
        while (at < size) {
            val n = read(out, at, size - at)
            if (n < 0) throw IOException("connection closed")
            at += n
        }
        return out
    }

    /** Only the exact certificate named in the code; no certificate authorities involved. */
    private class PinnedRelay(private val pin: ByteArray) : X509TrustManager {
        override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
            val leaf = chain?.firstOrNull() ?: throw CertificateException("no relay certificate")
            if (!MessageDigest.getInstance("SHA-256").digest(leaf.encoded).contentEquals(pin)) {
                throw CertificateException("relay certificate does not match the code")
            }
        }
        override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) =
            throw CertificateException("client role only")
        override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
    }

    private companion object {
        const val HOST = 1
        const val ACCEPT = 3
        const val PING = 1
        const val PONG = 2
        const val OPEN = 3
    }
}
