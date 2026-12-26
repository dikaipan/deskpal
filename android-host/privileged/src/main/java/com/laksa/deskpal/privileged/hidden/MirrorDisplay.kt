package com.laksa.deskpal.privileged.hidden

import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.os.Build
import android.view.Surface

/**
 * A virtual display that shows the phone's own screen (display 0), for Mirror mode with Deskpal
 * Starter. Uses the system API DisplayManager.createVirtualDisplay(name, w, h, displayIdToMirror,
 * surface), which needs CAPTURE_VIDEO_OUTPUT (the shell has it). Android 14+; on older versions
 * the app falls back to MediaProjection (docs/compat.md).
 */
internal object MirrorDisplay {

    fun create(name: String, width: Int, height: Int, surface: Surface): VirtualDisplay {
        check(Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            "mirroring with Starter needs Android 14+"
        }
        val method = DisplayManager::class.java.getMethod(
            "createVirtualDisplay", String::class.java, Int::class.javaPrimitiveType,
            Int::class.javaPrimitiveType, Int::class.javaPrimitiveType, Surface::class.java,
        )
        return method.invoke(null, name, width, height, 0, surface) as VirtualDisplay?
            ?: throw IllegalStateException("mirror display returned null")
    }
}
