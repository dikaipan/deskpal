package com.laksa.deskpal.link

import com.laksa.deskpal.tr
import android.content.Context
import android.os.Build
import android.provider.Settings
import android.util.Log
import com.laksa.deskpal.BuildConfig
import com.laksa.deskpal.host.HostService
import com.laksa.deskpal.mirror.HostMode
import com.laksa.deskpal.mirror.MirrorMapping
import com.laksa.deskpal.mirror.MirrorSession
import com.laksa.deskpal.link.security.LinkIdentity
import com.laksa.deskpal.link.security.LinkTls
import com.laksa.deskpal.link.security.PairingCode
import com.laksa.deskpal.link.security.TrustStore
import com.laksa.deskpal.link.security.toHex
import com.laksa.deskpal.privileged.PrivilegedConnection
import com.laksa.deskpal.privileged.PrivilegedStatus
import com.laksa.deskpal.relay.RemoteInternet
import com.laksa.deskpal.tv.TvDesktop
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.DataInputStream
import java.io.EOFException
import java.io.IOException
import java.io.OutputStream
import java.net.Inet4Address
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketTimeoutException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import java.util.concurrent.atomic.AtomicBoolean
import javax.net.ssl.SSLException
import javax.net.ssl.SSLSocket

sealed interface LinkState {
    data object Stopped : LinkState
    data class Listening(
        val addresses: List<String>,
        val secure: Boolean,
        val phoneName: String = "",
        val fingerprintHex: String = "",
        val client: String? = null,
        val recovering: Boolean = false,
    ) : LinkState
    data class Failed(val message: String) : LinkState
}

/**
 * Deskpal Link server (protocol/PROTOCOL.md v1, ADR-009).
 *
 * Normal mode: TLS 1.3 with client certificates on the control and video ports, a DNS-SD
 * advertisement, and pairing for laptops that are not trusted yet. Runs whenever HostService runs.
 *
 * Debug builds can instead run without TLS after the explicit "--insecure-dev" opt-in
 * (CLAUDE.md); release builds refuse it.
 */
object LinkServer {
    private const val TAG = "DeskpalLinkServer"
    private const val HANDSHAKE_TIMEOUT_MS = 10_000
    const val PAIRING_TIMEOUT_MS = 60_000L

    private val _state = MutableStateFlow<LinkState>(LinkState.Stopped)
    val state: StateFlow<LinkState> = _state.asStateFlow()

    private lateinit var appContext: Context
    private var controlServer: ServerSocket? = null
    private var videoServer: ServerSocket? = null
    private var audioServer: ServerSocket? = null
    private var secure = true
    @Volatile private var session: HostSession? = null
    @Volatile private var sessionSocket: Socket? = null
    private val pairing = AtomicBoolean(false)

    /** Encrypted server with pairing; the normal mode. No-op when a server (either kind) already runs. */
    @Synchronized
    fun startSecure(context: Context) {
        if (controlServer == null) start(context, insecureDev = false)
    }

    @Synchronized
    fun start(context: Context, insecureDev: Boolean) {
        appContext = context.applicationContext
        if (controlServer != null) {
            if (secure == !insecureDev) return
            stop() // switching between secure and --insecure-dev
        }
        if (insecureDev && !BuildConfig.DEBUG) {
            _state.value = LinkState.Failed("Koneksi tanpa TLS hanya untuk build debug dengan --insecure-dev")
            return
        }
        secure = !insecureDev
        ExchangeState.init(appContext)
        HostMode.init(appContext)
        RemoteInternet.init(appContext)
        com.laksa.deskpal.audio.AudioState.init(appContext)
        FileInbox.cleanup(appContext)
        TrustStore.init(appContext)
        TrustStore.onRevoked = ::dropRevoked
        val phoneName = phoneName()
        var fingerprint = ""
        try {
            if (secure) {
                val identity = LinkIdentity.get()
                fingerprint = identity.fingerprintHex
                controlServer = LinkTls.serverSocket(LinkProtocol.PORT_CONTROL, identity)
                videoServer = LinkTls.serverSocket(LinkProtocol.PORT_VIDEO, identity)
            } else {
                controlServer = plainServer(LinkProtocol.PORT_CONTROL)
                videoServer = plainServer(LinkProtocol.PORT_VIDEO)
            }
        } catch (e: Exception) {
            closeServers()
            Log.e(TAG, "server not started", e)
            _state.value = LinkState.Failed(tr("Port tidak bisa dibuka: ${e.message}", "The port could not open: ${e.message}"))
            return
        }
        // Optional audio must not prevent discovery or desktop connections when its port is busy.
        audioServer = runCatching {
            if (secure) LinkTls.serverSocket(LinkProtocol.PORT_AUDIO, LinkIdentity.get())
            else plainServer(LinkProtocol.PORT_AUDIO)
        }.onFailure {
            com.laksa.deskpal.audio.AudioState.status("Port audio tidak tersedia: ${it.message}")
        }.getOrNull()
        Thread({ acceptLoop(controlServer!!, ::handleControl) }, "deskpal-link-control").start()
        Thread({ acceptLoop(videoServer!!, ::handleVideo) }, "deskpal-link-video").start()
        audioServer?.let { server -> Thread({ acceptLoop(server, ::handleAudio) }, "deskpal-link-audio").start() }
        if (secure) LinkDiscovery.register(appContext, phoneName, fingerprint)
        _state.value = LinkState.Listening(localAddresses(), secure, phoneName, fingerprint)
        RemoteInternet.serving(secure)
        if (secure) {
            Log.i(TAG, "listening with TLS on ${LinkProtocol.PORT_CONTROL}/${LinkProtocol.PORT_VIDEO}")
        } else {
            Log.w(TAG, "listening WITHOUT TLS (--insecure-dev) on ${LinkProtocol.PORT_CONTROL}/${LinkProtocol.PORT_VIDEO}")
            // The dev server is started from the UI; keep the service (Wi-Fi lock, daemon) alive too.
            HostService.start(appContext)
        }
    }

    @Synchronized
    fun stop() {
        LinkDiscovery.unregister()
        RemoteInternet.serving(false)
        closeServers()
        // Closing the control socket ends its handler, which closes the session. Off the caller's
        // thread: TLS close writes close_notify, and stop() is called from the UI.
        val socket = sessionSocket
        val ending = session
        session = null
        sessionSocket = null
        if (ending != null) Thread({ ending.close() }, "deskpal-session-stop").start()
        if (socket != null) Thread({ runCatching { socket.close() } }, "deskpal-link-stop").start()
        _state.value = LinkState.Stopped
    }

    private fun closeServers() {
        runCatching { controlServer?.close() }
        runCatching { videoServer?.close() }
        runCatching { audioServer?.close() }
        controlServer = null
        videoServer = null
        audioServer = null
    }

    private fun plainServer(port: Int) = ServerSocket().apply {
        reuseAddress = true
        bind(InetSocketAddress(port))
    }

    private fun acceptLoop(server: ServerSocket, handler: (Socket) -> Unit) {
        while (!server.isClosed) {
            val socket = try {
                server.accept()
            } catch (_: IOException) {
                break
            }
            socket.tcpNoDelay = true
            Thread({ handler(socket) }, "deskpal-link-conn").start()
        }
    }

    /** TLS handshake on an accepted socket; null for plain (--insecure-dev) sockets. */
    private fun clientFingerprint(socket: Socket): String? =
        (socket as? SSLSocket)?.let { LinkTls.handshake(it, HANDSHAKE_TIMEOUT_MS).toHex() }

    private fun handleControl(socket: Socket) {
        var mine: HostSession? = null
        var keepForResume = false
        var resumed = false
        try {
            val fingerprint = clientFingerprint(socket)
            socket.soTimeout = HANDSHAKE_TIMEOUT_MS
            val input = DataInputStream(BufferedInputStream(socket.getInputStream()))
            val output = BufferedOutputStream(socket.getOutputStream())
            val hello = input.readControlMessage()
            if (hello.type != LinkProtocol.HELLO) throw IOException("expected HELLO, got ${hello.type}")
            val p = hello.payload
            val magic = p.int
            val version = p.short.toInt()
            p.short
            val clientName = p.getLinkString().take(64)
            val launch = if (p.hasRemaining()) p.getLinkString() else ""
            // Frame rate the client wants (its monitor refresh or a user setting); 0 = no preference.
            val requestedFps = if (p.remaining() >= 2) p.short.toInt() and 0xFFFF else 0
            // v1 flags; bit 0: the laptop does not trust this phone yet and needs pairing too.
            val helloFlags = if (p.hasRemaining()) p.get().toInt() and 0xff else 0
            val laptopWantsPairing = helloFlags and LinkProtocol.HELLO_FLAG_PAIR != 0
            val requestedSession = if (p.remaining() >= 4) p.int else 0
            if (magic != LinkProtocol.MAGIC || version != LinkProtocol.VERSION) {
                sendError(output, LinkProtocol.ERROR_VERSION, "unsupported protocol (magic=${magic.toString(16)} v=$version)")
                return
            }
            if ((session != null || TvDesktop.active) && requestedSession == 0) {
                sendError(output, LinkProtocol.ERROR_BUSY, "another client is connected")
                return
            }
            val remote = RemoteInternet.isRelayPeer(socket.inetAddress, socket.port)
            if (fingerprint != null) {
                val trusted = TrustStore.find(fingerprint)
                if (requestedSession != 0 && (trusted == null || laptopWantsPairing)) {
                    sendError(output, LinkProtocol.ERROR_SESSION_GONE, "resume requires the trusted laptop")
                    return
                }
                if (trusted != null && !laptopWantsPairing) {
                    TrustStore.touch(fingerprint, clientName)
                } else if (remote) {
                    // Strangers on the internet must never make the phone show a pairing prompt.
                    sendError(output, LinkProtocol.ERROR_PAIRING_REJECTED, "pairing only on the local network")
                    return
                } else if (!pair(socket, input, output, fingerprint, clientName)) {
                    return
                }
            }
            val service = (PrivilegedConnection.status.value as? PrivilegedStatus.Connected)?.service
            val mirror = MirrorMapping.wantsMirror(helloFlags, HostMode.mode.value == HostMode.MIRROR)
            if (service == null && (if (requestedSession == 0) !mirror else session is LinkSession)) {
                sendError(output, LinkProtocol.ERROR_SESSION, "privileged process not connected")
                return
            }
            synchronized(this) {
                if (requestedSession != 0) {
                    val old = session
                    when (resumeDecision(old?.lease, old?.id, sessionSocket != null, fingerprint, requestedSession,
                            android.os.SystemClock.elapsedRealtime())) {
                        ResumeDecision.ACCEPT -> Unit
                        ResumeDecision.STILL_CONNECTED -> {
                            sendError(output, LinkProtocol.ERROR_SESSION, "session still connected")
                            return
                        }
                        ResumeDecision.GONE -> {
                            sendError(output, LinkProtocol.ERROR_SESSION_GONE, "session no longer exists")
                            return
                        }
                    }
                    checkNotNull(old).resumeConnection()
                    old.lease.attached()
                    mine = old
                    resumed = true
                } else if (session != null) {
                    sendError(output, LinkProtocol.ERROR_BUSY, "another client is connected")
                    return
                } else {
                    val resumable = helloFlags and LinkProtocol.HELLO_FLAG_RESUME != 0 && fingerprint != null &&
                        TrustStore.find(fingerprint) != null
                    mine = if (mirror) {
                        MirrorSession(appContext, service, clientName, requestedFps, fingerprint, resumable, remote)
                    } else {
                        LinkSession(appContext, service!!, clientName, requestedFps, fingerprint, resumable, remote)
                    }
                }
                session = mine
                sessionSocket = socket
            }
            socket.soTimeout = 5000
            val s = mine!!
            try {
                if (!resumed) s.start(launch)
            } catch (e: Exception) {
                Log.e(TAG, "session start failed", e)
                sendError(output, LinkProtocol.ERROR_SESSION, "${e.javaClass.simpleName}: ${e.message}")
                return
            }
            keepForResume = s.resumable
            send(output,
                LinkProtocol.WELCOME,
                LinkProtocol.buffer(4 + 2 + 2 + 2 + 1 + 1 + 8 + 2 + 4)
                    .putInt(s.id)
                    .putShort(s.width.toShort()).putShort(s.height.toShort()).putShort(s.dpi.toShort())
                    .put(LinkProtocol.CODEC_H264.toByte()).put(0)
                    .putLong(LinkProtocol.hostTimeUs())
                    .putShort(s.fps.toShort())
                    .putInt(if (audioServer != null) s.capabilities else s.capabilities and 4.inv())
                    .array(),
            )
            s.activateControl(output)
            setClient("$clientName (${if (remote) tr("lewat internet", "over the internet") else socket.inetAddress.hostAddress})")
            com.laksa.deskpal.ui.RatePrompt.connected(appContext)
            Log.i(TAG, "client '$clientName' connected from ${socket.remoteSocketAddress}, session ${s.id}")
            while (true) {
                val message = input.readControlMessage()
                if (message.type == LinkProtocol.GOODBYE) { keepForResume = false; break }
                s.handle(message)
            }
        } catch (_: EOFException) {
            Log.i(TAG, "control connection closed")
        } catch (e: SSLException) {
            Log.i(TAG, "TLS failed from ${socket.remoteSocketAddress}: ${e.message}")
        } catch (e: IOException) {
            Log.i(TAG, "control connection error: ${e.message}")
        } catch (e: RuntimeException) {
            Log.w(TAG, "bad control message", e)
        } finally {
            mine?.let { s ->
                synchronized(this) {
                    if (session === s && sessionSocket === socket) {
                        sessionSocket = null
                        if (keepForResume && controlServer != null && s.clientFingerprint?.let(TrustStore::find) != null &&
                            s.lease.suspend(android.os.SystemClock.elapsedRealtime())) {
                            s.suspendConnection()
                            setClient(tr("Koneksi terputus; menunggu laptop hingga 5 menit", "Connection lost; waiting up to 5 minutes for the laptop"), recovering = true)
                            Thread({
                                Thread.sleep(300000)
                                synchronized(this) {
                                    if (session === s && sessionSocket == null && s.lease.expired(android.os.SystemClock.elapsedRealtime())) {
                                        session = null
                                        s.close()
                                        setClient(null)
                                    }
                                }
                            }, "deskpal-session-grace").start()
                        } else {
                            session = null
                            s.close()
                            setClient(null)
                        }
                    }
                }
            }
            runCatching { socket.close() }
        }
    }

    /**
     * Numeric comparison with a nonce commitment (ADR-009, PROTOCOL.md "Pairing"). Returns true
     * when both people agreed; on false the client has already been told why.
     */
    private fun pair(socket: Socket, input: DataInputStream, output: OutputStream, clientFpHex: String, clientName: String): Boolean {
        if (!pairing.compareAndSet(false, true)) {
            sendError(output, LinkProtocol.ERROR_PAIRING_BUSY, "another laptop is pairing")
            return false
        }
        var request: PairingRequest? = null
        try {
            val hostFp = LinkIdentity.get().fingerprint
            val clientFp = hexToBytes(clientFpHex)
            val hostNonce = PairingCode.nonce()
            val phoneName = phoneName()
            send(
                output,
                LinkProtocol.PAIRING_REQUIRED,
                LinkProtocol.buffer(linkStringSize(phoneName) + 32)
                    .putLinkString(phoneName)
                    .put(PairingCode.commitment(hostFp, clientFp, hostNonce))
                    .array(),
            )
            socket.soTimeout = PAIRING_TIMEOUT_MS.toInt()
            val nonceMessage = input.readControlMessage()
            if (nonceMessage.type != LinkProtocol.PAIR_NONCE || nonceMessage.payload.remaining() != PairingCode.NONCE_SIZE) {
                throw IOException("expected PAIR_NONCE")
            }
            val clientNonce = ByteArray(PairingCode.NONCE_SIZE).also { nonceMessage.payload.get(it) }
            send(output, LinkProtocol.PAIR_REVEAL, hostNonce)
            val code = PairingCode.code(hostFp, clientFp, hostNonce, clientNonce)
            val deadline = System.currentTimeMillis() + PAIRING_TIMEOUT_MS
            val r = PairingManager.request(appContext, clientName, code, PAIRING_TIMEOUT_MS)
            request = r
            // A "Reject" on the phone must reach the laptop even while it still shows its dialog.
            val laptopAnswered = AtomicBoolean(false)
            r.decision.thenAcceptAsync { d -> // async: decisions arrive on the main thread
                if (d == PairingDecision.REJECT && !laptopAnswered.get()) {
                    sendError(output, LinkProtocol.ERROR_PAIRING_REJECTED, "rejected on the phone")
                    runCatching { socket.close() }
                }
            }
            val confirm = input.readControlMessage()
            if (confirm.type != LinkProtocol.PAIR_CONFIRM) throw IOException("expected PAIR_CONFIRM")
            if (confirm.payload.get().toInt() != 1) {
                laptopAnswered.set(true)
                Log.i(TAG, "pairing: the laptop said the codes differ")
                return false
            }
            val decision = try {
                r.decision.get(maxOf(1, deadline - System.currentTimeMillis()), TimeUnit.MILLISECONDS)
            } catch (_: TimeoutException) {
                laptopAnswered.set(true)
                sendError(output, LinkProtocol.ERROR_PAIRING_TIMEOUT, "no answer on the phone")
                return false
            }
            if (decision == PairingDecision.REJECT) return false
            if (decision == PairingDecision.TRUST) TrustStore.trust(clientFpHex, clientName)
            send(
                output,
                LinkProtocol.PAIR_RESULT,
                byteArrayOf((if (decision == PairingDecision.TRUST) LinkProtocol.PAIR_RESULT_TRUSTED else LinkProtocol.PAIR_RESULT_ONCE).toByte()),
            )
            Log.i(TAG, "pairing with '$clientName': $decision")
            return true
        } catch (_: SocketTimeoutException) {
            sendError(output, LinkProtocol.ERROR_PAIRING_TIMEOUT, "pairing timed out")
            return false
        } catch (e: IOException) {
            Log.i(TAG, "pairing aborted: ${e.message}")
            return false
        } finally {
            request?.let { PairingManager.cancel(it) } // no-op once decided
            pairing.set(false)
        }
    }

    private fun handleVideo(socket: Socket) {
        try {
            val fingerprint = clientFingerprint(socket)
            socket.soTimeout = HANDSHAKE_TIMEOUT_MS
            val attach = ByteArray(9)
            DataInputStream(socket.getInputStream()).readFully(attach)
            socket.soTimeout = 0
            val b = ByteBuffer.wrap(attach).order(ByteOrder.LITTLE_ENDIAN)
            val magic = b.int
            val sessionId = b.int
            val stream = b.get().toInt()
            val s = session
            // Over TLS the video socket must come from the same laptop (certificate) as its session.
            if (magic != LinkProtocol.MAGIC || stream !in listOf(LinkProtocol.STREAM_VIDEO, LinkProtocol.STREAM_FILE) || s == null || s.id != sessionId ||
                s.clientFingerprint != fingerprint
            ) {
                Log.w(TAG, "rejected video ATTACH (session $sessionId, stream $stream)")
                socket.close()
                return
            }
            if (stream == LinkProtocol.STREAM_FILE) {
                s.receiveFile(socket)
                return
            }
            // Video is one-way from here; a large send buffer absorbs keyframe bursts.
            socket.sendBufferSize = 1024 * 1024
            s.attachVideo(socket)
        } catch (e: IOException) {
            Log.i(TAG, "video attach failed: ${e.message}")
            runCatching { socket.close() }
        }
    }

    private fun handleAudio(socket: Socket) {
        try {
            val fingerprint = clientFingerprint(socket)
            socket.soTimeout = HANDSHAKE_TIMEOUT_MS
            val header = ByteArray(9)
            DataInputStream(socket.getInputStream()).readFully(header)
            val b = ByteBuffer.wrap(header).order(ByteOrder.LITTLE_ENDIAN)
            val magic = b.int
            val id = b.int
            val stream = b.get().toInt()
            val active = session
            if (magic != LinkProtocol.MAGIC || stream != LinkProtocol.STREAM_AUDIO || active == null ||
                active.id != id || active.clientFingerprint != fingerprint) throw IOException("audio ATTACH rejected")
            socket.soTimeout = 0
            active.attachAudio(socket)
        } catch (e: Exception) {
            Log.i(TAG, "audio attach failed: ${e.message}")
        } finally { runCatching { socket.close() } }
    }

    /** The phone's owner ended the session (mirror notification or screen). The server keeps listening. */
    fun endSession() {
        val captured = synchronized(this) {
            val active = session ?: return
            val pair = active to sessionSocket
            session = null
            sessionSocket = null
            setClient(null)
            pair
        }
        Thread({ runCatching { captured.second?.close() }; captured.first.close() }, "deskpal-link-end").start()
    }

    /** A laptop was removed from the trusted list: end its live session at once. */
    private fun dropRevoked(fingerprintHex: String) {
        val captured = synchronized(this) {
            val active = session
            if (active?.clientFingerprint != fingerprintHex) null else {
                val pair = active to sessionSocket
                session = null
                sessionSocket = null
                setClient(null)
                pair
            }
        }
        if (captured != null) {
            Log.i(TAG, "trusted laptop revoked: closing its session")
            // Closing a TLS socket writes close_notify: not allowed on the main thread (revoke comes from UI).
            Thread({ runCatching { captured.second?.close() }; captured.first.close() }, "deskpal-link-revoke").start()
        }
    }

    private fun send(output: OutputStream, type: Int, payload: ByteArray) =
        synchronized(output) { output.writeControlMessage(type, payload) }

    private fun sendError(output: OutputStream, code: Int, message: String) {
        Log.w(TAG, "ERROR $code: $message")
        val payload = LinkProtocol.buffer(4 + linkStringSize(message)).putInt(code).putLinkString(message).array()
        runCatching { synchronized(output) { output.writeControlMessage(LinkProtocol.ERROR, payload) } }
    }

    private fun setClient(client: String?, recovering: Boolean = false) {
        (_state.value as? LinkState.Listening)?.let { _state.value = it.copy(client = client, recovering = recovering) }
    }

    /** The name people gave the phone (Settings → About), else the model. */
    fun phoneName(): String =
        runCatching { Settings.Global.getString(appContext.contentResolver, Settings.Global.DEVICE_NAME) }.getOrNull()
            ?.takeIf { it.isNotBlank() } ?: Build.MODEL

    private fun hexToBytes(hex: String) = ByteArray(hex.length / 2) { hex.substring(it * 2, it * 2 + 2).toInt(16).toByte() }

    /** IPv4 addresses of up interfaces, e.g. "wlan0 192.168.1.20", shown on screen for manual connection. */
    private fun localAddresses(): List<String> =
        runCatching {
            NetworkInterface.getNetworkInterfaces().toList()
                .filter { it.isUp && !it.isLoopback }
                .flatMap { nif -> nif.inetAddresses.toList().filterIsInstance<Inet4Address>().map { "${nif.name} ${it.hostAddress}" } }
        }.getOrDefault(emptyList())
}
