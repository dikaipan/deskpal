package com.laksa.deskpal.link

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.Log
import com.laksa.deskpal.Brand
import com.laksa.deskpal.R
import com.laksa.deskpal.link.security.PairingCode
import com.laksa.deskpal.ui.PairingActivity
import com.laksa.deskpal.ui.openApproval
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.util.concurrent.CompletableFuture
import java.util.concurrent.atomic.AtomicInteger

enum class PairingDecision { TRUST, ONCE, REJECT }

class PairingRequest(val id: Int, val laptopName: String, val code: String, val expiresAtMs: Long) {
    val decision = CompletableFuture<PairingDecision>()
}

/**
 * Asks the person holding the phone whether a new laptop may connect (ADR-009): a full-screen
 * pairing screen plus a notification with the same choices, in case the screen cannot open.
 * One request at a time; LinkServer rejects a second laptop while one is pending.
 */
object PairingManager {
    private const val TAG = "DeskpalPairing"
    private const val CHANNEL_ID = "pairing"
    private const val NOTIFICATION_ID = 47
    private val ids = AtomicInteger()

    private val _pending = MutableStateFlow<PairingRequest?>(null)
    val pending: StateFlow<PairingRequest?> = _pending.asStateFlow()

    fun request(context: Context, laptopName: String, code: String, timeoutMs: Long): PairingRequest {
        val request = PairingRequest(ids.incrementAndGet(), laptopName, code, System.currentTimeMillis() + timeoutMs)
        _pending.value = request
        request.decision.whenComplete { _, _ -> finish(context, request) }
        showNotification(context, request)
        // Allowed from the background: the app holds SYSTEM_ALERT_WINDOW (M5).
        runCatching {
            openApproval(context, PairingActivity::class.java)
        }.onFailure { Log.w(TAG, "pairing screen not opened, notification only: ${it.message}") }
        Log.i(TAG, "pairing request ${request.id} from '$laptopName'")
        return request
    }

    fun decide(id: Int, decision: PairingDecision) {
        val request = _pending.value ?: return
        if (request.id == id) request.decision.complete(decision)
    }

    /** The laptop went away, said no, or time ran out. */
    fun cancel(request: PairingRequest) {
        request.decision.complete(PairingDecision.REJECT)
    }

    private fun finish(context: Context, request: PairingRequest) {
        _pending.compareAndSet(request, null)
        context.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION_ID)
    }

    private fun showNotification(context: Context, request: PairingRequest) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_ID, context.getString(R.string.notification_channel_pairing), NotificationManager.IMPORTANCE_HIGH)
        )
        fun action(decision: PairingDecision, label: Int): Notification.Action {
            val intent = Intent(context, PairingActionReceiver::class.java)
                .putExtra(PairingActionReceiver.EXTRA_ID, request.id)
                .putExtra(PairingActionReceiver.EXTRA_DECISION, decision.name)
            val pending = PendingIntent.getBroadcast(
                context, request.id * 4 + decision.ordinal, intent,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            return Notification.Action.Builder(null, context.getString(label), pending).apply {
                // A locked phone must be unlocked before it can trust a laptop.
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && decision != PairingDecision.REJECT) setAuthenticationRequired(true)
            }.build()
        }
        val open = PendingIntent.getActivity(
            context, 0, Intent(context, PairingActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val notification = Notification.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(context.getString(R.string.pairing_title, Brand.linkName(context)))
            .setContentText(context.getString(R.string.pairing_text, request.laptopName, PairingCode.display(request.code)))
            .setContentIntent(open)
            .setCategory(Notification.CATEGORY_CALL)
            .setTimeoutAfter(request.expiresAtMs - System.currentTimeMillis())
            .addAction(action(PairingDecision.TRUST, R.string.pairing_trust))
            .addAction(action(PairingDecision.ONCE, R.string.pairing_once))
            .addAction(action(PairingDecision.REJECT, R.string.pairing_reject))
            .build()
        manager.notify(NOTIFICATION_ID, notification)
    }
}

/** Notification buttons of a pairing request. Not exported: only our own PendingIntents reach it. */
class PairingActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getIntExtra(EXTRA_ID, -1)
        val decision = intent.getStringExtra(EXTRA_DECISION)?.let { runCatching { PairingDecision.valueOf(it) }.getOrNull() } ?: return
        PairingManager.decide(id, decision)
    }

    companion object {
        const val EXTRA_ID = "id"
        const val EXTRA_DECISION = "decision"
    }
}
