//! Signing in on a phone.
use super::{colors::{colors, Colors}, kit::*};
use crate::*;

/// Lines in the middle of the page.
fn say(ui: &mut Ui, s: &str, size: f32, weight: Weight, color: Color) {
    let style = TextStyle::new(size).weight(weight).wrap(ui.available_width() - 2. * 24.).align(TextAlign::Center);
    let l = ui.layout_text(s, &style);
    let a = row(ui, l.size.y);
    ui.painter().text(vec2(a.left() + 24., a.top()), &l, color);
    speak(ui, a, s)
}

fn wide_button(ui: &mut Ui, key: &str, label: &str, primary: bool) -> bool {
    ui.space(8.);
    let a = row(ui, 52.);
    let w = (a.width() - 48.).min(400.);
    button(ui, key, sub(a, (a.width() - w) / 2., 0., w, 52.), label, None, primary)
}

impl Mystify {
    /// Leaves what is open on the way to sign in. Returns whether there was anything.
    fn phone_welcome_back(&mut self) -> bool {
        self.proxy.take().is_some()
    }

    /// What is different on phones before anything is drawn.
    pub(crate) fn phone_start(&mut self, ctx: &mut Context) {
        if self.skin().is_none() {
            // There is one interface here, so nobody is asked which one.
            let skin = Skin::default();
            self.stored_skin = Some(skin);
            match self.desk.as_mut() {
                Some(d) => d.set_skin(ctx, skin),
                None => skin::store(skin),
            }
        }
        if self.desk.is_none() && (super::take_back() || ctx.input.take_back()) && !self.phone_welcome_back() {
            super::leave()
        }
    }

    pub(crate) fn phone_welcome(&mut self, ctx: &mut Context) {
        let c = colors();
        c.apply(ctx);
        let (screen, safe, keyboard) = (ctx.screen, ctx.safe_area(), ctx.keyboard_height());
        ctx.background().gradient(screen, 0., c.background_top, c.background, vec2(0., 1.));
        let a = Rect { min: vec2(safe.left, safe.top), max: vec2(screen.right() - safe.right, screen.bottom() - keyboard.max(safe.bottom)) };
        let image = ui_kit::logo(ctx);
        over(ctx, "welcome", Order::Content, a, |ui| {
            ScrollArea::new().id("page").height(a.height()).show(ui, |ui| {
                ui.spacing = 0.;
                // In the middle when there is room, or else from the top.
                ui.space(((a.height() - 440.) * 0.4).max(16.));
                if self.proxy.is_none() {
                    let b = row(ui, 88.);
                    ui.painter().image(Rect::from_center_size(b.center(), Vec2::splat(88.)), 20., image, rect(0., 0., 1., 1.), Color::WHITE);
                    ui.space(20.)
                }
                self.phone_welcome_page(ui, c);
                ui.space(24.)
            })
        })
    }

    fn phone_welcome_page(&mut self, ui: &mut Ui, c: Colors) {
        if let Some(form) = &mut self.proxy {
            say(ui, tr("Proxy settings"), 24., Weight::Bold, c.text);
            ui.space(24.);
            let b = row(ui, 40.);
            form.mode(ui, sub(b, 24., 0., b.width() - 48., 40.));
            ui.space(12.);
            let b = row(ui, 122.);
            ui.in_rect("proxy", sub(b, 24., 0., b.width() - 48., 122.), |ui| form.fields(ui));
            ui.space(8.);
            let applied = form.ready() && wide_button(ui, "apply", tr("Apply and reconnect"), true) && form.apply(ui.ctx);
            if wide_button(ui, "cancel", tr("Cancel"), false) || applied {
                self.proxy = None
            }
            if applied && !(signed_out().exists() && matches!(self.auth, Auth::Start(_))) {
                // A saved login may only have needed a way to Spotify.
                self.connect(self.auth_device && login::load_stored_session().is_none())
            }
            return;
        }
        match &self.auth {
            Auth::Waiting { code, url, base, end } => {
                say(ui, tr("Connect Spotify"), 24., Weight::Bold, c.text);
                ui.space(8.);
                say(ui, tr("Enter this code on the Spotify pairing page."), 15., Weight::Regular, c.muted);
                ui.space(20.);
                let b = row(ui, 72.);
                let w = (b.width() - 48.).min(320.);
                let b = sub(b, (b.width() - w) / 2., 0., w, 72.);
                ui.painter().fill(b, 16., c.raised);
                center(ui, b, code, 36., Weight::Bold, c.accent);
                ui.space(12.);
                say(ui, base, 15., Weight::Medium, c.text);
                let secs = end.saturating_duration_since(Instant::now()).as_secs();
                let left = format!("{}:{:02}", secs / 60, secs % 60);
                say(ui, &tf("Waiting for approval  ·  {time}", &[("time", &left)]), 14., Weight::Regular, c.muted);
                ui.space(12.);
                if wide_button(ui, "browser", tr("Open in browser"), true) && url.starts_with("https://") {
                    ui.ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(url.clone()))
                }
                ui.ctx.request_repaint_after(Duration::from_millis(250));
                if wide_button(ui, "cancel", tr("Cancel"), false) {
                    if let Some(task) = self.task.take() {
                        task.abort()
                    }
                    self.rx = mpsc::channel().1;
                    self.auth = if self.locked { Auth::Locked } else { Auth::Start(tr("Sign in when you’re ready.")) }
                }
                return;
            }
            Auth::Locked => {
                say(ui, tr("Couldn’t open your saved login."), 22., Weight::Bold, c.text);
                ui.space(8.);
                say(ui, tr("Try again and allow access, or sign in again."), 15., Weight::Regular, c.muted);
                ui.space(16.);
                if wide_button(ui, "again", tr("Try again"), true) {
                    self.locked = false;
                    self.connect(false)
                } else if wide_button(ui, "sign-in", tr("Sign in again"), false) {
                    self.connect(true)
                }
            }
            Auth::Start(msg) => {
                say(ui, tr("Welcome to Mystify"), 26., Weight::Bold, c.text);
                ui.space(8.);
                say(ui, msg, 15., Weight::Medium, c.text);
                ui.space(8.);
                say(ui, tr("Use a one-time code to link this device to Spotify."), 15., Weight::Regular, c.muted);
                ui.space(16.);
                let retry = !signed_out().exists();
                if wide_button(ui, "sign-in", tr("Sign in with Spotify"), true) {
                    self.connect(true)
                } else if retry && wide_button(ui, "retry", tr("Retry"), false) {
                    self.connect(self.auth_device || login::load_stored_session().is_none())
                }
            }
            _ => {
                say(ui, tr("Connecting to Spotify…"), 18., Weight::Semibold, c.text);
                ui.space(20.);
                let b = row(ui, 40.);
                spinner(ui, b.center(), 0.9);
                ui.ctx.request_repaint_after(Duration::from_millis(25))
            }
        }
        if wide_button(ui, "proxy-settings", tr("Proxy settings"), false) {
            self.proxy = Some(proxy::Form::default())
        }
    }
}
