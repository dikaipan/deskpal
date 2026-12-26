package com.laksa.deskpal.relay

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.util.Log
import com.laksa.deskpal.R
import com.laksa.deskpal.link.security.TrustStore
import com.laksa.deskpal.tr
import com.laksa.deskpal.ui.RelayOfferActivity
import com.laksa.deskpal.ui.openApproval
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * A trusted laptop on the local network proposes the relay from its invitation (ADR-025). Nothing
 * is saved until the person at the phone's screen taps Allow. The code is secret: never log it.
 */
object RelayOffer {
    const val SAVED = 1
    const val REJECTED = 2
    const val NOT_ALLOWED = 3

    class Request(val session: Int, val laptop: String, val server: String, val code: String, val reply: (Int) -> Unit)

    private const val TAG = "DeskpalRelayOffer"
    private const val CHANNEL = "relay-offer"
    private const val NOTIFICATION = 47
    private val _pending = MutableStateFlow<Request?>(null)
    val pending: StateFlow<Request?> = _pending.asStateFlow()
    private var appContext: Context? = null

    @Synchronized
    fun receive(context: Context, session: Int, laptop: String, fingerprint: String?, remote: Boolean, code: String, reply: (Int) -> Unit) {
        if (remote || fingerprint == null || TrustStore.find(fingerprint) == null) return reply(NOT_ALLOWED)
        val parsed = RelayCode.parse(code) ?: return reply(REJECTED)
        if (RemoteInternet.has(code)) return reply(SAVED)
        val app = context.applicationContext
        appContext = app
        _pending.value = Request(session, laptop, "${parsed.host}:${parsed.port}", code, reply)
        notify(app, laptop)
        // Without the overlay permission Android may refuse this; the notification remains.
        runCatching { openApproval(app, RelayOfferActivity::class.java) }
            .onFailure { Log.w(TAG, "offer screen not opened, notification only: ${it.message}") }
    }

    @Synchronized
    fun decide(request: Request, allow: Boolean) {
        if (_pending.value !== request) return
        clear()
        request.reply(if (allow && RemoteInternet.save(request.code)) SAVED else REJECTED)
    }

    /** The session ended: the laptop offers again next time. */
    @Synchronized
    fun cancel(session: Int) {
        if (_pending.value?.session == session) clear()
    }

    private fun clear() {
        _pending.value = null
        appContext?.getSystemService(NotificationManager::class.java)?.cancel(NOTIFICATION)
    }

    private fun notify(context: Context, laptop: String) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(NotificationChannel(CHANNEL, tr("Remote lewat internet", "Remote over the internet"), NotificationManager.IMPORTANCE_HIGH))
        val open = PendingIntent.getActivity(context, 0, Intent(context, RelayOfferActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        manager.notify(NOTIFICATION, Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(tr("Izinkan remote lewat internet?", "Allow remote over the internet?"))
            .setContentText(tr("Diminta laptop $laptop. Ketuk untuk memutuskan.", "Asked by laptop $laptop. Tap to decide."))
            .setContentIntent(open)
            .setAutoCancel(true)
            .build())
    }
}
