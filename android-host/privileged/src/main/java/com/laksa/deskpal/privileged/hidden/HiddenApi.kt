package com.laksa.deskpal.privileged.hidden

import android.content.Context
import android.hardware.display.DisplayManager
import android.os.IBinder

/**
 * Reflection wrappers for non-SDK (hidden) Android APIs.
 *
 * Every hidden API used by the privileged process goes through this package, fails with a
 * clear message instead of crashing, and is listed in docs/compat.md.
 */
object HiddenApi {

    /** android.os.ServiceManager.getService(name) */
    fun getService(name: String): IBinder? {
        val serviceManager = Class.forName("android.os.ServiceManager")
        return serviceManager.getMethod("getService", String::class.java).invoke(null, name) as IBinder?
    }

    /** Wraps a system service binder with its hidden AIDL interface, e.g. "android.view.IWindowManager". */
    fun asInterface(binder: IBinder, interfaceName: String): Any {
        val stub = Class.forName("$interfaceName\$Stub")
        return stub.getMethod("asInterface", IBinder::class.java).invoke(null, binder)!!
    }

    /**
     * Creates a DisplayManager bound to [context] (hidden constructor DisplayManager(Context)).
     * Context.getSystemService() would return the instance cached for the base context, which
     * reports our app package; the display must be owned by the package of the calling uid.
     */
    fun newDisplayManager(context: Context): DisplayManager {
        val constructor = DisplayManager::class.java.getDeclaredConstructor(Context::class.java)
        constructor.isAccessible = true
        return constructor.newInstance(context)
    }

    /**
     * Checks that the hidden APIs needed in M2+ are reachable on this Android version.
     * Returns one "name: error" entry per failure; empty when everything is reachable.
     */
    fun probe(): List<String> {
        val checks = linkedMapOf<String, () -> Unit>(
            "ServiceManager.getService(window) -> IWindowManager" to {
                asInterface(requireNotNull(getService("window")) { "service not found" }, "android.view.IWindowManager")
            },
            "ServiceManager.getService(activity_task) -> IActivityTaskManager" to {
                asInterface(requireNotNull(getService("activity_task")) { "service not found" }, "android.app.IActivityTaskManager")
            },
            "ServiceManager.getService(input) -> IInputManager" to {
                asInterface(requireNotNull(getService("input")) { "service not found" }, "android.hardware.input.IInputManager")
            },
            "DisplayManager(Context) constructor" to {
                DisplayManager::class.java.getDeclaredConstructor(Context::class.java)
            },
            "DisplayManagerGlobal.getInstance()" to {
                Class.forName("android.hardware.display.DisplayManagerGlobal").getMethod("getInstance").invoke(null)!!
            },
        )
        return checks.mapNotNull { (name, check) ->
            try {
                check()
                null
            } catch (e: Throwable) {
                val cause = (e as? java.lang.reflect.InvocationTargetException)?.targetException ?: e
                "$name: ${cause.javaClass.simpleName}: ${cause.message}"
            }
        }
    }
}
