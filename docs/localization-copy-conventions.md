# Localization Copy Writing Conventions

> **Document type: normative convention.** This document governs only how UI copy in
> `crates/bongocat-i18n/locales/*.json` is written. The target architecture still follows
> `docs/technical-design.md` and `docs/adr/`; catalog structure, key naming and
> placeholder rules are in `docs/adr/0012-json-localization.md`.

Scope: every language resource under `crates/bongocat-i18n/locales/`. **All new copy
must follow it**, regardless of language.

## 1. Ellipsis: always three dots

**Rule: write an ellipsis as a single `…` (U+2026), one character, visually three dots.**

| Spelling              | Dots | Allowed                  |
| --------------------- | ---- | ------------------------ |
| `…` (U+2026 ×1)       | 3    | ✅ the only allowed form |
| `……` (U+2026 ×2)      | 6    | ❌ Chinese typography habit, not used |
| `...` (ASCII dot ×3)  | 3    | ❌ Latin spelling, not used |

Reasons:

- **The same key in one catalog is shared by every language**, so the spelling must be
  language-independent. `……` is valid only in Chinese typography and `...` only in Latin
  typography; either one makes the other language look wrong.
- `…` is a single character occupying one code point; both Chinese and English fonts
  render it correctly and its width is stable. `……` is two characters and can be split
  into two separate glyphs in a non-Chinese font.
- Nothing in the copy needs to distinguish "three dots" from "six dots"; the length
  difference is purely typographic habit.

Example (`crates/bongocat-i18n/locales/vi-VN.json`):

```json
{
  "models": {
    "import": {
      "step": {
        "choosing": "Đang mở hộp chọn tệp…",
        "importing": "Đang nhập mô hình…",
        "capturing": "Đang chụp ảnh bìa…"
      }
    }
  }
}
```

The English side is also a single `…`, never `...`:

```json
{
  "models": {
    "import": {
      "step": {
        "choosing": "Opening the file picker…",
        "importing": "Importing model…",
        "capturing": "Capturing cover…"
      }
    }
  }
}
```

### 1.1 How it is enforced

`tools/validate-locales.py` walks every value in every locale: when it finds **two or more
consecutive `…`** or **two or more consecutive ASCII `.`**, validation fails and reports
the key and the actual spelling, for example:

```text
error: vi-VN: models.import.step.importing spells an ellipsis as '......'; use a single '…' (U+2026) in every locale
```

So this rule **does not depend on reviewer memory**: a wrong spelling turns the gate red.
After adding or editing copy, run `python3 tools/validate-locales.py` locally once.

### 1.2 Exceptions

- Documentation, source comments, `CHANGELOG` and memory records are natural language and
  are not bound by this convention. But when **quoting UI copy, copy it verbatim from the
  catalog**, otherwise the documentation and the interface disagree.
- `..` and `...` in code (Rust syntax, paths, range expressions) are not copy.
