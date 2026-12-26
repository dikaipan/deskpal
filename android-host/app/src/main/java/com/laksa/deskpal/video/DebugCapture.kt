package com.laksa.deskpal.video

import android.content.Context
import android.os.SystemClock
import android.util.Log
import com.laksa.deskpal.host.HostService
import com.laksa.deskpal.privileged.PrivilegedConnection
import com.laksa.deskpal.privileged.PrivilegedStatus
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** What to show on the virtual display during a debug recording. */
enum class CaptureTarget(val label: String, val component: String) {
    TEST_PATTERN("Pola uji (bergerak)", "com.laksa.deskpal/com.laksa.deskpal.debug.TestPatternActivity"),
    SETTINGS("Pengaturan", "com.android.settings/.Settings"),
    CHROME("Chrome", "com.android.chrome/com.google.android.apps.chrome.Main"),
}

sealed interface CaptureState {
    data object Idle : CaptureState
    data class Recording(
        val target: CaptureTarget,
        val displayId: Int,
        val elapsedSec: Int,
        val durationSec: Int,
        val stats: StreamStats,
    ) : CaptureState
    data class Done(val files: List<File>, val stats: StreamStats, val notes: List<String>) : CaptureState
    data class Failed(val message: String) : CaptureState
}

/**
 * M2 debug mode: encoder (app process) -> Surface over AIDL -> virtual display (privileged
 * process) -> app launched on it -> 30 s written to .h264 + .mp4 in the app's external files dir.
 */
object DebugCapture {
    private const val TAG = "DeskpalCapture"
    const val DPI = DisplaySession.DEFAULT_DPI

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val _state = MutableStateFlow<CaptureState>(CaptureState.Idle)
    val state: StateFlow<CaptureState> = _state.asStateFlow()
    private var job: Job? = null

    fun start(
        context: Context,
        target: CaptureTarget,
        freeform: Boolean,
        durationSec: Int = 30,
        config: VideoConfig = VideoConfig(),
    ) {
        if (job?.isActive == true) return
        val appContext = context.applicationContext
        // Keeps the process in the foreground state while the phone is locked during the test.
        HostService.start(appContext)
        job = scope.launch { record(appContext, target, freeform, durationSec, config) }
    }

    fun stop() {
        job?.cancel()
    }

    private suspend fun record(
        context: Context,
        target: CaptureTarget,
        freeform: Boolean,
        durationSec: Int,
        config: VideoConfig,
    ) {
        val service = (PrivilegedConnection.status.value as? PrivilegedStatus.Connected)?.service
        if (service == null) {
            _state.value = CaptureState.Failed("Proses privileged belum terhubung")
            return
        }
        val dir = File(context.getExternalFilesDir(null), "m2").apply { mkdirs() }
        val stamp = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date())
        val recorder = StreamRecorder(File(dir, "m2-$stamp-${target.name.lowercase()}"))
        val session = DisplaySession(service, config, DPI, recorder)
        val notes = session.notes
        try {
            session.start()
            val launch = session.launch(target.component, freeform)
            notes += "launch_output=${launch.replace('\n', ' ')}"
            Log.i(TAG, notes.joinToString(" | "))

            val start = SystemClock.elapsedRealtime()
            while (currentCoroutineContext().isActive) {
                val elapsed = ((SystemClock.elapsedRealtime() - start) / 1000).toInt()
                _state.value = CaptureState.Recording(target, session.displayId, elapsed, durationSec, recorder.stats)
                if (elapsed >= durationSec) break
                delay(250)
            }
        } catch (e: kotlinx.coroutines.CancellationException) {
            notes += "stopped_early=true"
        } catch (e: Exception) {
            Log.e(TAG, "capture failed", e)
            notes += "error=${e.javaClass.simpleName}: ${e.message}"
            _state.value = CaptureState.Failed("${e.javaClass.simpleName}: ${e.message}")
        } finally {
            session.close()
            recorder.close(notes)
        }
        if (_state.value !is CaptureState.Failed) {
            _state.value = CaptureState.Done(
                listOf(recorder.h264File, recorder.mp4File, recorder.statsFile), recorder.stats, notes,
            )
        }
    }
}
