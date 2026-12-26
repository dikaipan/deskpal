package com.laksa.deskpal.privileged.hidden

import android.content.Context
import android.os.Build
import android.os.PowerManager
import android.util.Log

/**
 * Keeps one virtual display's power group awake while the phone itself sleeps.
 *
 * With VIRTUAL_DISPLAY_FLAG_OWN_DISPLAY_GROUP the display has its own power group. When the
 * phone is locked (power button / screen timeout) Android puts every group to sleep and stops
 * the activities on our display (measured on Fold5, docs/measurements/m2.md). A screen wake lock
 * bound to that display (hidden PowerManager.newWakeLock(int, String, int displayId), API 33+)
 * keeps only that group awake, without turning the phone's own screen on.
 */
internal class DisplayWakeLock private constructor(private val wakeLock: PowerManager.WakeLock) {

    fun release() {
        runCatching { if (wakeLock.isHeld) wakeLock.release() }
    }

    companion object {
        private const val TAG = "DeskpalWakeLock"

        /** Returns null (and logs why) when not supported on this version/ROM. */
        fun acquire(context: Context, displayId: Int): DisplayWakeLock? {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return null
            return try {
                val power = context.getSystemService(PowerManager::class.java)
                val method = PowerManager::class.java.getMethod(
                    "newWakeLock", Int::class.javaPrimitiveType, String::class.java, Int::class.javaPrimitiveType,
                )
                @Suppress("DEPRECATION")
                val level = PowerManager.SCREEN_BRIGHT_WAKE_LOCK
                val lock = method.invoke(power, level, "deskpal:display-$displayId", displayId) as PowerManager.WakeLock
                lock.setReferenceCounted(false)
                lock.acquire()
                Log.i(TAG, "display $displayId wake lock held")
                DisplayWakeLock(lock)
            } catch (e: Throwable) {
                val cause = (e as? java.lang.reflect.InvocationTargetException)?.targetException ?: e
                Log.w(TAG, "display wake lock unavailable: ${cause.javaClass.simpleName}: ${cause.message}")
                null
            }
        }
    }
}
