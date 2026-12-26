package com.laksa.deskpal.privileged

import android.graphics.Rect
import android.util.Log
import com.laksa.deskpal.privileged.hidden.ActivityLauncher
import com.laksa.deskpal.ipc.TaskInfoData
import com.laksa.deskpal.privileged.hidden.TaskApi
import java.util.concurrent.TimeUnit

/**
 * Starts activities on a given display.
 *
 * M2 uses the `am start` shell command: it is a stable, documented interface across Android
 * versions and runs as shell, the owner of our virtual displays. The Binder-level
 * IActivityTaskManager path (faster, no process spawn) is planned for M5 with this as fallback.
 */
internal class TaskController {

    fun launchApp(component: String, displayId: Int, freeform: Boolean): String {
        require(COMPONENT.matches(component)) { "invalid component: $component" }
        require(displayId >= 0) { "invalid display id $displayId" }

        val command = mutableListOf("am", "start", "--display", displayId.toString())
        if (freeform) command += listOf("--windowingMode", WINDOWING_MODE_FREEFORM.toString())
        command += listOf("-n", component)

        val process = ProcessBuilder(command).redirectErrorStream(true).start()
        if (!process.waitFor(10, TimeUnit.SECONDS)) {
            process.destroyForcibly()
            throw IllegalStateException("am start timed out")
        }
        val output = process.inputStream.bufferedReader().readText().trim()
        Log.i(TAG, "${command.joinToString(" ")} -> exit ${process.exitValue()}: $output")
        // `am start` reports many failures on stdout with exit code 0.
        if (process.exitValue() != 0 || output.lines().any { it.startsWith("Error") || it.startsWith("Exception") }) {
            throw IllegalStateException(output.ifEmpty { "am start exit ${process.exitValue()}" })
        }
        return output
    }

    /**
     * `am start` cannot say where the window goes, so the app's splash screen would cover its
     * neighbour until the app had drawn. Falls back to `am start` when the ROM refuses this.
     */
    fun launchAppAt(component: String, displayId: Int, bounds: Rect): String {
        require(COMPONENT.matches(component)) { "invalid component: $component" }
        require(displayId > 0) { "invalid display id $displayId" }
        return try {
            ActivityLauncher.start(component, displayId, bounds)
        } catch (e: Exception) {
            Log.w(TAG, "launch with bounds failed, using am start", e)
            launchApp(component, displayId, true)
        }
    }

    private val api by lazy { TaskApi() }

    /** Tasks hidden by minimize(); a hidden task stays listed so the taskbar can bring it back. */
    private val minimized = mutableSetOf<Int>()

    @Synchronized
    fun list(displayId: Int): List<TaskInfoData> {
        val tasks = api.list(displayId, minimized)
        minimized.retainAll(tasks.map { it.taskId }.toSet())
        return tasks
    }

    @Synchronized
    fun focus(displayId: Int, taskId: Int) {
        if (minimized.remove(taskId)) api.setHidden(displayId, taskId, false)
        api.focus(taskId)
    }

    @Synchronized
    fun minimize(displayId: Int, taskId: Int) {
        api.setHidden(displayId, taskId, true)
        minimized += taskId
    }

    @Synchronized
    fun close(taskId: Int): Boolean {
        minimized -= taskId
        return api.remove(taskId)
    }

    fun resize(taskId: Int, bounds: Rect): Boolean = api.resize(taskId, bounds)

    fun makeFreeform(displayId: Int, taskId: Int, bounds: Rect) = api.makeFreeform(displayId, taskId, bounds)

    fun setWindowing(displayId: Int, taskId: Int, mode: Int, bounds: Rect) = api.setWindowing(displayId, taskId, mode, bounds)

    companion object {
        private const val TAG = "DeskpalTask"

        // android.app.WindowConfiguration.WINDOWING_MODE_FREEFORM
        private const val WINDOWING_MODE_FREEFORM = 5

        private val COMPONENT = Regex("""^[A-Za-z][A-Za-z0-9_.]*/[A-Za-z0-9_.$]+$""")
    }
}
