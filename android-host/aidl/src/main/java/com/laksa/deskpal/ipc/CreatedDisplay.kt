package com.laksa.deskpal.ipc

import android.os.Parcelable
import kotlinx.parcelize.Parcelize

/**
 * Result of IPrivilegedService.createDisplay().
 *
 * [flags] are the Android VIRTUAL_DISPLAY_FLAG_* bits actually used. When the system rejected
 * the preferred flags, [fallbackReason] holds the error of the first attempt.
 * [wakeLockHeld]: the display is kept awake while the phone sleeps (see DisplayWakeLock).
 */
@Parcelize
data class CreatedDisplay(
    val displayId: Int,
    val flags: Int,
    val fallbackReason: String?,
    val wakeLockHeld: Boolean,
) : Parcelable

/** Bits for the `options` argument of IPrivilegedService.createDisplay(). */
object DisplayOptions {
    /** Let the system add decorations (launcher, navigation bar) if the ROM provides them. */
    const val SYSTEM_DECORATIONS = 1 shl 0

    /** Keep the display drawing and its apps running while the phone is locked (API 33+). */
    const val ALWAYS_UNLOCKED = 1 shl 1

    /** Give the display its own input focus instead of sharing the phone's (API 34+). */
    const val OWN_FOCUS = 1 shl 2

    /** Show the phone's own screen (display 0) instead of creating a desktop (R6, Android 14+). */
    const val MIRROR = 1 shl 3

    const val DEFAULT = ALWAYS_UNLOCKED or OWN_FOCUS
}
