package com.laksa.deskpal.ipc

import android.os.Parcelable
import kotlinx.parcelize.Parcelize

/**
 * Snapshot of what the privileged process can do on this device.
 *
 * Settings values are the raw strings from Settings.Global (null when unset).
 * [hiddenApiErrors] lists hidden API lookups that failed, one "name: error" per entry.
 */
@Parcelize
data class CapabilityReport(
    val sdkInt: Int,
    val release: String,
    val manufacturer: String,
    val model: String,
    val buildId: String,
    val securityPatch: String,

    val uid: Int,
    val pid: Int,
    /** SystemClock.elapsedRealtime() when the privileged process started; stays the same while the daemon survives. */
    val processStartElapsedMs: Long,

    val featureFreeformWindowManagement: Boolean,
    val featureActivitiesOnSecondaryDisplays: Boolean,
    val settingEnableFreeformSupport: String?,
    val settingForceResizableActivities: String?,
    val settingForceDesktopModeOnExternalDisplays: String?,

    /** VIRTUAL_DISPLAY_FLAG_TRUSTED / OWN_DISPLAY_GROUP / ALWAYS_UNLOCKED exist (API 33+). */
    val vdTrustedFlagsSupported: Boolean,
    /** VIRTUAL_DISPLAY_FLAG_OWN_FOCUS / DEVICE_DISPLAY_GROUP exist (API 34+). */
    val vdOwnFocusSupported: Boolean,

    val permCaptureVideoOutput: Boolean,
    val permInjectEvents: Boolean,
    val permManageActivityTasks: Boolean,
    val permWriteSecureSettings: Boolean,

    val hiddenApiErrors: List<String>,
) : Parcelable
