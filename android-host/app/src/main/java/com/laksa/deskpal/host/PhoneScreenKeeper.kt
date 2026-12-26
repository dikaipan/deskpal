package com.laksa.deskpal.host

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.util.Log
import com.laksa.deskpal.ipc.IPrivilegedService
import java.util.concurrent.Executors

/**
 * Keeps the phone screen on (black, dimmed, locked) for the duration of a session, see
 * SessionScreenActivity. If the user presses the power button, the screen is turned back on
 * right away, because on devices where the virtual display shares the phone's power group the
 * desktop would otherwise freeze (docs/measurements/m2.md, finding 3).
 */
class PhoneScreenKeeper(private val context: Context, private val service: IPrivilegedService) {

    private val worker = Executors.newSingleThreadExecutor { Thread(it, "deskpal-screen-keeper") }
    @Volatile private var active = false

    private val screenOff = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (!active) return
            Log.i(TAG, "phone screen turned off during session; turning it back on")
            show()
        }
    }

    fun start() {
        active = true
        context.registerReceiver(screenOff, IntentFilter(Intent.ACTION_SCREEN_OFF))
        show()
    }

    fun stop() {
        if (!active) return
        active = false
        runCatching { context.unregisterReceiver(screenOff) }
        SessionScreenActivity.finishActive()
        worker.shutdown()
    }

    private fun show() {
        worker.execute {
            // Display 0 = the phone's own screen. Started from the shell uid, which may start
            // activities from the background; turnScreenOn wakes the panel over the keyguard.
            runCatching { service.launchApp(SessionScreenActivity.COMPONENT, 0, false) }
                .onFailure { Log.w(TAG, "could not show session screen: ${it.message}") }
        }
    }

    companion object {
        private const val TAG = "DeskpalScreenKeeper"
    }
}
