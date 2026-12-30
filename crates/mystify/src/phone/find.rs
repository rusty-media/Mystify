//! Home and Search, and the cards both are made of.
use super::{colors::Colors, kit::*, shell::Place};
use crate::library::Rows;
use crate::pages::SEARCH_FILTERS;
use crate::shell::is_track_recent;
use crate::*;

const CARD: f32 = 148.;

impl Desk {
    /// The listener's picture, which opens the settings.
    pub(super) fn phone_settings_sign(&mut self, ui: &mut Ui, a: Rect, x: f32, y: f32, c: Colors) {
        let b = sub(a, x, y, TOUCH, TOUCH);
        let r = tap(ui, "settings", b, tr("Profile and settings"), Corner::Capsule);
        let art = match self.pages.get(&Route::Profile).map(AsRef::as_ref) {
            Some(Page::Profile(p)) => p.avatar.clone(),
            _ => ImageSet::default(),
        };
        if art.sources.is_empty() {
            ui.painter().icon(b.center(), 24., Icon::Gear, c.text)
        } else {
            self.phone_art(ui, b.shrink(9.), &art, true, Icon::User)
        }
        if r.clicked() {
            self.go(Route::Settings)
        }
    }

    pub(super) fn phone_home(&mut self, ui: &mut Ui, a: Rect, place: Place, facet: &str, p: Option<&Page>) {
        let c = place.c;
        let w = a.width();
        let all = across(ui, a);
        ui.painter().gradient(all, 0., c.background_top, c.background, vec2(0., 0.5));
        let data = if let Some(Page::Home(h)) = p { Some(h) } else { None };
        if let Some(h) = data.filter(|h| !h.chips.is_empty()) {
            self.v.chips = h.chips.clone()
        }
        let y = place.top + 8.;
        let greeting = data.map(|h| h.greeting.as_str()).filter(|g| !g.is_empty()).unwrap_or(tr("Home"));
        text(ui, sub(a, SIDE, y, w - SIDE - 8. - TOUCH, TOUCH), greeting, 28., Weight::Bold, c.text);
        self.phone_settings_sign(ui, a, w - 4. - TOUCH, y, c);
        let below = Rect { min: vec2(a.left(), a.top() + y + TOUCH + 4.), max: a.max };
        let clip = ui.clip;
        ui.clip = below.intersect(clip);
        ui.in_rect("home", below, |ui| {
            ScrollArea::new().id("page").height(below.height()).show(ui, |ui| {
                ui.spacing = 0.;
                let mut all: Vec<_> = self.v.chips.iter().map(|x| (x.id.clone(), tr(&x.label).to_owned())).collect();
                if !all.iter().any(|x| x.0.is_empty()) {
                    all.insert(0, (String::new(), tr("All").into()))
                }
                if all.len() > 1 {
                    let labels: Vec<_> = all.iter().map(|x| (x.1.as_str(), x.0 == facet)).collect();
                    if let Some(n) = chips(ui, "facets", &labels) {
                        let next = Route::Home(all[n].0.clone());
                        if next != self.route {
                            // Another choice on the same page, so Back does not go through them.
                            self.switch(next)
                        }
                    }
                }
                self.phone_update(ui, c);
                let Some(h) = data else {
                    let route = self.route.clone();
                    return self.phone_waiting(ui, sub(below, 0., 60., below.width(), (below.height() - 60.).max(1.)), &route);
                };
                if facet.is_empty() {
                    self.releases_seen();
                    let favorites = self.favorite_artists().to_vec();
                    self.phone_shelf(ui, tr("Favorite artists"), &favorites, c)
                }
                let sections = self.extra.home_sections(h);
                let empty = sections.is_empty();
                for (section, grid) in sections {
                    if grid {
                        self.phone_entries(ui, &section.cards, c)
                    } else {
                        self.phone_shelf(ui, &section.title, &section.cards, c)
                    }
                }
                if empty {
                    nothing(ui, Icon::Music, tr("Nothing in this category yet"), tr("Choose another one above"), None);
                }
                ui.space(24.)
            })
        });
        ui.clip = clip
    }

    /// Short cards next to each other, for what is played often.
    fn phone_entries(&mut self, ui: &mut Ui, cards: &[Card], c: Colors) {
        let cols = (ui.available_width() / 200.).round().clamp(2., 4.) as usize;
        let n = if cards.len() > cols { cards.len() - cards.len() % cols } else { cards.len() }.min(cols * 4);
        let wide = (ui.available_width() - 2. * SIDE - (cols - 1) as f32 * 8.) / cols as f32;
        ui.space(8.);
        lines(ui, n.div_ceil(cols), 64., |ui, line, a| {
            for (i, card) in cards[..n].iter().enumerate().skip(line * cols).take(cols) {
                let b = sub(a, SIDE + (i % cols) as f32 * (wide + 8.), 0., wide, 56.);
                ui.painter().fill(b, 8., c.raised);
                let r = tap(ui, ("entry", &card.uri), b, &card.title, 8.);
                let art = sub(b, 0., 0., 56., 56.);
                if crate::pages::is_liked(&card.uri) {
                    self.phone_likes_art(ui, art)
                } else {
                    self.phone_art(ui, if card.round { art.shrink(4.) } else { art }, &card.art, card.round, Icon::Music)
                }
                let on = self.audio.is_context_active(&card.uri);
                let l = clamp(ui, item_title(&card.uri, &card.title), 13., Weight::Semibold, wide - 72., 2);
                ui.painter().text(vec2(b.left() + 64., b.center().y - l.size.y / 2.), &l, if on { c.accent } else { c.text });
                self.phone_card_pressed(ui, &r, card)
            }
        })
    }

    /// Cards in one line that scrolls sideways.
    pub(super) fn phone_shelf(&mut self, ui: &mut Ui, title: &str, cards: &[Card], c: Colors) {
        if cards.is_empty() {
            return;
        }
        ui.space(16.);
        let a = row(ui, TOUCH);
        let label = tr("Show all");
        let more = if cards.len() > 3 { ui.ctx.measure(label, 13., Weight::Semibold).x + 2. * SIDE } else { SIDE };
        text(ui, sub(a, SIDE, 0., a.width() - SIDE - more, TOUCH), title, 20., Weight::Bold, c.text);
        if cards.len() > 3 {
            let b = sub(a, a.width() - more, 0., more, TOUCH);
            let r = tap(ui, ("all", title), b, label, 8.);
            center(ui, b, label, 13., Weight::Semibold, c.muted);
            if r.clicked() {
                self.open_cards_page(ui.ctx, title, None, cards)
            }
        }
        let top = row(ui, CARD + 52.);
        if !top.intersects(&ui.clip) {
            return;
        }
        ui.in_rect(("shelf", title), top, |ui| {
            ScrollArea::horizontal().id("cards").height(top.height()).show(ui, |ui| {
                ui.spacing = 0.;
                ui.space(SIDE);
                for card in cards {
                    let b = ui.allocate(vec2(CARD, top.height()));
                    ui.space(12.);
                    if b.intersects(&ui.clip) {
                        self.phone_card(ui, b, CARD, card, c)
                    }
                }
                ui.space(SIDE - 12.)
            })
        })
    }

    fn phone_card(&mut self, ui: &mut Ui, b: Rect, z: f32, card: &Card, c: Colors) {
        let r = tap(ui, ("card", &card.uri), b, &card.title, 8.);
        self.phone_art(ui, sub(b, 0., 0., z, z), &card.art, card.round, if card.round { Icon::User } else { Icon::Music });
        let on = self.audio.is_context_active(&card.uri) || self.current(&card.uri);
        text(ui, sub(b, 0., z + 6., z, 20.), item_title(&card.uri, &card.title), 14., Weight::Medium, if on { c.accent } else { c.text });
        text(ui, sub(b, 0., z + 26., z, 18.), &i18n::subtitle(&strip_html(&card.subtitle)), 13., Weight::Regular, c.muted);
        self.phone_card_pressed(ui, &r, card)
    }

    pub(super) fn phone_card_pressed(&mut self, ui: &mut Ui, r: &Response, card: &Card) {
        if r.clicked() {
            self.choose(ui.ctx, card, false)
        } else if r.secondary_clicked {
            let menu = self.card_target(card);
            self.popup(ui.ctx, menu)
        }
    }

    /// All cards of a shelf.
    pub(super) fn phone_cards(&mut self, ui: &mut Ui, a: Rect, place: Place, p: &CardPage) {
        let below = self.phone_bar(ui, a, place, tr(&p.title), 1., 0.);
        let clip = ui.clip;
        ui.clip = below.intersect(clip);
        ui.in_rect("cards", below, |ui| {
            ScrollArea::new().id("page").height(below.height()).show(ui, |ui| {
                ui.spacing = 0.;
                ui.space(8.);
                let w = ui.available_width();
                let cols = (w / 180.).round().max(2.) as usize;
                let z = (w - 2. * SIDE - (cols - 1) as f32 * 12.) / cols as f32;
                lines(ui, p.cards.len().div_ceil(cols), z + 60., |ui, line, a| {
                    for (n, card) in p.cards.iter().enumerate().skip(line * cols).take(cols) {
                        let b = sub(a, SIDE + (n % cols) as f32 * (z + 12.), 0., z, z + 52.);
                        self.phone_card(ui, b, z, card, place.c)
                    }
                });
                ui.space(16.)
            })
        });
        ui.clip = clip
    }

    // ----- search -----

    pub(super) fn phone_search(&mut self, ui: &mut Ui, a: Rect, place: Place, p: Option<&Page>) {
        let c = place.c;
        let w = a.width();
        let all = across(ui, a);
        ui.painter().gradient(all, 0., c.background_top, c.background, vec2(0., 0.5));
        let y = place.top + 8.;
        let submit = ui.ctx.input.key(Key::Enter);
        let r = field(ui, "search", sub(a, SIDE, y, w - 2. * SIDE, TOUCH), &mut self.v.query, tr("What do you want to play?"));
        if std::mem::take(&mut self.v.focus_search) {
            ui.ctx.set_focus(Some(r.id));
            ui.ctx.request_repaint()
        }
        self.v.searching = r.focused;
        self.v.editing |= r.focused;
        if r.changed {
            self.v.search_at = Some(ui.ctx.time + 0.31);
            ui.ctx.request_repaint_after(Duration::from_millis(320))
        }
        let submit = submit && r.focused;
        if submit || self.v.search_at.is_some_and(|at| ui.ctx.time >= at) {
            self.v.search_at = None;
            let q = self.v.query.trim().to_owned();
            if submit {
                ui.ctx.set_focus(None);
                if !q.is_empty() {
                    self.extra.remember(&q)
                }
            }
            if let Some(route) = Route::link(&q) {
                ui.ctx.set_focus(None);
                self.go(route)
            } else {
                // Typing on changes the page in place, so Back leaves the search in one step.
                self.route = Route::Search(q);
                self.v.phone.shown = Some(self.route.clone());
                self.v.search_filter = 0;
                let route = self.route.clone();
                self.ensure(&route)
            }
        } else if let Some(at) = self.v.search_at {
            ui.ctx.request_repaint_after(Duration::from_secs_f64((at - ui.ctx.time).max(0.01)))
        }
        let below = Rect { min: vec2(a.left(), a.top() + y + TOUCH + 8.), max: a.max };
        let clip = ui.clip;
        ui.clip = below.intersect(clip);
        let asked = matches!(&self.route, Route::Search(q) if !q.is_empty());
        if !asked || self.v.query.trim().is_empty() {
            self.phone_recent(ui, below, c)
        } else if let Some(Page::Search(s)) = p {
            let key = ("results", self.route.clone(), self.v.search_filter);
            ui.in_rect(key, below, |ui| {
                ScrollArea::new().id("page").height(below.height()).show(ui, |ui| {
                    ui.spacing = 0.;
                    self.phone_results(ui, s, c);
                    ui.space(24.)
                })
            })
        } else {
            let route = self.route.clone();
            self.phone_waiting(ui, below, &route)
        }
        ui.clip = clip
    }

    /// What was opened from the search before.
    fn phone_recent(&mut self, ui: &mut Ui, a: Rect, c: Colors) {
        self.refresh_history(ui.ctx.time, false);
        let items = self.history_items();
        let mut opened = None;
        let mut gone = None;
        ui.in_rect("recent", a, |ui| {
            ScrollArea::new().id("page").height(a.height()).show(ui, |ui| {
                ui.spacing = 0.;
                if items.is_empty() {
                    if self.v.history_loading {
                        spinner(ui, vec2(a.center().x, a.top() + 80.), 0.9)
                    } else {
                        nothing(ui, Icon::Search, tr("Search Mystify"), tr("What you open from the search shows up here"), None);
                    }
                    return;
                }
                caption(ui, tr("Recent searches"));
                lines(ui, items.len(), ROW, |ui, n, a| {
                    let i = &items[n];
                    let title = item_title(&i.uri, &i.title);
                    let r = tap(ui, ("recent", &i.uri), sub(a, 0., 0., a.width() - TOUCH - 4., ROW), title, 0.);
                    let person = i.uri.starts_with("spotify:user:");
                    let round = i.kind == EntityKind::Artist || person || i.uri.starts_with("spotify:author:");
                    self.phone_line(ui, a, title, &i18n::subtitle(&i.subtitle), &i.art, round, self.current(&i.uri), TOUCH, c);
                    if sign(ui, ("forget", &i.uri), a, a.width() - 4. - TOUCH, 12., Icon::Close, 18., tr("Remove from recent searches"), c.muted).clicked() {
                        gone = Some(i.uri.clone())
                    } else if r.clicked() {
                        opened = Some(i.clone())
                    } else if r.secondary_clicked {
                        if let Some(menu) = self.recent_item_menu(i) {
                            self.popup(ui.ctx, menu)
                        }
                    }
                });
                ui.space(8.);
                let a = row(ui, TOUCH);
                let wide = ui.ctx.measure(tr("Clear all"), 15., Weight::Semibold).x + 40.;
                if button(ui, "clear", sub(a, SIDE, 0., wide, TOUCH), tr("Clear all"), None, false) {
                    self.clear_history()
                }
                ui.space(16.)
            })
        });
        if let Some(uri) = gone {
            self.remove_history_item(&uri)
        }
        let Some(i) = opened else { return };
        ui.ctx.set_focus(None);
        if is_track_recent(&i) {
            if self.current(&i.uri) {
                self.toggle()
            } else {
                let t = self.recent_item_track(&i);
                self.single(&t)
            }
            self.remember_history(i)
        } else {
            self.go(Route::link(&i.uri).unwrap_or(Route::Search(i.title)))
        }
    }

    /// Cover and two lines, with `end` left free at the right. What reacts to a press is drawn before.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn phone_line(&mut self, ui: &mut Ui, a: Rect, title: &str, detail: &str, art: &ImageSet, round: bool, on: bool, end: f32, c: Colors) {
        self.phone_art(ui, sub(a, SIDE, 8., COVER, COVER), art, round, if round { Icon::User } else { Icon::Music });
        let left = SIDE + COVER + 12.;
        let room = a.width() - left - end.max(SIDE) - 4.;
        text(ui, sub(a, left, 13., room, 24.), title, 16., Weight::Medium, if on { c.accent } else { c.text });
        text(ui, sub(a, left, 38., room, 20.), detail, 14., Weight::Regular, c.muted)
    }

    fn phone_card_lines(&mut self, ui: &mut Ui, cards: &[Card], c: Colors) {
        lines(ui, cards.len(), ROW, |ui, n, a| {
            let card = &cards[n];
            let title = item_title(&card.uri, &card.title);
            let r = tap(ui, ("line", &card.uri), a, title, 0.);
            let on = self.audio.is_context_active(&card.uri) || self.current(&card.uri);
            self.phone_line(ui, a, title, &i18n::subtitle(&strip_html(&card.subtitle)), &card.art, card.round, on, 0., c);
            self.phone_card_pressed(ui, &r, card)
        })
    }

    fn phone_results(&mut self, ui: &mut Ui, s: &SearchData, c: Colors) {
        let filter = self.v.search_filter.min(SEARCH_FILTERS.len() - 1);
        let labels: Vec<_> = SEARCH_FILTERS.iter().enumerate().map(|(i, l)| (tr(l), i == filter)).collect();
        if let Some(n) = chips(ui, "filters", &labels) {
            self.v.search_filter = n;
            ui.ctx.request_repaint()
        }
        let route = self.route.clone();
        let songs = |limit| Rows { name: tr("Search"), uri: "", tracks: &s.tracks, order: None, own: None, limit, art: true };
        if filter == 0 {
            let kinds = [
                ("Artists", &s.artists),
                ("Albums", &s.albums),
                ("Playlists", &s.playlists),
                ("Podcasts & shows", &s.podcasts),
                ("Episodes", &s.episodes),
                ("Audiobooks", &s.audiobooks),
                ("Profiles", &s.profiles),
                ("Authors", &s.authors),
            ];
            if s.top.is_none() && s.tracks.is_empty() && kinds.iter().all(|k| k.1.is_empty()) {
                let title = tf("Nothing found for “{query}”", &[("query", &ellipsize(self.v.query.trim(), 40))]);
                if nothing(ui, Icon::Search, &title, tr("Check the spelling, or paste a Spotify link"), Some(tr("Clear search"))) {
                    self.v.query.clear();
                    self.v.search_at = Some(ui.ctx.time);
                    self.v.focus_search = true
                }
                return;
            }
            let best = s.top.as_ref().map(|t| match t {
                TopResult::Card(card) => card.clone(),
                TopResult::Track(t) => as_card(t),
            });
            if let Some(card) = best {
                caption(ui, tr("Best match"));
                self.phone_card_lines(ui, std::slice::from_ref(&card), c)
            }
            if !s.tracks.is_empty() {
                caption(ui, tr("Songs"));
                self.phone_songs(ui, &songs(5), c);
                if s.tracks.len() > 5 {
                    let a = row(ui, TOUCH);
                    let r = tap(ui, "all-songs", a, tr("Show all"), 0.);
                    text(ui, sub(a, SIDE, 0., a.width() - 2. * SIDE, TOUCH), tr("Show all"), 14., Weight::Semibold, c.muted);
                    if r.clicked() {
                        self.v.search_filter = 1
                    }
                }
            }
            for (title, cards) in kinds {
                self.phone_shelf(ui, tr(title), cards, c)
            }
            return;
        }
        let groups: &[(&[Card], SearchGroup)] = &match filter {
            2 => vec![(&s.albums[..], SearchGroup::Albums)],
            3 => vec![(&s.playlists[..], SearchGroup::Playlists)],
            4 => vec![(&s.profiles[..], SearchGroup::Profiles)],
            5 => vec![(&s.artists[..], SearchGroup::Artists)],
            6 => vec![(&s.podcasts[..], SearchGroup::Podcasts), (&s.episodes[..], SearchGroup::Episodes)],
            7 => vec![(&s.audiobooks[..], SearchGroup::Audiobooks)],
            8 => vec![(&s.authors[..], SearchGroup::Authors)],
            _ => vec![],
        };
        if filter == 1 && !s.tracks.is_empty() {
            self.phone_songs(ui, &songs(usize::MAX), c);
            return self.search_more(ui, &route, s, SearchGroup::Tracks);
        }
        if groups.iter().all(|g| g.0.is_empty()) {
            nothing(ui, Icon::Search, tr("Nothing here"), tr("Try another filter or query."), None);
            return;
        }
        for (cards, group) in groups {
            if groups.len() > 1 && !cards.is_empty() {
                caption(ui, tr(if *group == SearchGroup::Podcasts { "Podcasts & shows" } else { "Episodes" }))
            }
            self.phone_card_lines(ui, cards, c);
            self.search_more(ui, &route, s, *group)
        }
    }
}
