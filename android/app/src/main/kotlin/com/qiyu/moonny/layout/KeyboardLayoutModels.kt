package com.qiyu.moonny.layout

import android.graphics.RectF

enum class KeyboardPage {
    QWERTY,
    SYMBOLS,
    EMOJI,
}

enum class LayoutMode {
    STANDARD,
    ONE_HANDED_LEFT,
    ONE_HANDED_RIGHT,
    FLOATING,
    SPLIT,
}

enum class ShiftState {
    OFF,
    ONCE,
    CAPS_LOCK,
}

enum class KeyAction {
    CHAR,
    SHIFT,
    BACKSPACE,
    MODE_LANG,
    MODE_SYMBOLS,
    MODE_EMOJI,
    SPACE,
    ENTER,
    PUNCTUATION,
}

data class KeySpec(
    val label: String,
    val output: String,
    val action: KeyAction,
    val weight: Float = 1f,
    val hint: String? = null,
    val isActionKey: Boolean = false,
)

data class RenderedKey(
    val spec: KeySpec,
    val drawRect: RectF,
    val hitRect: RectF,
)

data class KeyboardSizePrefs(
    val heightDp: Float = 248f,
    val widthPercent: Float = 1.0f,
    val bottomInsetDp: Float = 8f,
    val sideMarginDp: Float = 4f,
    val keyGapDp: Float = 4f,
    val fontScale: Float = 1.0f,
    val layoutMode: LayoutMode = LayoutMode.STANDARD,
)
