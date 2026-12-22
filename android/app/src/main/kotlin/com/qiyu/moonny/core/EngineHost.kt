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
    private var storeAttached = false

    @Synchronized
    fun get(context: Context): QiyuRustEngine? {
        val app = context.applicationContext
        val unlocked = app.getSystemService(UserManager::class.java)?.isUserUnlocked ?: true
        val cur = engine
        if (cur != null && (storeAttached || !unlocked)) return cur
        // First start, or the device was unlocked after a Direct Boot start: (re)create with the habit store.
        try { cur?.close() } catch (_: Throwable) {}
        engine = null
        storeAttached = false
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
            storeAttached = e.hasUserStore()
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
        storeAttached = false
    }
}
