//! Pictures of the pages for phones, to decide on them before they are built. Nothing here can be
//! pressed, and the covers and names are invented.
//!
//! `MYSTIFY_PICTURES=<folder> cargo test -p mystify --lib phone_pages_pictures -- --ignored`
use super::colors::Colors;
use crate::css::{self, Base, CustomTheme};
use crate::*;
use rust_glass::{app::{App, FrameInfo}, headless::Headless};

/// The status bar, and the bar for gestures.
const TOP: f32 = 32.;
const BOTTOM: f32 = 24.;
const SIDE: f32 = 16.;
/// Nothing that can be pressed is smaller.
const TOUCH: f32 = 48.;
const COVER: u32 = 0xb0508c;

struct Names {
    song: &'static str,
    artist: &'static str,
    from: &'static str,
}
const SHORT: Names = Names { song: "Đường về nhà", artist: "Juno Vale", from: "Rain on the window" };
const LONG: Names = Names {
    song: "Những ngày mưa cuối cùng của mùa hè năm ấy (Live at the Harbour)",
    artist: "Pale Harbor, Loop Collective, Студия на Лесной, 雨宿り",
    from: "Songs for a very long way home through the night",
};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Playing,
    Library,
}
struct Screen {
    page: Page,
    size: Vec2,
    colors: Colors,
    names: &'static Names,
}
struct Sheet(Vec<Screen>);
const GUTTER: f32 = 24.;

impl App for Sheet {
    fn setup(&mut self, ctx: &mut Context) {
        add_fonts(ctx)
    }
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let all = ctx.screen;
        ctx.background().fill(all, 0., Color::hex(0x6d6a75));
        let mut x = GUTTER;
        for (n, s) in self.0.iter().enumerate() {
            s.colors.apply(ctx);
            let a = rect(x, GUTTER, s.size.x, s.size.y);
            x = a.right() + GUTTER;
            region(ctx, ("phone", n), a, |ui| {
                ui.clip = a;
                match s.page {
                    Page::Playing => playing(ui, a, &s.colors, s.names),
                    Page::Library => library(ui, a, &s.colors, s.names),
                }
                status(ui, a, &s.colors)
            });
        }
    }
}

fn status(ui: &mut Ui, a: Rect, c: &Colors) {
    text(ui, sub(a, 24., 6., 60., 20.), "9:41", 13., Weight::Semibold, c.text);
    ui.painter().icon(sub(a, a.width() - 40., 8., 16., 16.).center(), 15., Icon::Wifi, c.text);
    let home = Rect::from_center_size(vec2(a.center().x, a.bottom() - 10.), vec2(120., 4.));
    ui.painter().fill(home, Corner::Capsule, c.text.fade(0.7));
}

/// A sign in the middle of its touch area.
fn sign(ui: &mut Ui, x: f32, y: f32, icon: Icon, size: f32, color: Color) {
    ui.painter().icon(vec2(x + TOUCH / 2., y + TOUCH / 2.), size, icon, color)
}

fn cover(ui: &mut Ui, a: Rect, corner: impl Into<Corner>, hue: u32) {
    let color = Color::hex(hue);
    ui.painter().gradient(a, corner, color.lerp(Color::WHITE, 0.22), color.lerp(Color::BLACK, 0.45), vec2(0.6, 1.));
}

fn playing(ui: &mut Ui, a: Rect, c: &Colors, names: &Names) {
    let (w, h) = (a.width(), a.height());
    ui.painter().fill(a, 0., c.background);
    ui.painter().gradient(sub(a, 0., 0., w, h * 0.72), 0., c.wash(COVER), c.background, vec2(0., 1.));

    let mut y = TOP + 4.;
    sign(ui, a.left() + 4., a.top() + y, Icon::ChevronDown, 22., c.text);
    sign(ui, a.right() - 4. - TOUCH, a.top() + y, Icon::Ellipsis, 22., c.text);
    center(ui, sub(a, 60., y + 5., w - 120., 18.), "Playing from playlist", 12., Weight::Regular, c.muted);
    center(ui, sub(a, 60., y + 22., w - 120., 20.), names.from, 14., Weight::Semibold, c.text);
    y += TOUCH;

    // What is left of the height goes between the parts, so the controls stay in reach of the thumb.
    let side = 24.;
    let inner = w - 2. * side;
    let title = clamp(ui, names.song, 24., Weight::Bold, inner - 60., 2);
    let titles = title.size.y + 28.;
    let parts = [inner, titles, 44., 76., TOUCH];
    let room = h - BOTTOM - y - parts.iter().sum::<f32>();
    let gap = |share: f32| room * share;

    y += gap(0.17);
    let art = sub(a, side, y, inner, inner);
    ui.painter().shadow(art.shrink(10.), 12., 22., Color::black(0.4));
    cover(ui, art, 12., COVER);
    let (mid, r) = (art.center(), inner * 0.3);
    ui.painter().stroke(Rect::from_center_size(mid, vec2(r * 2., r * 2.)), Corner::Capsule, 2., Color::white(0.5));
    ui.painter().fill(Rect::from_center_size(mid + vec2(r * 0.5, -r * 0.35), vec2(r, r)), Corner::Capsule, Color::white(0.24));
    y += inner + gap(0.22);

    ui.painter().text(vec2(a.left() + side, a.top() + y), &title, c.text);
    text(ui, sub(a, side, y + titles - 24., inner - 60., 24.), names.artist, 16., Weight::Regular, c.muted);
    sign(ui, a.right() - side - TOUCH + 11., a.top() + y + (titles - TOUCH) / 2., Icon::Heart, 26., c.accent);
    y += titles + gap(0.17);

    let track = sub(a, side, y + 8., inner, 4.);
    let done = 0.38;
    ui.painter().fill(track, Corner::Capsule, c.text.fade(0.24));
    ui.painter().fill(rect(track.left(), track.top(), inner * done, 4.), Corner::Capsule, c.text);
    ui.painter().fill(Rect::from_center_size(vec2(track.left() + inner * done, track.center().y), vec2(14., 14.)), Corner::Capsule, c.text);
    text(ui, sub(a, side, y + 22., 60., 18.), "1:24", 13., Weight::Regular, c.muted);
    right(ui, sub(a, side, y + 22., inner, 18.), "3:42", 13., Weight::Regular, c.muted);
    y += 44. + gap(0.12);

    let middle = y + 38.;
    let button = Rect::from_center_size(vec2(a.center().x, a.top() + middle), vec2(76., 76.));
    ui.painter().fill(button, Corner::Capsule, c.accent);
    ui.painter().icon(button.center(), 32., Icon::Pause, c.on_accent);
    let step = (inner - TOUCH) / 4.;
    for (i, icon, size, color) in [
        (0., Icon::Shuffle, 24., c.accent),
        (1., Icon::SkipBack, 32., c.text),
        (3., Icon::SkipForward, 32., c.text),
        (4., Icon::Repeat, 24., c.muted),
    ] {
        sign(ui, a.left() + side + i * step, a.top() + middle - TOUCH / 2., icon, size, color)
    }
    // What is on has a dot too, not only a color.
    ui.painter().fill(Rect::from_center_size(vec2(a.left() + side + TOUCH / 2., a.top() + middle + 20.), vec2(4., 4.)), Corner::Capsule, c.accent);
    y += 76. + gap(0.18);

    let buttons = [(Icon::Smartphone, "This phone"), (Icon::Lyrics, "Lyrics"), (Icon::MusicQueue, "Queue")];
    let widths = buttons.map(|(_, label)| ui.ctx.measure(label, 13., Weight::Medium).x);
    // Each gets the same room around its label.
    let around = (inner - 16. - widths.iter().sum::<f32>()) / 3.;
    let mut x = side;
    for ((icon, label), tw) in buttons.into_iter().zip(widths) {
        let b = sub(a, x, y, tw + around, TOUCH);
        x += b.width() + 8.;
        ui.painter().fill(b, Corner::Capsule, c.raised);
        ui.painter().stroke(b, Corner::Capsule, 1., c.line);
        let left = b.center().x - (tw + 24.) / 2.;
        ui.painter().icon(vec2(left + 9., b.center().y), 18., icon, c.text);
        text(ui, rect(left + 24., b.top(), tw + 2., TOUCH), label, 13., Weight::Medium, c.text);
    }
}

enum Art {
    Liked,
    Files,
    Square(u32),
    Round(u32),
}

fn library(ui: &mut Ui, a: Rect, c: &Colors, names: &Names) {
    let (w, h) = (a.width(), a.height());
    ui.painter().gradient(a, 0., c.background_top, c.background, vec2(0., 0.5));
    let foot = 64. + 8. + 64. + BOTTOM;

    let y = TOP + 8.;
    text(ui, sub(a, SIDE, y, 200., TOUCH), "Library", 28., Weight::Bold, c.text);
    sign(ui, a.right() - 4. - 2. * TOUCH, a.top() + y, Icon::Search, 24., c.text);
    sign(ui, a.right() - 4. - TOUCH, a.top() + y, Icon::Plus, 24., c.text);

    let y = y + TOUCH + 4.;
    let mut x = SIDE;
    for label in ["Playlists", "Albums", "Artists", "Podcasts", "Downloaded"] {
        let chip = sub(a, x, y + 6., ui.ctx.measure(label, 14., Weight::Medium).x + 24., 36.);
        ui.painter().fill(chip, Corner::Capsule, c.raised);
        ui.painter().stroke(chip, Corner::Capsule, 1., c.line);
        center(ui, chip, label, 14., Weight::Medium, c.text);
        x += chip.width() + 8.;
    }

    let y = y + TOUCH + 4.;
    ui.painter().icon(vec2(a.left() + SIDE + 9., a.top() + y + TOUCH / 2.), 18., Icon::Sort, c.text);
    text(ui, sub(a, SIDE + 26., y, 200., TOUCH), "Recents", 14., Weight::Medium, c.text);
    sign(ui, a.right() - 4. - TOUCH, a.top() + y, Icon::Grid, 20., c.muted);

    let y = y + TOUCH;
    let rows = [
        (Art::Liked, "Liked Songs", "Playlist · 64 songs", true, true),
        (Art::Files, "Local files", "On this phone · 128 songs", false, false),
        (Art::Square(COVER), names.from, "Playlist · Mystify", true, false),
        (Art::Round(0x3b7a8c), "Juno Vale", "Artist", false, false),
        (Art::Square(0xc27a3a), "Long Way Down to Water", "Album · Vera Lund", false, false),
        (Art::Square(0x4a5fb8), "Дорога домой", "Playlist · Студия на Лесной", true, false),
        (Art::Round(0x7a5aa8), "Night Ferry", "Artist", false, false),
        (Art::Square(0x3f8a5c), "雨宿り", "Album · 雨宿り", false, false),
        (Art::Square(0x9a4550), "Kitchen radio", "Playlist · 212 songs", false, false),
    ];
    let end = a.bottom() - foot;
    let clip = ui.clip;
    ui.clip = Rect { min: a.min, max: vec2(a.right(), end) };
    for (i, (art, name, detail, saved, pinned)) in rows.iter().enumerate() {
        let row = sub(a, 0., y + i as f32 * 72., w, 72.);
        let pic = sub(row, SIDE, 8., 56., 56.);
        match *art {
            Art::Liked => {
                ui.painter().gradient(pic, 6., Color::hex(0x6d4be0), Color::hex(0xc9b8f5), vec2(1., 1.));
                ui.painter().icon(pic.center(), 24., Icon::Heart, Color::WHITE)
            }
            Art::Files => {
                ui.painter().fill(pic, 6., c.raised);
                ui.painter().icon(pic.center(), 24., Icon::Folder, c.text)
            }
            Art::Square(hue) => cover(ui, pic, 6., hue),
            Art::Round(hue) => cover(ui, pic, Corner::Capsule, hue),
        }
        // The list that plays.
        let on = i == 2;
        let left = SIDE + 56. + 12.;
        let room = w - left - SIDE - if on { 32. } else { 0. };
        text(ui, sub(row, left, 13., room, 24.), name, 16., Weight::Medium, if on { c.accent } else { c.text });
        let mut x = left;
        for (shown, icon) in [(*pinned, Icon::Pin), (*saved, Icon::Download)] {
            if shown {
                ui.painter().icon(vec2(row.left() + x + 7., row.top() + 48.), 14., icon, c.accent);
                x += 20.
            }
        }
        text(ui, sub(row, x, 38., w - x - SIDE - if on { 32. } else { 0. }, 20.), detail, 14., Weight::Regular, c.muted);
        if on {
            ui.painter().icon(vec2(row.right() - SIDE - 10., row.center().y), 20., Icon::Wave, c.accent)
        }
    }
    ui.clip = clip;

    let bar = sub(a, 0., h - foot, w, foot);
    ui.painter().fill(bar, 0., c.surface);
    ui.painter().fill(sub(bar, 0., 0., w, 1.), 0., c.line);
    let player = sub(bar, 8., 8., w - 16., 64.);
    ui.painter().fill(player, 12., c.raised);
    cover(ui, sub(player, 8., 8., 48., 48.), 6., COVER);
    let pw = player.width();
    text(ui, sub(player, 68., 11., pw - 68. - 2. * TOUCH - 8., 22.), names.song, 15., Weight::Semibold, c.text);
    text(ui, sub(player, 68., 32., pw - 68. - 2. * TOUCH - 8., 20.), names.artist, 13., Weight::Regular, c.muted);
    sign(ui, player.right() - 4. - 2. * TOUCH, player.top() + 8., Icon::Pause, 24., c.text);
    sign(ui, player.right() - 4. - TOUCH, player.top() + 8., Icon::SkipForward, 24., c.text);
    let line = sub(player, 12., 61., pw - 24., 2.);
    ui.painter().fill(line, Corner::Capsule, c.pressed);
    ui.painter().fill(rect(line.left(), line.top(), line.width() * 0.38, 2.), Corner::Capsule, c.accent);
    let each = w / 3.;
    for (i, (label, icon)) in [("Home", Icon::Home), ("Search", Icon::Search), ("Library", Icon::Library)].into_iter().enumerate() {
        let tab = sub(bar, i as f32 * each, 72., each, 64.);
        let color = if i == 2 { c.accent } else { c.muted };
        ui.painter().icon(vec2(tab.center().x, tab.top() + 24.), 24., icon, color);
        center(ui, sub(tab, 0., 40., each, 18.), label, 12., if i == 2 { Weight::Bold } else { Weight::Medium }, color);
    }
}

#[test]
#[ignore = "requires a graphics adapter"]
fn phone_pages_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("MYSTIFY_PICTURES").expect("MYSTIFY_PICTURES"));
    let of = |skin| {
        css::set_skin(skin);
        css::set_base(Base::Plain);
        let c = super::colors::colors();
        css::set_skin(Skin::default());
        c
    };
    let (mystify, glass) = (of(Skin::Spotify), of(Skin::Glass));
    let white = Some(Color::WHITE);
    css::set_active(CustomTheme { bg_top: white, bg_bottom: Some(Color::hex(0xf1eff7)), accent: Some(Color::hex(0x7a4fe0)), ..Default::default() });
    let light = super::colors::colors();
    css::set_active(CustomTheme::default());
    let (big, small) = (vec2(412., 915.), vec2(360., 800.));
    for (page, file) in [(Page::Playing, "now-playing.png"), (Page::Library, "library.png")] {
        let screen = |size, colors, names| Screen { page, size, colors, names };
        let screens = vec![screen(big, mystify, &SHORT), screen(big, glass, &SHORT), screen(big, light, &SHORT), screen(small, mystify, &LONG)];
        let w = screens.iter().map(|s| s.size.x + GUTTER).sum::<f32>() + GUTTER;
        let (w, h) = (w as u32 * 2, (big.y + 2. * GUTTER) as u32 * 2);
        let mut sheet = Sheet(screens);
        let mut host = Headless::new(w, h, 2.).unwrap();
        sheet.setup(&mut host.ctx);
        host.settle(&mut sheet, 0.5);
        image::RgbaImage::from_raw(w, h, host.pixels()).unwrap().save(folder.join(file)).unwrap();
    }
}
