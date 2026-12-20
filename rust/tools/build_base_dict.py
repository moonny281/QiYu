#!/usr/bin/env python3
"""Build an MIT-licensed Simplified Chinese Pinyin dictionary TSV for Qiyu IME.

Sources (all MIT licensed, compatible with Apache-2.0 APK):
- mozillazg/pinyin-data (kMandarin_8105.txt)
- mozillazg/phrase-pinyin-data (pinyin.txt)
- fxsjy/jieba (jieba/dict.txt)
"""

import math
import re
import sys
import unicodedata
import urllib.request
from pathlib import Path

URL_CHAR_PY = "https://raw.githubusercontent.com/mozillazg/pinyin-data/master/kMandarin_8105.txt"
URL_PHRASE_PY = "https://raw.githubusercontent.com/mozillazg/phrase-pinyin-data/master/pinyin.txt"
URL_JIEBA_FREQ = "https://raw.githubusercontent.com/fxsjy/jieba/master/jieba/dict.txt"

TONE_MAP = str.maketrans({
    "ā": "a", "á": "a", "ǎ": "a", "à": "a",
    "ē": "e", "é": "e", "ě": "e", "è": "e",
    "ī": "i", "í": "i", "ǐ": "i", "ì": "i",
    "ō": "o", "ó": "o", "ǒ": "o", "ò": "o",
    "ū": "u", "ú": "u", "ǔ": "u", "ù": "u",
    "ǖ": "v", "ǘ": "v", "ǚ": "v", "ǜ": "v", "ü": "v",
    "ń": "n", "ň": "n", "ǹ": "n", "ḿ": "m",
})


def normalize_syllable(raw: str) -> str:
    s = unicodedata.normalize("NFC", raw.strip().lower()).translate(TONE_MAP)
    # Keep v only for lv/lve/nv/nve; normalize j/q/x/y + v -> u
    if s.startswith(("jv", "qv", "xv", "yv")):
        s = s[0] + "u" + s[2:]
    s = re.sub(r"[^a-z]", "", s)
    return s


def fetch_text(url: str) -> str:
    req = urllib.request.Request(url, headers={"User-Agent": "QiyuIME-DictBuilder/1.0"})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return resp.read().decode("utf-8")


def main() -> None:
    out_path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("rust/data/base_dict.tsv")
    out_path.parent.mkdir(parents=True, exist_ok=True)

    print("Downloading MIT-licensed Chinese pinyin & frequency datasets...")
    char_txt = fetch_text(URL_CHAR_PY)
    phrase_txt = fetch_text(URL_PHRASE_PY)
    jieba_txt = fetch_text(URL_JIEBA_FREQ)

    # 1. Parse single-character pinyin (8,105 standard simplified chars)
    char_to_py: dict[str, list[str]] = {}
    for line in char_txt.splitlines():
        line = line.split("#", 1)[0].strip()
        if not line or ":" not in line:
            continue
        code_str, py_str = line.split(":", 1)
        code_str = code_str.strip()
        if not code_str.startswith("U+"):
            continue
        ch = chr(int(code_str[2:], 16))
        pys = [normalize_syllable(p) for p in py_str.split(",") if normalize_syllable(p)]
        if pys:
            char_to_py[ch] = pys

    # 2. Parse phrase-specific accurate pinyin overrides
    phrase_to_py: dict[str, str] = {}
    for line in phrase_txt.splitlines():
        line = line.split("#", 1)[0].strip()
        if not line or ":" not in line:
            continue
        word, py_str = line.split(":", 1)
        word = word.strip()
        syls = [normalize_syllable(p) for p in py_str.strip().split() if normalize_syllable(p)]
        if word and len(syls) == len(word):
            phrase_to_py.setdefault(word, "'".join(syls))

    # 3. Parse jieba frequency table
    freq_map: dict[str, int] = {}
    for line in jieba_txt.splitlines():
        parts = line.strip().split()
        if len(parts) >= 2:
            w_str = parts[0]
            try:
                f = int(parts[1])
            except ValueError:
                continue
            freq_map[w_str] = max(freq_map.get(w_str, 0), f)

    def scale_weight(freq: int, is_single: bool) -> int:
        # Map corpus frequency smoothly into i16 [50, 30000]
        base = int(math.log1p(max(freq, 1)) * 1800)
        if is_single:
            return max(80, min(28000, base + 400))
        return max(50, min(30000, base + 900))

    entries: dict[tuple[str, str], int] = {}

    # Add all 8,105 single characters
    for ch, pys in char_to_py.items():
        f = freq_map.get(ch, 5)
        for idx, py in enumerate(pys):
            w_val = scale_weight(f if idx == 0 else max(1, f // 10), is_single=True)
            entries[(ch, py)] = max(entries.get((ch, py), 0), w_val)

    # Add high-frequency multi-character words (2..6 chars)
    multi_candidates: list[tuple[int, str]] = []
    for word, f in freq_map.items():
        if 2 <= len(word) <= 6 and all(ch in char_to_py for ch in word):
            multi_candidates.append((f, word))

    multi_candidates.sort(reverse=True)
    for f, word in multi_candidates[:85000]:
        py = phrase_to_py.get(word)
        if not py:
            py = "'".join(char_to_py[ch][0] for ch in word)
        entries[(word, py)] = max(entries.get((word, py), 0), scale_weight(f, is_single=False))

    # Ensure brand & common starter phrases are present with high weight
    for word, py, wt in [
        ("栖语", "qi'yu", 29500),
        ("栖语输入法", "qi'yu'shu'ru'fa", 29500),
        ("你好", "ni'hao", 29000),
        ("输入法", "shu'ru'fa", 28500),
    ]:
        entries[(word, py)] = max(entries.get((word, py), 0), wt)

    with out_path.open("w", encoding="utf-8") as fh:
        for (word, py), wt in entries.items():
            fh.write(f"{word}\t{py}\t{wt}\n")

    print(f"Generated {len(entries)} entries -> {out_path}")


if __name__ == "__main__":
    main()
