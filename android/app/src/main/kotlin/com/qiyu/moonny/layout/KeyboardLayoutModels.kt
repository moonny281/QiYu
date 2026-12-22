package com.qiyu.moonny.layout

import android.graphics.RectF

enum class KeyAction { CHAR, SHIFT, BACKSPACE, SPACE, ENTER, MODE_LANG, MODE_SYMBOLS, MODE_SYMBOLS2, MODE_BACK, PUNCT, SEPARATOR, SPACER }

enum class PageKind { QWERTY, SYMBOLS, SYMBOLS2, NUMPAD }

enum class ShiftState { OFF, ONCE, LOCKED }

enum class FieldKind { TEXT, PASSWORD, EMAIL, URI, NUMBER, PHONE }

data class KeySpec(
    val label: String,
    val output: String = label,
    val action: KeyAction = KeyAction.CHAR,
    val weight: Float = 1f,
    val hint: String? = null,
    /** Text committed on long press (null = no long-press behaviour). */
    val longPress: String? = null,
    val isActionKey: Boolean = false,
)

data class KeyRow(val keys: List<KeySpec>)

data class LayoutRequest(
    val page: PageKind,
    val chinese: Boolean,
    val shift: ShiftState,
    val composing: Boolean,
    val numberRow: Boolean,
    val enterLabel: String,
    val field: FieldKind,
)

class RenderedKey(val spec: KeySpec, val rect: RectF, val row: Int)
