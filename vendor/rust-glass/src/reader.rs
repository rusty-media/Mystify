//! The interface as a list, for a screen reader that AccessKit does not reach: TalkBack.
//!
//! A shell in Java or Kotlin turns it on with [`set_on`], shows the list that
//! [`App::seen`](crate::App::seen) gets, and hands back what its user does with [`ask`]. Wake the event
//! loop with a [`Waker`](crate::Waker) after both.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::accessibility::{Action, Numeric, Role};
use crate::context::{Context, Id};
use crate::geometry::Rect;

/// One element that can be seen and reached now.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    /// Stays the same as long as the element is there. [`Ask::Act`] takes it.
    pub id: u64,
    /// What kind of element it is.
    pub role: Role,
    /// Left, top, right and bottom of the part in sight, in pixels.
    pub pixels: [i32; 4],
    /// Everything there is to say about it, its name first.
    pub text: String,
    /// The number of a slider.
    pub numeric: Option<Numeric>,
    /// Whether a switch is on.
    pub toggled: Option<bool>,
    /// Whether it is the chosen one of several.
    pub selected: bool,
    /// It cannot be used right now.
    pub disabled: bool,
    /// The [`Role::ScrollView`] it is in, or 0. A scroll view tells in [`numeric`](Self::numeric) how
    /// far it is.
    pub page: u64,
    /// A message that comes and goes by itself, so it is read out at once.
    pub news: bool,
}

/// What somebody does through the screen reader.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Something with one element.
    Act(u64, Action),
    /// Go on in a [`Role::ScrollView`], or back.
    Scroll {
        /// Which one.
        id: u64,
        /// Towards the end of the page.
        on: bool,
    },
}

/// A scroll area as it is drawn now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Page {
    pub id: Id,
    pub layer: usize,
    pub area: Rect,
    pub sideways: bool,
    pub at: f32,
    pub end: f32,
}

static ON: AtomicBool = AtomicBool::new(false);
static ASKED: Mutex<Vec<Ask>> = Mutex::new(Vec::new());

/// Whether a screen reader listens. Collecting costs nothing while none does.
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Release);
}

/// Hands on what the screen reader wants. The next frame does it.
pub fn ask(what: Ask) {
    ASKED.lock().unwrap_or_else(PoisonError::into_inner).push(what);
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn on() -> bool {
    ON.load(Ordering::Acquire)
}

/// What was asked for since the last time, as input for the next frame.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn events(ctx: &Context) -> Vec<crate::input::Event> {
    use crate::geometry::vec2;
    use crate::input::Event;
    let asked = std::mem::take(&mut *ASKED.lock().unwrap_or_else(PoisonError::into_inner));
    let mut out = Vec::new();
    for a in asked {
        match a {
            Ask::Act(id, action) => out.push(Event::Access(Id(id), action)),
            Ask::Scroll { id, on } => {
                let Some(p) = ctx.pages.iter().find(|p| p.id.0 == id) else { continue };
                let by = if p.sideways { p.area.width() } else { p.area.height() } * if on { -0.8 } else { 0.8 };
                out.push(Event::PointerMoved(p.area.center()));
                out.push(Event::Scroll(if p.sideways { vec2(by, 0.0) } else { vec2(0.0, by) }));
            }
        }
    }
    out
}

/// Kinds that take in the texts drawn on them.
fn holds_text(role: Role) -> bool {
    role.clickable() || matches!(role, Role::Slider | Role::ListItem)
}

impl Context {
    fn pixels(&self, a: Rect) -> [i32; 4] {
        [a.min.x, a.min.y, a.max.x, a.max.y].map(|v| (v * self.pixels_per_point).round() as i32)
    }

    /// The elements of the last frame that a finger could reach, from the back to the front. A text
    /// on a button belongs to the button.
    pub fn seen(&self) -> Vec<Seen> {
        let rank = |layer: usize| self.layer_rank(layer);
        let mut nodes: Vec<_> = self.access_nodes().iter().collect();
        nodes.sort_by_key(|n| rank(n.layer));
        let mut known = HashSet::new();
        let mut out: Vec<(usize, Rect, Seen)> = Vec::with_capacity(nodes.len());
        let mut texts = Vec::new();
        for n in nodes {
            if !known.insert(n.id) {
                continue;
            }
            let area = self.hit_area(n.id).unwrap_or(n.rect).intersect(self.screen);
            if area.width() < 2.0 || area.height() < 2.0 {
                continue;
            }
            // Something in front takes the touch.
            if self.top_layer_at(area.center()).is_some_and(|l| rank(l) > rank(n.layer)) {
                continue;
            }
            let mut text = n.label.clone();
            if let Some(v) = n.value.as_deref().filter(|v| !v.is_empty()) {
                add(&mut text, v);
            }
            let plain = matches!(n.role, Role::Label | Role::Heading);
            if plain && text.is_empty() {
                continue;
            }
            let seen = Seen {
                id: n.id.0,
                role: n.role,
                pixels: self.pixels(area),
                text,
                numeric: n.numeric,
                toggled: n.toggled,
                selected: n.selected == Some(true),
                disabled: n.disabled,
                page: 0,
                news: self.is_toast(n.layer),
            };
            if plain { texts.push((n.layer, area, seen)) } else { out.push((n.layer, area, seen)) }
        }
        let mut alone = Vec::new();
        for (layer, area, text) in texts {
            let holder = out
                .iter_mut()
                .filter(|(l, a, s)| *l == layer && holds_text(s.role) && a.contains(area.center()))
                .min_by(|a, b| (a.1.width() * a.1.height()).total_cmp(&(b.1.width() * b.1.height())));
            match holder {
                Some((_, _, s)) => add(&mut s.text, &text.text),
                None => alone.push((layer, area, text)),
            }
        }
        out.extend(alone);
        for p in &self.pages {
            let covered = self.top_layer_at(p.area.center()).is_some_and(|l| rank(l) > rank(p.layer));
            if covered || p.end < 1.0 || p.area.width() < 2.0 || p.area.height() < 2.0 {
                continue;
            }
            let numeric = Numeric { value: p.at as f64, min: 0.0, max: p.end as f64, step: None };
            let seen = Seen {
                id: p.id.0,
                role: Role::ScrollView,
                pixels: self.pixels(p.area),
                text: String::new(),
                numeric: Some(numeric),
                toggled: None,
                selected: false,
                disabled: false,
                page: 0,
                news: false,
            };
            out.push((p.layer, p.area, seen));
        }
        // The smallest page around it, and for a page one that is larger.
        let size = |a: &Rect| a.width() * a.height();
        let pages: Vec<_> = out.iter().filter(|o| o.2.role == Role::ScrollView).map(|o| (o.0, o.1, o.2.id)).collect();
        for (layer, area, s) in &mut out {
            let around = pages.iter().filter(|p| {
                p.0 == *layer && p.1.contains(area.center()) && p.2 != s.id && (s.role != Role::ScrollView || size(&p.1) > size(area))
            });
            s.page = around.min_by(|a, b| size(&a.1).total_cmp(&size(&b.1))).map_or(0, |p| p.2);
        }
        // As it is read: line by line, and what is in front last.
        out.sort_by(|a, b| {
            let line = |r: &Rect| (r.center().y / 8.0).round() as i32;
            (rank(a.0), line(&a.1)).cmp(&(rank(b.0), line(&b.1))).then(a.1.min.x.total_cmp(&b.1.min.x))
        });
        out.into_iter().map(|(_, _, s)| s).collect()
    }
}

/// Adds `more` to `text`, unless it says that already.
fn add(text: &mut String, more: &str) {
    if text.is_empty() {
        *text = more.to_owned();
    } else if !text.contains(more) {
        text.push_str(", ");
        text.push_str(more);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{Order, Sense};
    use crate::geometry::{rect, vec2};
    use crate::ui::Ui;

    fn node(ctx: &mut Context, layer: usize, key: &str, role: Role, a: Rect, label: &str) -> Id {
        let id = Id::new(key);
        let screen = ctx.screen;
        let mut ui = Ui::new(ctx, layer, id.with("ui"), screen);
        if role.clickable() {
            ui.interact(id, a, Sense::Click);
        }
        ui.access(id, role, a).unwrap().label(label);
        id
    }

    fn frame(draw: impl FnOnce(&mut Context)) -> Context {
        let mut ctx = Context::new();
        ctx.set_accessibility(true);
        ctx.begin_frame(vec2(360.0, 800.0), 2.0, 0.0, &[]);
        draw(&mut ctx);
        ctx.end_frame();
        ctx
    }

    #[test]
    fn a_button_says_what_is_written_on_it() {
        let ctx = frame(|ctx| {
            let l = ctx.layer(Id::new("page"), Order::Content);
            node(ctx, l, "row", Role::Button, rect(0.0, 100.0, 300.0, 70.0), "Cabin 412");
            node(ctx, l, "more", Role::Button, rect(300.0, 110.0, 48.0, 48.0), "More options");
            node(ctx, l, "title", Role::Label, rect(70.0, 110.0, 200.0, 20.0), "Cabin 412");
            node(ctx, l, "artist", Role::Label, rect(70.0, 132.0, 200.0, 20.0), "Night Ferry");
            node(ctx, l, "about", Role::Label, rect(16.0, 40.0, 200.0, 20.0), "34 songs");
        });
        let seen = ctx.seen();
        let texts: Vec<_> = seen.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, ["34 songs", "Cabin 412, Night Ferry", "More options"]);
        assert_eq!(seen[1].pixels, [0, 200, 600, 340]);
    }

    #[test]
    fn what_is_covered_cannot_be_reached() {
        let ctx = frame(|ctx| {
            let page = ctx.layer(Id::new("page"), Order::Content);
            node(ctx, page, "below", Role::Button, rect(0.0, 500.0, 300.0, 60.0), "Below");
            node(ctx, page, "words", Role::Label, rect(0.0, 600.0, 300.0, 20.0), "Words");
            node(ctx, page, "above", Role::Button, rect(0.0, 100.0, 300.0, 60.0), "Above");
            let sheet = ctx.layer(Id::new("sheet"), Order::Popover);
            let (a, screen) = (rect(0.0, 400.0, 360.0, 400.0), ctx.screen);
            ctx.interact(Id::new("block"), a, screen, sheet, Sense::Click);
            node(ctx, sheet, "choice", Role::Button, rect(0.0, 500.0, 300.0, 60.0), "Choice");
        });
        let texts: Vec<_> = ctx.seen().into_iter().map(|s| s.text).collect();
        assert_eq!(texts, ["Above", "Choice"]);
    }

    #[test]
    fn what_scrolls_holds_what_is_in_it() {
        let ctx = frame(|ctx| {
            let l = ctx.layer(Id::new("page"), Order::Content);
            node(ctx, l, "top", Role::Button, rect(0.0, 40.0, 48.0, 48.0), "Back");
            node(ctx, l, "chip", Role::Button, rect(16.0, 110.0, 80.0, 40.0), "Chip");
            node(ctx, l, "row", Role::Button, rect(0.0, 200.0, 360.0, 64.0), "Row");
            for (key, area, sideways) in
                [("all", rect(0.0, 100.0, 360.0, 600.0), false), ("chips", rect(0.0, 106.0, 360.0, 48.0), true)]
            {
                ctx.pages.push(Page { id: Id::new(key), layer: l, area, sideways, at: 0.0, end: 90.0 });
            }
        });
        let of = |text: &str| ctx.seen().into_iter().find(|s| s.text == text).unwrap().page;
        assert_eq!((of("Back"), of("Chip"), of("Row")), (0, Id::new("chips").0, Id::new("all").0));
        let chips = ctx.seen().into_iter().find(|s| s.id == Id::new("chips").0).unwrap();
        assert_eq!(chips.page, Id::new("all").0);
    }

    #[test]
    fn asking_becomes_input() {
        let mut ctx = frame(|_| {});
        let area = rect(0.0, 100.0, 360.0, 600.0);
        ctx.pages.push(Page { id: Id(3), layer: 0, area, sideways: false, at: 0.0, end: 900.0 });
        ask(Ask::Act(7, Action::Click));
        ask(Ask::Scroll { id: 3, on: true });
        ask(Ask::Scroll { id: 99, on: true });
        let events = events(&ctx);
        assert_eq!(events.len(), 3);
        assert!(matches!(events[0], crate::input::Event::Access(Id(7), Action::Click)));
        assert!(matches!(events[2], crate::input::Event::Scroll(d) if (d.y + 480.0).abs() < 0.1));
    }
}
