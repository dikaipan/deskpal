package com.laksa.deskpal.link.security

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject

data class TrustedLaptop(val fingerprintHex: String, val name: String, val pairedAtMs: Long, val lastSeenMs: Long)

/**
 * Laptops the user chose to trust (ADR-009). Fingerprints are not secret; the app's private
 * preferences only need to be writable by this app alone.
 */
object TrustStore {
    private const val PREFS = "link_trust"
    private const val KEY = "laptops"

    private lateinit var appContext: Context
    private val _laptops = MutableStateFlow<List<TrustedLaptop>>(emptyList())
    val laptops: StateFlow<List<TrustedLaptop>> = _laptops.asStateFlow()

    /** Called with the fingerprint of a laptop that was just revoked (to drop its live session). */
    @Volatile var onRevoked: ((String) -> Unit)? = null

    @Synchronized
    fun init(context: Context) {
        if (::appContext.isInitialized) return
        appContext = context.applicationContext
        _laptops.value = load()
    }

    fun find(fingerprintHex: String): TrustedLaptop? = _laptops.value.firstOrNull { it.fingerprintHex == fingerprintHex }

    @Synchronized
    fun trust(fingerprintHex: String, name: String) {
        val now = System.currentTimeMillis()
        save(_laptops.value.filterNot { it.fingerprintHex == fingerprintHex } + TrustedLaptop(fingerprintHex, name, now, now))
    }

    @Synchronized
    fun touch(fingerprintHex: String, name: String) {
        val now = System.currentTimeMillis()
        save(_laptops.value.map { if (it.fingerprintHex == fingerprintHex) it.copy(name = name, lastSeenMs = now) else it })
    }

    fun revoke(fingerprintHex: String) {
        synchronized(this) { save(_laptops.value.filterNot { it.fingerprintHex == fingerprintHex }) }
        onRevoked?.invoke(fingerprintHex)
    }

    private fun load(): List<TrustedLaptop> {
        val json = appContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, null) ?: return emptyList()
        return runCatching {
            val array = JSONArray(json)
            (0 until array.length()).map { i ->
                val o = array.getJSONObject(i)
                TrustedLaptop(o.getString("fp"), o.getString("name"), o.getLong("paired"), o.optLong("seen", o.getLong("paired")))
            }
        }.getOrDefault(emptyList())
    }

    private fun save(list: List<TrustedLaptop>) {
        val array = JSONArray()
        list.forEach {
            array.put(JSONObject().put("fp", it.fingerprintHex).put("name", it.name).put("paired", it.pairedAtMs).put("seen", it.lastSeenMs))
        }
        // commit(): a trust decision must be on disk before the session it allows starts.
        appContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(KEY, array.toString()).commit()
        _laptops.value = list
    }
}
