package com.laksa.deskpal.link

import java.io.OutputStream
import java.net.Socket

/** What LinkServer needs from a session, for both the desktop (workspace) and Mirror mode. */
interface HostSession {
    val id: Int
    val width: Int
    val height: Int
    val dpi: Int
    val fps: Int
    /** WELCOME capability bits this session can actually serve (protocol/PROTOCOL.md). */
    val capabilities: Int
    val video: VideoStream
    val lease: ResumeLease
    val resumable: Boolean
    val clientFingerprint: String?

    fun start(launch: String)
    fun handle(message: ControlMessage)
    fun activateControl(output: OutputStream)
    fun attachVideo(socket: Socket)
    fun receiveFile(socket: Socket)
    fun attachAudio(socket: Socket)
    fun suspendConnection()
    fun resumeConnection()
    fun close()
}
