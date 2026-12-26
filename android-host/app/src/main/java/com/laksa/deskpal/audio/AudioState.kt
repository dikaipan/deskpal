package com.laksa.deskpal.audio

import com.laksa.deskpal.tr
import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

object AudioState {
    private val enabled = MutableStateFlow(true)
    val allowed = enabled.asStateFlow()
    private val message = MutableStateFlow(tr("Audio: menunggu laptop", "Audio: waiting for the laptop"))
    val status = message.asStateFlow()
    fun init(context: Context) { enabled.value = prefs(context).getBoolean("enabled", true) }
    fun allow(context: Context, value: Boolean) {
        prefs(context).edit().putBoolean("enabled", value).apply()
        enabled.value = value
    }
    fun status(value: String) { message.value = value }
    private fun prefs(context: Context) = context.getSharedPreferences("audio", Context.MODE_PRIVATE)
}
