package com.qiyu.moonny.core

import android.content.Context
import android.os.UserManager
import com.qiyu.moonny.security.AssetExtractor
import com.qiyu.moonny.security.KeystoreVault
import uniffi.ime_ffi.QiyuRustEngine
import uniffi.ime_ffi.generateFreshDek
import java.io.File

/**
 * One Rust engine per process, shared by the IME service and the settings screens
 * (the encrypted habit database may only be opened once).
 */
object EngineHost {
    private var engine: QiyuRustEngine? = null
    /** True when the current engine was created while the device was still locked (Direct Boot). */
    private var createdLocked = false

    @Synchronized
    fun get(context: Context): QiyuRustEngine? {
        val app = context.applicationContext
        val unlocked = app.getSystemService(UserManager::class.java)?.isUserUnlocked ?: true
        val cur = engine
        // Rebuild exactly once: when the device is unlocked after an engine was created in Direct Boot.
        // Never rebuild merely because the habit store is unavailable: that would wipe the pre-edit on every key.
        if (cur != null && !(createdLocked && unlocked)) return cur
        try { cur?.close() } catch (_: Throwable) {}
        engine = null
        return create(app, unlocked)
    }

    private fun create(app: Context, unlocked: Boolean): QiyuRustEngine? {
        return try {
            val dictDir = AssetExtractor.ensureDictsExtracted(app)
            var dek: ByteArray? = null
            var dbPath: String? = null
            if (unlocked) {
                try {
                    val vault = KeystoreVault(app)
                    if (!vault.hasWrappedDek()) vault.wrapAndStoreDek(generateFreshDek())
                    dek = vault.unwrapDek()
                    if (dek != null) dbPath = File(app.filesDir, "user_habit.redb").absolutePath
                } catch (_: Throwable) {
                    dek = null
                    dbPath = null
                }
            }
            val e = QiyuRustEngine(dictDir.absolutePath, dbPath, dek)
            dek?.fill(0)
            e.setConfig(QiyuPrefs.get(app).toFfiConfig())
            createdLocked = !unlocked
            engine = e
            e
        } catch (_: Throwable) {
            null
        }
    }

    @Synchronized
    fun invalidate() {
        try { engine?.close() } catch (_: Throwable) {}
        engine = null
        createdLocked = false
    }
}
