//! What rises from the bottom: choices, artists and devices. Also the queue and the downloads.
use super::{colors::Colors, kit::*};
use crate::i18n::Language;
use crate::menus::Menu;
use crate::*;
use mystify_core::spclient::AudioQuality;
use mystify_player::UpcomingSource;

const LINE: f32 = 56.;

#[derive(Clone)]
pub enum Sheet {
    Devices,
    Artists(Vec<ArtistRef>),
    LibrarySort,
    /// The list, and whether it is Liked Songs.
    ListSort(String, bool),
    Episodes(String),
    Language,
    Quality,
    DownloadQuality,
    Artwork,
    LyricSize,
    LyricMode,
    Cache,
    Theme,
}

/// One line of a sheet.
struct Choice {
    label: String,
    detail: String,
    on: bool,
    /// Drawn before the label, for themes.
    swatch: Option<(Color, Color)>,
}

impl Choice {
    fn new(label: impl Into<String>, on: bool) -> Self {
        Self { label: label.into(), detail: String::new(), on, swatch: None }
    }
    fn with(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }
}

/// The themes to choose from after the default one, the lightest first.
fn phone_themes() -> impl Iterator<Item = &'static themes::Preset> {
    std::iter::once(themes::FLAT).chain(themes::PRESETS)
}

impl Desk {
    /// The sheet that is open, if any.
    pub(super) fn phone_sheet(&mut self, ctx: &mut Context, c: Colors) {
        let Some(sheet) = self.v.phone.sheet.clone() else { return };
        let title = match &sheet {
            Sheet::Devices => tr("Devices"),
            Sheet::Artists(_) => tr("Artists"),
            Sheet::LibrarySort | Sheet::ListSort(..) | Sheet::Episodes(_) => tr("Sort by"),
            Sheet::Language => tr("Language"),
            Sheet::Quality => tr("Streaming quality"),
            Sheet::DownloadQuality => tr("Download quality"),
            Sheet::Artwork => tr("Artwork quality"),
            Sheet::LyricSize => tr("Text size"),
            Sheet::LyricMode => tr("Lyrics"),
            Sheet::Cache => tr("Cache limit"),
            Sheet::Theme => tr("Theme"),
        };
        let choices = self.phone_choices(&sheet);
        let (screen, safe) = (ctx.screen, ctx.safe_area());
        let width = (screen.width() - safe.left - safe.right).min(560.);
        let most = screen.height() - safe.top - safe.bottom - 24.;
        let connect = matches!(sheet, Sheet::Devices) && choices.is_empty();
        let body = if connect { 140. } else { choices.len() as f32 * LINE };
        let height = (body + 64.).min(most) + safe.bottom;
        let quick = self.extra.reduce || ctx.theme.reduce_motion;
        let id = Id::new("phone-sheet-in");
        let started = match ctx.try_get::<(u64, f64)>(id) {
            // Drawn in the last frame, so it is still the same one.
            Some((frame, at)) if ctx.frame <= frame + 1 => at,
            _ => ctx.time,
        };
        let frame = ctx.frame;
        ctx.set(id, (frame, started));
        let t = if quick { 1. } else { ((ctx.time - started) / 0.22).clamp(0., 1.) as f32 };
        if t < 1. {
            ctx.request_repaint()
        }
        let t = 1. - (1. - t).powi(3);
        let mut close = false;
        let mut chosen = None;
        over(ctx, "sheet", Order::Popover, screen, |ui| {
            ui.painter().fill(screen, 0., c.scrim.fade(t));
            let a = rect(safe.left + (screen.width() - safe.left - safe.right - width) / 2., screen.bottom() - height * t, width, height);
            let outside = ui.interact(ui.make_id("outside"), Rect { min: screen.min, max: vec2(screen.right(), a.top()) }, Sense::Click);
            close = outside.clicked();
            // Lower than the screen, so that only its upper corners are round.
            ui.painter().fill(Rect { min: a.min, max: a.max + vec2(0., 28.) }, 20., c.overlay);
            text(ui, sub(a, SIDE + 4., 8., width - 2. * SIDE - TOUCH, TOUCH), title, 18., Weight::Bold, c.text);
            if sign(ui, "close", a, width - 4. - TOUCH, 8., Icon::Close, 20., tr("Close panel"), c.muted).clicked() {
                close = true
            }
            let b = sub(a, 0., 60., width, height - 60. - safe.bottom);
            ui.clip = b.intersect(screen);
            if connect {
                return self.phone_no_devices(ui, b, c);
            }
            ui.in_rect("choices", b, |ui| {
                ScrollArea::new().id("sheet").height(b.height()).show(ui, |ui| {
                    ui.spacing = 0.;
                    lines(ui, choices.len(), LINE, |ui, i, a| {
                        let x = &choices[i];
                        let r = tap(ui, ("choice", i), a, &x.label, 0.);
                        let mut left = SIDE + 4.;
                        if let Some((back, front)) = x.swatch {
                            let b = sub(a, left, 14., 28., 28.);
                            ui.painter().fill(b, Corner::Capsule, back);
                            ui.painter().stroke(b, Corner::Capsule, 1., c.line);
                            ui.painter().fill(b.shrink(8.), Corner::Capsule, front);
                            left += 40.
                        }
                        let color = if x.on { c.accent } else { c.text };
                        let room = width - left - 56.;
                        if x.detail.is_empty() {
                            text(ui, sub(a, left, 0., room, LINE), &x.label, 16., Weight::Medium, color)
                        } else {
                            text(ui, sub(a, left, 7., room, 22.), &x.label, 16., Weight::Medium, color);
                            text(ui, sub(a, left, 30., room, 18.), &x.detail, 13., Weight::Regular, c.muted)
                        }
                        if x.on {
                            ui.painter().icon(vec2(a.right() - 32., a.center().y), 20., Icon::Check, c.accent)
                        }
                        if r.clicked() {
                            chosen = Some(i)
                        }
                    })
                })
            })
        });
        if let Some(i) = chosen {
            self.v.phone.sheet = None;
            self.phone_chosen(ctx, sheet, i);
            ctx.request_repaint()
        } else if close {
            self.v.phone.sheet = None;
            ctx.request_repaint()
        }
    }

    fn phone_no_devices(&mut self, ui: &mut Ui, a: Rect, c: Colors) {
        let off = self.extra.no_connect && !self.v.offline;
        let why = if self.v.offline {
            tr("Spotify Connect requires an internet connection.")
        } else if off {
            tr("Connect is off")
        } else {
            tr("Connecting…")
        };
        center(ui, sub(a, SIDE, 8., a.width() - 2. * SIDE, 40.), why, 15., Weight::Medium, c.muted);
        if self.v.offline {
            return;
        }
        let label = if off { tr("Turn on Connect") } else { tr("Try again") };
        let wide = (ui.ctx.measure(label, 15., Weight::Semibold).x + 48.).min(a.width() - 2. * SIDE);
        if button(ui, "connect", sub(a, (a.width() - wide) / 2., 60., wide, TOUCH), label, None, true) {
            if off {
                self.extra.no_connect = false;
                self.connect.enable(true);
                self.save()
            } else {
                self.connect.refresh()
            }
        }
    }

    /// Devices that can be chosen here: this phone, and what Spotify Connect lists.
    fn phone_devices(&self) -> Vec<connect::DeviceView> {
        let snap = &self.v.connect;
        if self.v.offline || self.extra.no_connect || !snap.enabled {
            return Vec::new();
        }
        let mut all: Vec<_> = snap.cluster.iter().flat_map(|x| &x.devices).cloned().collect();
        all.sort_by_key(|d| (!(d.is_self || d.id == snap.local_id), d.is_offline));
        all
    }

    /// The device that plays, if it is not this one.
    pub(super) fn phone_device(&self) -> Option<String> {
        let id = self.remote_target()?;
        let device = self.v.connect.cluster.as_ref()?.device(id)?;
        Some(device.name.clone())
    }

    fn phone_choices(&self, sheet: &Sheet) -> Vec<Choice> {
        let extra = &self.extra;
        match sheet {
            Sheet::Devices => {
                let remote = self.remote_target();
                let here = |d: &connect::DeviceView| d.is_self || d.id == self.v.connect.local_id;
                self.phone_devices()
                    .iter()
                    .map(|d| {
                        let on = remote.map_or(here(d), |id| id == d.id);
                        if here(d) { Choice::new(tr("This phone"), on) } else { Choice::new(&d.name, on).with(d.subtitle()) }
                    })
                    .collect()
            }
            Sheet::Artists(all) => all.iter().map(|x| Choice::new(&x.name, false)).collect(),
            Sheet::LibrarySort => LibrarySort::ALL.iter().map(|x| Choice::new(tr(x.1), extra.library_sort == x.0)).collect(),
            Sheet::ListSort(uri, liked) => {
                let now = self.playlist_sort_for(uri, *liked);
                PLAYLIST_SORTS
                    .iter()
                    .map(|&key| {
                        let on = now.key == key;
                        let choice = Choice::new(playlist_sort_label(key, *liked), on);
                        // Chosen again, a column runs the other way.
                        if on && key != PlaylistSort::Custom { choice.with(if now.desc { "↓" } else { "↑" }) } else { choice }
                    })
                    .collect()
            }
            Sheet::Episodes(uri) => EpisodeSort::ALL.iter().map(|&x| Choice::new(x.label(), self.episode_sort_for(uri) == x)).collect(),
            Sheet::Language => Language::ALL.iter().map(|x| Choice::new(x.native_name(), *x == i18n::current())).collect(),
            Sheet::Quality => AudioQuality::ALL.iter().map(|x| Choice::new(tr(x.label()), extra.audio_quality == *x).with(tr(x.detail()))).collect(),
            Sheet::DownloadQuality => AudioQuality::ALL.iter().map(|x| Choice::new(tr(x.label()), extra.download_quality == *x).with(tr(x.detail()))).collect(),
            Sheet::Artwork => ArtworkQuality::ALL.iter().map(|x| Choice::new(tr(x.label()), extra.artwork == *x)).collect(),
            Sheet::LyricSize => ["Small", "Normal", "Large"].iter().enumerate().map(|(i, x)| Choice::new(tr(x), extra.lyric_size == i)).collect(),
            Sheet::LyricMode => LyricMode::ALL.iter().map(|x| Choice::new(tr(x.1), extra.lyric_mode == x.0)).collect(),
            Sheet::Cache => {
                let on = settings::cache_limit_index(self.prefs.audio_cache_limit_mb);
                settings::CACHE_LIMIT_LABELS.iter().enumerate().map(|(i, x)| Choice::new(*x, i == on)).collect()
            }
            Sheet::Theme => {
                let now = self.effective_theme();
                let mut all = vec![Choice { swatch: Some((Color::hex(0x121016), ACCENT)), ..Choice::new(tr("Default"), themes::find(now).is_none()) }];
                all.extend(phone_themes().map(|p| Choice { swatch: Some((Color::hex(p.base), Color::hex(p.accent))), ..Choice::new(p.name, p.id == now) }));
                all
            }
        }
    }

    fn phone_chosen(&mut self, ctx: &mut Context, sheet: Sheet, i: usize) {
        match sheet {
            Sheet::Devices => {
                let devices = self.phone_devices();
                let Some(d) = devices.get(i) else { return };
                let here = d.is_self || d.id == self.v.connect.local_id;
                if self.remote_target().map_or(here, |id| id == d.id) {
                    return;
                }
                let nothing_plays = self.v.connect.cluster.as_ref().is_none_or(|x| x.active_device_id.is_empty());
                if d.is_offline || !d.can_play || !d.can_transfer {
                    ctx.toast(Some(Icon::Info), tr("This device can't receive playback."))
                } else if nothing_plays {
                    ctx.toast(Some(Icon::Info), tr("There is no active playback to transfer."))
                } else {
                    self.play_on(ctx, &d.id)
                }
                return;
            }
            Sheet::Artists(all) => {
                self.v.expanded = false;
                return self.open(ctx, &all[i].uri);
            }
            Sheet::LibrarySort => self.extra.library_sort = LibrarySort::ALL[i].0,
            Sheet::ListSort(uri, liked) => {
                let next = self.playlist_sort_for(&uri, liked).click_header(PLAYLIST_SORTS[i]);
                return self.set_playlist_sort(&uri, next);
            }
            Sheet::Episodes(uri) => return self.set_episode_sort(&uri, EpisodeSort::ALL[i]),
            Sheet::Language => {
                let next = Language::ALL[i];
                if next == i18n::current() {
                    return;
                }
                self.extra.language = Some(next);
                i18n::set(next);
                ctx.text.set_locale(next.code());
                self.v.last_tray = None;
                // Spotify's own titles are in the old language.
                self.pages.retain(|r, _| matches!(r, Route::Profile | Route::Library(_)));
                self.loading.clear();
                self.errors.clear();
                self.reload(Route::library())
            }
            Sheet::Quality => {
                self.extra.audio_quality = AudioQuality::ALL[i];
                mystify_core::spclient::set_audio_quality(self.extra.audio_quality)
            }
            Sheet::DownloadQuality => self.extra.download_quality = AudioQuality::ALL[i],
            Sheet::Artwork => return self.set_artwork(ctx, ArtworkQuality::ALL[i]),
            Sheet::LyricSize => self.extra.lyric_size = i,
            Sheet::LyricMode => self.extra.lyric_mode = LyricMode::ALL[i].0,
            Sheet::Cache => {
                let next = settings::CACHE_LIMITS_MB[i];
                self.prefs.audio_cache_limit_mb = next;
                self.jobs.apply_cache_limit(next * 1024 * 1024)
            }
            Sheet::Theme => return self.set_theme(ctx, if i == 0 { "" } else { phone_themes().nth(i - 1).map_or("", |p| p.id) }),
        }
        self.save()
    }

    // ----- queue -----

    pub(super) fn phone_queue(&mut self, ui: &mut Ui, a: Rect, t: &Track, c: Colors) {
        let safe = ui.ctx.safe_area();
        ui.painter().fill(a, 0., c.background);
        let a = Rect { min: vec2(a.left() + safe.left, a.top() + safe.top), max: vec2(a.right() - safe.right, a.bottom()) };
        let w = a.width();
        if sign(ui, "close", a, 4., 4., Icon::ChevronDown, 22., tr("Close panel"), c.text).clicked() {
            self.v.pane = Pane::None
        }
        center(ui, sub(a, 60., 4., w - 120., TOUCH), tr("Queue"), 18., Weight::Bold, c.text);
        let local = self.remote_target().is_none();
        let upcoming = self.audio.upcoming.clone();
        if local && !upcoming.is_empty() && sign(ui, "clear", a, w - 4. - TOUCH, 4., Icon::Trash, 20., tr("Clear all"), c.muted).clicked() {
            self.player.send(PlayerCommand::ClearUpcoming)
        }
        let b = sub(a, 0., 56., w, a.height() - 56.);
        ui.clip = ui.clip.intersect(b);
        // Up to three groups, in the order in which they play.
        let group = |s: UpcomingSource| match s {
            UpcomingSource::UserQueue(_) => 0,
            UpcomingSource::Context(_) | UpcomingSource::SmartShuffle(_) => 1,
            UpcomingSource::Autoplay(_) => 2,
        };
        let from = self.audio.context_label.clone();
        ui.in_rect("queue", b, |ui| {
            ScrollArea::new().id("page").height(b.height()).show(ui, |ui| {
                ui.spacing = 0.;
                caption(ui, tr("Now playing"));
                let a = row(ui, 64.);
                self.phone_queue_line(ui, a, t, true, SIDE, c);
                if upcoming.is_empty() {
                    nothing(ui, Icon::MusicQueue, tr("Nothing up next"), "", None);
                }
                for g in 0..3 {
                    let items: Vec<usize> = (0..upcoming.len()).filter(|&i| group(upcoming[i].source) == g).collect();
                    if items.is_empty() {
                        continue;
                    }
                    let title = match g {
                        0 => tr("Next in queue").to_owned(),
                        1 if !from.is_empty() => tf("Next from: {label}", &[("label", &from)]),
                        1 => tr("Next up").to_owned(),
                        _ => tr("Similar songs").to_owned(),
                    };
                    caption(ui, &title);
                    self.phone_queue_group(ui, &upcoming, &items, local, c)
                }
                ui.space(24. + safe.bottom)
            })
        })
    }

    fn phone_queue_line(&mut self, ui: &mut Ui, a: Rect, t: &Track, on: bool, end: f32, c: Colors) {
        self.phone_art(ui, sub(a, SIDE, 8., 48., 48.), &t.art, false, Icon::Music);
        let room = a.width() - SIDE - 60. - end;
        text(ui, sub(a, SIDE + 60., 10., room, 24.), item_title(&t.uri, &t.title), 16., Weight::Medium, if on { c.accent } else { c.text });
        text(ui, sub(a, SIDE + 60., 34., room, 20.), i18n::label(&t.artist_names), 14., Weight::Regular, c.muted)
    }

    /// A press plays, a long one opens the menu, and the grip at the end moves the song.
    fn phone_queue_group(&mut self, ui: &mut Ui, all: &[mystify_player::UpcomingItem], items: &[usize], local: bool, c: Colors) {
        const HIGH: f32 = 64.;
        let end = if local { 2. * TOUCH + 8. } else { SIDE };
        let place = |by: f32, k: usize| (k as f32 + (by / HIGH).round()).clamp(0., items.len() as f32 - 1.) as usize;
        let moving = self.v.phone.moving.and_then(|(i, by)| Some((items.iter().position(|&x| x == i)?, by)));
        let mut dropped = None;
        let mut lifted = None;
        lines(ui, items.len(), HIGH, |ui, k, a| {
            let i = items[k];
            let t = &all[i].track;
            let mut b = a;
            if let Some((from, by)) = moving {
                let to = place(by, from);
                if k == from {
                    lifted = Some((k, a.translate(vec2(0., by))));
                    b = a.translate(vec2(0., by))
                } else if from < k && k <= to {
                    b = a.translate(vec2(0., -HIGH))
                } else if to <= k && k < from {
                    b = a.translate(vec2(0., HIGH))
                }
            }
            let held = moving.is_some_and(|m| m.0 == k);
            if held {
                ui.painter().fill(b, 8., c.raised)
            }
            let r = tap(ui, ("next", i, &t.uri), sub(b, 0., 0., b.width() - end, HIGH), item_title(&t.uri, &t.title), 0.);
            self.phone_queue_line(ui, b, t, false, end, c);
            if r.clicked() {
                return self.play_next_up(ui.ctx, i);
            } else if r.secondary_clicked {
                return self.popup(ui.ctx, Menu::track(t.clone(), None));
            }
            if !local {
                return;
            }
            if sign(ui, ("remove", i, &t.uri), b, b.width() - end, 8., Icon::Close, 18., tr("Remove from queue"), c.muted).clicked() {
                self.player.send(PlayerCommand::RemoveUpcoming(all[i].source))
            }
            let grip = sub(a, a.width() - TOUCH - 4., 8., TOUCH, TOUCH);
            let r = ui.interact(ui.make_id(("grip", i, &t.uri)), grip, Sense::Drag);
            if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::Button, grip) {
                n.label(tr("Move song"));
            }
            ui.painter().icon(sub(b, b.width() - TOUCH - 4., 8., TOUCH, TOUCH).center(), 20., Icon::ChevronsUpDown, c.muted);
            if r.held {
                let by = self.v.phone.moving.filter(|m| m.0 == i).map_or(0., |m| m.1) + r.delta.y;
                self.v.phone.moving = Some((i, by));
                ui.ctx.request_repaint()
            } else if r.released {
                dropped = self.v.phone.moving.take().map(|(i, by)| (k, i, by))
            } else if ui.ctx.access_requested(r.id, &rust_glass::accessibility::Action::Click) {
                // A screen reader cannot drag, so each press moves the song up by one.
                dropped = Some((k, i, -HIGH))
            }
        });
        if let Some((k, a)) = lifted {
            // On top of those it passes.
            ui.painter().fill(a, 8., c.raised);
            self.phone_queue_line(ui, a, &all[items[k]].track, false, end, c)
        }
        if let Some((k, i, by)) = dropped {
            let to = items[place(by, k)];
            if to != i {
                self.player.move_upcoming(i, to)
            }
        }
    }

    // ----- downloads -----

    /// The download that runs and those that wait, above the library.
    pub(super) fn phone_downloads(&mut self, ui: &mut Ui, c: Colors) {
        let Some(d) = &self.download else { return };
        let (uri, title, done, total, canceling) = (d.uri.clone(), d.title.clone(), d.done, d.total, d.canceling);
        let a = row(ui, 72.);
        let b = sub(a, SIDE, 4., a.width() - 2. * SIDE, 64.);
        ui.painter().fill(b, 12., c.raised);
        let room = b.width() - 24. - TOUCH;
        text(ui, sub(b, 12., 9., room, 22.), &title, 15., Weight::Semibold, c.text);
        let what = if total == 0 {
            tr("Downloading…").to_owned()
        } else {
            tf("Downloading {done} of {total}", &[("done", &done.to_string()), ("total", &total.to_string())])
        };
        let more = self.v.download_queue.len();
        let what = if more > 0 { format!("{what} · +{more}") } else { what };
        text(ui, sub(b, 12., 32., room, 18.), &what, 13., Weight::Regular, c.muted);
        let line = sub(b, 12., 56., room, 3.);
        ui.painter().fill(line, Corner::Capsule, c.pressed);
        ui.painter().fill(rect(line.left(), line.top(), line.width() * (done as f32 / total.max(1) as f32).clamp(0., 1.), 3.), Corner::Capsule, c.accent);
        if !canceling && sign(ui, "cancel-download", b, b.width() - TOUCH - 4., 8., Icon::Close, 18., tr("Cancel download"), c.muted).clicked() {
            self.cancel_download(ui.ctx, &uri)
        }
        ui.ctx.request_repaint_after(Duration::from_millis(250))
    }
}
