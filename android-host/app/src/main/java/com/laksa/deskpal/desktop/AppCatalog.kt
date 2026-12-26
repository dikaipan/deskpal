package com.laksa.deskpal.desktop

import android.content.Context
import android.content.Intent
import android.graphics.drawable.Drawable
import java.text.Collator

/** An app in the Start menu (PLAN §5.8: PackageManager, category LAUNCHER). */
class LauncherApp(val label: String, val packageName: String, val className: String, val icon: Drawable) {
    val component: String get() = "$packageName/$className"
}

object AppCatalog {

    /** Launcher apps sorted by label, without ourselves. Slow (icons): call off the main thread. */
    fun load(context: Context): List<LauncherApp> {
        val pm = context.packageManager
        val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        val collator = Collator.getInstance()
        return pm.queryIntentActivities(intent, 0)
            .filter { it.activityInfo.packageName != context.packageName }
            .map { LauncherApp(it.loadLabel(pm).toString(), it.activityInfo.packageName, it.activityInfo.name, it.loadIcon(pm)) }
            .sortedWith { a, b -> collator.compare(a.label, b.label) }
    }

    fun matches(app: LauncherApp, query: String): Boolean =
        query.isBlank() || app.label.contains(query.trim(), ignoreCase = true) || app.packageName.contains(query.trim(), ignoreCase = true)
}
