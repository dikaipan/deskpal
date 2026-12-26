package com.laksa.deskpal.privileged.hidden

import android.app.ActivityManager
import android.graphics.Rect
import android.os.Build
import android.util.Log
import com.laksa.deskpal.ipc.TaskInfoData
import java.lang.reflect.Method

/**
 * Window (task) management on a display through the hidden IActivityTaskManager (M5).
 * Every method here is reflection; signatures per version are listed in docs/compat.md.
 */
internal class TaskApi {

    private val atm: Any by lazy {
        HiddenApi.asInterface(requireNotNull(HiddenApi.getService("activity_task")) { "activity_task not found" }, "android.app.IActivityTaskManager")
    }

    private fun method(name: String, vararg types: Class<*>): Method = atm.javaClass.getMethod(name, *types)

    private val int = Int::class.javaPrimitiveType!!
    private val bool = Boolean::class.javaPrimitiveType!!

    /** Tasks with their info object, front to back. */
    @Suppress("UNCHECKED_CAST")
    private fun runningTasks(displayId: Int): List<ActivityManager.RunningTaskInfo> {
        val all = when {
            // API 33+: getTasks(int maxNum, boolean filterOnlyVisibleRecents, boolean keepIntentExtra, int displayId)
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU -> runCatching {
                method("getTasks", int, bool, bool, int).invoke(atm, MAX_TASKS, false, false, displayId)
            }.getOrElse { method("getTasks", int, bool, bool).invoke(atm, MAX_TASKS, false, false) }
            // API 31–32: getTasks(int, boolean, boolean); API 30: getFilteredTasks(int, boolean, boolean)
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> method("getTasks", int, bool, bool).invoke(atm, MAX_TASKS, false, false)
            else -> method("getFilteredTasks", int, bool, bool).invoke(atm, MAX_TASKS, false, false)
        } as List<ActivityManager.RunningTaskInfo>
        return all.filter { field<Int>(it, "displayId") == displayId }
    }

    fun list(displayId: Int, minimized: Set<Int>): List<TaskInfoData> = runningTasks(displayId).map { t ->
        val bounds = windowConfig(t, "getBounds") as? Rect ?: Rect()
        val component = t.topActivity ?: t.baseActivity
        TaskInfoData(
            taskId = t.taskId,
            packageName = component?.packageName.orEmpty(),
            activity = component?.className.orEmpty(),
            windowingMode = windowConfig(t, "getWindowingMode") as? Int ?: 0,
            left = bounds.left, top = bounds.top, right = bounds.right, bottom = bounds.bottom,
            visible = runCatching { field<Boolean>(t, "isVisible") }.getOrDefault(true),
            minimized = t.taskId in minimized,
        )
    }

    fun bounds(displayId: Int, taskId: Int): Rect? =
        runningTasks(displayId).firstOrNull { it.taskId == taskId }?.let { windowConfig(it, "getBounds") as? Rect }

    /** Brings the task to the front and gives it input focus. */
    fun focus(taskId: Int) {
        method("setFocusedTask", int).invoke(atm, taskId)
    }

    /** Closes the task (like swiping it away in recents). */
    fun remove(taskId: Int): Boolean = (method("removeTask", int).invoke(atm, taskId) as? Boolean) ?: true

    /** Moves/resizes a freeform task. RESIZE_MODE_USER = 0. */
    fun resize(taskId: Int, bounds: Rect): Boolean =
        // Returns boolean up to API 35, void on API 36.
        (method("resizeTask", int, Rect::class.java, int).invoke(atm, taskId, bounds, 0) as? Boolean) ?: true

    /** Hides or shows a task through a WindowContainerTransaction (minimize). */
    fun setHidden(displayId: Int, taskId: Int, hidden: Boolean) {
        val info = runningTasks(displayId).firstOrNull { it.taskId == taskId } ?: throw IllegalArgumentException("no task $taskId")
        val token = field<Any>(info, "token")
        val wctClass = Class.forName("android.window.WindowContainerTransaction")
        val wct = wctClass.getConstructor().newInstance()
        wctClass.getMethod("setHidden", Class.forName("android.window.WindowContainerToken"), bool).invoke(wct, token, hidden)
        val organizer = method("getWindowOrganizerController").invoke(atm)!!
        organizer.javaClass.getMethod("applyTransaction", wctClass).invoke(organizer, wct)
    }

    /** Turns a (fullscreen) task into a freeform window with [bounds], through a WindowContainerTransaction. */
    fun makeFreeform(displayId: Int, taskId: Int, bounds: Rect) {
        setWindowing(displayId, taskId, WINDOWING_MODE_FREEFORM, bounds)
        var mode = windowingMode(displayId, taskId)
        // Some ROMs (seen: iQOO I2405, Android 17) leave the task fullscreen. Then try to make the
        // whole virtual display freeform, and repeat. Never for the phone's own display (0).
        if (mode != null && mode != WINDOWING_MODE_FREEFORM && displayId > 0) {
            val display = runCatching { setDisplayFreeform(displayId) }
                .fold({ "ok" }, { (it.cause ?: it).toString() })
            setWindowing(displayId, taskId, WINDOWING_MODE_FREEFORM, bounds)
            mode = windowingMode(displayId, taskId)
            logOnce(taskId, "task $taskId display $displayId: display freeform=$display, mode now $mode")
        } else {
            logOnce(taskId, "task $taskId display $displayId: mode now $mode")
        }
    }

    private fun windowingMode(displayId: Int, taskId: Int): Int? =
        runningTasks(displayId).firstOrNull { it.taskId == taskId }?.let { windowConfig(it, "getWindowingMode") as? Int }

    private fun setDisplayFreeform(displayId: Int) {
        val wm = HiddenApi.asInterface(requireNotNull(HiddenApi.getService("window")) { "window not found" }, "android.view.IWindowManager")
        wm.javaClass.getMethod("setWindowingMode", int, int).invoke(wm, displayId, WINDOWING_MODE_FREEFORM)
    }

    /** The app polls often; only write a line when the outcome for a task changes. */
    private val lastOutcome = java.util.concurrent.ConcurrentHashMap<Int, String>()

    private fun logOnce(taskId: Int, message: String) {
        if (lastOutcome.put(taskId, message) != message) Log.i(TAG, message)
    }

    /** Sets a task's windowing mode and bounds in one WindowContainerTransaction. */
    fun setWindowing(displayId: Int, taskId: Int, mode: Int, bounds: Rect) {
        val info = runningTasks(displayId).firstOrNull { it.taskId == taskId } ?: throw IllegalArgumentException("no task $taskId")
        val token = field<Any>(info, "token")
        val tokenClass = Class.forName("android.window.WindowContainerToken")
        val wctClass = Class.forName("android.window.WindowContainerTransaction")
        val wct = wctClass.getConstructor().newInstance()
        wctClass.getMethod("setWindowingMode", tokenClass, int).invoke(wct, token, mode)
        wctClass.getMethod("setBounds", tokenClass, Rect::class.java).invoke(wct, token, bounds)
        val organizer = method("getWindowOrganizerController").invoke(atm)!!
        organizer.javaClass.getMethod("applyTransaction", wctClass).invoke(organizer, wct)
    }

    private fun windowConfig(info: Any, getter: String): Any? = runCatching {
        val config = field<android.content.res.Configuration>(info, "configuration")
        val wc = config.javaClass.getField("windowConfiguration").get(config)!!
        wc.javaClass.getMethod(getter).invoke(wc)
    }.onFailure { Log.w(TAG, "windowConfiguration.$getter", it) }.getOrNull()

    @Suppress("UNCHECKED_CAST")
    private fun <T> field(obj: Any, name: String): T {
        var cls: Class<*>? = obj.javaClass
        while (cls != null) {
            runCatching { return cls!!.getDeclaredField(name).apply { isAccessible = true }.get(obj) as T }
            cls = cls.superclass
        }
        throw NoSuchFieldException(name)
    }

    companion object {
        private const val TAG = "DeskpalTaskApi"
        private const val MAX_TASKS = 64
        private const val WINDOWING_MODE_FREEFORM = 5
    }
}
