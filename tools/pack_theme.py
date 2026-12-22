#!/usr/bin/env python3
"""Pack a Qiyu skin:  python3 tools/pack_theme.py my_theme/theme.json [wallpaper.jpg] -o my_theme.imetheme

The wallpaper (optional) is referenced from theme.json as  "background_image": {"asset_path": "wallpaper.jpg", ...}.
"""
import argparse, json, re, sys, zipfile
from pathlib import Path

REQUIRED = ["keyboard_bg", "key_bg", "key_text"]

def color_ok(v: str) -> bool:
    return bool(re.fullmatch(r"#([0-9A-Fa-f]{3}|[0-9A-Fa-f]{6}|[0-9A-Fa-f]{8})", v))

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("theme_json")
    ap.add_argument("assets", nargs="*", help="wallpaper image(s) referenced by theme.json")
    ap.add_argument("-o", "--out")
    a = ap.parse_args()
    src = Path(a.theme_json)
    data = json.loads(src.read_text(encoding="utf8"))
    for k in ("id", "palette"):
        if k not in data: sys.exit(f"theme.json: missing '{k}'")
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,40}", data["id"]): sys.exit("id may only contain letters, digits, _ and -")
    for k in REQUIRED:
        if k not in data["palette"]: sys.exit(f"palette: missing '{k}'")
    for k, v in data["palette"].items():
        if not color_ok(v): sys.exit(f"palette.{k}: '{v}' is not #RGB / #RRGGBB / #RRGGBBAA")
    bg = (data.get("background_image") or {}).get("asset_path")
    names = {Path(p).name for p in a.assets}
    if bg and Path(bg).name not in names: sys.exit(f"theme.json references '{bg}' – pass the image file as an extra argument")
    out = Path(a.out or f"{data['id']}.imetheme")
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("theme.json", json.dumps(data, ensure_ascii=False, indent=2))
        for p in a.assets:
            z.write(p, Path(p).name)
    size = out.stat().st_size
    if size > 8 * 1024 * 1024: sys.exit("pack is larger than 8 MB (importer limit)")
    print(f"wrote {out} ({size/1024:.1f} KB)")

if __name__ == "__main__":
    main()
