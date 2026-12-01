//! Review (2026-12): resources, inflation, layout and skin. Each test shows one finding.
use std::time::{Duration, Instant};

use turbo_ferret::res::{Lookup, ResNode};
use turbo_ferret::*;

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

#[derive(Default)]
struct Rec {
    next: u32,
    quads: usize,
}

impl Renderer for Rec {
    fn begin_frame(&mut self, _viewport: Size) {
        self.quads = 0;
    }
    fn end_frame(&mut self) {}
    fn create_bitmap(&mut self, _size: Size, _rgba: &[u8]) -> Option<BitmapId> {
        self.next += 1;
        Some(BitmapId(self.next))
    }
    fn update_bitmap(&mut self, _bitmap: BitmapId, _rgba: &[u8]) {}
    fn destroy_bitmap(&mut self, _bitmap: BitmapId) {}
    fn draw(&mut self, _bitmap: Option<BitmapId>, _clip: Rect, quads: &[Quad]) {
        self.quads += quads.len();
    }
}

/// Serves `extra` files from memory and everything else from the repo's resources.
struct Overlay {
    fs: FsLoader,
    extra: Vec<(String, Vec<u8>)>,
}

impl Overlay {
    fn new(extra: &[(&str, &str)]) -> Overlay {
        let res = format!("{}/../../resources", env!("CARGO_MANIFEST_DIR"));
        Overlay {
            fs: FsLoader::new(res),
            extra: extra.iter().map(|(k, v)| (k.to_string(), v.as_bytes().to_vec())).collect(),
        }
    }
}

impl ResourceLoader for Overlay {
    fn load(&mut self, path: &str) -> Result<std::borrow::Cow<'static, [u8]>, LoadError> {
        if let Some((_, v)) = self.extra.iter().find(|(k, _)| k == path) {
            return Ok(std::borrow::Cow::Owned(v.clone()));
        }
        self.fs.load(path)
    }
}

/// A Ui with the skin `skin` (served as default_skin/evil.tb.txt, so its bitmaps resolve
/// to the default skin's PNGs).
fn skinned(skin: &str) -> Ui {
    let mut ui = Ui::new(Config::default(), Services::with_loader(Overlay::new(&[("default_skin/evil.tb.txt", skin)])));
    ui.services_mut().log = None;
    ui.set_viewport(Size::new(640, 480));
    ui.load_skin("default_skin/evil.tb.txt", None).unwrap();
    ui
}

fn plain() -> Ui {
    let mut ui = Ui::new(Config::default(), Services::with_loader(MemLoader::new()));
    ui.services_mut().log = None;
    ui.set_viewport(Size::new(640, 480));
    ui
}

/// Run `f` on another thread; fail if it takes longer than `limit`.
fn within(limit: Duration, f: impl FnOnce() + Send + 'static) {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        f();
        let _ = tx.send(());
    });
    match rx.recv_timeout(limit) {
        Ok(()) => {}
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("did not finish within {limit:?}"),
        Err(e) => panic!("worker panicked: {e:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// Skin numbers that are not clamped
// ---------------------------------------------------------------------------------------

/// `cut` from a skin file is used unclamped: `cut * 2` in intrinsic_min_width overflows
/// when a widget with that skin is measured.
#[test]
fn skin_huge_cut_measure() {
    let mut ui = skinned("elements\n\tX\n\t\tbitmap button.png\n\t\tcut 2000000000\n");
    let root = ui.root();
    let ids = ui.inflate(root, "TBWidget: skin: X\n").unwrap();
    let ps = ui.preferred_size(ids[0], SizeConstraints::NONE);
    println!("{ps:?}");
}

/// `expand` of i32::MIN: `expand * 2` overflows in the intrinsic sizes when a widget
/// with that skin is measured.
#[test]
fn skin_min_expand_measure() {
    let mut ui = skinned("elements\n\tX\n\t\tbitmap button.png\n\t\tcut 4\n\t\texpand -2147483648\n");
    let root = ui.root();
    let ids = ui.inflate(root, "TBWidget: skin: X\n").unwrap();
    let _ = ui.preferred_size(ids[0], SizeConstraints::NONE);
}

/// `img-position-x` is multiplied by the free width while painting an Image element.
#[test]
fn skin_huge_img_position_paint() {
    let mut ui = skinned("elements\n\tX\n\t\tbitmap button.png\n\t\ttype Image\n\t\timg-position-x 2000000000\n");
    let root = ui.root();
    let ids = ui.inflate(root, "TBWidget: skin: X\n").unwrap();
    ui.set_rect(ids[0], Rect::new(0, 0, 300, 100));
    ui.update();
    let mut r = Rec::default();
    ui.paint(&mut r);
}

/// Skin padding is clamped per edge to MAX_PX, but a widget's max size plus padding is
/// not: a layout of many children whose `max-width` adds up saturates at i32::MAX, and
/// the skin's padding is then added without saturation.
#[test]
fn skin_padding_on_saturated_max() {
    let mut ui = skinned("elements\n\tP\n\t\tpadding 10\n");
    let mut src = String::from("TBLayout: skin: P\n");
    for _ in 0..2200 {
        src.push_str("\tTBWidget\n\t\tlp: max-width: 1000000\n");
    }
    let root = ui.root();
    let ids = ui.inflate(root, &src).unwrap();
    let ps = ui.preferred_size(ids[0], SizeConstraints::NONE);
    println!("{ps:?}");
}

// ---------------------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------------------

/// The stack layout's `used` sum (pass 2 of arrange) does not saturate, unlike the
/// totals of pass 1: enough fixed-size children overflow it.
#[test]
fn layout_arrange_used_overflows() {
    let mut ui = plain();
    let mut src = String::from("TBLayout\n");
    for _ in 0..2200 {
        src.push_str("\tTBWidget\n\t\tlp: width: 1000000\n");
    }
    let root = ui.root();
    let ids = ui.inflate(root, &src).unwrap();
    ui.set_rect(ids[0], Rect::new(0, 0, 600, 400));
    ui.update();
}

/// Negative fixed widths: pass 1 saturates `total_pref` at i32::MIN, and
/// `lr.w - total_pref` (the extra space) then overflows.
#[test]
fn layout_arrange_negative_total_overflows() {
    let mut ui = plain();
    let mut src = String::from("TBLayout\n");
    for _ in 0..2200 {
        src.push_str("\tTBWidget\n\t\tlp: width: -1000000\n");
    }
    let root = ui.root();
    let ids = ui.inflate(root, &src).unwrap();
    ui.set_rect(ids[0], Rect::new(0, 0, 600, 400));
    ui.update();
}

// ---------------------------------------------------------------------------------------
// Inflation: resolved properties
// ---------------------------------------------------------------------------------------

/// `Lookup::resolved_properties` copies every referenced subtree, following references
/// inside it 16 levels deep. Two properties that refer back to their own node double the
/// copy at every level.
#[test]
fn resolved_properties_fan_out() {
    let doc = ResNode::parse_str("TBButton\n\ta @>TBButton\n\tb @>TBButton\n").unwrap();
    let node = doc.child("TBButton").unwrap();
    let is_widget = |n: &str| n.starts_with(|c: char| c.is_ascii_uppercase());
    let t = Instant::now();
    let resolved = Lookup::new(&doc).resolved_properties(node, &is_widget).unwrap();
    fn count(n: &ResNode) -> usize {
        1 + n.children.iter().map(count).sum::<usize>()
    }
    let n = count(&resolved);
    println!("3-line resource -> {n} nodes copied in {:?}", t.elapsed());
    assert!(n < 1000, "{n} nodes");
}

/// The same through `Ui::inflate`, with four self references: 4^16 nodes. Stopped after
/// a few seconds (it would exhaust memory).
#[test]
fn inflate_fan_out_hangs() {
    within(Duration::from_secs(5), || {
        let mut ui = plain();
        let root = ui.root();
        let _ = ui.inflate(root, "TBButton\n\ta @>TBButton\n\tb @>TBButton\n\tc @>TBButton\n\td @>TBButton\n");
    });
}

// ---------------------------------------------------------------------------------------
// Skin painting cost
// ---------------------------------------------------------------------------------------

/// A Tile element is painted one quad per bitmap repeat over the whole (expanded) rect,
/// with no regard for the clip: a small tile on a large widget does not finish.
#[test]
fn tile_on_large_widget() {
    within(Duration::from_secs(5), || {
        let mut ui = skinned("elements\n\tT\n\t\tbitmap item_separator_x.png\n\t\ttype Tile\n");
        let root = ui.root();
        let ids = ui.inflate(root, "TBWidget: skin: T\n").unwrap();
        ui.set_rect(ids[0], Rect::new(0, 0, 1_000_000, 1_000_000));
        ui.update();
        let mut r = Rec::default();
        ui.paint(&mut r);
        println!("{} quads", r.quads);
    });
}

/// Skin `children` are painted recursively along every path without repeats, up to 8
/// deep: elements that list each other as children multiply the work.
#[test]
fn skin_children_fan_out() {
    let n = 12;
    let mut skin = String::from("elements\n");
    for i in 0..n {
        skin.push_str(&format!("\tE{i}\n\t\tbackground-color #ff000010\n\t\tchildren\n"));
        for j in 0..n {
            if j != i {
                skin.push_str(&format!("\t\t\telement E{j}\n"));
            }
        }
    }
    let mut ui = skinned(&skin);
    let root = ui.root();
    let ids = ui.inflate(root, "TBWidget: skin: E0\n").unwrap();
    ui.set_rect(ids[0], Rect::new(0, 0, 100, 100));
    ui.update();
    let mut r = Rec::default();
    let t = Instant::now();
    ui.paint(&mut r);
    println!("{n} elements: {} quads for one widget in {:?}", r.quads, t.elapsed());
    assert!(r.quads < 10_000, "{} quads", r.quads);
}

// ---------------------------------------------------------------------------------------
// Parser cost
// ---------------------------------------------------------------------------------------

/// `@if`/`@else` resolution removes each branch node with `Vec::remove` (and splices a
/// true branch's children in), shifting every node after it: n conditions at one level
/// cost O(n^2). TB used a linked list.
#[test]
fn many_conditions_are_quadratic() {
    let time = |n: usize| {
        let src = "@if 0\n".repeat(n) + "x 1\n";
        let t = Instant::now();
        let node = ResNode::parse_str(&src).unwrap();
        assert_eq!(node.children.len(), 1);
        t.elapsed()
    };
    let small = time(10_000);
    let big = time(100_000);
    println!(
        "10k conditions: {small:?}, 100k conditions: {big:?} (ratio {:.0})",
        big.as_secs_f64() / small.as_secs_f64()
    );
    assert!(big < small * 30, "superlinear: {small:?} -> {big:?}");
}

/// Every shipped resource file parses without warnings (a warning means a line was
/// dropped).
#[test]
fn shipped_resources_parse_cleanly() {
    let dir = format!("{}/../../resources", env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(&dir)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.to_string_lossy().ends_with(".tb.txt") {
                files.push(p);
            }
        }
    }
    let mut bad = Vec::new();
    for f in files {
        let rel = f.strip_prefix(&dir).unwrap().to_string_lossy().into_owned();
        let mut loader = FsLoader::new(&dir);
        let mut ctx = turbo_ferret::res::ParseCtx::new(&rel).with_loader(&mut loader);
        turbo_ferret::res::parse_file(&mut ctx).unwrap();
        for w in ctx.warnings {
            bad.push(format!("{w}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

// ---------------------------------------------------------------------------------------
// Loading a skin again
// ---------------------------------------------------------------------------------------

/// Loading a skin again (deviation 52: a `Skin` "can be loaded again, at another DPI
/// too") patches the existing elements, and the state lists are appended to: every
/// reload adds another copy of each override, child and overlay.
#[test]
fn skin_reload_duplicates_state_lists() {
    let mut ui = Ui::new(Config::for_dpi(96), Services::with_loader(Overlay::new(&[])));
    ui.services_mut().log = None;
    ui.load_skin("default_skin/skin.tb.txt", None).unwrap();
    let lens = |ui: &Ui| {
        let e = ui.skin_data().element(TbId::new("TBSectionHeader")).unwrap();
        (e.overrides.len(), e.children.len(), e.overlays.len())
    };
    let first = lens(&ui);
    ui.load_skin("default_skin/skin.tb.txt", None).unwrap();
    ui.load_skin("default_skin/skin.tb.txt", None).unwrap();
    let third = lens(&ui);
    println!("TBSectionHeader (overrides, children, overlays): first load {first:?}, third load {third:?}");

    // What it does to painting: a section header paints its overlay once per load.
    let paint_quads = |ui: &mut Ui| {
        let root = ui.root();
        let ids = ui.inflate(root, "TBSectionHeader: text: Hi\n").unwrap();
        ui.set_rect(ids[0], Rect::new(0, 0, 200, 30));
        ui.update();
        let mut r = Rec::default();
        ui.paint(&mut r);
        ui.remove(ids[0]);
        ui.update();
        r.quads
    };
    let mut fresh = Ui::new(Config::for_dpi(96), Services::with_loader(Overlay::new(&[])));
    fresh.services_mut().log = None;
    fresh.set_viewport(Size::new(640, 480));
    fresh.load_skin("default_skin/skin.tb.txt", None).unwrap();
    ui.set_viewport(Size::new(640, 480));
    let (a, b) = (paint_quads(&mut fresh), paint_quads(&mut ui));
    println!("quads for one section header: loaded once {a}, loaded three times {b}");
    assert_eq!(first, third);
    assert_eq!(a, b);
}

// ---------------------------------------------------------------------------------------
// DPI
// ---------------------------------------------------------------------------------------

/// `mm` converts with the dimension converter's screen DPI, which is 96 unless a skin
/// with a `description` section was loaded. TB read the system DPI for `mm`.
#[test]
fn mm_ignores_config_dpi_without_skin_description() {
    // No skin.
    let mut ui = Ui::new(Config::for_dpi(192), Services::with_loader(MemLoader::new()));
    ui.services_mut().log = None;
    let root = ui.root();
    let ids = ui.inflate(root, "TBWidget\n\tlp: width: 10mm\n").unwrap();
    let no_skin = ui.preferred_size(ids[0], SizeConstraints::NONE).pref.w;
    // A skin without a description section.
    let mut ui = Ui::new(
        Config::for_dpi(192),
        Services::with_loader(Overlay::new(&[("default_skin/evil.tb.txt", "elements\n\tX\n\t\tpadding 1\n")])),
    );
    ui.services_mut().log = None;
    ui.load_skin("default_skin/evil.tb.txt", None).unwrap();
    let root = ui.root();
    let ids = ui.inflate(root, "TBWidget\n\tlp: width: 10mm\n").unwrap();
    let bare_skin = ui.preferred_size(ids[0], SizeConstraints::NONE).pref.w;
    // A skin with a description.
    let mut ui = Ui::new(Config::for_dpi(192), Services::with_loader(Overlay::new(&[])));
    ui.services_mut().log = None;
    ui.load_skin("default_skin/skin.tb.txt", None).unwrap();
    let root = ui.root();
    let ids = ui.inflate(root, "TBWidget\n\tlp: width: 10mm\n").unwrap();
    let full_skin = ui.preferred_size(ids[0], SizeConstraints::NONE).pref.w;
    println!(
        "10mm at 192 dpi (expected 76): no skin {no_skin}, skin without description {bare_skin}, default skin {full_skin}"
    );
    assert_eq!((no_skin, bare_skin, full_skin), (76, 76, 76));
}
