package com.qiyu.moonny.theme

import android.content.Context
import android.content.SharedPreferences
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.os.Build
import com.qiyu.moonny.core.QiyuPrefs
import org.json.JSONObject
import java.io.File
import java.io.InputStream
import java.util.zip.ZipInputStream

data class ThemeMeta(val id: String, val name: String, val isDark: Boolean, val custom: Boolean)

/**
 * Loads built-in themes from assets and user themes (`.imetheme` zip packs) from device-protected storage.
 * Theme JSON is parsed with org.json: no reflection, nothing for R8 to strip.
 */
class ThemeManager private constructor(private val app: Context) {
    private val prefs = QiyuPrefs.get(app)
    private val customDir = File(app.createDeviceProtectedStorageContext().filesDir, "themes").apply { mkdirs() }
    private val cache = HashMap<String, CompiledTheme>()
    private val listeners = ArrayList<(CompiledTheme) -> Unit>()

    private val prefListener = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
        if (key == "theme_id") notifyChanged()
    }

    init { prefs.listen(prefListener) }

    fun addListener(l: (CompiledTheme) -> Unit) { synchronized(listeners) { listeners.add(l) } }
    fun removeListener(l: (CompiledTheme) -> Unit) { synchronized(listeners) { listeners.remove(l) } }

    private fun notifyChanged() {
        val t = current()
        val copy = synchronized(listeners) { listeners.toList() }
        copy.forEach { it(t) }
    }

    fun current(): CompiledTheme = load(prefs.themeId) ?: load("retro_mechanical") ?: fallback()

    fun select(id: String) { prefs.themeId = id }

    fun list(): List<ThemeMeta> {
        val out = ArrayList<ThemeMeta>()
        val builtin = (app.assets.list("themes") ?: emptyArray()).filter { it.endsWith(".json") }.sorted()
        for (f in builtin) readMeta(app.assets.open("themes/$f").use { it.readBytes().decodeToString() }, false)?.let { out.add(it) }
        // keep the signature theme first
        out.sortBy { if (it.id == "retro_mechanical") 0 else 1 }
        for (d in customDir.listFiles()?.filter { it.isDirectory }?.sortedBy { it.name } ?: emptyList()) {
            val jf = File(d, "theme.json")
            if (jf.exists()) readMeta(jf.readText(), true)?.let { out.add(it) }
        }
        return out
    }

    private fun readMeta(json: String, custom: Boolean): ThemeMeta? = try {
        val o = JSONObject(json)
        ThemeMeta(o.getString("id"), o.optString("name", o.getString("id")), o.optBoolean("is_dark"), custom)
    } catch (_: Exception) { null }

    @Synchronized
    fun load(id: String): CompiledTheme? {
        cache[id]?.let { return it }
        val t = try { compile(id) } catch (_: Exception) { null } ?: return null
        cache[id] = t
        return t
    }

    private fun compile(id: String): CompiledTheme? {
        val customJson = File(customDir, "$id/theme.json")
        val custom = customJson.exists()
        val text = if (custom) customJson.readText() else {
            val names = app.assets.list("themes") ?: return null
            if ("$id.json" !in names) return null
            app.assets.open("themes/$id.json").use { it.readBytes().decodeToString() }
        }
        val o = JSONObject(text)
        val p = o.getJSONObject("palette")
        val m = o.optJSONObject("metrics") ?: JSONObject()
        val dark = o.optBoolean("is_dark")
        fun c(key: String, def: Int) = if (p.has(key)) parseCssColor(p.getString(key), def) else def

        var keyboardBg = c("keyboard_bg", Color.LTGRAY)
        var candidateBg = c("candidate_bg", keyboardBg)
        var keyBg = c("key_bg", Color.WHITE)
        var keyPressed = c("key_pressed_bg", blend(keyBg, Color.GRAY, 0.25f))
        var keyText = c("key_text", Color.BLACK)
        var hint = c("key_hint_text", blend(keyText, keyBg, 0.5f))
        var action = c("action_key_bg", blend(keyBg, keyboardBg, 0.5f))
        var enter = c("enter_key_bg", Color.rgb(0xD9, 0x5D, 0x39))
        val enterText = c("enter_key_text", Color.WHITE)
        val shadow = c("key_shadow", Color.TRANSPARENT)
        val border = c("key_border", Color.TRANSPARENT)
        var accent = c("accent", enter)
        var popupBg = c("popup_bg", keyText)
        var popupText = c("popup_text", keyBg)
        val divider = c("divider", blend(keyboardBg, keyText, 0.15f))

        var effectiveDark = dark
        if (o.optBoolean("dynamic_color") && Build.VERSION.SDK_INT >= 31) {
            val night = (app.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
            effectiveDark = night
            fun sys(r: Int) = app.getColor(r)
            val acc = sys(if (night) android.R.color.system_accent1_200 else android.R.color.system_accent1_600)
            keyboardBg = sys(if (night) android.R.color.system_neutral1_900 else android.R.color.system_neutral2_50)
            candidateBg = sys(if (night) android.R.color.system_neutral1_800 else android.R.color.system_neutral2_100)
            keyBg = sys(if (night) android.R.color.system_neutral1_700 else android.R.color.system_neutral1_0)
            keyPressed = sys(if (night) android.R.color.system_neutral1_600 else android.R.color.system_accent2_100)
            keyText = sys(if (night) android.R.color.system_neutral1_50 else android.R.color.system_neutral1_900)
            hint = sys(if (night) android.R.color.system_neutral2_300 else android.R.color.system_neutral2_600)
            action = sys(if (night) android.R.color.system_neutral1_800 else android.R.color.system_accent2_100)
            enter = acc
            accent = acc
            popupBg = keyText
            popupText = keyBg
        }

        val bg = o.optJSONObject("background_image")
        var bitmap: Bitmap? = null
        var overlay = 0f
        val rel = bg?.optString("asset_path").takeUnless { it.isNullOrEmpty() || it == "null" }
        if (bg != null && rel != null) {
            overlay = bg.optDouble("overlay_alpha", 0.0).toFloat().coerceIn(0f, 0.8f)
            bitmap = loadBackground(custom, id, rel, bg.optInt("blur_radius", 0))
        }
        return CompiledTheme(
            id = id, name = o.optString("name", id), isDark = effectiveDark, custom = custom,
            keyboardBg = keyboardBg, candidateBg = candidateBg, keyBg = keyBg, keyPressedBg = keyPressed,
            keyText = keyText, keyHintText = hint, actionKeyBg = action, enterKeyBg = enter, enterKeyText = enterText,
            keyShadow = shadow, keyBorder = border, accent = accent, popupBg = popupBg, popupText = popupText, divider = divider,
            cornerRadiusDp = m.optDouble("key_corner_radius_dp", 8.0).toFloat().coerceIn(0f, 24f),
            elevationDp = m.optDouble("key_elevation_dp", 1.0).toFloat().coerceIn(0f, 6f),
            borderWidthDp = m.optDouble("key_border_width_dp", 0.0).toFloat().coerceIn(0f, 3f),
            shadowOffsetYDp = m.optDouble("key_shadow_offset_y_dp", 1.0).toFloat().coerceIn(0f, 4f),
            background = bitmap, overlayAlpha = overlay,
        )
    }

    private fun loadBackground(custom: Boolean, id: String, rel: String, blur: Int): Bitmap? {
        val safe = rel.replace("..", "")
        val opts = BitmapFactory.Options().apply { inSampleSize = 1 }
        val raw = try {
            if (custom) BitmapFactory.decodeFile(File(customDir, "$id/${File(safe).name}").path, opts)
            else app.assets.open(safe).use { BitmapFactory.decodeStream(it, null, opts) }
        } catch (_: Exception) { null } ?: return null
        val maxW = 1080
        val scaled = if (raw.width > maxW) Bitmap.createScaledBitmap(raw, maxW, raw.height * maxW / raw.width, true) else raw
        if (blur <= 1) return scaled
        // cheap blur: shrink then enlarge with bilinear filtering
        val f = blur.coerceIn(2, 24)
        val small = Bitmap.createScaledBitmap(scaled, (scaled.width / f).coerceAtLeast(2), (scaled.height / f).coerceAtLeast(2), true)
        return Bitmap.createScaledBitmap(small, scaled.width, scaled.height, true)
    }

    /** Import a `.imetheme` pack (zip containing theme.json and optional image). Returns the theme id. */
    fun importPack(input: InputStream): Result<String> = runCatching {
        val tmp = File(app.cacheDir, "theme_import_${System.nanoTime()}").apply { mkdirs() }
        try {
            var entries = 0
            var total = 0L
            ZipInputStream(input.buffered()).use { zip ->
                while (true) {
                    val e = zip.nextEntry ?: break
                    if (e.isDirectory) continue
                    if (++entries > 16) error("文件数量过多")
                    val name = File(e.name).name
                    val ext = name.substringAfterLast('.', "").lowercase()
                    if (ext !in setOf("json", "png", "jpg", "jpeg", "webp")) continue
                    File(tmp, name).outputStream().use { out ->
                        val buf = ByteArray(8192)
                        while (true) {
                            val n = zip.read(buf)
                            if (n < 0) break
                            total += n
                            if (total > 8L * 1024 * 1024) error("皮肤包超过 8 MB")
                            out.write(buf, 0, n)
                        }
                    }
                }
            }
            val json = File(tmp, "theme.json")
            if (!json.exists()) error("皮肤包缺少 theme.json")
            val o = JSONObject(json.readText())
            val rawId = o.getString("id")
            val id = rawId.filter { it.isLetterOrDigit() || it == '_' || it == '-' }.take(40)
            if (id.isEmpty()) error("皮肤 id 无效")
            o.getJSONObject("palette")
            val target = File(customDir, id)
            target.deleteRecursively()
            target.mkdirs()
            tmp.listFiles()?.forEach { it.copyTo(File(target, it.name), overwrite = true) }
            File(target, "theme.json").writeText(o.put("id", id).toString(2))
            synchronized(this) { cache.remove(id) }
            id
        } finally {
            tmp.deleteRecursively()
        }
    }

    fun delete(id: String): Boolean {
        val d = File(customDir, id)
        if (!d.exists()) return false
        d.deleteRecursively()
        synchronized(this) { cache.remove(id) }
        if (prefs.themeId == id) prefs.themeId = "retro_mechanical"
        return true
    }

    private fun fallback() = CompiledTheme(
        "fallback", "fallback", false, false, Color.LTGRAY, Color.LTGRAY, Color.WHITE, Color.GRAY, Color.BLACK, Color.DKGRAY,
        Color.LTGRAY, Color.rgb(0xD9, 0x5D, 0x39), Color.WHITE, Color.TRANSPARENT, Color.TRANSPARENT, Color.rgb(0xD9, 0x5D, 0x39),
        Color.BLACK, Color.WHITE, Color.GRAY, 8f, 1f, 0f, 1f, null, 0f,
    )

    companion object {
        @Volatile private var inst: ThemeManager? = null
        fun get(ctx: Context): ThemeManager = inst ?: synchronized(this) {
            inst ?: ThemeManager(ctx.applicationContext).also { inst = it }
        }
    }
}
