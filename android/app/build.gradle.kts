import java.io.File

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("org.jetbrains.kotlin.plugin.compose")
}

val rootVersionFile = File(rootDir.parentFile, "VERSION")
val resolvedVersionName = System.getenv("QIYU_VERSION_NAME")
    ?: if (rootVersionFile.exists()) rootVersionFile.readText().trim() else "0.1.0"
val resolvedVersionCode = System.getenv("QIYU_VERSION_CODE")?.toIntOrNull() ?: 1

android {
    namespace = "com.qiyu.moonny"
    compileSdk = 35
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "com.qiyu.moonny"
        minSdk = 26
        targetSdk = 35
        versionCode = resolvedVersionCode
        versionName = resolvedVersionName
    }

    androidResources {
        // Keep binary dictionaries uncompressed so extraction / mmap works reliably.
        noCompress += listOf("imedict", "imelm")
    }

    signingConfigs {
        val ksFile = file("release.keystore")
        if (ksFile.exists() && System.getenv("KEYSTORE_PASSWORD") != null) {
            create("release") {
                storeFile = ksFile
                storePassword = System.getenv("KEYSTORE_PASSWORD")
                keyAlias = System.getenv("KEY_ALIAS")
                keyPassword = System.getenv("KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
        debug {
            applicationIdSuffix = ".debug"
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }

    sourceSets["main"].kotlin.srcDir(layout.buildDirectory.dir("generated/uniffi"))
}

val cargoBuildLocal by tasks.registering(Exec::class) {
    onlyIf { System.getenv("SKIP_CARGO_BUILD") != "true" }
    workingDir = File(rootDir.parentFile, "rust")
    commandLine(
        "cargo", "ndk",
        "-t", "arm64-v8a",
        "--platform", "26",
        "-o", File(projectDir, "src/main/jniLibs").absolutePath,
        "build", "--release", "-p", "ime-ffi"
    )
}

tasks.named("preBuild") {
    dependsOn(cargoBuildLocal)
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.autofill:autofill:1.1.0")
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")
    // JNA runtime required by UniFFI Kotlin bindings
    implementation("net.java.dev.jna:jna:5.15.0@aar")
}
