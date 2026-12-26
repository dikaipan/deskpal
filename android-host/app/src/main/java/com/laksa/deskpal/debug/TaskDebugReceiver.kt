package com.laksa.deskpal.debug

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import com.laksa.deskpal.BuildConfig
import com.laksa.deskpal.privileged.PrivilegedConnection
import com.laksa.deskpal.privileged.PrivilegedStatus

/**
 * adb test hook for the M5 task API (debug builds only). Result goes to logcat, tag DeskpalTaskDebug.
 *   adb shell am broadcast -n com.laksa.deskpal/.debug.TaskDebugReceiver --es op list --ei display 5
 *   ... --es op focus|minimize|close --ei task 123 ;  --es op resize --ei task 123 --es bounds 100,100,900,700
 */
class TaskDebugReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (!BuildConfig.DEBUG) return
        val service = (PrivilegedConnection.status.value as? PrivilegedStatus.Connected)?.service
            ?: return Unit.also { Log.w(TAG, "privileged service not connected") }
        val display = intent.getIntExtra("display", -1)
        val task = intent.getIntExtra("task", -1)
        val result = runCatching {
            when (intent.getStringExtra("op")) {
                "list" -> service.listTasks(display).joinToString("\n")
                "focus" -> service.focusTask(display, task)
                "minimize" -> service.minimizeTask(display, task)
                "close" -> service.closeTask(task)
                "resize" -> {
                    val b = intent.getStringExtra("bounds")!!.split(",").map { it.trim().toInt() }
                    service.resizeTask(task, b[0], b[1], b[2], b[3])
                }
                "bench" -> {
                    val t0 = android.os.SystemClock.elapsedRealtimeNanos()
                    for (i in 0 until 20) service.resizeTask(task, 1284 - i * 20, 4, 1916 - i * 20, 1024)
                    "resize avg ms=" + (android.os.SystemClock.elapsedRealtimeNanos() - t0) / 20 / 1e6
                }
                "scrollby" -> com.laksa.deskpal.desktop.DesktopShell.current?.scrollStripBy(intent.getIntExtra("px", 100).toFloat())
                "windowing" -> {
                    val b = intent.getStringExtra("bounds")!!.split(",").map { it.trim().toInt() }
                    service.setTaskWindowing(display, task, intent.getIntExtra("mode", 1), b[0], b[1], b[2], b[3])
                }
                "fullscreen" -> com.laksa.deskpal.desktop.DesktopShell.current?.toggleFocusedFullscreen()
                "tile" -> com.laksa.deskpal.desktop.DesktopShell.current?.tileAll()
                "scroll" -> com.laksa.deskpal.desktop.DesktopShell.current?.scrollStrip(intent.getIntExtra("delta", 1))
                else -> "unknown op"
            }
        }
        Log.i(TAG, result.fold({ "ok: $it" }, { "failed: ${it.javaClass.simpleName}: ${it.message}" }))
    }

    companion object {
        private const val TAG = "DeskpalTaskDebug"
    }
}
