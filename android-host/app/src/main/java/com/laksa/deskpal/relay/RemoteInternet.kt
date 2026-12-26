package com.laksa.deskpal.relay

import com.laksa.deskpal.tr
import android.content.Context
import com.laksa.deskpal.link.LinkProtocol
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.net.InetAddress

data class RemoteInternetState(val configured: Boolean = false, val enabled: Boolean = false, val status: String = tr("Mati", "Off"))

/**
 * The owner's "Remote lewat internet" switch. The relay runs only while it is on and the secure
 * LinkServer is listening. The code is kept in private preferences (backup is disabled).
 */
object RemoteInternet {
    private const val PREFS = "remote-internet"
    private const val CODE = "code"
    private const val ENABLED = "enabled"

    private val _state = MutableStateFlow(RemoteInternetState())
    val state: StateFlow<RemoteInternetState> = _state.asStateFlow()

    private lateinit var appContext: Context
    private var serving = false
    @Volatile private var host: RelayHost? = null

    private val prefs get() = appContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    @Synchronized
    fun init(context: Context) {
        appContext = context.applicationContext
        _state.value = _state.value.copy(configured = prefs.getString(CODE, null) != null,
            enabled = prefs.getBoolean(ENABLED, false))
    }

    /** True when exactly this code is already saved and switched on. */
    @Synchronized
    fun has(text: String): Boolean = _state.value.enabled && prefs.getString(CODE, null) == text.trim()

    /** False when the text is not a phone code; nothing changes then. */
    @Synchronized
    fun save(text: String): Boolean {
        if (RelayCode.parse(text) == null) return false
        prefs.edit().putString(CODE, text.trim()).putBoolean(ENABLED, true).apply()
        _state.value = _state.value.copy(configured = true, enabled = true)
        restart()
        return true
    }

    @Synchronized
    fun setEnabled(enabled: Boolean) {
        prefs.edit().putBoolean(ENABLED, enabled).apply()
        _state.value = _state.value.copy(enabled = enabled)
        restart()
    }

    @Synchronized
    fun forget() {
        prefs.edit().clear().apply()
        _state.value = RemoteInternetState()
        restart()
    }

    /** Called by LinkServer when its secure server starts or stops. */
    @Synchronized
    fun serving(active: Boolean) {
        if (serving == active) return
        serving = active
        restart()
    }

    fun isRelayPeer(address: InetAddress?, port: Int): Boolean = host?.isRelayPeer(address, port) == true

    private fun restart() {
        host?.let { old -> Thread({ old.stop() }, "deskpal-relay-stop").start() }
        host = null
        val code = if (_state.value.enabled) prefs.getString(CODE, null)?.let(RelayCode::parse) else null
        if (!serving || code == null) {
            _state.value = _state.value.copy(status = if (_state.value.enabled) tr("Menunggu koneksi dinyalakan", "Waiting for the connection to be turned on") else tr("Mati", "Off"))
            return
        }
        var created: RelayHost? = null
        created = RelayHost(code, ::localPort, { text ->
            // A replaced host may still report while closing.
            synchronized(this) { if (host === created) _state.value = _state.value.copy(status = text) }
        })
        host = created
        created.start()
    }

    private fun localPort(stream: Int) = when (stream) {
        1 -> LinkProtocol.PORT_CONTROL
        2 -> LinkProtocol.PORT_VIDEO
        else -> LinkProtocol.PORT_AUDIO
    }
}
