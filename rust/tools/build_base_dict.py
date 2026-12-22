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


    # Curated everyday-chat words: the built-in dictionary has no bigram model, so common
    # short phrases are boosted to keep sentence decoding natural (e.g. 我想 over 我向).
    COMMON_PHRASES = ['我想', '我要', '我们', '你们', '他们', '她们', '咱们', '我的', '你的', '他的', '我是', '你是', '不是', '就是', '还是', '可是', '但是', '因为', '所以', '如果', '虽然', '然后', '而且', '或者', '已经', '一直', '一起', '一下', '一点', '一些', '一样', '没有', '没事', '没关系', '不要', '不用', '不行', '不好', '不错', '不知道', '知道', '我知道', '不会', '不能', '可以', '可能', '应该', '需要', '想要', '想吃', '想去', '想睡觉', '想你', '想念', '喜欢', '我喜欢', '爱你', '我爱你', '谢谢', '谢谢你', '不客气', '对不起', '没问题', '好的', '好吧', '好啊', '太好了', '真的', '真好', '开心', '高兴', '难过', '生气', '今天', '明天', '昨天', '后天', '现在', '刚才', '以后', '以前', '早上', '中午', '下午', '晚上', '晚安', '早安', '午安', '周末', '星期', '上班', '下班', '上学', '放学', '回家', '出门', '吃饭', '吃了吗', '睡觉', '起床', '洗澡', '喝水', '喝茶', '喝酒', '看书', '看电影', '看看', '听歌', '玩游戏', '打游戏', '打电话', '发消息', '发微信', '微信', '支付宝', '手机', '电脑', '网络', '网站', '软件', '输入法', '键盘', '文件', '照片', '视频', '音乐', '电影', '游戏', '工作', '学习', '作业', '考试', '老师', '同学', '朋友', '家人', '爸爸', '妈妈', '哥哥', '姐姐', '弟弟', '妹妹', '孩子', '老公', '老婆', '男朋友', '女朋友', '什么', '为什么', '怎么', '怎么样', '怎么办', '多少', '哪里', '哪儿', '几点', '什么时候', '是不是', '有没有', '好不好', '行不行', '对不对', '能不能', '可不可以', '你好', '您好', '大家好', '再见', '拜拜', '明天见', '回头见', '辛苦了', '加油', '恭喜', '祝福', '生日快乐', '新年快乐', '春节', '过年', '晚饭', '午饭', '早饭', '外卖', '火锅', '奶茶', '咖啡', '苹果', '手机号', '密码', '验证码', '地址', '电话', '时间', '地方', '问题', '事情', '东西', '办法', '感觉', '觉得', '认为', '希望', '打算', '准备', '开始', '结束', '继续', '完成', '马上', '立刻', '等一下', '等等', '稍等', '请问', '麻烦', '帮忙', '拜托', '抱歉', '非常', '特别', '比较', '有点', '一定', '肯定', '当然', '也许', '大概', '其实', '我想要', '我想去', '我想吃', '我想你', '我想睡觉', '我觉得', '我不知道', '我在', '你在', '他在', '在哪', '在吗', '在家', '在忙', '你说', '我说', '听说', '看到', '看见', '听到', '回来', '回去', '过来', '过去', '出来', '出去', '进来', '进去', '起来', '下来', '上去', '发现', '发给', '发送', '收到', '收藏', '保存', '删除', '复制', '粘贴', '搜索', '下载', '上传', '设置', '打开', '关闭', '登录', '注册', '退出', '返回', '确定', '取消', '提交', '分享', '评论', '点赞', '关注', '转发', '红包', '转账', '付款', '余额', '银行', '身份证']
    for word in COMMON_PHRASES:
        if not all(ch in char_to_py for ch in word):
            continue
        py = phrase_to_py.get(word) or "'".join(char_to_py[ch][0] for ch in word)
        entries[(word, py)] = max(entries.get((word, py), 0), 27500)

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
