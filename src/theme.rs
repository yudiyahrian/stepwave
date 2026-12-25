//! The look: snacks from the market, threaded on strings over a banana leaf.

use egui::{
    Align2, Color32, Context, CursorIcon, EventFilter, FontData, FontDefinitions, FontFamily, FontId, Key, Modifiers,
    Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, Visuals, WidgetInfo, vec2,
};
use std::sync::Arc;
use stepwave_engine::song::Track;

pub const LEAF: Color32 = Color32::from_rgb(0x1C, 0x60, 0x3A);
pub const LEAF_LIGHT: Color32 = Color32::from_rgb(0x23, 0x6C, 0x43);
pub const LEAF_DARK: Color32 = Color32::from_rgb(0x13, 0x47, 0x2A);
pub const SHADE: Color32 = Color32::from_rgb(0x0C, 0x33, 0x1D);
pub const COCONUT: Color32 = Color32::from_rgb(0xFF, 0xF6, 0xE4);
pub const SOFT: Color32 = Color32::from_rgb(0xC6, 0xDE, 0xB4);
pub const INK: Color32 = Color32::from_rgb(0x10, 0x2B, 0x1A);
pub const SYRUP: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x3F);

/// Every instrument is another snack.
pub const fn candy(track: Track) -> Color32 {
    match track {
        Track::Kick => Color32::from_rgb(0xFF, 0x8F, 0xBE),
        Track::Snare => Color32::from_rgb(0xFF, 0x7A, 0x63),
        Track::Clap => Color32::from_rgb(0xCD, 0xAB, 0xFF),
        Track::Hat => Color32::from_rgb(0xD3, 0xEF, 0x6B),
        Track::Bass => Color32::from_rgb(0x8C, 0xD9, 0xF5),
        Track::Chords => Color32::from_rgb(0xFF, 0xE4, 0x7A),
        Track::Saron => Color32::from_rgb(0xF6, 0xAD, 0x45),
    }
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn fat(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("fat".into()))
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, family: FontFamily, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        fonts.families.entry(family).or_default().push(name.to_owned());
    };
    let medium = include_bytes!("../assets/fonts/Gabarito-Medium.ttf");
    let bold = include_bytes!("../assets/fonts/Gabarito-ExtraBold.ttf");
    let fat = include_bytes!("../assets/fonts/BagelFatOne-Regular.ttf");
    add("Gabarito", FontFamily::Proportional, medium);
    add("Gabarito", FontFamily::Monospace, medium);
    add("Gabarito Bold", FontFamily::Name("bold".into()), bold);
    add("Bagel Fat One", FontFamily::Name("fat".into()), fat);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    let mut visuals = Visuals::dark();
    visuals.panel_fill = LEAF;
    visuals.window_fill = SHADE;
    visuals.window_stroke = Stroke::NONE;
    visuals.override_text_color = Some(COCONUT);
    ctx.set_visuals(visuals);
}

/// Takes pieces off a rectangle.
pub trait Cut {
    fn cut_top(&mut self, height: f32) -> Rect;
    fn cut_bottom(&mut self, height: f32) -> Rect;
    fn cut_left(&mut self, width: f32) -> Rect;
    fn cut_right(&mut self, width: f32) -> Rect;
    /// Next to each other, with this much space between them.
    fn columns(self, count: usize, gap: f32) -> impl Iterator<Item = Rect>;
}

impl Cut for Rect {
    fn cut_top(&mut self, height: f32) -> Rect {
        let (piece, rest) = self.split_top_bottom_at_y(self.top() + height);
        *self = rest;
        piece
    }

    fn cut_bottom(&mut self, height: f32) -> Rect {
        let (rest, piece) = self.split_top_bottom_at_y(self.bottom() - height);
        *self = rest;
        piece
    }

    fn cut_left(&mut self, width: f32) -> Rect {
        let (piece, rest) = self.split_left_right_at_x(self.left() + width);
        *self = rest;
        piece
    }

    fn cut_right(&mut self, width: f32) -> Rect {
        let (rest, piece) = self.split_left_right_at_x(self.right() - width);
        *self = rest;
        piece
    }

    fn columns(self, count: usize, gap: f32) -> impl Iterator<Item = Rect> {
        let width = (self.width() - gap * (count - 1) as f32) / count as f32;
        (0..count).map(move |n| {
            let at = self.min + vec2(n as f32 * (width + gap), 0.0);
            Rect::from_min_size(at, vec2(width, self.height()))
        })
    }
}

/// How a button should look.
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Plain,
    Chosen(Color32),
    /// The one that matters most.
    Main,
    /// Cannot be used right now.
    Off,
}

impl Look {
    pub const fn chosen_if(chosen: bool) -> Self {
        if chosen { Self::Chosen(COCONUT) } else { Self::Plain }
    }

    pub const fn on_if(can: bool) -> Self {
        if can { Self::Plain } else { Self::Off }
    }
}

fn focus_ring(ui: &Ui, response: &Response, rect: Rect, radius: f32) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.5), radius + 2.0, Stroke::new(2.0, COCONUT), StrokeKind::Outside);
    }
}

pub fn button(ui: &Ui, rect: Rect, text: &str, look: Look) -> Response {
    let on = look != Look::Off;
    let sense = if on { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, ui.scope_id().with(("button", text)), sense);
    response.widget_info(|| WidgetInfo::selected(Role::Button, on, matches!(look, Look::Chosen(_)), text));
    let (fill, ink) = match look {
        Look::Chosen(color) => (color, INK),
        Look::Main if response.hovered() => (Color32::from_rgb(0xFF, 0xE2, 0x7D), INK),
        Look::Main => (SYRUP, INK),
        Look::Plain if response.hovered() => (Color32::from_rgb(0x2F, 0x82, 0x52), COCONUT),
        Look::Plain => (LEAF_DARK, COCONUT),
        Look::Off => (Color32::from_rgb(0x18, 0x53, 0x32), Color32::from_rgb(0x7E, 0xAB, 0x86)),
    };
    let radius = (rect.height() / 2.0).min(12.0);
    ui.painter().rect_filled(rect, radius, fill);
    focus_ring(ui, &response, rect, radius);
    let font = if look == Look::Main { bold(18.0) } else { body(16.0) };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, ink);
    if on { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

/// Something that goes from one number to another.
#[derive(Clone, Copy)]
pub struct Dial<'a> {
    /// What it is called, also for people who cannot see it.
    pub name: &'a str,
    pub label: &'a str,
    pub range: (u8, u8),
    pub color: Color32,
}

/// What somebody did with a [`Dial`].
#[derive(Clone, Copy)]
pub struct Turn {
    pub value: u8,
    /// The first change of this turn, so the place to come back to when it is undone.
    pub first: bool,
}

impl Dial<'_> {
    /// Moves the value with the pointer or the arrow keys. `reach` is the way in points from one
    /// end to the other.
    fn turn(self, ui: &Ui, rect: Rect, value: u8, reach: f32, up_and_down: bool) -> (Response, Option<Turn>) {
        let response = ui.interact(rect, ui.scope_id().with(("dial", self.name)), Sense::drag());
        response.widget_info(|| WidgetInfo::slider(true, f64::from(value), self.name));
        let range = (f32::from(self.range.0), f32::from(self.range.1));
        let mut wanted = None;
        if response.drag_started() {
            ui.data_mut(|data| data.insert_temp(response.id, (value, false)));
        }
        let way = ui.input(|input| Some(input.pointer.interact_pos()? - input.pointer.press_origin()?));
        if let Some(way) = way.filter(|_| response.dragged()) {
            let (start, moved): (u8, bool) = ui.data(|data| data.get_temp(response.id)).unwrap_or((value, true));
            let way = if up_and_down { way.x - way.y } else { way.x };
            let goal = f32::from(start) + way / reach * (range.1 - range.0);
            let goal = goal.round().clamp(range.0, range.1) as u8;
            if goal != value {
                wanted = Some(Turn { value: goal, first: !moved });
                ui.data_mut(|data| data.insert_temp(response.id, (start, true)));
            }
        }
        if response.has_focus() {
            // Otherwise the arrows would move on to the next widget.
            let filter = EventFilter { vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
            let count = |key| ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, key)) as f32;
            let steps = count(Key::ArrowUp) - count(Key::ArrowDown);
            if steps != 0.0 {
                let goal = (f32::from(value) + steps * 5.0).clamp(range.0, range.1) as u8;
                wanted = Some(Turn { value: goal, first: true });
            }
        }
        (response, wanted.filter(|turn| turn.value != value))
    }

    /// A ring with the value in the middle.
    pub fn ring(self, ui: &Ui, rect: Rect, value: u8) -> Option<Turn> {
        let (response, turn) = self.turn(ui, rect, value, 150.0, true);
        let painter = ui.painter();
        let radius = ((rect.height() - 19.0) / 2.0).min(rect.width() / 2.0 - 3.0).min(27.0);
        let width = radius * 0.3;
        let center = rect.center_top() + vec2(0.0, radius + 1.0);
        let part = f32::from(value - self.range.0) / f32::from(self.range.1 - self.range.0);
        let hot = response.hovered() || response.dragged() || response.has_focus();
        arc(painter, center, radius - width / 2.0, 1.0, Stroke::new(width, SHADE));
        arc(painter, center, radius - width / 2.0, part, Stroke::new(width, self.color));
        let ink = if hot { COCONUT } else { SOFT };
        painter.text(center, Align2::CENTER_CENTER, value, bold(radius * 0.68), COCONUT);
        let below = center + vec2(0.0, radius + 9.0);
        painter.text(below, Align2::CENTER_CENTER, self.label, body(14.5), ink);
        focus_ring(ui, &response, rect, 8.0);
        response.on_hover_and_drag_cursor(CursorIcon::ResizeVertical);
        turn
    }

    /// A short line with a bead on it.
    pub fn line(self, ui: &Ui, rect: Rect, value: u8) -> Option<Turn> {
        let bar = rect.shrink2(vec2(8.0, 0.0));
        let (response, turn) = self.turn(ui, rect, value, bar.width(), false);
        let part = f32::from(value - self.range.0) / f32::from(self.range.1 - self.range.0);
        let bead = bar.left_center() + vec2(part * bar.width(), 0.0);
        let painter = ui.painter();
        painter.line_segment([bar.left_center(), bar.right_center()], Stroke::new(4.0, SHADE));
        painter.line_segment([bar.left_center(), bead], Stroke::new(4.0, self.color.gamma_multiply(0.75)));
        let hot = response.hovered() || response.dragged() || response.has_focus();
        painter.circle_filled(bead, if hot { 7.5 } else { 6.0 }, self.color);
        focus_ring(ui, &response, rect.shrink2(vec2(0.0, (rect.height() - 20.0) / 2.0)), 8.0);
        response.on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
        turn
    }
}

/// Three quarters of a circle, open at the bottom. Only this `part` of it is drawn.
fn arc(painter: &Painter, center: Pos2, radius: f32, part: f32, stroke: Stroke) {
    let at = |t: f32| center + radius * egui::Vec2::angled((0.375 + 0.75 * t) * std::f32::consts::TAU);
    let count = (part * 36.0).ceil().max(1.0);
    let points = (0..=count as usize).map(|n| at(n as f32 / count * part)).collect();
    painter.add(Shape::line(points, stroke));
    for end in [0.0, part] {
        painter.circle_filled(at(end), stroke.width / 2.0, stroke.color);
    }
}
