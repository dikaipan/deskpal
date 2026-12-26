package com.laksa.deskpal.video

/** Escalate immediately; recover only after a lower status remains stable for thirty seconds. */
class ThermalPolicy(private val baseBitrate: Int, private val baseFps: Int) {
    data class Budget(val bitrate: Int, val fps: Int)
    private var applied = 0
    private var lowerSince: Long? = null
    fun update(status: Int, nowMs: Long): Budget {
        val level = when { status >= 4 -> 3; status >= 3 -> 2; status >= 2 -> 1; else -> 0 }
        if (level >= applied) { applied = level; lowerSince = null }
        else {
            val since = lowerSince
            if (since == null) lowerSince = nowMs
            else if (nowMs - since >= 30000) { applied = level; lowerSince = null }
        }
        val percent = intArrayOf(100, 75, 50, 25)[applied]
        val fps = intArrayOf(baseFps, minOf(baseFps, 60), minOf(baseFps, 30), minOf(baseFps, 15))[applied]
        return Budget(maxOf(1_000_000, baseBitrate * percent / 100), fps)
    }
}
