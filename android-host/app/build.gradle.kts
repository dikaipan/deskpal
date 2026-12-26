plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.laksa.deskpal"
    compileSdk = 36
    // Build-Tools 35 (default AGP) belum terpasang/berlisensi di laptop Han; 36.0.0 sudah ada (2026-12-21).
    buildToolsVersion = "36.0.0"

    defaultConfig {
        applicationId = "com.laksa.deskpal"
        minSdk = 30
        targetSdk = 36
        // Also the privileged daemon version: bumping it makes Deskpal Starter replace a running daemon.
        versionCode = 35
        versionName = "0.9.0-m9"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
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
    implementation(project(":privileged"))

    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.ui.tooling.preview)
    debugImplementation(libs.androidx.compose.ui.tooling)
    implementation(libs.androidx.activity.compose)
    implementation(libs.kotlinx.coroutines.android)
}

// No test framework dependency: runs the pure protocol/clipboard state checks on the JVM.
tasks.register<JavaExec>("m7Checks") {
    dependsOn("compileDebugUnitTestKotlin")
    classpath = files(layout.buildDirectory.dir("tmp/kotlin-classes/debugUnitTest"),
        layout.buildDirectory.dir("tmp/kotlin-classes/debug")) + configurations.detachedConfiguration(
            dependencies.create("org.jetbrains.kotlin:kotlin-stdlib:${libs.versions.kotlin.get()}"))
    mainClass.set("com.laksa.deskpal.link.M7ChecksKt")
}
tasks.register<JavaExec>("m8Checks") {
    dependsOn("compileDebugUnitTestKotlin")
    classpath = files(layout.buildDirectory.dir("tmp/kotlin-classes/debugUnitTest"),
        layout.buildDirectory.dir("tmp/kotlin-classes/debug")) + configurations.detachedConfiguration(
            dependencies.create("org.jetbrains.kotlin:kotlin-stdlib:${libs.versions.kotlin.get()}"))
    mainClass.set("com.laksa.deskpal.audio.M8ChecksKt")
}
tasks.register<JavaExec>("m9Checks") {
    dependsOn("compileDebugUnitTestKotlin")
    classpath = files(layout.buildDirectory.dir("tmp/kotlin-classes/debugUnitTest"),
        layout.buildDirectory.dir("tmp/kotlin-classes/debug")) + configurations.detachedConfiguration(
            dependencies.create("org.jetbrains.kotlin:kotlin-stdlib:${libs.versions.kotlin.get()}"))
    mainClass.set("com.laksa.deskpal.link.M9ChecksKt")
}
tasks.register<JavaExec>("r6Checks") {
    dependsOn("compileDebugUnitTestKotlin")
    classpath = files(layout.buildDirectory.dir("tmp/kotlin-classes/debugUnitTest"),
        layout.buildDirectory.dir("tmp/kotlin-classes/debug")) + configurations.detachedConfiguration(
            dependencies.create("org.jetbrains.kotlin:kotlin-stdlib:${libs.versions.kotlin.get()}"))
    mainClass.set("com.laksa.deskpal.mirror.R6ChecksKt")
}
// R7: the phone's relay bridge against a real deskpal-relay on this PC (tools/scripts/r7-e2e.ps1).
tasks.register<JavaExec>("r7Relay") {
    dependsOn("compileDebugUnitTestKotlin")
    classpath = files(layout.buildDirectory.dir("tmp/kotlin-classes/debugUnitTest"),
        layout.buildDirectory.dir("tmp/kotlin-classes/debug")) + configurations.detachedConfiguration(
            dependencies.create("org.jetbrains.kotlin:kotlin-stdlib:${libs.versions.kotlin.get()}"))
    mainClass.set("com.laksa.deskpal.relay.R7RelayKt")
}
// R1 (ADR-018): fixture byte sisi HP untuk crate Rust link-proto. Lihat rust/fixtures/generate.ps1.
tasks.register<JavaExec>("r1Fixtures") {
    dependsOn("compileDebugUnitTestKotlin")
    classpath = files(layout.buildDirectory.dir("tmp/kotlin-classes/debugUnitTest"),
        layout.buildDirectory.dir("tmp/kotlin-classes/debug")) + configurations.detachedConfiguration(
            dependencies.create("org.jetbrains.kotlin:kotlin-stdlib:${libs.versions.kotlin.get()}"))
    mainClass.set("com.laksa.deskpal.link.R1FixturesKt")
}
