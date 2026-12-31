//! The interface for phones, at the sizes of common ones.
use super::*;
use crate::phone::FOR_TESTS;
use rust_glass::{accessibility::Role, Insets};

const SMALL_PHONE: (u32, u32) = (360, 800);
const BIG_PHONE: (u32, u32) = (412, 915);
/// Pixels per point.
const SHARP: u32 = 2;
/// Status bar and gesture bar.
const EDGES: Insets = Insets { left: 0., top: 32., right: 0., bottom: 24. };

struct Phone(Walk);
impl std::ops::Deref for Phone {
    type Target = Walk;
    fn deref(&self) -> &Walk {
        &self.0
    }
}
impl std::ops::DerefMut for Phone {
    fn deref_mut(&mut self) -> &mut Walk {
        &mut self.0
    }
}
impl Drop for Phone {
    fn drop(&mut self) {
        FOR_TESTS.set(false);
        i18n::set(i18n::Language::English);
    }
}

impl Phone {
    async fn new(size: (u32, u32), edges: Insets) -> Self {
        Self::sharp(size, edges, SHARP as f32).await
    }
    async fn sharp(size: (u32, u32), edges: Insets, sharp: f32) -> Self {
        FOR_TESTS.set(true);
        let mut w = Walk::scaled(((size.0 as f32 * sharp) as u32, (size.1 as f32 * sharp) as u32), sharp).await;
        w.host.ctx.set_safe_area(edges, 0.);
        w.desk().extra.reduce = true;
        w.desk().extra.skin = Some(Skin::default());
        w.desk().v.snapshot_ready = false;
        w.wait().await;
        Self(w)
    }
    /// Dark text on light surfaces. No theme that comes with the app does that, but a file can.
    async fn light(&mut self) {
        let css = ":root { --bg-top: #ffffff; --bg-bottom: #f1eff7; --panel: #ffffff; --text: #17151c; --muted: #5b5766; --accent: #7a4fe0; }";
        let folder = themes::folder();
        let base = PathBuf::from(std::env::var_os("MYSTIFY_FIXTURE").expect("a fixture directory"));
        assert!(folder.starts_with(&base), "this would change the listener's own themes: {folder:?}");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("light.css"), css).unwrap();
        self.desk().extra.theme = themes::files::Theme::parse("light.css", css.into()).id;
        for _ in 0..40 {
            if css::light() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            self.frames(2)
        }
    }
    async fn back(&mut self) {
        self.events(&[E::Back]);
        self.wait().await
    }
    async fn open(&mut self, label: &str) {
        self.click(label);
        self.wait().await
    }
    /// Everything that can be pressed is at least 48 points high and wide, and in reach.
    fn check(&self, page: &str) {
        let ctx = &self.host.ctx;
        let (screen, safe) = (ctx.screen, ctx.safe_area());
        let mut bad = Vec::new();
        for n in ctx.access_nodes() {
            let pressed = matches!(n.role, Role::Button | Role::Switch | Role::Link | Role::SearchInput | Role::TextInput);
            if !pressed || !screen.contains(n.rect.center()) {
                continue;
            }
            // Lines of lyrics are as wide as the screen, and close to each other so they can be read.
            let high = if page == "lyrics" && n.rect.width() > screen.width() * 0.8 { 40. } else { 47.9 };
            if n.rect.width() < 47.9 || n.rect.height() < high {
                bad.push(format!("{:?} is {:.0}×{:.0}", n.label, n.rect.width(), n.rect.height()))
            }
            // Lists go below the status bar on purpose, but what stays in place does not.
            if n.rect.bottom() <= safe.top {
                bad.push(format!("{:?} is under the status bar", n.label))
            }
        }
        // What a screen reader gets: all of it has something to say, and nothing lies behind something.
        for s in ctx.seen() {
            if s.text.trim().is_empty() && s.role != Role::ScrollView {
                bad.push(format!("a {:?} at {:?} says nothing", s.role, s.pixels))
            }
        }
        assert!(bad.is_empty(), "{page}:\n{}", bad.join("\n"));
    }
}

fn long(t: &mut Track) {
    t.title = format!("{} — Live at the Old Harbour Concert Hall, Remastered Anniversary Edition", t.title);
    t.artist_names = "Donaudampfschifffahrtsgesellschaft & The Very Long Orchestra of the Northern Islands".into();
}

/// The same pages with names that do not fit.
fn lengthen(d: &mut Desk) {
    for page in d.pages.values_mut() {
        match Arc::make_mut(page) {
            Page::List(l) => {
                l.title = "Songs for a very long night train ride from Vienna to the sea and back again".into();
                l.tracks.iter_mut().for_each(long)
            }
            Page::Album(a) => {
                a.title = "An album whose title goes on for much longer than any phone is wide".into();
                a.tracks.iter_mut().for_each(long)
            }
            Page::Artist(a) => a.name = "The Very Long Orchestra of the Northern Islands and Friends".into(),
            _ => (),
        }
    }
}

async fn tour(size: (u32, u32), light: bool, names: bool) {
    let mut w = Phone::new(size, EDGES).await;
    tour_with(&mut w, size, if light { "light" } else { "dark" }, names).await
}
async fn tour_with(w: &mut Phone, size: (u32, u32), look: &str, names: bool) {
    let light = look == "light";
    let tag = format!("phone-{}-{look}{}", size.0, if names { "-long" } else { "" });
    if light {
        w.light().await
    }
    if names {
        i18n::set(i18n::Language::German);
    }
    w.wait().await;
    assert_eq!(css::light(), light);
    let mut n = 0;
    let mut shot = |w: &Phone, name: &str| {
        w.save(&format!("{tag}-{n:02}-{name}"));
        w.check(name);
        n += 1
    };
    shot(w, "home");
    w.play("water", 1, 74_000, true).await;
    if names {
        let mut tracks: Vec<Track> = w.desk().pages[&Route::item("spotify:album:water")].playback().unwrap().2.to_vec();
        tracks.iter_mut().for_each(long);
        w.desk().start("Songs for a very long night train ride", "spotify:album:water", &tracks, 1);
        w.wait().await;
        w.desk().player.send(PlayerCommand::SetPaused(true));
        w.wait().await
    }
    shot(w, "home-playing");
    for (name, route) in [
        ("library", Route::library()),
        ("playlist", list("m_road")),
        ("liked", Route::item(LIKED)),
        ("album", Route::item("spotify:album:water")),
        ("artist", Route::item("spotify:artist:juno")),
        ("show", Route::item("spotify:show:pod_city")),
        ("search", Route::Search(String::new())),
        ("results", Route::Search("water".into())),
        ("recents", Route::Recents(0)),
        ("settings", Route::Settings),
    ] {
        w.go(route).await;
        if names {
            lengthen(w.desk());
            w.wait().await
        }
        shot(w, name)
    }
    let d = w.desk();
    d.v.expanded = true;
    w.wait().await;
    shot(w, "now-playing");
    w.desk().v.lyrics_open = true;
    w.wait().await;
    shot(w, "lyrics");
    w.desk().v.lyrics_open = false;
    w.desk().v.pane = Pane::Queue;
    w.wait().await;
    shot(w, "queue");
    w.desk().v.pane = Pane::None;
    w.wait().await;
    let more = tr("More options");
    w.open(more).await;
    shot(w, "menu");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_tour_small_dark() {
    tour(SMALL_PHONE, false, false).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_tour_small_light_with_long_names() {
    tour(SMALL_PHONE, true, true).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_tour_big_dark_with_long_names() {
    tour(BIG_PHONE, false, true).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_tour_big_light() {
    tour(BIG_PHONE, true, false).await
}

/// The theme with one color behind everything, chosen by hand.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_tour_flat() {
    let mut w = Phone::new(BIG_PHONE, EDGES).await;
    w.go(Route::Settings).await;
    w.desk().v.phone.sheet = Some(crate::phone::Sheet::Theme);
    w.wait().await;
    w.open(themes::FLAT.name).await;
    assert_eq!(w.desk().extra.theme, themes::FLAT.id);
    w.desk().v.phone.sheet = None;
    for route in [Route::home(), Route::library(), Route::item("spotify:album:water")] {
        w.go(route.clone()).await;
        // Down the left edge, where nothing but the background is.
        let (wide, pixels) = (w.size.0 as usize, w.host.pixels());
        let above_tabs = w.size.1 as usize * 3 / 4;
        for y in (0..above_tabs).step_by(16) {
            let at = (y * wide + 2) * 4;
            assert_eq!(pixels[at..at + 3], [0, 0, 0], "{route:?} at {y}");
        }
    }
    w.go(Route::home()).await;
    tour_with(&mut w, BIG_PHONE, "flat", false).await
}

/// While a finger moves a page, everything on it moves by the same whole pixels. Text that is
/// rounded in another way than the covers next to it hops.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_text_does_not_hop_in_a_scroll() {
    let album = Route::item("spotify:album:water");
    let same = [2., 2.625, 3.75].map(|sharp| (sharp, album.clone()));
    let pages = [album, Route::home(), Route::library(), Route::item(LIKED), Route::Settings].map(|page| (3.5, page));
    for (sharp, page) in same.into_iter().chain(pages) {
        let mut w = Phone::sharp(SMALL_PHONE, EDGES, sharp).await;
        w.desk().extra.theme = themes::FLAT.id.into();
        w.go(page.clone()).await;
        let wide = w.size.0 as usize;
        let mut finger = 600.;
        w.events(&[E::TouchStart(1, vec2(200., finger))]);
        for _ in 0..30 {
            finger -= 10.;
            w.events(&[E::TouchMove(1, vec2(200., finger))])
        }
        // The rows of songs without the scroll bar, clear of the bars above and below.
        let row = |y: usize| y * wide * 4..(y * wide + wide * 9 / 10) * 4;
        let (top, bottom) = ((200. * sharp) as usize, (560. * sharp) as usize);
        let mut before = w.host.pixels();
        let mut moved = 0;
        for step in 0..24 {
            finger -= 1. / sharp;
            w.events(&[E::TouchMove(1, vec2(200., finger))]);
            let now = w.host.pixels();
            // Colors may differ by the dither, but nothing may be elsewhere.
            let differs = |by: usize| {
                (top..bottom).flat_map(|y| now[row(y)].iter().zip(&before[row(y + by)])).filter(|(a, b)| a.abs_diff(**b) > 8).count()
            };
            let (by, wrong) = (0..3).map(|by| (by, differs(by))).min_by_key(|x| x.1).unwrap();
            assert_eq!(wrong, 0, "{page:?} at {sharp}, step {step}: {wrong} values are not where the page went, {by} pixels up");
            moved += by;
            before = now
        }
        assert!((23..=25).contains(&moved), "{page:?} at {sharp}: {moved}")
    }
}

/// The largest text of Android on a small phone: everything is larger, so there is less room.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_tour_large_text() {
    tour((280, 622), false, true).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_tour_large_text_plain() {
    tour((280, 622), true, false).await
}

/// A new version shows on Home and in the settings. Android installs it, so it only opens the page.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_update_opens_its_page() {
    let mut w = Phone::new(SMALL_PHONE, EDGES).await;
    w.desk().updater.simulated_update = Some(true);
    w.desk().updater.check_now();
    w.wait().await;
    assert!(!w.desk().updater.visible());
    w.open("Update to 99.0.0").await;
    w.save("phone-update-home");
    let opened = |w: &Phone| w.host.ctx.host_commands.iter().any(|c| matches!(c, rust_glass::context::HostCommand::OpenUrl(u) if u == "https://example.com/99.0.0"));
    assert!(opened(&w), "{:?}", w.host.ctx.host_commands.len());
    w.open("Dismiss").await;
    assert!(w.node("Update to 99.0.0").is_none());
}

/// What TalkBack reads on some pages, and what it does.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_with_a_screen_reader() {
    use rust_glass::accessibility::Action;
    let mut w = Phone::new(SMALL_PHONE, EDGES).await;
    w.play("water", 1, 74_000, true).await;
    let texts = |w: &Phone| w.host.ctx.seen().into_iter().map(|s| s.text).collect::<Vec<_>>();
    w.go(list("m_road")).await;
    let said = texts(&w);
    let song = w.desk().pages[&list("m_road")].playback().unwrap().2[0].clone();
    let row = format!("{}, {}", song.title, song.artist_names);
    assert!(said.iter().any(|s| s.starts_with(&row)), "no {row:?} in {said:#?}");
    assert!(said.iter().any(|s| s.starts_with("Expand player, ")), "{said:#?}");
    let tab = w.host.ctx.seen().into_iter().find(|s| s.role == Role::Tab && s.selected).expect("a chosen tab");
    assert_eq!(tab.text, "Home");
    // What Now Playing covers is not read.
    w.open("Expand player").await;
    let seen = w.host.ctx.seen();
    assert!(!seen.iter().any(|s| s.role == Role::Tab), "{seen:#?}");
    let line = seen.iter().find(|s| s.role == Role::Slider).expect("a seek line");
    let before = w.desk().audio.position_ms;
    let id = w.node("Seek").unwrap().id;
    assert_eq!(line.numeric.unwrap().value.round() as u64, before / 1000);
    w.events(&[E::Access(id, Action::Increment)]);
    w.wait().await;
    let now = w.desk().audio.position_ms;
    assert!((now as i64 - before as i64 - 10_000).abs() < 1500, "{before} to {now}: one step is ten seconds");
    // Settings say whether a switch is on, and a press turns it.
    w.back().await;
    w.go(Route::Settings).await;
    let on = |w: &Phone| w.host.ctx.seen().into_iter().find(|s| s.text == "Reduce motion").unwrap().toggled;
    assert_eq!(on(&w), Some(true));
    let id = w.node("Reduce motion").unwrap().id;
    w.events(&[E::Access(id, Action::Click)]);
    w.wait().await;
    assert_eq!(on(&w), Some(false));
}

/// The back gesture closes one thing at a time, and leaves the app only at the very end.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_back_leaves_one_thing_at_a_time() {
    let mut w = Phone::new(SMALL_PHONE, EDGES).await;
    w.play("water", 1, 74_000, true).await;
    w.open("Library").await;
    assert_eq!(w.desk().route, Route::library());
    w.go(list("m_road")).await;
    w.open("Expand player").await;
    assert!(w.desk().v.expanded);
    w.open("Queue").await;
    assert_eq!(w.desk().v.pane, Pane::Queue);
    w.desk().v.phone.sheet = Some(crate::phone::Sheet::Devices);
    w.wait().await;
    w.back().await;
    assert!(w.desk().v.phone.sheet.is_none() && w.desk().v.pane == Pane::Queue);
    w.back().await;
    assert!(w.desk().v.pane == Pane::None && w.desk().v.expanded);
    w.open("Lyrics").await;
    assert!(w.desk().v.lyrics_open);
    w.back().await;
    assert!(!w.desk().v.lyrics_open && w.desk().v.expanded);
    w.open("More options").await;
    assert!(w.desk().v.menu.is_some());
    w.back().await;
    assert!(w.desk().v.menu.is_none() && w.desk().v.expanded);
    w.back().await;
    assert!(!w.desk().v.expanded);
    assert_eq!(w.desk().route, list("m_road"));
    w.back().await;
    assert_eq!(w.desk().route, Route::library());
    w.back().await;
    assert_eq!(w.desk().route, Route::home());
    w.back().await;
    assert_eq!(w.desk().route, Route::home(), "nothing left but to go to the home screen");
}

/// Typing with the keyboard up, with words that are put together from several keys.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_search_with_the_keyboard() {
    let mut w = Phone::new(SMALL_PHONE, EDGES).await;
    w.play("water", 1, 74_000, true).await;
    w.open("Search").await;
    w.open("What do you want to play?").await;
    assert!(w.desk().v.searching, "the field takes the keyboard");
    w.host.ctx.set_safe_area(EDGES, 300.);
    w.wait().await;
    assert!(w.find("Library").is_none() && w.find("Expand player").is_none(), "tabs make room for the keyboard");
    w.text("đường về nhà");
    for _ in 0..12 {
        tokio::time::sleep(Duration::from_millis(40)).await;
        w.frames(3)
    }
    w.wait().await;
    assert_eq!(w.desk().v.query, "đường về nhà");
    assert_eq!(w.desk().route, Route::Search("đường về nhà".into()));
    assert!(w.desk().v.searching, "still in the field after the results came");
    w.save("phone-keyboard");
    w.host.ctx.set_safe_area(EDGES, 0.);
    w.back().await;
    assert_eq!(w.desk().route, Route::home(), "one step, however often the text changed");
}

/// On its side, with a camera cut out of one edge.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_on_its_side() {
    let edges = Insets { left: 40., top: 0., right: 0., bottom: 24. };
    let mut w = Phone::new((800, 360), edges).await;
    w.play("water", 1, 74_000, true).await;
    let safe = |w: &Phone, page: &str| {
        w.save(&format!("phone-side-{page}"));
        w.check(page);
        for n in w.host.ctx.access_nodes().iter().filter(|n| n.role == Role::Button && w.host.ctx.screen.contains(n.rect.center())) {
            assert!(n.rect.center().x > 40., "{page}: {:?} is behind the camera", n.label)
        }
    };
    safe(&w, "home");
    w.go(list("m_road")).await;
    safe(&w, "playlist");
    w.open("Expand player").await;
    safe(&w, "now-playing");
    w.open("More options").await;
    safe(&w, "menu");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_presses() {
    let mut w = Phone::new(SMALL_PHONE, EDGES).await;
    // A press on a song plays the list it is in.
    w.go(Route::item("spotify:album:water")).await;
    let page = w.desk().pages[&Route::item("spotify:album:water")].clone();
    let songs = page.playback().unwrap().2.to_vec();
    w.open(&songs[1].title).await;
    assert_eq!(w.desk().audio.now_playing.as_ref().map(|t| t.uri.clone()), Some(songs[1].uri.clone()));
    // A long one opens its menu.
    let p = w.find(&songs[0].title).unwrap();
    w.right_press(p);
    w.wait().await;
    assert!(matches!(&w.desk().v.menu, Some(menus::Menu::Song(t, _)) if t.uri == songs[0].uri));
    w.save("phone-song-menu");
    w.check("song menu");
    w.open("Add to queue").await;
    assert_eq!(w.desk().audio.upcoming[0].track.uri, songs[0].uri);
    // The queue: remove, and move with the grip.
    w.open("Expand player").await;
    w.open("Queue").await;
    let before = w.desk().audio.upcoming.len();
    let cross = w.top("Remove from queue");
    w.press(cross);
    w.wait().await;
    assert_eq!(w.desk().audio.upcoming.len(), before - 1);
    let first = w.desk().audio.upcoming[0].track.uri.clone();
    let grip = w.top("Move song");
    w.at(grip);
    w.events(&[E::PointerDown]);
    for i in 1..=8 {
        w.at(grip + vec2(0., i as f32 * 8.));
    }
    w.save("phone-queue-moving");
    w.events(&[E::PointerUp]);
    w.wait().await;
    assert_eq!(w.desk().audio.upcoming[1].track.uri, first, "one place down");
    w.back().await;
    // Seeking.
    let line = w.node("Seek").expect("a seek line").rect;
    w.press(vec2(line.left() + line.width() * 0.5, line.top() + 24.));
    w.wait().await;
    let audio = &w.desk().audio;
    let at = audio.position_ms as f32 / audio.duration_ms as f32;
    assert!((at - 0.5).abs() < 0.06, "at {at}");
    // Sort choices come up from below.
    w.back().await;
    w.go(list("m_road")).await;
    w.open("Sort by").await;
    w.save("phone-sort");
    w.check("sort");
    w.open("Title").await;
    assert_eq!(w.desk().playlist_sort_for("spotify:playlist:m_road", false).key, PlaylistSort::Title);
}

/// Places that fail, are empty or very long.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_bad_pages() {
    let mut w = Phone::new(SMALL_PHONE, EDGES).await;
    for (name, uri) in [("offline", BAD_OFFLINE), ("empty", BAD_EMPTY), ("fields", BAD_FIELDS), ("huge", BAD_HUGE)] {
        w.go(Route::item(uri)).await;
        w.save(&format!("phone-bad-{name}"));
        w.check(name)
    }
    // Three thousand songs, and only those in sight are drawn.
    assert!(w.host.ctx.access_nodes().len() < 120);
    w.at(vec2(180., 500.));
    for _ in 0..30 {
        w.events(&[E::Scroll(vec2(0., -4000.))])
    }
    w.wait().await;
    w.save("phone-bad-huge-below");
    assert!(w.host.ctx.access_nodes().len() < 120);
}

/// The pages that are reached from others, and what comes up over them.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn phone_other_pages() {
    let mut w = Phone::new(SMALL_PHONE, EDGES).await;
    let cards = w.desk().pages.values().find_map(|p| match p.as_ref() {
        Page::Artist(a) => Some(a.albums.clone()),
        _ => None,
    });
    let user = Route::User("spotify:user:someone".into());
    let profile = UserProfileView {
        uri: "spotify:user:someone".into(),
        display_name: "Somebody with a rather long name for a profile".into(),
        followers: 1234,
        location: "Hà Nội".into(),
        bio: "Songs for rainy days.".into(),
        public_playlists: cards.unwrap_or_default(),
        ..Default::default()
    };
    w.desk().pages.insert(user.clone(), Arc::new(Page::User(profile)));
    for (name, route) in [
        ("user", user),
        ("episode", Route::item("spotify:episode:pod_city0")),
        ("artist", Route::item("spotify:artist:vera")),
        ("liked-by", Route::LikedBy("spotify:artist:vera".into())),
    ] {
        w.go(route).await;
        w.save(&format!("phone-other-{name}"));
        w.check(name)
    }
    // Lyrics, with their tools.
    w.play("water", 1, 74_000, true).await;
    w.desk().v.expanded = true;
    w.desk().v.lyrics_open = true;
    w.wait().await;
    w.open("Song lyric offset").await;
    w.save("phone-lyrics-offset");
    w.check("lyrics");
    w.open("Song lyric offset").await;
    w.open("Find in lyrics").await;
    w.text("way");
    w.wait().await;
    w.save("phone-lyrics-find");
    w.check("lyrics");
    w.desk().v.lyrics_open = false;
    w.desk().v.expanded = false;
    use menus::Menu;
    let playlist = "spotify:playlist:m_road".to_owned();
    for (name, menu) in [
        ("create", Menu::Create),
        ("edit", Menu::Edit { uri: playlist.clone(), name: "Night train".into(), desc: "Songs for the way home".into(), folder: false }),
        ("delete", Menu::Delete(playlist.clone(), "Night train".into())),
        ("remove-download", Menu::RemoveDownload(playlist.clone(), "Night train".into())),
        ("details", Menu::Details(playlist, "Night train".into(), true)),
        ("logout", Menu::Logout),
    ] {
        w.desk().v.menu = Some(menu);
        w.wait().await;
        assert!(w.desk().v.menu.is_some(), "{name} stays open");
        w.save(&format!("phone-dialog-{name}"));
        w.check(name);
        w.back().await;
        assert!(w.desk().v.menu.is_none(), "back closes {name}")
    }
    for (name, sheet) in [
        ("devices", crate::phone::Sheet::Devices),
        ("theme", crate::phone::Sheet::Theme),
        ("language", crate::phone::Sheet::Language),
    ] {
        w.desk().v.phone.sheet = Some(sheet);
        w.wait().await;
        w.save(&format!("phone-sheet-{name}"));
        w.check(name);
        w.back().await
    }
}

/// Signing in, on a small phone and on its side.
#[test]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
fn phone_sign_in() {
    FOR_TESTS.set(true);
    for (w, h, side) in [(360, 800, "upright"), (800, 360, "side")] {
        let mut host = Headless::new(w * SHARP, h * SHARP, SHARP as f32).unwrap();
        host.ctx.set_accessibility(true);
        host.ctx.set_safe_area(EDGES, 0.);
        let mut app = crate::smoke::signed_out_app(&mut host.ctx);
        let waiting = Auth::Waiting {
            code: "ABCD1234".into(),
            url: "https://spotify.com/pair".into(),
            base: "spotify.com/pair".into(),
            end: Instant::now() + Duration::from_secs(180),
        };
        let start = || Auth::Start("Connect your Spotify account to get started.");
        for (name, auth, form) in [("start", start(), false), ("locked", Auth::Locked, false), ("checking", Auth::Checking, false), ("code", waiting, false), ("proxy", start(), true)] {
            app.auth = auth;
            app.proxy = form.then(proxy::Form::default);
            host.step(&mut app, 0.02, &[E::Focus(true)]);
            host.settle(&mut app, 0.5);
            if let Some(dir) = std::env::var_os("LAB_OUT") {
                let file = PathBuf::from(dir).join(format!("phone-sign-in-{side}-{name}.png"));
                image::RgbaImage::from_raw(w * SHARP, h * SHARP, host.pixels()).unwrap().save(file).unwrap()
            }
            for n in host.ctx.access_nodes().iter().filter(|n| n.role == Role::Button) {
                assert!(n.rect.height() >= 40. && n.rect.left() >= 0. && n.rect.right() <= w as f32, "{name}: {:?} at {:?}", n.label, n.rect)
            }
        }
        // The back gesture leaves the form.
        host.step(&mut app, 0.02, &[E::Back]);
        assert!(app.proxy.is_none())
    }
    FOR_TESTS.set(false)
}
