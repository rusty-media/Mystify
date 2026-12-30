//! The settings for phones, with only what works there.
use super::{colors::Colors, kit::*, sheets::Sheet, shell::Place};
use crate::menus::Menu;
use crate::pages::count;
use crate::*;

/// A line with a name, what is chosen, and what a press opens.
fn line(ui: &mut Ui, key: &str, label: &str, value: &str, c: Colors) -> Response {
    let a = row(ui, 60.);
    let r = tap(ui, key, a, label, 0.);
    let w = a.width() - 2. * SIDE - 28.;
    if value.is_empty() {
        text(ui, sub(a, SIDE, 0., w, 60.), label, 16., Weight::Medium, c.text)
    } else {
        text(ui, sub(a, SIDE, 9., w, 22.), label, 16., Weight::Medium, c.text);
        text(ui, sub(a, SIDE, 32., w, 18.), value, 14., Weight::Regular, c.muted)
    }
    ui.painter().icon(vec2(a.right() - SIDE - 8., a.center().y), 16., Icon::ChevronRight, c.muted);
    r
}

/// Returns whether it was pressed. The whole line is the switch.
fn switch(ui: &mut Ui, label: &str, on: bool, c: Colors) -> bool {
    let w = ui.available_width() - 2. * SIDE - 64.;
    let l = clamp(ui, label, 16., Weight::Medium, w, 3);
    let a = row(ui, (l.size.y + 24.).max(56.));
    let r = tap(ui, ("switch", label), a, label, 0.);
    ui.ctx.access_describe(r.id, |n| {
        n.role = rust_glass::accessibility::Role::Switch;
        n.toggled(on);
    });
    ui.painter().text(vec2(a.left() + SIDE, a.center().y - l.size.y / 2.), &l, c.text);
    let t = ui.ctx.animate_bool(r.id.with("on"), on, Tuning::SNAP).clamp(0., 1.);
    let b = Rect::from_center_size(vec2(a.right() - SIDE - 26., a.center().y), vec2(52., 32.));
    ui.painter().fill(b, Corner::Capsule, c.pressed.lerp(c.accent, t));
    let knob = vec2(b.left() + 16. + 20. * t, b.center().y);
    ui.painter().fill(Rect::from_center_size(knob, Vec2::splat(24.)), Corner::Capsule, c.muted.lerp(c.on_accent, t));
    if on {
        ui.painter().icon(knob, 14., Icon::Check, c.accent)
    }
    r.clicked()
}

fn open_page(ui: &mut Ui, page: String) {
    ui.ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(page))
}

impl Desk {
    /// Says on Home that a new version is out. The button opens its page, where the download is.
    pub(super) fn phone_update(&mut self, ui: &mut Ui, c: Colors) {
        let Some(version) = self.updater.banner_version(&self.extra.dismissed_update).map(str::to_owned) else { return };
        let page = self.updater.newer().map_or_else(String::new, |n| n.1.to_owned());
        let label = tf("Update to {version}", &[("version", &version)]);
        ui.space(8.);
        let a = row(ui, 56.);
        let b = sub(a, SIDE, 0., a.width() - 2. * SIDE, 56.);
        ui.painter().fill(b, 12., c.raised);
        let r = tap(ui, "update", sub(b, 0., 0., b.width() - TOUCH - 4., 56.), &label, 12.);
        ui.painter().icon(vec2(b.left() + 24., b.center().y), 20., Icon::Download, c.accent);
        text(ui, sub(b, 48., 0., b.width() - 52. - TOUCH, 56.), &label, 15., Weight::Semibold, c.text);
        if sign(ui, "update-later", b, b.width() - TOUCH - 4., 4., Icon::Close, 18., tr("Dismiss"), c.muted).clicked() {
            self.extra.dismissed_update = version;
            self.save();
            ui.ctx.request_repaint()
        } else if r.clicked() {
            open_page(ui, page)
        }
        ui.space(8.)
    }

    pub(super) fn phone_settings(&mut self, ui: &mut Ui, a: Rect, place: Place) {
        let c = place.c;
        self.ensure(&Route::Profile);
        let below = self.phone_bar(ui, a, place, tr("Settings"), 1., 0.);
        let clip = ui.clip;
        ui.clip = below.intersect(clip);
        ui.in_rect("settings", below, |ui| {
            ScrollArea::new().id("page").height(below.height()).show(ui, |ui| {
                ui.spacing = 0.;
                self.phone_account(ui, c);
                caption(ui, tr("General"));
                if line(ui, "language", tr("Language"), i18n::current().native_name(), c).clicked() {
                    self.v.phone.sheet = Some(Sheet::Language)
                }
                if line(ui, "theme", tr("Theme"), &self.theme_name(), c).clicked() {
                    self.v.phone.sheet = Some(Sheet::Theme)
                }
                if switch(ui, tr("Reduce motion"), self.extra.reduce, c) {
                    self.extra.reduce ^= true;
                    self.save()
                }
                if switch(ui, tr("Energy saver, 30 fps"), self.extra.eco, c) {
                    self.extra.eco ^= true;
                    self.save()
                }
                if line(ui, "artwork", tr("Artwork quality"), tr(self.extra.artwork.label()), c).clicked() {
                    self.v.phone.sheet = Some(Sheet::Artwork)
                }

                caption(ui, tr("Playback"));
                if line(ui, "quality", tr("Streaming quality"), tr(self.extra.audio_quality.label()), c).clicked() {
                    self.v.phone.sheet = Some(Sheet::Quality)
                }
                let mut sound = false;
                if switch(ui, tr("Normalize volume"), !self.extra.no_normalize, c) {
                    self.extra.no_normalize ^= true;
                    sound = true
                }
                if switch(ui, tr("Gapless playback"), !self.extra.no_gapless, c) {
                    self.extra.no_gapless ^= true;
                    sound = true
                }
                if switch(ui, tr("Crossfade songs"), self.extra.crossfade, c) {
                    self.extra.crossfade ^= true;
                    sound = true
                }
                if sound {
                    self.extra.apply_sound(&self.player);
                    self.save()
                }
                if switch(ui, tr("Auto-advance"), self.audio.auto_advance, c) {
                    self.player.set_auto_advance(!self.audio.auto_advance)
                }
                if switch(ui, tr("Spotify Connect"), !self.extra.no_connect, c) {
                    self.extra.no_connect ^= true;
                    self.connect.enable(!self.extra.no_connect);
                    self.save()
                }
                if switch(ui, tr("Add what I play to my Spotify history"), !self.extra.no_history, c) {
                    self.extra.no_history ^= true;
                    self.history_log.enable(!self.extra.no_history);
                    self.save()
                }

                caption(ui, tr("Lyrics"));
                let size = ["Small", "Normal", "Large"][self.extra.lyric_size.min(2)];
                if line(ui, "lyric-size", tr("Text size"), tr(size), c).clicked() {
                    self.v.phone.sheet = Some(Sheet::LyricSize)
                }
                let mode = LyricMode::ALL.iter().find(|m| m.0 == self.extra.lyric_mode).map_or("", |m| m.1);
                if line(ui, "lyric-mode", tr("Highlight"), tr(mode), c).clicked() {
                    self.v.phone.sheet = Some(Sheet::LyricMode)
                }

                caption(ui, tr("Downloads and storage"));
                self.phone_downloads(ui, c);
                if line(ui, "download-quality", tr("Download quality"), tr(self.extra.download_quality.label()), c).clicked() {
                    self.v.phone.sheet = Some(Sheet::DownloadQuality)
                }
                self.phone_downloaded(ui, c);
                let limit = settings::CACHE_LIMIT_LABELS[settings::cache_limit_index(self.prefs.audio_cache_limit_mb)];
                if line(ui, "cache", tr("Cache limit"), limit, c).clicked() {
                    self.v.phone.sheet = Some(Sheet::Cache)
                }
                if ui.ctx.time - self.v.cache_at >= 10. {
                    self.v.cache_at = ui.ctx.time;
                    self.jobs.cache(false)
                }
                let size = (self.v.cache_bytes.unwrap_or(0) / 1048576).to_string();
                if line(ui, "clear-cache", &tf("Clear cache, {size} MB", &[("size", &size)]), "", c).clicked() {
                    self.popup(ui.ctx, Menu::Clear)
                }

                caption(ui, tr("Proxy"));
                ui.space(4.);
                let a = row(ui, 40.);
                self.v.proxy.mode(ui, sub(a, SIDE, 0., a.width() - 2. * SIDE, 40.));
                ui.space(12.);
                let at = row(ui, 122.);
                ui.in_rect("proxy", sub(at, SIDE, 0., at.width() - 2. * SIDE, 122.), |ui| self.v.proxy.fields(ui));
                self.v.editing |= self.v.proxy.typing;
                if self.v.proxy.ready() {
                    let a = row(ui, 64.);
                    if button(ui, "apply-proxy", sub(a, SIDE, 8., a.width() - 2. * SIDE, TOUCH), tr("Apply and reconnect"), None, true) {
                        self.v.reconnect = self.v.proxy.apply(ui.ctx)
                    }
                }
                self.phone_about(ui, c);
                ui.space(32.)
            })
        });
        ui.clip = clip
    }

    fn phone_account(&mut self, ui: &mut Ui, c: Colors) {
        let (avatar, name) = match self.pages.get(&Route::Profile).map(AsRef::as_ref) {
            Some(Page::Profile(p)) => (p.avatar.clone(), p.display_name.clone()),
            _ => (ImageSet::default(), String::new()),
        };
        let a = row(ui, 88.);
        self.phone_art(ui, sub(a, SIDE, 16., 56., 56.), &avatar, true, Icon::User);
        let w = a.width() - 2. * SIDE - 68.;
        text(ui, sub(a, SIDE + 68., 20., w, 26.), if name.is_empty() { tr("Spotify account") } else { &name }, 18., Weight::Bold, c.text);
        let plan = if self.v.plan.is_empty() { tr("Signed in with Spotify").to_owned() } else { format!("Spotify {}, {}", self.v.plan, self.v.market) };
        text(ui, sub(a, SIDE + 68., 46., w, 20.), &plan, 14., Weight::Regular, c.muted);
        let a = row(ui, 56.);
        let wide = ui.ctx.measure(tr("Sign out"), 15., Weight::Semibold).x + 48.;
        if button(ui, "sign-out", sub(a, SIDE, 4., wide, TOUCH), tr("Sign out"), None, false) {
            self.popup(ui.ctx, Menu::Logout)
        }
    }

    /// What was downloaded, so it can be opened and removed.
    fn phone_downloaded(&mut self, ui: &mut Ui, c: Colors) {
        let mut all: Vec<_> = self.downloads.playlists.values().map(|p| (p.title.clone(), p.uri.clone(), p.art.clone(), p.tracks.len())).collect();
        all.sort_by_key(|p| p.0.to_lowercase());
        lines(ui, all.len(), ROW, |ui, n, a| {
            let (title, uri, art, songs) = &all[n];
            let r = tap(ui, ("downloaded", uri), sub(a, 0., 0., a.width() - TOUCH - 4., ROW), title, 0.);
            self.phone_art(ui, sub(a, SIDE, 8., COVER, COVER), art, false, Icon::Music);
            let left = SIDE + COVER + 12.;
            let room = a.width() - left - TOUCH - 8.;
            text(ui, sub(a, left, 13., room, 24.), title, 16., Weight::Medium, c.text);
            text(ui, sub(a, left, 38., room, 20.), &count(*songs as u64, "{count} song", "{count} songs"), 14., Weight::Regular, c.muted);
            if sign(ui, ("remove-download", uri), a, a.width() - TOUCH - 4., 12., Icon::Trash, 20., tr("Remove download"), c.muted).clicked() {
                self.popup(ui.ctx, Menu::RemoveDownload(uri.clone(), title.clone()))
            } else if r.clicked() {
                self.open(ui.ctx, uri)
            }
        })
    }

    fn phone_about(&mut self, ui: &mut Ui, c: Colors) {
        caption(ui, tr("About Mystify"));
        let about = tf(
            "Mystify {version} is an unofficial Spotify client. Mystify is not affiliated with, endorsed by, or sponsored by Spotify AB.",
            &[("version", updater::CURRENT_VERSION)],
        );
        lines_of(ui, &about, 14., c.muted);
        ui.space(8.);
        let newer = self.updater.newer().map(|(version, page)| (version.to_owned(), page.to_owned()));
        let label = newer.as_ref().map_or_else(|| tr("Check for updates").to_owned(), |n| tf("Update to {version}", &[("version", &n.0)]));
        let summary = self.updater.summary();
        if line(ui, "updates", &label, &summary, c).clicked() {
            match newer {
                Some((_, page)) => open_page(ui, page),
                None if !self.updater.checking() => self.updater.check_now(),
                None => {}
            }
            ui.ctx.request_repaint()
        }
        if line(ui, "debug", tr("Copy debug info"), "", c).clicked() {
            self.v.copy_debug_info = true
        }
        let open = self.v.opened.contains("legal");
        if line(ui, "legal", tr("Legal notices and licenses"), "", c).clicked() {
            if open { self.v.opened.remove("legal"); } else { self.v.opened.insert("legal".into()); }
        }
        if !open {
            return;
        }
        for s in [
            tr("Spotify and the Spotify logo are trademarks of Spotify or its licensors. Music, artwork, lyrics and other content belong to their respective rights holders."),
            tr("Spotify’s terms apply when you use its service. For information about how Spotify handles your data, see its privacy policy."),
            tr("Mystify’s source code is available under the MIT License and comes without warranty. Some bundled resources have separate terms."),
            tr("PlayPlay resources by SpotiRip-Lossless, CC BY-NC-SA 4.0."),
        ] {
            lines_of(ui, s, 14., c.muted);
            ui.space(8.)
        }
        for (label, url) in [
            (tr("Spotify Terms of Use"), "https://www.spotify.com/legal/end-user-agreement/"),
            (tr("Spotify Privacy Policy"), "https://www.spotify.com/legal/privacy-policy/"),
            (tr("PlayPlay resource credits"), "https://github.com/Angelydapeely56/Mystify/blob/main/crates/mystify-core/src/playplay/data/NOTICE.md"),
            (tr("Lyrics dictionary licenses"), "https://github.com/Angelydapeely56/Mystify/blob/main/crates/mystify-core/src/readings/data/NOTICE.md"),
            (tr("View PlayPlay license"), "https://creativecommons.org/licenses/by-nc-sa/4.0/"),
        ] {
            if line(ui, url, label, "", c).clicked() {
                ui.ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(url.into()))
            }
        }
        for paragraph in include_str!("../../../../LICENSE").replace("\r\n", "\n").trim().split("\n\n") {
            ui.space(8.);
            lines_of(ui, paragraph, 13., c.faint)
        }
    }
}
