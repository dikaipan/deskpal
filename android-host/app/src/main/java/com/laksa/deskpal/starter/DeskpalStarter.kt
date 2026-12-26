package com.laksa.deskpal.starter

import com.laksa.deskpal.tr
import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.provider.Settings
import android.util.Log
import com.laksa.deskpal.BuildConfig
import com.laksa.deskpal.adb.AdbConnection
import com.laksa.deskpal.adb.AdbDiscovery
import com.laksa.deskpal.adb.AdbKey
import com.laksa.deskpal.adb.PairingClient
import com.laksa.deskpal.privileged.BinderProvider
import com.laksa.deskpal.privileged.PrivilegedMain
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext

data class StarterState(
    /** This app's key was accepted by adbd at least once (pairing done). */
    val paired: Boolean = false,
    /** Short description of what is running now, or null when idle. */
    val busy: String? = null,
    /** Last failure, in plain language, or null. */
    val error: String? = null,
)

/**
 * Deskpal Starter (ADR-004): the app is its own ADB client for Wireless debugging on this phone.
 * [pair] pairs once with the 6-digit code; [startDaemon] connects over ADB-over-TLS and launches
 * the privileged process (shell uid) with `app_process`, which then hands its Binder to
 * [BinderProvider].
 */
object DeskpalStarter {
    private const val TAG = "DeskpalStarter"
    private const val PREFS = "starter"
    private const val KEY_PAIRED = "paired"
    private const val ADB_WIFI_SETTING = "adb_wifi_enabled"

    private val _state = MutableStateFlow(StarterState())
    val state: StateFlow<StarterState> = _state.asStateFlow()

    fun init(context: Context) {
        val paired = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(KEY_PAIRED, false)
        _state.value = _state.value.copy(paired = paired)
    }

    val isPaired: Boolean get() = _state.value.paired

    /** Pairs with adbd. The phone must show the "Pair device with pairing code" dialog. */
    suspend fun pair(context: Context, code: String): Boolean = withContext(Dispatchers.IO) {
        val app = context.applicationContext
        _state.value = _state.value.copy(busy = tr("Mencari kotak kode di HP…", "Looking for the code box on the phone…"), error = null)
        try {
            val endpoint = AdbDiscovery(app).findPairing()
                ?: return@withContext fail(tr("Kotak kode tidak ditemukan. Buka Opsi pengembang → Debugging nirkabel → \"Pasangkan perangkat dengan kode\", biarkan terbuka, lalu coba lagi.", "Code box not found. Open Developer options → Wireless debugging → \"Pair device with pairing code\", keep it open, then try again."))
            _state.value = _state.value.copy(busy = tr("Memasangkan…", "Pairing…"))
            Log.i(TAG, "pairing with ${endpoint.host}:${endpoint.port}")
            PairingClient(AdbKey.loadOrCreate(app)).pair(endpoint.host, endpoint.port, code.trim(), "deskpal@${android.os.Build.MODEL}")
            markPaired(app, true)
            _state.value = _state.value.copy(paired = true, busy = null, error = null)
            true
        } catch (e: Exception) {
            Log.w(TAG, "pairing failed", e)
            fail(tr("Kode salah atau sudah kedaluwarsa. Buka lagi kotak kode di HP dan masukkan angka yang baru.", "Wrong or expired code. Open the code box again and enter the new number."))
        }
    }

    /** Launches (or re-launches) the privileged daemon. Returns null on success, else an error message. */
    suspend fun startDaemon(context: Context): String? = withContext(Dispatchers.IO) {
        val app = context.applicationContext
        _state.value = _state.value.copy(busy = tr("Mengaktifkan…", "Activating…"), error = null)
        try {
            ensureWirelessDebuggingOn(app)
            // On an unapproved Wi-Fi network Android opens its own confirmation dialog and
            // immediately switches adb_wifi_enabled back off. mDNS can still advertise the old
            // port briefly, so check the setting before attempting that stale endpoint.
            delay(500)
            if (Settings.Global.getInt(app.contentResolver, ADB_WIFI_SETTING, 0) != 1) {
                return@withContext failMessage(
                    tr("Android mematikan Debugging nirkabel. Setujui dialog izin jaringan Wi-Fi di HP, lalu coba lagi.", "Android turned Wireless debugging off. Accept the Wi-Fi permission dialog on the phone, then try again."),
                )
            }
            val endpoint = AdbDiscovery(app).findConnect()
                ?: return@withContext failMessage(tr("Debugging nirkabel belum menyala atau HP tidak tersambung Wi-Fi.", "Wireless debugging is off or the phone is not on Wi-Fi."))
            val output = AdbConnection.connect(endpoint.host, endpoint.port, AdbKey.loadOrCreate(app)).use { adb ->
                adb.shell(startCommand(app))
            }
            Log.i(TAG, "start output: ${output.trim()}")
            markPaired(app, true)
            _state.value = _state.value.copy(paired = true, busy = null, error = null)
            null
        } catch (e: Exception) {
            Log.w(TAG, "start failed", e)
            failMessage(tr("Aktivasi gagal. Pastikan Wi-Fi tersambung dan Debugging nirkabel menyala. Bila tetap gagal, pasangkan dari awal.", "Activation failed. Check that Wi-Fi is connected and Wireless debugging is on. If it keeps failing, pair from scratch."))
        }
    }

    /**
     * After a reboot (or a Wi-Fi change) Android switches Wireless debugging off. Once the shell
     * has granted us WRITE_SECURE_SETTINGS (see [startCommand]) we can switch it back on ourselves.
     */
    private fun ensureWirelessDebuggingOn(context: Context) {
        val resolver = context.contentResolver
        if (Settings.Global.getInt(resolver, ADB_WIFI_SETTING, 0) == 1) return
        if (context.checkSelfPermission(Manifest.permission.WRITE_SECURE_SETTINGS) != PackageManager.PERMISSION_GRANTED) return
        Log.i(TAG, "Wireless debugging is off; switching it on")
        Settings.Global.putInt(resolver, ADB_WIFI_SETTING, 1)
    }

    private fun startCommand(context: Context): String {
        val apk = context.applicationInfo.sourceDir
        val authority = BinderProvider.authority(context.packageName)
        val main = PrivilegedMain::class.java.name
        // The pm grant makes the app able to switch Wireless debugging on after a reboot.
        return "pm grant ${context.packageName} android.permission.WRITE_SECURE_SETTINGS; " +
            "CLASSPATH=$apk setsid nohup app_process /system/bin --nice-name=deskpal_privileged " +
            "$main $authority ${BuildConfig.VERSION_CODE} >/dev/null 2>&1 & sleep 2; echo started"
    }

    private fun markPaired(context: Context, paired: Boolean) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean(KEY_PAIRED, paired).apply()
    }

    private fun fail(message: String): Boolean {
        failMessage(message)
        return false
    }

    private fun failMessage(message: String): String {
        _state.value = _state.value.copy(busy = null, error = message)
        return message
    }
}
