#!/usr/bin/env python3
"""Generate Qiyu brand assets: launcher icon (adaptive + monochrome), toolbar vector icons,
built-in theme JSON files and wallpapers.   Usage: python3 tools/gen_brand_assets.py"""
import json, math, os, random, subprocess, shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RES = ROOT / "android/app/src/main/res"
ASSETS = ROOT / "android/app/src/main/assets"
BRAND = ROOT / "branding"
for d in (RES / "drawable", RES / "mipmap-anydpi-v26", ASSETS / "themes", ASSETS / "backgrounds", BRAND):
    d.mkdir(parents=True, exist_ok=True)

ORANGE, INK, CREAM, SHADOW, INSET = "#D95D39", "#2B2926", "#F4F1EA", "#8F3A1F", "#E8E2D6"

def rrect(x, y, w, h, r):
    return (f"M{x+r},{y} H{x+w-r} A{r},{r} 0 0 1 {x+w},{y+r} V{y+h-r} A{r},{r} 0 0 1 {x+w-r},{y+h} "
            f"H{x+r} A{r},{r} 0 0 1 {x},{y+h-r} V{y+r} A{r},{r} 0 0 1 {x+r},{y} Z")

def circle(cx, cy, r):
    return f"M{cx-r},{cy} A{r},{r} 0 1 1 {cx+r},{cy} A{r},{r} 0 1 1 {cx-r},{cy} Z"

BIRD = ("M34 36 L47 41 C48 34 55 29 62 30 C66 25 75 26 76 33 L83 35.5 L76 38.5 C76 43 73 47 68 48.5 "
        "C65 52 56 53 50 51 C46 49.5 44 46.5 44 44 L35 46 L38 41 Z")
WING = "M52 38 C57 36 62 38 63 43"
LEGS = "M56 51 L56 54 M62 50.5 L62 54"
ARC1 = "M86 29.5 C88.2 31 88.2 34.5 86 36"
ARC2 = "M89.5 27 C93 29.5 93 36 89.5 38.5"
GROUP = 'android:translateX="-10" android:translateY="-4" android:scaleX="1.12" android:scaleY="1.12"'

def path(d, fill=None, stroke=None, sw=None, extra=""):
    s = f'<path android:pathData="{d}"'
    if fill: s += f' android:fillColor="{fill}"'
    if stroke: s += f' android:strokeColor="{stroke}" android:strokeWidth="{sw}" android:strokeLineCap="round"'
    return s + f' {extra}/>'

def vector(w, h, vw, vh, body, tint=None):
    t = f' android:tint="{tint}"' if tint else ""
    return (f'<?xml version="1.0" encoding="utf-8"?>\n<vector xmlns:android="http://schemas.android.com/apk/res/android" '
            f'xmlns:aapt="http://schemas.android.com/aapt"\n    android:width="{w}dp" android:height="{h}dp" '
            f'android:viewportWidth="{vw}" android:viewportHeight="{vh}"{t}>\n{body}\n</vector>\n')

# ------------------------------------------------------------------ launcher icon
fg = "\n".join([
    "    " + path(rrect(26, 60, 52, 26, 9), fill=SHADOW),
    "    " + path(rrect(26, 55, 52, 26, 9), fill=CREAM),
    "    " + path(rrect(32, 59.5, 40, 14, 5.5), fill=INSET),
    "    " + path(rrect(50.5, 62, 3, 9, 1.5), fill=ORANGE),
    f"    <group {GROUP}>",
    "        " + path(BIRD, fill=INK),
    "        " + path(WING, stroke=ORANGE, sw=1.7),
    "        " + path(circle(69.5, 32.5, 1.9), fill=CREAM),
    "        " + path(LEGS, stroke=INK, sw=1.6),
    "        " + path(ARC1, stroke=CREAM, sw=1.6),
    "        " + path(ARC2, stroke=CREAM, sw=1.6),
    "    </group>"])
(RES / "drawable/ic_launcher_foreground.xml").write_text(vector(108, 108, 108, 108, fg))
(RES / "drawable/ic_launcher_background.xml").write_text(vector(108, 108, 108, 108,
    '    <path android:pathData="M0,0 H108 V108 H0 Z">\n        <aapt:attr name="android:fillColor">\n'
    '            <gradient android:type="linear" android:startX="20" android:startY="0" android:endX="88" android:endY="108"\n'
    '                android:startColor="#E9714A" android:endColor="#C9482A"/>\n        </aapt:attr>\n    </path>'))
mono = "\n".join([
    "    " + path(rrect(26, 55, 52, 31, 9), fill="#FF000000"),
    f"    <group {GROUP}>",
    "        " + path(BIRD, fill="#FF000000"),
    "        " + path(ARC1, stroke="#FF000000", sw=1.6),
    "        " + path(ARC2, stroke="#FF000000", sw=1.6),
    "        " + path(LEGS, stroke="#FF000000", sw=1.6),
    "    </group>"])
(RES / "drawable/ic_launcher_monochrome.xml").write_text(vector(108, 108, 108, 108, mono))
adaptive = ('<?xml version="1.0" encoding="utf-8"?>\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
            '    <background android:drawable="@drawable/ic_launcher_background"/>\n'
            '    <foreground android:drawable="@drawable/ic_launcher_foreground"/>\n'
            '    <monochrome android:drawable="@drawable/ic_launcher_monochrome"/>\n</adaptive-icon>\n')
(RES / "mipmap-anydpi-v26/ic_launcher.xml").write_text(adaptive)
(RES / "mipmap-anydpi-v26/ic_launcher_round.xml").write_text(adaptive)

# SVG masters + PNG previews
svg_inner = f'''<rect x="26" y="60" width="52" height="26" rx="9" fill="{SHADOW}"/>
<rect x="26" y="55" width="52" height="26" rx="9" fill="{CREAM}"/>
<rect x="32" y="59.5" width="40" height="14" rx="5.5" fill="{INSET}"/>
<rect x="50.5" y="62" width="3" height="9" rx="1.5" fill="{ORANGE}"/>
<g transform="translate(-10,-4) scale(1.12)">
<path d="{BIRD}" fill="{INK}"/><path d="{WING}" fill="none" stroke="{ORANGE}" stroke-width="1.7" stroke-linecap="round"/>
<circle cx="69.5" cy="32.5" r="1.9" fill="{CREAM}"/><path d="{LEGS}" stroke="{INK}" stroke-width="1.6" stroke-linecap="round"/>
<path d="{ARC1}" fill="none" stroke="{CREAM}" stroke-width="1.6" stroke-linecap="round"/>
<path d="{ARC2}" fill="none" stroke="{CREAM}" stroke-width="1.6" stroke-linecap="round"/></g>'''
icon_svg = f'''<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 108 108">
<defs><linearGradient id="g" x1="0.18" y1="0" x2="0.81" y2="1"><stop offset="0" stop-color="#E9714A"/><stop offset="1" stop-color="#C9482A"/></linearGradient>
<clipPath id="c"><rect width="108" height="108" rx="26"/></clipPath></defs>
<g clip-path="url(#c)"><rect width="108" height="108" fill="url(#g)"/>{svg_inner}</g></svg>'''
(BRAND / "qiyu-icon.svg").write_text(icon_svg)
if shutil.which("rsvg-convert"):
    for size in (512, 1024):
        subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), str(BRAND / "qiyu-icon.svg"),
                        "-o", str(BRAND / f"qiyu-icon-{size}.png")], check=True)

# ------------------------------------------------------------------ toolbar / settings icons (24dp, stroke style)
def icon(body_paths):
    body = "\n".join("    " + path(d, stroke="#FF000000", sw=2, extra='android:fillColor="#00000000" android:strokeLineJoin="round"')
                     for d in body_paths)
    return vector(24, 24, 24, 24, body)

ICONS = {
    "ic_clipboard": [rrect(5, 4.5, 14, 16, 2.5), rrect(9, 2.5, 6, 4, 1.5), "M8.5 11 H15.5", "M8.5 15 H13"],
    "ic_emoji": [circle(12, 12, 9), "M9 10 H9.01", "M15 10 H15.01", "M8 14.5 C9 16.3 10.5 17.2 12 17.2 S15 16.3 16 14.5"],
    "ic_phrase": ["M5 5 H19 A2 2 0 0 1 21 7 V15 A2 2 0 0 1 19 17 H12 L7.5 20.5 V17 H5 A2 2 0 0 1 3 15 V7 A2 2 0 0 1 5 5 Z", "M8 10 H16", "M8 13 H13"],
    "ic_incognito": ["M2.5 12 C4.5 7.8 8 5.5 12 5.5 S19.5 7.8 21.5 12 C19.5 16.2 16 18.5 12 18.5 S4.5 16.2 2.5 12 Z", circle(12, 12, 3), "M4 4 L20 20"],
    "ic_sliders": ["M4 7 H12", "M16 7 H20", circle(14, 7, 2), "M4 17 H8", "M12 17 H20", circle(10, 17, 2)],
    "ic_chevron_down": ["M6 9 L12 15 L18 9"],
    "ic_chevron_up": ["M6 15 L12 9 L18 15"],
    "ic_chevron_right": ["M9 6 L15 12 L9 18"],
    "ic_back": ["M15 5 L8 12 L15 19"],
    "ic_close": ["M6 6 L18 18", "M18 6 L6 18"],
    "ic_keyboard": [rrect(2.5, 6, 19, 12, 2.5), "M6.5 10 H6.51", "M10 10 H10.01", "M14 10 H14.01", "M17.5 10 H17.51", "M7.5 14 H16.5"],
    "ic_palette": ["M12 3 A9 9 0 1 0 12 21 C13.2 21 14 20.2 14 19.2 C14 18.7 13.8 18.3 13.5 17.9 C13.2 17.5 13 17.1 13 16.6 C13 15.6 13.8 14.8 14.8 14.8 H17 A4 4 0 0 0 21 10.8 C21 6.6 17 3 12 3 Z",
                   "M7.5 11.5 H7.51", "M10 7.5 H10.01", "M14.5 7.5 H14.51"],
    "ic_book": ["M5 4.5 A2.5 2.5 0 0 1 7.5 2 H19 V18 H7.5 A2.5 2.5 0 0 0 5 20.5 Z", "M5 20.5 A2.5 2.5 0 0 0 7.5 23 H19 V18", "M9 7 H15"],
    "ic_shield": ["M12 3 L19.5 6 V11.5 C19.5 16.2 16.3 19.7 12 21 C7.7 19.7 4.5 16.2 4.5 11.5 V6 Z", "M9 12 L11.2 14.2 L15.5 10"],
    "ic_info": [circle(12, 12, 9), "M12 11 V16", "M12 8 H12.01"],
    "ic_input": ["M4 7 H20", "M4 12 H14", "M4 17 H17"],
}
for name, parts in ICONS.items():
    (RES / f"drawable/{name}.xml").write_text(icon(parts))

# ------------------------------------------------------------------ themes
def theme(id, name, dark, p, metrics, bg=None, dynamic=False):
    base = dict(keyboard_bg=p[0], candidate_bg=p[1], key_bg=p[2], key_pressed_bg=p[3], key_text=p[4],
                key_hint_text=p[5], action_key_bg=p[6], enter_key_bg=p[7], enter_key_text=p[8],
                key_shadow=p[9], key_border=p[10], accent=p[11], popup_bg=p[12], popup_text=p[13], divider=p[14])
    d = {"id": id, "name": name, "version": 2, "is_dark": dark, "dynamic_color": dynamic, "palette": base,
         "metrics": dict(key_corner_radius_dp=metrics[0], key_elevation_dp=metrics[1], key_border_width_dp=metrics[2],
                         key_shadow_offset_y_dp=metrics[3]),
         "background_image": bg or {"asset_path": None, "blur_radius": 0, "overlay_alpha": 0.0}}
    (ASSETS / "themes" / f"{id}.json").write_text(json.dumps(d, ensure_ascii=False, indent=2) + "\n")

N = "#00000000"
theme("retro_mechanical", "栖语·朱砂", False,
      ["#D8D3C8", "#CFC9BC", "#F4F1EA", "#E2DDD2", "#2B2926", "#7A756B", "#C7BFB0", "#D95D39", "#FFFFFF", "#A8A193", "#E8E4DC", "#D95D39", "#2B2926", "#F4F1EA", "#B8B1A3"], (6, 2.5, 1, 2))
theme("celadon", "栖语·青瓷", False,
      ["#DDE5DF", "#D2DCD5", "#F6F9F6", "#CBD8CF", "#1F2A24", "#6E7F75", "#C3D2C8", "#5E8C7B", "#FFFFFF", "#A9B8AE", N, "#5E8C7B", "#1F2A24", "#F6F9F6", "#B9C8BE"], (9, 1.5, 0, 1.5))
theme("sakura", "栖语·樱", False,
      ["#F6E4E8", "#F0D8DE", "#FFFFFF", "#F1CCD6", "#3A2429", "#9A7B83", "#EBC9D2", "#D9667F", "#FFFFFF", "#D9B6BF", N, "#D9667F", "#3A2429", "#FFFFFF", "#E5C5CD"], (12, 1.5, 0, 1.5))
theme("ocean", "栖语·海盐", False,
      ["#DCE8F2", "#D0E0EE", "#FFFFFF", "#C4D8EA", "#14222F", "#6B8196", "#BBD0E4", "#2F7FC1", "#FFFFFF", "#AEC3D6", N, "#2F7FC1", "#14222F", "#FFFFFF", "#B7CADB"], (10, 1.5, 0, 1.5))
theme("minimal_light", "极简纯白", False,
      ["#EEEFF1", "#E6E7EA", "#FFFFFF", "#DDDFE3", "#1F2124", "#8A8E96", "#D9DBE0", "#D95D39", "#FFFFFF", "#C9CBD1", N, "#D95D39", "#1F2124", "#FFFFFF", "#D3D5DA"], (8, 1, 0, 1))
theme("material_you", "动态取色", False,
      ["#E9E7F0", "#DFDDE8", "#FFFFFF", "#D5D3E0", "#1B1B21", "#5F5E6A", "#D2D0E0", "#5A5FA8", "#FFFFFF", N, N, "#5A5FA8", "#1B1B21", "#FFFFFF", "#CFCDD9"], (10, 0, 0, 0), dynamic=True)
theme("oled_dark", "暗夜 OLED", True,
      ["#000000", "#0B0B0C", "#1C1C1E", "#2C2C2F", "#ECECEE", "#8E8E93", "#2A2A2D", "#D95D39", "#FFFFFF", N, N, "#E9714A", "#ECECEE", "#1C1C1E", "#2A2A2D"], (8, 0, 0, 0))
theme("amber_night", "栖语·琥珀夜", True,
      ["#1E1A16", "#26211C", "#332C25", "#453B31", "#F3E9DA", "#A89A86", "#2A241E", "#E8A33D", "#1E1A16", "#0E0C0A", N, "#E8A33D", "#F3E9DA", "#332C25", "#3A3229"], (8, 2, 0, 2))
theme("ink_bamboo", "栖语·墨竹", True,
      ["#0F1A16", "#15231D", "#1F332B", "#2C463B", "#E3F0E8", "#86A596", "#182A23", "#4FB68B", "#0B1511", "#070D0A", N, "#4FB68B", "#E3F0E8", "#1F332B", "#25392F"], (10, 1.5, 0, 1.5))
theme("frosted_glass", "磨砂·极光", True,
      ["#FFFFFF1A", "#FFFFFF26", "#FFFFFF52", "#FFFFFF85", "#FFFFFF", "#FFFFFFB8", "#FFFFFF3A", "#D95D39F0", "#FFFFFF", "#00000030", "#FFFFFF47", "#FFFFFF", "#1B2335E6", "#FFFFFF", "#FFFFFF33"],
      (11, 0, 0.5, 1), {"asset_path": "backgrounds/aurora.jpg", "blur_radius": 6, "overlay_alpha": 0.18})
theme("frosted_sunset", "磨砂·落日", True,
      ["#FFFFFF16", "#FFFFFF22", "#FFFFFF4A", "#FFFFFF80", "#FFFFFF", "#FFFFFFB8", "#FFFFFF36", "#FF7A45F0", "#FFFFFF", "#00000030", "#FFFFFF47", "#FFD7B8", "#3A1F2CE6", "#FFFFFF", "#FFFFFF33"],
      (11, 0, 0.5, 1), {"asset_path": "backgrounds/sunset.jpg", "blur_radius": 6, "overlay_alpha": 0.16})
theme("high_contrast_ink", "高对比护眼", False,
      ["#FFFFFF", "#FFFFFF", "#FFFFFF", "#000000", "#000000", "#000000", "#E6E6E6", "#000000", "#FFFFFF", N, "#000000", "#000000", "#000000", "#FFFFFF", "#000000"], (4, 0, 2, 0))

# ------------------------------------------------------------------ wallpapers (own work, CC0)
try:
    from PIL import Image, ImageDraw, ImageFilter
    def wallpaper(path, stops, blobs, seed):
        random.seed(seed)
        W, H = 720, 420
        img = Image.new("RGB", (W, H))
        px = img.load()
        for y in range(H):
            t = y / (H - 1)
            for x in range(W):
                u = (t * 0.8 + x / (W - 1) * 0.2)
                seg = min(int(u * (len(stops) - 1)), len(stops) - 2)
                lt = u * (len(stops) - 1) - seg
                a, b = stops[seg], stops[seg + 1]
                px[x, y] = tuple(int(a[i] + (b[i] - a[i]) * lt) for i in range(3))
        layer = Image.new("RGB", (W, H), (0, 0, 0))
        dr = ImageDraw.Draw(layer)
        for (cx, cy, r, col) in blobs:
            dr.ellipse([cx - r, cy - r, cx + r, cy + r], fill=col)
        layer = layer.filter(ImageFilter.GaussianBlur(70))
        img = Image.blend(img, Image.composite(layer, img, layer.convert("L").point(lambda v: min(255, v * 2))), 0.75)
        img.save(path, "JPEG", quality=80, optimize=True)
    wallpaper(ASSETS / "backgrounds/aurora.jpg", [(12, 22, 48), (20, 70, 96), (28, 120, 112), (16, 40, 70)],
              [(140, 120, 90, (60, 220, 160)), (420, 260, 130, (90, 120, 255)), (640, 90, 100, (150, 90, 230))], 7)
    wallpaper(ASSETS / "backgrounds/sunset.jpg", [(40, 24, 64), (150, 54, 90), (240, 120, 80), (250, 190, 110)],
              [(560, 330, 120, (255, 190, 90)), (160, 100, 110, (190, 70, 140)), (360, 220, 90, (255, 120, 100))], 11)
except ImportError:
    print("Pillow missing: wallpapers skipped")
print("assets generated")
