use super::*;
use crate::css::Base;
use crate::model::Skin;
use crate::themes::{self, Palette, PRESETS};

fn themes() -> Vec<(String, CustomTheme)> {
    let mut all = Vec::new();
    for (skin, layout) in Skin::ALL {
        let mut add = |name: &str, base: Base| {
            css::set_skin(skin);
            css::set_base(base);
            all.push((format!("{name}, {layout}"), css::active()));
        };
        add("Plain", Base::Plain);
        add("Palette", Base::Palette(Palette::default()));
        for p in PRESETS.iter().chain([themes::FLAT]) {
            add(p.name, Base::Preset(p))
        }
        for t in themes::shipped() {
            add(&t.name, Base::File(t.colors))
        }
    }
    css::set_base(Base::Plain);
    css::set_skin(Skin::default());
    all
}

fn ratio(a: Color, b: Color) -> f32 {
    contrast(luminance(a), luminance(b))
}

#[track_caller]
fn check(name: &str, c: &Colors) {
    let behind = [c.background, c.background_top, c.surface, c.raised, c.pressed, c.overlay];
    for (what, front) in [("text", c.text), ("muted", c.muted), ("faint", c.faint), ("accent", c.accent), ("danger", c.danger)] {
        for b in behind {
            assert!(ratio(front, b) >= READABLE, "{name}: {what} has {:.2} on {:06x}", ratio(front, b), b.to_hex());
        }
    }
    assert!(ratio(c.on_accent, c.accent) >= READABLE, "{name}: on the play button");
    for s in behind.into_iter().chain([c.text, c.accent, c.line]) {
        assert_eq!(s.a, 1., "{name}: see-through");
    }
}

#[test]
fn every_theme_can_be_read() {
    let all = themes();
    assert!(all.len() > 2 * PRESETS.len());
    for (name, theme) in &all {
        let c = Colors::of(theme);
        check(name, &c);
        for cover in [0xffffff, 0x000000, 0xff0000, 0xfff000, 0x2040ff, 0x808080] {
            let wash = c.wash(cover);
            assert!(ratio(c.text, wash) >= READABLE && ratio(c.muted, wash) >= READABLE, "{name}: cover {cover:06x}");
        }
    }
}

#[test]
fn the_colors_of_the_desktop_stay_where_they_can() {
    css::set_skin(Skin::Spotify);
    let c = colors();
    css::set_skin(Skin::default());
    let shown = [c.background, c.surface, c.raised, c.pressed, c.overlay, c.text, c.accent, c.on_accent].map(Color::to_hex);
    assert_eq!(shown, [0, 0x121212, 0x1f1f1f, 0x2a2a2a, 0x282828, 0xffffff, 0x1ed760, 0]);
}

#[test]
fn the_flat_theme_has_one_color_behind_everything() {
    for (skin, _) in Skin::ALL {
        css::set_skin(skin);
        css::set_base(Base::Preset(themes::FLAT));
        let c = colors();
        assert!(c.flat && c.background == Color::BLACK);
        assert_eq!(c.wash(0xff8040), c.background, "a cover does not color it");
        let faces = [c.background, c.surface, c.raised, c.pressed].map(luminance);
        assert!(faces.is_sorted_by(|a, b| a < b), "they can be told apart: {faces:?}");
    }
    css::set_base(Base::Plain);
    css::set_skin(Skin::Glass);
    assert!(!colors().flat, "the default keeps its gradient");
    css::set_skin(Skin::default());
}

#[test]
fn careless_themes_are_repaired() {
    let gray = Some(Color::hex(0x777777));
    check("all the same gray", &Colors::of(&CustomTheme {
        bg_top: gray, bg_bottom: gray, panel: gray, raised: gray, hover: gray, popup: gray,
        text: gray, muted: gray, faint: gray, accent: gray, ink: gray, ..Default::default()
    }));
    let white = Some(Color::WHITE);
    let light = Colors::of(&CustomTheme { bg_top: white, bg_bottom: white, ..Default::default() });
    check("light", &light);
    assert_eq!(light.text, Color::BLACK, "stands out from the details next to it");
    let veil = Some(Color::white(0.1));
    check("see-through", &Colors::of(&CustomTheme { panel: veil, raised: veil, popup: veil, ..Default::default() }));
}

#[test]
fn a_new_theme_is_noticed() {
    let before = colors();
    assert_eq!(colors(), before);
    css::set_dynamic_accent(Some(Color::hex(0xffc000)));
    assert_eq!(colors().accent.to_hex(), 0xffc000);
    css::set_dynamic_accent(None);
    assert_eq!(colors(), before);
}

/// `cargo test --release -p mystify --lib phone_colors_cost -- --ignored --nocapture`
#[test]
#[ignore = "measures time"]
fn phone_colors_cost() {
    const N: u32 = 100_000;
    let theme = css::active();
    let time = |f: &dyn Fn() -> Colors| {
        let start = std::time::Instant::now();
        for _ in 0..N {
            std::hint::black_box(f());
        }
        start.elapsed() / N
    };
    println!("per frame {:?}, after a change {:?}", time(&colors), time(&|| Colors::of(std::hint::black_box(&theme))));
}

/// A phone page in several themes. `MYSTIFY_PICTURE` names the file.
#[test]
#[ignore = "requires a graphics adapter"]
fn phone_colors_picture() {
    use crate::*;
    use rust_glass::{app::{App, FrameInfo}, headless::Headless};

    const PAGE: Vec2 = vec2(360., 800.);
    struct Pages(Vec<(String, Colors)>);
    impl App for Pages {
        fn setup(&mut self, ctx: &mut Context) {
            add_fonts(ctx)
        }
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            for (n, (name, c)) in self.0.iter().enumerate() {
                c.apply(ctx);
                let area = rect(n as f32 * PAGE.x, 0., PAGE.x, PAGE.y);
                region(ctx, ("page", n), area, |ui| page(ui, area, name, c));
            }
        }
    }
    fn page(ui: &mut Ui, a: Rect, name: &str, c: &Colors) {
        let cover = 0xb0508c;
        ui.painter().fill(a, 0., c.background);
        ui.painter().gradient(sub(a, 0., 0., 360., 300.), 0., c.wash(cover), c.background, vec2(0., 1.));
        text(ui, sub(a, 16., 40., 328., 34.), name, 24., Weight::Bold, c.text);
        text(ui, sub(a, 16., 74., 328., 20.), "Playlist · 64 songs", 14., Weight::Regular, c.muted);
        ui.painter().fill(sub(a, 288., 100., 56., 56.), Corner::Capsule, c.accent);
        ui.painter().icon(sub(a, 288., 100., 56., 56.).center(), 24., Icon::Play, c.on_accent);
        for (x, label, on) in [(16., "Songs", true), (100., "Albums", false)] {
            let chip = sub(a, x, 108., 76., 40.);
            ui.painter().fill(chip, Corner::Capsule, if on { c.accent } else { c.raised });
            center(ui, chip, label, 14., Weight::Semibold, if on { c.on_accent } else { c.text });
        }
        for (i, song) in ["Mưa đêm", "Đường về nhà", "Biển lặng", "Sáng sớm", "Last Crossing"].iter().enumerate() {
            let row = sub(a, 0., 176. + i as f32 * 64., 360., 64.);
            if i == 2 {
                ui.painter().fill(row, 0., c.pressed);
            }
            ui.painter().fill(sub(row, 16., 8., 48., 48.), 6., Color::hex(cover).lerp(Color::hex(0x3060a0), i as f32 / 4.));
            text(ui, sub(row, 76., 10., 200., 22.), song, 16., Weight::Medium, if i == 0 { c.accent } else { c.text });
            text(ui, sub(row, 76., 32., 200., 20.), "Bài thử", 14., Weight::Regular, c.muted);
            right(ui, sub(row, 280., 22., 64., 20.), "3:42", 13., Weight::Regular, c.faint);
        }
        let sheet = sub(a, 8., 508., 344., 100.);
        ui.painter().fill(sheet, 20., c.overlay);
        text(ui, sub(sheet, 20., 14., 300., 24.), "Add to queue", 16., Weight::Medium, c.text);
        ui.painter().fill(sub(sheet, 20., 50., 304., 1.), 0., c.line);
        text(ui, sub(sheet, 20., 62., 300., 24.), "Remove download", 16., Weight::Medium, c.danger);
        let bar = sub(a, 0., 632., 360., 168.);
        ui.painter().fill(bar, 0., c.surface);
        ui.painter().fill(sub(bar, 0., 0., 360., 1.), 0., c.line);
        let player = sub(bar, 8., 10., 344., 64.);
        ui.painter().fill(player, 14., c.raised);
        ui.painter().fill(sub(player, 8., 8., 48., 48.), 8., Color::hex(cover));
        text(ui, sub(player, 68., 10., 200., 22.), "Mưa đêm", 15., Weight::Semibold, c.text);
        text(ui, sub(player, 68., 32., 200., 20.), "Bài thử", 13., Weight::Regular, c.muted);
        ui.painter().icon(sub(player, 292., 8., 48., 48.).center(), 22., Icon::Pause, c.text);
        for (i, (label, sign)) in [("Home", Icon::Home), ("Search", Icon::Search), ("Library", Icon::Library)].into_iter().enumerate() {
            let tab = sub(bar, i as f32 * 120., 84., 120., 56.);
            let color = if i == 0 { c.accent } else { c.muted };
            ui.painter().icon(tab.center() - vec2(0., 10.), 22., sign, color);
            center(ui, sub(tab, 0., 34., 120., 18.), label, 12., Weight::Medium, color);
        }
    }

    let all = themes();
    let wanted = ["Plain, Mystify", "Plain, Liquid Glass", "Nord, Mystify", "Sunset, Liquid Glass"];
    let mut pages: Vec<_> = wanted.iter().map(|w| all.iter().find(|t| t.0 == *w).map(|t| (t.0.clone(), Colors::of(&t.1))).unwrap()).collect();
    let white = Some(Color::WHITE);
    pages.push(("Light".into(), Colors::of(&CustomTheme { bg_top: white, bg_bottom: Some(Color::hex(0xf1eff7)), accent: Some(Color::hex(0x7a4fe0)), ..Default::default() })));
    let (w, h) = (PAGE.x as u32 * pages.len() as u32 * 2, PAGE.y as u32 * 2);
    let mut host = Headless::new(w, h, 2.).unwrap();
    let mut app = Pages(pages);
    app.setup(&mut host.ctx);
    host.settle(&mut app, 0.5);
    let file = std::env::var("MYSTIFY_PICTURE").expect("MYSTIFY_PICTURE");
    image::RgbaImage::from_raw(w, h, host.pixels()).unwrap().save(file).unwrap();
}
