plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.parcelize)
}

android {
    namespace = "com.laksa.deskpal.ipc"
    compileSdk = 36
    // Build-Tools 35 (default AGP) belum terpasang/berlisensi di laptop Han; 36.0.0 sudah ada (2026-12-21).
    buildToolsVersion = "36.0.0"

    defaultConfig {
        minSdk = 30
    }

    buildFeatures {
        aidl = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    jvmToolchain(17)
}
