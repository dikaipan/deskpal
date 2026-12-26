package com.laksa.deskpal.link

enum class ResumeDecision {
    ACCEPT,
    /** The phone has not noticed the old connection is dead yet; the laptop may retry. */
    STILL_CONNECTED,
    /** No session this laptop could ever resume (app restarted, ended, expired). */
    GONE,
}

/** `lease` and `actualId` describe the current session; both are null when there is none. */
fun resumeDecision(
    lease: ResumeLease?, actualId: Int?, connected: Boolean,
    fingerprint: String?, requestedId: Int, nowMs: Long,
): ResumeDecision = when {
    lease == null || actualId == null || !lease.belongsTo(fingerprint, requestedId, actualId) -> ResumeDecision.GONE
    connected -> ResumeDecision.STILL_CONNECTED
    lease.canResume(fingerprint, requestedId, actualId, nowMs) -> ResumeDecision.ACCEPT
    else -> ResumeDecision.GONE
}

/** Authenticated, bounded grace period. Pure state policy; caller serializes session ownership. */
class ResumeLease(private val owner: String?, private val permitted: Boolean, private val graceMs: Long = 300000) {
    private var deadline = 0L
    fun suspend(nowMs: Long): Boolean {
        if (!permitted || owner == null) return false
        deadline = nowMs + graceMs
        return true
    }
    fun expired(nowMs: Long): Boolean = deadline != 0L && nowMs >= deadline
    fun belongsTo(fingerprint: String?, requestedId: Int, actualId: Int): Boolean =
        permitted && fingerprint != null && fingerprint == owner && requestedId == actualId
    fun canResume(fingerprint: String?, requestedId: Int, actualId: Int, nowMs: Long): Boolean =
        deadline != 0L && !expired(nowMs) && belongsTo(fingerprint, requestedId, actualId)
    fun attached() { deadline = 0 }
}
