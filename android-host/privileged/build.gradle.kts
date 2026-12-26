// Code in this module runs in the privileged process (shell uid) started by Deskpal Starter.
// Keep it minimal: only what truly needs shell privileges (CLAUDE.md).
plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.android)
}

android {
    namespace = "com.laksa.deskpal.privileged"
    compileSdk = 36
    // Build-Tools 35 (default AGP) belum terpasang/berlisensi di laptop Han; 36.0.0 sudah ada (2026-12-21).
    buildToolsVersion = "36.0.0"

    defaultConfig {
        minSdk = 30
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    api(project(":aidl"))
}
