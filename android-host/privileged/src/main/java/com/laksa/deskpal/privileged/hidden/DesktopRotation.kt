package com.laksa.deskpal.privileged.hidden

import java.util.concurrent.TimeUnit

/** Keep the logical desktop and encoded Surface in the same landscape coordinate system. */
internal object DesktopRotation {
    fun apply(displayId: Int): String {
        require(displayId > 0) { "Desktop rotation must not change the phone display" }
        // WindowManager's per-display shell interface varies across Android/OEM versions.
        // Do not silently fall back to a global setting or a video-only transform: input would miss.
        command("user-rotation", "-d", "$displayId", "lock", "0")
        command("fixed-to-user-rotation", "-d", "$displayId", "enabled")
        val fixed = command("fixed-to-user-rotation", "-d", "$displayId")
        val rotation = command("user-rotation", "-d", "$displayId")
        check(fixed == "enabled" && rotation == "lock 0") {
            "Desktop rotation not applied on display $displayId: fixed=$fixed rotation=$rotation"
        }
        return "fixed-to-user-rotation enabled, lock 0"
    }

    private fun command(vararg args: String): String {
        val process = ProcessBuilder(listOf("wm") + args).redirectErrorStream(true).start()
        if (!process.waitFor(3, TimeUnit.SECONDS)) {
            process.destroyForcibly()
            error("WindowManager desktop rotation command timed out")
        }
        val output = process.inputStream.bufferedReader().use { it.readText().trim() }
        check(process.exitValue() == 0 && !output.contains("Error", ignoreCase = true) &&
            !output.contains("Exception") && !output.contains("Unknown command", ignoreCase = true)) {
            "Desktop rotation unsupported: ${output.take(220)}"
        }
        return output
    }
}
