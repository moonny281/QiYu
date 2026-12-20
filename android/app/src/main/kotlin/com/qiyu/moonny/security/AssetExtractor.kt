package com.qiyu.moonny.security

import android.content.Context
import com.qiyu.moonny.BuildConfig
import java.io.File

/**
 * Extracts uncompressed `.imedict` / `.imelm` files from assets into
 * Device-Protected Storage so Rust can mmap them even during Direct Boot.
 * Automatically refreshes extracted files whenever APK versionCode changes.
 */
object AssetExtractor {
    fun ensureDictsExtracted(context: Context): File {
        val dpContext = context.createDeviceProtectedStorageContext()
        val dictDir = File(dpContext.filesDir, "dicts").apply { mkdirs() }
        val stampFile = File(dictDir, ".version_code")
        val currentVersion = BuildConfig.VERSION_CODE.toString()
        val needsRefresh = !stampFile.exists() || stampFile.readText().trim() != currentVersion

        val assetFiles = context.assets.list("dicts") ?: return dictDir
        for (name in assetFiles) {
            val target = File(dictDir, name)
            if (needsRefresh || !target.exists() || target.length() == 0L) {
                context.assets.open("dicts/$name").use { input ->
                    target.outputStream().use { output -> input.copyTo(output) }
                }
            }
        }
        stampFile.writeText(currentVersion)
        return dictDir
    }
}
