package com.laksa.deskpal

import java.util.Locale

/** Android reports Indonesian as "in", newer JDKs as "id". */
fun indonesian(): Boolean = Locale.getDefault().language.let { it == "in" || it == "id" }

/**
 * The phrase in the app's language (ADR-024). Android sets the process default locale from the
 * per-app language, so this follows the choice in Settings. Plain JVM code: the checks use it too.
 */
fun tr(id: String, en: String): String = if (indonesian()) id else en
