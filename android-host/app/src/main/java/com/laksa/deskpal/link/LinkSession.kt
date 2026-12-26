package com.laksa.deskpal.link

import com.laksa.deskpal.tr
import com.laksa.deskpal.relay.RelayOffer
import android.content.Context
import android.util.Log
import com.laksa.deskpal.host.PhoneScreenKeeper
import com.laksa.deskpal.debug.ProbeBus
import com.laksa.deskpal.desktop.DesktopActivity
import com.laksa.deskpal.desktop.DesktopShell
import android.os.Handler
import android.os.Looper
import com.laksa.deskpal.ipc.IPrivilegedService
import com.laksa.deskpal.video.CaptureTarget
import com.laksa.deskpal.video.DisplaySession
import com.laksa.deskpal.video.FrameRatePolicy
import com.laksa.deskpal.video.VideoConfig
import java.io.OutputStream
import com.laksa.deskpal.video.DesktopProfile
import java.net.Socket
import java.util.concurrent.Executors
import kotlin.random.Random

/**
 * One connected client: a virtual display + encoder + video stream, driven by the control socket.
 * Created after a valid HELLO; closed when the control connection ends.
 */
class LinkSession(
    context: Context,
    private val service: IPrivilegedService,
    val clientName: String,
    requestedFps: Int = 0,
    /** SHA-256 of the laptop's TLS certificate (hex); null for --insecure-dev sessions. */
    override val clientFingerprint: String? = null,
    override val resumable: Boolean = false,
    /** Connected through the internet relay: the bitrate is capped. */
    private val remote: Boolean = false,
) : HostSession {
    @Volatile private var control: OutputStream? = null // attached only after WELCOME is flushed
    override val id: Int = Random.nextInt(1, Int.MAX_VALUE)
    private val profile = DesktopProfile.choose(
        android.content.res.Resources.getSystem().displayMetrics.densityDpi,
        FrameRatePolicy::canEncode,
    )
    @Volatile private var config = profile.let { (width, height) ->
        val fps = FrameRatePolicy.choose(context, requestedFps, width, height)
        // Bitrate is set for 1080p; a larger desktop gets 1.5x.
        val bitrate = FrameRatePolicy.bitrateFor(fps).let { if (width > 1920) it * 3 / 2 else it }
        VideoConfig(width = width, height = height, maxFps = fps, bitrate = FrameRatePolicy.forLink(bitrate, remote))
    }
    private val landscape = config
    override val fps get() = config.maxFps
    override val video: VideoStream = VideoStream(requestKeyframe = { display.requestKeyframe() })
    private val display: DisplaySession = DisplaySession(service, config, profile.dpi, video)
    private val input = LinkInput(context.applicationContext, service, displayId = { display.displayId },
        displayWidth = config.width, displayHeight = config.height, displayDpi = display.dpi, onRotate = ::rotate)
    @Volatile private var closed = false
    private val appContext = context.applicationContext
    private fun newClipboard() = ClipboardSync(
        read = { service.clipboardText }, write = { service.setClipboardText(it) },
        isAllowed = { ExchangeState.clipboardAllowed.value &&
            !appContext.getSystemService(android.app.KeyguardManager::class.java).isDeviceLocked },
        status = ExchangeState::clipboard, send = ::send,
    )
    private var clipboard = newClipboard()
    private var inbox = FileInbox(appContext)
    private var audio = com.laksa.deskpal.audio.AudioStream(service)
    override val lease = ResumeLease(clientFingerprint, resumable)
    private val main = Handler(Looper.getMainLooper())
    private var desktop: DesktopShell? = null // main thread
    private val screenKeeper = PhoneScreenKeeper(context.applicationContext, service)
    private val power = context.getSystemService(android.os.PowerManager::class.java)
    private val thermal = com.laksa.deskpal.video.ThermalPolicy(config.bitrate, config.maxFps)
    private var lastBudget: com.laksa.deskpal.video.ThermalPolicy.Budget? = null
    private val statsThread = Thread(::statsLoop, "deskpal-link-stats")
    /** For sends that originate on the main thread (Android forbids network I/O there). */
    private val asyncSender = Executors.newSingleThreadExecutor { Thread(it, "deskpal-link-send") }

    override val width get() = config.width
    override val height get() = config.height
    override val dpi get() = display.dpi
    override val capabilities get() = LinkProtocol.CAPABILITIES

    /** Turns the whole desktop between wide and phone-shaped. Input thread. */
    private fun rotate() {
        if (closed) return
        val next = if (config.width < config.height) {
            landscape
        } else {
            val phone = android.content.res.Resources.getSystem().displayMetrics
            val (width, height) = DesktopProfile.upright(
                minOf(phone.widthPixels, phone.heightPixels), maxOf(phone.widthPixels, phone.heightPixels),
                FrameRatePolicy::canEncode,
            ) ?: return Unit.also { Log.w(TAG, "no encoder size for a tall desktop") }
            landscape.copy(width = width, height = height)
        }
        runCatching { display.resize(next) }
            .onFailure { Log.w(TAG, "rotate to ${next.width}x${next.height} failed", it) }
            .onSuccess {
                config = next
                lastBudget = null // the new encoder starts at full bitrate
                input.resize(next.width, next.height)
                main.post { desktop?.resize(next.width, next.height) }
                Log.i(TAG, "desktop turned to ${next.width}x${next.height}")
            }
    }

    override fun start(launch: String) {
        display.start()
        // The desktop wallpaper first (bottom layer), then the requested app as a window above it.
        display.launch(DesktopActivity.COMPONENT, freeform = false)
        when (launch) {
            "" -> Unit
            // The latency probe needs the test pattern fullscreen (PROTOCOL.md, probe square top-left).
            CaptureTarget.TEST_PATTERN.component -> display.launch(launch, freeform = false)
            else -> display.launch(launch, freeform = true)
        }
        main.post {
            if (closed) return@post
            val shell = DesktopShell(appContext, service, display.displayId, config.width, config.height)
            runCatching { shell.start() }
                .onSuccess { desktop = shell }
                .onFailure { Log.w(TAG, "desktop shell not shown: ${it.message}", it); shell.close() }
        }
        screenKeeper.start()
        Log.i(TAG, "session $id for '$clientName': ${display.notes.joinToString(" | ")}")
        ProbeBus.onDrawn = { probeId, hostTimeUs ->
            val payload = LinkProtocol.buffer(12).putInt(probeId).putLong(hostTimeUs).array()
            runCatching { asyncSender.execute { send(LinkProtocol.PROBE_ACK, payload) } } // rejected after close()
        }
        statsThread.start()
        clipboard.start()
    }

    override fun handle(message: ControlMessage) {
        val p = message.payload
        when (message.type) {
            LinkProtocol.PING -> {
                val received = LinkProtocol.hostTimeUs()
                val seq = p.int
                val clientTime = p.long
                send(LinkProtocol.PONG, LinkProtocol.buffer(20).putInt(seq).putLong(clientTime).putLong(received).array())
            }
            LinkProtocol.REQUEST_KEYFRAME -> display.requestKeyframe()
            LinkProtocol.PROBE_CLICK -> {
                val probeId = p.int
                if (!ProbeBus.click(probeId)) Log.w(TAG, "probe $probeId: no test pattern on screen")
            }
            LinkProtocol.LAUNCH_APP -> {
                val component = p.getLinkString()
                val freeform = p.hasRemaining() && p.get().toInt() != 0
                runCatching { display.launch(component, freeform) }
                    .onFailure { Log.w(TAG, "launch $component failed: ${it.message}") }
            }
            LinkProtocol.SHOW_DESKTOP -> {
                val openStart = p.hasRemaining() && p.get().toInt() != 0
                runCatching {
                    val task = service.listTasks(display.displayId).firstOrNull {
                        it.activity == DesktopActivity::class.java.name
                    } ?: throw IllegalStateException("desktop task not found")
                    service.focusTask(display.displayId, task.taskId)
                    if (openStart) main.postDelayed({ desktop?.toggleStartMenu() }, 180)
                }.onFailure { Log.w(TAG, "show desktop failed: ${it.message}") }
            }
            LinkProtocol.MOUSE -> input.onMouse(p)
            LinkProtocol.KEY -> input.onKey(p)
            LinkProtocol.TEXT -> input.onText(p)
            LinkProtocol.RELAY_OFFER -> RelayOffer.receive(appContext, id, clientName, clientFingerprint, remote, p.getLinkString()) { status ->
                runCatching { asyncSender.execute { send(LinkProtocol.RELAY_RESULT, byteArrayOf(status.toByte())) } } // rejected after close()
            }
            LinkProtocol.CLIPBOARD_ENABLE -> clipboard.request(p.get().toInt() != 0)
            LinkProtocol.CLIPBOARD_TEXT -> clipboard.receive(p.getLinkString())
            else -> Unit // unknown types are skipped (forward compatibility)
        }
    }

    fun send(type: Int, payload: ByteArray = ByteArray(0)) {
        if (closed) return
        try {
            val target = control ?: return
            synchronized(target) { target.writeControlMessage(type, payload) }
        } catch (e: Exception) {
            Log.i(TAG, "control write failed: ${e.message}")
        }
    }

    private fun statsLoop() {
        while (!closed) {
            try {
                Thread.sleep(1000)
            } catch (_: InterruptedException) {
                return
            }
            val level = power.currentThermalStatus
            val budget = thermal.update(level, android.os.SystemClock.elapsedRealtime())
            if (budget != lastBudget) {
                runCatching { display.applyThermalBudget(budget) }.onSuccess {
                    lastBudget = budget
                    val message = "Thermal $level: ${budget.bitrate / 1000000.0} Mbps, $it"
                    com.laksa.deskpal.video.ThermalState.update(message)
                    Log.i(TAG, message)
                }.onFailure {
                    com.laksa.deskpal.video.ThermalState.update("Thermal $level: pengaturan encoder gagal (${it.message})")
                }
            }
            send(
                LinkProtocol.STATS,
                LinkProtocol.buffer(12)
                    .putInt(video.framesEncoded.getAndSet(0))
                    .putInt(video.bytesSent.getAndSet(0))
                    .putInt(video.framesDropped.getAndSet(0))
                    .array(),
            )
        }
    }

    override fun attachVideo(socket: Socket) = video.attach(socket)
    override fun receiveFile(socket: Socket) = inbox.receive(socket)
    override fun attachAudio(socket: Socket) = audio.attach(socket)

    @Synchronized override fun suspendConnection() {
        control = null
        RelayOffer.cancel(id)
        audio.close()
        clipboard.close()
        inbox.close()
        video.close()
        input.reset()
    }

    @Synchronized override fun resumeConnection() {
        check(!closed)
        clipboard = newClipboard()
        inbox = FileInbox(appContext)
        audio = com.laksa.deskpal.audio.AudioStream(service)
        clipboard.start()
        display.requestKeyframe()
    }
    override fun activateControl(output: OutputStream) { control = output }

    @Synchronized override fun close() {
        if (closed) return
        closed = true
        RelayOffer.cancel(id)
        audio.close()
        clipboard.close()
        inbox.close()
        statsThread.interrupt()
        asyncSender.shutdownNow()
        input.close()
        main.post { desktop?.close(); desktop = null }
        ProbeBus.onDrawn = null
        screenKeeper.stop()
        com.laksa.deskpal.video.ThermalState.update(tr("Belum ada sesi desktop", "No desktop session yet"))
        video.close()
        display.close()
        Log.i(TAG, "session $id closed")
    }

    companion object {
        private const val TAG = "DeskpalLinkSession"
    }
}
