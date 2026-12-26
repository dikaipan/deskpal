package com.laksa.deskpal.tv

import android.content.Context
import android.graphics.PixelFormat
import android.media.ImageReader
import android.os.Binder
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Surface
import com.laksa.deskpal.desktop.DesktopActivity
import com.laksa.deskpal.desktop.DesktopShell
import com.laksa.deskpal.ipc.DisplayOptions
import com.laksa.deskpal.ipc.IPrivilegedService

/**
 * The desktop on a TV (docs/TV-PLAN.md T1): the same virtual display and shell as a laptop session,
 * drawn straight into a surface on the TV, without encoder or network. While the TV is away the
 * display keeps its apps and draws into an off-screen surface. Main thread only.
 */
object TvDesktop {
    private const val TAG = "DeskpalTv"

    private class Running(
        val service: IPrivilegedService,
        val displayId: Int,
        val dpi: Int,
        var width: Int,
        var height: Int,
        val shell: DesktopShell,
    ) {
        var parking: ImageReader? = null
    }

    private var running: Running? = null

    /** While true the desktop is taken: LinkServer turns laptops away. */
    @Volatile var active = false
        private set

    /** Draws the desktop into [surface], creating it on first use. */
    fun show(context: Context, service: IPrivilegedService, surface: Surface, width: Int, height: Int, dpi: Int) {
        val current = running
        if (current != null) {
            current.service.resizeDisplay(current.displayId, surface, width, height, current.dpi)
            current.parking?.close()
            current.parking = null
            if (width != current.width || height != current.height) {
                current.width = width
                current.height = height
                current.shell.resize(width, height)
            }
            Log.i(TAG, "desktop ${current.displayId} back on the TV ${width}x$height")
            return
        }
        // The token lives as long as this process; the display dies with it.
        val token = Binder()
        val created = service.createDisplay(surface, width, height, dpi, DisplayOptions.DEFAULT, token)
        try {
            service.launchApp(DesktopActivity.COMPONENT, created.displayId, false)
            val shell = DesktopShell(context.applicationContext, service, created.displayId, width, height)
            // The display needs a moment before this process can see it.
            Handler(Looper.getMainLooper()).post {
                if (running?.shell !== shell) return@post
                runCatching { shell.start() }.onFailure { Log.w(TAG, "desktop shell not shown: ${it.message}", it) }
            }
            running = Running(service, created.displayId, dpi, width, height, shell)
            active = true
            Log.i(TAG, "desktop ${created.displayId} on the TV ${width}x$height@$dpi")
        } catch (e: Exception) {
            runCatching { service.destroyDisplay(created.displayId) }
            throw e
        }
    }

    /** The TV surface is going away. Returns only after the display stopped drawing into it. */
    fun park() {
        val current = running ?: return
        if (current.parking != null) return
        val reader = ImageReader.newInstance(current.width, current.height, PixelFormat.RGBA_8888, 2)
        reader.setOnImageAvailableListener({ it.acquireLatestImage()?.close() }, Handler(Looper.getMainLooper()))
        runCatching {
            current.service.resizeDisplay(current.displayId, reader.surface, current.width, current.height, current.dpi)
        }.onSuccess {
            current.parking = reader
            Log.i(TAG, "TV gone; desktop ${current.displayId} kept")
        }.onFailure {
            reader.close()
            Log.w(TAG, "park failed, closing the desktop", it)
            close()
        }
    }

    fun close() {
        val current = running ?: return
        running = null
        active = false
        current.shell.close()
        runCatching { current.service.destroyDisplay(current.displayId) }.onFailure { Log.w(TAG, "destroyDisplay", it) }
        current.parking?.close()
    }
}
