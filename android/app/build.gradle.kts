import java.io.File

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Works for both layouts: GitHub repo (android/ + rust/ side by side) and the standalone Android Studio project.
val repoRoot: File = if (File(rootDir, "rust").exists()) rootDir else rootDir.parentFile
val rootVersionFile = File(repoRoot, "VERSION")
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
        noCompress += listOf("imedict", "imelm", "bin")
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
        buildConfig = true
    }

    sourceSets["main"].kotlin.srcDir(layout.buildDirectory.dir("generated/uniffi"))
}

fun hasCargoNdk(): Boolean = try {
    ProcessBuilder("cargo", "ndk", "--version").redirectErrorStream(true).start().also { it.inputStream.readBytes() }.waitFor() == 0
} catch (e: Exception) {
    false
}

val cargoBuildLocal by tasks.registering(Exec::class) {
    onlyIf { System.getenv("SKIP_CARGO_BUILD") != "true" && hasCargoNdk() }
    workingDir = File(repoRoot, "rust")
    commandLine(
        "cargo", "ndk",
        "-t", "arm64-v8a",
        "--platform", "26",
        "-o", File(projectDir, "src/main/jniLibs").absolutePath,
        "build", "--release", "-p", "ime-ffi", "-p", "tinyime_core"
    )
}

// Fail early with a readable message instead of a runtime UnsatisfiedLinkError.
val verifyNativeLibs by tasks.registering {
    dependsOn(cargoBuildLocal)
    doLast {
        val libs = File(projectDir, "src/main/jniLibs").walkTopDown().filter { it.name == "libime_ffi.so" }.toList()
        val tiny = File(projectDir, "src/main/jniLibs").walkTopDown().any { it.name == "libtinyime_core.so" }
        if (libs.isEmpty() || !tiny) {
            throw GradleException(
                "libime_ffi.so / libtinyime_core.so not found. Install Rust + cargo-ndk (`cargo install cargo-ndk`, " +
                    "`rustup target add aarch64-linux-android`) and rebuild, or run rust/build_native.sh, " +
                    "or copy the .so files from a CI artifact into app/src/main/jniLibs/<abi>/."
            )
        }
    }
}

tasks.named("preBuild") {
    dependsOn(verifyNativeLibs)
}

dependencies {
    // Inline autofill suggestions (password managers) shown in the candidate bar
    implementation("androidx.autofill:autofill:1.1.0")
    // JNA runtime required by the UniFFI Kotlin bindings
    implementation("net.java.dev.jna:jna:5.15.0@aar")
}
