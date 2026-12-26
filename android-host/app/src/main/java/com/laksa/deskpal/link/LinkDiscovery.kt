package com.laksa.deskpal.link

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.util.Log

/**
 * Advertises the phone on the local network as `_deskpal._tcp` (PLAN 5.6, ADR-009) so laptops find
 * it without typing an IP. TXT: id / name / proto / fp (fingerprint prefix, for choosing only;
 * the full fingerprint is checked inside TLS).
 */
object LinkDiscovery {
    private const val TAG = "DeskpalDiscovery"

    private var manager: NsdManager? = null
    private var listener: NsdManager.RegistrationListener? = null

    @Synchronized
    fun register(context: Context, phoneName: String, fingerprintHex: String) {
        if (listener != null) return
        val info = NsdServiceInfo().apply {
            serviceName = phoneName
            serviceType = LinkProtocol.SERVICE_TYPE
            port = LinkProtocol.PORT_CONTROL
            setAttribute("id", fingerprintHex.take(8))
            setAttribute("name", phoneName)
            setAttribute("proto", LinkProtocol.VERSION.toString())
            setAttribute("fp", fingerprintHex.take(16))
        }
        val l = object : NsdManager.RegistrationListener {
            override fun onServiceRegistered(info: NsdServiceInfo) { Log.i(TAG, "advertised as '${info.serviceName}'") }
            override fun onRegistrationFailed(info: NsdServiceInfo, errorCode: Int) { Log.w(TAG, "advertise failed: $errorCode") }
            override fun onServiceUnregistered(info: NsdServiceInfo) { Log.i(TAG, "advertisement stopped") }
            override fun onUnregistrationFailed(info: NsdServiceInfo, errorCode: Int) = Unit
        }
        val m = context.applicationContext.getSystemService(NsdManager::class.java)
        runCatching { m.registerService(info, NsdManager.PROTOCOL_DNS_SD, l) }
            .onSuccess { manager = m; listener = l }
            .onFailure { Log.w(TAG, "advertise failed: ${it.message}") }
    }

    @Synchronized
    fun unregister() {
        val l = listener ?: return
        runCatching { manager?.unregisterService(l) }
        listener = null
        manager = null
    }
}
