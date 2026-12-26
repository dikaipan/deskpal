package com.laksa.deskpal.privileged

import com.laksa.deskpal.tr
import android.content.Context
import android.os.IBinder
import android.os.SystemClock
import android.util.Log
import com.laksa.deskpal.BuildConfig
import com.laksa.deskpal.ipc.CapabilityReport
import com.laksa.deskpal.ipc.IPrivilegedService
import com.laksa.deskpal.starter.DeskpalStarter
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

sealed interface PrivilegedStatus {
    data object Disconnected : PrivilegedStatus
    data object Binding : PrivilegedStatus
    data class Connected(
        val service: IPrivilegedService,
        val report: CapabilityReport?,
        val lastPingRttMicros: Long?,
    ) : PrivilegedStatus
    data class Failed(val message: String) : PrivilegedStatus
}

/**
 * Owns the Binder to the privileged process (shell uid), started by [DeskpalStarter] (ADR-004).
 *
 * The process is a daemon: it outlives our app process and pushes its Binder to [BinderProvider]
 * whenever it is started or asked. On [connect] we first wait for a running daemon to deliver again
 * (the daemon watches for our process); only when none does we start one through Wireless debugging.
 * While [connect] is active, a lost connection is re-established with backoff (PLAN §3.2-D).
 */
object PrivilegedConnection {
    private const val TAG = "DeskpalPrivConn"
    private const val DELIVERY_WAIT_MS = 2_500L
    private const val START_WAIT_MS = 8_000L

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val _status = MutableStateFlow<PrivilegedStatus>(PrivilegedStatus.Disconnected)
    val status: StateFlow<PrivilegedStatus> = _status.asStateFlow()

    @Volatile private var wanted = false
    private var attachJob: Job? = null
    private var retryAttempt = 0
    private lateinit var appContext: Context

    /** Called by [BinderProvider] when the daemon delivers its Binder. */
    fun onBinderReceived(binder: IBinder) {
        if (!binder.pingBinder()) return
        val current = _status.value
        if (current is PrivilegedStatus.Connected && current.service.asBinder() == binder) return
        val service = IPrivilegedService.Stub.asInterface(binder)
        scope.launch { acceptOrReplace(binder, service) }
    }

    /** A daemon left over from an older build is replaced instead of used. */
    private suspend fun acceptOrReplace(binder: IBinder, service: IPrivilegedService) {
        val version = runCatching { service.version }.getOrNull()
        if (version != BuildConfig.VERSION_CODE) {
            Log.w(TAG, "daemon version $version != ${BuildConfig.VERSION_CODE}; replacing it")
            if (DeskpalStarter.isPaired && wanted) DeskpalStarter.startDaemon(appContext)
            return
        }
        retryAttempt = 0
        binder.linkToDeath({ onLost("privileged process died") }, 0)
        _status.value = PrivilegedStatus.Connected(service, report = null, lastPingRttMicros = null)
        // The daemon may come from somewhere else (the laptop over USB): a retry that is still
        // pending must not overwrite this connection.
        attachJob?.cancel()
        scope.launch { refreshReport() }
    }

    fun connect(context: Context) {
        appContext = context.applicationContext
        wanted = true
        val current = _status.value
        if (current is PrivilegedStatus.Connected || attachJob?.isActive == true) return
        attachJob = scope.launch { attach() }
    }

    /** Stops re-connecting. The daemon keeps running; use [stopDaemon] to kill it. */
    fun disconnect() {
        wanted = false
        attachJob?.cancel()
        _status.value = PrivilegedStatus.Disconnected
    }

    fun stopDaemon() {
        val service = (_status.value as? PrivilegedStatus.Connected)?.service
        disconnect()
        scope.launch { runCatching { service?.destroy() } }
    }

    /** Pings the daemon and returns the round-trip time in microseconds, or null on failure. */
    fun ping(): Long? {
        val current = _status.value as? PrivilegedStatus.Connected ?: return null
        return try {
            val start = SystemClock.elapsedRealtimeNanos()
            current.service.ping()
            val rttMicros = (SystemClock.elapsedRealtimeNanos() - start) / 1000
            (_status.value as? PrivilegedStatus.Connected)?.let { _status.value = it.copy(lastPingRttMicros = rttMicros) }
            rttMicros
        } catch (e: Exception) {
            onLost("ping failed: ${e.message}")
            null
        }
    }

    fun refreshReport() {
        val current = _status.value as? PrivilegedStatus.Connected ?: return
        try {
            val report = current.service.probeCapabilities()
            (_status.value as? PrivilegedStatus.Connected)?.let { _status.value = it.copy(report = report) }
            Log.i(TAG, "connected: uid=${report.uid} pid=${report.pid} hiddenApiErrors=${report.hiddenApiErrors.size}")
        } catch (e: Exception) {
            onLost("probeCapabilities failed: ${e.message}")
        }
    }

    private suspend fun attach() {
        if (_status.value is PrivilegedStatus.Connected) return
        _status.value = PrivilegedStatus.Binding
        // A running daemon notices our process and delivers its Binder by itself.
        if (waitConnected(DELIVERY_WAIT_MS)) return

        if (!DeskpalStarter.isPaired) {
            _status.value = PrivilegedStatus.Failed(tr("HP belum dipasangkan (Debugging nirkabel)", "Phone not paired yet (Wireless debugging)"))
            return   // waits for the user to pair; connect() is called again afterwards
        }
        val error = DeskpalStarter.startDaemon(appContext)
        if (error == null && waitConnected(START_WAIT_MS)) return
        onLost(error ?: "proses privileged tidak menyerahkan Binder")
    }

    private suspend fun waitConnected(timeoutMs: Long): Boolean {
        val deadline = SystemClock.elapsedRealtime() + timeoutMs
        while (SystemClock.elapsedRealtime() < deadline) {
            if (_status.value is PrivilegedStatus.Connected) return true
            delay(100)
        }
        return _status.value is PrivilegedStatus.Connected
    }

    private fun onLost(reason: String) {
        Log.w(TAG, reason)
        _status.value = PrivilegedStatus.Failed(reason)
        if (!wanted) return
        val delayMs = (1000L shl retryAttempt.coerceAtMost(5)).coerceAtMost(30_000L)
        retryAttempt++
        attachJob?.cancel()
        attachJob = scope.launch {
            delay(delayMs)
            if (wanted) attach()
        }
    }
}
