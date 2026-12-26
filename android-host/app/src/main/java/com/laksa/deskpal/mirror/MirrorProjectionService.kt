package com.laksa.deskpal.mirror

import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.util.Log
import com.laksa.deskpal.Brand
import com.laksa.deskpal.R
import com.laksa.deskpal.link.LinkServer

/** Foreground service (type mediaProjection) that holds one user-approved screen capture. */
class MirrorProjectionService : Service() {

    private var projection: MediaProjection? = null
    private var display: VirtualDisplay? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_END) {
            LinkServer.endSession() // releases the capture, which stops this service
            return START_NOT_STICKY
        }
        startForeground(NOTIFICATION_ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION)
        val target = MirrorCapture.target
        @Suppress("DEPRECATION")
        val data = intent?.getParcelableExtra<Intent>(EXTRA_DATA)
        if (target == null || data == null || projection != null) {
            if (projection == null) stopSelf()
            return START_NOT_STICKY
        }
        try {
            MirrorCapture.onStarting(this)
            val manager = getSystemService(MediaProjectionManager::class.java)
            val granted = checkNotNull(manager.getMediaProjection(Activity.RESULT_OK, data)) { "no projection" }
            projection = granted
            granted.registerCallback(object : MediaProjection.Callback() {
                override fun onStop() {
                    if (projection !== granted) return // our own release()
                    Log.i(TAG, "Android stopped the screen capture")
                    release()
                    MirrorCapture.onStopped(this@MirrorProjectionService)
                    stopSelf()
                }
            }, Handler(Looper.getMainLooper()))
            display = granted.createVirtualDisplay(
                "deskpal-mirror", target.width, target.height, target.dpi,
                DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, target.surface, null, null,
            )
            MirrorCapture.onActive()
        } catch (e: Exception) {
            Log.e(TAG, "screen capture not started", e)
            release()
            MirrorCapture.onStopped(this)
            stopSelf()
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        release()
        super.onDestroy()
    }

    private fun release() {
        display?.release()
        display = null
        val old = projection
        projection = null // first, so onStop() of our own stop() is harmless
        runCatching { old?.stop() }
    }

    private fun notification(): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, getString(R.string.notification_channel_mirror), NotificationManager.IMPORTANCE_LOW)
        )
        val end = PendingIntent.getService(this, 1, Intent(this, javaClass).setAction(ACTION_END),
            PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(getString(R.string.mirror_active_title, Brand.productName(this)))
            .setContentText(getString(R.string.mirror_active_text))
            .setOngoing(true)
            .addAction(Notification.Action.Builder(null, getString(R.string.mirror_stop), end).build())
            .build()
    }

    companion object {
        const val EXTRA_DATA = "data"
        private const val ACTION_END = "com.laksa.deskpal.mirror.END"
        private const val TAG = "DeskpalMirror"
        private const val CHANNEL = "mirror"
        private const val NOTIFICATION_ID = 21
    }
}
