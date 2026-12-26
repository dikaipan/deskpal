package com.laksa.deskpal.privileged

import android.app.ActivityManager
import android.content.Context
import android.net.LocalServerSocket
import android.net.LocalSocket
import android.net.LocalSocketAddress
import android.os.Looper
import android.os.Process
import android.util.Log
import com.laksa.deskpal.privileged.hidden.BinderDelivery
import java.io.DataInputStream
import java.io.DataOutputStream
import kotlin.concurrent.thread
import kotlin.system.exitProcess

/**
 * Entry point of the privileged process when started by Deskpal Starter (ADR-004):
 *
 *   app_process -Djava.class.path=<apk> /system/bin --nice-name=deskpal_privileged \
 *       com.laksa.deskpal.privileged.PrivilegedMain <providerAuthority> <versionCode>
 *
 * It runs as shell (uid 2000), delivers its Binder to the app's provider, and stays alive as a
 * daemon. A second instance with the same version only asks the running one to deliver the Binder
 * again (rebind after the app process restarted); an instance of another version replaces it.
 * The app can also ask for a re-delivery through the abstract socket [SOCKET_NAME].
 */
object PrivilegedMain {
    private const val TAG = "DeskpalPrivMain"
    const val SOCKET_NAME = "deskpal-privileged"

    private const val CMD_HELLO = 1
    private const val CMD_QUIT = 2

    @JvmStatic
    fun main(args: Array<String>) {
        if (args.size < 2) {
            System.err.println("usage: PrivilegedMain <providerAuthority> <versionCode>")
            exitProcess(2)
        }
        val authority = args[0]
        val version = args[1].toInt()
        Log.i(TAG, "start uid=${Process.myUid()} pid=${Process.myPid()} version=$version")

        if (replaceOrReuseExisting(authority, version)) return

        Looper.prepareMainLooper()
        val context = createContext()
        val service = PrivilegedService(context, version)
        watchAppProcess(context, authority, service)

        val server = LocalServerSocket(SOCKET_NAME)
        thread(name = "deskpal-rebind", isDaemon = true) {
            while (true) {
                val client = try { server.accept() } catch (e: Exception) { break }
                runCatching { handleClient(client, service, authority, version) }
                runCatching { client.close() }
            }
        }

        deliver(authority, service)
        Looper.loop()
    }

    /** Returns true when a running daemon of the same version took over the delivery and we must exit. */
    private fun replaceOrReuseExisting(authority: String, version: Int): Boolean {
        val socket = LocalSocket()
        try {
            socket.connect(LocalSocketAddress(SOCKET_NAME, LocalSocketAddress.Namespace.ABSTRACT))
        } catch (e: Exception) {
            return false   // nobody there
        }
        socket.use {
            val out = DataOutputStream(it.outputStream)
            val input = DataInputStream(it.inputStream)
            out.writeInt(CMD_HELLO); out.writeInt(version); out.flush()
            val theirVersion = input.readInt()
            if (theirVersion == version) {
                Log.i(TAG, "daemon of version $version already running; it re-delivers its Binder")
                return true
            }
            Log.i(TAG, "replacing daemon of version $theirVersion")
            out.writeInt(CMD_QUIT); out.flush()
            Thread.sleep(500)
            return false
        }
    }

    private fun handleClient(client: LocalSocket, service: PrivilegedService, authority: String, version: Int) {
        val input = DataInputStream(client.inputStream)
        val out = DataOutputStream(client.outputStream)
        while (true) {
            when (input.readInt()) {   // EOF ends the loop through the exception
                CMD_HELLO -> {
                    val theirVersion = input.readInt()
                    out.writeInt(version); out.flush()
                    // Same version = the app (or a duplicate starter) wants the Binder again.
                    if (theirVersion == version) deliver(authority, service)
                }
                CMD_QUIT -> {
                    // Only another shell process (the replacing daemon) may stop us.
                    val uid = client.peerCredentials.uid
                    if (uid == Process.myUid() || uid == Process.ROOT_UID) {
                        Log.i(TAG, "asked to quit by uid $uid")
                        exitProcess(0)
                    }
                }
            }
        }
    }

    /**
     * The app cannot call us (SELinux keeps app domains off our socket), so we watch for its
     * process instead: whenever it (re)appears with a new pid, deliver the Binder again. We never
     * deliver to an absent process, because delivery would itself start it.
     */
    private fun watchAppProcess(context: Context, authority: String, service: PrivilegedService) {
        val appPackage = authority.removeSuffix(".binder")
        val activityManager = context.getSystemService(ActivityManager::class.java)
        thread(name = "deskpal-app-watch", isDaemon = true) {
            var deliveredPid = -1
            while (true) {
                val pid = try {
                    activityManager.runningAppProcesses?.firstOrNull { it.processName == appPackage }?.pid ?: -1
                } catch (e: Exception) {
                    -1
                }
                if (pid == -1) deliveredPid = -1
                else if (pid != deliveredPid) {
                    deliver(authority, service)
                    deliveredPid = pid
                }
                Thread.sleep(1_000)
            }
        }
    }

    private fun deliver(authority: String, service: PrivilegedService) {
        try {
            BinderDelivery.send(authority, service)
            Log.i(TAG, "binder delivered to $authority")
        } catch (e: Throwable) {
            Log.e(TAG, "binder delivery failed", e)
        }
    }

    /** System context of this process; app_process has no Application, so borrow ActivityThread's. */
    private fun createContext(): Context {
        val activityThreadClass = Class.forName("android.app.ActivityThread")
        val thread = activityThreadClass.getMethod("systemMain").invoke(null)
        return activityThreadClass.getMethod("getSystemContext").invoke(thread) as Context
    }
}
