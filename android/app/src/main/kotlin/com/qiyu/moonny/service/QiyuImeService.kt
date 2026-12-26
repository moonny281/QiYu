package com.qiyu.moonny.service

import android.content.Intent
import android.content.res.Configuration
import android.graphics.RectF
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.os.Bundle
import android.util.Size
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InlineSuggestionsRequest
import android.view.inputmethod.InlineSuggestionsResponse
import android.view.inputmethod.InputMethodManager
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.Toast
import android.widget.inline.InlinePresentationSpec
import androidx.autofill.inline.UiVersions
import androidx.autofill.inline.v1.InlineSuggestionUi
import com.qiyu.moonny.R
import com.qiyu.moonny.core.EngineHost
import com.qiyu.moonny.core.QiyuPrefs
import com.qiyu.moonny.layout.FieldKind
import com.qiyu.moonny.layout.KeyAction
import com.qiyu.moonny.layout.KeySpec
import com.qiyu.moonny.layout.LayoutCalculator
import com.qiyu.moonny.layout.LayoutRequest
import com.qiyu.moonny.layout.PageKind
import com.qiyu.moonny.layout.RenderedKey
import com.qiyu.moonny.layout.ShiftState
import com.qiyu.moonny.settings.SettingsActivity
import com.qiyu.moonny.theme.CompiledTheme
import com.qiyu.moonny.theme.ThemeManager
import com.qiyu.moonny.ui.CandidatePanelView
import com.qiyu.moonny.ui.EmojiPanelView
import com.qiyu.moonny.ui.ImeRootView
import com.qiyu.moonny.ui.KeyboardCanvasView
import com.qiyu.moonny.ui.KeyboardListener
import com.qiyu.moonny.ui.ListPanelView
import com.qiyu.moonny.ui.PreviewOverlayView
import com.qiyu.moonny.ui.Tool
import com.qiyu.moonny.ui.TopBarListener
import com.qiyu.moonny.ui.TopBarView
import uniffi.ime_ffi.FfiCandidate
import uniffi.ime_ffi.FfiEngineOutput
import uniffi.ime_ffi.FfiInputMode
import uniffi.ime_ffi.QiyuRustEngine

private enum class Panel { NONE, CANDIDATES, EMOJI, CLIPBOARD, PHRASES }

class QiyuImeService : InputMethodService(), KeyboardListener, TopBarListener {
    private lateinit var prefs: QiyuPrefs
    private lateinit var themes: ThemeManager
    private val bridge = EditorBridge()
    private lateinit var clipboard: ClipboardStore
    private lateinit var phrases: PhraseStore

    private var root: ImeRootView? = null
    private var column: LinearLayout? = null
    private var topBar: TopBarView? = null
    private var content: FrameLayout? = null
    private var keyboard: KeyboardCanvasView? = null
    private var overlay: PreviewOverlayView? = null
    private var panelHost: FrameLayout? = null
    private var candPanel: CandidatePanelView? = null
    private var emojiPanel: EmojiPanelView? = null
    private var listPanel: ListPanelView? = null
    private var panel = Panel.NONE

    // typing state
    private var chinese = true
    private var page = PageKind.QWERTY
    private var shift = ShiftState.OFF
    private var composing = false
    private var field = FieldKind.TEXT
    private var directInput = false
    private var userIncognito = false
    private var lastCommitLen = 0
    private var autoSpacePending = false
    private var lastSpaceAt = 0L
    private var lastShiftAt = 0L
    private var candidates: List<FfiCandidate> = emptyList()
    private var preeditText = ""
    private var engineFailed = false

    // Caret tracking: an external caret move (user taps elsewhere) must drop the pre-edit, but spurious
    // selection reports from the host app must not.
    private var selStart = -1
    private var composeAnchor = Int.MIN_VALUE

    private val themeListener: (CompiledTheme) -> Unit = { t -> applyTheme(t) }

    override fun onCreate() {
        super.onCreate()
        prefs = QiyuPrefs.get(this)
        themes = ThemeManager.get(this)
        clipboard = ClipboardStore(this)
        phrases = PhraseStore(this)
        themes.addListener(themeListener)
    }

    override fun onDestroy() {
        themes.removeListener(themeListener)
        clipboard.stop()
        try { engine()?.flushHabits() } catch (_: Throwable) {}
        super.onDestroy()
    }

    override fun onEvaluateFullscreenMode(): Boolean = false

    // ------------------------------------------------------------------ engine
    private fun now() = System.currentTimeMillis() / 1000

    private fun engine(): QiyuRustEngine? = if (engineFailed) null else EngineHost.get(this)

    /** Run an engine call; on any failure drop to plain pass-through typing instead of crashing. */
    private fun call(block: (QiyuRustEngine) -> FfiEngineOutput): FfiEngineOutput? {
        val e = engine() ?: return null
        return try {
            block(e)
        } catch (t: Throwable) {
            EngineHost.invalidate()
            composing = false
            null
        }
    }

    private fun applyOutput(out: FfiEngineOutput?) {
        if (out == null) { composing = false; showIdle(); return }
        out.commitText?.let {
            bridge.commit(it)
            selStart = -1; composeAnchor = Int.MIN_VALUE
            lastCommitLen = it.length
            autoSpacePending = !chinese && it.endsWith(" ")
            if (!chinese && shift == ShiftState.ONCE) { shift = ShiftState.OFF; rebuild() }
        }
        composing = out.composing
        candidates = out.candidates
        preeditText = out.preedit
        if (panel == Panel.CANDIDATES) {
            if (candidates.isEmpty()) closePanel() else candPanel?.bind(candidates, themes.current())
        }
        if (candidates.isEmpty() && !composing) showIdle() else topBar?.showCandidates(out.preedit, candidates)
        rebuildIfComposingChanged()
        if (!composing) autoCaps()
    }

    private var lastComposingLayout = false
    private fun rebuildIfComposingChanged() {
        if (lastComposingLayout != composing && chinese && page == PageKind.QWERTY) rebuild()
        lastComposingLayout = composing
    }

    private fun showIdle() {
        candidates = emptyList(); preeditText = ""
        val bar = topBar ?: return
        // Password fields are always incognito and have no toggle; everywhere else the toolbar stays
        // visible so incognito mode can be switched off again (the icon is highlighted while it is on).
        if (field == FieldKind.PASSWORD) bar.showNotice("🔒 密码输入 · 不记录、不联想") else bar.showToolbar()
        bar.setIncognito(userIncognito)
    }

    // ------------------------------------------------------------------ view creation
    override fun onCreateInputView(): View {
        val d = resources.displayMetrics.density
        val r = ImeRootView(this)
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val bar = TopBarView(this).apply { listener = this@QiyuImeService }
        val cont = FrameLayout(this)
        val kb = KeyboardCanvasView(this).apply { listener = this@QiyuImeService }
        val host = FrameLayout(this).apply { visibility = View.GONE; isClickable = true }
        cont.addView(kb, FrameLayout.LayoutParams(-1, -1))
        cont.addView(host, FrameLayout.LayoutParams(-1, -1))
        col.addView(bar, LinearLayout.LayoutParams(-1, (46 * d).toInt()))
        col.addView(cont, LinearLayout.LayoutParams(-1, keyboardHeightPx()))
        col.addView(View(this), LinearLayout.LayoutParams(-1, (6 * d).toInt()))
        r.addView(col, FrameLayout.LayoutParams(-1, -2))
        val ov = PreviewOverlayView(this)
        r.addView(ov, FrameLayout.LayoutParams(-1, -1))

        root = r; column = col; topBar = bar; content = cont; keyboard = kb; overlay = ov; panelHost = host
        candPanel = CandidatePanelView(this).apply { onPick = { i -> closePanel(); onCandidate(i) } }
        emojiPanel = EmojiPanelView(this).apply {
            onEmoji = { e -> bridge.commit(e); pushRecentEmoji(e) }
            onBack = { closePanel() }
            onDelete = { deleteBackward() }
        }
        listPanel = ListPanelView(this).apply { onBack = { closePanel() } }
        applyPrefsToViews()
        applyTheme(themes.current())
        rebuild()
        showIdle()
        return r
    }

    private fun isLandscape() = resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE

    private fun keyboardHeightPx(): Int {
        val d = resources.displayMetrics.density
        val base = if (isLandscape()) 156f else 232f
        val rows = if (prefs.numberRow || field == FieldKind.PASSWORD) 1.17f else 1f
        return (base * prefs.heightScale * rows * d).toInt()
    }

    private fun applyPrefsToViews() {
        val kb = keyboard ?: return
        kb.hapticLevel = prefs.haptic
        kb.soundEnabled = prefs.keySound
        kb.setStyle(prefs.keyGapDp, prefs.fontScale)
        topBar?.setCandidateFont(prefs.fontScale)
        clipboard.enabled = prefs.clipboardHistory
        if (prefs.clipboardHistory) clipboard.start() else clipboard.stop()
        (content?.layoutParams as? LinearLayout.LayoutParams)?.let { it.height = keyboardHeightPx(); content?.layoutParams = it }
        // one-handed mode: squeeze the keyboard to one side
        val lp = kb.layoutParams as FrameLayout.LayoutParams
        val screenW = resources.displayMetrics.widthPixels
        when (prefs.oneHanded) {
            1 -> { lp.width = (screenW * 0.8f).toInt(); lp.gravity = android.view.Gravity.START }
            2 -> { lp.width = (screenW * 0.8f).toInt(); lp.gravity = android.view.Gravity.END }
            else -> { lp.width = ViewGroup.LayoutParams.MATCH_PARENT; lp.gravity = android.view.Gravity.NO_GRAVITY }
        }
        kb.layoutParams = lp
        setupOneHandedStrip()
    }

    private var strip: ImageView? = null
    private fun setupOneHandedStrip() {
        val cont = content ?: return
        strip?.let { cont.removeView(it) }
        strip = null
        if (prefs.oneHanded == 0) return
        val d = resources.displayMetrics.density
        val t = themes.current()
        val iv = ImageView(this).apply {
            setImageResource(R.drawable.ic_chevron_right)
            scaleType = ImageView.ScaleType.CENTER
            setColorFilter(t.keyHintText or (0xFF shl 24))
            if (prefs.oneHanded == 2) rotation = 180f
            setOnClickListener { prefs.oneHanded = 0; applyPrefsToViews(); rebuild() }
        }
        cont.addView(iv, FrameLayout.LayoutParams((resources.displayMetrics.widthPixels * 0.2f).toInt(), -1,
            if (prefs.oneHanded == 1) android.view.Gravity.END else android.view.Gravity.START))
        strip = iv
    }

    private fun applyTheme(t: CompiledTheme) {
        root?.setTheme(t); topBar?.setTheme(t); keyboard?.setTheme(t); overlay?.setTheme(t)
        topBar?.setIncognito(userIncognito)
        panelHost?.setBackgroundColor(if (t.hasBackground) (if (t.isDark) 0xE61A1A1A.toInt() else 0xE6F4F4F4.toInt()) else t.keyboardBg)
        setupOneHandedStrip()
    }

    private fun rebuild() {
        val kb = keyboard ?: return
        val req = LayoutRequest(
            page = page, chinese = chinese, shift = shift, composing = composing,
            numberRow = prefs.numberRow || field == FieldKind.PASSWORD,
            enterLabel = bridge.enterLabel(), field = field,
        )
        kb.setRows(LayoutCalculator.rows(req), shift)
    }

    // ------------------------------------------------------------------ input session
    override fun onStartInputView(info: EditorInfo, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        bridge.ic = currentInputConnection
        bridge.info = info
        selStart = info.initialSelStart
        composeAnchor = Int.MIN_VALUE
        val newField = bridge.fieldKind()
        if (restarting && newField == field) {
            // Many apps call restartInput() after every key. Keep language, page, shift and any pre-edit.
            rebuild()
            if (!composing) { showIdle(); autoCaps() }
            return
        }
        field = newField
        directInput = field != FieldKind.TEXT
        page = when (field) {
            FieldKind.NUMBER, FieldKind.PHONE -> PageKind.NUMPAD
            else -> PageKind.QWERTY
        }
        chinese = prefs.startInChinese && !directInput
        shift = ShiftState.OFF
        composing = false; lastCommitLen = 0; autoSpacePending = false
        val sensitive = field == FieldKind.PASSWORD
        if (prefs.secureFlag && sensitive) window.window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        else window.window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        engineFailed = false
        val e = engine()
        if (e != null) try {
            e.setConfig(prefs.toFfiConfig())
            e.setMode(if (chinese) FfiInputMode.CHINESE else FfiInputMode.ENGLISH)
            e.setIncognito(userIncognito || sensitive)
        } catch (_: Throwable) { EngineHost.invalidate() }
        applyPrefsToViews()
        applyTheme(themes.current())
        (column?.getChildAt(1)?.layoutParams as? LinearLayout.LayoutParams)?.let { it.height = keyboardHeightPx(); column?.getChildAt(1)?.layoutParams = it }
        closePanel()
        rebuild()
        topBar?.clearInline()
        showIdle()
        autoCaps()
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        super.onFinishInputView(finishingInput)
        try { engine()?.flushHabits() } catch (_: Throwable) { }
        if (!finishingInput) return          // restartInput / keyboard hidden: keep the pre-edit
        try { engine()?.resetComposition() } catch (_: Throwable) { }
        composing = false
        closePanel()
        bridge.ic = null
    }

    override fun onUpdateSelection(oldSelStart: Int, oldSelEnd: Int, newSelStart: Int, newSelEnd: Int, candStart: Int, candEnd: Int) {
        super.onUpdateSelection(oldSelStart, oldSelEnd, newSelStart, newSelEnd, candStart, candEnd)
        if (!composing) { selStart = newSelStart; composeAnchor = Int.MIN_VALUE; return }
        // First report after the pre-edit started defines where the caret is supposed to stay.
        if (composeAnchor == Int.MIN_VALUE) { composeAnchor = if (selStart >= 0) selStart else newSelStart; selStart = newSelStart; return }
        // The caret really moved somewhere else (the user tapped into the text): drop the pre-edit.
        if (newSelStart >= 0 && newSelStart != composeAnchor) {
            try { engine()?.resetComposition() } catch (_: Throwable) {}
            composing = false
            composeAnchor = Int.MIN_VALUE
            showIdle()
            rebuildIfComposingChanged()
        }
    }

    private fun autoCaps() {
        if (chinese || !prefs.autoCapitalize || directInput || shift == ShiftState.LOCKED) return
        val want = bridge.autoCapsWanted()
        val target = if (want) ShiftState.ONCE else ShiftState.OFF
        if (target != shift) { shift = target; rebuild() }
    }

    // ------------------------------------------------------------------ keyboard events
    override fun onKey(spec: KeySpec) {
        when (spec.action) {
            KeyAction.CHAR -> typeChar(spec.output)
            KeyAction.SEPARATOR -> applyOutput(call { it.processKey('\''.code.toUByte(), now()) })
            KeyAction.PUNCT -> typePunct(spec.output)
            KeyAction.SPACE -> typeSpace()
            KeyAction.ENTER -> typeEnter()
            KeyAction.BACKSPACE -> deleteBackward(undo = true)
            KeyAction.SHIFT -> toggleShift()
            KeyAction.MODE_LANG -> toggleLanguage()
            KeyAction.MODE_SYMBOLS -> switchPage(if (page == PageKind.SYMBOLS) PageKind.QWERTY else PageKind.SYMBOLS)
            KeyAction.MODE_SYMBOLS2 -> switchPage(PageKind.SYMBOLS2)
            KeyAction.MODE_BACK -> switchPage(PageKind.QWERTY)
            KeyAction.SPACER -> {}
        }
    }

    private fun commitPending() {
        if (!composing) return
        applyOutput(call { if (chinese) it.selectCandidate(0u, now()) else it.commitRaw() })
        composing = false
    }

    private fun typeChar(text: String) {
        if (text.length == 1 && text[0].isLetter() && text[0].code < 128 && !directInput && page == PageKind.QWERTY) {
            val out = call { it.processKey(text[0].code.toUByte(), now()) }
            // Engine unavailable: type the letter as-is instead of swallowing the key.
            if (out == null) { bridge.commit(text); lastCommitLen = 1; composing = false; showIdle() } else applyOutput(out)
            return
        }
        commitPending()
        bridge.commit(text)
        lastCommitLen = text.length
        autoSpacePending = false
        if (shift == ShiftState.ONCE && text.firstOrNull()?.isLetter() == true) { shift = ShiftState.OFF; rebuild() }
        if (candidates.isNotEmpty()) { candidates = emptyList(); showIdle() }
        autoCaps()
    }

    private fun typePunct(text: String) {
        if (!chinese && composing) {
            applyOutput(call { it.commitRaw() })
        } else commitPending()
        if (!chinese && autoSpacePending && text in setOf(".", ",", "!", "?", ";", ":", ")")) bridge.deleteBefore(1)
        bridge.commit(text)
        lastCommitLen = text.length
        autoSpacePending = false
        autoCaps()
    }

    private fun typeSpace() {
        if (composing) { applyOutput(call { it.commitSpace(now()) }); return }
        val t = System.currentTimeMillis()
        if (!chinese && prefs.doubleSpacePeriod && t - lastSpaceAt < 450) {
            val before = bridge.textBefore(2)
            if (before.length == 2 && before[1] == ' ' && before[0].isLetterOrDigit()) {
                bridge.deleteBefore(1); bridge.commit(". "); lastSpaceAt = 0; autoSpacePending = true; autoCaps(); return
            }
        }
        lastSpaceAt = t
        bridge.commit(" ")
        lastCommitLen = 1
        autoSpacePending = false
        if (candidates.isNotEmpty()) { candidates = emptyList(); showIdle() }
        autoCaps()
    }

    private fun typeEnter() {
        if (composing) { applyOutput(call { it.commitRaw() }); return }
        bridge.sendEnter()
        lastCommitLen = 0
        autoSpacePending = false
        autoCaps()
    }

    private fun deleteBackward(undo: Boolean = false) {
        if (composing) { applyOutput(call { it.backspace(now()) }); return }
        if (undo && lastCommitLen > 1) { bridge.deleteBefore(lastCommitLen); lastCommitLen = 0 } else {
            val ic = bridge.ic
            if (ic != null && ic.getSelectedText(0)?.isNotEmpty() == true) ic.commitText("", 1) else bridge.sendKey(KeyEvent.KEYCODE_DEL)
            lastCommitLen = 0
        }
        if (candidates.isNotEmpty()) { candidates = emptyList(); showIdle() }
        autoSpacePending = false
        autoCaps()
    }

    private fun toggleShift() {
        if (chinese) return
        val t = System.currentTimeMillis()
        shift = when {
            shift == ShiftState.ONCE && t - lastShiftAt < 400 -> ShiftState.LOCKED
            shift == ShiftState.OFF -> ShiftState.ONCE
            else -> ShiftState.OFF
        }
        lastShiftAt = t
        rebuild()
    }

    private fun toggleLanguage() {
        if (directInput) return
        commitPending()
        chinese = !chinese
        shift = ShiftState.OFF
        applyOutput(call { it.setMode(if (chinese) FfiInputMode.CHINESE else FfiInputMode.ENGLISH) })
        showIdle(); rebuild(); autoCaps()
    }

    private fun switchPage(p: PageKind) {
        commitPending()
        page = p
        rebuild()
    }

    override fun onLongPress(spec: KeySpec): Boolean {
        return when {
            spec.action == KeyAction.MODE_LANG -> {
                getSystemService(InputMethodManager::class.java)?.showInputMethodPicker(); true
            }
            spec.longPress != null -> {
                commitPending(); bridge.commit(spec.longPress); lastCommitLen = spec.longPress.length; autoSpacePending = false; true
            }
            else -> false
        }
    }

    override fun onBackspaceRepeat() {
        if (composing) applyOutput(call { it.backspace(now()) }) else {
            bridge.sendKey(KeyEvent.KEYCODE_DEL); lastCommitLen = 0
        }
    }

    override fun onSpaceSwipe(steps: Int) { if (!composing) bridge.moveCursor(steps) }

    override fun onPreview(key: RenderedKey?) {
        val ov = overlay ?: return
        val kb = keyboard ?: return
        if (key == null || !prefs.keyPreview || key.spec.action != KeyAction.CHAR || key.spec.label.length > 2) { ov.show(null, null); return }
        val a = IntArray(2); val b = IntArray(2)
        kb.getLocationInWindow(a); ov.getLocationInWindow(b)
        val r = RectF(key.rect)
        r.offset((a[0] - b[0]).toFloat(), (a[1] - b[1]).toFloat())
        ov.show(r, key.spec.label)
    }

    // ------------------------------------------------------------------ candidate bar
    override fun onCandidate(index: Int) {
        if (panel == Panel.CANDIDATES) closePanel()
        applyOutput(call { it.selectCandidate(index.toUInt(), now()) })
    }

    override fun onCandidatePin(index: Int, pinned: Boolean) {
        applyOutput(call { it.pinCandidate(index.toUInt(), pinned, now()) })
    }

    override fun onCandidateBlock(index: Int) {
        applyOutput(call { it.deleteCandidate(index.toUInt(), now()) })
    }

    override fun onExpandToggle() {
        if (panel == Panel.CANDIDATES) closePanel() else if (candidates.isNotEmpty()) openPanel(Panel.CANDIDATES)
    }

    override fun onTool(tool: Tool) {
        when (tool) {
            Tool.CLIPBOARD -> openPanel(Panel.CLIPBOARD)
            Tool.EMOJI -> openPanel(Panel.EMOJI)
            Tool.PHRASE -> openPanel(Panel.PHRASES)
            Tool.INCOGNITO -> {
                userIncognito = !userIncognito
                try { engine()?.setIncognito(userIncognito || field == FieldKind.PASSWORD) } catch (_: Throwable) {}
                topBar?.setIncognito(userIncognito); showIdle()
                Toast.makeText(this, if (userIncognito) "无痕输入已开启：不记录、不联想" else "无痕输入已关闭", Toast.LENGTH_SHORT).show()
            }
            Tool.SETTINGS -> startActivity(Intent(this, SettingsActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            Tool.HIDE -> requestHideSelf(0)
        }
    }

    // ------------------------------------------------------------------ panels
    private fun openPanel(p: Panel) {
        val host = panelHost ?: return
        val t = themes.current()
        host.removeAllViews()
        when (p) {
            Panel.CANDIDATES -> { candPanel?.bind(candidates, t); host.addView(candPanel, FrameLayout.LayoutParams(-1, -1)) }
            Panel.EMOJI -> { emojiPanel?.bind(t, prefs.recentEmoji); host.addView(emojiPanel, FrameLayout.LayoutParams(-1, -1)) }
            Panel.CLIPBOARD -> {
                val lp = listPanel ?: return
                lp.onPick = { s -> bridge.commit(s); closePanel() }
                lp.onAction = { clipboard.items.clear(); openPanel(Panel.CLIPBOARD) }
                lp.bind(t, "剪贴板（仅保存在内存）", if (clipboard.items.isEmpty()) null else "清空", "复制文字后会出现在这里", clipboard.items.toList())
                host.addView(lp, FrameLayout.LayoutParams(-1, -1))
            }
            Panel.PHRASES -> {
                val lp = listPanel ?: return
                lp.onPick = { s -> bridge.commit(s); closePanel() }
                lp.onAction = { startActivity(Intent(this, SettingsActivity::class.java).putExtra("page", "phrases").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                lp.bind(t, "常用语", "管理", "还没有常用语", phrases.list())
                host.addView(lp, FrameLayout.LayoutParams(-1, -1))
            }
            Panel.NONE -> return
        }
        panel = p
        host.visibility = View.VISIBLE
        topBar?.setExpanded(p == Panel.CANDIDATES)
    }

    private fun closePanel() {
        panel = Panel.NONE
        panelHost?.visibility = View.GONE
        topBar?.setExpanded(false)
    }

    private fun pushRecentEmoji(e: String) {
        val list = prefs.recentEmoji.toMutableList()
        list.remove(e); list.add(0, e)
        prefs.recentEmoji = list
    }

    // ------------------------------------------------------------------ autofill inline suggestions
    override fun onCreateInlineSuggestionsRequest(uiExtras: Bundle): InlineSuggestionsRequest? {
        if (Build.VERSION.SDK_INT < 30) return null
        return try {
            val styles = UiVersions.newStylesBuilder().addStyle(InlineSuggestionUi.newStyleBuilder().build()).build()
            val d = resources.displayMetrics.density
            val spec = InlinePresentationSpec.Builder(Size((90 * d).toInt(), (36 * d).toInt()), Size((260 * d).toInt(), (40 * d).toInt()))
                .setStyle(styles).build()
            InlineSuggestionsRequest.Builder(listOf(spec)).setMaxSuggestionCount(5).build()
        } catch (_: Throwable) { null }
    }

    override fun onInlineSuggestionsResponse(response: InlineSuggestionsResponse): Boolean {
        if (Build.VERSION.SDK_INT < 30) return false
        val bar = topBar ?: return false
        val items = response.inlineSuggestions
        bar.clearInline()
        if (items.isEmpty()) { showIdle(); return false }
        val d = resources.displayMetrics.density
        var pending = items.size
        for (s in items) {
            try {
                s.inflate(this, Size(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT), mainExecutor) { v ->
                    if (v != null) bar.inlineRow.addView(v, LinearLayout.LayoutParams(-2, (40 * d).toInt()).apply { marginEnd = (6 * d).toInt() })
                    if (--pending == 0 && !composing) bar.showInline(bar.inlineRow.childCount > 0)
                }
            } catch (_: Throwable) { pending-- }
        }
        return true
    }
}
