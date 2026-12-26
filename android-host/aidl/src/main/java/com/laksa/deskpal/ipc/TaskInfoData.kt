package com.laksa.deskpal.ipc

import android.os.Parcelable
import kotlinx.parcelize.Parcelize

/**
 * One task (app window) on a display, for the desktop taskbar (M5).
 * Ordered front to back in IPrivilegedService.listTasks(); the first visible one is on top.
 * Bounds are in display pixels; [windowingMode] is android.app.WindowConfiguration's value
 * (1 = fullscreen, 5 = freeform). [minimized] = hidden through minimizeTask().
 */
@Parcelize
data class TaskInfoData(
    val taskId: Int,
    val packageName: String,
    val activity: String,
    val windowingMode: Int,
    val left: Int,
    val top: Int,
    val right: Int,
    val bottom: Int,
    val visible: Boolean,
    val minimized: Boolean,
) : Parcelable
