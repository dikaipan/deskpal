package com.laksa.deskpal.privileged.hidden

import android.app.ActivityOptions
import android.content.ComponentName
import android.content.Intent
import android.graphics.Rect

/**
 * Starts an app's launcher activity as a freeform window with launch bounds, through
 * IActivityTaskManager.startActivity as the shell package (docs/compat.md).
 */
internal object ActivityLauncher {

    fun start(component: String, displayId: Int, bounds: Rect): String {
        val intent = Intent(Intent.ACTION_MAIN)
            .addCategory(Intent.CATEGORY_LAUNCHER)
            .setComponent(requireNotNull(ComponentName.unflattenFromString(component)))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED)
        val options = ActivityOptions.makeBasic().setLaunchDisplayId(displayId).setLaunchBounds(bounds)
        ActivityOptions::class.java.getMethod("setLaunchWindowingMode", Int::class.javaPrimitiveType)
            .invoke(options, WINDOWING_MODE_FREEFORM)

        val service = Class.forName("android.app.ActivityTaskManager").getMethod("getService").invoke(null)!!
        // (caller, callingPackage, featureId, intent, resolvedType, resultTo, resultWho,
        //  requestCode, flags, profilerInfo, options) since Android 11.
        val method = Class.forName("android.app.IActivityTaskManager").methods
            .first { it.name == "startActivity" && it.parameterTypes.size == 11 }
        val result = method.invoke(
            service, null, "com.android.shell", null, intent, null, null, null, 0, 0, null, options.toBundle(),
        ) as Int
        check(result >= 0) { "startActivity result $result" }
        return "startActivity $component bounds=$bounds result=$result"
    }

    private const val WINDOWING_MODE_FREEFORM = 5
}
