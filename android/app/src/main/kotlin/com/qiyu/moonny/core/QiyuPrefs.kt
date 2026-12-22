package com.qiyu.moonny.core

import android.content.Context
import android.content.SharedPreferences
import uniffi.ime_ffi.FfiConfig
import uniffi.ime_ffi.FfiScheme

/** All user-tunable settings. Stored in device-protected storage so the IME works during Direct Boot. */
class QiyuPrefs private constructor(ctx: Context) {
    val sp: SharedPreferences = ctx.createDeviceProtectedStorageContext()
        .getSharedPreferences("qiyu_prefs", Context.MODE_PRIVATE)

    private fun b(k: String, d: Boolean) = sp.getBoolean(k, d)
    private fun i(k: String, d: Int) = sp.getInt(k, d)
    private fun f(k: String, d: Float) = sp.getFloat(k, d)
    private fun s(k: String, d: String) = sp.getString(k, d) ?: d
    private fun put(block: SharedPreferences.Editor.() -> Unit) = sp.edit().apply(block).apply()

    // ---- appearance
    var themeId: String get() = s("theme_id", "retro_mechanical"); set(v) = put { putString("theme_id", v) }
    var heightScale: Float get() = f("height_scale", 1.0f); set(v) = put { putFloat("height_scale", v) }
    var fontScale: Float get() = f("font_scale", 1.0f); set(v) = put { putFloat("font_scale", v) }
    var keyGapDp: Float get() = f("key_gap_dp", 4f); set(v) = put { putFloat("key_gap_dp", v) }
    /** 0 = off, 1 = left hand, 2 = right hand */
    var oneHanded: Int get() = i("one_handed", 0); set(v) = put { putInt("one_handed", v) }
    var numberRow: Boolean get() = b("number_row", false); set(v) = put { putBoolean("number_row", v) }
    var keyPreview: Boolean get() = b("key_preview", true); set(v) = put { putBoolean("key_preview", v) }
    /** 0 = off, 1 = light, 2 = strong */
    var haptic: Int get() = i("haptic", 1); set(v) = put { putInt("haptic", v) }
    var keySound: Boolean get() = b("key_sound", false); set(v) = put { putBoolean("key_sound", v) }

    // ---- input
    var scheme: String get() = s("scheme", "full"); set(v) = put { putString("scheme", v) }
    var fuzzyZZh: Boolean get() = b("fz_z_zh", false); set(v) = put { putBoolean("fz_z_zh", v) }
    var fuzzyCCh: Boolean get() = b("fz_c_ch", false); set(v) = put { putBoolean("fz_c_ch", v) }
    var fuzzySSh: Boolean get() = b("fz_s_sh", false); set(v) = put { putBoolean("fz_s_sh", v) }
    var fuzzyNL: Boolean get() = b("fz_n_l", false); set(v) = put { putBoolean("fz_n_l", v) }
    var fuzzyFH: Boolean get() = b("fz_f_h", false); set(v) = put { putBoolean("fz_f_h", v) }
    var fuzzyInIng: Boolean get() = b("fz_in_ing", false); set(v) = put { putBoolean("fz_in_ing", v) }
    var fuzzyEnEng: Boolean get() = b("fz_en_eng", false); set(v) = put { putBoolean("fz_en_eng", v) }
    var fuzzyAnAng: Boolean get() = b("fz_an_ang", false); set(v) = put { putBoolean("fz_an_ang", v) }
    var learn: Boolean get() = b("learn", true); set(v) = put { putBoolean("learn", v) }
    var englishAutocorrect: Boolean get() = b("en_autocorrect", false); set(v) = put { putBoolean("en_autocorrect", v) }
    var autoCapitalize: Boolean get() = b("auto_caps", true); set(v) = put { putBoolean("auto_caps", v) }
    var doubleSpacePeriod: Boolean get() = b("double_space", true); set(v) = put { putBoolean("double_space", v) }
    var maxCandidates: Int get() = i("max_cand", 40); set(v) = put { putInt("max_cand", v) }
    var startInChinese: Boolean get() = b("start_chinese", true); set(v) = put { putBoolean("start_chinese", v) }

    // ---- privacy
    var secureFlag: Boolean get() = b("secure_flag", true); set(v) = put { putBoolean("secure_flag", v) }
    var clipboardHistory: Boolean get() = b("clip_history", true); set(v) = put { putBoolean("clip_history", v) }

    // ---- small persisted lists
    var recentEmoji: List<String>
        get() = s("recent_emoji", "").split(' ').filter { it.isNotEmpty() }
        set(v) = put { putString("recent_emoji", v.take(32).joinToString(" ")) }

    fun toFfiConfig(): FfiConfig = FfiConfig(
        fuzzyZZh = fuzzyZZh, fuzzyCCh = fuzzyCCh, fuzzySSh = fuzzySSh, fuzzyNL = fuzzyNL,
        fuzzyFH = fuzzyFH, fuzzyInIng = fuzzyInIng, fuzzyEnEng = fuzzyEnEng, fuzzyAnAng = fuzzyAnAng,
        scheme = when (scheme) { "xiaohe" -> FfiScheme.XIAOHE; "ziranma" -> FfiScheme.ZIRANMA; else -> FfiScheme.FULL },
        maxCandidates = maxCandidates.toUInt(), learn = learn, englishAutocorrect = englishAutocorrect,
    )

    fun listen(l: SharedPreferences.OnSharedPreferenceChangeListener) = sp.registerOnSharedPreferenceChangeListener(l)
    fun unlisten(l: SharedPreferences.OnSharedPreferenceChangeListener) = sp.unregisterOnSharedPreferenceChangeListener(l)

    companion object {
        @Volatile private var inst: QiyuPrefs? = null
        fun get(ctx: Context): QiyuPrefs = inst ?: synchronized(this) {
            inst ?: QiyuPrefs(ctx.applicationContext).also { inst = it }
        }
    }
}
