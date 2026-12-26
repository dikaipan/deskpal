package com.laksa.deskpal.debug

import android.os.Handler
import android.os.Looper

/**
 * In-process link between a Deskpal Link session and the TestPatternActivity on the virtual
 * display, for the M3 latency probe (protocol/PROTOCOL.md, "Pengukur latency").
 *
 * The session calls [click]; the activity flips its measurement square and, once the flipped
 * frame has been drawn, reports back through [onDrawn].
 */
object ProbeBus {
    private val main = Handler(Looper.getMainLooper())

    /** Set by the visible TestPatternActivity; receives probe ids on the main thread. */
    @Volatile var target: ((Int) -> Unit)? = null

    /** Set by the session; called with (probeId, hostTimeUs when the flipped frame was drawn). */
    @Volatile var onDrawn: ((Int, Long) -> Unit)? = null

    /** Returns false when no test pattern is on screen. */
    fun click(probeId: Int): Boolean {
        val t = target ?: return false
        main.post { t(probeId) }
        return true
    }

    fun drawn(probeId: Int, hostTimeUs: Long) {
        onDrawn?.invoke(probeId, hostTimeUs)
    }
}
