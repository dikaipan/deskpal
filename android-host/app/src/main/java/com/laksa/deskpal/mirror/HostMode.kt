package com.laksa.deskpal.mirror

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** What a laptop gets when it connects. Chosen on the phone; applies to the next session. */
object HostMode {
    const val WORKSPACE = "workspace"
    const val MIRROR = "mirror"

    private const val PREFS = "deskpal-mode"
    private val _mode = MutableStateFlow(WORKSPACE)
    val mode: StateFlow<String> = _mode.asStateFlow()
    private val _useStarter = MutableStateFlow(true)
    /** Mirror mode: use Deskpal Starter when it is running (no consent dialog, full input). */
    val useStarter: StateFlow<Boolean> = _useStarter.asStateFlow()

    fun init(context: Context) {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        _mode.value = prefs.getString("mode", WORKSPACE) ?: WORKSPACE
        _useStarter.value = prefs.getBoolean("useStarter", true)
    }

    fun set(context: Context, mode: String) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString("mode", mode).apply()
        _mode.value = mode
    }

    fun setUseStarter(context: Context, use: Boolean) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean("useStarter", use).apply()
        _useStarter.value = use
    }
}
