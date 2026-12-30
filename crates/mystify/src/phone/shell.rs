//! The frame around the pages for phones: tabs, small player, the pages over them and the way back.
use super::{colors::{colors, Colors}, kit::*, leave, sheets, take_back};
use crate::*;

const TABS: f32 = 64.;
const PLAYER: f32 = 64.;

/// What the phone interface remembers besides [`View`].
#[derive(Default)]
pub struct State {
    /// The tab that the open page belongs to.
    pub tab: usize,
    pub sheet: Option<sheets::Sheet>,
    /// Where the page came from, for its way in.
    pub shown: Option<Route>,
    pub shown_at: f64,
    pub returning: bool,
    /// The song that is being moved in the queue, and how far.
    pub moving: Option<(usize, f32)>,
}

/// Where a page is drawn: what covers its upper edge, and the colors.
#[derive(Clone, Copy)]
pub struct Place {
    pub top: f32,
    pub c: Colors,
}

const HOME: usize = 0;
const SEARCH: usize = 1;
const LIBRARY: usize = 2;

/// The tab that a page is the first page of.
fn tab_of(r: &Route) -> Option<usize> {
    match r {
        Route::Home(_) => Some(HOME),
        Route::Search(_) => Some(SEARCH),
        Route::Library(folder) if folder.is_empty() => Some(LIBRARY),
        _ => None,
    }
}

impl Desk {
    /// Closes what is on top, or goes back a page. Returns whether there was anything to leave.
    fn phone_back(&mut self, ctx: &mut Context) -> bool {
        let dialog = self.v.menu.is_some()
            || self.v.save_menu.is_some()
            || self.v.credits.is_some()
            || self.v.artist_modal.is_some()
            || self.dj.open
            || self.updater.visible();
        if dialog {
            // They close themselves on Escape, one after the other.
            ctx.input.keys.push((Key::Escape, Default::default()));
        } else if ctx.close_popups() {
        } else if self.v.phone.sheet.take().is_some() {
            ctx.request_repaint()
        } else if self.v.pane != Pane::None {
            self.v.pane = Pane::None
        } else if self.v.lyrics_open {
            self.v.lyrics_open = false
        } else if self.v.expanded {
            self.v.expanded = false
        } else if self.v.library_search && tab_of(&self.route) == Some(LIBRARY) {
            self.search_library(ctx, false)
        } else if self.v.playlist_find_open {
            self.close_playlist_find(ctx)
        } else if !self.v.past.is_empty() {
            self.v.phone.returning = true;
            self.history_back()
        } else if self.route != Route::home() {
            self.v.phone.returning = true;
            self.switch(Route::home())
        } else {
            return false;
        }
        ctx.set_focus(None);
        ctx.request_repaint();
        true
    }

    /// Before anything else looks at the input of this frame.
    pub(crate) fn phone_input(&mut self, ctx: &mut Context) {
        // The page of the release has the news, and most of them are about the desktop.
        self.news = None;
        let asked = take_back();
        if (ctx.input.take_back() || asked) && !self.phone_back(ctx) {
            leave()
        }
    }

    /// The whole interface, below menus and dialogs.
    pub(crate) fn phone_layout(&mut self, ctx: &mut Context) {
        let c = colors();
        c.apply(ctx);
        // The desktop fills these for its own layout.
        self.v.floating = [Rect::default(); 4];
        self.v.library_typing = false;
        self.v.playlist_find_typing = false;
        self.v.rail = false;
        // The panel of the DJ rises from between the tabs.
        self.dj.anchor = rect(ctx.screen.center().x - 18., ctx.screen.bottom() - ctx.safe_area().bottom - 50., 36., 36.);
        self.v.next_transition = None;
        let (screen, safe, keyboard) = (ctx.screen, ctx.safe_area(), ctx.keyboard_height());
        ctx.background().fill(screen, 0., c.background);
        // Without tabs while somebody types, or nothing would be left of the page.
        let typing = keyboard > 0.;
        let across = screen.width() > screen.height();
        let playing = self.audio.now_playing.is_some();
        let foot = if typing {
            keyboard.max(safe.bottom)
        } else {
            safe.bottom + TABS + if playing && !across { PLAYER + 8. } else { 0. }
        };
        let body = Rect { min: vec2(safe.left, 0.), max: vec2(screen.right() - safe.right, screen.bottom() - foot) };

        if let Some(tab) = tab_of(&self.route) {
            self.v.phone.tab = tab
        }
        if self.v.phone.shown.as_ref() != Some(&self.route) {
            let first = self.v.phone.shown.is_none();
            self.v.phone.shown = Some(self.route.clone());
            self.v.phone.shown_at = if first { f64::NEG_INFINITY } else { ctx.time };
        }
        let quick = self.extra.reduce || ctx.theme.reduce_motion;
        let rise = |ctx: &mut Context, name: &str, on: bool| {
            if quick { f32::from(on) } else { ctx.animate_bool(Id::new(("phone-rise", name)), on, Tuning::new(0.34, 1.)).clamp(0., 1.) }
        };
        let song = self.audio.now_playing.clone();
        self.v.expanded &= song.is_some();
        self.v.lyrics_open &= song.is_some();
        // The only side panel here is the queue. Lyrics have a page.
        match self.v.pane {
            Pane::Lyrics => {
                self.v.pane = Pane::None;
                self.v.lyrics_open = song.is_some()
            }
            Pane::Connect | Pane::AudioOutput => {
                self.v.pane = Pane::None;
                self.v.phone.sheet = Some(sheets::Sheet::Devices)
            }
            Pane::Details | Pane::Friends => self.v.pane = Pane::None,
            Pane::Queue | Pane::None => (),
        }
        let playing_up = rise(ctx, "playing", self.v.expanded);
        let lyrics_up = rise(ctx, "lyrics", self.v.lyrics_open);
        let queue_up = rise(ctx, "queue", self.v.pane == Pane::Queue);
        // What is covered entirely is not drawn at all.
        let covered = playing_up.max(lyrics_up).max(queue_up) >= 1.;
        if !covered {
            self.phone_page(ctx, body, Place { top: safe.top, c });
            if !typing {
                self.phone_foot(ctx, foot, across, c)
            }
        }
        self.v.page_targets = self.v.right_targets.len();
        let Some(song) = song else {
            if queue_up > 0. {
                self.v.pane = Pane::None
            }
            return self.phone_sheet(ctx, c);
        };
        let from = |up: f32| screen.translate(vec2(0., screen.height() * (1. - up)));
        if playing_up > 0. && lyrics_up.max(queue_up) < 1. {
            let a = from(playing_up);
            over(ctx, "playing", Order::Window, a, |ui| self.phone_playing(ui, a, &song, c))
        }
        if lyrics_up > 0. {
            let a = from(lyrics_up);
            over(ctx, "lyrics", Order::Popover, a, |ui| self.phone_lyrics(ui, a, &song))
        }
        if queue_up > 0. {
            let a = from(queue_up);
            over(ctx, "queue", Order::Popover, a, |ui| self.phone_queue(ui, a, &song, c))
        }
        self.phone_sheet(ctx, c)
    }

    fn phone_page(&mut self, ctx: &mut Context, body: Rect, place: Place) {
        let route = self.route.clone();
        self.ensure(&route);
        let page = self.pages.get(&route).cloned();
        let t = if self.extra.reduce || ctx.theme.reduce_motion { 1. } else { ((ctx.time - self.v.phone.shown_at) / 0.2).clamp(0., 1.) as f32 };
        if t < 1. {
            ctx.request_repaint()
        } else {
            self.v.phone.returning = false
        }
        let left = 1. - (1. - t).powi(3);
        let from = if self.v.phone.returning { -24. } else { 24. };
        let id = Id::new("phone-page");
        let layer = ctx.layer(id, Order::Content);
        let a = body.translate(vec2(from * (1. - left), 0.));
        let mut ui = Ui::new(ctx, layer, id, a);
        ui.clip = Rect { min: vec2(0., 0.), max: vec2(ui.ctx.screen.right(), body.bottom()) };
        ui.opacity = left;
        ui.spacing = 0.;
        let ui = &mut ui;
        // Each page keeps its place. The search is one page, or its field would be another after each word.
        let key = if let Route::Search(_) = &route { Route::Search(String::new()) } else { route.clone() };
        ui.in_rect(&key, a, |ui| {
            ui.spacing = 0.;
            match (&route, page.as_deref()) {
                (Route::Home(facet), p) => self.phone_home(ui, a, place, facet, p),
                (Route::Search(_), p) => self.phone_search(ui, a, place, p),
                (Route::Library(folder), _) => self.phone_library(ui, a, place, folder),
                (Route::Settings, _) => self.phone_settings(ui, a, place),
                (_, Some(p @ (Page::List(_) | Page::Album(_) | Page::Artist(_) | Page::Track(_) | Page::Show(..)))) => self.phone_list(ui, a, place, p),
                (_, Some(Page::Cards(p))) => self.phone_cards(ui, a, place, p),
                (Route::LikedBy(artist), _) => self.phone_liked_by(ui, a, place, artist),
                (Route::Recents(from), Some(Page::Recent(r))) => self.phone_recents(ui, a, place, *from, r),
                (_, Some(Page::User(p))) => self.phone_user(ui, a, place, p),
                (_, Some(Page::Episode(e))) => self.phone_episode(ui, a, place, e),
                (_, p) => self.phone_other(ui, a, place, &route, p),
            }
        })
    }

    /// The bar over a page that is not the first of its tab. Returns what is below it.
    pub(super) fn phone_bar(&mut self, ui: &mut Ui, a: Rect, place: Place, title: &str, shown: f32, signs: f32) -> Rect {
        if sign(ui, "back", a, 4., place.top, Icon::ChevronLeft, 24., tr("Back"), place.c.text).clicked() {
            self.phone_back(ui.ctx);
        }
        let b = sub(a, 56., place.top, a.width() - 60. - signs.max(SIDE), TOUCH);
        text(ui, b, title, 18., Weight::Bold, place.c.text.fade(shown));
        Rect { min: vec2(a.left(), a.top() + place.top + TOUCH), max: a.max }
    }

    /// Pages without a layout of their own for phones yet.
    fn phone_other(&mut self, ui: &mut Ui, a: Rect, place: Place, route: &Route, p: Option<&Page>) {
        let title = match route {
            Route::Releases => tr("What's New"),
            Route::Listening => tr("Listening history"),
            _ => "",
        };
        let below = self.phone_bar(ui, a, place, title, 1., 0.);
        if p.is_none() && route.loads() {
            return self.phone_waiting(ui, below, route);
        }
        ui.in_rect("other", below, |ui| {
            ScrollArea::new().id("page").height(below.height()).show(ui, |ui| {
                let at = ui.next_pos();
                let inner = rect(at.x + SIDE, at.y + 8., below.width() - 2. * SIDE, 1.0e5);
                let used = ui.in_rect_sized("inner", inner, |ui| self.page(ui, route, p)).1;
                row(ui, used.y + 24.);
            })
        })
    }

    /// While a page loads, and when it could not.
    pub(super) fn phone_waiting(&mut self, ui: &mut Ui, a: Rect, route: &Route) {
        ui.in_rect("waiting", a, |ui| {
            ui.spacing = 0.;
            match self.errors.get(route).copied() {
                Some(why) => {
                    if nothing(ui, Icon::Wifi, tr("Couldn’t open this page"), why, Some(tr("Try again"))) {
                        self.reload(route.clone())
                    }
                }
                None => {
                    let mid = vec2(a.center().x, a.top() + (a.height() * 0.4).min(220.));
                    spinner(ui, mid, 0.9)
                }
            }
        })
    }

    fn phone_foot(&mut self, ctx: &mut Context, height: f32, across: bool, c: Colors) {
        let (screen, safe) = (ctx.screen, ctx.safe_area());
        let a = Rect { min: vec2(0., screen.bottom() - height), max: screen.max };
        let inner = Rect { min: vec2(safe.left, a.top()), max: vec2(screen.right() - safe.right, screen.bottom() - safe.bottom) };
        over(ctx, "foot", Order::Bar, a, |ui| {
            ui.painter().fill(a, 0., c.surface);
            ui.painter().fill(sub(a, 0., 0., a.width(), 1.), 0., c.line);
            let song = self.audio.now_playing.clone();
            // On its side a phone is too low for two bars, but wide enough for both in one.
            let tabs = match &song {
                Some(t) if across => {
                    let half = inner.width() * 0.5;
                    self.phone_small_player(ui, sub(inner, 8., 4., half - 8., TABS - 8.), t, c);
                    sub(inner, half, 0., half, TABS)
                }
                Some(t) => {
                    self.phone_small_player(ui, sub(inner, 8., 8., inner.width() - 16., PLAYER), t, c);
                    sub(inner, 0., PLAYER + 8., inner.width(), TABS)
                }
                None => sub(inner, 0., 0., inner.width(), TABS),
            };
            let each = tabs.width() / 3.;
            for (i, (label, icon)) in [("Home", Icon::Home), ("Search", Icon::Search), ("Library", Icon::Library)].into_iter().enumerate() {
                let b = sub(tabs, i as f32 * each, 0., each, TABS);
                let on = i == self.v.phone.tab;
                let r = row_hit(ui, ("tab", i), b, tr(label));
                ui.ctx.access_describe(r.id, |n| {
                    n.role = rust_glass::accessibility::Role::Tab;
                    n.selected(on);
                });
                let down = press(ui, &r).clamp(0., 1.);
                let color = if on { c.accent } else { c.muted }.lerp(c.text, down * 0.6);
                ui.painter().icon(vec2(b.center().x, b.top() + 24.), 24., icon, color);
                center(ui, sub(b, 2., 40., each - 4., 18.), tr(label), 12., if on { Weight::Bold } else { Weight::Medium }, color);
                if r.clicked() {
                    self.phone_tab(ui.ctx, i)
                }
            }
        })
    }

    fn phone_tab(&mut self, ctx: &mut Context, tab: usize) {
        let first = match tab {
            HOME => Route::home(),
            SEARCH => Route::Search(String::new()),
            _ => Route::library(),
        };
        if tab_of(&self.route) == Some(tab) && tab == SEARCH {
            // Pressed again, the search is ready for the next one.
            self.v.focus_search = true
        } else if first != self.route {
            self.go(first)
        }
        ctx.request_repaint()
    }

    fn phone_small_player(&mut self, ui: &mut Ui, a: Rect, t: &Track, c: Colors) {
        ui.painter().fill(a, 12., c.raised);
        let art = a.height() - 16.;
        let words = a.width() - art - 20. - 2. * TOUCH - 8.;
        let open = sub(a, 0., 0., a.width() - 2. * TOUCH - 4., a.height());
        let r = tap(ui, "expand", open, tr("Expand player"), 12.);
        self.phone_art(ui, sub(a, 8., 8., art, art), &t.art, false, Icon::Music);
        let mid = a.height() / 2.;
        text(ui, sub(a, art + 20., mid - 21., words, 22.), item_title(&t.uri, &t.title), 15., Weight::Semibold, c.text);
        text(ui, sub(a, art + 20., mid, words, 20.), i18n::label(&t.artist_names), 13., Weight::Regular, c.muted);
        self.phone_play_sign(ui, a, a.width() - 4. - 2. * TOUCH, mid - TOUCH / 2., c.text);
        if sign(ui, "next", a, a.width() - 4. - TOUCH, mid - TOUCH / 2., Icon::SkipForward, 24., tr("Next"), c.text).clicked() {
            self.skip(1)
        }
        let line = sub(a, 12., a.height() - 3., a.width() - 24., 2.);
        ui.painter().fill(line, Corner::Capsule, c.pressed);
        ui.painter().fill(rect(line.left(), line.top(), line.width() * self.phone_progress(), 2.), Corner::Capsule, c.accent);
        if r.clicked() {
            self.v.expanded = true;
            ui.ctx.request_repaint()
        } else if r.secondary_clicked {
            self.popup(ui.ctx, menus::Menu::track(t.clone(), None))
        }
    }

    /// How much of the song has played, from 0 to 1.
    pub(super) fn phone_progress(&self) -> f32 {
        (self.audio.position_ms as f32 / self.audio.duration_ms.max(1) as f32).clamp(0., 1.)
    }

    fn phone_play_sign(&mut self, ui: &mut Ui, a: Rect, x: f32, y: f32, color: Color) {
        if self.audio.audio_loading || self.v.pending_play.is_some() {
            return spinner(ui, sub(a, x, y, TOUCH, TOUCH).center(), 0.9);
        }
        let on = self.audio.is_playing();
        let (icon, label) = if on { (Icon::Pause, tr("Pause")) } else { (Icon::Play, tr("Play")) };
        if sign(ui, "play", a, x, y, icon, 24., label, color).clicked() {
            self.toggle()
        }
    }
}
