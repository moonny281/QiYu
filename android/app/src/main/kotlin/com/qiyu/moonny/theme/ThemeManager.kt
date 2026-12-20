package com.qiyu.moonny.theme

import android.content.Context
import android.os.Build
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.json.Json
import java.io.File
import java.util.zip.ZipInputStream

class ThemeManager(private val context: Context) {
    private val json = Json { ignoreUnknownKeys = true }
    private val prefs = context.getSharedPreferences("qiyu_theme_prefs", Context.MODE_PRIVATE)
    private val customThemesDir = File(context.filesDir, "custom_themes").apply { mkdirs() }

    private val _currentTheme = MutableStateFlow(loadSelectedTheme())
    val currentTheme: StateFlow<CompiledTheme> = _currentTheme.asStateFlow()

    fun listBuiltInThemes(): List<QiyuThemeConfig> {
        val files = context.assets.list("themes") ?: return emptyList()
        return files.filter { it.endsWith(".json") }.mapNotNull { name ->
            runCatching {
                val raw = context.assets.open("themes/$name").bufferedReader().use { it.readText() }
                json.decodeFromString<QiyuThemeConfig>(raw)
            }.getOrNull()
        }
    }

    fun selectTheme(themeId: String) {
        prefs.edit().putString("selected_theme_id", themeId).apply()
        _currentTheme.value = loadSelectedTheme()
    }

    /** Manually import a local .imetheme ZIP package (no online store, zero network). */
    fun importThemeZip(inputStream: java.io.InputStream): Result<QiyuThemeConfig> = runCatching {
        var parsedConfig: QiyuThemeConfig? = null
        ZipInputStream(inputStream).use { zis ->
            var entry = zis.nextEntry
            while (entry != null) {
                val safeName = File(entry.name).name
                if (safeName == "theme.json") {
                    val text = zis.bufferedReader().readText()
                    val cfg = json.decodeFromString<QiyuThemeConfig>(text)
                    File(customThemesDir, "${cfg.id}.json").writeText(text)
                    parsedConfig = cfg
                }
                zis.closeEntry()
                entry = zis.nextEntry
            }
        }
        parsedConfig ?: error("theme.json missing in .imetheme archive")
    }

    private fun loadSelectedTheme(): CompiledTheme {
        val selectedId = prefs.getString("selected_theme_id", "retro_mechanical") ?: "retro_mechanical"
        val config = listBuiltInThemes().firstOrNull { it.id == selectedId }
            ?: loadCustomTheme(selectedId)
            ?: listBuiltInThemes().first()
        return compile(config)
    }

    private fun loadCustomTheme(id: String): QiyuThemeConfig? {
        val f = File(customThemesDir, "$id.json")
        if (!f.exists()) return null
        return runCatching { json.decodeFromString<QiyuThemeConfig>(f.readText()) }.getOrNull()
    }

    private fun compile(cfg: QiyuThemeConfig): CompiledTheme {
        val p = cfg.palette
        var keyboardBg = parseCssHexColor(p.keyboardBg)
        var candidateBg = parseCssHexColor(p.candidateBg)
        var keyBg = parseCssHexColor(p.keyBg)
        var enterKeyBg = parseCssHexColor(p.enterKeyBg)

        if (cfg.dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            keyboardBg = context.getColor(android.R.color.system_neutral1_100)
            candidateBg = context.getColor(android.R.color.system_neutral1_200)
            keyBg = context.getColor(android.R.color.system_neutral1_10)
            enterKeyBg = context.getColor(android.R.color.system_accent1_600)
        }

        return CompiledTheme(
            id = cfg.id,
            name = cfg.name,
            isDark = cfg.isDark,
            keyboardBg = keyboardBg,
            candidateBg = candidateBg,
            keyBg = keyBg,
            keyPressedBg = parseCssHexColor(p.keyPressedBg),
            keyText = parseCssHexColor(p.keyText),
            keyHintText = parseCssHexColor(p.keyHintText),
            actionKeyBg = parseCssHexColor(p.actionKeyBg),
            enterKeyBg = enterKeyBg,
            enterKeyText = parseCssHexColor(p.enterKeyText),
            keyShadow = parseCssHexColor(p.keyShadow),
            keyBorder = parseCssHexColor(p.keyBorder),
            cornerRadiusDp = cfg.metrics.keyCornerRadiusDp,
            borderWidthDp = cfg.metrics.keyBorderWidthDp,
            shadowOffsetYDp = cfg.metrics.keyShadowOffsetYDp,
        )
    }
}
