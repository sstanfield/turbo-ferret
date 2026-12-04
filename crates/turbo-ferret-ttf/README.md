# turbo-ferret-ttf

TrueType and OpenType fonts for [Turbo Ferret](../../README.md), a Rust port of Turbo Badger by
Emil Segerås (<https://github.com/fruxo/turbobadger>). It is not the original
software, and it is not endorsed by its author.

A small parser and an anti-aliased rasterizer, written for this crate: `no_std`,
no `unsafe`, and no dependencies beyond `turbo-ferret`.

```rust
ui.fonts_mut().add_backend(Box::new(turbo_ferret_ttf::TtfBackend::new()));
ui.add_font("DejaVu", "DejaVuSans.ttf");
ui.create_font_face(FontDesc::new(tbid!("DejaVu"), 14));
```

Supported: TrueType outlines (`glyf`, simple and composite glyphs), PostScript
outlines (`.otf` with a `CFF ` table, CID-keyed fonts included), color glyphs
(`sbix` and `CBDT` PNG bitmaps, `COLR` version 0 layers), the `OS/2`, `post`
and `name` tables (weight, style, family names), Unicode
character maps of formats 4 and 12, any font of a `.ttc` collection
(`Font::parse_index`; the backend opens the first of a file it loads, and any
face the application gives it with `TtfBackend::add_font`). A font's bytes can be
shared (`Font::parse_shared`): every face of a collection over one buffer, or a
mapping of the file made by the application (the crate has no `unsafe`).
Sharing takes `alloc::sync::Arc`: targets without atomic pointers (thumbv6m)
cannot build this crate.

Not supported: `CFF2` outlines, `COLR` version 1, hinting, kerning, shaping,
variable-font axes. Turbo Badger's TrueType backends did not kern or
shape either.

An app that should not carry a rasterizer can turn its fonts into bitmaps ahead of
time with `turbo-ferret-fontgen` and ship those.

The tests compare the output with `fontdue` and `ttf-parser` (dev-dependencies
only) and with 16x supersampling, and check that damaged files never panic
(`fuzz/` has a cargo-fuzz target).
