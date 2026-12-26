# Changelog

## 0.4.0
- TinyIME: on-device INT8 GRU + 820k-phrase dictionary, L1 memory / L2 rerank / L3 LoRA personalisation (full pinyin without fuzzy rules; other modes keep the previous engine)
- Pinyin is shown above the candidate row instead of beside it
- Tapping an open toolbar shortcut again returns to the keyboard
- Chinese layout: Shift replaced by the word-separator key
- CI output is named QiYu_<version>.apk

## 0.3.2
- Fix: pinyin could not be typed in full (only the latest letter was ever shown). Three causes, all fixed:
  the engine was rebuilt on every key when the habit store was unavailable; the pre-edit was dropped on every
  `restartInput()` and on spurious selection reports from host apps; and letters were swallowed when the engine failed to start.
- Fix: incognito mode could not be switched off again. The toolbar now stays visible (icon highlighted) and the toggle shows a toast.

## 0.3.1
- Fix: the keyboard stretched over the whole screen. The key-preview overlay claimed the full available height inside the wrap_content IME window.
- Fix: crash while adjusting keyboard settings (wrong LayoutParams type on the live preview).

## 0.3.0
**Engine**
- New word-lattice + beam-Viterbi decoder (replaces greedy segmentation); calibrated against the real dictionary (15/15 reference sentences)
- Full syllable table (fixes missing `chuan`, `chuai`, `ei`, …), apostrophe separators, partial-syllable completion
- Fuzzy pinyin wired into decoding; Xiaohe / Ziranma double pinyin
- User words now appear as candidates (previously they only re-ranked dictionary words); phrase learning from multi-step selection
- Habit bigrams are persisted *and loaded* (they were never hydrated before); block/pin; capped growth
- English: case-preserving, SCOWL lexicon, spelling correction
- Encrypted backup/restore, dictionary management, user-word management APIs; auto flush; panic containment in the actor

**Keyboard**
- Rewritten input view: multi-touch, key preview, long-press, number row, one-handed mode, themed icons
- Toolbar, expanded candidate grid, emoji, clipboard history, quick phrases, inline autofill suggestions
- Field-aware layouts (numeric / phone / email / URL / password), IME-action enter key, auto-caps, double-space period
- Theme changes apply to the running keyboard immediately (previously needed a restart)
- Settings screen rebuilt (plain Views; Compose and kotlinx.serialization removed → smaller APK)

**Design**
- New launcher icon (adaptive + themed/monochrome), 12 themes, 2 built-in wallpapers, `.imetheme` packs

## 0.2.0
- Initial Rust core + Kotlin shell.
