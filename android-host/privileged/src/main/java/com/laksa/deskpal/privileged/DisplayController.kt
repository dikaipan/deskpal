package com.laksa.deskpal.privileged

import android.content.Context
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.os.Build
import android.os.IBinder
import android.util.Log
import android.view.Surface
import com.laksa.deskpal.ipc.CreatedDisplay
import com.laksa.deskpal.ipc.DisplayOptions
import com.laksa.deskpal.privileged.hidden.DisplayWakeLock
import com.laksa.deskpal.privileged.hidden.HiddenApi
import com.laksa.deskpal.privileged.hidden.ImePolicy
import com.laksa.deskpal.privileged.hidden.MirrorDisplay
import com.laksa.deskpal.privileged.hidden.DesktopRotation

/**
 * Creates and owns the virtual displays that the app's encoder surfaces render into
 * (PLAN §3.2-A: the Surface comes from the app process over Binder).
 *
 * Displays are tied to the caller's token: if the app process dies, its displays are released
 * so apps do not keep running on a display nobody watches.
 */
internal class DisplayController(private val context: Context) {

    private val displayManager: DisplayManager = HiddenApi.newDisplayManager(ShellContext(context))

    private class Entry(
        val display: VirtualDisplay,
        val token: IBinder,
        val deathRecipient: IBinder.DeathRecipient,
        val wakeLock: DisplayWakeLock?,
    )

    private val displays = mutableMapOf<Int, Entry>()

    @Synchronized
    fun create(surface: Surface, width: Int, height: Int, dpi: Int, options: Int, token: IBinder): CreatedDisplay {
        require(width in 64..7680 && height in 64..4320) { "invalid size ${width}x$height" }
        require(dpi in 72..640) { "invalid dpi $dpi" }
        require(surface.isValid) { "surface is not valid" }
        if (options and DisplayOptions.MIRROR != 0) return createMirror(surface, width, height, token)

        val preferred = androidFlags(options, extended = true)
        val basic = androidFlags(options, extended = false)
        var fallbackReason: String? = null
        val display = try {
            createVirtualDisplay(surface, width, height, dpi, preferred)
        } catch (e: SecurityException) {
            if (preferred == basic) throw e
            Log.w(TAG, "flags 0x${preferred.toString(16)} rejected, retrying with 0x${basic.toString(16)}", e)
            fallbackReason = "${e.javaClass.simpleName}: ${e.message}"
            createVirtualDisplay(surface, width, height, dpi, basic)
        }
        val flags = if (fallbackReason == null) preferred else basic
        val displayId = display.display.displayId
        // A portrait-only app must not rotate the whole desktop behind the fixed-size encoder.
        // Apply before launching any app; on unsupported ROMs release instead of showing a
        // rotated picture with a different input coordinate system.
        val rotation = try {
            DesktopRotation.apply(displayId)
        } catch (e: Exception) {
            display.release()
            throw IllegalStateException("Cannot keep desktop landscape on this Android version: ${e.message}", e)
        }

        val recipient = IBinder.DeathRecipient {
            Log.i(TAG, "client died, releasing display $displayId")
            destroy(displayId)
        }
        try {
            token.linkToDeath(recipient, 0)
        } catch (e: Exception) {
            display.release()
            throw IllegalStateException("client already dead", e)
        }
        // Only a display with its own power group can stay awake while the phone sleeps.
        val wakeLock = if (flags and FLAG_ALWAYS_UNLOCKED != 0 && flags and FLAG_OWN_DISPLAY_GROUP != 0) {
            DisplayWakeLock.acquire(context, displayId)
        } else {
            null
        }
        val ime = try {
            ImePolicy.hideSoftKeyboard(displayId)
        } catch (e: Throwable) {
            val cause = (e as? java.lang.reflect.InvocationTargetException)?.targetException ?: e
            Log.w(TAG, "IME policy not applied on display $displayId", cause)
            "failed: ${cause.javaClass.simpleName}"
        }
        displays[displayId] = Entry(display, token, recipient, wakeLock)
        Log.i(TAG, "created display $displayId ${width}x$height@$dpi flags=0x${flags.toString(16)} wakeLock=${wakeLock != null} ime=$ime rotation=$rotation")
        return CreatedDisplay(displayId, flags, fallbackReason, wakeLockHeld = wakeLock != null)
    }

    /** Turns the desktop (tall ↔ wide) without recreating it: running apps stay on it. */
    @Synchronized
    fun resize(displayId: Int, surface: Surface, width: Int, height: Int, dpi: Int) {
        require(width in 64..7680 && height in 64..4320) { "invalid size ${width}x$height" }
        require(dpi in 72..640) { "invalid dpi $dpi" }
        require(surface.isValid) { "surface is not valid" }
        val entry = requireNotNull(displays[displayId]) { "unknown display $displayId" }
        entry.display.resize(width, height, dpi)
        entry.display.surface = surface
        Log.i(TAG, "resized display $displayId to ${width}x$height@$dpi")
    }

    /** A copy of the phone's screen: no rotation lock, IME policy or wake lock, the phone keeps behaving as usual. */
    private fun createMirror(surface: Surface, width: Int, height: Int, token: IBinder): CreatedDisplay {
        val display = MirrorDisplay.create(MIRROR_NAME, width, height, surface)
        val displayId = display.display.displayId
        val recipient = IBinder.DeathRecipient {
            Log.i(TAG, "client died, releasing mirror $displayId")
            destroy(displayId)
        }
        try {
            token.linkToDeath(recipient, 0)
        } catch (e: Exception) {
            display.release()
            throw IllegalStateException("client already dead", e)
        }
        displays[displayId] = Entry(display, token, recipient, null)
        Log.i(TAG, "mirroring display 0 into $displayId ${width}x$height")
        return CreatedDisplay(displayId, 0, null, wakeLockHeld = false)
    }

    @Synchronized
    fun destroy(displayId: Int) {
        val entry = displays.remove(displayId) ?: return
        runCatching { entry.token.unlinkToDeath(entry.deathRecipient, 0) }
        entry.wakeLock?.release()
        entry.display.release()
        Log.i(TAG, "released display $displayId")
    }

    private fun createVirtualDisplay(surface: Surface, width: Int, height: Int, dpi: Int, flags: Int): VirtualDisplay =
        displayManager.createVirtualDisplay(DISPLAY_NAME, width, height, dpi, surface, flags)
            ?: throw IllegalStateException("createVirtualDisplay returned null")

    /**
     * Maps [options] to VIRTUAL_DISPLAY_FLAG_* for this Android version. Values from AOSP
     * DisplayManager; version requirements are listed in docs/compat.md.
     * [extended] = false drops every flag that needs a special permission, as a fallback.
     */
    private fun androidFlags(options: Int, extended: Boolean): Int {
        var flags = FLAG_PUBLIC or FLAG_OWN_CONTENT_ONLY or FLAG_SUPPORTS_TOUCH or
            FLAG_ROTATES_WITH_CONTENT or FLAG_DESTROY_CONTENT_ON_REMOVAL
        if (!extended) return flags

        val sdk = Build.VERSION.SDK_INT
        if (sdk >= Build.VERSION_CODES.TIRAMISU) {
            flags = flags or FLAG_TRUSTED or FLAG_OWN_DISPLAY_GROUP or FLAG_TOUCH_FEEDBACK_DISABLED
            if (options and DisplayOptions.ALWAYS_UNLOCKED != 0) flags = flags or FLAG_ALWAYS_UNLOCKED
        }
        if (sdk >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE && options and DisplayOptions.OWN_FOCUS != 0) {
            flags = flags or FLAG_OWN_FOCUS
        }
        // Decorations require TRUSTED on recent versions, so only ask for them together.
        if (options and DisplayOptions.SYSTEM_DECORATIONS != 0 && flags and FLAG_TRUSTED != 0) {
            flags = flags or FLAG_SHOULD_SHOW_SYSTEM_DECORATIONS
        }
        return flags
    }

    companion object {
        private const val TAG = "DeskpalDisplay"
        private const val DISPLAY_NAME = "deskpal-desktop"
        private const val MIRROR_NAME = "deskpal-mirror"

        // android.hardware.display.DisplayManager.VIRTUAL_DISPLAY_FLAG_* (public and @hide)
        const val FLAG_PUBLIC = 1 shl 0
        const val FLAG_OWN_CONTENT_ONLY = 1 shl 3
        const val FLAG_SUPPORTS_TOUCH = 1 shl 6
        const val FLAG_ROTATES_WITH_CONTENT = 1 shl 7
        const val FLAG_DESTROY_CONTENT_ON_REMOVAL = 1 shl 8
        const val FLAG_SHOULD_SHOW_SYSTEM_DECORATIONS = 1 shl 9
        const val FLAG_TRUSTED = 1 shl 10
        const val FLAG_OWN_DISPLAY_GROUP = 1 shl 11
        const val FLAG_ALWAYS_UNLOCKED = 1 shl 12
        const val FLAG_TOUCH_FEEDBACK_DISABLED = 1 shl 13
        const val FLAG_OWN_FOCUS = 1 shl 14
    }
}
