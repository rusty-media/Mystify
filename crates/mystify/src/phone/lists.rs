//! Library, playlists, albums, artists and podcasts.
use super::{colors::Colors, kit::*, sheets::Sheet, shell::Place};
use crate::library::{item_line, item_route, Rows, KINDS};
use crate::menus::Menu;
use crate::pages::{is_liked, Head};
use crate::*;

/// A row with a song.
const SONG: f32 = 64.;

impl Desk {
    pub(super) fn phone_library(&mut self, ui: &mut Ui, a: Rect, place: Place, folder: &str) {
        let c = place.c;
        let root = folder.is_empty();
        let all = across(ui, a);
        ui.painter().gradient(all, 0., c.background_top, c.background, vec2(0., 0.5));
        let w = a.width();
        let mut below = if root {
            let y = place.top + 8.;
            if self.v.library_search {
                let r = field(ui, "library-search", sub(a, SIDE, y, w - SIDE - 4. - TOUCH, TOUCH), &mut self.v.library_query, tr("Search in Library"));
                if std::mem::take(&mut self.v.library_focus) {
                    ui.ctx.set_focus(Some(r.id));
                    ui.ctx.request_repaint()
                }
                self.v.library_typing = r.focused;
                self.v.editing |= r.focused;
                if sign(ui, "end-search", a, w - 4. - TOUCH, y, Icon::Close, 22., tr("Clear search"), c.text).clicked() {
                    self.search_library(ui.ctx, false)
                }
            } else {
                text(ui, sub(a, SIDE, y, w - SIDE - 8. - 3. * TOUCH, TOUCH), tr("Library"), 28., Weight::Bold, c.text);
                if sign(ui, "search", a, w - 4. - 3. * TOUCH, y, Icon::Search, 24., tr("Search in Library"), c.text).clicked() {
                    self.search_library(ui.ctx, true)
                }
                if sign(ui, "create", a, w - 4. - 2. * TOUCH, y, Icon::Plus, 24., tr("Create playlist or folder"), c.text).clicked() {
                    self.popup(ui.ctx, Menu::Create)
                }
                self.phone_settings_sign(ui, a, w - 4. - TOUCH, y, c)
            }
            Rect { min: vec2(a.left(), a.top() + y + TOUCH + 4.), max: a.max }
        } else {
            let name = self.library().iter().find(|i| i.uri == folder).map_or_else(|| tr("Folder").to_owned(), |i| i.name.clone());
            self.phone_bar(ui, a, place, &name, 1., 0.)
        };
        let route = self.route.clone();
        if !self.pages.contains_key(&route) {
            return self.phone_waiting(ui, below, &route);
        }
        below.min.y = below.min.y.min(below.max.y);
        let clip = ui.clip;
        ui.clip = below.intersect(clip);
        let items = if root { self.found(false) } else { self.folder_items(&route) }.unwrap_or_default();
        let grid = matches!(self.extra.library_view, LibraryView::Grid | LibraryView::CompactGrid);
        ui.in_rect("library", below, |ui| {
            ScrollArea::new().id("page").height(below.height()).show(ui, |ui| {
                ui.spacing = 0.;
                if root {
                    self.phone_kinds(ui);
                    ui.space(4.);
                    let a = row(ui, TOUCH);
                    let sort = tr(LibrarySort::ALL.iter().find(|x| x.0 == self.extra.library_sort).map_or("", |x| x.1));
                    let wide = ui.ctx.measure(sort, 14., Weight::Medium).x + 26. + 2. * SIDE;
                    if tap(ui, "sort", sub(a, 0., 0., wide.min(w - 60.), TOUCH), tr("Sort by"), 8.).clicked() {
                        self.v.phone.sheet = Some(Sheet::LibrarySort)
                    }
                    ui.painter().icon(vec2(a.left() + SIDE + 9., a.center().y), 18., Icon::Sort, c.text);
                    text(ui, sub(a, SIDE + 26., 0., w - 110., TOUCH), sort, 14., Weight::Medium, c.text);
                    let (icon, label) = if grid { (Icon::List, tr("List")) } else { (Icon::Grid, tr("Grid")) };
                    if sign(ui, "view", a, w - 4. - TOUCH, 0., icon, 20., label, c.muted).clicked() {
                        self.extra.library_view = if grid { LibraryView::List } else { LibraryView::Grid };
                        self.save()
                    }
                }
                self.phone_downloads(ui, c);
                if items.is_empty() {
                    let (icon, title, detail) = if !root {
                        (Icon::Folder, tr("This folder is empty"), tr("Move playlists here from their menu"))
                    } else {
                        (Icon::Library, tr("Nothing here"), tr("Choose another filter, or clear the search"))
                    };
                    nothing(ui, icon, title, detail, None);
                } else if grid {
                    let cols = (w / 180.).round().max(2.) as usize;
                    let wide = (w - 2. * SIDE - (cols - 1) as f32 * 12.) / cols as f32;
                    lines(ui, items.len().div_ceil(cols), wide + 60., |ui, line, a| {
                        for (n, i) in items.iter().enumerate().skip(line * cols).take(cols) {
                            let b = sub(a, SIDE + (n % cols) as f32 * (wide + 12.), 0., wide, wide + 52.);
                            let r = tap(ui, ("tile", &i.uri), b, item_title(&i.uri, &i.name), 8.);
                            self.phone_item_art(ui, sub(b, 0., 0., wide, wide), i);
                            text(ui, sub(b, 0., wide + 6., wide, 20.), item_title(&i.uri, &i.name), 14., Weight::Medium, if self.playing(&i.uri) { c.accent } else { c.text });
                            text(ui, sub(b, 0., wide + 26., wide, 18.), &item_line(i), 13., Weight::Regular, c.muted);
                            self.phone_item_pressed(ui, &r, i)
                        }
                    })
                } else {
                    lines(ui, items.len(), ROW, |ui, n, a| self.phone_item(ui, a, &items[n], c))
                }
                ui.space(16.)
            })
        });
        ui.clip = clip
    }

    /// What the library is narrowed to.
    fn phone_kinds(&mut self, ui: &mut Ui) {
        #[derive(Clone, Copy)]
        enum Kind {
            Of(usize),
            Owner(PlaylistOwnerFilter),
            Downloaded,
        }
        let mut all: Vec<(Kind, bool)> = Vec::new();
        let kind = self.v.kind;
        match kind {
            // The chosen one comes first, and what narrows it further after it.
            Some(k) => {
                all.push((Kind::Of(k), true));
                if k == 0 {
                    for owner in [PlaylistOwnerFilter::ByYou, PlaylistOwnerFilter::BySpotify] {
                        all.push((Kind::Owner(owner), self.v.playlist_owner == Some(owner)))
                    }
                }
            }
            None => all.extend((0..KINDS.len()).filter(|&k| self.library().iter().any(|i| crate::library::fits(i, k))).map(|k| (Kind::Of(k), false))),
        }
        all.push((Kind::Downloaded, self.v.library_downloaded));
        let labels: Vec<(&str, bool)> = all
            .iter()
            .map(|(k, on)| {
                let label = match k {
                    Kind::Of(k) => tr(KINDS[*k]),
                    Kind::Owner(PlaylistOwnerFilter::ByYou) => tr("By you"),
                    Kind::Owner(PlaylistOwnerFilter::BySpotify) => tr("By Spotify"),
                    Kind::Downloaded => tr("Downloaded"),
                };
                (label, *on)
            })
            .collect();
        if let Some(n) = chips(ui, "kinds", &labels) {
            match all[n] {
                (Kind::Of(k), on) => {
                    self.v.kind = (!on).then_some(k);
                    self.v.playlist_owner = None
                }
                (Kind::Owner(owner), on) => self.v.playlist_owner = (!on).then_some(owner),
                (Kind::Downloaded, on) => self.v.library_downloaded = !on,
            }
            ui.ctx.request_repaint()
        }
    }

    fn phone_item_art(&mut self, ui: &mut Ui, a: Rect, i: &LibraryItem) {
        match i.kind {
            LibraryKind::LikedSongs => {
                self.phone_likes_art(ui, a)
            }
            LibraryKind::Folder => {
                let c = super::colors::colors();
                ui.painter().fill(a, 6., c.raised);
                ui.painter().icon(a.center(), a.width() * 0.43, Icon::Folder, c.text)
            }
            _ => self.phone_art(ui, a, &i.art, i.kind == LibraryKind::Artist, crate::library::item_icon(i)),
        }
    }

    fn phone_item(&mut self, ui: &mut Ui, a: Rect, i: &LibraryItem, c: Colors) {
        let title = item_title(&i.uri, &i.name);
        let r = tap(ui, ("item", &i.uri), a, title, 0.);
        self.phone_item_art(ui, sub(a, SIDE, 8., COVER, COVER), i);
        let context = if i.kind == LibraryKind::LikedSongs { LIKED } else { &i.uri };
        let on = self.audio.is_context_active(context);
        let left = SIDE + COVER + 12.;
        let room = a.width() - left - SIDE - if on { 32. } else { 0. };
        text(ui, sub(a, left, 13., room, 24.), title, 16., Weight::Medium, if on { c.accent } else { c.text });
        let mut x = left;
        for (shown, icon) in [(i.pinned, Icon::Pin), (self.is_downloaded(context), Icon::Download)] {
            if shown {
                ui.painter().icon(vec2(a.left() + x + 7., a.top() + 48.), 14., icon, c.accent);
                x += 20.
            }
        }
        text(ui, sub(a, x, 38., room - (x - left), 20.), &item_line(i), 14., Weight::Regular, c.muted);
        if on {
            ui.painter().icon(vec2(a.right() - SIDE - 10., a.center().y), 20., Icon::Wave, c.accent)
        }
        self.phone_item_pressed(ui, &r, i)
    }

    fn phone_item_pressed(&mut self, ui: &mut Ui, r: &Response, i: &LibraryItem) {
        if r.clicked() {
            match item_route(i) {
                Some(route) => self.go(route),
                None => self.open(ui.ctx, &i.uri),
            }
        } else if r.secondary_clicked {
            self.popup(ui.ctx, Menu::library_item(i))
        }
    }

    // ----- playlists, albums, artists, podcasts -----

    pub(super) fn phone_list(&mut self, ui: &mut Ui, a: Rect, place: Place, p: &Page) {
        let c = place.c;
        let Some(mut h) = Head::of(p) else { return };
        let list = if let Page::List(l) = p { Some(l) } else { None };
        let liked = list.is_some_and(|l| is_liked(&l.uri));
        let w = a.width();
        let hue = p.color().or_else(|| self.art.color(h.art));
        let id = ui.make_id("wash");
        let wash = match ui.ctx.try_get::<(Option<u32>, Colors, Color)>(id) {
            Some((of, with, wash)) if (of, with) == (hue, c) => wash,
            _ => {
                let wash = hue.map_or(c.background_top, |h| c.wash(h));
                ui.ctx.set(id, (hue, c, wash));
                wash
            }
        };
        // The color stays behind the head and leaves with it.
        let scrolled = ui.in_rect("list", a, |ui| rust_glass::widgets::scroll::scroll_offset(ui, "page").y).max(0.);
        let head = across(ui, sub(a, 0., -scrolled, w, 420.));
        ui.painter().gradient(head, 0., wash, c.background, vec2(0., 1.));

        let art = (w * 0.56).min(232.).min((a.height() * 0.5).max(120.));
        let gone = ((scrolled - art) / 48.).clamp(0., 1.);
        let mut signs = TOUCH + 4.;
        let more = sign(ui, "more", a, w - signs, place.top, Icon::Ellipsis, 22., tr("More options"), c.text);
        if more.clicked() {
            let menu = match p {
                Page::Artist(x) => Menu::artist(ArtistRef { uri: x.uri.clone(), name: x.name.clone() }),
                Page::Track(t) => Menu::track(t.clone(), None),
                _ => Menu::Details(h.rows.uri.into(), h.rows.name.into(), h.own),
            };
            self.popup(ui.ctx, menu)
        }
        if list.is_some() {
            signs += TOUCH;
            if sign(ui, "find", a, w - signs, place.top, Icon::Search, 22., tr("Find in playlist"), c.text).clicked() {
                if self.v.playlist_find_open {
                    self.close_playlist_find(ui.ctx)
                } else {
                    self.v.playlist_find_open = true;
                    self.v.playlist_find_focus = true
                }
            }
        }
        let mut below = self.phone_bar(ui, a, place, h.title, gone, signs);
        if list.is_some() && self.v.playlist_find_open {
            let r = field(ui, "find-field", sub(below, SIDE, 4., w - 2. * SIDE, TOUCH), &mut self.v.playlist_find_query, tr("Find in playlist"));
            if std::mem::take(&mut self.v.playlist_find_focus) {
                ui.ctx.set_focus(Some(r.id));
                ui.ctx.request_repaint()
            }
            self.v.playlist_find_typing = r.focused;
            self.v.editing |= r.focused;
            below.min.y += TOUCH + 8.
        }
        let finding = self.v.playlist_find_open && self.list_query().is_some();

        // The order that is shown is the one that plays.
        let sort = self.playlist_sort_for(h.rows.uri, liked);
        let full = (!matches!(p, Page::Show(..)) && (list.is_some() || sort.key != PlaylistSort::Custom)).then(|| self.cached_list_order(h.rows.tracks, sort, h.rows.uri));
        let narrowed = full.clone().map(|full| if liked { self.narrowed_likes(h.rows.tracks, full) } else { full });
        let order = narrowed.map(|o| if list.is_some() { self.list_matches(ui.ctx, h.rows.tracks, &o) } else { o });
        let (name, uri) = self.found_context(h.rows.name, h.rows.uri).filter(|_| finding).unwrap_or_else(|| self.likes_context(h.rows.name, h.rows.uri));
        h.rows.order = order.as_ref().map(|o| o.as_slice());
        let clip = ui.clip;
        ui.clip = below.intersect(clip);
        ui.in_rect("list", below, |ui| {
            ScrollArea::new().id("page").height(below.height()).show(ui, |ui| {
                ui.spacing = 0.;
                if !finding {
                    self.phone_head(ui, &h, art, (&name, &uri), c)
                }
                match p {
                    Page::Show(s, tracks) => self.phone_episodes(ui, s, tracks, c),
                    Page::Artist(x) => self.phone_artist(ui, x, &h, c),
                    _ if h.rows.tracks.is_empty() => {
                        let detail = if h.own { tr("Search for one and add it from its menu") } else { tr("Check back later") };
                        if nothing(ui, Icon::Music, tr("No songs here yet"), detail, h.own.then_some(tr("Find songs"))) {
                            self.go(Route::Search(String::new()));
                            self.v.focus_search = true
                        }
                    }
                    _ => {
                        if let Some(l) = list {
                            if !finding {
                                let a = row(ui, TOUCH);
                                let label = tr(playlist_sort_label(sort.key, liked));
                                let wide = ui.ctx.measure(label, 14., Weight::Medium).x + 26. + 2. * SIDE;
                                if tap(ui, "sort", sub(a, 0., 0., wide.min(w), TOUCH), tr("Sort by"), 8.).clicked() {
                                    self.v.phone.sheet = Some(Sheet::ListSort(l.uri.clone(), liked))
                                }
                                ui.painter().icon(vec2(a.left() + SIDE + 9., a.center().y), 18., Icon::Sort, c.text);
                                text(ui, sub(a, SIDE + 26., 0., w - 60., TOUCH), label, 14., Weight::Medium, c.text)
                            }
                            if let Some(full) = full.as_ref().filter(|_| liked && !finding) {
                                self.phone_moods(ui, &l.tracks, full)
                            }
                        }
                        if order.as_ref().is_some_and(|o| o.is_empty()) {
                            if nothing(ui, Icon::Search, tr("No songs match"), tr("Try a different title, artist, or album"), Some(tr("Clear filter"))) {
                                self.v.moods.choose(None);
                                self.close_playlist_find(ui.ctx)
                            }
                        } else {
                            self.phone_songs(ui, &Rows { name: &name, uri: &uri, ..h.rows }, c)
                        }
                        if let Page::Album(x) = p {
                            ui.space(16.);
                            let released = if x.release_date.is_empty() { x.year.clone() } else { i18n::release_date(&x.release_date, false) };
                            lines_of(ui, &released, 13., c.muted);
                            ui.space(4.);
                            lines_of(ui, &x.copyright, 12., c.faint)
                        }
                    }
                }
                ui.space(24.)
            })
        });
        ui.clip = clip
    }

    /// Genres and moods in Liked Songs.
    fn phone_moods(&mut self, ui: &mut Ui, tracks: &[Track], order: &Arc<Vec<usize>>) {
        let words = self.moods(tracks, order);
        if words.is_empty() {
            return;
        }
        let labels: Vec<(&str, bool)> = words.iter().map(|w| (w.1.as_str(), w.2)).collect();
        if let Some(n) = chips(ui, "moods", &labels) {
            let next = (!words[n].2).then(|| words[n].0.clone());
            self.v.moods.choose(next)
        }
    }

    /// Cover, name, who made it and what can be done with it.
    fn phone_head(&mut self, ui: &mut Ui, h: &Head, art: f32, (name, uri): (&str, &str), c: Colors) {
        let w = ui.available_width();
        let a = row(ui, art + 16.);
        let b = sub(a, (w - art) / 2., 4., art, art);
        if h.liked {
            self.phone_likes_art(ui, b)
        } else {
            self.phone_art(ui, b, h.art, h.round, if h.round { Icon::User } else { Icon::Music })
        }
        let title = clamp(ui, h.title, 24., Weight::Bold, w - 2. * SIDE, 3);
        let a = row(ui, title.size.y + 4.);
        ui.painter().text(vec2(a.left() + SIDE, a.top()), &title, c.text);
        speak(ui, a, h.title);
        let by = if h.artists.is_empty() { h.owner.to_owned() } else { h.artists.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", ") };
        if !by.is_empty() {
            // A line of 48 points, so it can be hit, that takes only 32.
            let a = row(ui, 32.);
            let wide = (ui.ctx.measure(&by, 15., Weight::Semibold).x + 2. * SIDE).min(w);
            let r = tap(ui, "by", sub(a, 0., -8., wide, TOUCH), &by, 8.);
            text(ui, sub(a, SIDE, 0., w - 2. * SIDE, 32.), &by, 15., Weight::Semibold, c.text);
            if r.clicked() {
                match h.artists {
                    [] if !h.owner_id.is_empty() => self.go(Route::User(format!("spotify:user:{}", h.owner_id))),
                    [] => (),
                    [one] => self.open(ui.ctx, &one.uri),
                    more => self.v.phone.sheet = Some(Sheet::Artists(more.to_vec())),
                }
            }
        }
        if !h.facts.is_empty() {
            lines_of(ui, &h.facts.join(" · "), 13., c.muted)
        }
        if !h.text.is_empty() {
            ui.space(6.);
            self.phone_blurb(ui, h.rows.uri, &h.text, 2, c)
        }
        ui.space(4.);

        let a = row(ui, 64.);
        let mut x = 4.;
        let list_uri = h.rows.uri;
        if let Some(kind) = h.saves {
            let saved = self.saved(list_uri);
            let artist = kind == LibraryKind::Artist;
            if artist {
                let label = if saved { tr("Following") } else { tr("Follow") };
                let wide = ui.ctx.measure(label, 15., Weight::Semibold).x + 40.;
                if button(ui, "save", sub(a, SIDE, 8., wide, TOUCH), label, None, false) {
                    self.phone_save(ui.ctx, h, kind, !saved)
                }
                x = SIDE + wide + 4.
            } else {
                let (icon, label) = if saved { (Icon::CheckCircle, tr("Saved")) } else { (Icon::PlusCircle, tr("Save")) };
                if sign(ui, "save", a, x, 8., icon, 26., label, if saved { c.accent } else { c.muted }).clicked() {
                    self.phone_save(ui.ctx, h, kind, !saved)
                }
                x += TOUCH
            }
        }
        if list_uri.starts_with("spotify:playlist:") || is_liked(list_uri) {
            let key = mystify_core::downloads::canonical_uri_str(list_uri).to_owned();
            let (busy, done) = (self.is_downloading(&key), self.is_downloaded(&key));
            let label = if busy { tr("Cancel download") } else if done { tr("Remove download") } else { tr("Download for offline listening") };
            let icon = if busy { Icon::Close } else { Icon::DownloadCircle };
            let r = sign(ui, "download", a, x, 8., icon, if busy { 16. } else { 26. }, label, if busy || done { c.accent } else { c.muted });
            if busy {
                let share = self.download.as_ref().filter(|d| d.uri == key && d.total > 0).map_or(0.04, |d| d.done as f32 / d.total as f32);
                let mid = r.rect.center();
                let up = -std::f32::consts::FRAC_PI_2;
                ui.painter().stroke(Rect::from_center_size(mid, Vec2::splat(30.)), Corner::Capsule, 2.5, c.pressed);
                ui.painter().arc(mid, 14., 2.5, up, share.max(0.04) * std::f32::consts::TAU, c.accent, c.accent);
                ui.ctx.request_repaint_after(Duration::from_millis(250))
            }
            if r.clicked() {
                if busy {
                    self.cancel_download(ui.ctx, &key)
                } else if done {
                    self.popup(ui.ctx, Menu::RemoveDownload(list_uri.into(), h.rows.name.into()))
                } else {
                    self.start_download(ui.ctx, list_uri)
                }
            }
        }
        let tracks: Vec<Track>;
        if h.rows.tracks.is_empty() {
            return;
        }
        let w = a.width();
        let on = self.audio.is_context_active(uri);
        let playing = on && self.audio.is_playing();
        let b = sub(a, w - SIDE - 56., 4., 56., 56.);
        let r = row_hit(ui, "play-all", b, if playing { tr("Pause") } else { tr("Play") });
        let down = press(ui, &r);
        ui.painter().fill(b.shrink(down * 2.), Corner::Capsule, c.accent);
        ui.painter().icon(b.center(), 24., if playing { Icon::Pause } else { Icon::Play }, c.on_accent);
        let mut shuffled = false;
        if h.rows.tracks.len() > 1 && !list_uri.starts_with("spotify:show:") {
            let lit = on && self.audio.shuffle;
            let icon = Self::shuffle_style_icon(self.shuffle_mode());
            let r = sign(ui, "shuffle-all", a, w - SIDE - 56. - 8. - TOUCH, 8., icon, 24., tr("Shuffle"), if lit { c.accent } else { c.muted });
            if lit {
                ui.painter().fill(Rect::from_center_size(r.rect.center() + vec2(0., 20.), vec2(4., 4.)), Corner::Capsule, c.accent)
            }
            shuffled = r.clicked()
        }
        if on && (r.clicked() || shuffled) {
            if shuffled { self.toggle_shuffle_active() } else { self.toggle() }
        } else if r.clicked() || shuffled {
            let all = match h.rows.order {
                Some(order) => {
                    tracks = order.iter().filter_map(|&i| h.rows.tracks.get(i).cloned()).collect();
                    &tracks[..]
                }
                None => h.rows.tracks,
            };
            if !all.is_empty() {
                self.start_collection(name, uri, all, shuffled.then_some(ui.ctx.frame as usize % all.len()))
            }
        }
    }

    fn phone_save(&mut self, ctx: &mut Context, h: &Head, kind: LibraryKind, on: bool) {
        let item = LibraryItem { name: h.rows.name.into(), uri: h.rows.uri.into(), kind, art: h.art.clone(), ..Default::default() };
        self.change(ctx, changes::Change::Save(item, on))
    }

    /// A text that opens when it is pressed.
    pub(super) fn phone_blurb(&mut self, ui: &mut Ui, key: &str, s: &str, most: usize, c: Colors) {
        let open = self.v.opened.contains(key);
        let w = ui.available_width() - 2. * SIDE;
        let l = clamp(ui, s, 14., Weight::Regular, w, if open { 400 } else { most });
        let a = row(ui, l.size.y.max(TOUCH));
        let r = tap(ui, ("blurb", key), a, if open { tr("Show less") } else { tr("Show more") }, 0.);
        ui.painter().text(vec2(a.left() + SIDE, a.top()), &l, c.muted);
        speak(ui, a, s);
        if r.clicked() {
            if open { self.v.opened.remove(key); } else { self.v.opened.insert(key.to_owned()); }
            ui.ctx.request_repaint()
        }
    }

    fn phone_artist(&mut self, ui: &mut Ui, x: &ArtistPage, h: &Head, c: Colors) {
        if !x.top_tracks.is_empty() {
            caption(ui, tr("Popular"));
            let key = format!("popular:{}", x.uri);
            let open = self.v.opened.contains(&key);
            let limit = if open { usize::MAX } else { 5 };
            self.phone_songs(ui, &Rows { limit, ..h.rows }, c);
            if x.top_tracks.len() > 5 {
                let a = row(ui, TOUCH);
                let label = if open { tr("Show less") } else { tr("Show more") };
                let r = tap(ui, "more-songs", a, label, 0.);
                text(ui, sub(a, SIDE, 0., a.width() - 2. * SIDE, TOUCH), label, 14., Weight::Semibold, c.muted);
                if r.clicked() {
                    if open { self.v.opened.remove(&key); } else { self.v.opened.insert(key); }
                }
            }
        }
        self.phone_likes_of(ui, x, c);
        for (title, cards) in [("Albums", &x.albums), ("Singles & EPs", &x.singles), ("Compilations", &x.compilations), ("Features", &x.appears_on)] {
            self.phone_shelf(ui, tr(title), cards, c)
        }
        let bio = strip_html(&x.bio);
        if !bio.is_empty() {
            caption(ui, tr("About"));
            self.phone_blurb(ui, &format!("bio:{}", x.uri), &bio, 5, c)
        }
    }

    /// Songs under each other. A press plays, a long one opens the menu.
    pub(super) fn phone_songs(&mut self, ui: &mut Ui, list: &Rows, c: Colors) {
        let n = list.order.map_or(list.tracks.len(), <[usize]>::len).min(list.limit);
        let order = list.order;
        let mut chosen = None;
        lines(ui, n, SONG, |ui, i, a| {
            let at = order.map_or(i, |o| o[i]);
            let Some(t) = list.tracks.get(at) else { return };
            let blocked = !t.is_playable() || self.track_blocked(t);
            let title = if t.title.is_empty() { tr("Untitled") } else { item_title(&t.uri, &t.title) };
            let r = tap(ui, ("song", i, &t.uri), sub(a, 0., 0., a.width() - 4. - TOUCH, SONG), title, 0.);
            let on = self.current(&t.uri);
            let old = ui.opacity;
            if blocked {
                ui.opacity *= 0.45
            }
            let left = if list.art {
                self.phone_art(ui, sub(a, SIDE, 8., 48., 48.), &t.art, false, Icon::Music);
                SIDE + 60.
            } else {
                let number = if t.track_number > 0 { t.track_number as usize } else { i + 1 };
                if on {
                    ui.painter().icon(vec2(a.left() + SIDE + 12., a.center().y), 18., Icon::Wave, c.accent)
                } else {
                    center(ui, sub(a, SIDE - 4., 0., 32., SONG), &number.to_string(), 14., Weight::Regular, c.muted)
                }
                SIDE + 40.
            };
            let room = a.width() - left - TOUCH - 8.;
            text(ui, sub(a, left, 10., room, 24.), title, 16., Weight::Medium, if on { c.accent } else { c.text });
            let mut x = left;
            if self.downloads.contains_track(&t.uri) {
                ui.painter().icon(vec2(a.left() + x + 7., a.top() + 44.), 14., Icon::Download, c.accent);
                x += 20.
            }
            if t.explicit {
                x += explicit_badge(ui, sub(a, x, 35., 14., 18.))
            }
            text(ui, sub(a, x, 34., room - (x - left), 20.), i18n::label(&t.artist_names), 14., Weight::Regular, c.muted);
            ui.opacity = old;
            let dots = sign(ui, ("dots", i, &t.uri), a, a.width() - 4. - TOUCH, 8., Icon::Ellipsis, 20., tr("Song options"), c.muted);
            if dots.clicked() || r.secondary_clicked {
                let source = list.own.and_then(|l| Some((l.uri.clone(), l.uids.get(at).filter(|u| !u.is_empty())?.clone())));
                self.popup(ui.ctx, Menu::track(t.clone(), source))
            } else if r.clicked() {
                chosen = Some((i, at))
            }
        });
        let Some((i, at)) = chosen else { return };
        let t = &list.tracks[at];
        if !t.is_playable() {
            ui.ctx.toast(Some(Icon::Info), tr("This song is not available."))
        } else if self.track_blocked(t) {
            ui.ctx.toast(Some(Icon::Warning), tr("This artist is blocked."))
        } else if let Route::Search(q) = &self.route {
            // A song from the search plays by itself. The rest of the results is not a list.
            let q = q.clone();
            self.extra.remember(&q);
            self.remember_history(recent_item_from_track(t));
            if self.current(&t.uri) { self.toggle() } else { self.single(t) }
        } else {
            let ordered: Vec<Track>;
            let play = match order {
                Some(o) => {
                    ordered = o.iter().filter_map(|&j| list.tracks.get(j).cloned()).collect();
                    &ordered[..]
                }
                None => list.tracks,
            };
            self.play_index(list.name, list.uri, play, i, ui.ctx.time)
        }
    }

    fn phone_episodes(&mut self, ui: &mut Ui, s: &podcast::ShowPage, tracks: &[Track], c: Colors) {
        if s.show.is_podcast {
            let sort = self.episode_sort_for(&s.show.uri);
            let a = row(ui, TOUCH);
            if tap(ui, "sort", a, tr("Sort by"), 0.).clicked() {
                self.v.phone.sheet = Some(Sheet::Episodes(s.show.uri.clone()))
            }
            ui.painter().icon(vec2(a.left() + SIDE + 9., a.center().y), 18., Icon::Sort, c.text);
            text(ui, sub(a, SIDE + 26., 0., a.width() - 60., TOUCH), tr(sort.label()), 14., Weight::Medium, c.text)
        }
        if s.episodes.is_empty() {
            nothing(ui, Icon::Mic, tr("Nothing here yet"), tr("New episodes show up on this page"), None);
        }
        lines(ui, s.episodes.len().min(tracks.len()), 84., |ui, i, a| {
            let (e, t) = (&s.episodes[i], &tracks[i]);
            let r = tap(ui, ("episode", &e.uri), sub(a, 0., 0., a.width() - 8. - TOUCH, 84.), &e.name, 0.);
            let on = self.current(&e.uri);
            self.phone_art(ui, sub(a, SIDE, 14., COVER, COVER), &e.art, false, Icon::Mic);
            let left = SIDE + COVER + 12.;
            let room = a.width() - left - TOUCH - 12.;
            let name = clamp(ui, &e.name, 15., Weight::Medium, room, 2);
            let facts = self.episode_facts(e);
            let y = a.center().y - (name.size.y + 20.) / 2.;
            ui.painter().text(vec2(a.left() + left, y), &name, if on { c.accent } else { c.text });
            text(ui, rect(a.left() + left, y + name.size.y, room, 20.), &facts, 13., Weight::Regular, c.muted);
            let playing = self.playing(&e.uri) && on;
            let (icon, label) = if playing { (Icon::Pause, tr("Pause")) } else { (Icon::Play, tr("Play")) };
            if sign(ui, ("play", i), a, a.width() - 4. - TOUCH, 18., icon, 24., label, c.text).clicked() {
                self.play_index(&s.show.name, &s.show.uri, tracks, i, ui.ctx.time)
            } else if r.clicked() {
                self.open(ui.ctx, &e.uri)
            } else if r.secondary_clicked {
                self.popup(ui.ctx, Menu::track(t.clone(), None))
            }
        });
        let Route::Item(uri, at) = self.route.clone() else { return };
        let after = s.next_offset.filter(|n| *n > at).map(|n| Route::Item(uri.clone(), n));
        self.phone_parts(ui, (at > 0).then(|| Route::Item(uri, at.saturating_sub(40))), after)
    }
}
