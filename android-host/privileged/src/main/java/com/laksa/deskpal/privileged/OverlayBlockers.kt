package com.laksa.deskpal.privileged

import java.util.concurrent.TimeUnit

/**
 * Finds the tasks on a display whose windows hide other apps' overlay windows
 * (WindowManager.LayoutParams.SYSTEM_FLAG_HIDE_NON_SYSTEM_OVERLAY_WINDOWS, shown as `sfl=` bit 0x1
 * in dumpsys; set by e.g. Settings and banking apps). While such a window is shown, the
 * desktop's menus (overlays) are invisible (ADR-008).
 *
 * Reads `dumpsys window windows`: a stable text interface, used only when a menu opens.
 */
internal object OverlayBlockers {

    private val windowStart = Regex("""\n\s*Window #\d+ """)
    private val displayRe = Regex("""mDisplayId=(\d+)""")
    private val taskRe = Regex("""taskId=(\d+)""")
    private val systemFlagsRe = Regex("""\bsfl=([0-9a-fA-F]+)""")

    private const val SYSTEM_FLAG_HIDE_NON_SYSTEM_OVERLAY_WINDOWS = 0x1L

    fun find(displayId: Int): IntArray {
        val process = ProcessBuilder("dumpsys", "window", "windows").redirectErrorStream(true).start()
        val text = process.inputStream.bufferedReader().readText()
        process.waitFor(5, TimeUnit.SECONDS)
        val tasks = linkedSetOf<Int>()
        for (block in text.split(windowStart)) {
            val flags = systemFlagsRe.find(block)?.groupValues?.get(1)?.toLongOrNull(16) ?: continue
            if (flags and SYSTEM_FLAG_HIDE_NON_SYSTEM_OVERLAY_WINDOWS == 0L) continue
            if (displayRe.find(block)?.groupValues?.get(1)?.toIntOrNull() != displayId) continue
            if (block.contains("isVisible=false")) continue
            taskRe.find(block)?.groupValues?.get(1)?.toIntOrNull()?.let { tasks += it }
        }
        return tasks.toIntArray()
    }
}
