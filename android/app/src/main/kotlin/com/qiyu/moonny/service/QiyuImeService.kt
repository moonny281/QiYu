package com.qiyu.moonny.service

import android.inputmethodservice.InputMethodService
import android.os.Build
import android.os.UserManager
import android.view.View
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InlineSuggestionsRequest
import android.view.inputmethod.InlineSuggestionsResponse
import android.widget.LinearLayout
import com.qiyu.moonny.layout.KeyAction
import com.qiyu.moonny.layout.KeySpec
import com.qiyu.moonny.layout.KeyboardPage
import com.qiyu.moonny.layout.KeyboardSizePrefs
import com.qiyu.moonny.layout.LayoutCalculator
import com.qiyu.moonny.layout.ShiftState
import com.qiyu.moonny.security.AssetExtractor
import com.qiyu.moonny.security.KeystoreVault
import com.qiyu.moonny.theme.ThemeManager
import com.qiyu.moonny.ui.CandidateBarView
import com.qiyu.moonny.ui.KeyboardCanvasView
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import uniffi.ime_ffi.FfiInputMode
import uniffi.ime_ffi.ImeException
import uniffi.ime_ffi.QiyuRustEngine
import uniffi.ime_ffi.generateFreshDek
import java.io.File

class QiyuImeService : InputMethodService() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val editorBridge = EditorBridge()

    private lateinit var themeManager: ThemeManager
    private lateinit var candidateBar: CandidateBarView
    private lateinit var keyboardView: KeyboardCanvasView

    @Volatile
    private var rustEngine: QiyuRustEngine? = null
    @Volatile
    private var passthroughMode = false
    private var crashCount = 0

    private var isChinese = true
    private var currentPage = KeyboardPage.QWERTY
    private var shiftState = ShiftState.OFF
    private var incognitoMode = false
    private var hasActivePreedit = false
    private var sizePrefs = KeyboardSizePrefs()

    override fun onCreate() {
        super.onCreate()
        themeManager = ThemeManager(this)
        initRustEngineAsync()
    }

    private fun initRustEngineAsync() {
        scope.launch(Dispatchers.IO) {
            runCatching {
                val dictDir = AssetExtractor.ensureDictsExtracted(this@QiyuImeService)
                val userManager = getSystemService(UserManager::class.java)
                val isUnlocked = userManager?.isUserUnlocked ?: true

                // Isolate Keystore errors so Chinese decoding ALWAYS works even if StrongBox/Keystore fails
                val (dbPath, dekBytes) = if (isUnlocked) {
                    runCatching {
                        val vault = KeystoreVault(this@QiyuImeService)
                        val dek = if (vault.hasWrappedDek()) {
                            vault.unwrapDek()
                        } else {
                            val fresh = generateFreshDek()
                            vault.wrapAndStoreDek(fresh)
                            fresh
                        }
                        File(filesDir, "user_habit.redb").absolutePath to dek
                    }.getOrElse { null to null }
                } else {
                    null to null
                }

                try {
                    rustEngine = QiyuRustEngine(dictDir.absolutePath, dbPath, dekBytes)
                    passthroughMode = false
                } finally {
                    dekBytes?.fill(0)
                }
            }.onFailure {
                passthroughMode = true
            }
        }
    }

    override fun onCreateInputView(): View {
        val theme = themeManager.currentTheme.value
        candidateBar = CandidateBarView(this, theme).apply {
            listener = object : CandidateBarView.Listener {
                override fun onCandidateClick(index: Int) {
                    handleSelectCandidate(index)
                }
                override fun onCandidateLongClick(index: Int) {
                    safeEngineCall { it.deleteCandidate(index.toUInt()) }
                }
            }
        }
        keyboardView = KeyboardCanvasView(this, theme, sizePrefs).apply {
            listener = object : KeyboardCanvasView.Listener {
                override fun onKeyCommitted(spec: KeySpec) = handleKeyCommitted(spec)
                override fun onCursorSwipe(deltaSteps: Int) {
                    editorBridge.moveCursor(currentInputConnection, deltaSteps)
                }
            }
        }
        refreshKeyboardRows()

        scope.launch {
            themeManager.currentTheme.collect { compiled ->
                candidateBar.applyTheme(compiled)
                keyboardView.updateTheme(compiled)
            }
        }

        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(candidateBar)
            addView(keyboardView)
        }
    }

    override fun onStartInput(attribute: EditorInfo?, restarting: Boolean) {
        super.onStartInput(attribute, restarting)
        incognitoMode = editorBridge.isSensitiveField(attribute)
        editorBridge.clearUndoState()
        safeEngineCall { it.setIncognito(incognitoMode) }
        if (::candidateBar.isInitialized) {
            candidateBar.render("", emptyList(), incognitoMode)
        }
        if (incognitoMode) {
            window?.window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        } else {
            window?.window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
    }

    override fun onUpdateSelection(
        oldSelStart: Int,
        oldSelEnd: Int,
        newSelStart: Int,
        newSelEnd: Int,
        candidatesStart: Int,
        candidatesEnd: Int,
    ) {
        super.onUpdateSelection(oldSelStart, oldSelEnd, newSelStart, newSelEnd, candidatesStart, candidatesEnd)
        if (oldSelStart != newSelStart || oldSelEnd != newSelEnd) {
            editorBridge.clearUndoState()
            safeEngineCall { it.resetComposition() }
            if (::candidateBar.isInitialized) {
                candidateBar.render("", emptyList(), incognitoMode)
            }
        }
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        super.onFinishInputView(finishingInput)
        scope.launch(Dispatchers.IO) {
            runCatching { rustEngine?.flushHabits() }
        }
    }

    override fun onCreateInlineSuggestionsRequest(uiExtras: android.os.Bundle): InlineSuggestionsRequest? {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            super.onCreateInlineSuggestionsRequest(uiExtras)
        } else {
            null
        }
    }

    override fun onInlineSuggestionsResponse(response: InlineSuggestionsResponse): Boolean {
        return Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
    }

    private fun handleKeyCommitted(spec: KeySpec) {
        val nowSec = System.currentTimeMillis() / 1000L
        when (spec.action) {
            KeyAction.CHAR -> {
                if (passthroughMode || rustEngine == null) {
                    editorBridge.commitText(currentInputConnection, spec.output)
                    return
                }
                val ch = spec.output.firstOrNull()?.code?.toUByte() ?: return
                safeEngineCall { it.processKey(ch, nowSec) }
                if (shiftState == ShiftState.ONCE) {
                    shiftState = ShiftState.OFF
                    refreshKeyboardRows()
                }
            }
            KeyAction.BACKSPACE -> {
                val hadPreedit = hasActivePreedit
                if (hadPreedit) {
                    safeEngineCall { it.backspace(nowSec) }
                } else {
                    editorBridge.deleteOneOrUndoCommit(currentInputConnection)
                }
            }
            KeyAction.SHIFT -> {
                shiftState = when (shiftState) {
                    ShiftState.OFF -> ShiftState.ONCE
                    ShiftState.ONCE -> ShiftState.CAPS_LOCK
                    ShiftState.CAPS_LOCK -> ShiftState.OFF
                }
                refreshKeyboardRows()
            }
            KeyAction.MODE_LANG -> {
                isChinese = !isChinese
                safeEngineCall {
                    it.setMode(if (isChinese) FfiInputMode.CHINESE else FfiInputMode.ENGLISH)
                }
                refreshKeyboardRows()
            }
            KeyAction.MODE_SYMBOLS -> {
                currentPage = if (currentPage == KeyboardPage.SYMBOLS) KeyboardPage.QWERTY else KeyboardPage.SYMBOLS
                refreshKeyboardRows()
            }
            KeyAction.MODE_EMOJI -> {
                editorBridge.commitText(currentInputConnection, "😊")
            }
            KeyAction.SPACE -> {
                if (hasActivePreedit && !passthroughMode) {
                    handleSelectCandidate(0)
                } else {
                    editorBridge.commitText(currentInputConnection, " ")
                }
            }
            KeyAction.ENTER -> {
                if (hasActivePreedit && !passthroughMode) {
                    // Commit raw preedit or top candidate on Enter when composing
                    handleSelectCandidate(0)
                } else {
                    editorBridge.commitText(currentInputConnection, "\n")
                }
            }
            KeyAction.PUNCTUATION -> {
                if (hasActivePreedit && !passthroughMode) {
                    handleSelectCandidate(0)
                }
                editorBridge.commitText(currentInputConnection, spec.output)
            }
        }
    }

    private fun handleSelectCandidate(index: Int) {
        val nowSec = System.currentTimeMillis() / 1000L
        safeEngineCall { it.selectCandidate(index.toUInt(), nowSec) }
    }

    private fun safeEngineCall(
        block: (QiyuRustEngine) -> uniffi.ime_ffi.FfiEngineOutput
    ): uniffi.ime_ffi.FfiEngineOutput? {
        val engine = rustEngine ?: return null
        return try {
            val out = block(engine)
            out.commitText?.let { editorBridge.commitText(currentInputConnection, it) }
            hasActivePreedit = out.preedit.isNotEmpty()
            candidateBar.render(out.preedit, out.candidates.map { it.text }, incognitoMode)
            out
        } catch (_: ImeException) {
            passthroughMode = true
            rustEngine = null
            if (crashCount < 3) {
                crashCount += 1
                initRustEngineAsync()
            }
            null
        }
    }

    private fun refreshKeyboardRows() {
        val rows = when (currentPage) {
            KeyboardPage.SYMBOLS -> LayoutCalculator.buildSymbolRows(isChinese)
            else -> LayoutCalculator.buildQwertyRows(isChinese, shiftState)
        }
        keyboardView.updateLayout(rows, sizePrefs)
    }

    override fun onDestroy() {
        super.onDestroy()
        scope.cancel()
    }
}
