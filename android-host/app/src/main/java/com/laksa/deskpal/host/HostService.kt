package com.laksa.deskpal.host

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.IBinder
import android.util.Log
import com.laksa.deskpal.Brand
import com.laksa.deskpal.R
import com.laksa.deskpal.link.LinkServer
import com.laksa.deskpal.mirror.HostMode
import com.laksa.deskpal.privileged.PrivilegedConnection
import com.laksa.deskpal.privileged.PrivilegedStatus
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.collect
import com.laksa.deskpal.ui.MainActivity
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

data class HostState(val running: Boolean = false, val wifiLockHeld: Boolean = false)

/**
 * Foreground service that keeps the host session alive while the UI is gone:
 * holds the low-latency Wi-Fi lock and keeps the privileged daemon connection bound.
 * Foreground type: connectedDevice (docs/adr/003-foreground-service-type.md).
 */
class HostService : Service() {

    private var wifiLock: WifiManager.WifiLock? = null
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var notificationJob: Job? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopSelf()
            return START_NOT_STICKY
        }
        startForeground(NOTIFICATION_ID, buildNotification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
        acquireWifiLock()
        PrivilegedConnection.connect(this)
        // Deskpal Link listens (TLS + discovery) whenever the host service runs, so a laptop can
        // find the phone without the app being opened (ADR-009).
        HostMode.init(this)
        LinkServer.startSecure(this)
        if (notificationJob == null) notificationJob = scope.launch {
            combine(LinkServer.state, PrivilegedConnection.status, HostMode.mode) { link, privileged, mode ->
                // Mirror mode works without Deskpal Starter.
                hostNotificationState(link, privileged is PrivilegedStatus.Connected || mode == HostMode.MIRROR)
            }.distinctUntilChanged().collect { notice ->
                getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, buildNotification(notice))
            }
        }
        _state.value = HostState(running = true, wifiLockHeld = wifiLock?.isHeld == true)
        return START_STICKY
    }

    override fun onDestroy() {
        scope.cancel()
        LinkServer.stop()
        wifiLock?.let { if (it.isHeld) it.release() }
        wifiLock = null
        _state.value = HostState()
        stopForeground(STOP_FOREGROUND_REMOVE)
        super.onDestroy()
    }

    private fun acquireWifiLock() {
        if (wifiLock?.isHeld == true) return
        val wifi = getSystemService(WifiManager::class.java)
        // Note: Android only honours LOW_LATENCY while the app is in the foreground with the
        // screen on; the lock still prevents the radio from entering power-save otherwise.
        // Measured effect is tracked in M3 (docs/measurements/).
        wifiLock = wifi.createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "deskpal:host").apply {
            setReferenceCounted(false)
            try {
                acquire()
            } catch (e: Exception) {
                Log.w(TAG, "Wi-Fi lock not acquired", e)
            }
        }
    }

    private fun buildNotification(notice: HostNotice = hostNotificationState(LinkServer.state.value,
        PrivilegedConnection.status.value is PrivilegedStatus.Connected || HostMode.mode.value == HostMode.MIRROR)): Notification {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_ID, getString(R.string.notification_channel_host), NotificationManager.IMPORTANCE_LOW)
        )
        val openApp = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE
        )
        return Notification.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(getString(R.string.notification_host_title, Brand.productName(this)))
            .setContentText(when (notice.kind) {
                HostNoticeKind.WAITING -> getString(R.string.notification_host_text)
                HostNoticeKind.CONNECTED -> getString(R.string.notification_host_connected, notice.detail)
                HostNoticeKind.RECOVERING -> getString(R.string.notification_host_recovering)
                HostNoticeKind.STARTER_REQUIRED -> getString(R.string.notification_host_starter)
                HostNoticeKind.STOPPED -> getString(R.string.notification_host_stopped)
                HostNoticeKind.FAILED -> getString(R.string.notification_host_failed, notice.detail)
                HostNoticeKind.INSECURE -> getString(R.string.notification_host_insecure)
            })
            .setContentIntent(openApp)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .build()
    }

    companion object {
        private const val TAG = "DeskpalHost"
        private const val CHANNEL_ID = "host"
        private const val NOTIFICATION_ID = 1
        private const val ACTION_STOP = "com.laksa.deskpal.host.STOP"

        private val _state = MutableStateFlow(HostState())
        val state: StateFlow<HostState> = _state.asStateFlow()

        fun start(context: Context) {
            context.startForegroundService(Intent(context, HostService::class.java))
        }

        fun stop(context: Context) {
            context.startService(Intent(context, HostService::class.java).setAction(ACTION_STOP))
        }
    }
}
