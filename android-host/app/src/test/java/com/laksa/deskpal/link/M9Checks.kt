package com.laksa.deskpal.link

import com.laksa.deskpal.video.DesktopProfile
import com.laksa.deskpal.video.ThermalPolicy
import com.laksa.deskpal.host.HostNoticeKind
import com.laksa.deskpal.host.hostNotificationState

fun main() {
    val any = { _: Int, _: Int -> true }
    check(DesktopProfile.choose(432, any) == DesktopProfile.Profile(3456, 1944, 432))
    check(DesktopProfile.choose(432) { w, _ -> w <= 2560 } == DesktopProfile.Profile(2560, 1440, 432))
    check(DesktopProfile.choose(432) { _, _ -> false } == DesktopProfile.Profile(1920, 1080, 432)) { "weak encoder" }
    check(DesktopProfile.choose(320, any) == DesktopProfile.Profile(2560, 1440, 320))
    check(DesktopProfile.choose(240, any) == DesktopProfile.Profile(1920, 1080, 240))
    check(DesktopProfile.choose(120, any).dpi == 160)
    val listening = LinkState.Listening(emptyList(), secure = true)
    check(hostNotificationState(listening, false).kind == HostNoticeKind.STARTER_REQUIRED)
    check(hostNotificationState(listening, true).kind == HostNoticeKind.WAITING)
    val active = listening.copy(client = "test laptop")
    check(hostNotificationState(active, true).kind == HostNoticeKind.CONNECTED) { "notification stayed waiting after connect" }
    check(hostNotificationState(active.copy(recovering = true), true).kind == HostNoticeKind.RECOVERING)
    check(hostNotificationState(active.copy(recovering = false), true).kind == HostNoticeKind.CONNECTED)
    check(hostNotificationState(LinkState.Stopped, true).kind == HostNoticeKind.STOPPED)
    check(hostNotificationState(LinkState.Failed("test"), true).kind == HostNoticeKind.FAILED)
    check(hostNotificationState(listening.copy(secure = false), true).kind == HostNoticeKind.INSECURE)
    val lease = ResumeLease("laptop-A", true)
    check(!lease.canResume("laptop-A", 42, 42, 100)) { "live session resumed" }
    check(lease.suspend(1000))
    check(lease.canResume("laptop-A", 42, 42, 11000)) { "10-second outage cannot resume" }
    check(!lease.canResume("laptop-B", 42, 42, 11000)) { "other certificate accepted" }
    check(!lease.canResume(null, 42, 42, 11000)) { "plain transport accepted" }
    check(!lease.canResume("laptop-A", 41, 42, 11000)) { "wrong session accepted" }
    check(!lease.canResume("laptop-A", 42, 42, 301000)) { "expired session accepted" }
    check(lease.expired(301000))
    lease.attached()
    check(!lease.expired(999999))
    check(!lease.canResume("laptop-A", 42, 42, 20000)) { "already claimed session accepted" }
    check(lease.suspend(50000))
    check(lease.canResume("laptop-A", 42, 42, 60000)) { "second outage rejected" }
    check(!ResumeLease("laptop-A", false).suspend(0)) { "non-negotiated client retained" }
    check(!ResumeLease(null, true).suspend(0)) { "plain session retained" }

    val held = ResumeLease("laptop-A", true)
    fun decide(connected: Boolean, now: Long, who: String = "laptop-A", id: Int = 42) =
        resumeDecision(held, 42, connected, who, id, now)
    check(resumeDecision(null, null, false, "laptop-A", 42, 100) == ResumeDecision.GONE) { "restarted app keeps the laptop retrying" }
    check(decide(true, 100) == ResumeDecision.STILL_CONNECTED) { "unnoticed outage must be retried" }
    check(held.suspend(1000))
    check(decide(false, 11000) == ResumeDecision.ACCEPT)
    check(decide(false, 301000) == ResumeDecision.GONE)
    check(decide(false, 11000, id = 41) == ResumeDecision.GONE)
    check(decide(true, 11000, who = "laptop-B") == ResumeDecision.GONE) { "another laptop's live session" }

    val policy = ThermalPolicy(8_000_000, 120)
    check(policy.update(0, 0) == ThermalPolicy.Budget(8_000_000, 120))
    check(policy.update(2, 1000) == ThermalPolicy.Budget(6_000_000, 60))
    check(policy.update(3, 2000) == ThermalPolicy.Budget(4_000_000, 30))
    check(policy.update(4, 3000) == ThermalPolicy.Budget(2_000_000, 15))
    check(policy.update(0, 4000).bitrate == 2_000_000)
    check(policy.update(0, 33999).bitrate == 2_000_000) { "recovered before hysteresis" }
    check(policy.update(0, 34000).bitrate == 8_000_000)
    val slow = ThermalPolicy(2_000_000, 24)
    check(slow.update(3, 0) == ThermalPolicy.Budget(1_000_000, 24)) { "thermal increased FPS or invalid bitrate" }
    println("M9 JVM checks passed: notification transitions, 10-second resume, certificate/session isolation, grace expiry, no double claim, legacy/plain rejection, thermal escalation/recovery")
}
