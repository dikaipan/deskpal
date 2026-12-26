package com.laksa.deskpal.video
import com.laksa.deskpal.tr
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

object ThermalState {
    private val state = MutableStateFlow(tr("Belum ada sesi desktop", "No desktop session yet"))
    val status = state.asStateFlow()
    fun update(message: String) { state.value = message }
}
