package com.laksa.deskpal.privileged

import android.content.Context
import android.os.IBinder
import android.os.SystemClock
import android.util.Log
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Surface
import com.laksa.deskpal.ipc.CapabilityReport
import com.laksa.deskpal.ipc.CreatedDisplay
import com.laksa.deskpal.ipc.IPrivilegedService
import com.laksa.deskpal.ipc.TaskInfoData
import com.laksa.deskpal.privileged.hidden.InputInjector
import kotlin.system.exitProcess

/**
 * The privileged Binder service, created by [PrivilegedMain] inside an app_process running as
 * shell (uid 2000). The Context is the process' system context; every call made through it
 * runs with the privileged uid.
 */
class PrivilegedService(private val context: Context, private val version: Int) : IPrivilegedService.Stub() {

    init {
        Log.i(TAG, "Privileged service started, uid=${android.os.Process.myUid()} pid=${android.os.Process.myPid()}")
    }

    override fun destroy() {
        Log.i(TAG, "destroy()")
        exitProcess(0)
    }

    override fun exit() = destroy()

    override fun getVersion(): Int = version

    override fun ping(): Long = SystemClock.elapsedRealtimeNanos()

    override fun probeCapabilities(): CapabilityReport = CapabilityProbe(context).run()

    private val displays by lazy { DisplayController(context) }
    private val tasks = TaskController()
    private val input by lazy { InputInjector() }
    private val clipboard by lazy { com.laksa.deskpal.privileged.hidden.ClipboardApi() }
    override fun getClipboardText(): String? = rethrowForBinder { clipboard.read() }
    override fun setClipboardText(text: String) = rethrowForBinder { clipboard.write(text) }
    private val audio by lazy { AudioCapture(context) }
    override fun startAudioCapture(lifetimeToken: IBinder): android.os.ParcelFileDescriptor =
        rethrowForBinder { audio.start(lifetimeToken) }
    override fun stopAudioCapture(lifetimeToken: IBinder) = rethrowForBinder { audio.stop(lifetimeToken) }

    override fun createDisplay(
        surface: Surface, width: Int, height: Int, dpi: Int, options: Int, clientToken: IBinder,
    ): CreatedDisplay = rethrowForBinder { displays.create(surface, width, height, dpi, options, clientToken) }

    override fun resizeDisplay(displayId: Int, surface: Surface, width: Int, height: Int, dpi: Int) =
        rethrowForBinder { displays.resize(displayId, surface, width, height, dpi) }

    override fun destroyDisplay(displayId: Int) = rethrowForBinder { displays.destroy(displayId) }

    override fun launchApp(component: String, displayId: Int, freeform: Boolean): String =
        rethrowForBinder { tasks.launchApp(component, displayId, freeform) }

    override fun launchAppAt(component: String, displayId: Int, left: Int, top: Int, right: Int, bottom: Int): String =
        rethrowForBinder { tasks.launchAppAt(component, displayId, android.graphics.Rect(left, top, right, bottom)) }

    override fun listTasks(displayId: Int): List<TaskInfoData> = rethrowForBinder { tasks.list(displayId) }

    override fun focusTask(displayId: Int, taskId: Int) = rethrowForBinder { tasks.focus(displayId, taskId) }

    override fun minimizeTask(displayId: Int, taskId: Int) = rethrowForBinder { tasks.minimize(displayId, taskId) }

    override fun closeTask(taskId: Int): Boolean = rethrowForBinder { tasks.close(taskId) }

    override fun resizeTask(taskId: Int, left: Int, top: Int, right: Int, bottom: Int): Boolean =
        rethrowForBinder { tasks.resize(taskId, android.graphics.Rect(left, top, right, bottom)) }

    override fun makeFreeform(displayId: Int, taskId: Int, left: Int, top: Int, right: Int, bottom: Int) =
        rethrowForBinder { tasks.makeFreeform(displayId, taskId, android.graphics.Rect(left, top, right, bottom)) }

    override fun overlayBlockers(displayId: Int): IntArray = rethrowForBinder { OverlayBlockers.find(displayId) }

    override fun setTaskWindowing(displayId: Int, taskId: Int, mode: Int, left: Int, top: Int, right: Int, bottom: Int) =
        rethrowForBinder { tasks.setWindowing(displayId, taskId, mode, android.graphics.Rect(left, top, right, bottom)) }

    override fun allowOverlay() = rethrowForBinder {
        // Only for the calling app itself: the desktop taskbar is an overlay window (M5).
        val packages = context.packageManager.getPackagesForUid(android.os.Binder.getCallingUid()).orEmpty()
        val pkg = packages.singleOrNull() ?: throw SecurityException("caller has no single package")
        val process = ProcessBuilder("appops", "set", pkg, "SYSTEM_ALERT_WINDOW", "allow").redirectErrorStream(true).start()
        val output = process.inputStream.bufferedReader().readText().trim()
        if (process.waitFor() != 0) throw IllegalStateException("appops failed: $output")
        Log.i(TAG, "overlay allowed for $pkg")
        Unit
    }

    override fun injectMotion(event: MotionEvent, displayId: Int, actionButton: Int) {
        input.inject(event, displayId, actionButton)
    }

    override fun injectKey(event: KeyEvent, displayId: Int) {
        input.inject(event, displayId)
    }

    /**
     * Binder only carries a few exception types back to the caller; anything else would stay
     * in this process' log and reach the app as a generic failure. Convert so the app sees it.
     */
    private inline fun <T> rethrowForBinder(block: () -> T): T =
        try {
            block()
        } catch (e: Throwable) {
            val cause = (e as? java.lang.reflect.InvocationTargetException)?.targetException ?: e
            Log.w(TAG, "call failed", cause)
            when (cause) {
                is SecurityException, is IllegalArgumentException, is IllegalStateException -> throw cause
                else -> throw IllegalStateException("${cause.javaClass.simpleName}: ${cause.message}", cause)
            }
        }

    companion object {
        const val TAG = "DeskpalPrivileged"

        /**
         * Process start time. Process.getStartElapsedRealtime() is only set for zygote-forked
         * processes; in Shizuku's app_process it returns 0, so record it ourselves.
         */
        val startElapsedMs: Long = SystemClock.elapsedRealtime()
    }
}
