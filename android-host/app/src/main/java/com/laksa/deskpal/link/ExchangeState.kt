package com.laksa.deskpal.link

import com.laksa.deskpal.tr
import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

/** User-visible exchange settings/status, owned by the app process. */
object ExchangeState {
    private val allowed = MutableStateFlow(false)
    val clipboardAllowed = allowed.asStateFlow()
    private val status = MutableStateFlow(tr("Clipboard nonaktif", "Clipboard off"))
    val clipboardStatus = status.asStateFlow()
    private val transfer = MutableStateFlow(tr("Belum ada pengiriman file", "No file transfers yet"))
    val fileStatus = transfer.asStateFlow()
    /** The idle lines are stored text; rewrite them after a language change. */
    fun relabel() {
        status.value = tr("Clipboard nonaktif", "Clipboard off")
        transfer.value = tr("Belum ada pengiriman file", "No file transfers yet")
    }
    fun init(context: Context) { allowed.value = prefs(context).getBoolean("clipboard", false) }
    fun setClipboardAllowed(context: Context, value: Boolean) {
        prefs(context).edit().putBoolean("clipboard", value).apply()
        allowed.value = value
    }
    fun clipboard(message: String) { status.value = message }
    fun file(message: String) { transfer.value = message }
    private fun prefs(context: Context) = context.getSharedPreferences("exchange", Context.MODE_PRIVATE)
}
