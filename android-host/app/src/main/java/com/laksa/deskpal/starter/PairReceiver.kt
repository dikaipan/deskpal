package com.laksa.deskpal.starter

import com.laksa.deskpal.tr
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.RemoteInput
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import com.laksa.deskpal.BuildConfig
import com.laksa.deskpal.R
import com.laksa.deskpal.privileged.PrivilegedConnection
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/**
 * Pairing code entry from a notification (RemoteInput). Android closes the "pair with code"
 * dialog as soon as the user leaves it, so the code cannot be typed in our activity; the
 * notification shade can be pulled down over the dialog without dismissing it.
 */
class PairReceiver : BroadcastReceiver() {

    override fun onReceive(context: Context, intent: Intent) {
        val code = RemoteInput.getResultsFromIntent(intent)?.getCharSequence(KEY_CODE)?.toString()
            ?: intent.getStringExtra(KEY_CODE).takeIf { BuildConfig.DEBUG }   // adb testing: --es code 123456
            ?: return
        val app = context.applicationContext
        val pending = goAsync()
        showProgress(app, tr("Memasangkan HP…", "Pairing the phone…"))
        CoroutineScope(Dispatchers.Default).launch {
            try {
                val ok = DeskpalStarter.pair(app, code.filter(Char::isDigit))
                if (ok) PrivilegedConnection.connect(app)
                val error = DeskpalStarter.state.value.error
                if (ok) cancel(app) else showResult(app, tr("Gagal. $error", "Failed. $error"))
            } finally {
                pending.finish()
            }
        }
    }

    companion object {
        const val ACTION_PAIR = "com.laksa.deskpal.action.PAIR_CODE"
        private const val KEY_CODE = "code"
        private const val CHANNEL = "pairing"
        private const val NOTIFICATION_ID = 4781

        /** Shows the notification with a text field for the 6-digit code. */
        fun show(context: Context) {
            val manager = context.getSystemService(NotificationManager::class.java)
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL, tr("Aktivasi", "Activation"), NotificationManager.IMPORTANCE_HIGH)
            )
            val input = RemoteInput.Builder(KEY_CODE).setLabel(tr("Kode 6 digit", "6-digit code")).build()
            val pending = PendingIntent.getBroadcast(
                context, 0,
                Intent(context, PairReceiver::class.java).setAction(ACTION_PAIR),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE,
            )
            val action = Notification.Action.Builder(Icon.createWithResource(context, R.drawable.ic_notification), tr("Ketik kode", "Enter code"), pending)
                .addRemoteInput(input)
                .build()
            manager.notify(
                NOTIFICATION_ID,
                Notification.Builder(context, CHANNEL)
                    .setSmallIcon(R.drawable.ic_notification)
                    .setContentTitle(tr("Masukkan kode 6 angka", "Enter the 6-digit code"))
                    .setContentText(tr("Buka \"Pasangkan perangkat dengan kode\", lalu ketik angkanya di sini.", "Open \"Pair device with pairing code\", then type the number here."))
                    .addAction(action)
                    .setOngoing(true)
                    .build(),
            )
        }

        private fun showProgress(context: Context, text: String) = update(context, text, ongoing = true)
        private fun showResult(context: Context, text: String) = update(context, text, ongoing = false)

        private fun update(context: Context, text: String, ongoing: Boolean) {
            val manager = context.getSystemService(NotificationManager::class.java)
            manager.notify(
                NOTIFICATION_ID,
                Notification.Builder(context, CHANNEL)
                    .setSmallIcon(R.drawable.ic_notification)
                    .setContentTitle(tr("Aktivasi", "Activation"))
                    .setContentText(text)
                    .setStyle(Notification.BigTextStyle().bigText(text))
                    .setOngoing(ongoing)
                    .build(),
            )
        }

        fun cancel(context: Context) {
            context.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION_ID)
        }
    }
}
