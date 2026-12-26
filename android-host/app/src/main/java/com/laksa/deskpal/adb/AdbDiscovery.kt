package com.laksa.deskpal.adb

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull

data class AdbEndpoint(val host: String, val port: Int)

/** Finds this phone's adbd Wireless debugging ports through mDNS (NsdManager). */
class AdbDiscovery(context: Context) {
    private val nsd = context.applicationContext.getSystemService(Context.NSD_SERVICE) as NsdManager

    /** Port where adbd accepts the pairing code; only advertised while the pairing dialog is open. */
    suspend fun findPairing(timeoutMs: Long = 20_000) = find(TYPE_PAIRING, timeoutMs)

    /** Port where adbd accepts paired clients; advertised while Wireless debugging is on. */
    suspend fun findConnect(timeoutMs: Long = 8_000) = find(TYPE_CONNECT, timeoutMs)

    @Suppress("DEPRECATION")
    private suspend fun find(type: String, timeoutMs: Long): AdbEndpoint? {
        val result = CompletableDeferred<AdbEndpoint>()
        val listener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) = Unit
            override fun onDiscoveryStopped(serviceType: String) = Unit
            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                result.completeExceptionally(IllegalStateException("mDNS gagal mulai ($errorCode)"))
            }
            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) = Unit
            override fun onServiceLost(serviceInfo: NsdServiceInfo) = Unit
            override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                resolve(serviceInfo, result)
            }
        }
        nsd.discoverServices(type, NsdManager.PROTOCOL_DNS_SD, listener)
        try {
            return withTimeoutOrNull(timeoutMs) { result.await() }
        } finally {
            runCatching { nsd.stopServiceDiscovery(listener) }
        }
    }

    @Suppress("DEPRECATION")
    private fun resolve(info: NsdServiceInfo, result: CompletableDeferred<AdbEndpoint>, attempt: Int = 0) {
        nsd.resolveService(info, object : NsdManager.ResolveListener {
            override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                if (errorCode == NsdManager.FAILURE_ALREADY_ACTIVE && attempt < 5) {
                    Thread { Thread.sleep(300); resolve(info, result, attempt + 1) }.start()
                }
            }

            override fun onServiceResolved(serviceInfo: NsdServiceInfo) {
                val host = serviceInfo.host?.hostAddress ?: return
                result.complete(AdbEndpoint(host, serviceInfo.port))
            }
        })
    }

    companion object {
        const val TYPE_PAIRING = "_adb-tls-pairing._tcp."
        const val TYPE_CONNECT = "_adb-tls-connect._tcp."
    }
}
