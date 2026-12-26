package com.laksa.deskpal.host

import com.laksa.deskpal.link.LinkState

internal enum class HostNoticeKind { WAITING, CONNECTED, RECOVERING, STARTER_REQUIRED, STOPPED, FAILED, INSECURE }
internal data class HostNotice(val kind: HostNoticeKind, val detail: String = "")

/** Presentation of the actual Link/Starter state, shared by initial and updated notifications. */
internal fun hostNotificationState(link: LinkState, starterReady: Boolean): HostNotice = when (link) {
    LinkState.Stopped -> HostNotice(HostNoticeKind.STOPPED)
    is LinkState.Failed -> HostNotice(HostNoticeKind.FAILED, link.message.take(180))
    is LinkState.Listening -> when {
        link.recovering -> HostNotice(HostNoticeKind.RECOVERING)
        link.client != null -> HostNotice(HostNoticeKind.CONNECTED, link.client)
        !starterReady -> HostNotice(HostNoticeKind.STARTER_REQUIRED)
        !link.secure -> HostNotice(HostNoticeKind.INSECURE)
        else -> HostNotice(HostNoticeKind.WAITING)
    }
}
