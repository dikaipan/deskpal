package com.laksa.deskpal.privileged

import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Process
import android.provider.Settings
import com.laksa.deskpal.ipc.CapabilityReport
import com.laksa.deskpal.privileged.hidden.HiddenApi

internal class CapabilityProbe(private val context: Context) {

    fun run(): CapabilityReport {
        val pm = context.packageManager
        return CapabilityReport(
            sdkInt = Build.VERSION.SDK_INT,
            release = Build.VERSION.RELEASE,
            manufacturer = Build.MANUFACTURER,
            model = Build.MODEL,
            buildId = Build.DISPLAY,
            securityPatch = Build.VERSION.SECURITY_PATCH,

            uid = Process.myUid(),
            pid = Process.myPid(),
            processStartElapsedMs = PrivilegedService.startElapsedMs,

            featureFreeformWindowManagement = pm.hasSystemFeature(PackageManager.FEATURE_FREEFORM_WINDOW_MANAGEMENT),
            featureActivitiesOnSecondaryDisplays = pm.hasSystemFeature(PackageManager.FEATURE_ACTIVITIES_ON_SECONDARY_DISPLAYS),
            settingEnableFreeformSupport = globalSetting("enable_freeform_support"),
            settingForceResizableActivities = globalSetting("force_resizable_activities"),
            settingForceDesktopModeOnExternalDisplays = globalSetting("force_desktop_mode_on_external_displays"),

            vdTrustedFlagsSupported = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU,
            vdOwnFocusSupported = Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE,

            permCaptureVideoOutput = granted("android.permission.CAPTURE_VIDEO_OUTPUT"),
            permInjectEvents = granted("android.permission.INJECT_EVENTS"),
            permManageActivityTasks = granted("android.permission.MANAGE_ACTIVITY_TASKS"),
            permWriteSecureSettings = granted("android.permission.WRITE_SECURE_SETTINGS"),

            hiddenApiErrors = HiddenApi.probe(),
        )
    }

    private fun granted(permission: String): Boolean =
        context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    /**
     * Reads a Settings.Global value.
     *
     * The ContentResolver path sends our app's package name with the shell uid, which some ROMs
     * (Samsung One UI 8, Android 16) reject with SecurityException. Fall back to the `settings`
     * shell command, which runs as shell and is always allowed.
     */
    private fun globalSetting(key: String): String? =
        try {
            Settings.Global.getString(context.contentResolver, key)
        } catch (_: SecurityException) {
            settingsCommand("get", "global", key)
        }

    private fun settingsCommand(vararg args: String): String? =
        try {
            val process = ProcessBuilder(listOf("settings") + args).redirectErrorStream(true).start()
            val output = process.inputStream.bufferedReader().readText().trim()
            if (process.waitFor() != 0) "error: $output" else output.takeUnless { it == "null" }
        } catch (e: Exception) {
            "error: ${e.javaClass.simpleName}"
        }
}
