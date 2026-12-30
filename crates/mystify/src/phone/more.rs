//! Recently played, profiles, episodes and the liked songs of one artist.
use super::{colors::Colors, kit::*, shell::Place};
use crate::library::Rows;
use crate::menus::Menu;
use crate::pages::{count, day, playing_now, recent_card};
use crate::*;
use mystify_core::podcast;

impl Desk {
    /// A page that scrolls below its bar.
    fn phone_below(&mut self, ui: &mut Ui, a: Rect, place: Place, title: &str, draw: impl FnOnce(&mut Self, &mut Ui, Colors)) {
        let below = self.phone_bar(ui, a, place, title, 1., 0.);
        let clip = ui.clip;
        ui.clip = below.intersect(clip);
        ui.in_rect("below", below, |ui| {
            ScrollArea::new().id("page").height(below.height()).show(ui, |ui| {
                ui.spacing = 0.;
                draw(self, ui, place.c);
                ui.space(24.)
            })
        });
        ui.clip = clip
    }

    /// The way to the parts before and after this one, in lists that come in parts.
    pub(super) fn phone_parts(&mut self, ui: &mut Ui, before: Option<Route>, after: Option<Route>) {
        if before.is_none() && after.is_none() {
            return;
        }
        ui.space(12.);
        let a = row(ui, TOUCH);
        let half = (a.width() - 2. * SIDE - 8.) / 2.;
        let ways = [(before, 0., "Previous", Icon::ChevronLeft), (after, half + 8., "Next", Icon::ChevronRight)];
        for (route, x, label, icon) in ways {
            let Some(route) = route else { continue };
            if button(ui, label, sub(a, SIDE + x, 0., half, TOUCH), tr(label), Some(icon), false) {
                self.go(route)
            }
        }
    }

    pub(super) fn phone_recents(&mut self, ui: &mut Ui, a: Rect, place: Place, from: u64, r: &RecentsPage) {
        self.phone_below(ui, a, place, tr("Recently played"), |this, ui, c| {
            if r.items.is_empty() && from == 0 {
                nothing(ui, Icon::Clock, tr("Nothing played yet"), tr("What you play shows up here"), None);
                return;
            }
            let song = this.audio.now_playing.as_ref().map_or("", |t| &t.uri);
            let now = playing_now(&r.items, song, &this.audio.context_uri);
            let mut before = 0;
            for group in r.items.chunk_by(|a, b| day(&a.added_at, false) == day(&b.added_at, false)) {
                let title = day(&group[0].added_at, false);
                caption(ui, if title.is_empty() { tr("Earlier") } else { &title });
                lines(ui, group.len(), ROW, |ui, n, a| {
                    let card = recent_card(&group[n]);
                    let title = item_title(&card.uri, &card.title);
                    // The same song can be here more than once.
                    let pressed = tap(ui, ("recent", before + n), a, title, 0.);
                    this.phone_line(ui, a, title, &i18n::subtitle(&card.subtitle), &card.art, card.round, now == Some(before + n), 0., c);
                    this.phone_card_pressed(ui, &pressed, &card)
                });
                before += group.len()
            }
            let older = r.next_offset.filter(|n| *n > from).map(Route::Recents);
            this.phone_parts(ui, (from > 0).then(|| Route::Recents(from.saturating_sub(50))), older)
        })
    }

    pub(super) fn phone_user(&mut self, ui: &mut Ui, a: Rect, place: Place, p: &UserProfileView) {
        self.phone_below(ui, a, place, "", |this, ui, c| {
            let w = ui.available_width();
            let a = row(ui, 136.);
            this.phone_art(ui, sub(a, (w - 120.) / 2., 4., 120., 120.), &p.image, true, Icon::User);
            let name = [&p.display_name, &p.username].into_iter().find(|n| !n.is_empty()).map_or(tr("Listener"), String::as_str);
            let l = clamp(ui, name, 24., Weight::Bold, w - 2. * SIDE, 3);
            let a = row(ui, l.size.y + 4.);
            ui.painter().text(vec2(a.left() + SIDE, a.top()), &l, c.text);
            speak(ui, a, name);
            let facts = tf(
                "{followers} followers, {following} following, {playlists} public playlists",
                &[
                    ("followers", &format_count(p.followers)),
                    ("following", &format_count(p.following)),
                    ("playlists", &format_count(p.total_public_playlists.max(p.public_playlists.len() as u64))),
                ],
            );
            lines_of(ui, &facts, 14., c.muted);
            let about: Vec<&str> = [&p.pronouns, &p.location].into_iter().map(String::as_str).filter(|s| !s.is_empty()).collect();
            lines_of(ui, &about.join(", "), 14., c.muted);
            if !p.is_current_user {
                let label = if p.is_following { tr("Following") } else { tr("Follow") };
                let wide = ui.ctx.measure(label, 15., Weight::Semibold).x + 40.;
                let a = row(ui, 64.);
                if button(ui, "follow", sub(a, SIDE, 8., wide, TOUCH), label, None, false) {
                    let uri = if p.uri.is_empty() { this.route.uri().to_owned() } else { p.uri.clone() };
                    this.change(ui.ctx, changes::Change::Follow(uri, !p.is_following))
                }
            }
            let bio = strip_html(&p.bio);
            if !bio.is_empty() {
                ui.space(8.);
                this.phone_blurb(ui, "user-bio", &bio, 3, c)
            }
            let shelves = [
                ("Top artists this month", &p.top_artists),
                ("Public Playlists", &p.public_playlists),
                ("Recently played artists", &p.recent_artists),
                ("Followers", &p.followers_list),
                ("Following", &p.following_list),
            ];
            if shelves.iter().all(|s| s.1.is_empty()) {
                nothing(ui, Icon::User, tr("Nothing shared"), tr("This listener has no public playlists"), None);
            }
            for (title, cards) in shelves {
                this.phone_shelf(ui, tr(title), cards, c)
            }
        })
    }

    pub(super) fn phone_episode(&mut self, ui: &mut Ui, a: Rect, place: Place, e: &podcast::Episode) {
        let t = e.as_track();
        if sign(ui, "more", a, a.width() - TOUCH - 4., place.top, Icon::Ellipsis, 22., tr("More options"), place.c.text).clicked() {
            self.popup(ui.ctx, Menu::track(t.clone(), None))
        }
        self.phone_below(ui, a, place, "", |this, ui, c| {
            let w = ui.available_width();
            let art = (w * 0.45).min(180.);
            let a = row(ui, art + 16.);
            this.phone_art(ui, sub(a, (w - art) / 2., 4., art, art), &e.art, false, Icon::Mic);
            let title = if e.name.is_empty() { tr("Untitled") } else { &e.name };
            let l = clamp(ui, title, 22., Weight::Bold, w - 2. * SIDE, 4);
            let a = row(ui, l.size.y);
            ui.painter().text(vec2(a.left() + SIDE, a.top()), &l, c.text);
            speak(ui, a, title);
            let a = row(ui, TOUCH);
            if tap(ui, "show", a, &e.show_name, 0.).clicked() {
                this.open(ui.ctx, &e.show_uri)
            }
            text(ui, sub(a, SIDE, 0., w - 2. * SIDE, TOUCH), &e.show_name, 15., Weight::Semibold, c.text);
            lines_of(ui, &this.episode_facts(e), 13., c.muted);
            ui.space(12.);

            let a = row(ui, TOUCH);
            let half = (w - 2. * SIDE - 8.) / 2.;
            let playing = this.playing(&e.uri);
            let (label, icon) = if playing { (tr("Pause"), Icon::Pause) } else { (tr("Play"), Icon::Play) };
            if button(ui, "play", sub(a, SIDE, 0., half, TOUCH), label, Some(icon), true) {
                if this.current(&e.uri) { this.toggle() } else { this.single(&t) }
            }
            if button(ui, "queue", sub(a, SIDE + half + 8., 0., half, TOUCH), tr("Add to queue"), Some(Icon::Queue), false) {
                this.queue_track_active(&t, false);
                ui.ctx.toast(Some(Icon::Check), tr("Added to queue"))
            }
            ui.space(16.);
            if !e.playable {
                lines_of(ui, tr("This title may need a separate purchase or subscription."), 15., c.muted);
                ui.space(12.)
            }
            lines_of(ui, &strip_html(&e.description), 15., c.text)
        })
    }

    /// The way from an artist to the songs of theirs that the listener likes.
    pub(super) fn phone_likes_of(&mut self, ui: &mut Ui, artist: &ArtistPage, c: Colors) {
        let Some(page) = self.liked_page() else { return };
        let Some(likes) = self.v.collection_tools.artist_likes(&artist.uri, &page) else { return };
        if likes.order.is_empty() {
            return;
        }
        let title = tf("Liked Songs by {artist}", &[("artist", &artist.name)]);
        let a = row(ui, ROW);
        let r = tap(ui, "likes-of", a, &title, 0.);
        self.phone_likes_art(ui, sub(a, SIDE, 8., COVER, COVER));
        let (left, room) = (SIDE + COVER + 12., a.width() - COVER - 2. * SIDE - 16.);
        text(ui, sub(a, left, 13., room, 24.), &title, 16., Weight::Medium, c.text);
        let facts = count(likes.order.len() as u64, "{count} song", "{count} songs");
        text(ui, sub(a, left, 38., room, 20.), &facts, 14., Weight::Regular, c.muted);
        if r.clicked() {
            self.go(Route::LikedBy(artist.uri.clone()))
        }
    }

    pub(super) fn phone_liked_by(&mut self, ui: &mut Ui, a: Rect, place: Place, artist: &str) {
        let page = self.liked_page();
        let likes = page.as_ref().and_then(|p| self.v.collection_tools.artist_likes(artist, p));
        let (Some(page), Some(likes)) = (page, likes) else {
            let below = self.phone_bar(ui, a, place, "", 0., 0.);
            return self.phone_waiting(ui, below, &Route::item(LIKED));
        };
        let Page::List(list) = page.as_ref() else { return };
        let title = likes.title();
        self.phone_below(ui, a, place, &title, |this, ui, c| {
            if likes.order.is_empty() {
                if nothing(ui, Icon::Heart, tr("No songs here yet"), "", Some(tr("Go to artist"))) {
                    this.go(Route::item(artist))
                }
                return;
            }
            let uri = likes.context();
            let sort = this.playlist_sort_for(&uri, true);
            let full = this.cached_list_order(&list.tracks, sort, &uri);
            let order = library::sorted_subset(&full, Some(&likes.order));
            let songs = Rows { name: &title, uri: &uri, tracks: &list.tracks, order: Some(&order), own: None, limit: usize::MAX, art: true };
            this.phone_songs(ui, &songs, c)
        })
    }
}
