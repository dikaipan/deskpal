package com.laksa.deskpal.privileged.hidden

import android.content.AttributionSource
import android.os.Binder
import android.os.Build
import android.os.Bundle
import android.os.IBinder
import android.os.Process

/**
 * Hands a Binder to the app by calling its ContentProvider straight through the system's
 * IContentProvider (shell has the rights to do that; a normal client cannot pass a Binder
 * through `content call`). Hidden API: ActivityManager.getContentProviderExternal + IContentProvider.call.
 * See docs/compat.md.
 */
object BinderDelivery {
    const val METHOD = "attach"
    const val KEY_BINDER = "binder"

    private const val SHELL_PACKAGE = "com.android.shell"

    fun send(authority: String, binder: IBinder) {
        val activityManager = HiddenApi.asInterface(
            requireNotNull(HiddenApi.getService("activity")) { "activity service not found" },
            "android.app.IActivityManager",
        )
        val token = Binder()
        val holder = activityManager.javaClass.methods
            .firstOrNull { it.name == "getContentProviderExternal" && it.parameterTypes.size == 4 }
            ?.invoke(activityManager, authority, 0, token, "deskpal-privileged")
            ?: error("getContentProviderExternal: provider $authority not available")
        val provider = holder.javaClass.getField("provider").get(holder)
            ?: error("provider $authority returned no IContentProvider (app not installed?)")
        try {
            val extras = Bundle().apply { putBinder(KEY_BINDER, binder) }
            callProvider(provider, authority, extras)
        } finally {
            runCatching {
                activityManager.javaClass.methods
                    .firstOrNull { it.name == "removeContentProviderExternal" && it.parameterTypes.size == 2 }
                    ?.invoke(activityManager, authority, token)
            }
        }
    }

    /** IContentProvider.call changed shape across releases; pick the overload by parameter types. */
    private fun callProvider(provider: Any, authority: String, extras: Bundle) {
        // Newer releases also keep a default (String, String, String, Bundle) overload; the real
        // remote call is the one with the most parameters (AttributionSource variant).
        val method = provider.javaClass.methods.filter { it.name == "call" }.maxByOrNull { it.parameterTypes.size }
            ?: error("IContentProvider.call not found")
        val args = arrayOfNulls<Any>(method.parameterTypes.size)
        method.parameterTypes.forEachIndexed { index, type ->
            args[index] = when {
                type == AttributionSource::class.java && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
                    AttributionSource.Builder(Process.myUid()).setPackageName(SHELL_PACKAGE).build()
                type == Bundle::class.java -> extras
                else -> null
            }
        }
        // String parameters, in order: [callingPackage,] [attributionTag,] authority, method, arg
        val strings = mutableListOf<String?>()
        val stringSlots = method.parameterTypes.count { it == String::class.java }
        val values = when (stringSlots) {
            3 -> listOf(authority, METHOD, null)
            4 -> listOf(SHELL_PACKAGE, authority, METHOD, null)
            5 -> listOf(SHELL_PACKAGE, null, authority, METHOD, null)
            else -> error("unexpected IContentProvider.call signature: $method")
        }
        strings.addAll(values)
        var next = 0
        method.parameterTypes.forEachIndexed { index, type ->
            if (type == String::class.java) args[index] = strings[next++]
        }
        try {
            method.invoke(provider, *args)
        } catch (e: java.lang.reflect.InvocationTargetException) {
            throw e.targetException
        }
    }
}
