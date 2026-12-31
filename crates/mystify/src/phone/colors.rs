//! The colors of the phone interface, made from the theme that the desktop uses too.
//!
//! There is no second palette: a preset, the listener's own theme file, an extension or the color of
//! a cover changes [`css::active`], and the tokens follow. All surfaces are opaque, so nothing behind
//! them has to be blurred or mixed again while a list scrolls. Read [`colors`] once per frame and
//! pass it on; it only computes when the theme has changed. `docs/android-colors.md` says what each
//! token is for.
use crate::css::{self, CustomTheme};
use rust_glass::prelude::*;
use std::cell::Cell;

/// What small text needs against what is behind it (WCAG AA).
const READABLE: f32 = 4.5;
const DANGER: Color = Color::hex(0xff485c);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    /// Behind everything, and the upper end of its gradient.
    pub background: Color,
    pub background_top: Color,
    /// Tab bar and small player.
    pub surface: Color,
    /// Cards, fields and chips.
    pub raised: Color,
    /// A row, card or button under the finger.
    pub pressed: Color,
    /// Sheets, menus and dialogs.
    pub overlay: Color,
    pub text: Color,
    /// Artists, details, tabs that are not open.
    pub muted: Color,
    /// Hints and times.
    pub faint: Color,
    /// The play button, the open tab, what is on. Also readable as text.
    pub accent: Color,
    pub on_accent: Color,
    /// Between rows and around surfaces. Decoration only: it is too faint to carry meaning.
    pub line: Color,
    /// Deleting and errors, always with a word or an icon.
    pub danger: Color,
    /// Over the page while a sheet is open. The only token that lets something through.
    pub scrim: Color,
    /// The theme has one color behind everything. Then there are no gradients and shadows either,
    /// and each pixel is covered as rarely as possible.
    pub flat: bool,
}

/// The tokens of the theme that is active on this thread.
pub fn colors() -> Colors {
    thread_local! {
        static LAST: Cell<Option<(CustomTheme, Colors)>> = const { Cell::new(None) };
    }
    let theme = css::active();
    match LAST.get() {
        Some((of, colors)) if of == theme => colors,
        _ => {
            let colors = Colors::of(&theme);
            LAST.set(Some((theme, colors)));
            colors
        }
    }
}

impl Colors {
    fn of(t: &CustomTheme) -> Self {
        let solid = |c: Option<Color>, below: Color| c.map(|c| below.lerp(c.alpha(1.), c.a));
        let top = solid(t.bg_top, Color::BLACK).unwrap_or(Color::hex(0x211c38));
        let background = solid(t.bg_bottom, Color::BLACK).unwrap_or(Color::hex(0x090911));
        // The glass version has no colors for panels, since glass takes on what is behind it.
        let surface = solid(t.panel, background).unwrap_or(background.lerp(top, 0.6));
        let pole = away_from(&[luminance(surface)]);
        // The same step looks twice as strong on a light surface.
        let step = |by: f32| surface.lerp(pole, if pole == Color::BLACK { by / 2. } else { by });
        let raised = solid(t.raised, surface).unwrap_or(step(0.08));
        let pressed = solid(t.hover, surface).unwrap_or(step(0.16));
        let overlay = solid(t.popup, surface).unwrap_or(raised);
        let behind = [background, top, surface, raised, overlay, pressed].map(luminance);
        let on_any = |c: Color| readable(c.alpha(1.), &behind);
        let accent = on_any(t.accent.unwrap_or(crate::ACCENT));
        Self {
            background,
            background_top: top,
            surface,
            raised,
            pressed,
            overlay,
            text: strongest(t.text.unwrap_or(crate::WHITE), &behind),
            muted: on_any(t.muted.unwrap_or(crate::MUTED)),
            faint: on_any(t.faint.unwrap_or(crate::FAINT)),
            accent,
            on_accent: strongest(t.play_color.or(t.ink).unwrap_or(crate::INK), &[luminance(accent)]),
            line: solid(t.panel_border, surface).unwrap_or(step(0.12)),
            danger: on_any(DANGER),
            scrim: Color::black(0.6),
            flat: top == background,
        }
    }

    /// The top of a page about a cover, which fades to `background` below it: one gradient in place
    /// of a blurred picture. `cover` is `0xRRGGBB`. Ask once per cover.
    pub fn wash(&self, cover: u32) -> Color {
        if self.flat {
            return self.background;
        }
        let texts = [self.text, self.muted].map(luminance);
        let wanted = self.background.lerp(Color::hex(cover), 0.55);
        until(wanted, self.background, |c| texts.iter().all(|&t| contrast(luminance(c), t) >= READABLE))
    }

    /// The gradient from `top` to `background` behind a page. Flat themes have none: the window is
    /// cleared to `background` already.
    pub fn backdrop(&self, painter: &mut rust_glass::Painter, area: Rect, top: Color, to: Vec2) {
        if !self.flat {
            painter.gradient(area, 0., top, self.background, to)
        }
    }

    /// Lets the widgets of `rust-glass` use the tokens too. Glass becomes a plain surface, so the
    /// renderer keeps no copies of the picture to blur.
    pub fn apply(&self, ctx: &mut Context) {
        ctx.set_flat_surface(Some(self.overlay));
        ctx.clear_color = self.background;
        ctx.theme.accent = self.accent;
        ctx.theme.dark = luminance(self.background) < 0.18;
    }
}

/// Relative luminance after WCAG. [`Color::luma`] is quicker, but does not give their contrast.
fn luminance(c: Color) -> f32 {
    let linear = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// White or black, whichever stands out more from all of `behind`.
fn away_from(behind: &[f32]) -> Color {
    let worst = |l: f32| behind.iter().map(|&b| contrast(l, b)).fold(f32::MAX, f32::min);
    if worst(1.) >= worst(0.) { Color::WHITE } else { Color::BLACK }
}

fn is_readable(c: Color, behind: &[f32]) -> bool {
    let l = luminance(c);
    behind.iter().all(|&b| contrast(l, b) >= READABLE)
}

/// `c`, moved towards white or black only as far as it takes to be read on all of `behind`.
fn readable(c: Color, behind: &[f32]) -> Color {
    until(c, away_from(behind), |c| is_readable(c, behind))
}

/// `c`, or white or black if it cannot be read. For what has to stand out from [`readable`] colors.
fn strongest(c: Color, behind: &[f32]) -> Color {
    let c = c.alpha(1.);
    if is_readable(c, behind) { c } else { away_from(behind) }
}

/// The first color on the way from `from` to `to` that is `good`, or `to`.
fn until(from: Color, to: Color, good: impl Fn(Color) -> bool) -> Color {
    if good(from) {
        return from;
    }
    let (mut low, mut high) = (0., 1.);
    for _ in 0..7 {
        let middle = (low + high) / 2.;
        if good(from.lerp(to, middle)) { high = middle } else { low = middle }
    }
    from.lerp(to, high)
}

#[cfg(test)]
mod tests;
