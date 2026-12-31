//! The screen of the trial, until the real interface is connected: a text field for the keyboard, a
//! long list below glass, and buttons for the player. It answers whether the interface library is
//! good enough on a phone, see `docs/superpowers/plans/2026-12-30-android.md`.

use crate::bridge::PlayerControl;
use rust_glass::prelude::*;
use std::sync::Arc;

const SONGS: usize = 1_000;
const ROW: f32 = 56.0;

pub struct Trial {
    control: Arc<dyn PlayerControl>,
    text: String,
    picked: Option<usize>,
}

impl Trial {
    pub fn new(control: Arc<dyn PlayerControl>) -> Self {
        Self { control, text: String::new(), picked: None }
    }

    fn row(&mut self, ui: &mut Ui, i: usize) {
        let r = ui.allocate_response(vec2(ui.available_width(), ROW), Sense::Click);
        if r.clicked() {
            self.picked = Some(i);
        }
        let cover = rect(r.rect.min.x, r.rect.min.y + 6.0, 44.0, 44.0);
        let color = Color::from_hsv(i as f32 * 0.137 % 1.0, 0.6, 0.8);
        ui.painter().fill(cover, 6.0, color);
        let words = Rect { min: vec2(cover.max.x + 12.0, r.rect.min.y + 8.0), max: r.rect.max };
        ui.in_rect(("song", i), words, |ui| {
            ui.spacing = 2.0;
            ui.strong(&format!("Bài hát số {}", i + 1));
            ui.caption(if self.picked == Some(i) { "Đã chọn" } else { "Nghệ sĩ" });
        });
    }
}

impl App for Trial {
    fn setup(&mut self, ctx: &mut Context) {
        ctx.theme.dark = true;
    }

    fn update(&mut self, ctx: &mut Context, info: &FrameInfo) {
        let (screen, safe) = (ctx.screen, ctx.safe_area());
        ctx.background().fill(screen, 0.0, Color::hex(0x121212));
        let bottom = safe.bottom.max(ctx.keyboard_height());
        let page = Rect {
            min: vec2(screen.min.x + safe.left + 16.0, screen.min.y),
            max: vec2(screen.max.x - safe.right - 16.0, screen.max.y),
        };
        region(ctx, "songs", page, |ui| {
            ScrollArea::new().insets(safe.top + 128.0, bottom + 96.0).show_rows(ui, ROW, SONGS, |ui, rows| {
                for i in rows {
                    self.row(ui, i);
                }
            });
        });
        let top = rect(page.min.x - 8.0, safe.top + 8.0, page.width() + 16.0, 108.0);
        Panel::new("top", top).padding(12.0).show(ctx, |ui| {
            ui.text_edit(&mut self.text, "Gõ tiếng Việt ở đây");
            ui.caption(&format!("{} chữ: {}", self.text.chars().count(), self.text));
            ui.caption(&format!("Khung hình {:.1} ms, chậm nhất {:.1} ms", info.interval_ms, info.peak.interval_ms));
        });
        let bar = rect(top.min.x, screen.max.y - bottom - 76.0, top.width(), 68.0);
        Panel::new("player", bar).padding(12.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Trước").clicked() {
                    self.control.previous();
                }
                if ui.prominent_button("Phát").clicked() {
                    self.control.play();
                }
                if ui.button("Dừng").clicked() {
                    self.control.pause();
                }
                if ui.button("Sau").clicked() {
                    self.control.next();
                }
            });
        });
    }
}
