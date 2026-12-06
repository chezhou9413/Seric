# Seric 外部语言包开发指南 / Localization Guide

丝线（Seric）编辑器支持完全外部化的 JSON 语言包与操作系统语言自适应匹配。全球开发者无需重新编译源码，即可制作、热重载或分享任意语言的翻译包。

## 目录结构

所有语言包均放置在 `locales/` 目录下的独立 UTF-8 `.json` 文件中，例如：

- `locales/zh-CN.json` — 简体中文（全量基准词典）
- `locales/en-US.json` — English（全量国际键名基准）
- `locales/zh-TW.json` — 繁體中文
- `locales/ja-JP.json` — 日本語
- `locales/ko-KR.json` — 한국어

## 语言包 JSON 格式

```json
{
  "code": "fr-FR",
  "name": "Français",
  "native_name": "Français (French)",
  "author": "Your Name",
  "version": "0.0.1",
  "fallback": "en-US",
  "aliases": ["fr", "fr-ca", "fr-be"],
  "strings": {
    "File": "Fichier",
    "Edit": "Édition",
    "Export Studio...": "Studio d'export..."
  }
}
```

### 字段说明

- `code`：标准 BCP-47 区域代码（如 `ja-JP`、`es-ES`、`de-DE`、`ru-RU`、`pt-BR`）。
- `name` / `native_name`：语言菜单与偏好设置中显示的语言名称。
- `fallback`：缺词回退链目标代码（如 `en-US` 或 `zh-CN`）。未翻译词条会自动按回退链平滑显示，绝不会出现乱码或空白键名。
- `aliases`：可选别名数组，用于自动适配相近区域（例如 `fr-CA` 自动命中 `fr-FR`）。
- `strings` 收录控件和教程译文。官方教程以课程原文为键；译文里的 `{ToolMove}`、`{PlayPause}` 等动作名会显示为当前快捷键。随包提供的五份词典也内嵌在编辑器里，同语言的外部文件可以只覆盖要修改的词条。

## 系统语言自适应（`auto`）匹配规则

当设置为 **自动跟随系统（`auto`）** 时，编辑器自动读取操作系统区域语言并按以下顺序匹配：

1. 精确匹配语言包 `code`（大小写与 `_`/`-` 无关）
2. 匹配语言包 `aliases`
3. 匹配相同主语言前缀（如 `ja` → `ja-JP`，`zh-SG` → `zh-CN`，`en-GB` → `en-US`）
4. 兜底回退到 `en-US`

## 快速制作新语言包

1. 打开 **设置 → 偏好设置 → 常规与语言**。
2. 在「制作 / 导出语言包模板」中输入目标代码（如 `es-ES`）与显示名，点击 **导出语言包模板**。
3. 编辑器会在 `locales/` 中自动生成含全量词条的 UTF-8 JSON 文件。
4. 编辑翻译内容后，点击 **重新扫描语言包** 即可零重启实时预览。
