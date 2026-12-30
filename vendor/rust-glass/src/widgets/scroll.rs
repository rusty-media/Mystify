//! Scroll areas: vertical, horizontal, both, and long lists that lay out
//! only the visible rows.

use std::ops::Range;

use crate::animation::{POINTS, Spring, Tuning};
use crate::color::Color;
use crate::context::{Autoscroll, Cursor, Id, Sense};
use crate::geometry::{Rect, Vec2, vec2};
use crate::material::Corner;
use crate::paint::Feather;
use crate::ui::Ui;
use crate::widgets::press::{rubber_band, unrubber_band};

/// Scrolling with smooth wheel steps, elastic ends and overlay scroll bars.
/// Vertical by default; [`Self::horizontal`] lays the content out in a row
/// and [`Self::both`] scrolls on two axes. `fade` dissolves content at the
/// edges, which keeps floating glass legible without a solid bar behind it.
///
/// Long lists draw only what is visible with [`Self::show_rows`].
pub struct ScrollArea {
    height: Option<f32>,
    width: Option<f32>,
    x: bool,
    y: bool,
    content_width: Option<f32>,
    fade: Feather,
    inset_top: f32,
    inset_bottom: f32,
    bar_inset: f32,
    follow: Option<(f32, bool)>,
    id: &'static str,
}

#[derive(Clone, Copy, Default)]
struct Axis {
    offset: Spring,
    target: f32,
    content: f32,
    grab: f32,
}

#[derive(Clone, Copy, Default)]
struct State {
    axes: [Axis; 2],
    bar: Spring,
    last_move: f64,
    last_pointer: Option<Vec2>,
    view_height: f32,
    /// The offset was set for a layout that is yet to be measured.
    restored: bool,
}

impl Default for ScrollArea {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollArea {
    /// Vertical scrolling.
    pub fn new() -> Self {
        Self {
            height: None,
            width: None,
            x: false,
            y: true,
            content_width: None,
            fade: Feather::default(),
            inset_top: 0.0,
            inset_bottom: 0.0,
            bar_inset: 0.0,
            follow: None,
            id: "scroll",
        }
    }
    /// Horizontal scrolling. Children are placed side by side and centered
    /// on the height of the area. Vertical wheel movement passes to the area
    /// around it; shift with the wheel or a sideways swipe scrolls this one.
    pub fn horizontal() -> Self {
        Self { x: true, y: false, ..Self::new() }
    }
    /// Scrolling on both axes, for content larger than the view both ways.
    /// Children are stacked vertically in a column [`Self::content_width`]
    /// wide, or as wide as they need when that is not set.
    pub fn both() -> Self {
        Self { x: true, ..Self::new() }
    }
    /// Names the area. Needed when one `Ui` holds more than one scroll area.
    pub fn id(mut self, id: &'static str) -> Self {
        self.id = id;
        self
    }
    /// Sets the height. The default is the height left in the layout.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
    /// Follow the bottom of a premeasured vertical log while the reader is
    /// already there. Pass the current content height including insets and
    /// set `jump` for the first history snapshot or an explicit return to end.
    pub fn follow_bottom(mut self, content_height: f32, jump: bool) -> Self {
        self.follow = Some((content_height, jump));
        self
    }
    /// Sets the width. The default is the width left in the layout.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    /// Width of the column the content is laid out in. A vertical area
    /// centers a narrower column and keeps the scroll bar at its own edge, so
    /// a readable column in a wide window still scrolls from the window edge.
    /// For [`Self::both`] it is the width of the content.
    pub fn content_width(mut self, w: f32) -> Self {
        self.content_width = Some(w);
        self
    }
    /// Distance of the scroll bars from the edges of the area, in points.
    /// The default is 4.
    pub fn bar_inset(mut self, inset: f32) -> Self {
        self.bar_inset = inset.max(0.0);
        self
    }
    /// Dissolve content over this distance at the top and bottom.
    pub fn fade(mut self, top: f32, bottom: f32) -> Self {
        self.fade.top = top;
        self.fade.bottom = bottom;
        self
    }
    /// Dissolve content over this distance at the left and right.
    pub fn fade_sides(mut self, left: f32, right: f32) -> Self {
        self.fade.left = left;
        self.fade.right = right;
        self
    }
    /// Space kept free for floating bars. Content scrolls below them.
    pub fn insets(mut self, top: f32, bottom: f32) -> Self {
        self.inset_top = top;
        self.inset_bottom = bottom;
        self
    }

    /// Shows the area with the content drawn by `f`.
    pub fn show<R>(self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        self.show_inner(ui, |ui, _| f(ui))
    }

    /// A vertical list of `count` rows, each `row_height` tall, of which only
    /// the visible ones are laid out. `f` gets the range of rows to draw and
    /// must give each row exactly `row_height`.
    ///
    /// ```
    /// # use rust_glass::prelude::*;
    /// # fn f(ui: &mut Ui, names: &[String]) {
    /// ScrollArea::new().height(300.0).show_rows(ui, 28.0, names.len(), |ui, rows| {
    ///     for i in rows {
    ///         ui.label(&names[i]);
    ///     }
    /// });
    /// # }
    /// ```
    pub fn show_rows<R>(
        self,
        ui: &mut Ui,
        row_height: f32,
        count: usize,
        f: impl FnOnce(&mut Ui, Range<usize>) -> R,
    ) -> R {
        let inset = self.inset_top;
        self.show_inner(ui, |ui, visible| {
            let stride = row_height + ui.spacing;
            let top = (visible.min.y - inset).max(0.0);
            let first = ((top / stride).floor() as usize).min(count);
            let n = (visible.height() / stride).ceil() as usize + 2;
            let last = (first + n).min(count);
            ui.space(first as f32 * stride);
            let out = f(ui, first..last);
            let total = (count as f32 * stride - ui.spacing).max(0.0);
            ui.reserve(vec2(0.0, total));
            out
        })
    }

    /// Converts pointer distance from the autoscroll anchor into speed (points/s).
/// Starts gently near the deadzone and ramps up quickly when moved farther away.
pub(crate) fn autoscroll_velocity(delta: f32) -> f32 {
    const DEADZONE: f32 = 14.0;
    let mag = (delta.abs() - DEADZONE).max(0.0);
    if mag == 0.0 {
        return 0.0;
    }
    let speed = mag * 1.4 + mag * mag * 0.04 + mag * mag * mag * 0.0008;
    delta.signum() * speed.min(16000.0)
}

/// `f` gets the visible part of the content, relative to its top left.
    fn show_inner<R>(self, ui: &mut Ui, f: impl FnOnce(&mut Ui, Rect) -> R) -> R {
        let id = ui.make_id(self.id);
        let h = self.height.unwrap_or_else(|| ui.available_height());
        let w = self.width.unwrap_or_else(|| ui.available_width());
        let view = ui.allocate(vec2(w, h));
        let mut s: State = ui.ctx.get(id);
        let dt = ui.ctx.dt;
        let on = [self.x, self.y];
        let size = [w, h];
        if let Some((height, jump)) = self.follow {
            let axis = &mut s.axes[1];
            let old_end = (axis.content - s.view_height).max(0.0);
            let end = (height - h).max(0.0);
            // Set the real bounds before wheel processing. A synthetic large
            // offset would trigger elastic overscroll for the entire log.
            if jump || s.view_height == 0.0
                || (end != old_end && axis.target >= old_end - 1.0)
            {
                axis.offset.set(end);
                axis.target = end;
            }
            axis.content = height;
            s.view_height = h;
        }
        let restored = std::mem::take(&mut s.restored);
        let max = [0, 1].map(|a| {
            let max = (s.axes[a].content - size[a]).max(0.0);
            if restored { max.max(s.axes[a].target) } else { max }
        });
        let wheel = ui.ctx.scroll_area_axes(id, view.intersect(ui.clip), ui.layer, self.x, self.y);
        let wheel = [wheel.x, wheel.y];
        let view_clip = view.intersect(ui.clip);
        // Middle mouse button toggles autoscroll or scrolls while held and dragged.
        if ui.ctx.autoscroll.is_none()
            && ui.ctx.input.middle_clicked
            && let Some(p) = ui.ctx.input.pointer
            && view_clip.contains(p)
        {
            let can_x = self.x && max[0] > 1.0 && ui.ctx.scroll_target[0] == Some(id);
            let can_y = self.y && max[1] > 1.0 && ui.ctx.scroll_target[1] == Some(id);
            if can_x || can_y {
                ui.ctx.autoscroll = Some(Autoscroll {
                    id,
                    origin: p,
                    dragged: false,
                    seen: true,
                    axis_x: self.x && max[0] > 1.0,
                    axis_y: self.y && max[1] > 1.0,
                });
                ui.ctx.input.middle_clicked = false;
                ui.ctx.cursor = Cursor::AllScroll;
                ui.ctx.request_repaint();
            }
        }
        if let Some(auto) = ui.ctx.autoscroll.as_mut().filter(|a| a.id == id) {
            auto.seen = true;
            auto.axis_x = self.x && max[0] > 1.0;
            auto.axis_y = self.y && max[1] > 1.0;
            let origin = auto.origin;
            ui.ctx.cursor = Cursor::AllScroll;
            if let Some(p) = ui.ctx.input.pointer {
                for a in 0..2 {
                    if !on[a] || max[a] <= 1.0 {
                        continue;
                    }
                    let d = if a == 0 { p.x - origin.x } else { p.y - origin.y };
                    let vel = Self::autoscroll_velocity(d);
                    if vel != 0.0 {
                        s.axes[a].target = (s.axes[a].target + vel * dt).clamp(0.0, max[a]);
                        s.axes[a].offset.set(s.axes[a].target);
                        s.last_move = ui.ctx.time;
                    }
                }
            }
            ui.ctx.request_repaint();
        }
        let limit = if ui.ctx.theme.reduce_motion { 0.5 } else { 46.0 };
        let mut shown = [0.0; 2];
        for a in 0..2 {
            let ax = &mut s.axes[a];
            if !on[a] {
                *ax = Axis::default();
                continue;
            }
            // Like everywhere on a phone, a page that fits stays where it is.
            let by = if max[a] <= 1.0 && ui.ctx.touch_scrolls(id, a) { 0.0 } else { wheel[a] };
            let finger = ui.ctx.touch_holds(id, a);
            if finger {
                // From how far it gives back to how far the finger pulled.
                let end = ax.target.clamp(0.0, max[a]);
                ax.target = end + unrubber_band(ax.target - end, limit);
            }
            if by != 0.0 {
                ax.target -= by;
                s.last_move = ui.ctx.time;
                ui.ctx.add_scroll_energy(by * 0.004);
            }
            // Past the ends the target is pulled back, so it gives and returns.
            let over = ax.target - ax.target.clamp(0.0, max[a]);
            if finger {
                // It gives, and stays there for as long as the finger does.
                ax.target = ax.target.clamp(0.0, max[a]) + if over == 0.0 { 0.0 } else { rubber_band(over, limit) }
            } else if over != 0.0 {
                if ui.ctx.touch_scrolls(id, a) {
                    ui.ctx.stop_glide();
                }
                ax.target = ax.target.clamp(0.0, max[a]) + rubber_band(over, limit);
                let back = (-dt * 11.0).exp();
                let o = ax.target - ax.target.clamp(0.0, max[a]);
                ax.target = ax.target.clamp(0.0, max[a]) + if o.abs() < 0.4 { 0.0 } else { o * back };
                ui.ctx.request_repaint();
            }
            if ui.ctx.touch_scrolls(id, a) {
                // Exactly where the finger is. A spring would trail behind it.
                ax.offset.set(ax.target);
            }
            if ax.offset.step_within(ax.target, Tuning::new(0.17, 1.0), dt, POINTS) {
                s.last_move = ui.ctx.time;
                ui.ctx.request_repaint();
            }
            if crate::reader::on() {
                // A screen reader looks for the next element right after it scrolled.
                ax.offset.set(ax.target)
            }
            shown[a] = (ax.offset.value * ui.ctx.pixels_per_point).round() / ui.ctx.pixels_per_point;
        }
        let off = [s.axes[0].offset.value, s.axes[1].offset.value];

        if crate::reader::on() {
            let a = self.y as usize;
            ui.ctx.pages.push(crate::reader::Page {
                id,
                layer: ui.layer,
                area: view_clip,
                sideways: !self.y,
                at: s.axes[a].offset.value.clamp(0.0, max[a]),
                end: max[a],
            })
        }

        let (old_clip, old_mask) = (ui.clip, ui.mask);
        // Room for shadows and for glass that swells under a press, on the
        // sides that do not scroll.
        let room = vec2(if self.x { 0.0 } else { 30.0 }, if self.y { 0.0 } else { 30.0 });
        let sides = view.expand2(room);
        ui.clip = ui.clip.intersect(sides);
        let edge = |o: f32, m: f32| (o / 24.0).clamp(0.0, 1.0) * (m > 0.5) as u32 as f32;
        let feather = Feather {
            left: self.fade.left * edge(off[0], max[0]),
            right: self.fade.right * edge(max[0] - off[0], max[0]),
            top: self.fade.top * edge(off[1], max[1]),
            bottom: self.fade.bottom * edge(max[1] - off[1], max[1]),
        };
        if self.fade.left + self.fade.right + self.fade.top + self.fade.bottom > 0.0 {
            ui.mask = ui.painter().add_mask(sides, 0.0, false, feather);
        }
        // A vertical area centers a column narrower than itself.
        let column = match self.content_width {
            Some(cw) if !self.x => cw.min(view.width()),
            _ => view.width(),
        };
        let indent = ((view.width() - column) * 0.5).max(0.0);
        let min = vec2(view.min.x - shown[0] + indent, view.min.y - shown[1] + self.inset_top);
        let visible = Rect::from_min_size(vec2(off[0], off[1]), view.size());
        let revealing = ui.ctx.reveal.is_some() && ui.ctx.reveal_rect.is_none();
        let (out, used) = if self.x && !self.y {
            let body = Rect { min, max: vec2(min.x + 1.0e5, view.max.y - self.inset_bottom) };
            ui.row_sized(id, body, |ui| f(ui, visible))
        } else {
            let width = if self.x { self.content_width.unwrap_or(1.0e5) } else { column };
            let body = Rect { min, max: vec2(min.x + width, min.y + 1.0e5) };
            ui.in_rect_sized(id, body, |ui| f(ui, visible))
        };
        ui.clip = old_clip;
        ui.mask = old_mask;
        // A widget inside got focus from the keyboard or a screen reader:
        // scroll just far enough to show it.
        if revealing && let Some(target) = ui.ctx.reveal_rect {
            const MARGIN: f32 = 12.0;
            let shown = [
                (view.min.x + MARGIN, view.max.x - MARGIN),
                (view.min.y + self.inset_top + MARGIN, view.max.y - self.inset_bottom - MARGIN),
            ];
            let wanted = [(target.min.x, target.max.x), (target.min.y, target.max.y)];
            for a in 0..2 {
                let ((start, end), (low, high)) = (shown[a], wanted[a]);
                let shift = if low < start {
                    low - start
                } else if high > end {
                    (high - end).min(low - start)
                } else {
                    0.0
                };
                if on[a] && shift != 0.0 {
                    s.axes[a].target = (s.axes[a].target + shift).clamp(0.0, max[a]);
                    s.last_move = ui.ctx.time;
                    ui.ctx.request_repaint();
                }
            }
        }
        let content = [used.x, used.y + self.inset_top + self.inset_bottom];
        for a in 0..2 {
            if on[a] && (content[a] - s.axes[a].content).abs() > 0.5 {
                s.axes[a].content = content[a];
                ui.ctx.request_repaint();
            }
        }

        // Scroll bars.
        let shown = ui.ctx.theme.scroll_bars && self.y;
        let pointer = ui.ctx.input.pointer;
        if pointer != s.last_pointer {
            s.last_pointer = pointer;
            if shown && pointer.is_some_and(|p| view.intersect(ui.clip).contains(p)) {
                s.last_move = ui.ctx.time;
                ui.ctx.request_repaint();
            }
        }
        let recent = shown && ui.ctx.time - s.last_move < 0.9;
        let mut engaged = false;
        let mut bars = Vec::new();
        for a in 0..2 {
            if !shown || !on[a] || max[a] <= 1.0 {
                continue;
            }
            let (t0, t1) = if a == 1 {
                (view.min.y + self.inset_top.max(6.0), view.max.y - self.inset_bottom.max(6.0))
            } else {
                (view.min.x + 6.0, view.max.x - if on[1] && max[1] > 1.0 { 14.0 } else { 6.0 })
            };
            let ax = &mut s.axes[a];
            let track = t1 - t0;
            // An area too short for a bar shows none.
            if track < 8.0 {
                continue;
            }
            let len = (size[a] / ax.content * track).clamp(28.0f32.min(track), track);
            let over = (off[a] - off[a].clamp(0.0, max[a])).abs();
            let len = (len - over * 0.6).max(12.0);
            let start = t0 + (track - len) * (off[a] / max[a]).clamp(0.0, 1.0);
            let reach = 10.0 + self.bar_inset;
            let hit = if a == 1 {
                Rect { min: vec2(view.max.x - reach, start), max: vec2(view.max.x, start + len) }
            } else {
                Rect { min: vec2(start, view.max.y - reach), max: vec2(start + len, view.max.y) }
            };
            let r = ui.interact(id.with(("bar", a)), hit, Sense::Drag);
            let p0 = if a == 1 { ui.ctx.input.press_origin.y } else { ui.ctx.input.press_origin.x };
            if r.pressed {
                ax.grab = p0 - start;
            }
            if r.held
                && let Some(p) = r.pointer
            {
                let p = if a == 1 { p.y } else { p.x };
                ax.target = ((p - ax.grab - t0) / (track - len).max(1.0)).clamp(0.0, 1.0) * max[a];
                ax.offset.set(ax.target);
            }
            engaged |= r.hovered || r.held;
            bars.push((a, r.id, r.hovered || r.held, start, len));
        }
        if s.bar.step((recent || engaged) as u32 as f32, Tuning::new(0.3, 1.0), dt) {
            ui.ctx.request_repaint();
        } else if recent {
            // The bars rest until they start to fade.
            let left = 0.9 - (ui.ctx.time - s.last_move);
            ui.ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.001)));
        }
        let dark = ui.surface.darkness();
        let base = Color::black(0.38).lerp(Color::white(0.30), dark);
        let lit = Color::black(0.55).lerp(Color::white(0.52), dark);
        let alpha = s.bar.value;
        for (a, bar_id, hot, start, len) in bars {
            let glow = ui.ctx.animate_bool(bar_id.with("glow"), hot, Tuning::SNAP);
            let bw = 7.2;
            let i = self.bar_inset;
            let r = if a == 1 {
                Rect { min: vec2(view.max.x - i - bw, start), max: vec2(view.max.x - i, start + len) }
            } else {
                Rect { min: vec2(start, view.max.y - i - bw), max: vec2(start + len, view.max.y - i) }
            };
            ui.painter().fill(r, Corner::Capsule, base.lerp(lit, glow).fade(alpha));
        }
        ui.ctx.set(id, s);
        out
    }
}

/// Scroll position of the area `id` inside `ui`, for saving and restoring.
pub fn scroll_offset(ui: &mut Ui, id: &'static str) -> Vec2 {
    let id: Id = ui.make_id(id);
    let s: State = ui.ctx.get(id);
    vec2(s.axes[0].target, s.axes[1].target)
}

/// Current on-screen scroll offset of the area `id` inside `ui`.
pub fn scroll_position(ui: &mut Ui, id: &'static str) -> Vec2 {
    let id: Id = ui.make_id(id);
    let s: State = ui.ctx.get(id);
    vec2(s.axes[0].offset.value, s.axes[1].offset.value)
}

/// Jump the area `id` inside `ui` to `offset`. Call before the area is shown.
pub fn set_scroll_offset(ui: &mut Ui, id: &'static str, offset: Vec2) {
    let id: Id = ui.make_id(id);
    let mut s: State = ui.ctx.get(id);
    for (a, v) in [offset.x, offset.y].into_iter().enumerate() {
        s.axes[a].target = v.max(0.0);
        s.axes[a].offset.set(v.max(0.0));
    }
    ui.ctx.set(id, s);
}

/// Jump the area `id` inside `ui` to `offset`, which may lie past the end of
/// the content as it was last laid out. Use it before the first layout, or
/// when the content is about to change its length.
pub fn restore_scroll_offset(ui: &mut Ui, id: &'static str, offset: Vec2) {
    set_scroll_offset(ui, id, offset);
    let id = ui.make_id(id);
    let mut s: State = ui.ctx.get(id);
    s.restored = true;
    ui.ctx.set(id, s);
}

/// Move to an offset using the same spring as wheel scrolling.
pub fn scroll_to(ui: &mut Ui, id: &'static str, offset: Vec2) {
    if ui.ctx.theme.reduce_motion {
        return set_scroll_offset(ui, id, offset);
    }
    let id = ui.make_id(id);
    let mut s: State = ui.ctx.get(id);
    for (axis, v) in s.axes.iter_mut().zip([offset.x, offset.y]) {
        axis.target = v.max(0.0);
    }
    ui.ctx.set(id, s);
    ui.ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::Context;
    use crate::geometry::rect;
    use crate::input::Event;
    use crate::widgets::panel::region;

    #[test]
    fn an_area_shorter_than_its_bar_does_not_panic() {
        let mut ctx = Context::new();
        for t in 0..3 {
            ctx.begin_frame(vec2(400.0, 300.0), 1.0, t as f64 / 60.0, &[]);
            region(&mut ctx, "page", rect(0.0, 0.0, 400.0, 300.0), |ui| {
                ScrollArea::new().height(20.0).show(ui, |ui| {
                    for _ in 0..20 {
                        ui.label("Row");
                    }
                });
            });
            ctx.end_frame();
        }
    }

    #[test]
    fn a_restored_offset_is_kept_for_content_of_a_new_length() {
        let mut ctx = Context::new();
        let (mut top, mut offset) = (0.0, 0.0);
        for t in 0..8 {
            // The first layout, and a later one that gets longer.
            let (wanted, length) = if t < 4 { (500.0, 1000.0) } else { (1500.0, 2000.0) };
            ctx.begin_frame(vec2(400.0, 300.0), 1.0, t as f64 / 60.0, &[]);
            region(&mut ctx, "page", rect(0.0, 0.0, 400.0, 300.0), |ui| {
                if t % 4 == 0 {
                    restore_scroll_offset(ui, "scroll", vec2(0.0, wanted));
                }
                ScrollArea::new().show(ui, |ui| {
                    top = ui.next_pos().y;
                    ui.space(length);
                });
                offset = scroll_offset(ui, "scroll").y;
            });
            ctx.end_frame();
            assert_eq!((top, offset), (-wanted, wanted), "frame {t}");
        }
    }

    #[test]
    fn a_narrow_column_is_centered_with_the_bar_at_the_edge() {
        let mut ctx = Context::new();
        let mut at = Rect::default();
        for t in 0..3 {
            ctx.begin_frame(vec2(1000.0, 300.0), 1.0, t as f64 / 60.0, &[]);
            region(&mut ctx, "page", rect(0.0, 0.0, 1000.0, 300.0), |ui| {
                ScrollArea::new().content_width(400.0).show(ui, |ui| {
                    at = ui.label("Row").rect;
                });
            });
            ctx.end_frame();
        }
        assert_eq!(at.min.x, 300.0);
    }

    #[test]
    fn masks_inside_a_fading_area_keep_its_fade() {
        let mut ctx = Context::new();
        let mut selected = 0;
        ctx.begin_frame(vec2(400.0, 300.0), 1.0, 0.0, &[]);
        region(&mut ctx, "page", rect(0.0, 0.0, 400.0, 300.0), |ui| {
            ScrollArea::new().fade(20.0, 20.0).height(100.0).show(ui, |ui| {
                for _ in 0..10 {
                    ui.segmented(&mut selected, &["One", "Two"]);
                }
            });
        });
        ctx.end_frame();
        let masks = &ctx.paint.data.masks;
        // The first mask is the fade of the area, the rest belong to the
        // segmented controls and must be combined with it.
        assert!(masks.len() > 1);
        assert_eq!(masks[0].parent, 0);
        assert!(masks[1..].iter().all(|m| m.parent == 1));
    }

    #[test]
    fn autoscroll_velocity_has_deadzone_symmetry_and_cap() {
        assert_eq!(ScrollArea::autoscroll_velocity(0.0), 0.0);
        assert_eq!(ScrollArea::autoscroll_velocity(14.0), 0.0);
        assert_eq!(ScrollArea::autoscroll_velocity(-14.0), 0.0);
        let gentle = ScrollArea::autoscroll_velocity(24.0);
        let medium = ScrollArea::autoscroll_velocity(80.0);
        let far = ScrollArea::autoscroll_velocity(240.0);
        assert!(gentle > 0.0 && gentle < 30.0, "expected gentle start, got {gentle}");
        assert!(medium > gentle * 5.0 && far > 8000.0, "expected steep ramp: medium={medium}, far={far}");
        assert_eq!(ScrollArea::autoscroll_velocity(-60.0), -ScrollArea::autoscroll_velocity(60.0));
        assert_eq!(ScrollArea::autoscroll_velocity(5000.0), 16000.0);
        assert_eq!(ScrollArea::autoscroll_velocity(-5000.0), -16000.0);
    }

    #[test]
    fn middle_mouse_autoscroll_toggle_and_hold_drag() {
        use crate::input::{Event, Key};
        let mut ctx = Context::new();
        let draw = |ctx: &mut Context, t: f64, events: &[Event]| -> f32 {
            let mut off = 0.0;
            ctx.begin_frame(vec2(400.0, 200.0), 1.0, t, events);
            region(ctx, "page", rect(0.0, 0.0, 400.0, 200.0), |ui| {
                ScrollArea::new().show(ui, |ui| {
                    ui.space(2000.0);
                });
                off = scroll_offset(ui, "scroll").y;
            });
            ctx.end_frame();
            off
        };
        // Prime hit rects and content height.
        draw(&mut ctx, 0.00, &[Event::PointerMoved(vec2(200.0, 100.0))]);
        draw(&mut ctx, 0.02, &[]);
        // Toggle mode: press and release quickly, move pointer down, then Esc to stop.
        draw(&mut ctx, 0.04, &[Event::MiddleDown, Event::MiddleUp]);
        assert!(ctx.autoscrolling());
        draw(&mut ctx, 0.06, &[]);
        assert!(ctx.autoscrolling(), "short click keeps autoscroll active");
        let after = draw(&mut ctx, 0.10, &[Event::PointerMoved(vec2(200.0, 180.0))]);
        assert!(after > 0.0, "expected downward scroll, got {after}");
        // Leaving the client area (e.g., over the titlebar or taskbar) keeps autoscroll active.
        let left_scroll = draw(&mut ctx, 0.11, &[Event::PointerLeft]);
        assert!(ctx.autoscrolling(), "PointerLeft must not stop autoscroll");
        assert!(left_scroll > after, "scrolling continues while pointer is outside");
        draw(&mut ctx, 0.12, &[Event::Key(Key::Escape)]);
        assert!(!ctx.autoscrolling());

        // Hold-drag mode: press MMB, drag past deadzone, release stops autoscroll.
        draw(&mut ctx, 0.20, &[Event::PointerMoved(vec2(200.0, 100.0))]);
        draw(&mut ctx, 0.22, &[Event::MiddleDown]);
        assert!(ctx.autoscrolling());
        let dragged = draw(&mut ctx, 0.26, &[Event::PointerMoved(vec2(200.0, 190.0))]);
        assert!(dragged > after, "expected hold-drag scroll to continue");
        draw(&mut ctx, 0.28, &[Event::MiddleUp]);
        assert!(!ctx.autoscrolling(), "releasing after drag exits autoscroll");
    }

    /// A page with a shelf that scrolls sideways, under a finger.
    struct Page {
        ctx: Context,
        time: f64,
        tall: f32,
        /// The first card of the shelf, and whether it looks pressed.
        card: Vec2,
        lit: bool,
        taps: usize,
    }

    impl Page {
        fn new(tall: f32) -> Self {
            let mut page = Self { ctx: Context::new(), time: 0.0, tall, card: Vec2::ZERO, lit: false, taps: 0 };
            for _ in 0..3 {
                page.step(&[]);
            }
            page
        }
        /// A frame at 120 Hz. Returns where the card is.
        fn step(&mut self, events: &[Event]) -> Vec2 {
            self.time += 1.0 / 120.0;
            let (mut card, mut lit) = (Vec2::ZERO, false);
            let (tall, mut taps) = (self.tall, 0);
            self.ctx.begin_frame(vec2(400.0, 800.0), 3.0, self.time, events);
            region(&mut self.ctx, "page", rect(0.0, 0.0, 400.0, 800.0), |ui| {
                ui.spacing = 0.0;
                ScrollArea::new().height(800.0).show(ui, |ui| {
                    ui.spacing = 0.0;
                    ScrollArea::horizontal().id("shelf").height(200.0).show(ui, |ui| {
                        ui.spacing = 0.0;
                        for i in 0..8 {
                            let r = ui.allocate_response(vec2(150.0, 200.0), Sense::Click);
                            if i == 0 {
                                taps += r.clicked as usize;
                                (card, lit) = (r.rect.min, ui.ctx.looks_pressed(&r))
                            }
                        }
                    });
                    ui.allocate(vec2(400.0, tall));
                });
            });
            self.ctx.end_frame();
            (self.card, self.lit) = (card, lit);
            self.taps += taps;
            card
        }
        /// Moves the finger along `path` and returns the card in each frame.
        fn swipe(&mut self, path: &[(f32, f32)]) -> Vec<Vec2> {
            let at = |p: (f32, f32)| vec2(p.0, p.1);
            let mut seen = vec![self.step(&[Event::TouchStart(1, at(path[0]))])];
            for p in &path[1..] {
                seen.push(self.step(&[Event::TouchMove(1, at(*p))]));
            }
            seen
        }
    }

    /// A slow swipe upwards by a finger that is not quite steady.
    fn unsteady(steps: i32) -> Vec<(f32, f32)> {
        (0..steps).map(|i| (75.0 + (i as f32 * 0.9).sin() * 1.5 + i as f32 * 0.2, 150.0 - i as f32)).collect()
    }

    #[test]
    fn a_shelf_stands_still_while_the_page_is_swiped() {
        let mut page = Page::new(2000.0);
        let seen = page.swipe(&unsteady(40));
        assert!(seen.iter().all(|p| p.x == 0.0), "{seen:?}");
        assert!(seen[39].y < -20.0, "{seen:?}");
        // And the page while the shelf is.
        let mut page = Page::new(2000.0);
        let sideways: Vec<_> = unsteady(40).iter().map(|p| (p.1, p.0)).collect();
        let seen = page.swipe(&sideways);
        assert!(seen.iter().all(|p| p.y == 0.0), "{seen:?}");
        assert!(seen[39].x < -20.0, "{seen:?}");
    }

    #[test]
    fn scrolling_starts_without_a_jump() {
        let mut page = Page::new(2000.0);
        let seen = page.swipe(&unsteady(40));
        // It takes 8 points to tell a swipe from a press. The page does not catch up on them.
        for (i, p) in seen.iter().enumerate() {
            let finger = (i as f32 - 8.0).max(0.0);
            assert!(p.y >= -finger - 0.4, "frame {i}: the finger moved {finger}, the page {}", -p.y);
        }
    }

    #[test]
    fn a_page_pulled_past_its_end_stays_with_the_finger() {
        let mut page = Page::new(2000.0);
        let path: Vec<_> = (0..120).map(|i| (75.0, 50.0 + (i as f32).min(60.0))).collect();
        let seen = page.swipe(&path);
        assert!(seen.windows(2).all(|w| w[1].y >= w[0].y), "it went back under the finger: {seen:?}");
        assert!(seen[119].y > 10.0, "{seen:?}");
        page.step(&[Event::TouchEnd(1, vec2(75.0, 110.0))]);
        for _ in 0..120 {
            page.step(&[]);
        }
        assert_eq!(page.card.y, 0.0, "it comes back afterwards");
    }

    #[test]
    fn a_page_keeps_up_with_the_finger() {
        let mut page = Page::new(4000.0);
        let path: Vec<_> = (0..40).map(|i| (75.0, 700.0 - i as f32 * 12.0)).collect();
        for (i, p) in page.swipe(&path).iter().enumerate().skip(1) {
            let finger = i as f32 * 12.0 - 8.0;
            assert!((p.y + finger).abs() < 0.4, "frame {i}: the finger moved {finger}, the page {}", -p.y);
        }
    }

    #[test]
    fn a_page_goes_on_after_a_flick_but_not_after_a_rest() {
        let path: Vec<_> = (0..20).map(|i| (75.0, 700.0 - i as f32 * 12.0)).collect();
        let up = [Event::TouchEnd(1, vec2(75.0, 472.0))];
        let mut page = Page::new(4000.0);
        let before = *page.swipe(&path).last().unwrap();
        page.step(&up);
        let after = (0..60).map(|_| page.step(&[])).last().unwrap();
        assert!(after.y < before.y - 50.0, "a flick: {before:?} {after:?}");
        let mut page = Page::new(4000.0);
        let before = *page.swipe(&path).last().unwrap();
        for _ in 0..30 {
            page.step(&[]);
        }
        page.step(&up);
        let after = (0..60).map(|_| page.step(&[])).last().unwrap();
        assert_eq!(after, before, "the finger rested");
    }

    #[test]
    fn a_touch_stops_a_gliding_page_and_is_no_tap() {
        let path: Vec<_> = (0..10).map(|i| (75.0, 100.0 + i as f32 * 12.0)).collect();
        let mut page = Page::new(4000.0);
        // Away from the shelf, then back so that it glides to where the finger comes down.
        page.swipe(&(0..5).map(|i| (75.0, 180.0 - i as f32 * 15.0)).collect::<Vec<_>>());
        for _ in 0..20 {
            page.step(&[]);
        }
        page.step(&[Event::TouchEnd(1, vec2(75.0, 120.0))]);
        page.swipe(&path[..4]);
        page.step(&[Event::TouchEnd(1, vec2(75.0, 136.0))]);
        let gliding = page.step(&[]);
        assert!(gliding.y < 0.0, "{gliding:?}");
        page.step(&[Event::TouchStart(1, vec2(75.0, 60.0))]);
        let stopped = page.step(&[]);
        page.step(&[Event::TouchEnd(1, vec2(75.0, 60.0))]);
        for _ in 0..30 {
            assert_eq!(page.step(&[]), stopped);
        }
        assert_eq!(page.taps, 0);
        // The next one is meant for the card again.
        page.step(&[Event::TouchStart(1, vec2(75.0, 60.0))]);
        page.step(&[Event::TouchEnd(1, vec2(75.0, 60.0))]);
        page.step(&[]);
        assert_eq!(page.taps, 1);
    }

    #[test]
    fn a_thrown_page_stops_at_its_end() {
        let mut page = Page::new(1200.0);
        let path: Vec<_> = (0..20).map(|i| (75.0, 700.0 - i as f32 * 30.0)).collect();
        page.swipe(&path);
        page.step(&[Event::TouchEnd(1, vec2(75.0, 130.0))]);
        let seen: Vec<_> = (0..90).map(|_| page.step(&[]).y).collect();
        assert!(seen.iter().all(|y| *y > -660.0), "{seen:?}");
        assert!((seen[89] + 600.0).abs() < 0.5, "{seen:?}");
    }

    #[test]
    fn a_swipe_is_no_tap_when_frames_are_slow() {
        let [down, on, up] = [
            Event::TouchStart(1, vec2(75.0, 190.0)),
            Event::TouchMove(1, vec2(75.0, 120.0)),
            Event::TouchEnd(1, vec2(75.0, 60.0)),
        ];
        // However the events fall into frames.
        for frames in [
            vec![vec![down.clone(), on.clone(), up.clone()]],
            vec![vec![down.clone(), on.clone()], vec![up.clone()]],
            vec![vec![down], vec![on, up]],
        ] {
            let mut page = Page::new(2000.0);
            for events in &frames {
                page.step(events);
            }
            for _ in 0..30 {
                page.step(&[]);
            }
            assert_eq!(page.taps, 0, "{frames:?}");
            assert!(page.card.y < -50.0, "it scrolls all the same: {} {frames:?}", page.card.y);
        }
        // One swipe right after another.
        for size in 1..9 {
            let mut page = Page::new(2000.0);
            let mut all = vec![];
            for _ in 0..4 {
                for (from, to) in [(190.0, 60.0), (60.0, 190.0)] {
                    all.push(Event::TouchStart(1, vec2(75.0, from)));
                    all.extend((1..4).map(|i| Event::TouchMove(1, vec2(75.0, from + (to - from) * i as f32 / 3.0))));
                    all.push(Event::TouchEnd(1, vec2(75.0, to)));
                }
            }
            for events in all.chunks(size) {
                page.step(events);
            }
            for _ in 0..60 {
                page.step(&[]);
            }
            assert_eq!(page.taps, 0, "{size} events per frame");
        }
        // From below the shelf onto it: neither the shelf nor its card is meant.
        let mut page = Page::new(2000.0);
        page.step(&[Event::TouchStart(1, vec2(75.0, 500.0)), Event::TouchMove(1, vec2(75.0, 100.0)), Event::TouchEnd(1, vec2(75.0, 100.0))]);
        for _ in 0..30 {
            page.step(&[]);
        }
        assert_eq!(page.taps, 0);
    }

    #[test]
    fn a_page_that_fits_does_not_move() {
        let mut page = Page::new(100.0);
        let mut seen = page.swipe(&unsteady(40));
        seen.push(page.step(&[Event::TouchEnd(1, vec2(75.0, 110.0))]));
        seen.extend((0..30).map(|_| page.step(&[])));
        assert!(seen.iter().all(|p| *p == Vec2::ZERO), "{seen:?}");
    }

    #[test]
    fn a_block_lights_up_for_a_press_but_not_for_a_swipe() {
        let mut page = Page::new(2000.0);
        page.step(&[Event::TouchStart(1, vec2(75.0, 150.0))]);
        assert!(!page.lit, "it may still become a swipe");
        for _ in 0..20 {
            page.step(&[]);
        }
        assert!(page.lit, "a finger that rests on it");
        // A quick tap shows for a moment after it.
        let mut page = Page::new(2000.0);
        page.step(&[Event::TouchStart(1, vec2(75.0, 150.0))]);
        page.step(&[]);
        page.step(&[Event::TouchEnd(1, vec2(75.0, 150.0))]);
        assert!(page.lit);
        for _ in 0..20 {
            page.step(&[]);
        }
        assert!(!page.lit);
    }
}
