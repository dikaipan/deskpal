package com.laksa.deskpal.ui

import android.app.Activity
import android.content.Context
import android.content.Intent
import com.laksa.deskpal.mirror.MirrorControlService

/**
 * Opens a screen that waits for the person's answer. Android only lets an app do this from the
 * background with "Display over other apps" or through a running accessibility service, so the
 * service is used when it is on. The caller's notification remains as the fallback.
 */
internal fun openApproval(context: Context, screen: Class<out Activity>) {
    val from = MirrorControlService.instance ?: context
    from.startActivity(Intent(from, screen).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}
