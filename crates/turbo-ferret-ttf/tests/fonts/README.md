# Test fonts

Fonts used by this crate's tests. Each has its licence next to it. None of them
is part of the published crate (`Cargo.toml` includes `src` only).

| File | What | Licence |
|---|---|---|
| `DejaVuSansMono.ttf`, `DejaVuSansMono-Bold.ttf` | DejaVu Sans Mono 2.37, unmodified, from `dejavu-fonts-ttf-2.37.tar.bz2` (github.com/dejavu-fonts/dejavu-fonts, release `version_2_37`), as patter ships them | `LICENSE-DejaVu.txt` (Bitstream Vera licence plus public-domain changes) |
| `SourceCodePro-Regular.otf`, `SourceCodePro-Regular.ttf` | Source Code Pro 2.042, unmodified, from github.com/adobe-fonts/source-code-pro (branch `release`, `OTF/` and `TTF/`). The same design with CFF and with TrueType outlines | `LICENSE-SourceCodePro.md` (SIL Open Font License 1.1, Reserved Font Name "Source") |
| `TFTestCJK.otf` | A CID-keyed CFF subset of Noto Sans CJK JP Regular (github.com/notofonts/noto-cjk, `Sans/OTF/Japanese/NotoSansCJKjp-Regular.otf`, SHA-256 `68a3fc98800b2a27b371f2fb79991daf3633bd89309d4ffaa6946fd587f375b5`), reduced to the characters `Ag1 .…中文字符漢字日本語你好世界、。あいうアイウ한국` with hints and subroutines kept, renamed "TF Test CJK" as the OFL asks of modified fonts. Made by `make-cjk-cff-subset.py` with fontTools 4.69 | `LICENSE-TFTestCJK.txt` (SIL Open Font License 1.1) |
| `TFTestEmojiCBDT.ttf` | A subset of Noto Color Emoji 2.048 (github.com/googlefonts/noto-emoji, tag `v2.048`, `fonts/NotoColorEmoji.ttf`, SHA-256 `3ed77810c203e1a67735dc19d395f32c23f2d7c0c3696690f4f78e15e57ab816`) reduced to U+1F600, U+2764, U+1F44D and U+1F980, renamed "TF Test Emoji CBDT". Made by `make-emoji-subsets.py` with fontTools 4.69 | `LICENSE-NotoColorEmoji.txt` (SIL Open Font License 1.1) |
| `TFTestEmojiSbix.ttf` | The same PNG images in an `sbix` table instead of `CBDT`/`CBLC` (a strike at 109 pixels per em for all four, one at 300 for the first, where the second is a `dupe` of it; origin offsets (-2, -10)), renamed "TF Test Emoji Sbix". Made by the same script | `LICENSE-NotoColorEmoji.txt` (SIL Open Font License 1.1) |
| `TFTestEmojiCOLR.ttf` | A subset of Twemoji Mozilla 0.7.0 (github.com/mozilla/twemoji-colr, release `v0.7.0`, `Twemoji.Mozilla.ttf`, SHA-256 `6d90152ee0d29e82fe2a87793af5aa4b7ad13e6538360889e141e81ed299ee8e`, `COLR` version 0) reduced to the same four characters, renamed "TF Test Emoji COLR". Emoji art from Twemoji, Copyright Twitter, Inc and other contributors, licensed under CC-BY 4.0. Made by the same script | `LICENSE-TwemojiMozilla.md` (Apache 2.0 for the font's code, CC-BY 4.0 for the art) |

Never give a modified DejaVu font a name containing "Bitstream", "Vera" or
"Arev", and never give a modified OFL font one of its Reserved Font Names.
