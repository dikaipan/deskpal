package com.laksa.deskpal.starter

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import com.laksa.deskpal.host.HostService

/**
 * Brings the privileged daemon back after a reboot, when the phone was paired before.
 *
 * Calling PrivilegedConnection.connect() straight from here is not enough: the receiver returns
 * at once and the system freezes or kills our cached process before Wi-Fi, mDNS and the ADB
 * start are done. The foreground HostService keeps the process alive and connects by itself.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED) return
        if (!DeskpalStarter.isPaired) return
        Log.i("DeskpalBoot", "boot completed; starting host service")
        runCatching { HostService.start(context) }
            .onFailure { Log.w("DeskpalBoot", "cannot start host service after boot", it) }
    }
}
