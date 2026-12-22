package com.qiyu.moonny.theme

import android.graphics.Bitmap
import android.graphics.Color

/** Fully resolved theme used by every view. Colors are ARGB ints. */
class CompiledTheme(
    val id: String,
    val name: String,
    val isDark: Boolean,
    val custom: Boolean,
    val keyboardBg: Int,
    val candidateBg: Int,
    val keyBg: Int,
    val keyPressedBg: Int,
    val keyText: Int,
    val keyHintText: Int,
    val actionKeyBg: Int,
    val enterKeyBg: Int,
    val enterKeyText: Int,
    val keyShadow: Int,
    val keyBorder: Int,
    val accent: Int,
    val popupBg: Int,
    val popupText: Int,
    val divider: Int,
    val cornerRadiusDp: Float,
    val elevationDp: Float,
    val borderWidthDp: Float,
    val shadowOffsetYDp: Float,
    val background: Bitmap?,
    val overlayAlpha: Float,
) {
    val hasBackground: Boolean get() = background != null
}

/** Accepts `#RRGGBB`, `#AARRGGBB`-free CSS style `#RRGGBBAA`. */
fun parseCssColor(raw: String, fallback: Int = Color.MAGENTA): Int {
    val s = raw.trim().removePrefix("#")
    return try {
        when (s.length) {
            6 -> Color.parseColor("#$s")
            8 -> Color.argb(s.substring(6, 8).toInt(16), s.substring(0, 2).toInt(16), s.substring(2, 4).toInt(16), s.substring(4, 6).toInt(16))
            3 -> Color.parseColor("#" + s.map { "$it$it" }.joinToString(""))
            else -> fallback
        }
    } catch (_: IllegalArgumentException) {
        fallback
    }
}

fun Int.withAlpha(alpha: Int): Int = Color.argb(alpha.coerceIn(0, 255), Color.red(this), Color.green(this), Color.blue(this))

fun blend(a: Int, b: Int, t: Float): Int = Color.argb(
    (Color.alpha(a) + (Color.alpha(b) - Color.alpha(a)) * t).toInt(),
    (Color.red(a) + (Color.red(b) - Color.red(a)) * t).toInt(),
    (Color.green(a) + (Color.green(b) - Color.green(a)) * t).toInt(),
    (Color.blue(a) + (Color.blue(b) - Color.blue(a)) * t).toInt(),
)
