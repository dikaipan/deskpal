package com.laksa.deskpal.mirror

import com.laksa.deskpal.tr
import com.laksa.deskpal.relay.RelayOffer
import android.app.KeyguardManager
import android.content.Context
import android.graphics.Point
import android.hardware.display.DisplayManager
import android.os.Build
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import android.view.Display
import android.view.Surface
import com.laksa.deskpal.audio.AudioStream
import com.laksa.deskpal.debug.ProbeBus
import com.laksa.deskpal.ipc.DisplayOptions
import com.laksa.deskpal.ipc.IPrivilegedService
import com.laksa.deskpal.link.ClipboardSync
import com.laksa.deskpal.link.ControlMessage
import com.laksa.deskpal.link.ExchangeState
import com.laksa.deskpal.link.FileInbox
import com.laksa.deskpal.link.HostSession
import com.laksa.deskpal.link.LinkProtocol
import com.laksa.deskpal.link.ResumeLease
import com.laksa.deskpal.link.VideoStream
import com.laksa.deskpal.link.getLinkString
import com.laksa.deskpal.link.writeControlMessage
import com.laksa.deskpal.video.DisplaySession
import com.laksa.deskpal.video.FrameRatePolicy
import com.laksa.deskpal.video.ThermalPolicy
import com.laksa.deskpal.video.ThermalState
import com.laksa.deskpal.video.VideoConfig
import com.laksa.deskpal.video.VideoEncoder
import java.io.OutputStream
import java.net.Socket
import java.util.concurrent.Executors
import kotlin.random.Random

/**
 * One connected client in Mirror mode: the phone's own screen instead of a desktop.
 *
 * With Deskpal Starter ([privileged] non-null and allowed by the user) the screen is mirrored and
 * input injected by the shell process. Otherwise MediaProjection captures after Android's consent
 * and MirrorControlService performs the input; audio and clipboard are then not available.
 */
class MirrorSession(
    context: Context,
    privileged: IPrivilegedService?,
    val clientName: String,
    requestedFps: Int,
    override val clientFingerprint: String?,
    override val resumable: Boolean,
    /** Connected through the internet relay: the bitrate is capped. */
    private val remote: Boolean = false,
) : HostSession {
    private val appContext = context.applicationContext
    private val service = privileged?.takeIf { HostMode.useStarter.value }
    override val id: Int = Random.nextInt(1, Int.MAX_VALUE)
    override val dpi = appContext.resources.displayMetrics.densityDpi.coerceIn(72, 640)

    private val config: VideoConfig = run {
        val screen = Point()
        @Suppress("DEPRECATION")
        appContext.getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY).getRealSize(screen)
        val (width, height) = MirrorMapping.videoSize(screen.x, screen.y)
        val fps = FrameRatePolicy.choose(context, requestedFps, width, height)
        VideoConfig(width = width, height = height, maxFps = fps, bitrate = FrameRatePolicy.forLink(FrameRatePolicy.bitrateFor(fps), remote))
    }
    override val width get() = config.width
    override val height get() = config.height
    override val fps get() = config.maxFps
    override val video: VideoStream = VideoStream(requestKeyframe = ::keyframe)
    override val lease = ResumeLease(clientFingerprint, resumable)

    // Exactly one of the two is set after start(): a mirror made by the shell, or our own encoder.
    private var mirror: DisplaySession? = null
    private var encoder: VideoEncoder? = null
    private var surface: Surface? = null
    private var input: MirrorInput? = null

    override val capabilities: Int
        get() = if (service != null) LinkProtocol.CAPABILITIES else LinkProtocol.CAPABILITIES and (1 or 4).inv()

    @Volatile private var control: OutputStream? = null
    @Volatile private var closed = false
    private var clipboard = newClipboard()
    private var inbox = FileInbox(appContext)
    private var audio = service?.let { AudioStream(it) }
    private val power = appContext.getSystemService(PowerManager::class.java)
    /** The phone must not time out and lock while someone is looking at its screen. */
    @Suppress("DEPRECATION")
    private val awake = power.newWakeLock(PowerManager.SCREEN_DIM_WAKE_LOCK, "deskpal:mirror")
        .apply { setReferenceCounted(false) }
    private val thermal = ThermalPolicy(config.bitrate, config.maxFps)
    private var lastBudget: ThermalPolicy.Budget? = null
    /** For sends that start on the main thread (Android forbids network I/O there). */
    private val sender = Executors.newSingleThreadExecutor { Thread(it, "deskpal-mirror-send") }
    private val statsThread = Thread(::statsLoop, "deskpal-mirror-stats")

    private fun newClipboard(): ClipboardSync? = service?.let { shell ->
        ClipboardSync(
            read = { shell.clipboardText }, write = { shell.setClipboardText(it) },
            isAllowed = { ExchangeState.clipboardAllowed.value &&
                !appContext.getSystemService(KeyguardManager::class.java).isDeviceLocked },
            status = ExchangeState::clipboard, send = ::send,
        )
    }

    /** [launch] is a desktop request and is ignored: the phone keeps showing what it shows. */
    override fun start(launch: String) {
        val shellStarted = service != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE &&
            startMirror(service)
        if (!shellStarted) startProjection()
        input = if (service != null) {
            MirrorShellInput(appContext, service, width, height, ::capturing)
        } else {
            MirrorAccessibilityInput(appContext, width, height, ::capturing)
        }
        awake.acquire()
        // Latency probe (M3): only answers while the debug test pattern is open on the phone.
        ProbeBus.onDrawn = { probeId, hostTimeUs ->
            val payload = LinkProtocol.buffer(12).putInt(probeId).putLong(hostTimeUs).array()
            runCatching { sender.execute { send(LinkProtocol.PROBE_ACK, payload) } } // rejected after close()
        }
        statsThread.start()
        clipboard?.start()
        Log.i(TAG, "mirror session $id for '$clientName': ${width}x$height@$fps " +
            "capture=${if (shellStarted) "starter" else "projection"} input=${if (service != null) "starter" else "accessibility"}")
    }

    private fun startMirror(shell: IPrivilegedService): Boolean {
        val session = DisplaySession(shell, config, dpi, video)
        mirror = session
        return runCatching { session.start(DisplayOptions.MIRROR) }
            .onFailure {
                Log.w(TAG, "mirror through Starter failed, using screen capture consent: ${it.message}")
                mirror = null
            }.isSuccess
    }

    private fun startProjection() {
        val own = VideoEncoder(config, video)
        encoder = own
        val target = own.start()
        surface = target
        MirrorCapture.request(appContext, MirrorCapture.Target(target, width, height, dpi, ::keyframe))
    }

    private fun capturing() = !closed && (mirror != null || MirrorCapture.state.value == CaptureState.ACTIVE)

    private fun keyframe() {
        mirror?.requestKeyframe()
        encoder?.requestKeyframe()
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
            LinkProtocol.REQUEST_KEYFRAME -> keyframe()
            LinkProtocol.PROBE_CLICK -> ProbeBus.click(p.int)
            LinkProtocol.SHOW_DESKTOP -> input?.home()
            LinkProtocol.MOUSE -> input?.onMouse(p)
            LinkProtocol.KEY -> input?.onKey(p)
            LinkProtocol.TEXT -> input?.onText(p.getLinkString())
            LinkProtocol.RELAY_OFFER -> RelayOffer.receive(appContext, id, clientName, clientFingerprint, remote, p.getLinkString()) { status ->
                runCatching { sender.execute { send(LinkProtocol.RELAY_RESULT, byteArrayOf(status.toByte())) } } // rejected after close()
            }
            LinkProtocol.CLIPBOARD_ENABLE -> clipboard?.request(p.get().toInt() != 0)
            LinkProtocol.CLIPBOARD_TEXT -> clipboard?.receive(p.getLinkString())
            else -> Unit // LAUNCH_APP belongs to the desktop
        }
    }

    private fun send(type: Int, payload: ByteArray = ByteArray(0)) {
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
            val budget = thermal.update(level, SystemClock.elapsedRealtime())
            if (budget != lastBudget) {
                runCatching { mirror?.applyThermalBudget(budget) ?: encoder?.setBitrate(budget.bitrate) }
                    .onSuccess {
                        lastBudget = budget
                        ThermalState.update("Thermal $level: ${budget.bitrate / 1000000.0} Mbps")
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

    override fun activateControl(output: OutputStream) { control = output }
    override fun attachVideo(socket: Socket) = video.attach(socket)
    override fun receiveFile(socket: Socket) = inbox.receive(socket)
    override fun attachAudio(socket: Socket) {
        audio?.attach(socket)
    }

    @Synchronized override fun suspendConnection() {
        control = null
        RelayOffer.cancel(id)
        audio?.close()
        clipboard?.close()
        inbox.close()
        video.close()
        input?.reset()
        if (awake.isHeld) awake.release()
    }

    @Synchronized override fun resumeConnection() {
        check(!closed)
        clipboard = newClipboard()
        inbox = FileInbox(appContext)
        audio = service?.let { AudioStream(it) }
        clipboard?.start()
        awake.acquire()
        keyframe()
    }

    @Synchronized override fun close() {
        if (closed) return
        closed = true
        RelayOffer.cancel(id)
        audio?.close()
        clipboard?.close()
        inbox.close()
        statsThread.interrupt()
        sender.shutdownNow()
        ProbeBus.onDrawn = null
        input?.close()
        if (awake.isHeld) awake.release()
        ThermalState.update(tr("Belum ada sesi desktop", "No desktop session yet"))
        video.close()
        mirror?.close()
        mirror = null
        encoder?.let {
            MirrorCapture.release(appContext) // the capture renders into our surface: stop it first
            it.stop()
        }
        encoder = null
        surface?.release()
        surface = null
        Log.i(TAG, "mirror session $id closed")
    }

    private companion object {
        const val TAG = "DeskpalMirrorSession"
    }
}
