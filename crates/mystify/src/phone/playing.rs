//! Now Playing and the lyrics, over the whole screen.
use super::{colors::{colors, Colors}, kit::*, sheets::Sheet};
use crate::*;
use rust_glass::accessibility::Action;

/// How far a screen reader goes with one step on the seek line, in seconds.
const STEP: f64 = 10.;

impl Desk {
    pub(super) fn phone_playing(&mut self, ui: &mut Ui, a: Rect, t: &Track, c: Colors) {
        let safe = ui.ctx.safe_area();
        let hue = t.color.or_else(|| self.art.color(&t.art));
        let id = Id::new("phone-wash");
        let wash = match ui.ctx.try_get::<(Option<u32>, Colors, Color)>(id) {
            Some((of, with, wash)) if (of, with) == (hue, c) => wash,
            _ => {
                let wash = hue.map_or(c.background_top, |h| c.wash(h));
                ui.ctx.set(id, (hue, c, wash));
                wash
            }
        };
        ui.painter().fill(a, 0., c.background);
        c.backdrop(&mut ui.painter(), sub(a, 0., 0., a.width(), a.height() * 0.72), wash, vec2(0., 1.));
        let a = Rect { min: vec2(a.left() + safe.left, a.top() + safe.top), max: vec2(a.right() - safe.right, a.bottom() - safe.bottom) };
        let (w, h) = (a.width(), a.height());

        if sign(ui, "close", a, 4., 4., Icon::ChevronDown, 22., tr("Close player"), c.text).clicked() {
            self.v.expanded = false
        }
        if sign(ui, "more", a, w - 4. - TOUCH, 4., Icon::Ellipsis, 22., tr("More options"), c.text).clicked() {
            self.popup(ui.ctx, menus::Menu::track(t.clone(), None))
        }
        let label = self.audio.context_label.clone();
        if !label.is_empty() {
            let b = sub(a, 60., 4., w - 120., TOUCH);
            let r = tap(ui, "source", b, &label, 12.);
            center(ui, sub(b, 0., 5., b.width(), 18.), tr("Playing from"), 12., Weight::Regular, c.muted);
            center(ui, sub(b, 0., 22., b.width(), 20.), &label, 14., Weight::Semibold, c.text);
            if r.clicked() {
                if let Some(route) = Route::link(&self.audio.context_uri) {
                    self.v.expanded = false;
                    self.go(route)
                }
            }
        }

        let side = 24.;
        let y = 4. + TOUCH;
        if w > h {
            // On its side: the cover to the left, everything else beside it.
            let art = (h - y - 12.).min(w * 0.42).max(80.);
            self.phone_cover(ui, sub(a, side, y, art, art), t);
            let x = side + art + side;
            let b = sub(a, x, y, w - x - side, h - y);
            // One line of title, the seek line, the buttons and what is below them.
            let room = (b.height() - 24. - 28. - 44. - 60. - TOUCH).clamp(0., 80.);
            self.phone_controls(ui, b, room, t, c)
        } else {
            let inner = w - 2. * side;
            // Low screens and split windows get a smaller cover rather than cut off buttons.
            let art = inner.min(h - y - 330.).max(96.);
            let room = (h - y - art - self.phone_controls_height(ui, inner, t)).max(0.);
            let top = y + room * 0.17;
            self.phone_cover(ui, sub(a, side + (inner - art) / 2., top, art, art), t);
            let below = top + art + room * 0.22;
            self.phone_controls(ui, sub(a, side, below, inner, h - below), room, t, c)
        }
    }

    fn phone_cover(&mut self, ui: &mut Ui, a: Rect, t: &Track) {
        if !colors().flat {
            ui.painter().shadow(a.shrink(10.), 12., 22., Color::black(0.4))
        }
        self.phone_art(ui, a, &t.art, false, Icon::Music)
    }

    fn phone_controls_height(&self, ui: &mut Ui, w: f32, t: &Track) -> f32 {
        clamp(ui, item_title(&t.uri, &t.title), 24., Weight::Bold, w - 60., 2).size.y + 28. + 44. + 76. + TOUCH
    }

    /// Title, seek line, buttons and the way to lyrics and queue. `room` is what is left between them.
    fn phone_controls(&mut self, ui: &mut Ui, a: Rect, room: f32, t: &Track, c: Colors) {
        let inner = a.width();
        let low = a.height() < 270.;
        let title = clamp(ui, item_title(&t.uri, &t.title), if low { 20. } else { 24. }, Weight::Bold, inner - 60., if low { 1 } else { 2 });
        let titles = title.size.y + 28.;
        ui.painter().text(a.min, &title, c.text);
        speak(ui, sub(a, 0., 0., inner - 60., title.size.y), item_title(&t.uri, &t.title));
        let artist = sub(a, 0., titles - 24., inner - 60., 24.);
        self.phone_artists(ui, artist, t, c);
        if t.narration.is_none() {
            let on = self.saved(&t.uri);
            let (icon, label) = if on { (Icon::Heart, tr("Remove from Liked Songs")) } else { (Icon::HeartOutline, tr("Add to Liked Songs")) };
            let r = sign(ui, "heart", a, inner - TOUCH + 11., (titles - TOUCH) / 2., icon, 26., label, if on { c.accent } else { c.text });
            if r.clicked() {
                self.press_heart(ui.ctx, t, r.rect)
            }
        }
        let mut y = titles + room * 0.17;
        self.phone_seek(ui, sub(a, 0., y, inner, 44.), c);
        y += 44. + room * 0.12;

        let step = (inner - TOUCH) / 4.;
        // Smaller where it would lie on the buttons next to it.
        let big = (2. * (step - 20.)).clamp(54., if low { 60. } else { 76. });
        let middle = y + big / 2.;
        let b = Rect::from_center_size(vec2(a.center().x, a.top() + middle), vec2(big, big));
        let playing = self.audio.is_playing();
        let r = row_hit(ui, "toggle", b, if playing { tr("Pause") } else { tr("Play") });
        let down = press(ui, &r);
        ui.painter().fill(b.shrink(down * 2.), Corner::Capsule, c.accent);
        if self.audio.audio_loading || self.v.pending_play.is_some() {
            let id = r.id.with("busy");
            let turn = (ui.ctx.time * 5.) as f32;
            ui.ctx.set(id, true);
            ui.painter().arc(b.center(), 13., 3., turn, 4.2, c.on_accent, c.on_accent);
            ui.ctx.request_repaint()
        } else {
            ui.painter().icon(b.center(), 32., if playing { Icon::Pause } else { Icon::Play }, c.on_accent)
        }
        if r.clicked() {
            self.toggle()
        }
        let dj = self.audio.context_uri == mystify_core::dj::URI;
        let shuffle = self.audio.shuffle && !dj;
        let repeat = self.audio.repeat;
        let signs = [
            (0., Self::shuffle_style_icon(self.shuffle_mode()), 24., tr("Shuffle"), shuffle),
            (1., Icon::SkipBack, 32., tr("Previous"), false),
            (3., Icon::SkipForward, 32., tr("Next"), false),
            (4., if repeat == RepeatMode::Track { Icon::RepeatOne } else { Icon::Repeat }, 24., match repeat {
                RepeatMode::Off => tr("Repeat is off"),
                RepeatMode::Context => tr("Repeating all"),
                RepeatMode::Track => tr("Repeating this song"),
            }, repeat != RepeatMode::Off),
        ];
        for (i, (slot, icon, size, label, on)) in signs.into_iter().enumerate() {
            let choice = i == 0 || i == 3;
            if i == 0 && dj {
                continue;
            }
            let color = if on { c.accent } else if choice { c.muted } else { c.text };
            let r = sign(ui, ("step", i), a, slot * step, middle - TOUCH / 2., icon, size, label, color);
            if on {
                // What is on has a dot too, not only a color.
                ui.painter().fill(Rect::from_center_size(r.rect.center() + vec2(0., 20.), vec2(4., 4.)), Corner::Capsule, c.accent)
            }
            if r.clicked() {
                match i {
                    0 => self.toggle_shuffle_active(),
                    1 => self.skip(-1),
                    2 => self.skip(1),
                    _ => self.cycle_repeat_active(),
                }
            } else if r.secondary_clicked && i == 0 {
                self.popup(ui.ctx, menus::Menu::ShuffleStyle)
            }
        }
        y += big + room * 0.18;

        let device = self.phone_device();
        let device = device.as_deref().unwrap_or(tr("This phone"));
        let buttons = [(Icon::Smartphone, device), (Icon::Lyrics, tr("Lyrics")), (Icon::MusicQueue, tr("Queue"))];
        let chip = y.min(a.height() - TOUCH);
        let mut widths = buttons.map(|(_, label)| ui.ctx.measure(label, 13., Weight::Medium).x);
        // Names of devices and translations can be long. Then the longest gives way.
        // Where that is not enough, the names matter more than the signs.
        let signs = widths.iter().sum::<f32>() <= inner - 16. - 3. * 44. || inner >= 280.;
        let beside = if signs { 24. } else { 0. };
        let most = inner - 16. - 3. * (20. + beside);
        while widths.iter().sum::<f32>() > most {
            let longest = widths.iter().copied().fold(0., f32::max);
            for w in &mut widths {
                if *w == longest {
                    *w = (longest - 4.).max(10.)
                }
            }
            if longest <= 14. {
                break;
            }
        }
        let around = (inner - 16. - widths.iter().sum::<f32>()) / 3.;
        let mut x = 0.;
        for (i, ((icon, label), tw)) in buttons.into_iter().zip(widths).enumerate() {
            let b = sub(a, x, chip, tw + around, TOUCH);
            x += b.width() + 8.;
            let r = row_hit(ui, ("way", i), b, label);
            let down = press(ui, &r).clamp(0., 1.);
            ui.painter().fill(b, Corner::Capsule, c.raised.lerp(c.pressed, down));
            ui.painter().stroke(b, Corner::Capsule, 1., c.line);
            let left = b.center().x - (tw + beside) / 2.;
            if signs {
                ui.painter().icon(vec2(left + 9., b.center().y), 18., icon, c.text)
            }
            text(ui, rect(left + beside, b.top(), tw + 2., TOUCH), label, 13., Weight::Medium, c.text);
            if r.clicked() {
                match i {
                    0 => self.v.phone.sheet = Some(Sheet::Devices),
                    1 => self.v.lyrics_open = true,
                    _ => self.v.pane = Pane::Queue,
                }
                ui.ctx.request_repaint()
            }
        }
    }

    /// The names of the artists. A press opens the first one, or asks which.
    fn phone_artists(&mut self, ui: &mut Ui, a: Rect, t: &Track, c: Colors) {
        let names = i18n::label(&t.artist_names);
        let known: Vec<_> = t.artists.iter().filter(|x| !x.uri.is_empty()).cloned().collect();
        let wide = (ui.ctx.measure(names, 16., Weight::Regular).x + 2.).min(a.width());
        // Taller than the line, down to where the seek line starts.
        let r = tap(ui, "artists", rect(a.left(), a.top() - 12., wide.max(TOUCH), TOUCH), names, 8.);
        text(ui, a, names, 16., Weight::Regular, c.muted);
        if r.clicked() {
            match known.as_slice() {
                [] => (),
                [one] => {
                    self.v.expanded = false;
                    self.open(ui.ctx, &one.uri)
                }
                _ => self.v.phone.sheet = Some(Sheet::Artists(known)),
            }
        }
    }

    fn phone_seek(&mut self, ui: &mut Ui, a: Rect, c: Colors) {
        let duration = self.audio.duration_ms;
        // The line is thin, but a finger reaches it 24 points to both sides.
        let r = ui.interact(ui.make_id("seek"), rect(a.left() - 8., a.top() - 14., a.width() + 16., TOUCH), Sense::Drag);
        if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Slider, r.rect) {
            n.label(tr("Seek"));
            let at = self.audio.position_ms as f64 / 1000.;
            n.numeric(at, 0., duration as f64 / 1000., Some(STEP));
        }
        // A screen reader moves it in steps, and those also come as arrow keys.
        for (action, key, by) in [(Action::Increment, Key::Right, STEP), (Action::Decrement, Key::Left, -STEP)] {
            if ui.ctx.access_requested(r.id, &action) {
                ui.ctx.input.take_key(key);
                let to = self.audio.position_ms as f64 + by * 1000.;
                self.seek_active(to.clamp(0., duration as f64) as u64)
            }
        }
        let under = r.pointer.map(|p| ((p.x - a.left()) / a.width()).clamp(0., 1.));
        if duration > 0 {
            if r.held {
                self.v.seek = under.or(self.v.seek)
            } else if let Some(at) = self.v.seek.filter(|_| r.released) {
                self.v.seek = None;
                self.seek_active((duration as f32 * at) as u64)
            }
        }
        let at = self.v.seek.unwrap_or_else(|| self.phone_progress());
        let line = sub(a, 0., 8., a.width(), 4.);
        let grown = ui.ctx.animate_bool(r.id.with("held"), r.held, Tuning::SNAP);
        ui.painter().fill(line, Corner::Capsule, c.text.fade(0.24));
        ui.painter().fill(rect(line.left(), line.top(), line.width() * at, 4.), Corner::Capsule, c.text);
        ui.painter().fill(Rect::from_center_size(vec2(line.left() + line.width() * at, line.center().y), Vec2::splat(14. + 6. * grown)), Corner::Capsule, c.text);
        text(ui, sub(a, 0., 22., 90., 18.), &format_ms((duration as f32 * at) as u64), 13., Weight::Regular, c.muted);
        right(ui, sub(a, 0., 22., a.width(), 18.), &format_ms(duration), 13., Weight::Regular, c.muted)
    }

    pub(super) fn phone_lyrics(&mut self, ui: &mut Ui, a: Rect, t: &Track) {
        let safe = ui.ctx.safe_area();
        // Lyrics are white in every theme, so what is behind them stays dark.
        let hue = Color::hex(t.color.or_else(|| self.art.color(&t.art)).unwrap_or(0x4b4460));
        ui.painter().fill(a, 0., Color::hex(0x0d0c11));
        if !colors().flat {
            ui.painter().gradient(a, 0., hue.lerp(Color::BLACK, 0.62), hue.lerp(Color::BLACK, 0.84), vec2(0., 1.))
        }
        let a = Rect { min: vec2(a.left() + safe.left, a.top() + safe.top), max: vec2(a.right() - safe.right, a.bottom() - safe.bottom) };
        if sign(ui, "close", a, 4., 4., Icon::ChevronDown, 22., tr("Close panel"), Color::WHITE).clicked() {
            self.v.lyrics_open = false
        }
        let w = a.width();
        center(ui, sub(a, 60., 8., w - 120., 22.), item_title(&t.uri, &t.title), 15., Weight::Semibold, Color::WHITE);
        center(ui, sub(a, 60., 28., w - 120., 20.), i18n::label(&t.artist_names), 13., Weight::Regular, Color::white(0.72));
        let on = self.audio.is_playing();
        if sign(ui, "play", a, w - 4. - TOUCH, 4., if on { Icon::Pause } else { Icon::Play }, 24., if on { tr("Pause") } else { tr("Play") }, Color::WHITE).clicked() {
            self.toggle()
        }
        let b = sub(a, SIDE, 64., w - 2. * SIDE, a.height() - 64.);
        let light = std::mem::replace(&mut ui.ctx.theme.dark, true);
        self.verse(ui, b, t, self.audio.position_ms, false);
        ui.ctx.theme.dark = light;
    }
}
