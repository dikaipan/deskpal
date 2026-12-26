package com.laksa.deskpal.relay

import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import kotlin.concurrent.thread
import kotlin.system.exitProcess

/**
 * The phone's RelayHost on a PC, with echo servers in place of Deskpal Link. Used by
 * tools/scripts/r7-e2e.ps1: args are the phone code, a file for the last status, and a stop file.
 */
fun main(args: Array<String>) {
    check(RelayCode.parse("deskpal-hp/host/443/00/00/00") == null)
    check(RelayCode.parse("deskpal-laptop" + args[0].removePrefix("deskpal-hp")) == null)
    val code = checkNotNull(RelayCode.parse(args[0])) { "bad phone code" }
    val statusFile = File(args[1])
    val stopFile = File(args[2])

    val servers = (1..3).associateWith { ServerSocket(0, 8, InetAddress.getByName("127.0.0.1")) }
    lateinit var host: RelayHost
    host = RelayHost(code, { servers.getValue(it).localPort }, { statusFile.writeText(it) }, pingMillis = 1_000)
    servers.forEach { (stream, server) ->
        thread(isDaemon = true) {
            while (true) {
                val socket = server.accept()
                thread(isDaemon = true) {
                    socket.use {
                        val input = it.getInputStream()
                        val first = input.read()
                        // Anything not marked as coming from the bridge gets no echo, so the test fails.
                        if (first < 0 || !host.isRelayPeer(it.inetAddress, it.port)) return@use
                        val output = it.getOutputStream()
                        output.write(stream)
                        output.write(first)
                        input.copyTo(output)
                    }
                }
            }
        }
    }
    host.start()
    val deadline = System.currentTimeMillis() + 300_000
    while (!stopFile.exists() && System.currentTimeMillis() < deadline) Thread.sleep(200)
    host.stop()
    exitProcess(0)
}
