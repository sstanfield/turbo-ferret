//! `MessageWindow`: a window with a message and buttons.
//! TB: tb_message_window.cpp (TBMessageWindow, TBMessageWindowSettings)
//!

use alloc::boxed::Box;

use crate::arena::WidgetId;
use crate::event::{Event, EventKind, SpecialKey};
use crate::geom::{Point, Rect};
use crate::id::TbId;
use crate::layout::size::{Gravity, LayoutParams, SizeConstraints};
use crate::layout::stack::{LayoutDistribution, LayoutDistributionPosition, LayoutSize};
use crate::ui::{Ctx, ListenerId, NodeRef, Ui};
use crate::widget::{Axis, DieAction, Widget, Z};

use super::popup::TargetWatcher;
use super::window::{ResizeFit, Window, forward_to_window};
use super::{Button, Dimmer, EditField, Layout, SkinImage};

/// Which buttons a message window has. TB: TB_MSG
#[derive(Copy, Clone, Debug, Eq, PartialEq, Default)]
pub enum MessageButtons {
    #[default]
    Ok,
    OkCancel,
    YesNo,
}

impl MessageButtons {
    /// The ids of the buttons, in order; their labels are the language strings of
    /// the same names.
    pub fn ids(self) -> &'static [TbId] {
        match self {
            MessageButtons::Ok => &[crate::tbid!("TBMessageWindow.ok")],
            MessageButtons::OkCancel => &[crate::tbid!("TBMessageWindow.ok"), crate::tbid!("TBMessageWindow.cancel")],
            MessageButtons::YesNo => &[crate::tbid!("TBMessageWindow.yes"), crate::tbid!("TBMessageWindow.no")],
        }
    }
}

/// A button of a message window with its own id and label, for
/// [`Ui::show_message_with`]: the window answers with `id` as the click's
/// `ref_id`. (Not in TB, whose buttons are fixed sets labelled from the language
/// strings every window shares; deviation 73.)
#[derive(Copy, Clone, Debug)]
pub struct MessageButton<'a> {
    pub id: TbId,
    pub label: &'a str,
}

/// TB: TBMessageWindowSettings
#[derive(Copy, Clone, Debug, Default)]
pub struct MessageSettings {
    pub buttons: MessageButtons,
    /// Skin of an icon next to the message (none by default).
    pub icon_skin: TbId,
    /// Dim the widgets behind the window with a `Dimmer`.
    pub dimmer: bool,
    /// The message has styling tags (`<color #rrggbb>..</color>`).
    pub styling: bool,
}

impl MessageSettings {
    pub fn new(buttons: MessageButtons, icon_skin: TbId) -> MessageSettings {
        MessageSettings { buttons, icon_skin, ..Default::default() }
    }
}

/// A window that shows a message. A click on one of its buttons sends a `Click` with
/// the window's id through the target widget, with the button's id as `ref_id`
/// ("TBMessageWindow.ok", ".cancel", ".yes", ".no", or "TBWindow.close"), and closes
/// the window. It also closes when its target goes away. Show one with
/// [`Ui::show_message`]. The keys that scroll (arrows, Page Up and Down, Home,
/// End) scroll its text when it is taller than the window. TB: TBMessageWindow
pub struct MessageWindow {
    window: Window,
    target: WidgetId,
    dimmer: Option<WidgetId>,
    watcher: Option<ListenerId>,
    /// The field that shows the message.
    text: Option<WidgetId>,
}

impl MessageWindow {
    pub fn new(target: WidgetId) -> MessageWindow {
        MessageWindow { window: Window::default(), target, dimmer: None, watcher: None, text: None }
    }

    pub fn target(&self) -> WidgetId {
        self.target
    }

    /// The edit field that shows the message (read only).
    pub fn text_field(&self) -> Option<WidgetId> {
        self.text
    }

    /// Scrolls the text for a scrolling key; true if `key` is one. (Not in TB:
    /// deviation 74.)
    fn scroll_key(&self, cx: &mut Ctx, key: SpecialKey) -> bool {
        let text = match self.text {
            Some(t) => t,
            None => return false,
        };
        let line = cx.font_height(cx.calculated_font(text)).max(1);
        let page = (cx.rect(text).h - line).max(line);
        let dy = match key {
            SpecialKey::Up => -line,
            SpecialKey::Down => line,
            SpecialKey::PageUp => -page,
            SpecialKey::PageDown => page,
            SpecialKey::Home => i32::MIN / 2,
            SpecialKey::End => i32::MAX / 2,
            _ => return false,
        };
        cx.scroll_by(text, Point::new(0, dy));
        true
    }

    /// Send the click for button `ref_id` through the target, then close.
    fn answer(&mut self, cx: &mut Ctx, ref_id: TbId) {
        let me = cx.this();
        let mut click = Event::new(EventKind::Click, me);
        click.ref_id = ref_id;
        cx.emit(click);
        cx.close_window(me);
    }
}

impl MessageWindow {
    /// Stop watching the target and take the dimmer away.
    /// TB: TBMessageWindow::~TBMessageWindow
    fn release(&mut self, ui: &mut Ui) {
        if let Some(w) = self.watcher.take() {
            ui.remove_listener(w);
        }
        if let Some(d) = self.dimmer.take() {
            ui.remove(d);
        }
    }
}

impl Widget for MessageWindow {
    fn type_name(&self) -> &'static str {
        "MessageWindow"
    }

    /// TB: TBMessageWindow::TBMessageWindow
    fn on_create(&mut self, cx: &mut Ctx) {
        self.window.on_create(cx);
        let me = cx.this();
        let watcher = TargetWatcher { window: me, target: self.target, outside_closes: false };
        self.watcher = Some(cx.add_listener(Box::new(watcher)));
    }

    fn on_removed(&mut self, cx: &mut Ctx) {
        self.release(cx);
    }

    /// Also when the window was removed from inside its own hook (by the handler
    /// of its answer, for example), where `on_removed` is skipped.
    fn on_free(&mut self, ui: &mut Ui) {
        self.release(ui);
    }

    /// TB: TBMessageWindow::GetEventDestination
    fn event_destination(&self, _this: NodeRef<'_>) -> Option<WidgetId> {
        Some(self.target)
    }

    /// TB: TBMessageWindow::OnEvent
    fn on_event(&mut self, cx: &mut Ctx, ev: &Event) -> bool {
        if ev.kind == EventKind::Click && cx.get::<Button>(ev.target).is_some() {
            let id = cx.node(ev.target).map_or(TbId::NONE, |n| n.id());
            self.answer(cx, id);
            return true;
        }
        if ev.kind == EventKind::KeyDown && ev.special == SpecialKey::Esc {
            // As if the close button was clicked.
            self.answer(cx, crate::tbid!("TBWindow.close"));
            return true;
        }
        if ev.kind == EventKind::KeyDown && self.scroll_key(cx, ev.special) {
            return true;
        }
        self.window.on_event(cx, ev)
    }

    /// TB: TBMessageWindow::OnDie
    fn on_die(&mut self, cx: &mut Ctx) -> DieAction {
        if let Some(d) = self.dimmer.filter(|&d| cx.exists(d)) {
            cx.die(d);
        }
        self.window.on_die(cx)
    }

    forward_to_window!(window);
}

impl Ui {
    /// Show a message window for `target`, centered in the root. The answer comes as
    /// a `Click` event with `id` through `target` (see [`MessageWindow`]).
    /// TB: new TBMessageWindow(target, id) + Show
    pub fn show_message(
        &mut self,
        target: WidgetId,
        id: TbId,
        title: &str,
        message: &str,
        settings: &MessageSettings,
    ) -> Option<WidgetId> {
        let labels: alloc::vec::Vec<alloc::string::String> =
            settings.buttons.ids().iter().map(|&b| self.lang().get(b).into_owned()).collect();
        let buttons: alloc::vec::Vec<MessageButton<'_>> = settings
            .buttons
            .ids()
            .iter()
            .zip(&labels)
            .map(|(&id, label)| MessageButton { id, label: label.as_str() })
            .collect();
        self.show_message_with(target, id, title, message, settings, &buttons)
    }

    /// [`show_message`](Ui::show_message) with buttons of its own: their ids and
    /// labels, in order (`settings.buttons` is not used). The first has the focus.
    pub fn show_message_with(
        &mut self,
        target: WidgetId,
        id: TbId,
        title: &str,
        message: &str,
        settings: &MessageSettings,
        buttons: &[MessageButton<'_>],
    ) -> Option<WidgetId> {
        if !self.exists(target) {
            return None;
        }
        let root = self.parent_root(target);
        let win = self.create(MessageWindow::new(target));
        self.set_id(win, id);

        // Icon and text, then the buttons.
        let mut col = Layout::new(Axis::Y);
        col.distribution = LayoutDistribution::Available;
        let col = self.add(win, col);
        self.set_gravity(col, Gravity::ALL);
        // Into the window's padding rect (below the title), as inflation would.
        self.place_child(win, col);
        let mut row = Layout::default();
        row.distribution = LayoutDistribution::Available;
        row.size = LayoutSize::Available;
        let row = self.add(col, row);
        self.set_gravity(row, Gravity::ALL);
        let icon = self.add(row, SkinImage);
        self.set_skin(icon, settings.icon_skin);
        let text = self.add(row, EditField::default());
        self.with_widget::<EditField, _>(text, |e, cx| {
            e.set_multiline(cx, true);
            e.set_read_only(cx, true);
            e.set_styling(cx, settings.styling);
            e.set_text(cx, message);
        });
        self.set_skin(text, TbId::NONE);
        self.set_gravity(text, Gravity::ALL);
        let mut row_of_buttons = Layout::default();
        row_of_buttons.distribution_position = LayoutDistributionPosition::RightBottom;
        let row_of_buttons = self.add(col, row_of_buttons);
        self.set_gravity(row_of_buttons, Gravity::ALL);
        self.set_text(win, title);

        let mut first = None;
        for b in buttons {
            let w = self.add(row_of_buttons, Button::new(b.label));
            self.set_id(w, b.id);
            first.get_or_insert(w);
        }
        if let Some(w) = self.get_mut::<MessageWindow>(win) {
            w.text = Some(text);
        }

        if settings.dimmer {
            let dimmer = self.add(root, Dimmer);
            if let Some(w) = self.get_mut::<MessageWindow>(win) {
                w.dimmer = Some(dimmer);
            }
        }
        // Attached first: the text is measured in the font it will have there.
        self.attach(root, win, Z::Top);
        self.fit_message_in(win, self.rect(root).size());
        if let Some(b) = first {
            self.set_focus(b);
        }
        Some(win)
    }

    /// Sizes and centers message window `win` in its root again: after the root
    /// was resized, say. See [`show_message`](Ui::show_message).
    pub fn fit_message(&mut self, win: WidgetId) {
        let root = self.parent_root(win);
        let size = self.rect(root).size();
        self.fit_message_in(win, size);
    }

    /// The message as wide as its widest line (and the title), up to 9/10 of the
    /// root with the window's frame; as tall as the text then is, up to the root
    /// (the text scrolls). TB sized the window from the text field's default width,
    /// so every line longer than about 180 pixels wrapped (deviation 73).
    fn fit_message_in(&mut self, win: WidgetId, root: crate::geom::Size) {
        let text = match self.get::<MessageWindow>(win).and_then(|w| w.text) {
            Some(t) => t,
            None => return,
        };
        // Fitting lays the text out at other widths on the way: where it was
        // scrolled to is put back at the end.
        let scroll = self.get::<EditField>(text).map(|e| e.style_edit().scroll());
        let title = self.text(win).map_or(0, |t| self.text_width(self.calculated_font(win), t));
        // A character's width to spare: the caret, and rounding.
        let spare = self.text_width(self.calculated_font(text), "M");
        let lines = self.with_widget::<EditField, _>(text, |e, cx| e.unwrapped_width(cx)).unwrap_or(0);
        // The text's scroll bar (a multi line field shows it whether or not the
        // text scrolls) takes its width from the text.
        let bar = self.get::<EditField>(text).and_then(|e| e.scroll_bar_y()).filter(|&b| self.opacity(b) != 0.0);
        let bar = bar.map_or(0, |b| self.preferred_size(b, SizeConstraints::NONE).pref.w);
        let want = lines.max(title) + spare + bar;
        let cap = root.w * 9 / 10;
        let fit = |ui: &mut Ui, w: i32| {
            let lp = LayoutParams { pref_w: Some(w), min_w: Some(w), ..Default::default() };
            ui.set_layout_params(text, Some(lp));
            ui.resize_to_fit_content(win, ResizeFit::Preferred);
        };
        fit(self, want);
        // The window's frame around the text, from preferred sizes (the text's rect
        // is laid out later, and the window is already kept to the root).
        let pref = |ui: &mut Ui, id: WidgetId| ui.preferred_size(id, SizeConstraints::NONE).pref.w;
        let frame = pref(self, win) - pref(self, text);
        if want + frame > cap {
            fit(self, (cap - frame).max(1));
        }
        // Grow by what the text overflows at that width, to show all of it.
        let mut r = self.rect(win);
        r.h += self.get::<EditField>(text).map_or(0, |e| e.overflow_y());
        let bounds = Rect::from_size(root);
        let r = r.center_in(&bounds).move_in(&bounds).clip(&bounds);
        self.set_rect(win, r);
        if let Some(s) = scroll {
            self.scroll_to(text, s);
        }
    }
}
