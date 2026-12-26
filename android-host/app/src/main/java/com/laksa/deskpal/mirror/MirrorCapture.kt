package com.laksa.deskpal.mirror

import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Presentation
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.Surface
import android.widget.TextView
import com.laksa.deskpal.Brand
import com.laksa.deskpal.R
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

enum class CaptureState { IDLE, WAITING_CONSENT, ACTIVE, PAUSED }

/**
 * Screen capture without Deskpal Starter. A session [request]s it; Android's consent dialog is
 * shown on the phone every time (MirrorConsentActivity), and MirrorProjectionService renders into
 * the session's encoder surface. When Android ends the capture (for example when the phone is
 * locked), the state becomes PAUSED and a "Lanjutkan" notification asks for a new consent.
 */
object MirrorCapture {
    private const val TAG = "DeskpalMirror"
    private const val CHANNEL_REQUEST = "mirror-request"
    private const val NOTIFICATION_REQUEST = 20

    class Target(val surface: Surface, val width: Int, val height: Int, val dpi: Int, val onStarted: () -> Unit)

    private val _state = MutableStateFlow(CaptureState.IDLE)
    val state: StateFlow<CaptureState> = _state.asStateFlow()

    /** Non-null while a session wants the screen. */
    @Volatile var target: Target? = null
        private set

    private val main = Handler(Looper.getMainLooper())
    private var waiting: VirtualDisplay? = null // main thread
    private var waitingText: Presentation? = null // main thread

    fun request(context: Context, wanted: Target) {
        val app = context.applicationContext
        target = wanted
        _state.value = CaptureState.WAITING_CONSENT
        main.post { if (target === wanted) showWaiting(app, wanted) }
        notifyRequest(app, paused = false)
        // Android only lets a background app open a screen in some cases (overlay permission,
        // accessibility service); the notification above always works.
        if (!app.getSystemService(KeyguardManager::class.java).isKeyguardLocked) {
            runCatching { app.startActivity(consentIntent(app)) }
        }
    }

    /** The session ended: stop capturing and forget the request. */
    fun release(context: Context) {
        val app = context.applicationContext
        target = null
        _state.value = CaptureState.IDLE
        main.post { hideWaiting() }
        app.stopService(Intent(app, MirrorProjectionService::class.java))
        app.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION_REQUEST)
    }

    /** Projection service, main thread: the surface must be free before the new display connects. */
    fun onStarting(context: Context) {
        hideWaiting()
        context.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION_REQUEST)
    }

    fun onActive() {
        _state.value = CaptureState.ACTIVE
        target?.onStarted?.invoke()
    }

    /** Android stopped the capture, or it could not start. */
    fun onStopped(context: Context) {
        val wanted = target ?: return
        _state.value = CaptureState.PAUSED
        main.post { if (target === wanted && _state.value == CaptureState.PAUSED) showWaiting(context.applicationContext, wanted) }
        notifyRequest(context.applicationContext, paused = true)
    }

    private fun consentIntent(context: Context) =
        Intent(context, MirrorConsentActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    private fun notifyRequest(context: Context, paused: Boolean) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_REQUEST, context.getString(R.string.notification_channel_mirror_request),
                NotificationManager.IMPORTANCE_HIGH)
        )
        val open = PendingIntent.getActivity(context, 0, consentIntent(context),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val name = Brand.productName(context)
        val builder = Notification.Builder(context, CHANNEL_REQUEST)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(context.getString(if (paused) R.string.mirror_resume_title else R.string.mirror_request_title, name))
            .setContentText(context.getString(if (paused) R.string.mirror_resume_text else R.string.mirror_request_text))
            .setContentIntent(open)
            .setOngoing(true)
        if (paused) builder.addAction(Notification.Action.Builder(null, context.getString(R.string.mirror_resume), open).build())
        runCatching { manager.notify(NOTIFICATION_REQUEST, builder.build()) }
            .onFailure { Log.w(TAG, "consent notification not shown: ${it.message}") }
    }

    /** A private display of our own with one line of text, so the laptop is not left with a blank or frozen picture. */
    private fun showWaiting(context: Context, wanted: Target) {
        hideWaiting()
        runCatching {
            val display = context.getSystemService(DisplayManager::class.java).createVirtualDisplay(
                "deskpal-mirror-wait", wanted.width, wanted.height, wanted.dpi, wanted.surface,
                DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY,
            )
            waiting = display
            waitingText = Presentation(context, display.display).apply {
                setContentView(TextView(context).apply {
                    setText(R.string.mirror_waiting_screen)
                    setTextColor(Color.rgb(217, 242, 234))
                    setBackgroundColor(Color.rgb(12, 42, 37))
                    textSize = 20f
                    gravity = Gravity.CENTER
                })
                show()
            }
        }.onFailure { Log.w(TAG, "waiting screen not shown: ${it.message}") }
    }

    private fun hideWaiting() {
        runCatching { waitingText?.dismiss() }
        waitingText = null
        waiting?.release()
        waiting = null
    }
}
