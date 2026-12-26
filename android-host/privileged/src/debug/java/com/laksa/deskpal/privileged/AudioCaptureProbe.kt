package com.laksa.deskpal.privileged

import android.content.Context
import android.os.Looper
import android.os.Process
import com.laksa.deskpal.privileged.hidden.RemoteSubmix

/** Shell-only diagnostic: no recording file, microphone fallback, encoder, or networking. */
object AudioCaptureProbe {
    @JvmStatic fun main(args: Array<String>) {
        check(Process.myUid() == 2000) { "Run as shell for diagnosis" }
        Looper.prepareMainLooper()
        val cls = Class.forName("android.app.ActivityThread")
        val activityThread = cls.getMethod("systemMain").invoke(null)
        val context = cls.getMethod("getSystemContext").invoke(activityThread) as Context
        val raw = context.createPackageContext("com.android.shell", 0)
        val shell = ShellContext(raw)
        val attribution = shell.attributionSource
        println("shell uid=${Process.myUid()} rawOp=${raw.opPackageName} wrappedOp=${shell.opPackageName} attribution=${attribution.uid}/${attribution.packageName}")
        try {
            val record = RemoteSubmix.open(context)
            try {
                record.startRecording()
                println("REMOTE_SUBMIX initialized state=${record.state} recording=${record.recordingState}")
                record.stop()
            } finally { record.release() }
        } catch (e: Throwable) { e.printStackTrace(System.out) }
        // AudioRecord/framework loopers otherwise keep app_process alive.
        kotlin.system.exitProcess(0)
    }
}
