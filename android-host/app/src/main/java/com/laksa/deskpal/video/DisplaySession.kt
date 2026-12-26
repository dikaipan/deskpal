package com.laksa.deskpal.video

import android.os.Binder
import android.os.SystemClock
import android.util.Log
import android.view.Surface
import com.laksa.deskpal.ipc.CreatedDisplay
import com.laksa.deskpal.ipc.DisplayOptions
import com.laksa.deskpal.ipc.IPrivilegedService

/**
 * One virtual display rendering into one encoder (PLAN §3.2-A): the encoder lives in this
 * process, its input Surface goes to the privileged process, which creates the display.
 * Used by the M2 file recorder and by Deskpal Link sessions.
 */
class DisplaySession(
    private val service: IPrivilegedService,
    config: VideoConfig,
    val dpi: Int,
    private val sink: EncodedSink,
) {
    var config: VideoConfig = config
        private set
    private var encoder = VideoEncoder(config, sink)
    private val token = Binder()
    private var surface: Surface? = null

    var display: CreatedDisplay? = null
        private set

    /** Human-readable facts for logs and measurement files. */
    val notes = mutableListOf<String>()

    val displayId: Int get() = display?.displayId ?: -1

    /** Starts the encoder and creates the display. On failure everything is released and the exception rethrown. */
    fun start(options: Int = DisplayOptions.DEFAULT): CreatedDisplay {
        try {
            surface = encoder.start()
            notes += "encoder=${encoder.description}"
            val t0 = SystemClock.elapsedRealtime()
            val created = service.createDisplay(surface, config.width, config.height, dpi, options, token)
            display = created
            notes += "display=${created.displayId} ${config.width}x${config.height}@$dpi flags=0x${created.flags.toString(16)}" +
                " wake_lock=${created.wakeLockHeld} create_ms=${SystemClock.elapsedRealtime() - t0}"
            created.fallbackReason?.let { notes += "display_fallback=$it" }
            return created
        } catch (e: Exception) {
            close()
            throw e
        }
    }

    /**
     * New size for the running display: a new encoder, the same display and apps. The old encoder
     * stops first so none of its frames follow the new codec config.
     */
    @Synchronized
    fun resize(next: VideoConfig) {
        val id = display?.displayId ?: return
        encoder.stop()
        val old = surface
        config = next
        encoder = VideoEncoder(next, sink)
        surface = encoder.start()
        service.resizeDisplay(id, surface, next.width, next.height, dpi)
        old?.release()
    }

    /** Opens [component] on this display; returns the `am` output. */
    fun launch(component: String, freeform: Boolean): String {
        val t0 = SystemClock.elapsedRealtime()
        val output = service.launchApp(component, displayId, freeform)
        notes += "launch=$component freeform=$freeform launch_ms=${SystemClock.elapsedRealtime() - t0}"
        return output
    }

    @Synchronized fun requestKeyframe() = encoder.requestKeyframe()
    fun applyThermalBudget(budget: ThermalPolicy.Budget): String {
        encoder.setBitrate(budget.bitrate)
        val frameRate = runCatching {
            surface?.setFrameRate(budget.fps.toFloat(), Surface.FRAME_RATE_COMPATIBILITY_DEFAULT)
        }.exceptionOrNull()
        return if (frameRate == null) "petunjuk ${budget.fps} fps" else "petunjuk fps tidak didukung"
    }

    /** Destroys the display first (it renders into our surface), then the encoder. Idempotent. */
    @Synchronized
    fun close() {
        display?.let { d -> runCatching { service.destroyDisplay(d.displayId) }.onFailure { Log.w(TAG, "destroyDisplay", it) } }
        display = null
        encoder.stop()
        surface?.release()
        surface = null
    }

    companion object {
        private const val TAG = "DeskpalDisplaySession"
        const val DEFAULT_DPI = 160
    }
}
