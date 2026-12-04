# Turbo Ferret (Rust port of Turbo Badger): Decisions and Status

*Hand-off notes so that work can resume without re-asking. Last updated 2026-12-04 (popups in the root sideways, long words broken: deviations 78 and 79; before that, for patter: its UI papercuts and font memory, deviations 72 to 77). Before that 2026-12-01 (font work for patter: deviations 60 to 64; second review: 65 to 71). This file is the record.*

## Where things stand

| Step | Status | Output |
|---|---|---|
| 1. Break down the C++ architecture | Done | [turbobadger-architecture.md](turbobadger-architecture.md): subsystems plus hazard catalogue `H-01` to `H-22` |
| 2. Assess ECS-style widget storage | Done, agreed | [ecs-widget-storage-assessment.md](ecs-widget-storage-assessment.md): verdict, option C, `no_std` costs, questions `M-01` to `M-08` |
| 3. Mutability design | Done, agreed (five decisions below) | This file, section "Mutability" |
| 4. Full port design | Done, accepted by Steve 2026-11-17 | [port-design.md](port-design.md): crates, core types, traits, event/layout/paint flow, milestones M0 to M8 |
| 5. Implementation with Claude Code | M0 to M8 done 2026-11-17 (see "Implementation status" below): every milestone of port-design.md 20. Reviewed the same day (see "Review") | Workspace in the repo root |

**Original project:** Turbo Badger by Emil Segerås, zlib licence (copyright 2011 to 2014, see `src/tb/tb_core.h`). The port must credit it and ship its notice: see port-design.md section 0.

**Source reference:** `https://github.com/fruxo/turbobadger`, `master` at commit `389baa6` (24 July 2016, the latest commit). Re-clone with `git clone https://github.com/fruxo/turbobadger && git -C turbobadger checkout 389baa6`.

## Decisions so far (agreed with Steve)

1. **Idiomatic Rust that keeps TB's feel:** a small, lightweight game-engine UI that the host drives (the host owns the loop, feeds input and calls process and paint).
2. **Widget storage is a small, custom ECS/arena**, not a framework crate (no bevy_ecs or hecs). This means:
   - a generational arena of widget nodes addressed by `WidgetId` (a stale ID fails lookup safely);
   - ordered `children: Vec<WidgetId>`, which replaces the intrusive lists;
   - shared widget state (rect, state flags, skin, font, layout cache) in the node, with per-type behaviour as a `Box<dyn Widget>` (trait with default hooks);
   - optional per-widget data (layout params, scroller, long-click timer, value connection, listeners) in sparse "component" tables keyed by `WidgetId`;
   - one explicit `Ui` context in place of TB's globals and singletons.
3. **The ECS owns the widgets.** All ownership goes through the arena, including former by-value member children (window mover, button text, scrollbars), which become ordinary child nodes referenced by ID.
4. **Minimal dependencies.** Hand-roll small things (the arena, the sparse map, and possibly a `u32`-keyed map). Any dependency has to justify itself.
5. **Keep the narrow renderer interface.** That means textured and colored quads, translate, clip and opacity, plus bitmap creation and context loss. The renderer is passed in at paint time, never stored globally.
6. **A `no_std` core with std services behind traits** (Steve, 2026-11-17). `no_std` is a nice-to-have that makes embedded use easier. The core crate is `#![no_std]` + `alloc`. Anything that needs std is a *service trait* with a default std implementation behind a `std` feature, and hosts without std swap in their own implementations. See "Service traits" below.
7. **Keep `TbId` (FNV-1a name hash) separate from `WidgetId` (storage handle).**
8. **No compatibility requirement with TB** (Steve, 2026-11-17). This covers IDs, names, the resource format, skins and fonts. Keep what TB does when there is no reason to change it, but don't add complexity just to stay compatible.
9. **Renderer backends: software first, then miniquad** (Steve, 2026-11-17). A zero-dependency `no_std` software renderer (`turbobadger-soft`) ships at M3 for headless golden-image tests and embedded use, then a `miniquad` GL backend at M4 for the demo. See port-design.md 18.1.
10. **First-milestone services: the minimal set, with time as data** (Steve, 2026-11-17). Resource loader (`MemLoader` + `FsLoader`), image decoder, TBBF fonts and a log sink. Clock and timer wake-up are not services: the host calls `ui.set_time(now)` and reads `ui.next_wake_time()`. Clipboard comes with the edit field (M7), TrueType at M8. See port-design.md 17 and 18.2.
11. **PNG decoding is hand-rolled** (Steve, 2026-11-17), in the core behind the `png` feature, so the core has zero dependencies. Scope: DEFLATE plus PNG unfiltering for non-interlaced 8-bit images (and low-bit palette and grayscale), which covers all of TB's assets. Interlaced and 16-bit images return an error. It is tested against the `png` crate as a dev-only oracle and fuzzed. See port-design.md 18.3.
12. **The port is called Turbo Ferret** (Steve, 2026-11-17), to set it apart from Turbo Badger. Crates: `turbo-ferret` (core, imported as `turbo_ferret`), `turbo-ferret-soft` and `turbo-ferret-miniquad`. The docs and every crate credit Turbo Badger and Emil Segerås and carry its zlib notice.
13. **The rest of port-design.md is accepted** (Steve, 2026-11-17). That includes: one core crate plus one crate per backend; a six-method renderer trait taking quads, with translate, opacity and batching in the core and premultiplied RGBA8 bitmaps; `arrange(old, new)` in place of `OnResized`; `BTreeMap` and hand-written float helpers in place of hash or math crates; a depth limit in place of the skin's recursion flags; and M0 to M4 as the first release.
14. **No fonts of doubtful licence** (Steve, 2026-11-17, replacing the earlier "demo and tests only" rule for TB's Segoe-derived font). TB's bitmap fonts (the default font and the three demo fonts) were rasterized from fonts whose licences its author could not vouch for ("use at your own risk"). None of them is in the repository or its history; every font here is made from DejaVu Sans (deviations 58 and 59). If a font is needed, it has an open licence.
15. **Turbo Ferret is licensed under zlib** (Steve, 2026-11-17), like Turbo Badger. `license = "Zlib"` in every crate, a `LICENSE` file with Turbo Ferret's notice and a `NOTICE` file with Turbo Badger's, both shipped in every crate. See port-design.md section 0.

## Still open

Nothing blocking. Implementation notes and the deviations made while implementing are in the next section. Left from the review of 2026-12-01 (see there): a few cosmetic resource details, the demo's frame counter under the windows, and the miniquad limits in that crate's README.

## Implementation status (2026-11-17)

| Milestone | Status | Where |
|---|---|---|
| M0 Foundations | Done | `id`, `geom` (+ `Region`), `value`, `arena`, `math`, `services`, `res` (parser, ref trees, `@file`/`@include`/`@if`), `lang`. TB's parser, value, node-ref-tree, color and geometry tests ported; every `*.tb.txt` in `resources/` parses |
| M1 Tree and dispatch | Done | `ui/` (tree, `Ctx`, take-out hooks, detach-now/free-at-flush, die, listeners, bubbling, pointer/wheel/key/touch, capture, hover, focus, windows, Tab, long click, messages, value binding). `tests/m1_tree.rs` |
| M2 Layout and inflation | Done | `layout/` (size types, `stack.rs`, `dim.rs`), measure cache, `reader.rs` (registry, generic properties, inflation). `tests/m2_layout.rs`; every demo01 layout inflates |
| M3 Rendering, skin, fonts | Done | `render/` (renderer trait, painter, atlas), `skin/`, `font/` (TBBF, manager, glyph cache), `paint.rs`, hand-rolled `image/` (PNG + inflate, byte-identical to the `png` crate on all 146 resource PNGs, fuzzed), `turbo-ferret-soft`, goldens in `tests/golden/` |
| M4 Basic widgets, animation, demo | Done: `cargo run -p turbo-ferret-demo` (ran on macOS, GL, 2560x1600 at 192 dpi) | `widgets/` (TextField, Button, ClickLabel, SkinImage, Separator, ProgressSpinner, CheckBox, RadioButton, ScrollBar, Slider, Container, Layout, Mover, Resizer, Dimmer, Window), `anim.rs`, `demo/` |
| M5 Scrolling and containers | Done | `ui/scroller.rs` (kinetic and smooth scrolling stepped by `update`, pan tracking, snap), panning in `ui/input.rs`, `widgets/scroll_container.rs`, `widgets/tab_container.rs`, `widgets/toggle.rs` (ToggleContainer, SectionHeader, Section), the overflow fade-out in `widgets/layout.rs`. `tests/m5_scroll.rs`, `tests/m5_containers.rs`, goldens `scroll_container`, `tab_container`, `sections`, `layout_fadeout`. The demo uses TB's own main window and has the scroll container, page (snap), toggle and tab windows |
| M6 Lists and popups | Done | `widgets/select_item.rs` (`SelectItemSource`, `StringItemSource`, default item widgets), `widgets/select.rs` (SelectList, SelectDropdown), `widgets/popup.rs` (PopupAlignment, PopupWindow, MenuWindow), `widgets/message_window.rs`, `widgets/inline_select.rs`. `tests/m6_lists.rs`, goldens `select_list`, `dropdown_menu`, `message_window`. The demo has TB's list and customized-list windows, the dropdowns, the popup menu with sub menus and the message windows |
| M7 Text editing | Done | `edit/` (`StyleEdit`: blocks and fragments as `Vec`s, layout and wrapping, caret, selection, undo/redo, styled content), `widgets/edit_field.rs` (EditField with scroll bars, placeholder, password, context menu, embedded widgets), `Clipboard` service with `MemClipboard`, `MiniquadClipboard` for the demo. `tests/m7_style_edit.rs` (TB's `test_tb_style_edit` ported, plus more), `tests/m7_edit_field.rs`, golden `edit_fields`. The message window and the inline select use the edit field. The demo has TB's text window, working list filters and the resource editor |
| M8 Extras | Done | `crates/turbo-ferret-ttf` (own TrueType parser and rasterizer behind a `FontBackend`), `font/effect.rs` (blur), glyph tables in `font/tbbf.rs`, `tools/fontgen` (TrueType to bitmap font), `images.rs` (ImageManager, ImageHandle), `widgets/image_widget.rs`, `debug.rs` (feature `debug`: overlays, settings window, event log, id names). Tests: `turbo-ferret-ttf/tests` (synthetic fonts, damaged files, comparison with `fontdue` and with 16x supersampling), `tools/fontgen/tests`, `tests/font_effect.rs`, `tests/m8_images.rs`, `tests/m8_debug.rs`; goldens `truetype_text`, `image_widgets`. The demo has the TrueType font (plain and with a glow) in the text window's menu, TB's image window and the debug settings window |

### Deviations from port-design.md made during implementation

Each keeps TB's behaviour or fixes a problem found while porting; none adds a dependency to the core.

1. **`on_inflate` runs before the generic properties**, as TB's subclass `OnInflate` did before calling `TBWidget::OnInflate` (a slider must get its limits before its `value`).
2. **Unknown widget names in resources are skipped with a warning, not an error.** TB resources hold data nodes such as `WindowInfo`, and TB skipped nodes without a factory.
3. **`children_clip(&self, padding: Rect) -> Option<Rect>`** replaces `clips_children() -> bool`, because `Layout` clips to its padding rect plus "fluff" on the unscrolled sides (TB `TBLayout::OnPaintChildren`).
4. **Extra trait hooks:** `on_window_active_changed` (a window's mover shows the active state), `after_measure` (TB widgets that post-process `OnCalculatePreferredSize`: skin images, check boxes), `measure_adds_skin` (a window adds its own padding and title), `extra_padding` (TB's overridden `GetPaddingRect`), `align` (the skin's `align` condition).
5. **Inflated children are placed after their own children are inflated**, so the preferred size includes them (TB placed them before).
6. **`die()` from inside the widget's own hook** (a window closing itself from `on_event`) runs `on_die` when that hook returns, instead of skipping it as busy.
7. **A node caches `extra_padding`** when its behaviour is put back, so padding is right while its own hook runs.
8. **Skin updates use one dirty flag** (re-resolve strong overrides for the whole tree, as TB did), not a per-node `SKIN_STATE_DIRTY` flag.
9. **Long click is armed for touch only**, as in TB.
10. *(Gone with M5: panning now feeds the kinetic scroller.)*
11. **`Color` is a struct of four `u8`s** (straight alpha) rather than `Color(u32)`.
12. **The skin condition target `ancestors`** no longer falls through to `prev sibling` (a missing `break` in TB).
13. **Busy semantics, as designed, with these visible effects** (focus and window activation are replayed since deviation 69): a widget's own `on_event` is not called for events it emits from its own hooks; a widget that removes itself from its own hook gets no `on_removed`; a parent that adds or removes children from its own hook gets no `on_child_added`/`on_child_removed`.
14. *(Gone with M5: the demo main window is TB's `test_ui.tb.txt`.)* 

Added with M5 (15 to 22), M6 (23 to 31) and M7 (32 to 38):

15. **`Changed` events always carry the new value in `ev.value`** (the design kept it only for widgets with a value connection). Handlers up the chain need it: they cannot read the value back from the sender, which is busy while it fires the event. A scroll container gets its scroll bar's position this way, and a section its header's state.
16. **A busy widget still answers the queries others depend on.** While a hook runs, `scroll_info`, `child_translation` and `scroll_root` are answered from a copy taken when the hook started (side table `busy_scroll`, filled only for scrollable widgets), and `axis` and `align` from the node (refreshed when the behaviour is put back, like `extra_padding`). Without this, a container that inflates or measures children from its own hook gave them the wrong skin (conditions such as `ancestors align` and `parent axis` saw defaults) and a scroll started from the widget's own key handler jumped. `Ctx::publish(self)` refreshes the copies in the middle of a hook. Still not covered: skin conditions on the `value` or a custom property of a busy widget see the default until its hook returns.
17. **The scroller is stepped by every `update()`**, not by a 60 Hz message, so the host's frame rate sets the pace (`next_wake_time` is `Some(now)` while one runs). Two changes from TB's timing: a scroll with no speed stops at once (TB kept it alive for one timer tick), and a scroll stops as soon as each axis is either out of time or stuck at its end (TB stopped early only when both axes were stuck in the same tick, and otherwise ran out the clock). Pan moves that arrive at the same time stamp count as one speed sample, so a host that sets the time once per frame gets the same flick as one that sets it per event (TB's clock was read per event).
18. **Scroll snapping is a closure**, `ui.set_scroll_snap(id, Some(Rc::new(|ui, target, pos| ...)))`, in place of `TBScrollerSnapListener`.
19. **`Ui::set_layout_boundary`** (a node flag) replaces TB's virtual `InvalidateLayout`: a scroll container that does not adapt to its content stops layout invalidation from reaching its ancestors.
20. **`ScrollContainer` keeps its own `ScrollInfo` and pushes the position into its root child**, which translates and clips. TB's root read the scroll bars of its parent while painting. The container sets its scroll bars with `set_value_quiet`/`set_limits_quiet` (no `Changed` event), since it is the one changing them.
21. **TB subclasses became composition:** `TBTabLayout` is a `Layout` in the tab role (`Layout::tab_layout()`), `SectionHeader` wraps a `Button` and delegates to it. `Section` handles the header's `Changed` event as it bubbles; TB's header called its section from its own `OnEvent`, which a busy widget cannot do here (deviation 13).
22. **`Ui::inflate_properties(widget, node)`** applies a node's properties to an existing widget (TB called `OnInflate` on it); the tab container uses it for its `tabs`, `content` and `root` nodes. Known gap: inside those three nodes a local reference (`@>path`) resolves against that node, not against the whole file. `@tree>` references and language strings work as elsewhere.
23. **Item sources are shared and polled, not registered.** The design said "`SelectItemSource` with viewer IDs". A source is an `Rc<RefCell<dyn SelectItemSource>>` that embeds a change counter (`SourceChanges`); each viewer compares it with the last value it saw when it is processed, and rebuilds its list, or replaces one item's widget for a single `item_changed`. Nothing registers or unregisters, the default source of a list is simply owned by it, and changes show at the next `update()` (TB validated lists at the next process too). List widgets only use `try_borrow`: a source that the application holds mutably during an update is read at the next one, never a panic.
24. **`create_item_widget(&self, ui, index, viewer)` returns an unattached widget** (made with `ui.create`) and the viewer adds it. The source is borrowed while it runs.
25. **A sub menu's source is held weakly by its item** (`StringItem::sub_source`), as TB's raw pointer did not own it. A source may therefore refer to itself (the demo's "Same submenu") without a cycle; the application keeps sources alive.
26. **More answers for busy widgets** (extends 16): `event_destination` and `content_root` are also answered from the copy taken when a hook starts (side table `busy`). A menu or message window sends its click through its target from inside its own `on_event`; without this the click went to the root instead.
27. **Clicks from lists and menus carry the item's index in `ev.value`** (and its id in `ref_id`, as in TB). The dropdown takes the index from the event: it cannot read the list, which is busy sending it.
28. **Popup, menu and message windows hold a `Window` and forward to it** (`forward_to_window!`), where TB subclassed TBWindow. Their listener side is a small `TargetWatcher` registered as a global listener and removed in `on_removed`. They are shown with `ui.show_popup`, `ui.show_menu` (or `create_menu` + `show_menu_window` to change the skin first) and `ui.show_message`.
29. **A press that hits no widget is reported to global listeners** as a `PointerDown` at the root, so popups close on a press on the bare root too. TB sent no event in that case and left them open.
30. **Lists and dropdowns inflated without `value` select their first item**, as TB's generic `OnInflate` set the value to 0 when none was given. (The port still applies `value` only when it is present; for every other widget 0 is the default anyway.) A menu's initial selection is set without a `Changed` event; TB sent one through the menu's target.
31. *(Gone with M7: the message window's text and the inline select's number are edit fields, and the demo's filter and name fields work.)*
32. **`StyleEdit` reports effects instead of calling a listener.** TB's style edit called its edit field back in the middle of operations (invalidate, scroll, update scroll bars, caret blink, change). Here it only asks an `EditEnv` for font metrics and embedded content, and collects what its owner must do in `Effects` (`take_effects`); `EditField::with_edit` lends the environment and applies the effects afterwards. Painting is read-only: fragments keep their width, height and baseline from the last layout (TB measured lazily, also while painting), and style changes use a stack local to the paint call.
33. **Positions are indices.** A text position is a block index and a byte offset (`TextOfs`), always on a character boundary; blocks and fragments are `Vec`s. Text is a Rust `String`, so TB's malformed-UTF-8 test has no counterpart (the port tests characters whose encoding ends in 0x8A instead).
34. **The clipboard is the edit field's business, not the style edit's:** `copy` and `cut` return the text and `paste` takes it. The service is `Services::clipboard` (`Clipboard` trait, in-memory by default); the miniquad crate has `MiniquadClipboard` for the system clipboard. miniquad 0.4.11's macOS clipboard is a stub (set does nothing, get returns `None`), so on macOS `MiniquadClipboard` runs `/usr/bin/pbcopy` and `/usr/bin/pbpaste` (with `LC_CTYPE=UTF-8`), which keeps the crate free of `unsafe` and of an Objective-C dependency. It also keeps the last text in memory and pastes that when the system clipboard cannot be asked.
35. **Small behaviour changes from TB's style edit:**
    - `cut` without a selection does nothing (TB deleted the next character);
    - replacing text by nothing reports a change, and `clear` resets the content width (TB did neither, so a field that adapts to its content did not shrink);
    - after inserting into a single-line field the caret stays behind what was inserted, when the text had a line break that was cut off (TB moved it by the full length);
    - a content tag may contain non-ASCII characters;
    - fragment widths are measured once per layout pass (TB kept its cache across passes, with stale tab and line widths after a resize);
    - keys with Cmd (`SUPER`), like keys with Ctrl, and control characters are not typed.
36. **Not ported:** `TBSyntaxHighlighter` (nothing in TB or its demo uses it) and the click callback of embedded content (no built-in content had one; embedded widgets take their own input).
37. **`EditField::text()` builds the whole text on demand** and keeps it until the next change (a `OnceCell`), because the generic `text()` returns a borrowed `&str`. Every `Changed` event carries the text (deviation 15), so a change costs one copy of the text.
38. **The scroll root clips only when it has children** (it counts them in `on_child_added`/`on_child_removed`), as TB skipped the clip to keep batches together.
39. **TrueType is a crate of its own, with its own engine** (Steve, 2026-11-17: avoid a dependency if a minimal engine is viable; it should be optional anyway). port-design.md planned a core feature `truetype` on `fontdue` or `ttf-parser`. Instead `turbo-ferret-ttf` holds a parser and an anti-aliased rasterizer written for it (`no_std`, no `unsafe`, no dependency but the core) and a `TtfBackend` to add to the font manager. Scope: TrueType outlines (`glyf`, simple and composite glyphs), `cmap` formats 0, 4, 6 and 12 in a Unicode encoding, the first font of a `.ttc` (any font since deviation 60). Not supported: PostScript outlines (`CFF `, refused; supported since deviation 61), hinting, kerning, shaping, variable-font axes, color glyphs (supported since deviation 62) (TB's backends did not kern or shape either, and its stb backend did not hint). If those are ever needed, a second backend crate on an existing engine can sit beside this one; the core does not change.
    - **The size is the em size in pixels**, as in CSS, FreeType and TB's FreeType backend. TB's stb_truetype backend scaled ascent plus descent to 1.3 times the size ("constant taken out of thin air").
    - **A character the font lacks draws the font's missing glyph** (glyph 0), as in TB's TrueType backends; bitmap fonts draw `?`.
    - **Accuracy:** the rasterizer accumulates signed areas (the technique of FreeType's, stb_truetype's and font-rs's anti-aliased rasterizers), which is exact for one contour. Curves are cut into lines that stay within 0.02 pixels. Against 16x supersampling its pixels are off by under 1/255 on average and 6/255 at most (the `fontdue` reference: 2 and 31). The known limit: where two contours overlap, the anti-aliased pixels of both add up, so a joint such as the cedilla of 'Ç' is a little bold (a test pins this; `fontdue` and `ab_glyph` do the same).
    - Damaged and truncated files give `None` or empty glyphs, never a panic (tested with thousands of mutations).
40. **Bitmap fonts can list their glyphs** (a `glyphs` table under a size node: the rect in the bitmap, the offsets from pen and baseline, the advance), and can give a line `height`. A strip found by clear columns (TB's format, still supported) cannot hold glyphs that reach under their neighbours or have gaps. `turbo-ferret-fontgen` (`tools/fontgen`, not published) writes such fonts from a TrueType file, one PNG per size, so an app can ship fonts without a rasterizer; a test checks that the result draws exactly what the TrueType backend draws. The sizes and characters are then fixed. The font TB ships as `vera.ttf` is DejaVu Sans, openly licensed; it is in the repo as `resources/DejaVuSans.ttf` (licence in `resources/DejaVuSans-LICENSE.txt`), and the core's built-in font is the tool's output for it (deviation 58).
41. **The font effect is set through the manager:** `FontManager::set_blur_radius(desc, radius)` (TB: `face->GetEffect()->SetBlurRadius`). Changing it makes the face's glyphs render again. The radius is at most 64.
42. **Images are held by `Rc`, and the manager drops unused ones lazily.** TB's `TBImage` told the manager when its last copy went away. `ImageHandle` is an `Rc`, the manager keeps a `Weak`, and images nobody holds are dropped (their atlas space freed) the next time an image is loaded or a frame is painted. Images have an atlas of their own (512 pixel pages; a larger image gets its own page), and `PaintCtx::draw_image` draws a handle. The manager is part of the core, not behind a feature (TB: `TB_IMAGE`).
43. **Debug settings belong to the `Ui`** (`ui.debug_settings()`, `set_debug_settings`, `show_debug_window`), where TB had a global, and exist only with the `debug` feature.
    - "Layout clipping" outlines every child clip (TB: only the scroll container's).
    - The batch and triangle counts are kept in `ui.debug_frame_stats()` and logged when they change (TB printed them every frame).
    - The event log keeps its last 200 lines (TB cut by pixel height) and takes a `Changed` event's value from the event.
    - **Id names:** ids read from resources (`id`, `group-id`, `skin`) and ids made with `ui.name_id(name)` are remembered, shown in the event log, and a collision of two names is logged as a warning (H-20). Ids made with `tbid!` at compile time are not known and show as numbers.
44. **No `TbId → WidgetId` index** (port-design.md listed it as optional, "until someone measures a need"). Measured: `ui.find` visits a widget in 11 to 15 ns (release build, Apple M-series), so the worst case in a UI of 500 widgets is about 6 µs and of 10,000 widgets about 80 µs. Lookups happen on events and at setup, not per frame. An index would cost bookkeeping on every add, remove and `set_id`, and ids are not unique (a lookup is scoped to a subtree and returns the first match in depth-first order).
45. **`Ui::popup_target` answers while the menu is busy.** A menu reports a choice from inside its own hook; a listener that then asked for the menu's target got `None`. It now reads the tree's busy cache (the menu's event destination). This had left the choices of the demo's text window menu without effect since M7.
46. **`Widget::on_free` is the destructor.** `on_removed` runs for the widget that is removed and now also for everything below it (TB ran `OnRemove` for each through the destructors), but not for a widget removed from inside one of its own hooks. `on_free(&mut Ui)` runs once for every widget when its node is freed, whichever way it went: popup, menu, message and debug windows release their global listener and the dimmer there too. `Widget::on_scroll` is gone: nothing called it, and without subclassing nothing could override it on a built-in widget.
47. **Work on a busy widget that needs its hooks is replayed when the hook returns.** A widget that resizes itself from its own `on_event` (TB's "ResizeToFitContent from OnEvent") is arranged, or resized to its preferred size, when that hook returns (TB re-entered `OnResized`). A widget that is measured while busy answers with its last measured size; no parent caches a result built on that, and its layout is invalidated when the hook returns.
48. **Messages are delivered one at a time** (as in TB), so a handler can cancel or see the messages behind it in the same update. Messages posted during delivery still wait for the next update.
49. **`next_wake_time` returns `now` when an update left layout, states or skins to process** (layout invalidated while it was arranging, for example), so a host that sleeps until the wake time does not paint a stale layout.
50. **Arithmetic on values from outside saturates.** `Point` and `Rect` sums, scroll distances, deadlines and the layout's totals saturate; dimensions from resources are clamped to `MAX_PX` (a million pixels) and font description metrics to 32767. TB wrapped. A dimension that is not a number (`lp: width: auto`) leaves the parameter unspecified, as in TB.
51. **Properties are resolved before `on_inflate` reads them.** A widget's `on_inflate` gets the node with `@tree>path` and `@>path` references followed and `@key` strings translated in its properties (`Lookup::resolved_properties`), which is what TB's `GetValueString` gave every reader. Child widget nodes are passed as they are.
52. **Skin:** `cut` and `expand` are worked out from the file's values every time bitmaps are loaded (TB scaled them in place once; here a `Skin` lives on and can be loaded again, at another DPI too). Skin and language files are parsed with the ref trees. A loop of overrides ends at its first repeat (a chain of the elements being painted, for TB's `is_painting` flag).
53. **Parser limits:** `@file` paths are normalized before the cycle check, and one parse reads `MAX_INCLUDES` (1024) files at most. `\0` in a quoted value ends it, as in TB.
54. **Text editing:** after an insert that ends with a line break the caret is at the start of the next line, and a global offset at a line start means that line, not the end of the one before (TB left both behind the break, which scrambled multi-line pastes and made undo and redo act on the wrong line). A lone carriage return in inserted text becomes a line feed. A click or End on embedded content puts the caret behind it, not one byte into its tag. Right or centre aligned text wider than the field starts at the field's left edge. Select-all on empty text selects nothing.
55. **TrueType glyph boxes come from the outline** (its points and where its curves turn), not from the glyph's header, which is wrong in some fonts (Hoefler Text's 'ģ' was cut). Fonts with fewer than 16 units per em are refused. An edge that crosses the bitmap's left or right border is split there.
56. **Bitmap fonts:** a glyph table without a space uses `space_advance` (and `turbo-ferret-fontgen` always writes the space). Blur also applies to glyphs that come as RGBA without being color glyphs, so a font made by the tool blurs like the TrueType font it was made from (TB did not blur bitmap fonts). The tool refuses sizes whose glyphs the core cannot draw and names the description could not hold.
57. **miniquad input:** the per-platform differences are in `KeyQuirks` (chord key-ups on macOS, Alt on X11, the web's char events). A character typed with Ctrl+Alt is text (AltGr), and typed characters are never shortcuts. **Known limit:** shortcut letters follow the key's position, not the layout (on QWERTZ, Ctrl+Z is redo), because miniquad reports positions on Windows, macOS and the web; TB's GLFW port did the same.
58. **The core has a built-in font** (Steve, 2026-11-17: embed it if that is legal, so text works out of the box). Feature `default-font`, on by default, needs `png`: DejaVu Sans as bitmaps for the characters of Windows-1252 (what TB's default font had: ASCII, Latin-1, and 27 more such as the bullet that password fields show, the euro sign, dashes and curly quotes) at 14, 21 and 28 pixels (`src/font/default`, about 92 KB, made by `turbo-ferret-fontgen`; a test keeps the files in step with the tool). `Ui::new` makes it the default font at 14 pixels times DPI over 96; a face of another size uses the nearest of the three bitmaps. `set_default_font` replaces it, and a font registered under its name ("DejaVu Sans") takes its place. TB shipped its default font as resource files and a `Ui` without one drew boxes, which is still what happens without the feature.
    - **Licence (my reading, not legal advice):** DejaVu Sans is under the Bitstream Vera licence with the DejaVu (public domain) and Arev additions. It allows using, merging, distributing and selling the font as part of a larger package, and modifying it, on two conditions that apply here: the copyright and permission notices go with every copy, and an altered version is not called "Bitstream", "Vera" or "Arev". So the bitmaps are named for DejaVu Sans, the licence text is in the crate (`src/font/default/LICENSE-DejaVu.txt`, `font::DEFAULT_FONT_LICENSE`), and the core crate's licence expression is `Zlib AND Bitstream-Vera`.
    - **What it means for an application:** one shipped with the built-in font should carry the font's notices, which zlib alone does not ask for. Building the core with `default-features = false` leaves the font out.
    - The repo's copies of the font were renamed from TB's `vera.ttf` to `DejaVuSans.ttf`, and the demo's and tests' names with them.
59. **TB's bitmap fonts are replaced by ones made from DejaVu Sans** (decision 14). `turbo-ferret-fontgen --strip <style>` writes TB's own strip format with a look baked in:
    - `resources/default_font/dejavu_white_with_shadow` (14 and 28 pixels): white with a soft dark shadow, drawn in the text color. It stands in for TB's Segoe strip, with the same line metrics (15 + 5 at 14 pixels), and is the default font of the demo and of the tests that use the skin.
    - `resources/demo_fonts/glow`, `sunset`, `candy`: color fonts for the demo's "RGB font" menu entries, in place of TB's Neon, Orange and Orangutang.
    - **A strip keeps the font's metrics:** each glyph's cell is as wide as its advance plus the room the effect needs, with the ink at its bearing, and a row of pixels of alpha 1 (invisible) ties the cell together so the loader's column scan finds the whole cell. The description's `x_ofs` and `advance_delta` take the extra room off again. A test checks that advances equal the TrueType font's and that glyph bodies are where the TrueType backend draws them.
    - Text is a little wider than with Segoe (DejaVu Sans is a wider face), so windows sized to their content are too.
    - The old files were removed from the git history as well (before the first push), so they are not distributed with the repository.

60. **Fonts in a collection** (2026-12-01, for patter: its `tf-updates.md` T-3). `Font::collection_len(data)` (the number of fonts in a `.ttc`, 1 for a single font, 0 for anything else) and `Font::parse_index(data, index)`; `parse` is `parse_index(data, 0)`. A `ttcf` header of version 1 or 2 is read (version 2's DSIG fields are ignored), its offset table must fit in the file, and a font offset outside the file gives `None`. The whole file is kept, since table offsets in a collection count from the start of the file. `TtfBackend` still opens the first font: the font manager registers files by path and has no way to name a face inside one; a host that wants another face builds `TtfFace::new(Rc::new(Font::parse_index(..)?), size)`. Tests: `tests/collection.rs` (a collection built from DejaVu Sans Mono Regular and Bold in `crates/turbo-ferret-ttf/tests/fonts`, damaged headers, Menlo's four faces on macOS).
61. **PostScript (CFF) outlines** (2026-12-01, patter's T-4). `Font::parse` accepts fonts with a `CFF ` table (sfnt version `OTTO`, also inside a `.ttc`): `src/cff.rs` reads the header, the INDEXes, the Top and Private DICTs and, for CID-keyed fonts, the FDArray and FDSelect (formats 0 and 3), and interprets Type 2 charstrings (every path operator, flex, hints skipped, the width dropped, local and global subroutines with their bias). Advances and line metrics come from `hmtx`/`hhea` as for TrueType. Choices:
    - **The tables decide, not the sfnt version:** a font with `glyf` and `loca` is read as TrueType, else one with `CFF ` as CFF, else it is refused (`CFF2` fonts are refused this way). A TrueType font labelled `OTTO` now loads.
    - **Cubics reach a sink through `OutlineSink::cubic_to(c1x, c1y, c2x, c2y, x, y) -> bool`.** A default method cannot split a cubic itself (the trait does not know the current point), so it returns `false` and the font, which does, sends the cubic as quadratics through `quad_to`, within a ten-thousandth of the em. Existing sinks (patter's) keep working unchanged. `Raster::cubic_to` flattens cubics directly with the same 0.02 pixel tolerance as `quad_to` (Wang's bound), and the backend's sink uses it.
    - **`glyph_bounds` of a CFF glyph is worked out from its outline** on every call (CFF has no per-glyph box), rounded out to whole units. For TrueType it is still the header's box.
    - **Lenient where it is harmless:** a charstring without `endchar`, or with data after it, draws what it has (`ttf-parser` refuses such glyphs); a contour that draws nothing is not sent; the deprecated `seac` form of `endchar` (accented characters made from two glyphs of the standard encoding) is not drawn. The arithmetic and storage operators of Type 2 (`12 x`, which fonts hardly use, and which CFF2 dropped) are refused, as are reserved operators.
    - **Limits:** 48 arguments, subroutine nesting 10, 100,000 operators and operands per glyph, 256 Font DICTs. A glyph that breaks one ends there with its open contour closed.
    - **Tests** (`crates/turbo-ferret-ttf/tests/cff.rs`): every glyph of Source Code Pro (`.otf`) and of TF Test CJK (a CID-keyed subset of Noto Sans CJK JP, made by `tests/fonts/make-cjk-cff-subset.py`) against `ttf-parser`, point for point; on macOS every 7th glyph of every Hiragino face too; a charstring assembler and CFF writer for each operator, width and hint form, the three subroutine biases and both FDSelect formats (also against `ttf-parser`); tight boxes; the quadratic fallback within its tolerance; rasterization against Source Code Pro's `.ttf` (same design, TrueType outlines); hostile charstrings (recursion, call trees, stack overflow) and damaged structures (offset sizes 0 and 5, huge counts, every truncation and many byte values), and random damage (`FONT_FUZZ_ITER`, 20,000 per font run clean). Golden image `cff_text`. A cargo-fuzz target, `crates/turbo-ferret-ttf/fuzz` (`font`), covers all parsers (first run: 10 minutes, 805,000 inputs from the test fonts, no failure).
62. **Color glyphs** (2026-12-01, patter's T-5 for its M7). `src/color.rs`: `Font::has_color_glyphs()`, `Font::color_glyph(glyph, ppem) -> Option<ColorGlyph>` (premultiplied RGBA8, `width`, `height`, the bearing `left`/`top` in pixels at `ppem`, and the `ppem` it was made for; the caller scales by its size over that), `color_glyph_with_foreground` (the color of `COLR` layers meant for the text color; `color_glyph` uses black), and `color_glyph_png` (the stored PNG and its placement, for hosts that decode PNG themselves). Formats, tried in this order: `sbix` (PNG; `dupe` followed once; JPEG, TIFF and the rest skipped), `CBDT`/`CBLC` (index subtable formats 1 to 5, image formats 17, 18 and 19, 32-bit strikes only), then `COLR` version 0 with `CPAL` palette 0 (layers rasterized with the crate's rasterizer and composited source-over, at the `ppem` asked for). For bitmaps, the strike is the smallest at least `ppem`, else the largest, among the strikes that have the glyph. Choices:
    - **PNG decoding uses the core's decoder** behind a new feature `png` of this crate (on by default; it turns on `turbo-ferret/png`). Without it, `color_glyph` gives only `COLR` glyphs and `color_glyph_png` still gives the bytes.
    - **Fonts of bitmaps only parse** (Noto Color Emoji has neither `glyf` nor `CFF `): `Font::has_outlines()` tells; their glyphs have no outline or box.
    - **`sbix` placement is the origin offsets alone** (left edge and bottom edge, in pixels of the strike). FreeType also adds the glyph's `glyf` box in some cases; Apple Color Emoji's boxes start at (0, 0) and its offsets are 0, so it makes no difference there.
    - **The backend draws color glyphs** in place of the outline: `TtfFace` scales the image to the face's size (its edges scaled and rounded, the pixels area-averaged) and hands the glyph cache an RGBA color glyph, which the core already draws ignoring the text color. So an emoji font registered with the font manager shows its emoji.
    - Not supported: `COLR` version 1 (gradients, transforms; its version 0 records are used), `EBDT`/`EBLC` (monochrome and grayscale bitmaps), `SVG `.
    - **Tests** (`crates/turbo-ferret-ttf/tests/color.rs`): subsets of Noto Color Emoji (CBDT, and its PNGs in an `sbix` font with two strikes and a `dupe`) and of Twemoji Mozilla (COLR v0), checked against what fontTools reads; fonts built here for every CBLC index format with every CBDT image format, `sbix` edge cases (JPEG, dupe chains), a three-layer `COLR` glyph with transparency and the foreground color; Apple Color Emoji's strikes on macOS; damaged tables. Golden image `color_glyphs`.
63. **Fallback fonts** (2026-12-01, for patter's popups: its `tf-updates.md` U-7). TB had none: a character missing from the font was measured as nothing (or `?` in bitmap fonts) and drawn as the font's stand-in. Now `FontManager::add_fallback(font, fallback, cx)` (and `Ui::add_font_fallback(font, fallback)`, which also measures text again) gives a font an ordered list of fallback fonts (`fallbacks`, `clear_fallbacks`). Choices:
    - **A character goes to the first face that has a glyph of its own for it:** the font's, then its fallbacks' at the same size. "Of its own" is a new `GlyphSource::has_glyph(c)` (default: `glyph_metrics(c).is_some()`); the TrueType backend excludes its missing glyph and TBBF fonts their `?`. If no face has it, the font draws its stand-in. Fallbacks of a fallback are not followed (no cycles, no surprises).
    - **The glyph keeps its own face's metrics**, so it sits on the same baseline; the line height and ascent stay the font's, and the font's effect (blur) is applied to it. Glyphs are cached under the font's face, so a fallback face used directly elsewhere is not affected.
    - **Faces of fallbacks follow the font:** made at every size the font has a face when the fallback is added, and along with each new face of the font (`create_face`). Adding a fallback, or creating a face of a font that is someone's fallback, forgets the glyphs already rendered for the fonts concerned.
    - **Measuring goes through the manager:** `FontManager::string_width(desc, text)` and `glyph_metrics(desc, c)`; `Ui::text_width` and `PaintCtx::text_width` use them. `FontFace::string_width` still measures the face alone.
    - Tests: `crates/turbo-ferret/tests/font_fallback.rs` (fake fonts of different metrics: order, sizes, late faces, cache invalidation, relayout, the built-in font's `?`); golden `fallback_fonts` (DejaVu Sans with the CFF CJK and CBDT emoji test fonts in a text field, a button and an edit field).
64. **`OS/2`, `post` and `name`** (2026-12-01, patter's optional T-2, so it can drop its own reader; `src/info.rs`). `Font::os2() -> Option<Os2>` (version, xAvgCharWidth, weight and width class, fsSelection with `is_italic`, `is_bold`, `is_regular`, `use_typo_metrics`, `is_oblique`, strikeout, the typographic and Windows metrics, x and cap height), `Font::post() -> Option<Post>` (italic angle, underline position and thickness, fixed pitch), `Font::mac_style()` (`head`), `Font::name(id)` with `name_id` constants, `family_name()` (16, else 1) and `subfamily_name()` (17, else 2). Choices:
    - **Fields a table is too short for are `None`**: Apple's 68-byte version 0 `OS/2` has no typographic or Windows metrics; x and cap height need version 2 and 96 bytes. A table shorter than 68 bytes (`post`: 16) gives `None`.
    - **Which name record:** Windows Unicode (encodings 1 and 10) in American English, then other Windows Unicode, then the Unicode platform, then Mac Roman (decoded in full) in English, then other Mac Roman. Other encodings (Shift JIS, symbol) are skipped; broken UTF-16 becomes U+FFFD. patter's reader decoded only ASCII from Mac Roman.
    - Tests: `crates/turbo-ferret-ttf/tests/info.rs` (every value of five test fonts against fontTools, Menlo's four styles on macOS, record ranking, Mac Roman against Python's codec, short and damaged tables). The fuzz target reads them too.

### Review (2026-12-01)

After the font work (deviations 60 to 64, for patter's `tf-updates.md`) the whole code base was reviewed again by seven independent readers (TrueType crate; core fonts and rendering; tree, dispatch and timing; resources, layout and skin; widgets; text editing; miniquad, PNG and the demo), each confirming its findings with failing tests (five of them read the code as of `a37cb83`, before the font work; their areas had not changed since, except the measuring calls, which the fonts reader covered). They reported about 60 findings; nothing was found in the PNG decoder and inflater, the atlas, or the CFF and TrueType outline readers (checked glyph by glyph against `ttf-parser`). The fixes are below, with their tests in the suite (`tests/review_*_2.rs`, `review_context_lost.rs`, `review_demo01_2.rs`, and regression tests in the TrueType crate's `cff.rs` and `color.rs`). The cargo-fuzz target for fonts ran 1.7 million inputs (30 minutes) without a failure.

Not fixed, on purpose:
- `Visibility` from a resource with an unknown name becomes `visible` (TB left it unchanged), a skin condition with a float value hashes the number, and condition strings are unescaped twice: cosmetic, and unconfirmed by tests.
- `SectionHeader` does not forward `measure_content` to its button (the dropdown now does); its header has no extra children in practice.
- The demo's frame counter is under the windows (71).
- miniquad limits that this crate cannot fix (the crate's README): textures larger than the GPU allows, Metal scissors with a viewport other than the window, the web's paste timing.

65. **Resources and skin:**
    - Resolving a widget's properties (`Lookup::resolved_properties`) copies at most 10,000 nodes per widget and does not follow a reference into a node it is already resolving: a three-line file that referred back to itself copied 262,000 nodes, a five-line one did not finish.
    - Skin `cut` is clamped to 0..`MAX_PX`, `expand` to ±`MAX_PX`, `img-position-x/y` to ±10,000 (a percentage); image placement is computed in 64 bits. Layout sums in the stack layout's second pass and skin padding on saturated sizes saturate (deviation 50 now holds there too).
    - A `Tile` element draws only the tiles that meet the clip (TB drew one repeating quad; a quad per tile over a huge widget did not finish).
    - One widget's skin paints at most 256 elements (overrides and children included): elements listing each other as children repeat along every path, as in TB.
    - `@if`/`@else` at one level are decided first and the level rebuilt once (it was quadratic: 100,000 conditions took 7 s). **Deviation:** a condition is read as the tree stands before its level changes, so an `@if @>path` that names content moved up by an earlier `@if` at the same level no longer sees it there (TB resolved one condition at a time).
    - Loading a skin again starts from an empty skin (the state lists of elements were appended to on every load, so children and overlays painted once per load).
    - `mm` converts at `Config::dpi` before a skin is loaded and with a skin that has no `description` (it used 96).

66. **TrueType crate:**
    - A `COLR` glyph has a work limit: at most 256 layers, and layers times box area at most 32M pixel steps (1024 layers over a 2000 x 2000 box took 20 s); boxes whose edges are beyond 10^9 pixels are refused (they saturated the casts and overflowed a negation).
    - `CBLC` lookups look at no more than 1024 strikes and 65,536 index subtable records per glyph (strikes sharing one large array made it quadratic), `sbix` at 1024 strikes.
    - `dotsection` (`12 0`, deprecated) is ignored as TN #5177 says, instead of ending the glyph.
    - The quadratic fallback for cubics splits into up to 64 pieces (16 did not keep the stated tolerance on strongly bent curves).
    - `TtfFace::has_glyph` is false for a glyph of a font without outlines that has nothing to draw (a bitmap font without the `png` feature), so fallback goes on to the next font.
    - Palette colors are read with one bounds-checked read (an addition before the check could overflow on 32-bit targets); doc fixes.

67. **Fonts and rendering:**
    - `Ui::add_font_fallback` tells every widget, also those with a font of their own (`invoke_font_changed` skips those, as TB's did, which is right for `set_font` but not here), and an edit field reformats on `on_font_changed` even when its font is the same.
    - A background font (shadow, glow) gets the fallbacks of the font it is behind: `add_fallback` adds them to the backgrounds of the font's faces, `set_background_font` copies the font's list. It drew stand-ins behind fallback glyphs, shifting the rest.
    - **`Ui::destroy_bitmaps(renderer)`** destroys every bitmap of the UI (skin atlas, glyph cache, images) on a live renderer; `renderer_lost` is for real context loss only (it forgets them). The demo's "test context lost" leaked every page on each press; it now asks the host to destroy them (`Demo::before_paint`).
    - The soft renderer's counters wrap, and its texel mapping works in 128 bits (quads near the i32 limits overflowed in debug builds).
    - `turbo-ferret-fontgen` refuses fonts whose glyphs come out in color (`Error::ColorGlyph`; it wrote RGBA rows as coverage), reads OpenType (CFF) fonts, and says so.
    - **Deviation (recorded now, made at M3):** the glyph cache never drops single glyphs while drawing. Between frames, if it holds more than its page limit (2), it is cleared and the next frame renders what it uses again; if one frame needs more, the limit is raised to fit (TB dropped the least recently used glyphs of its one page while drawing). See `font/cache.rs`.

68. **Widgets:** `SelectDropdown::set_source` with the source it has keeps the selection (as TB and `SelectList`); the dropdown measures as its button does (an empty one was too large before its first update); slider and scroll bar ignore NaN limits (`clamp` panicked) and NaN values (they stuck); wheel deltas from the host are multiplied in f64 or saturating (scroll bar, scroll container, layout overflow, edit field); the resizer's drag saturates.

69. **Tree, dispatch and timing:**
    - **A busy widget hears `on_focus_changed` and `on_window_active_changed` when its hook returns** (if still true), through `when_free`: a window activated while it was busy kept an inactive title bar, and a widget that focused itself from its own hook never heard `focus = true` (extends deviation 47).
    - **Removal notifies once:** `on_removed` is called at most once per widget (a node flag), and a widget removed again from one of its own removal notifications (dying from `on_removed`) is not removed a second time (a list of removals under way). A parent that removed itself from `on_child_removed` made its child hear `on_removed` twice; a widget that died from `on_removed` made both it and its parent hear twice.
    - **Scroll power is capped at 8** (TB had no cap: after a few hundred quick flicks it was infinite, the speed of an axis that did not move became NaN, and the scroll never ended), and a speed that is not finite is 0.
    - `animate` treats the three rect forms as one property, so the last call wins (a delta animation and a plain one both ran).
    - Saturating arithmetic on host values in the scroller's timers, pan detection, `default_arrange`, rect animations (interpolated in f64), `Config::for_dpi`, `Rect::union`/`move_in`/`center_in`, `Edges` sums and the debug highlights.
    - `math::round` rounds from the fraction (0.49999997 gave 1, odd integers above 2^23 went up by one), `sqrt` handles subnormals, `powi` takes `i32::MIN`.

70. **Text editing** (several of these were TB's behaviour too):
    - **A position between the `\r` and `\n` of a CRLF is read as before the break** (`select`, `select_global`, global offsets): a selection starting there kept the `\r` when deleted, left the lines below at their old height, and typing over it put the text on the wrong side of the CR. Multi-block removals restack the blocks below.
    - Enter over a selection decides whether it is at the open end after removing the selection (TB before: Enter over a selection reaching the end put the caret before the new break).
    - Lone CRs become LF in `set_text` too (deviation 54 did it in `insert_text` only), so undo restores what was there.
    - A wrapped line that is not cut is as wide as all of it (TB took the width at its last break point, so right-aligned text ending in a closing quote ran past the edge, and an adapt-to-content field was too narrow).
    - An adapt-to-content field with no width yet measures with a trial layout also when not wrapping (centred and right-aligned fields measured 0 wide and never got a width).
    - A click at the start of a wrapped line shows the caret there also when the offset did not change; a point below the last line counts as on it, so Down on the last line keeps the column instead of jumping into the line; the arrow keys step over embedded content (style tags) whole; password fields draw nothing for line breaks.
    - Tests: `review_edit_2.rs`, and `review_edit_fuzz_2.rs` (the randomized test with more operations, CRLF-interior selections and lone CRs).

71. **miniquad crate and demo:**
    - The GL renderer leaves its white texture bound after each submission: miniquad 0.4.11's `delete_texture` leaves the name in its binding cache, so a bitmap deleted while cached, followed by a new texture with the freed name, had its storage go to another texture and drew black (from reading miniquad's source; not observable headless). `MiniquadClipboard` cuts text at a NUL (miniquad panics on one on the web and Android). `InputAdapter::set_pointer` notes the position for a host that handles a move itself. Limits that stay are in the crate's README.
    - The demo: the animations window uses its curve, duration and fade controls; Esc closes a demo window as its close button does (the main window asks first); the delayed buttons go to the window that asked; the first windows open without animation and the main window has TB's 0.97 opacity; "test context lost" destroys the bitmaps (67). **Not changed:** TB drew the frame counter over everything; here it is a child of the root under the windows (raising it every frame would break code that takes the root's last child as the newest window).

### For patter (2026-12-04)

What patter, the terminal that uses Turbo Ferret for its popups, worked around (its `tf-updates.md`: U-1 to U-5, U-8, U-9, T-6, T-7). Its T-8 (emoji ligatures, which patter reads itself) is not taken: patter's own code works, and moving it would be churn.

72. **A popup at a point stays in the root** (patter, its U-9): `PopupAlignment::at(p, Bottom)` put a popup with room neither below nor above at `p.y - h`, above the root, its top cut off (a context menu opened low in a terminal). It now goes against the edge of the side asked for (`Bottom`: the root's bottom; `Top`: its top), and every alignment keeps it vertically in the root. Test: `m6_lists.rs` `popup_alignment_keeps_the_popup_in_the_root`.
73. **A message window as wide as its text; its own buttons** (patter, its U-3 and U-4): TB sized the window from the text field's default width, so every line over about 180 pixels wrapped; the text is now as wide as its widest line laid out without wrapping (`EditField::unwrapped_width`) or the title, up to 9/10 of the root with the window's frame. `Ui::fit_message(win)` fits an open one again (after the root was resized). TB's buttons are fixed sets labelled by language strings every window shares; `Ui::show_message_with` takes buttons of its own (`MessageButton`: id and label; the window answers with the id), so a window can have "Close" and "Copy" without rewriting `TBMessageWindow.ok` first. `MessageButtons::ids` names TB's sets. Tests: `m6_lists.rs` `message_window_fits_its_text_and_has_its_own_buttons`, `m7_edit_field.rs` `message_window_grows_to_show_its_text` (its text made longer: at the new width the old one fitted); golden `message_window` (the text on wider lines).
74. **The keys that scroll scroll a message** (patter, its U-8): the focus is on a button, so nothing scrolled a message taller than its window. Up, Down, Page Up, Page Down, Home and End scroll its text now (`MessageWindow::text_field` names the field). Test: `m6_lists.rs` `message_window_text_scrolls_by_keys`.
75. **Disabled items and shortcuts in lists and menus** (patter, its U-1): `SelectItemSource::item_disabled` (dimmed, skipped by the arrow keys, a click does nothing) and `item_shortcut` (a key shown dimmed at the right of the row, two characters' height from the text at least), both with defaults; `StringItem` has `disabled` and `shortcut` (and builders), shown by the default item widget (`SelectItemWidget`). Golden `menu_shortcuts`; test `m6_lists.rs` `menu_takes_the_keys_and_skips_disabled_items`.
76. **A menu has the keys** (patter, its U-2): TB's menu list is not focusable (a click in it would move the focus out of the popup), so its keys never came and hosts forwarded them. `show_menu` gives the menu window the focus; its arrows, Home and End move in the list, Enter chooses (or opens a sub menu), Escape closes. A dropdown opens its menu with `show_menu_window` and keeps the focus (it forwards, as in TB). Same test as 75.
77. **Fonts over shared bytes; fonts given, not loaded; English names first** (patter, its T-6 and T-7): a `Font` kept its own `Vec<u8>` of the whole file, so each face of a collection, and the application's own copy, was another copy (patter held Apple Color Emoji, 188 MB, more than once). `Font::parse_shared` takes `SharedBytes` (`Arc<dyn AsRef<[u8]> + Send + Sync>`): one buffer for every face, or a mapping of the file made by the application (the crate stays without `unsafe`); `parse_index` wraps it, `shared_data` hands the bytes on. TB's font manager always loads a font's file: `FontBackend::open_known` (default `None`) lets a backend open a font it holds already, asked before the file is loaded, and `TtfBackend::add_font(path, font)` gives it one (any face of a `.ttc`, over shared bytes). `Font::name` prefers English on any platform over other languages on a better one (Apple's Al Tarikh has only Arabic Windows names: its family was not findable by its English name). Tests: `collection.rs` `faces_share_their_bytes_and_open_without_a_file`, `info.rs` `the_best_name_record_is_used`.
78. **A popup stays in the root sideways too** (after 72): TB kept a popup in the root horizontally only at a point aligned below or above. Below or above a target near the root's side it went past that side, and beside a target or point with room on neither side it went to `x - w`, out of the root. Left and Right now work as Top and Bottom do (the side asked for, else the other, else against the edge of the side asked for), every popup is clamped into the root both ways, and none is wider than the root (`expand_to_target_width` with a target wider than the root made it so). Test: `m6_lists.rs` `popup_alignment_keeps_the_popup_in_the_root_sideways`.
79. **A word wider than its line is broken** (wrapping fields; found with patter's message windows, whose font errors name long files): TB broke lines only at allowed break points, so a word with none (a hash, a long name) stayed whole and ran out of the field sideways, where it was cut off. Now, when a word overflows a line with no break point before it, it goes to a line of its own first (a break point before it is taken as before) and is broken at the last character that fits; an empty line takes one character at least. As a browser's `overflow-wrap: break-word`. The pieces are fragments marked `joined` (no break point between them), merged at the start of the next layout; the rest of the word is cut at once into the pieces that fit the lines after (each line's fit found by doubling then halving: a word of n characters costs about n log k for k a line), and the layout takes fragments from a stack of those still to place, where the pieces go, so nothing is inserted in the middle. Wrapped lines no longer take the first line's indentation (TB's: its leading spaces, tabs and list points) when it would leave less than half of the line: a rule of dashes is all list point, and broken it went one dash a line, outside the field. Without wrapping nothing changes. TB's own `multiline_overflow_1` (ported) now expects the break. Tests: `m7_style_edit.rs` `a_word_wider_than_the_line_is_broken`, golden `message_window_long_word`.

#### Review (2026-12-04, of 78 and 79)

An independent reader attacked both with a differential fuzzer (every edit operation, alignments, styling, password, widths 0 to 400, the layout after merging pieces against one from scratch) and a probe of `aligned_rect` (20,000 cases, roots, targets and offsets in and out of the root): both held. Two findings, each fixed with its failing test in `review_78_79.rs`:
- **A long word was laid out in quadratic time**: each line that broke a piece inserted a fragment before the rest of the word's pieces (200,000 characters at one a line: 2 s a layout). Now the rest is cut once.
- **Indentation as wide as the line**: a rule of dashes wider than the field went one dash a line at x = 100 in a field 100 wide (20 lines blank to the user); a word after spaces wider than the field likewise. The indentation that leaves less than half the line is not used.

A second pass over the fix (the same differential fuzzer with characters of different widths, and 200,000 lines checked against a greedy reference: no mismatch) found the same fault one level up: **many words wider than the line** were each inserted into the middle of the block's fragments (40,000 hashes in one paragraph: 1.9 s a layout, against 14 ms before 79). The layout now takes the fragments from a stack of those not on a line yet, and a broken word's pieces go on that stack. Test in `review_78_79_2.rs`.

Not changed: a combining mark is split from its base only with a font giving it an advance; kerning between pieces on one line (Turbo Ferret does not kern); a single character wider than what an indentation of half the line leaves overflows, as in TB. A third pass found nothing (the stack's layout equal to the index loop's on 20,000 cases, fragment by fragment; every case linear: 80,000 hashes in 62 ms). Its nit, left: a block of 200,000 short words lays out in 18 ms against 12 (the fragments are moved a few more times).

Documented, not changed (patter's U-5): a widget listener hears only events whose original target is its widget, not events bubbling through it (`add_widget_listener`'s docs, the codebase guide's "Events").

#### Review (2026-12-04, of 72 to 77)

An independent reader went over 72 to 77 and confirmed nine findings with failing tests; all are fixed, each with its test in `review_2026_12_04.rs` (and `info.rs`):
- **The focus a menu took is given back** when it closes (76): `show_menu` keeps what had it, and the menu's `on_die` gives it back if nothing else took it since. It was lost for good (a target under the root) or until the fade ended (in a window).
- **Escape in a sub menu closes it alone**: the sub menu gives the keys back to its menu, and a window removed **does not activate the window under it when the focus is elsewhere already** (`ui/ops.rs`, not in TB: the application window took the focus back from the menu, which then closed).
- **Enter in a sub menu answers as a click does**: from the topmost menu's list, with the top menu's id, closing both (it answered as the sub menu and left the top one open).
- **Keys given to the menu stay there**: an arrow at the end of the list, a letter, Tab no longer bubble to the target (a terminal behind the menu got them). Escape still closes it.
- **A click on a disabled item says nothing**: the list's layout, hit under it, sent a bare `Click` to the target.
- **`unwrapped_width` keeps the scroll position**, and `fit_message` puts the text's back after fitting (a message read to its end jumped up on a refit).
- **A message is measured in its own font**: fitted after it is attached, and `attach` tells a subtree whose inherited font changed (`invoke_font_changed`; not in TB: a widget built off the tree kept the default font its fields took when added). Message scrolling and the item's shortcut gap use the widget's font too.
- **A message keeps its widest line clear of its scroll bar** (found with patter's Help): a multi line field shows the bar whether its text scrolls or not, and the fit now adds its width to the text's (a skin with a scroll bar of some width ate the line's end).
- **`Font::name`: language ids from 0x8000 are not English** (they name language tags), and **`TtfBackend::add_font` drops a copy `open` cached** for the path.
- Also: `FontBackend` for `Rc<B>`, so a host can keep a backend it added and give it fonts later (patter's fallbacks, added when first needed).

`m7_edit_field.rs` `message_window_grows_to_show_its_text` is back at its first length: measured in the root's font, it no longer needs a longer text.

Not changed, on purpose:
- `turbo-ferret-ttf` uses `alloc::sync::Arc` (shared bytes, 77): targets without atomic pointers (thumbv6m, riscv32i) cannot build it. The core and the soft renderer can; CI builds thumbv7em. Steve, 2026-12-04: a device that small would pre-process its fonts (`turbo-ferret-fontgen`) and ship only bitmap fonts, as TB was built for, so the TrueType crate need not run there.

Popups past the root's sides and words wider than a line, left as in TB at first, were taken up the same day as bugs (deviations 78 and 79).

### Review (2026-11-17)

After M8 the whole code base was reviewed by six independent readers, one per area (core tree and dispatch; resources, layout and skin; rendering and backends; widgets; text editing; the M8 code), each asked to confirm its findings with failing tests. They reported 65 findings; all but the ones listed below are fixed, and their tests are in the suite (`tests/review_*.rs` in the core, `tests/review.rs` in the TrueType crate and the font tool, `tests/input_quirks.rs` in the miniquad crate), including a re-entrancy fuzzer for the core and a randomized test of `StyleEdit` against a plain `String`. Nothing was found in the renderer, painter, atlas, glyph cache or software renderer.

Not fixed, on purpose:
- Shortcut letters follow key positions (deviation 57).
- Nested scroll containers measure in O(2^depth): each level measures its content under two constraints and the measure cache holds one. 14 levels take 60 ms in a debug build; real UIs nest two or three.
- A `ResNode` tree built by hand through `children` can be made deep enough to overflow the stack when it is dropped; paths through `get_or_create` and files through the parser are limited to 256 levels.
- On Metal, a bitmap updated in the middle of a frame is seen by draws queued earlier in that frame. The core only adds glyphs to a page in the middle of a frame and never changes texels in use (documented on `Renderer::update_bitmap`).

The demo was reviewed against TB's `Demo01.cpp`: its texts now describe Turbo Ferret (the altered resource files are marked in `resources/demo01/NOTICE.txt`), and four things TB's demo did were missing and are added: the layout window's position dropdown and axis button, the mouse as a finger while shift, ctrl or alt is held, the skin reload timing, and the frame counter. The "Tb" icon in the demo skin is TB's artwork and is unchanged.

### Dependencies

- Core: none. Dev-only: `png` (oracle for the PNG decoder tests, and writing golden images).
- `turbo-ferret-soft`: `turbo-ferret` only.
- `turbo-ferret-miniquad`: `miniquad 0.4.11` (also for `MiniquadClipboard`) (decision 9; it only pulls platform system crates: libc, objc-rs, malloc_buf, ndk-sys, winapi). Dev-only: `turbo-ferret-soft`, which the painter example's `--check` mode uses as the reference image (GL output matches it within 1 per channel).
- `turbo-ferret-ttf`: `turbo-ferret` only. Dev-only: `fontdue =0.9.3` (the reference its rasterizer is compared with; pinned because later versions need a newer Rust than 1.86) and `ttf-parser =0.25.1` (the reference for CFF outlines, which fontdue does not read; pinned like it, without default features). Its cargo-fuzz target (`crates/turbo-ferret-ttf/fuzz`, outside the workspace) needs `libfuzzer-sys`.
- `tools/fontgen` (not published): `turbo-ferret`, `turbo-ferret-ttf`, and `png` to write the bitmaps (a build-time tool; apps do not depend on it). Dev-only: `turbo-ferret-soft`.
- `demo` (not published): the core (with `debug`), the soft and miniquad crates, `turbo-ferret-ttf`, plus `miniquad`; dev-only `png` for the headless screenshots. Because the demo turns `debug` on, `cargo test --workspace` tests the core with it; `cargo test -p turbo-ferret` tests it without.


---

## Mutability (decided; the design is in port-design.md sections 7 and 8)

Steve's point is that if the ECS owns the widgets, mutability can be handled *through* it, but there will still be issues. That is right: arena ownership makes every stale reference safe, so what is left is **borrowing and ordering policy**, not memory safety. These are thinking notes for when we pick this back up. They map onto `M-01` to `M-08` in the assessment doc.

### The core conflict (M-01)

A hook runs on node X. To call it, the `Ui` has to borrow X's `behaviour` mutably out of `ui.nodes`, but the hook itself wants `&mut Ui` to read other nodes, change focus, add or remove widgets, post messages and start animations. Rust won't lend both at once.

**Leading idea: take the behaviour out, call it, put it back.**

```rust
// sketch only
fn call_hook<R>(ui: &mut Ui, id: WidgetId, f: impl FnOnce(&mut dyn Widget, &mut Ctx) -> R) -> Option<R> {
    let mut b = ui.nodes.get_mut(id)?.behaviour.take()?;  // None = node gone, or busy (re-entrant)
    let r = f(&mut *b, &mut Ctx { ui, this: id });
    if let Some(node) = ui.nodes.get_mut(id) { node.behaviour = Some(b); } // else: node was removed; drop b
    Some(r)
}
```

Why it fits:

- While X's hook runs, **all of `Ui` is available**, including X's own shared node data (rect, state, layout cache), because only the behaviour box was taken.
- **Nested calls on *other* nodes work naturally**, for example a parent measuring its children (`M-04`) or bubbling up to an ancestor.
- **Self-removal is safe.** If X removes itself, its slot is freed or detached, the put-back sees that the ID no longer resolves, and the behaviour is dropped. This is TB's `Die()` / `delete this` without the danger.
- **Re-entry into the same node becomes visible as "busy"** (`take()` returns `None`) instead of aliasing, or panicking as a `RefCell` would. The policy for that case is still open: skip it, queue it, or treat it as an error.

Known costs:

- Inside its own hook, a widget cannot look *itself* up by type through `ui.get::<T>(self_id)`. It must use `self`. This is easy to document.
- Every hook call pays an `Option` take and restore. That is trivial.
- Value binding (`M-08`) re-enters: A's `CHANGED` pushes the value to B and C, and B's update may read A while A is busy. A likely answer is for the `CHANGED` event to carry the new value, or for the sync to be deferred until A's hook returns.

Alternatives to keep in view: per-node `RefCell` (simpler, but re-entry panics at runtime); splitting `Ui` into `tree` and `services` and passing only `&mut services` plus a restricted tree view to hooks; or giving hooks *only* a command queue.

### Mutating the tree while walking it (M-02, M-03)

TB's semantics: structural changes are **immediate**, and the safe iterators skip removed nodes.

Early leaning, a hybrid approach:

- **Creation and attachment stay immediate.** TB code relies on this. For example, it inflates a resource and immediately calls `GetWidgetByID`, or creates a window and focuses a child in it.
- **Removal splits into "detach now" and "free later":**
  - *Detach now:* take the node out of its parent's `children`, fire `on_remove`, notify listeners, fix up focus, hover and capture, and abort animations. Tree queries are then correct right away.
  - *Free later:* release the arena slots at a safe point (the end of the current top-level dispatch). This matches `Die()`, which already keeps dying widgets around for animations, and it means put-back after self-removal never races with slot reuse.
- **Walks iterate over a snapshot of child IDs** (copied into a reusable scratch buffer per level, to avoid allocating), and skip any ID that no longer resolves or is no longer a child. This reproduces "removed children are skipped". One small difference: children added during a walk aren't visited in that pass, while TB's linked list would visit them if they were appended after the cursor. It is probably harmless, but worth checking against widgets such as the select list, which rebuild their items.
- **Event bubbling** is a loop that calls one hook at a time, so it never nests on the same node. After each call it re-reads `event_destination(cur)`. If the target vanished mid-event, the event counts as handled, as in TB.

### Callbacks and listeners (M-05)

- **Global listeners** (popups watching focus and clicks, the value group, debug tools) become `Vec<Box<dyn UiListener>>` on `Ui`. To call them, `mem::take` the vec, call each one with `&mut Ctx`, then merge it back, keeping any listeners registered during the call. This is the same take-out idea as for widgets.
- **Per-widget listeners** become a sparse table keyed by `WidgetId`, invoked the same way.
- **`TBWidgetSafePointer` disappears**, because a `WidgetId` is already a weak reference.
- **Animations** target a `WidgetId` and write to node data (opacity, rect), not to the behaviour, so they don't conflict with hooks. An update pass does `mem::take` on the animation list. A stale target means the animation is dropped. Completion callbacks (for example "die after fade") go through the deferred-free path.
- **Messages** come from a queue keyed by target ID. Processing pops one message and calls the target's `on_message` through `call_hook`. The handler can post more messages freely, because the queue isn't borrowed during the call.

### Deferred commands

There should be a small command queue on `Ui`, flushed at the end of each top-level entry point (`invoke_pointer_*`, `invoke_key`, `process`, `process_messages`, the animation update):

- **Use it for:** freeing removed subtrees, actions requested during **paint** (which should be read-only for the tree), and possibly z-order changes and focus changes requested mid-walk.
- **Avoid it for** anything TB code expects to see take effect immediately, such as creation, attachment, property sets and `set_focus` outside of paint. Deferring those would change behaviour in ways that are hard to spot.
- **Open question:** should commands be public API (hooks can choose deferred or immediate), or an internal detail?

### Paint (M-06, M-07)

- `paint(&mut self, renderer: &mut impl Renderer)` splits `Ui` into disjoint borrows: nodes read-only, `&mut FontManager` (the glyph cache fills lazily and creates bitmaps through the renderer), `&Skin`, and `&mut renderer`.
- The paint hook could take `&self` behaviour plus a read-only `PaintCtx`, so paint never needs take-out.
- The paint walk passes translation, opacity and clip as parameters, so the renderer stays narrow and state is never left unbalanced (H-17).
- The skin's `is_painting` / `is_getting` recursion guards can become a small visited-set on the stack or a `Cell`. That decision can wait.

### Layout (M-04)

- The layout cache lives in node data, not in the behaviour.
- A parent's measure hook calls `ctx.preferred_size(child, constraints)`, which checks the child's cache and otherwise calls the child's hook through `call_hook`. That is a nested call on a *different* node, so the take-out approach handles it.
- Invalidation walks `parent` IDs upward. That is plain data access, with no hooks involved, except `TBLayout`'s override, which could become a flag on the node.

### Questions to put to Steve when we resume

1. Is the take-out / put-back hook model acceptable as the default, with "busy" re-entry handled by a stated policy?
   - **Steve (2026-11-17):** Take-out/put-back will be needed for some operations. He asked whether callbacks should always receive the widget already taken out, or only receive the widget's ID and take it themselves when needed.
   - **Decision:** use both, split by the kind of callback.
     - *The widget's own trait hooks* (`on_event`, `on_process`, `on_message`, measure, paint and so on) always get `&mut self` from the framework, plus `ctx`, with `ctx.this()` giving the ID. These hooks exist to work on the widget's own data, and the take is just a pointer swap.
     - *External callbacks* (global and per-widget listeners, app event handlers, animations, value-group listeners) get a `WidgetId` plus `&mut Ctx`. They read and write node data directly (rect, opacity, state, id, type), with no take needed, and they reach the behaviour only through a scoped `ctx.with_widget::<T>(id, |w, ctx| ..)` that does the take and put-back internally.
     - Callbacks like that exist in TB: popups only check ancestry, the animation manager checks the widget type and sets opacity or rect, the safe pointer disappears, and focus and add/remove listeners mostly read IDs and node state.
     - **Accepted by Steve (2026-11-17).**
     - "Busy" policy (accepted): a call that tries to take a widget that is already out returns `None` (not handled) and logs a warning in debug builds.
2. Should removal be "detach immediately, free at a safe point"?
   - **Steve (2026-11-17): tentatively yes.** It "seems reasonable at this point". Working assumption: removing a widget takes it out of the tree right away (parent's children, focus, hover and capture fixed up, `on_remove` and listeners fired, and public lookups of its ID fail from then on), and the arena slot is freed at the end of the current top-level call. Revisit if it causes trouble.
3. Should paint be read-only for the tree, with any changes requested during paint deferred?
   - **Steve (2026-11-17): try read-only first**, but don't overcomplicate. Plan: the paint hook gets `&self` and a read-only view of the tree. Allowed exceptions are requesting a repaint (a flag) and the font glyph cache filling lazily (`&mut FontManager` is passed separately). If real widgets need more than that during paint, relax the rule rather than building machinery around it.
4. Should the command queue be public or internal?
   - **Steve (2026-11-17):** Why would it be public? A proper API is better.
   - **Decision: internal.** The only reason to expose it was to let callers choose "do this later" over "do this now". Normal `ctx` API methods (`remove`, `die`, `set_focus`, `add_child` and so on) cover that: the framework decides internally which ones apply immediately and which are queued (for example, anything requested during paint, and freeing removed slots).
5. Should `CHANGED` events carry their value, so that value binding needs no read-back from a busy widget?
   - **Steve (2026-11-17): yes, unless values are huge.**
   - **Decision (accepted by Steve, 2026-11-17):** in practice only text is ever large (a multi-line edit field bound with `connection:`); the others are ints, floats and short strings. The event carries `value: Option<TbValue>`, and the widget fills it in only when it has a value connection. Strings are shared (`Rc<str>`), so passing the event along costs a refcount bump, not a copy. This is no worse than TB, which already copies the whole text on every change of a connected field.

## Service traits (no_std core, std defaults)

These were the first thoughts on what sits behind traits. The refined proposal is in port-design.md section 17 (Clock and timer wake-up become plain data there). Each trait has a std default implementation behind the `std` feature, and any of them can be swapped out.

| Service | TB origin | Std default | Without std |
|---|---|---|---|
| **Clock** (`now_ms`) | `TBSystem::GetTimeMS` | `std::time::Instant` | Host provides a tick source |
| **Timer wake-up** (when to call `process_messages` next) | `TBSystem::RescheduleTimer` | No-op; the host polls a "next fire time" query | Same |
| **Resource loader** (bytes for a path, relative paths for `@file`) | `TBFile` | `std::fs` | Embedded assets (`include_bytes!` tables), flash and so on |
| **Image decoder** (bytes → RGBA) | `TBImageLoader` | Hand-rolled PNG decoder behind the `png` feature (decision 11) | Host decoder, or images pre-converted at build time |
| **Font rasteriser** (one per font type) | `TBFontRenderer` | TB's bitmap-font format, built in and already `no_std`; TrueType through an optional `no_std` crate (`fontdue` or `ttf-parser`) | Same, since both work without std |
| **Clipboard** | `TBClipboard` | In-memory clipboard (needs no std); OS clipboards come from the host or platform crates | In-memory |
| **Log / debug output** | `TBDebugOut` | stderr | Host sink, or nothing |
| **Platform metrics** (DPI, long-click delay, pan threshold, pixels per line) | Other `TBSystem` methods | A plain config struct with TB's defaults | Same (no trait needed) |

These are **not services**, just internal choices: the hash map (`BTreeMap`, `hashbrown` or a small `u32`-keyed map), float math (`libm` or a few helpers), and string formatting (`alloc::format!`). The **renderer** is already a host-implemented trait passed in at paint time, so it has no std question.

## File index (`design/`)

- `turbobadger-architecture.md`: the C++ architecture breakdown and Rust hazard catalogue (H-01 to H-22).
- `ecs-widget-storage-assessment.md`: the ECS versus arena assessment, verdict, `no_std` costs and mutability questions (M-01 to M-08).
- `port-design.md`: the full port design (crates, types, traits, flows, milestones). Implementation follows this.
- `decisions-and-status.md`: this file. Decisions, open items and mutability notes.
- `codebase-guide.md`: how the code is put together, recipes for common changes, the traps, and what has been run on which platform. For whoever (human or agent) works on the code next; `CLAUDE.md` in the repo root is the short version that agents load first.
