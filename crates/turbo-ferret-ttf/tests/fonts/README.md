# Test fonts

Fonts used by this crate's tests. Each has its licence next to it. None of them
is part of the published crate (`Cargo.toml` includes `src` only).

| File | What | Licence |
|---|---|---|
| `DejaVuSansMono.ttf`, `DejaVuSansMono-Bold.ttf` | DejaVu Sans Mono 2.37, unmodified, from `dejavu-fonts-ttf-2.37.tar.bz2` (github.com/dejavu-fonts/dejavu-fonts, release `version_2_37`), as patter ships them | `LICENSE-DejaVu.txt` (Bitstream Vera licence plus public-domain changes) |
| `SourceCodePro-Regular.otf`, `SourceCodePro-Regular.ttf` | Source Code Pro 2.042, unmodified, from github.com/adobe-fonts/source-code-pro (branch `release`, `OTF/` and `TTF/`). The same design with CFF and with TrueType outlines | `LICENSE-SourceCodePro.md` (SIL Open Font License 1.1, Reserved Font Name "Source") |
| `TFTestCJK.otf` | A CID-keyed CFF subset of Noto Sans CJK JP Regular (github.com/notofonts/noto-cjk, `Sans/OTF/Japanese/NotoSansCJKjp-Regular.otf`, SHA-256 `68a3fc98800b2a27b371f2fb79991daf3633bd89309d4ffaa6946fd587f375b5`), reduced to the characters `Ag1 .…中文字符漢字日本語你好世界、。あいうアイウ한국` with hints and subroutines kept, renamed "TF Test CJK" as the OFL asks of modified fonts. Made by `make-cjk-cff-subset.py` with fontTools 4.69 | `LICENSE-TFTestCJK.txt` (SIL Open Font License 1.1) |

Never give a modified DejaVu font a name containing "Bitstream", "Vera" or
"Arev", and never give a modified OFL font one of its Reserved Font Names.
