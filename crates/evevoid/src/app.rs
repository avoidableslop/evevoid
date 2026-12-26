//! The application: a bar with the module rail and the command line, a body that is the home screen, the look page or a module, and a
//! footer that says what look is in force and where it came from. It draws with whatever look is chosen; changing the choice (here, or in
//! oxcyde's settings while evevoid runs) changes every pixel at once.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use egui::{Align, Context, Frame, Id, Key, Layout, Margin, Modifiers, ScrollArea, Sense, Ui, UiBuilder, vec2};
use evo_core::{AppAction, AppPage, MODULES, Module, Switch, app_action, app_page, resolve_command, search_modules};
use evo_theme::backdrop::Mode;
use evo_theme::{Look, Settings};
use evo_ui::cv::{BoxStyle, Cv, r};
use evo_ui::widgets::{self, Tone, galley};
use evo_ui::{Backdrop, Domain, Skin, look_page};
use evo_xcy::{Source, Store, Watcher};

use crate::desk::{Desk, feed::Feed};
use crate::fit;
use crate::home::Go;
use crate::industry;
use crate::intel;
use crate::route;
use crate::war;
use crate::xcyos::{self, Act, Hooks};

const PAGE_MAX: f32 = 1240.0;
const SAVE_AFTER: Duration = Duration::from_millis(600);

#[derive(Clone, Debug, PartialEq)]
pub enum View {
    Home,
    Look,
    /// which parts of xcyOS evevoid is plugged into
    Xcyos,
    Module(&'static Module, String),
}

/// the view a command opens, if the app knows it
pub fn view_of(command: &str) -> Option<View> {
    match app_page(command) {
        Some(AppPage::Look) => Some(View::Look),
        Some(AppPage::Xcyos) => Some(View::Xcyos),
        None => resolve_command(command).map(|(m, arg)| if m.code == "HOME" { View::Home } else { View::Module(m, arg) }),
    }
}

/// a thing the command line can offer
#[derive(Clone, Copy)]
enum Hit {
    Look,
    Xcyos,
    Background,
    Module(&'static Module),
}

/// how a run differs from an ordinary one: tests and screenshots keep the person's files out of it
#[derive(Default)]
pub struct Options {
    /// use these settings and touch no file; no watcher either
    pub fixed: Option<Settings>,
    pub view: Option<View>,
    /// the claim on being the one evevoid: with it the app also answers the session bus and xcywm (a run without it has no hooks)
    pub launch: Option<xcyos::Launch>,
    /// what the xcyOS page shows instead of asking the system (pictures and tests)
    pub snapshot: Option<xcyos::Snapshot>,
    /// the backdrop is wanted or not, whatever the person's file says
    pub background: Option<bool>,
    /// the scene stands at this second of its clock and nothing wakes the window (pictures and tests); `None` is the clock of the window
    pub clock: Option<f64>,
    /// where the market desk reads books from; none is ESI itself
    pub market: Option<Feed>,
}

pub struct App {
    store: Store,
    settings: Settings,
    source: Source,
    oxcyde_present: bool,
    look: Look,
    /// the look of the page in view: the base look with the domain's accent and the surfaces on a black floor
    lit: Option<(Domain, Settings, Look)>,
    fixed: bool,
    view: View,
    cmd: String,
    cmd_focus: bool,
    sel: usize,
    notice: Option<String>,
    hex: String,
    dirty: Arc<AtomicBool>,
    _watcher: Option<Watcher>,
    save_at: Option<Instant>,
    hooks: Option<Hooks>,
    snapshot: Option<xcyos::Snapshot>,
    backdrop: Backdrop,
    clock: Option<f64>,
    /// where every desk reads ESI from: one feed, shared, started when the first page that needs it is opened (tests bring their own)
    feed: Option<Feed>,
    desk: Desk,
    industry: industry::Desk,
    intel: intel::Desk,
    war: war::Desk,
    fit: fit::Desk,
    route: route::Desk,
}

impl App {
    pub fn new(ctx: &Context, opts: Options) -> App {
        let fixed = opts.fixed.is_some();
        let dirty = Arc::new(AtomicBool::new(false));
        let watcher = if fixed {
            None
        } else {
            let (flag, ctx) = (dirty.clone(), ctx.clone());
            Watcher::start(move || {
                flag.store(true, Ordering::Release);
                ctx.request_repaint();
            })
        };
        let store = if fixed { Store::default() } else { Store::load() };
        let mut app = App {
            store,
            settings: Settings::default(),
            source: Source::Own,
            oxcyde_present: false,
            look: Look::default(),
            lit: None,
            fixed,
            view: opts.view.unwrap_or(View::Home),
            cmd: String::new(),
            cmd_focus: false,
            sel: 0,
            notice: None,
            hex: String::new(),
            dirty,
            _watcher: watcher,
            save_at: None,
            hooks: if fixed { None } else { opts.launch.map(|l| Hooks::new(ctx, l)) },
            snapshot: opts.snapshot,
            backdrop: Backdrop::default(),
            clock: opts.clock,
            feed: opts.market,
            desk: Desk::new(),
            industry: industry::Desk::new(),
            intel: intel::Desk::new(),
            war: war::Desk::new(),
            fit: fit::Desk::new(),
            route: route::Desk::new(),
        };
        if let Some(b) = opts.background {
            app.store.background = b;
        }
        match opts.fixed {
            Some(s) => {
                app.settings = s;
                app.look = Look::build(&app.settings, None);
            }
            None => app.reload(),
        }
        let page = app.page_look().clone();
        evo_ui::apply(ctx, &page);
        app
    }

    /// the look in force
    pub fn look(&self) -> &Look {
        &self.look
    }

    /// which part of eve the page in view belongs to: it decides the colour of the page
    fn domain(&self) -> Domain {
        match &self.view {
            View::Module(m, _) => crate::home::domain_of(m.group),
            View::Home | View::Look | View::Xcyos => Domain::Home,
        }
    }

    /// the look the page in view is drawn in, rebuilt only when the domain or the settings changed
    fn page_look(&mut self) -> &Look {
        let dom = self.domain();
        if !self.lit.as_ref().is_some_and(|(d, s, _)| *d == dom && *s == self.settings) {
            let look = evo_ui::vivid::for_domain(&self.settings, &self.look, dom);
            self.lit = Some((dom, self.settings.clone(), look));
        }
        &self.lit.as_ref().expect("just set").2
    }

    /// the settings in force (what the Look page edits)
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// whether the backdrop is drawn and whether it moves: what the person wants, within what oxcyde's settings allow
    pub fn backdrop_mode(&self) -> Mode {
        Mode::resolve(self.store.background, &self.settings)
    }

    /// the market desk (for tests)
    pub fn desk(&self) -> &Desk {
        &self.desk
    }

    /// the industry desk (for tests)
    pub fn industry(&self) -> &industry::Desk {
        &self.industry
    }

    /// the intel desk (for tests)
    pub fn intel(&self) -> &intel::Desk {
        &self.intel
    }

    /// the war room desk (for tests)
    pub fn war(&self) -> &war::Desk {
        &self.war
    }

    /// the fittings desk (for tests)
    pub fn fit(&self) -> &fit::Desk {
        &self.fit
    }

    /// the fittings desk, to put a fit in its box (for tests)
    pub fn fit_mut(&mut self) -> &mut fit::Desk {
        &mut self.fit
    }

    /// the route desk (for tests)
    pub fn route(&self) -> &route::Desk {
        &self.route
    }

    /// the route desk, to fill its boxes and plot (for tests)
    pub fn route_mut(&mut self) -> &mut route::Desk {
        &mut self.route
    }

    /// the intel desk, to put a paste in its box (for tests)
    pub fn intel_mut(&mut self) -> &mut intel::Desk {
        &mut self.intel
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn set_view(&mut self, v: View) {
        self.view = v;
    }

    /// reads oxcyde's files and evevoid's own again
    fn reload(&mut self) {
        let (s, source) = self.store.effective();
        self.oxcyde_present = evo_xcy::store::oxcyde().is_some();
        self.settings = s;
        self.source = source;
        self.look = Look::build(&self.settings, None);
    }

    fn save_soon(&mut self, ctx: &Context) {
        if self.fixed {
            return;
        }
        self.save_at = Some(Instant::now() + SAVE_AFTER);
        ctx.request_repaint_after(SAVE_AFTER);
    }

    fn save_if_due(&mut self, ctx: &Context) {
        let Some(at) = self.save_at else { return };
        if Instant::now() < at {
            ctx.request_repaint_after(at - Instant::now());
            return;
        }
        self.save_at = None;
        if let Err(e) = self.store.save() {
            self.notice = Some(format!("the look could not be saved: {e}"));
        }
    }

    fn hits(&self) -> Vec<Hit> {
        let q = self.cmd.trim().to_uppercase();
        let Some(code) = q.split_whitespace().next() else { return Vec::new() };
        let mut v = Vec::new();
        if ["LOOK", "THEME", "STYLE", "SETTINGS", "PREFS"].iter().any(|w| w.starts_with(code)) {
            v.push(Hit::Look);
        }
        if ["XCYOS", "HOOKS", "INTEGRATION"].iter().any(|w| w.starts_with(code)) {
            v.push(Hit::Xcyos);
        }
        if ["BG", "BACKGROUND", "BACKDROP"].iter().any(|w| w.starts_with(code)) {
            v.push(Hit::Background);
        }
        v.extend(search_modules(&self.cmd).into_iter().take(8).map(Hit::Module));
        v.truncate(8);
        v
    }

    /// throws the switch of the animated backdrop; the choice is kept with the others
    fn set_background(&mut self, ctx: &Context, sw: Switch) {
        let now = sw.apply(self.store.background);
        if now != self.store.background {
            self.store.background = now;
            self.save_soon(ctx);
        }
        ctx.request_repaint();
    }

    /// runs what was typed; false when it means nothing
    fn run(&mut self, ctx: &Context, raw: &str) -> bool {
        if let Some(AppAction::Background(sw)) = app_action(raw) {
            self.set_background(ctx, sw);
            return true;
        }
        match app_page(raw) {
            Some(AppPage::Look) => {
                self.view = View::Look;
                return true;
            }
            Some(AppPage::Xcyos) => {
                self.view = View::Xcyos;
                return true;
            }
            None => {}
        }
        match resolve_command(raw) {
            Some((m, _)) if m.code == "HOME" => {
                self.view = View::Home;
                true
            }
            Some((m, arg)) => {
                self.view = View::Module(m, arg);
                true
            }
            None => false,
        }
    }

    fn go_hit(&mut self, ctx: &Context, h: Hit) {
        self.view = match h {
            Hit::Look => View::Look,
            Hit::Xcyos => View::Xcyos,
            Hit::Background => {
                self.set_background(ctx, Switch::Toggle);
                return;
            }
            Hit::Module(m) if m.code == "HOME" => View::Home,
            Hit::Module(m) => View::Module(m, String::new()),
        };
    }

    /// one frame
    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if let Some(acts) = self.hooks.as_mut().map(Hooks::poll) {
            self.apply(&ctx, acts);
        }
        if !self.fixed && self.dirty.swap(false, Ordering::AcqRel) {
            self.reload();
        }
        let page = self.page_look().clone();
        evo_ui::apply(&ctx, &page);
        self.save_if_due(&ctx);
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.cmd_focus = true;
        }
        // first, so everything else of the frame is drawn over it; a fixed clock is a picture, which nothing wakes
        let mode = self.backdrop_mode();
        let secs = self.clock.unwrap_or_else(|| ctx.input(|i| i.time));
        self.backdrop.paint(&ctx, &page, mode, secs, self.clock.is_none(), self.view != View::Home);
        self.bar(ui, &page);
        self.footer(ui);
        let t = page.theme;
        // the backdrop paints the floor itself; without it the body does
        let floor = if mode == Mode::Off { Frame::NONE.fill(evo_ui::cv::col(t.bg)) } else { Frame::NONE };
        egui::CentralPanel::default().frame(floor).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let side = ((ui.available_width() - PAGE_MAX) / 2.0).max(16.0);
                Frame::new().inner_margin(Margin { left: side as i8, right: side as i8, top: 16, bottom: 24 }).show(ui, |ui| self.body(ui));
            });
        });
        self.suggestions(&ctx);
    }

    fn body(&mut self, ui: &mut Ui) {
        let mut go = None;
        match self.view.clone() {
            View::Home => crate::home::show(ui, &mut go),
            View::Module(m, arg) if m.code == "MKT" => {
                // a picture or a test has a fixed clock and nothing to wake; a window asks to be woken for the next thing to read
                let feed = self.feed.get_or_insert_with(|| Feed::live(ui.ctx().clone())).clone();
                if let Some(next) = self.desk.show(ui, &feed, &arg, self.clock.is_none()) {
                    self.view = View::Module(m, next);
                }
            }
            View::Module(m, arg) if m.code == "IND" => {
                let feed = self.feed.get_or_insert_with(|| Feed::live(ui.ctx().clone())).clone();
                if let Some(next) = self.industry.show(ui, &feed, &arg, self.clock.is_none()) {
                    self.view = View::Module(m, next);
                }
            }
            View::Module(m, arg) if m.code == "INTEL" => {
                let feed = self.feed.get_or_insert_with(|| Feed::live(ui.ctx().clone())).clone();
                self.intel.show(ui, &feed, &arg);
            }
            View::Module(m, arg) if m.code == "FIT" => self.fit.show(ui, &arg),
            View::Module(m, arg) if m.code == "ROUTE" => self.route.show(ui, &arg),
            View::Module(m, _) if m.code == "FW" || m.code == "INC" => {
                let feed = self.feed.get_or_insert_with(|| Feed::live(ui.ctx().clone())).clone();
                let animate = self.clock.is_none();
                if m.code == "FW" {
                    self.war.show_fw(ui, &feed, animate);
                } else {
                    self.war.show_inc(ui, &feed, animate);
                }
            }
            View::Module(m, arg) => crate::home::module_page(ui, m, &arg),
            View::Look => self.look_page(ui),
            View::Xcyos => self.xcyos_page(ui),
        }
        let ctx = ui.ctx().clone();
        match go {
            Some(Go::Module(m)) => self.go_hit(&ctx, Hit::Module(m)),
            Some(Go::Run(c)) => {
                if !self.run(&ctx, c) {
                    self.notice = Some(format!("no command called {c:?}"));
                }
            }
            Some(Go::Palette) => self.cmd_focus = true,
            None => {}
        }
    }

    fn xcyos_page(&mut self, ui: &mut Ui) {
        let snap = self.snapshot.clone().or_else(|| self.hooks.as_ref().map(Hooks::snapshot)).unwrap_or_else(xcyos::Snapshot::offline);
        if let Some(a) = xcyos::page(ui, &snap) {
            let acts = self.hooks.as_mut().map(|h| h.act(a)).unwrap_or_default();
            self.apply(ui.ctx(), acts);
        }
    }

    /// what the hooks asked the window to do
    fn apply(&mut self, ctx: &Context, acts: Vec<Act>) {
        for a in acts {
            match a {
                Act::Open(c) => {
                    if !self.run(ctx, &c) {
                        self.notice = Some(format!("no command called {c:?}"));
                    }
                }
                Act::Focus => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    // a Wayland client cannot raise itself: xcywm can, and moves the camera to the window
                    let _ = std::thread::Builder::new().name("xcywm-focus".into()).spawn(|| {
                        let _ = evo_hooks::xcywm::focus_own();
                    });
                }
                Act::Url(u) => {
                    if let Err(e) = evo_hooks::link::open_in_browser(&u) {
                        self.notice = Some(e);
                    }
                }
                Act::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
    }

    fn look_page(&mut self, ui: &mut Ui) {
        let mut s = self.settings.clone();
        let mut follow = self.store.follow;
        let present = self.oxcyde_present && !self.fixed;
        let mut background = self.store.background;
        let secs = self.clock.unwrap_or_else(|| ui.ctx().input(|i| i.time));
        let bg = look_page::Background { on: &mut background, secs, frozen: self.clock.is_some() };
        let out = look_page::show(ui, &mut s, present.then_some(&mut follow), bg, &mut self.hex);
        if out.background_toggled {
            // evevoid's own, like following: it leaves what oxcyde's files say alone
            self.store.background = background;
            self.save_soon(ui.ctx());
        }
        if out.follow_toggled {
            if follow {
                self.store.follow = true;
            } else {
                // going its own way starts from what was being followed
                self.store.own = self.settings.clone();
                self.store.follow = false;
            }
            self.save_soon(ui.ctx());
            self.reload();
        } else if out.edited {
            self.store.own = s.clone();
            self.store.follow = false;
            self.settings = s;
            self.source = Source::Own;
            self.look = Look::build(&self.settings, None);
            self.save_soon(ui.ctx());
        }
    }

    fn bar(&mut self, ui: &mut Ui, page: &Look) {
        let t = page.theme;
        let ppp = ui.ctx().pixels_per_point();
        egui::Panel::top("bar").frame(Frame::NONE).exact_size(46.0).show(ui, |ui| {
            let rect = ui.max_rect();
            let mut cv = Cv::new(page, ppp);
            cv.fill(rect, evo_ui::backdrop::plate(ui.ctx(), t.panel, evo_ui::backdrop::BAR));
            cv.fill(r(rect.min.x, rect.max.y - 1.0, rect.width(), 1.0), t.border);
            ui.painter().add(cv.finish());
            let inner = rect.shrink2(vec2(14.0, 6.0));
            ui.scope_builder(UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                self.brand(ui);
                // the names beside the codes when the bar is wide enough, the codes alone when it is not, nothing when not even those fit
                let names = if ui.available_width() > self.rail_width(ui, true) {
                    Some(true)
                } else if ui.available_width() > self.rail_width(ui, false) {
                    Some(false)
                } else {
                    None
                };
                if let Some(names) = names {
                    ui.add_space(14.0);
                    for m in MODULES.iter().filter(|m| m.nav) {
                        let on = match &self.view {
                            View::Home => m.code == "HOME",
                            View::Module(cur, _) => cur.code == m.code,
                            View::Look | View::Xcyos => false,
                        };
                        let tone = evo_ui::vivid::colour(&t, crate::home::domain_of(m.group));
                        if widgets::nav_tab(ui, m.code, names.then_some(m.name), tone, on).clicked() {
                            self.go_hit(ui.ctx(), Hit::Module(m));
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if widgets::button(ui, "LOOK", Tone::Ghost, self.view == View::Look, true).clicked() {
                        self.view = View::Look;
                    }
                    if widgets::button(ui, "XCYOS", Tone::Ghost, self.view == View::Xcyos, true).clicked() {
                        self.view = View::Xcyos;
                    }
                    self.clock_text(ui);
                    self.command_line(ui);
                });
            });
        });
    }

    /// the time in UTC, as eve.xcy.cx's bar shows it; a picture has a fixed one. A window asks to be woken for the next second only while it
    /// is in focus, so an idle one in the background costs nothing.
    fn clock_text(&self, ui: &mut Ui) {
        let sk = Skin::get(ui.ctx());
        let t = sk.look.theme;
        let secs = match self.clock {
            Some(_) => 12 * 3600,
            None => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) % 86_400,
        };
        let text = format!("{:02}:{:02}:{:02} UTC", secs / 3600, secs / 60 % 60, secs % 60);
        let g = widgets::spaced(ui, &text, &sk.faces.micro, t.text_faint, 1.2);
        let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 28.0), Sense::hover());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        widgets::text_center(&mut cv, g, rect);
        ui.painter().add(cv.finish());
        if self.clock.is_none() && ui.ctx().input(|i| i.focused) {
            ui.ctx().request_repaint_after(Duration::from_millis(1000));
        }
    }

    /// the width the bar needs, after the brand, before the module rail fits beside the command line, the clock and the two buttons: it is
    /// as wide as the type of the style in force makes the tabs
    fn rail_width(&self, ui: &Ui, names: bool) -> f32 {
        let rail: f32 = MODULES.iter().filter(|m| m.nav).map(|m| widgets::nav_tab_width(ui, m.code, names.then_some(m.name)) + 2.0).sum();
        // what is left of the bar is the command line (320), the clock, LOOK and XCYOS, and the gap between them and the rail
        rail + 320.0 + 110.0 + 126.0 + 24.0
    }

    fn brand(&self, ui: &mut Ui) {
        let sk = Skin::get(ui.ctx());
        let t = sk.look.theme;
        let eve = widgets::spaced(ui, "eve", &sk.faces.body, t.text_hi, 2.0);
        let rest = widgets::spaced(ui, "evevoid", &sk.faces.micro, t.text_faint, 1.4);
        let (rect, resp) = ui.allocate_exact_size(vec2(eve.size().x + rest.size().x + 52.0, 30.0), Sense::click());
        let mut cv = Cv::new(&sk.look, ui.ctx().pixels_per_point());
        cv.fill(r(rect.min.x, rect.center().y - 4.0, 8.0, 8.0), t.red);
        let mut x = rect.min.x + 20.0;
        x += widgets::text_mid(&mut cv, eve, x, rect) + 10.0;
        cv.fill(r(x, rect.center().y - 8.0, 1.0, 16.0), t.border.lerp(t.text_faint, 0.4));
        widgets::text_mid(&mut cv, rest, x + 10.0, rect);
        ui.painter().add(cv.finish());
        if resp.clicked() {
            ui.ctx().request_repaint();
        }
    }

    fn command_line(&mut self, ui: &mut Ui) {
        let id = Id::unique("command-line");
        let hint = "command  (Ctrl+K)  e.g. MKT TRITANIUM";
        let mut cmd = std::mem::take(&mut self.cmd);
        let focused = ui.memory(|m| m.has_focus(id));
        if focused {
            let n = self.hits().len();
            // the keys the list owns are taken before the text field can use them
            let (down, up, esc) = ui.input_mut(|i| {
                (
                    i.consume_key(Modifiers::NONE, Key::ArrowDown) || i.consume_key(Modifiers::NONE, Key::Tab),
                    i.consume_key(Modifiers::NONE, Key::ArrowUp),
                    i.consume_key(Modifiers::NONE, Key::Escape),
                )
            });
            if n > 0 {
                if down {
                    self.sel = (self.sel + 1) % n;
                }
                if up {
                    self.sel = (self.sel + n - 1) % n;
                }
            }
            if esc {
                cmd.clear();
                ui.memory_mut(|m| m.surrender_focus(id));
            }
        }
        let resp = widgets::field(ui, id, &mut cmd, hint, 320.0);
        if self.cmd_focus {
            ui.memory_mut(|m| m.request_focus(id));
            self.cmd_focus = false;
        }
        if resp.changed() {
            self.sel = 0;
            self.notice = None;
        }
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        self.cmd = cmd;
        if enter && !self.cmd.trim().is_empty() {
            let hits = self.hits();
            let typed = self.cmd.clone();
            // the row picked with the arrows wins; otherwise what was typed is taken as a command
            let picked = hits.get(self.sel).copied().filter(|_| self.sel > 0);
            let ctx = ui.ctx().clone();
            let ok = match picked {
                Some(h) => {
                    self.go_hit(&ctx, h);
                    true
                }
                None => self.run(&ctx, &typed) || hits.first().map(|h| self.go_hit(&ctx, *h)).is_some(),
            };
            if ok {
                self.cmd.clear();
                self.notice = None;
            } else {
                self.notice = Some(format!("no command called {:?}", typed.trim()));
            }
        }
    }

    /// the list under the command line
    fn suggestions(&mut self, ctx: &Context) {
        let id = Id::unique("command-line");
        if !ctx.memory(|m| m.has_focus(id)) || self.cmd.trim().is_empty() {
            return;
        }
        let hits = self.hits();
        if hits.is_empty() {
            return;
        }
        let sk = Skin::get(ctx);
        let t = sk.look.theme;
        let width = 420.0;
        let screen = ctx.content_rect();
        let pos = egui::pos2((screen.max.x - width - 14.0).max(8.0), 50.0);
        let mut clicked = None;
        egui::Area::new(Id::unique("suggestions")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
            let h = hits.len() as f32 * 30.0 + 12.0;
            let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
            let mut cv = Cv::new(&sk.look, ctx.pixels_per_point());
            cv.pxbox(rect, &BoxStyle::new(t.panel, t.red).shadow(6.0));
            ui.painter().add(cv.finish());
            for (i, hit) in hits.iter().enumerate() {
                let row = r(rect.min.x + 6.0, rect.min.y + 6.0 + i as f32 * 30.0, width - 12.0, 30.0);
                let resp = ui.interact(row, Id::unique(("suggestion", i)), Sense::click());
                let on = i == self.sel || resp.hovered();
                let mut cv = Cv::new(&sk.look, ctx.pixels_per_point());
                if on {
                    cv.fill(row, t.selection);
                    cv.fill(r(row.min.x, row.min.y, 2.0, row.height()), t.red);
                }
                let (code, name) = match hit {
                    Hit::Look => ("LOOK", "Look: style, theme, dark or light".to_string()),
                    Hit::Xcyos => ("XCYOS", "xcyOS integration: launcher, bar, tray, notifications".to_string()),
                    Hit::Background => ("BG", format!("Background: {}  ·  Enter flips it", self.backdrop_mode().word())),
                    Hit::Module(m) => (m.code, format!("{}  ·  {}", m.name, m.desc)),
                };
                let g = galley(ui, code, &sk.faces.body, t.accent_text());
                widgets::text_mid(&mut cv, g, row.min.x + 12.0, row);
                let cut = if name.chars().count() > 46 { format!("{}…", name.chars().take(45).collect::<String>()) } else { name };
                let g = galley(ui, &cut, &sk.faces.small, t.text_dim);
                widgets::text_mid(&mut cv, g, row.min.x + 84.0, row);
                ui.painter().add(cv.finish());
                if resp.clicked() {
                    clicked = Some(*hit);
                }
            }
        });
        if let Some(h) = clicked {
            self.go_hit(ctx, h);
            self.cmd.clear();
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
    }

    fn footer(&mut self, ui: &mut Ui) {
        let sk = Skin::get(ui.ctx());
        let t = sk.look.theme;
        let ppp = ui.ctx().pixels_per_point();
        egui::Panel::bottom("foot").frame(Frame::NONE).exact_size(26.0).show(ui, |ui| {
            let rect = ui.max_rect();
            let mut cv = Cv::new(&sk.look, ppp);
            cv.fill(rect, evo_ui::backdrop::plate(ui.ctx(), t.panel, evo_ui::backdrop::BAR));
            cv.fill(r(rect.min.x, rect.min.y, rect.width(), 1.0), t.border);
            let side = if self.look.light { "light" } else { "dark" };
            let theme = if self.look.palette.is_empty() { "own accent".to_string() } else { self.look.palette.clone() };
            let src = match self.source {
                Source::Oxcyde => "following oxcyde",
                Source::Own => "own look",
            };
            let left = format!(
                "evevoid {}  ·  {}  ·  {}  ·  {}  ·  {}  ·  background {}",
                env!("CARGO_PKG_VERSION"),
                self.look.style.kind.id(),
                theme,
                side,
                src,
                self.backdrop_mode().word()
            );
            // a lit square for "up", then the state in small spaced capitals like the web app's footer
            cv.fill(r(rect.min.x + 14.0, rect.center().y - 3.0, 6.0, 6.0), t.ok);
            let g = widgets::spaced(ui, &left, &sk.faces.micro, t.text_faint, 1.2);
            widgets::text_mid(&mut cv, g, rect.min.x + 28.0, rect);
            let right = self.notice.clone().unwrap_or_else(|| "Ctrl+K  command".to_string());
            let g = widgets::spaced(ui, &right, &sk.faces.micro, if self.notice.is_some() { t.err } else { t.text_faint }, 1.2);
            widgets::text_right(&mut cv, g, r(rect.min.x, rect.min.y, rect.width() - 14.0, rect.height()));
            ui.painter().add(cv.finish());
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
