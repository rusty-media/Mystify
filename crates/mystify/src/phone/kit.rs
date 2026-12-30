//! What the pages for phones are put together from: touch areas, rows, chips, fields and sheets.
use super::colors::colors;
use crate::*;
use std::hash::Hash;

/// The space to both sides of a page.
pub const SIDE: f32 = 16.;
/// Nothing that can be pressed is smaller.
pub const TOUCH: f32 = 48.;
/// A row with a cover and two lines.
pub const ROW: f32 = 72.;
pub const COVER: f32 = 56.;

/// A pressed look and a name for `a`. What is on it comes afterwards.
pub fn tap(ui: &mut Ui, key: impl Hash, a: Rect, label: &str, corner: impl Into<Corner>) -> Response {
    let r = row_hit(ui, key, a, label);
    let down = press(ui, &r);
    if down > 0.01 {
        ui.painter().fill(a, corner, colors().pressed.fade(down.min(1.)))
    }
    r
}

/// An icon in the middle of its touch area, whose upper left corner is at `x` and `y` of `a`.
#[allow(clippy::too_many_arguments)]
pub fn sign(ui: &mut Ui, key: impl Hash, a: Rect, x: f32, y: f32, icon: Icon, size: f32, label: &str, color: Color) -> Response {
    let b = sub(a, x, y, TOUCH, TOUCH);
    let r = tap(ui, key, b, label, Corner::Capsule);
    ui.painter().icon(b.center(), size, icon, color);
    r
}

/// A button that says what it does. Returns whether it was pressed.
pub fn button(ui: &mut Ui, key: impl Hash, a: Rect, label: &str, icon: Option<Icon>, primary: bool) -> bool {
    let c = colors();
    let r = row_hit(ui, key, a, label);
    let down = press(ui, &r).clamp(0., 1.);
    let (fill, color) = if primary { (c.accent, c.on_accent) } else { (c.raised, c.text) };
    ui.painter().fill(a, Corner::Capsule, fill.lerp(c.pressed, down * if primary { 0.35 } else { 1. }));
    if !primary {
        ui.painter().stroke(a, Corner::Capsule, 1., c.line)
    }
    let room = a.width() - 32. - if icon.is_some() { 26. } else { 0. };
    let line = clamp(ui, label, 15., Weight::Semibold, room.max(20.), 1);
    let wide = line.size.x + if icon.is_some() { 26. } else { 0. };
    let mut x = a.center().x - wide / 2.;
    if let Some(icon) = icon {
        ui.painter().icon(vec2(x + 9., a.center().y), 18., icon, color);
        x += 26.
    }
    ui.painter().text(vec2(x, a.center().y - line.size.y / 2.), &line, color);
    r.clicked()
}

/// Tells the screen reader which one of several is chosen.
pub fn chosen(ui: &mut Ui, r: &Response, on: bool) {
    ui.ctx.access_describe(r.id, |n| {
        n.selected(on);
    })
}

/// One line of chips that scrolls sideways. Returns the one that was pressed.
pub fn chips(ui: &mut Ui, id: &'static str, labels: &[(&str, bool)]) -> Option<usize> {
    let c = colors();
    let mut pressed = None;
    ScrollArea::horizontal().id(id).height(TOUCH).show(ui, |ui| {
        ui.spacing = 0.;
        ui.space(SIDE);
        for (i, (label, on)) in labels.iter().enumerate() {
            let wide = ui.ctx.measure(label, 14., Weight::Medium).x + 24.;
            let a = ui.allocate(vec2(wide.max(TOUCH), TOUCH));
            ui.space(8.);
            let r = row_hit(ui, (id, i), a, label);
            chosen(ui, &r, *on);
            let down = press(ui, &r).clamp(0., 1.);
            let b = sub(a, 0., 6., a.width(), 36.);
            let (fill, color) = if *on { (c.accent, c.on_accent) } else { (c.raised, c.text) };
            ui.painter().fill(b, Corner::Capsule, fill.lerp(c.pressed, down * if *on { 0.35 } else { 1. }));
            if !on {
                ui.painter().stroke(b, Corner::Capsule, 1., c.line)
            }
            center(ui, b, label, 14., Weight::Medium, color);
            if r.clicked() {
                pressed = Some(i)
            }
        }
        ui.space(SIDE - 8.);
    });
    pressed
}

/// A field as high as a finger needs it.
pub fn field(ui: &mut Ui, key: impl Hash, a: Rect, value: &mut String, hint: &str) -> Response {
    let (height, size) = (ui.ctx.theme.control_height, ui.ctx.theme.body_size);
    ui.ctx.theme.control_height = TOUCH;
    ui.ctx.theme.body_size = 16.;
    let short = fitted(ui, hint, &TextStyle::new(16.), a.width() - 84.);
    let hint_shown = short.as_ref().map_or(hint, |s| s.as_str());
    let r = ui.in_rect(key, a, |ui| ui.add(TextEdit::new(value).search().hint(hint_shown).width(a.width())));
    ui.ctx.access_label(r.id, hint);
    ui.ctx.theme.control_height = height;
    ui.ctx.theme.body_size = size;
    r
}

pub fn caption(ui: &mut Ui, title: &str) {
    ui.space(16.);
    let a = row(ui, 40.);
    text(ui, sub(a, SIDE, 0., a.width() - 2. * SIDE, 40.), title, 20., Weight::Bold, colors().text);
    if let Some(said) = ui.ctx.access_nodes().last().map(|n| n.id) {
        ui.ctx.access_describe(said, |n| n.role = rust_glass::accessibility::Role::Heading)
    }
}

/// Text over as many lines as it needs.
pub fn lines_of(ui: &mut Ui, s: &str, size: f32, color: Color) {
    if s.is_empty() {
        return;
    }
    let l = ui.layout_text(s, &TextStyle::new(size).wrap(ui.available_width() - 2. * SIDE));
    let a = row(ui, l.size.y);
    ui.painter().text(vec2(a.left() + SIDE, a.top()), &l, color);
    speak(ui, a, s)
}

/// What a page says when it has nothing to show, with a way on.
pub fn nothing(ui: &mut Ui, icon: Icon, title: &str, detail: &str, action: Option<&str>) -> bool {
    let c = colors();
    ui.space(40.);
    let a = row(ui, 44.);
    ui.painter().icon(a.center(), 40., icon, c.muted);
    ui.space(12.);
    for (s, size, weight, color) in [(title, 18., Weight::Bold, c.text), (detail, 15., Weight::Regular, c.muted)] {
        let style = TextStyle::new(size).weight(weight).wrap(ui.available_width() - 2. * 32.).align(TextAlign::Center);
        let l = ui.layout_text(s, &style);
        let a = row(ui, l.size.y + 6.);
        ui.painter().text(vec2(a.left() + 32., a.top()), &l, color);
        speak(ui, a, s)
    }
    let Some(label) = action else { return false };
    ui.space(16.);
    let wide = (ui.ctx.measure(label, 15., Weight::Semibold).x + 48.).min(ui.available_width() - 2. * SIDE);
    let a = row(ui, TOUCH);
    button(ui, "way-on", Rect::from_center_size(a.center(), vec2(wide, TOUCH)), label, None, true)
}

/// Draws those of `n` rows that can be seen. The others only take their room.
pub fn lines(ui: &mut Ui, n: usize, height: f32, mut draw: impl FnMut(&mut Ui, usize, Rect)) {
    let a = row(ui, n as f32 * height);
    for i in visible(a.top(), ui.clip, n, height) {
        draw(ui, i, sub(a, 0., i as f32 * height, a.width(), height))
    }
}

impl Desk {
    /// A cover in one draw call, without a shadow or a frame.
    pub(super) fn phone_art(&mut self, ui: &mut Ui, a: Rect, art: &ImageSet, round: bool, fallback: Icon) {
        if !ui.clip.intersects(&a) {
            return;
        }
        let c = colors();
        let size = a.width().max(a.height());
        let corner = if round { Corner::Capsule } else { Corner::Radius((size * 0.06).clamp(6., 12.)) };
        let loaded = self.art.picture(ui.ctx, &self.jobs, art, size, self.extra.artwork);
        let shown = match loaded {
            Some((_, born, _)) if !ui.ctx.theme.reduce_motion => ((ui.ctx.time - born) * 5.5).clamp(0., 1.) as f32,
            Some(_) => 1.,
            None => 0.,
        };
        if shown < 1. {
            ui.painter().fill(a, corner, c.pressed);
            ui.painter().icon(a.center(), size * 0.4, fallback, c.muted.fade(1. - shown));
            if loaded.is_some() {
                ui.ctx.request_repaint()
            }
        }
        if let Some((id, _, aspect)) = loaded {
            // The middle of pictures that are not square.
            let (w, h) = (aspect.max(0.01).recip().min(1.), aspect.clamp(0.01, 1.));
            ui.painter().image(a, corner, id, rect((1. - w) / 2., (1. - h) / 2., w, h), Color::WHITE.fade(shown))
        }
    }

    /// The cover that Spotify draws for Liked Songs.
    pub(super) fn phone_likes_art(&mut self, ui: &mut Ui, a: Rect) {
        ui.painter().gradient(a, (a.width() * 0.06).clamp(6., 12.), Color::hex(0x6d4be0), Color::hex(0xc9b8f5), vec2(1., 1.));
        ui.painter().icon(a.center(), a.width() * 0.43, Icon::Heart, Color::WHITE)
    }
}

/// `a` from one edge of the screen to the other, also behind a camera at the side.
pub fn across(ui: &Ui, a: Rect) -> Rect {
    let screen = ui.ctx.screen;
    Rect { min: vec2(screen.left(), a.top()), max: vec2(screen.right(), a.bottom()) }
}

/// Which of `n` rows below `top` reach into `clip`.
pub fn visible(top: f32, clip: Rect, n: usize, height: f32) -> std::ops::Range<usize> {
    let at = |y: f32| ((y - top) / height).max(0.);
    let first = (at(clip.top()).floor() as usize).min(n);
    let last = (at(clip.bottom()).ceil() as usize).clamp(first, n);
    first..last
}

/// A layer of its own over `a`, which takes all presses meant for what is behind it.
pub fn over<R>(ctx: &mut Context, key: &str, order: Order, a: Rect, draw: impl FnOnce(&mut Ui) -> R) -> R {
    let id = Id::new(("phone", key));
    let layer = ctx.layer(id, order);
    let screen = ctx.screen;
    ctx.interact(id.with("block"), a, screen, layer, Sense::Click);
    let mut ui = Ui::new(ctx, layer, id, a);
    ui.clip = a;
    ui.spacing = 0.;
    draw(&mut ui)
}

#[test]
fn only_rows_in_sight_are_drawn() {
    let clip = rect(0., 100., 360., 500.);
    assert_eq!(visible(100., clip, 1000, 50.), 0..10);
    assert_eq!(visible(-425., clip, 1000, 50.), 10..21);
    assert_eq!(visible(300., clip, 3, 50.), 0..3);
    assert_eq!(visible(700., clip, 9, 50.), 0..0, "below");
    assert_eq!(visible(-900., clip, 9, 50.), 9..9, "above");
}
