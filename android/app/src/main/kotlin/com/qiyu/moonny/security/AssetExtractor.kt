package com.qiyu.moonny.security

import android.content.Context
import java.io.File

/**
 * Extracts uncompressed `.imedict` / `.imelm` files from assets into
 * Device-Protected Storage so Rust can mmap them even during Direct Boot.
 */
object AssetExtractor {
    fun ensureDictsExtracted(context: Context): File {
        val dpContext = context.createDeviceProtectedStorageContext()
        val dictDir = File(dpContext.filesDir, "dicts").apply { mkdirs() }
        val assetFiles = context.assets.list("dicts") ?: return dictDir
        for (name in assetFiles) {
            val target = File(dictDir, name)
            if (!target.exists()) {
                context.assets.open("dicts/$name").use { input ->
                    target.outputStream().use { output -> input.copyTo(output) }
                }
            }
        }
        return dictDir
    }
}
