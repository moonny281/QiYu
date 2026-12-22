# 栖语皮肤规范（.imetheme）

皮肤包是一个 **zip**，扩展名 `.imetheme`，内含：
- `theme.json`（必需）
- 壁纸图片（可选，png / jpg / webp，由 `background_image.asset_path` 引用文件名）

限制：≤ 16 个文件、≤ 8 MB。用 `python3 tools/pack_theme.py theme.json [wallpaper.jpg] -o x.imetheme` 打包，应用内「皮肤外观 → 导入皮肤包」安装。

## theme.json
```json
{
  "id": "my_theme",            // 字母数字 _ - ，≤ 40
  "name": "我的皮肤",
  "version": 2,
  "is_dark": false,
  "dynamic_color": false,      // true 且 Android 12+ 时使用系统取色（palette 作回退）
  "palette": { ... },
  "metrics": { "key_corner_radius_dp": 8, "key_elevation_dp": 1.5, "key_border_width_dp": 0, "key_shadow_offset_y_dp": 1.5 },
  "background_image": { "asset_path": "wallpaper.jpg", "blur_radius": 6, "overlay_alpha": 0.18 }
}
```
颜色写法：`#RGB`、`#RRGGBB`、`#RRGGBBAA`（末两位为透明度，CSS 风格）。

| palette 键 | 必需 | 说明 |
|---|---|---|
| `keyboard_bg` | ✔ | 键盘底色（有壁纸时不绘制） |
| `key_bg` | ✔ | 普通键 |
| `key_text` | ✔ | 键面文字 |
| `candidate_bg` | | 候选栏底色，默认同 keyboard_bg |
| `key_pressed_bg` | | 按下色 |
| `key_hint_text` | | 角标/次要文字 |
| `action_key_bg` | | Shift / 退格 / 切换键 |
| `enter_key_bg` · `enter_key_text` | | 回车键 |
| `key_shadow` · `key_border` | | 键下阴影 / 描边（透明表示无） |
| `accent` | | 首选候选、开关等强调色，默认 enter_key_bg |
| `popup_bg` · `popup_text` | | 按键气泡 |
| `divider` | | 分隔线 |

壁纸：居中裁剪铺满整个键盘（含候选栏）；`blur_radius` 为 0–24 的模糊强度；`overlay_alpha`（0–0.8）叠一层白/黑遮罩保证文字可读。磨砂皮肤的按键用半透明色（`#FFFFFF52`）即可。
