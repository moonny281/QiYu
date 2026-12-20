package com.qiyu.moonny.theme

import android.graphics.Color
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class QiyuThemeConfig(
    val id: String,
    val name: String,
    val version: Int = 1,
    @SerialName("is_dark") val isDark: Boolean = false,
    @SerialName("dynamic_color") val dynamicColor: Boolean = false,
    val palette: ThemePaletteRaw,
    val metrics: ThemeMetricsRaw,
    @SerialName("background_image") val backgroundImage: ThemeBackgroundRaw = ThemeBackgroundRaw(),
)

@Serializable
data class ThemePaletteRaw(
    @SerialName("keyboard_bg") val keyboardBg: String,
    @SerialName("candidate_bg") val candidateBg: String,
    @SerialName("key_bg") val keyBg: String,
    @SerialName("key_pressed_bg") val keyPressedBg: String,
    @SerialName("key_text") val keyText: String,
    @SerialName("key_hint_text") val keyHintText: String,
    @SerialName("action_key_bg") val actionKeyBg: String,
    @SerialName("enter_key_bg") val enterKeyBg: String,
    @SerialName("enter_key_text") val enterKeyText: String,
    @SerialName("key_shadow") val keyShadow: String,
    @SerialName("key_border") val keyBorder: String,
)

@Serializable
data class ThemeMetricsRaw(
    @SerialName("key_corner_radius_dp") val keyCornerRadiusDp: Float = 8f,
    @SerialName("key_elevation_dp") val keyElevationDp: Float = 1f,
    @SerialName("key_border_width_dp") val keyBorderWidthDp: Float = 0f,
    @SerialName("key_shadow_offset_y_dp") val keyShadowOffsetYDp: Float = 1f,
)

@Serializable
data class ThemeBackgroundRaw(
    @SerialName("asset_path") val assetPath: String? = null,
    @SerialName("blur_radius") val blurRadius: Int = 0,
    @SerialName("overlay_alpha") val overlayAlpha: Float = 0f,
)

data class CompiledTheme(
    val id: String,
    val name: String,
    val isDark: Boolean,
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
    val cornerRadiusDp: Float,
    val borderWidthDp: Float,
    val shadowOffsetYDp: Float,
)

/**
 * Parses both standard #RRGGBB and CSS-style #RRGGBBAA (used in qiyu_themes.zip)
 * into Android's packed ARGB Int.
 */
fun parseCssHexColor(hex: String): Int {
    val clean = hex.trim().removePrefix("#")
    return when (clean.length) {
        6 -> {
            val rgb = clean.toLong(16).toInt()
            (0xFF shl 24) or rgb
        }
        8 -> {
            // Convert #RRGGBBAA -> #AARRGGBB
            val rrggbb = clean.substring(0, 6).toLong(16).toInt()
            val aa = clean.substring(6, 8).toLong(16).toInt()
            (aa shl 24) or rrggbb
        }
        else -> Color.MAGENTA
    }
}
