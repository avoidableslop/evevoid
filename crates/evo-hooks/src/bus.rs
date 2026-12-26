//! The session bus: what an app tells the shell without a window. Four standard interfaces, all of which `xcysh` already serves or watches
//! (`xcywm/shell/shell/src/dbus.rs` in oxcyde), so evevoid needs no private protocol:
//!
//! | interface | direction | what evevoid does |
//! |---|---|---|
//! | `org.freedesktop.Notifications` | calls the shell | [`Note`]: a card with urgency, actions, a progress bar; `ActionInvoked` and `NotificationClosed` come back |
//! | `org.kde.StatusNotifierWatcher` + `org.kde.StatusNotifierItem` | serves, registers | a tray item with a pixel mark, a tooltip and a menu |
//! | `com.canonical.dbusmenu` | serves | that item's menu: show, the desks, the live site, quit |
//! | `com.canonical.Unity.LauncherEntry` | emits | a count and a progress bar on the dock icon |
//!
//! One worker thread owns the connection. The app sends [`Req`]s and polls [`Event`]s each frame; nothing here ever blocks the window, and
//! when no bus is there (no session, no shell) every request answers with the reason instead of failing silently. All of it is blocking
//! zbus 5, the same client crate the shell is written with.
//!
//! The tests run against a private `dbus-daemon` with stand-ins for the shell's servers written to the shell's own signatures. That proves
//! the wire forms agree with what the shell's source says; it is not a test against a running `xcysh`.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use zbus::blocking::{Connection, MessageIterator, connection::Builder};
use zbus::zvariant::{OwnedValue, Type, Value};
use zbus::{MatchRule, interface, message::Type as MessageType};

use crate::{APP_ID, DESKTOP_FILE, NATIVE_PAGE};

const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU_PATH: &str = "/MenuBar";
const UNITY: &str = "com.canonical.Unity.LauncherEntry";
const UNITY_PATH: &str = "/com/canonical/unity/launcherentry/1";
/// the shell cuts at these; sending more only wastes the bus
pub const MAX_SUMMARY: usize = 512;
pub const MAX_BODY: usize = 8192;
pub const MAX_ACTIONS: usize = 8;
const CALL_TIMEOUT: Duration = Duration::from_secs(3);

/// the app's wake-up: called from the worker when there is an [`Event`] to poll
pub type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urgency {
    Low = 0,
    Normal = 1,
    Critical = 2,
}

/// one notification card
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub summary: String,
    pub body: String,
    pub urgency: Urgency,
    /// (key, label); a key `default` is the card itself, the shell hides it as a button and invokes it on a click
    pub actions: Vec<(String, String)>,
    /// 0..=100: a bar on the card, and a repeat with the same `replaces` moves it in place
    pub progress: Option<u8>,
    /// the id of an earlier card of ours to replace; 0 makes a new one
    pub replaces: u32,
    /// milliseconds; -1 the server's default, 0 never
    pub expire_ms: i32,
    /// an icon name or file path; empty uses the desktop entry's icon
    pub icon: String,
}

impl Note {
    pub fn new(summary: impl Into<String>, body: impl Into<String>) -> Note {
        Note {
            summary: summary.into(),
            body: body.into(),
            urgency: Urgency::Normal,
            actions: vec![],
            progress: None,
            replaces: 0,
            expire_ms: -1,
            icon: APP_ID.into(),
        }
    }
    /// what the shell would keep of this card; sent as-is, so nothing is cut behind the app's back
    pub fn clamped(mut self) -> Note {
        cut(&mut self.summary, MAX_SUMMARY);
        cut(&mut self.body, MAX_BODY);
        self.actions.truncate(MAX_ACTIONS);
        for (k, l) in &mut self.actions {
            cut(k, 256);
            cut(l, 128);
        }
        self.progress = self.progress.map(|p| p.min(100));
        self
    }
}

fn cut(s: &mut String, max_chars: usize) {
    if let Some((i, _)) = s.char_indices().nth(max_chars) {
        s.truncate(i);
    }
}

/// a count and a progress bar on the dock icon (`Unity.LauncherEntry`, which the shell's dock badges read)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Badge {
    pub count: Option<i64>,
    pub progress: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerInfo {
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub spec: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tray {
    /// registered with the watcher under this service name
    Registered(String),
    /// no `org.kde.StatusNotifierWatcher` on the bus (not in an oxcyde session, or the shell's tray is off)
    NoWatcher,
    Failed(String),
}

/// what a probe found
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    /// our unique name on the bus, or why there is no bus
    pub bus: Result<String, String>,
    /// who answers `org.freedesktop.Notifications`
    pub server: Result<ServerInfo, String>,
    pub tray: Tray,
    pub badge: Option<Badge>,
}

/// what the app asks of the worker
pub enum Req {
    Probe,
    Notify(Note),
    Close(u32),
    Badge(Option<Badge>),
    /// the tray tooltip's second line (the countdown, say)
    Tooltip(String),
    /// the tray icon asks for attention (the shell shows it prominently) or stops
    Attention(bool),
    /// try the watcher again
    Register,
    /// end the worker (sent when the [`Bus`] is dropped)
    Stop,
}

/// what the worker and the objects it serves tell the app
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// a tray or menu click: run this command line command
    Open(String),
    Show,
    /// open this address in the person's browser
    Url(String),
    Quit,
    Status(Box<Status>),
    Notified(Result<u32, String>),
    /// the person clicked a card or one of its buttons
    Action {
        id: u32,
        key: String,
    },
    Closed {
        id: u32,
        reason: u32,
    },
    Tray(Tray),
}

pub struct Bus {
    req: Sender<Req>,
    pub events: Receiver<Event>,
}

impl Bus {
    /// start the worker; `address` is a private bus (tests), none means the session bus
    pub fn start(address: Option<String>, wake: Wake) -> Bus {
        let (req, req_rx) = channel();
        let (ev_tx, events) = channel();
        let tx = ev_tx.clone();
        let again = req.clone();
        let spawned = std::thread::Builder::new().name("session-bus".into()).spawn(move || run(address.as_deref(), &wake, &req_rx, &again, &ev_tx));
        if spawned.is_err() {
            let _ = tx.send(Event::Notified(Err("no thread for the bus".into())));
        }
        Bus { req, events }
    }
    pub fn send(&self, r: Req) {
        let _ = self.req.send(r);
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.req.send(Req::Stop);
    }
}

type Shared = Arc<Mutex<TrayState>>;

struct TrayState {
    status: &'static str,
    tooltip: String,
}

/// everything the worker owns
struct Worker {
    conn: Connection,
    shared: Shared,
    wake: Wake,
    events: Sender<Event>,
    ours: Arc<Mutex<Vec<u32>>>,
    tray: Tray,
    badge: Option<Badge>,
    item: String,
    again: Sender<Req>,
}

fn run(address: Option<&str>, wake: &Wake, reqs: &Receiver<Req>, again: &Sender<Req>, events: &Sender<Event>) {
    let shared: Shared = Arc::new(Mutex::new(TrayState { status: "Active", tooltip: String::new() }));
    let item = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
    let built = connect(address, &item, &shared, events, wake);
    let mut w = match built {
        Ok(conn) => Worker {
            conn,
            shared,
            wake: wake.clone(),
            events: events.clone(),
            ours: Arc::default(),
            tray: Tray::NoWatcher,
            badge: None,
            item,
            again: again.clone(),
        },
        Err(e) => {
            // no bus: still answer, so the app can say why
            let why = format!("no session bus: {e}");
            let wake = wake.clone();
            for r in reqs {
                let ev = match r {
                    Req::Stop => return,
                    Req::Probe => {
                        Some(Event::Status(Box::new(Status { bus: Err(why.clone()), server: Err(why.clone()), tray: Tray::Failed(why.clone()), badge: None })))
                    }
                    Req::Notify(_) => Some(Event::Notified(Err(why.clone()))),
                    Req::Register => Some(Event::Tray(Tray::Failed(why.clone()))),
                    _ => None,
                };
                if let Some(ev) = ev {
                    let _ = events.send(ev);
                    wake();
                }
            }
            return;
        }
    };
    w.listen();
    w.register();
    for r in reqs {
        if matches!(r, Req::Stop) {
            break;
        }
        w.handle(r);
    }
}

fn connect(address: Option<&str>, item: &str, shared: &Shared, events: &Sender<Event>, wake: &Wake) -> zbus::Result<Connection> {
    let b = match address {
        Some(a) => Builder::address(a)?,
        None => Builder::session()?,
    };
    b.method_timeout(CALL_TIMEOUT)
        .name(item.to_string())?
        .serve_at(ITEM_PATH, Item { shared: shared.clone(), events: events.clone(), wake: wake.clone() })?
        .serve_at(MENU_PATH, Menu { events: events.clone(), wake: wake.clone() })?
        .build()
}

impl Worker {
    fn tell(&self, e: Event) {
        let _ = self.events.send(e);
        (self.wake)();
    }

    fn handle(&mut self, r: Req) {
        match r {
            Req::Probe => {
                let s = self.status();
                self.tell(Event::Status(Box::new(s)));
            }
            Req::Notify(n) => {
                let r = self.notify(&n.clamped());
                if let Ok(id) = &r
                    && let Ok(mut v) = self.ours.lock()
                {
                    v.retain(|i| i != id);
                    v.push(*id);
                    if v.len() > 200 {
                        v.drain(..50);
                    }
                }
                self.tell(Event::Notified(r));
            }
            Req::Close(id) => {
                let _ = self.conn.call_method(Some(NOTIFICATIONS), NOTIFICATIONS_PATH, Some(NOTIFICATIONS), "CloseNotification", &(id,));
            }
            Req::Badge(b) => {
                self.badge = b;
                let _ = self.conn.emit_signal(None::<&str>, UNITY_PATH, UNITY, "Update", &(format!("application://{DESKTOP_FILE}"), badge_props(b)));
            }
            Req::Tooltip(t) => {
                if let Ok(mut s) = self.shared.lock() {
                    s.tooltip = t;
                }
                let _ = self.conn.emit_signal(None::<&str>, ITEM_PATH, "org.kde.StatusNotifierItem", "NewToolTip", &());
            }
            Req::Attention(on) => {
                if let Ok(mut s) = self.shared.lock() {
                    s.status = if on { "NeedsAttention" } else { "Active" };
                }
                let st = if on { "NeedsAttention" } else { "Active" };
                let _ = self.conn.emit_signal(None::<&str>, ITEM_PATH, "org.kde.StatusNotifierItem", "NewStatus", &(st,));
            }
            Req::Register => {
                self.register();
            }
            Req::Stop => {}
        }
    }

    fn status(&self) -> Status {
        Status {
            bus: Ok(self.conn.unique_name().map(ToString::to_string).unwrap_or_default()),
            server: self.server_info(),
            tray: self.tray.clone(),
            badge: self.badge,
        }
    }

    fn server_info(&self) -> Result<ServerInfo, String> {
        let m = self.conn.call_method(Some(NOTIFICATIONS), NOTIFICATIONS_PATH, Some(NOTIFICATIONS), "GetServerInformation", &()).map_err(|e| e.to_string())?;
        let (name, vendor, version, spec): (String, String, String, String) = m.body().deserialize().map_err(|e| e.to_string())?;
        Ok(ServerInfo { name, vendor, version, spec })
    }

    fn notify(&self, n: &Note) -> Result<u32, String> {
        let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
        hints.insert("urgency", Value::U8(n.urgency as u8));
        hints.insert("desktop-entry", Value::from(APP_ID));
        if let Some(p) = n.progress {
            hints.insert("value", Value::I32(i32::from(p)));
        }
        let actions: Vec<&str> = n.actions.iter().flat_map(|(k, l)| [k.as_str(), l.as_str()]).collect();
        let m = self
            .conn
            .call_method(
                Some(NOTIFICATIONS),
                NOTIFICATIONS_PATH,
                Some(NOTIFICATIONS),
                "Notify",
                &("evevoid", n.replaces, n.icon.as_str(), n.summary.as_str(), n.body.as_str(), actions, hints, n.expire_ms),
            )
            .map_err(|e| e.to_string())?;
        m.body().deserialize::<u32>().map_err(|e| e.to_string())
    }

    /// `RegisterStatusNotifierItem` with our well-known name; the shell then reads the item's properties and its menu
    fn register(&mut self) {
        let t = match self.conn.call_method(Some(WATCHER), WATCHER_PATH, Some(WATCHER), "RegisterStatusNotifierItem", &(self.item.as_str(),)) {
            Ok(_) => Tray::Registered(self.item.clone()),
            Err(zbus::Error::MethodError(name, _, _)) if name.as_str().ends_with("ServiceUnknown") || name.as_str().ends_with("NameHasNoOwner") => {
                Tray::NoWatcher
            }
            Err(e) => {
                let t = e.to_string();
                if t.contains("ServiceUnknown") || t.contains("NameHasNoOwner") { Tray::NoWatcher } else { Tray::Failed(t) }
            }
        };
        if t != self.tray {
            self.tray = t.clone();
            self.tell(Event::Tray(t));
        }
    }

    /// two listeners, each blocked until the bus has something: card answers, and a watcher that appears after us (the shell started late)
    fn listen(&self) {
        let conn = self.conn.clone();
        let (ours, tx, wake) = (self.ours.clone(), self.events.clone(), self.wake.clone());
        let _ = std::thread::Builder::new().name("card-answers".into()).spawn(move || {
            for m in MessageIterator::from(&conn).flatten() {
                let h = m.header();
                if h.message_type() != MessageType::Signal || h.interface().map(|i| i.as_str()) != Some(NOTIFICATIONS) {
                    continue;
                }
                let mine = |id: u32| ours.lock().is_ok_and(|v| v.contains(&id));
                let ev = match h.member().map(|x| x.as_str()) {
                    Some("ActionInvoked") => {
                        m.body().deserialize::<(u32, String)>().ok().filter(|(id, _)| mine(*id)).map(|(id, key)| Event::Action { id, key })
                    }
                    Some("NotificationClosed") => {
                        m.body().deserialize::<(u32, u32)>().ok().filter(|(id, _)| mine(*id)).map(|(id, reason)| Event::Closed { id, reason })
                    }
                    _ => None,
                };
                if let Some(ev) = ev {
                    let _ = tx.send(ev);
                    wake();
                }
            }
        });
        let rule = MatchRule::builder()
            .msg_type(MessageType::Signal)
            .interface("org.freedesktop.DBus")
            .and_then(|b| b.member("NameOwnerChanged"))
            .and_then(|b| b.add_arg(WATCHER))
            .map(|b| b.build());
        if let Ok(rule) = rule {
            let (conn, again) = (self.conn.clone(), self.again.clone());
            let _ = std::thread::Builder::new().name("watcher-appears".into()).spawn(move || {
                let Ok(it) = MessageIterator::for_match_rule(rule, &conn, Some(8)) else { return };
                for m in it.flatten() {
                    if let Ok((_, _, new)) = m.body().deserialize::<(String, String, String)>()
                        && !new.is_empty()
                        && again.send(Req::Register).is_err()
                    {
                        return;
                    }
                }
            });
        }
    }
}

fn badge_props(b: Option<Badge>) -> HashMap<&'static str, Value<'static>> {
    let b = b.unwrap_or(Badge { count: None, progress: None });
    HashMap::from([
        ("count", Value::I64(b.count.unwrap_or(0).max(0))),
        ("count-visible", Value::Bool(b.count.is_some_and(|c| c > 0))),
        ("progress", Value::F64(b.progress.unwrap_or(0.0).clamp(0.0, 1.0))),
        ("progress-visible", Value::Bool(b.progress.is_some())),
    ])
}

// ---- the tray item ----

type Pixmap = (i32, i32, Vec<u8>);

/// the pixel mark of the app icon (`packaging/cx.xcy.evevoid.svg`) at one size, as the item protocol wants it: ARGB32, network byte order
pub fn pixmap(size: u32) -> Pixmap {
    // the same rects as the SVG, in its 128 box, painted in order
    const PITCH: f32 = 6.4;
    const CELL: f32 = 5.4;
    let mut rects: Vec<([f32; 4], [u8; 4])> = vec![
        ([12.0, 4.0, 108.0, 12.0], [0x59, 0x19, 0x25, 255]),
        ([4.0, 12.0, 116.0, 108.0], [0x59, 0x19, 0x25, 255]),
        ([12.0, 108.0, 108.0, 116.0], [0x59, 0x19, 0x25, 255]),
        ([12.0, 8.0, 108.0, 12.0], [0x0a, 0x0b, 0x0e, 255]),
        ([8.0, 12.0, 112.0, 108.0], [0x0a, 0x0b, 0x0e, 255]),
        ([12.0, 108.0, 108.0, 112.0], [0x0a, 0x0b, 0x0e, 255]),
        ([16.0, 8.0, 104.0, 10.0], [0xff, 0x2a, 0x4b, 255]),
        ([88.0, 84.0, 100.0, 96.0], [0xff, 0x2a, 0x4b, 255]),
    ];
    // the pixel E: 5 wide, 7 tall
    for (row, cols) in [(0u8, 5u8), (1, 1), (2, 1), (3, 4), (4, 1), (5, 1), (6, 5)] {
        for col in 0..cols {
            let (x, y) = (30.0 + PITCH * f32::from(col), 30.0 + PITCH * f32::from(row));
            rects.push(([x, y, x + CELL, y + CELL], [0xde, 0xe1, 0xe6, 255]));
        }
    }
    let n = size.max(1);
    let sub = 4u32;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for py in 0..n {
        for px in 0..n {
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for sy in 0..sub {
                for sx in 0..sub {
                    let x = (px as f32 + (sx as f32 + 0.5) / sub as f32) * 128.0 / n as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / sub as f32) * 128.0 / n as f32;
                    if let Some((_, c)) = rects.iter().rev().find(|(q, _)| x >= q[0] && x < q[2] && y >= q[1] && y < q[3]) {
                        r += u32::from(c[0]);
                        g += u32::from(c[1]);
                        b += u32::from(c[2]);
                        a += u32::from(c[3]);
                    }
                }
            }
            let cover = sub * sub;
            let (alpha, unmul) = (a / cover, a.max(1));
            let ch = |v: u32| u8::try_from((v * 255 / unmul).min(255)).unwrap_or(255);
            out.extend_from_slice(&[u8::try_from(alpha.min(255)).unwrap_or(255), ch(r), ch(g), ch(b)]);
        }
    }
    (n as i32, n as i32, out)
}

fn pixmaps() -> Vec<Pixmap> {
    [16, 22, 32, 48].into_iter().map(pixmap).collect()
}

struct Item {
    shared: Shared,
    events: Sender<Event>,
    wake: Wake,
}

impl Item {
    fn tell(&self, e: Event) {
        let _ = self.events.send(e);
        (self.wake)();
    }
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> String {
        "ApplicationStatus".into()
    }
    #[zbus(property)]
    fn id(&self) -> String {
        "evevoid".into()
    }
    #[zbus(property)]
    fn title(&self) -> String {
        "evevoid".into()
    }
    #[zbus(property)]
    fn status(&self) -> String {
        self.shared.lock().map(|s| s.status.to_string()).unwrap_or_else(|_| "Active".into())
    }
    #[zbus(property)]
    fn window_id(&self) -> u32 {
        0
    }
    #[zbus(property)]
    fn icon_name(&self) -> String {
        String::new()
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> String {
        String::new()
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Pixmap> {
        pixmaps()
    }
    #[zbus(property)]
    fn overlay_icon_name(&self) -> String {
        String::new()
    }
    #[zbus(property)]
    fn attention_icon_name(&self) -> String {
        String::new()
    }
    #[zbus(property)]
    fn attention_icon_pixmap(&self) -> Vec<Pixmap> {
        pixmaps()
    }
    #[zbus(property)]
    fn tool_tip(&self) -> (String, Vec<Pixmap>, String, String) {
        let t = self.shared.lock().map(|s| s.tooltip.clone()).unwrap_or_default();
        (String::new(), vec![], "evevoid".into(), t)
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn menu(&self) -> zbus::zvariant::ObjectPath<'static> {
        zbus::zvariant::ObjectPath::from_static_str_unchecked(MENU_PATH)
    }

    /// a left click on the icon
    fn activate(&self, _x: i32, _y: i32) {
        self.tell(Event::Show);
    }
    /// a middle click
    fn secondary_activate(&self, _x: i32, _y: i32) {
        self.tell(Event::Show);
    }
    /// a right click: the shell draws the menu from `Menu`, so there is nothing to do here
    fn context_menu(&self, _x: i32, _y: i32) {}
    fn scroll(&self, _delta: i32, _orientation: String) {}
}

// ---- its menu (com.canonical.dbusmenu) ----

#[derive(Clone, Copy)]
enum Act {
    Show,
    Open(&'static str),
    Url(&'static str),
    Quit,
}

struct Entry {
    id: i32,
    label: &'static str,
    /// the 7x7 icon name oxcyde draws for menu items
    icon: &'static str,
    /// none is a separator
    act: Option<Act>,
}

const MENU: &[Entry] = &[
    Entry { id: 1, label: "Show evevoid", icon: "leaf", act: Some(Act::Show) },
    Entry { id: 2, label: "Market", icon: "chart", act: Some(Act::Open("MKT")) },
    Entry { id: 3, label: "Look: style and theme", icon: "image", act: Some(Act::Open("look")) },
    Entry { id: 4, label: "xcyOS integration", icon: "gear", act: Some(Act::Open("xcyos")) },
    Entry { id: 5, label: "", icon: "", act: None },
    Entry { id: 6, label: "Progress on eve.xcy.cx", icon: "net", act: Some(Act::Url(NATIVE_PAGE)) },
    Entry { id: 7, label: "", icon: "", act: None },
    Entry { id: 8, label: "Quit", icon: "power", act: Some(Act::Quit) },
];

fn own(v: Value<'_>) -> Option<OwnedValue> {
    OwnedValue::try_from(v).ok()
}

fn entry_props(e: &Entry) -> HashMap<String, OwnedValue> {
    let mut m = HashMap::new();
    let mut put = |k: &str, v: Value<'_>| {
        if let Some(v) = own(v) {
            m.insert(k.to_string(), v);
        }
    };
    if e.act.is_none() {
        put("type", Value::from("separator"));
    } else {
        put("label", Value::from(e.label));
        put("enabled", Value::from(true));
        put("visible", Value::from(true));
        put("icon-name", Value::from(e.icon));
    }
    m
}

#[derive(Serialize, Type, zbus::zvariant::Value)]
struct Layout {
    id: i32,
    props: HashMap<String, OwnedValue>,
    children: Vec<OwnedValue>,
}

struct Menu {
    events: Sender<Event>,
    wake: Wake,
}

impl Menu {
    fn click(&self, id: i32) -> bool {
        let Some(act) = MENU.iter().find(|e| e.id == id).and_then(|e| e.act) else { return false };
        let ev = match act {
            Act::Show => Event::Show,
            Act::Open(c) => Event::Open(c.to_string()),
            Act::Url(u) => Event::Url(u.to_string()),
            Act::Quit => Event::Quit,
        };
        let _ = self.events.send(ev);
        (self.wake)();
        true
    }
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn text_direction(&self) -> String {
        "ltr".into()
    }
    #[zbus(property)]
    fn status(&self) -> String {
        "normal".into()
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        vec![]
    }

    /// the whole menu is one level: the root (0) and its items
    fn get_layout(&self, parent_id: i32, recursion_depth: i32, _property_names: Vec<String>) -> zbus::fdo::Result<(u32, Layout)> {
        let layout = if parent_id == 0 {
            let children = if recursion_depth == 0 {
                vec![]
            } else {
                MENU.iter().filter_map(|e| own(Value::new(Layout { id: e.id, props: entry_props(e), children: vec![] }))).collect()
            };
            Layout { id: 0, props: HashMap::from_iter(own(Value::from("submenu")).map(|v| ("children-display".to_string(), v))), children }
        } else {
            let e = MENU.iter().find(|e| e.id == parent_id).ok_or_else(|| zbus::fdo::Error::InvalidArgs(format!("no menu item {parent_id}")))?;
            Layout { id: e.id, props: entry_props(e), children: vec![] }
        };
        Ok((1, layout))
    }
    fn get_group_properties(&self, ids: Vec<i32>, _property_names: Vec<String>) -> Vec<(i32, HashMap<String, OwnedValue>)> {
        MENU.iter().filter(|e| ids.is_empty() || ids.contains(&e.id)).map(|e| (e.id, entry_props(e))).collect()
    }
    fn get_property(&self, id: i32, name: String) -> zbus::fdo::Result<OwnedValue> {
        let e = MENU.iter().find(|e| e.id == id).ok_or_else(|| zbus::fdo::Error::InvalidArgs(format!("no menu item {id}")))?;
        entry_props(e).remove(&name).ok_or_else(|| zbus::fdo::Error::InvalidArgs(format!("no property {name}")))
    }
    fn event(&self, id: i32, event_id: String, _data: OwnedValue, _timestamp: u32) {
        if event_id == "clicked" {
            self.click(id);
        }
    }
    fn event_group(&self, events: Vec<(i32, String, OwnedValue, u32)>) -> Vec<i32> {
        let mut unknown = vec![];
        for (id, kind, _, _) in events {
            if !MENU.iter().any(|e| e.id == id) {
                unknown.push(id);
            } else if kind == "clicked" {
                self.click(id);
            }
        }
        unknown
    }
    fn about_to_show(&self, _id: i32) -> bool {
        false
    }
    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (vec![], vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Instant;

    /// a private session bus, ended with the test
    struct Daemon {
        child: Child,
        address: String,
    }
    impl Daemon {
        fn start() -> Daemon {
            let mut child = Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--print-address=1"])
                .stdout(Stdio::piped())
                .spawn()
                .expect("dbus-daemon is installed");
            let mut line = String::new();
            BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
            Daemon { child, address: line.trim().to_string() }
        }
        fn conn(&self) -> Builder<'static> {
            Builder::address(self.address.as_str()).unwrap()
        }
    }
    impl Drop for Daemon {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    #[derive(Clone, Debug, Default)]
    struct Rec {
        sender: String,
        app: String,
        replaces: u32,
        icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        urgency: Option<u8>,
        value: Option<i32>,
        entry: Option<String>,
        timeout: i32,
    }

    /// the shell's `org.freedesktop.Notifications`, with the signatures of `xcywm/shell/shell/src/dbus.rs`
    struct MockNotif {
        got: Arc<Mutex<Vec<Rec>>>,
        next: AtomicU32,
    }
    #[interface(name = "org.freedesktop.Notifications")]
    impl MockNotif {
        #[allow(clippy::too_many_arguments)]
        fn notify(
            &self,
            #[zbus(header)] hdr: zbus::message::Header<'_>,
            app_name: &str,
            replaces_id: u32,
            app_icon: &str,
            summary: &str,
            body: &str,
            actions: Vec<String>,
            hints: HashMap<String, OwnedValue>,
            expire_timeout: i32,
        ) -> u32 {
            let urgency = match hints.get("urgency").map(|v| &**v) {
                Some(Value::U8(u)) => Some(*u),
                _ => None,
            };
            let value = match hints.get("value").map(|v| &**v) {
                Some(Value::I32(v)) => Some(*v),
                _ => None,
            };
            let entry = match hints.get("desktop-entry").map(|v| &**v) {
                Some(Value::Str(s)) => Some(s.to_string()),
                _ => None,
            };
            let id = if replaces_id > 0 { replaces_id } else { self.next.fetch_add(1, Ordering::SeqCst) };
            self.got.lock().unwrap().push(Rec {
                sender: hdr.sender().map(ToString::to_string).unwrap_or_default(),
                app: app_name.into(),
                replaces: replaces_id,
                icon: app_icon.into(),
                summary: summary.into(),
                body: body.into(),
                actions,
                urgency,
                value,
                entry,
                timeout: expire_timeout,
            });
            id
        }
        fn close_notification(&self, _id: u32) {}
        fn get_capabilities(&self) -> Vec<String> {
            ["actions", "body", "body-markup", "icon-static", "persistence", "inline-reply"].iter().map(ToString::to_string).collect()
        }
        fn get_server_information(&self) -> (String, String, String, String) {
            ("xcysh".into(), "xcyOS".into(), "0.0.0-test".into(), "1.2".into())
        }
    }

    struct MockWatcher {
        regs: Arc<Mutex<Vec<String>>>,
    }
    #[interface(name = "org.kde.StatusNotifierWatcher")]
    impl MockWatcher {
        fn register_status_notifier_item(&self, service: &str) {
            self.regs.lock().unwrap().push(service.to_string());
        }
        #[zbus(property)]
        fn is_status_notifier_host_registered(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn protocol_version(&self) -> i32 {
            0
        }
    }

    fn shell_notifications(d: &Daemon) -> (Connection, Arc<Mutex<Vec<Rec>>>) {
        let got = Arc::new(Mutex::new(vec![]));
        let c = d
            .conn()
            .name(NOTIFICATIONS)
            .unwrap()
            .serve_at(NOTIFICATIONS_PATH, MockNotif { got: got.clone(), next: AtomicU32::new(1) })
            .unwrap()
            .build()
            .unwrap();
        (c, got)
    }
    fn shell_watcher(d: &Daemon) -> (Connection, Arc<Mutex<Vec<String>>>) {
        let regs = Arc::new(Mutex::new(vec![]));
        let c = d.conn().name(WATCHER).unwrap().serve_at(WATCHER_PATH, MockWatcher { regs: regs.clone() }).unwrap().build().unwrap();
        (c, regs)
    }
    fn start(d: &Daemon) -> Bus {
        Bus::start(Some(d.address.clone()), Arc::new(|| {}))
    }
    /// the next event that `pick` takes, within five seconds
    fn next<T>(bus: &Bus, mut pick: impl FnMut(&Event) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let e = bus.events.recv_timeout(left).unwrap_or_else(|_| panic!("no such event within 5 s"));
            if let Some(t) = pick(&e) {
                return t;
            }
        }
    }
    fn notified(bus: &Bus) -> Result<u32, String> {
        next(bus, |e| if let Event::Notified(r) = e { Some(r.clone()) } else { None })
    }

    #[test]
    fn a_card_reaches_the_shell_in_the_types_the_shell_reads() {
        let d = Daemon::start();
        let (_shell, got) = shell_notifications(&d);
        let bus = start(&d);
        let mut n = Note::new("Downtime in 10 minutes", "the servers go down at 11:00 UTC");
        n.urgency = Urgency::Critical;
        n.progress = Some(40);
        n.actions = vec![("default".into(), "Open".into()), ("market".into(), "Market".into())];
        n.expire_ms = 8000;
        bus.send(Req::Notify(n));
        let id = notified(&bus).unwrap();
        assert!(id > 0);
        let r = got.lock().unwrap()[0].clone();
        assert_eq!((r.app.as_str(), r.replaces, r.icon.as_str(), r.timeout), ("evevoid", 0, APP_ID, 8000));
        assert_eq!((r.summary.as_str(), r.body.as_str()), ("Downtime in 10 minutes", "the servers go down at 11:00 UTC"));
        assert_eq!(r.actions, ["default", "Open", "market", "Market"], "key, then label, as the shell chunks them");
        assert_eq!((r.urgency, r.value, r.entry.as_deref()), (Some(2), Some(40), Some(APP_ID)), "u8 urgency, i32 value, the desktop entry");
        // a repeat with the id moves the card in place
        let mut again = Note::new("Downtime in 5 minutes", "");
        again.replaces = id;
        again.progress = Some(70);
        bus.send(Req::Notify(again));
        assert_eq!(notified(&bus), Ok(id));
        assert_eq!(got.lock().unwrap()[1].replaces, id);
    }

    #[test]
    fn what_the_shell_would_cut_is_cut_here_first() {
        let n = Note {
            summary: "é".repeat(600),
            body: "b".repeat(9000),
            actions: (0..20).map(|i| (format!("k{i}"), "l".repeat(300))).collect(),
            progress: Some(250),
            ..Note::new("", "")
        }
        .clamped();
        assert_eq!(n.summary.chars().count(), MAX_SUMMARY, "cut on a character, never inside one");
        assert_eq!(n.body.len(), MAX_BODY);
        assert_eq!(n.actions.len(), MAX_ACTIONS);
        assert!(n.actions.iter().all(|(_, l)| l.len() == 128));
        assert_eq!(n.progress, Some(100));
        assert_eq!(Note::new("a", "b").clamped(), Note::new("a", "b"), "a small card is left alone");
    }

    #[test]
    fn a_click_on_a_card_comes_back_and_only_for_our_cards() {
        let d = Daemon::start();
        let (shell, got) = shell_notifications(&d);
        let bus = start(&d);
        bus.send(Req::Notify(Note::new("hello", "")));
        let id = notified(&bus).unwrap();
        let to = got.lock().unwrap()[0].sender.clone();
        let say = |member: &str, id: u32, key: &str| shell.emit_signal(Some(to.as_str()), NOTIFICATIONS_PATH, NOTIFICATIONS, member, &(id, key)).unwrap();
        say("ActionInvoked", id + 100, "default");
        shell.emit_signal(Some(to.as_str()), NOTIFICATIONS_PATH, NOTIFICATIONS, "NotificationClosed", &(id + 100, 2u32)).unwrap();
        say("ActionInvoked", id, "default");
        shell.emit_signal(Some(to.as_str()), NOTIFICATIONS_PATH, NOTIFICATIONS, "NotificationClosed", &(id, 2u32)).unwrap();
        let first = next(&bus, |e| matches!(e, Event::Action { .. } | Event::Closed { .. }).then(|| e.clone()));
        assert_eq!(first, Event::Action { id, key: "default".into() }, "the foreign id's signals were dropped");
        assert_eq!(next(&bus, |e| matches!(e, Event::Closed { .. }).then(|| e.clone())), Event::Closed { id, reason: 2 });
    }

    #[test]
    fn a_probe_names_the_shell_that_answers() {
        let d = Daemon::start();
        let (_shell, _got) = shell_notifications(&d);
        let (_w, _r) = shell_watcher(&d);
        let bus = start(&d);
        next(&bus, |e| matches!(e, Event::Tray(Tray::Registered(_))).then_some(()));
        bus.send(Req::Probe);
        let s = next(&bus, |e| if let Event::Status(s) = e { Some(s.clone()) } else { None });
        assert!(s.bus.as_ref().is_ok_and(|n| n.starts_with(':')), "{:?}", s.bus);
        assert_eq!(s.server, Ok(ServerInfo { name: "xcysh".into(), vendor: "xcyOS".into(), version: "0.0.0-test".into(), spec: "1.2".into() }));
        assert!(matches!(s.tray, Tray::Registered(_)));
    }

    #[test]
    fn the_tray_item_registers_and_reads_the_way_the_shell_reads_it() {
        let d = Daemon::start();
        let (_w, regs) = shell_watcher(&d);
        let bus = start(&d);
        let service = next(&bus, |e| if let Event::Tray(Tray::Registered(s)) = e { Some(s.clone()) } else { None });
        assert_eq!(service, format!("org.kde.StatusNotifierItem-{}-1", std::process::id()));
        assert_eq!(regs.lock().unwrap().as_slice(), std::slice::from_ref(&service), "registered by its well-known name");

        let shell = d.conn().build().unwrap();
        let get = |iface: &str, path: &str, name: &str| -> OwnedValue {
            shell
                .call_method(Some(service.as_str()), path, Some("org.freedesktop.DBus.Properties"), "Get", &(iface, name))
                .unwrap()
                .body()
                .deserialize::<OwnedValue>()
                .unwrap()
        };
        let item = |name: &str| get("org.kde.StatusNotifierItem", ITEM_PATH, name);
        assert_eq!(String::try_from(item("Id")).unwrap(), "evevoid");
        assert_eq!(String::try_from(item("Status")).unwrap(), "Active");
        assert_eq!(String::try_from(item("Category")).unwrap(), "ApplicationStatus");
        assert_eq!(item("IconPixmap").value_signature().to_string(), "a(iiay)", "the shape the shell decodes");
        assert_eq!(item("ToolTip").value_signature().to_string(), "(sa(iiay)ss)");
        let menu = zbus::zvariant::ObjectPath::try_from(item("Menu")).unwrap();
        assert_eq!(menu.as_str(), MENU_PATH);

        // the menu, as the shell asks for it: AboutToShow(0), GetLayout(0, -1, [])
        fn menu_call<B: Serialize + zbus::zvariant::DynamicType>(shell: &Connection, service: &str, member: &str, body: &B) -> zbus::Message {
            shell.call_method(Some(service), MENU_PATH, Some("com.canonical.dbusmenu"), member, body).unwrap()
        }
        assert!(!menu_call(&shell, &service, "AboutToShow", &(0i32,)).body().deserialize::<bool>().unwrap());
        type Tree = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);
        let (rev, (root, rootprops, children)): (u32, Tree) =
            menu_call(&shell, &service, "GetLayout", &(0i32, -1i32, Vec::<String>::new())).body().deserialize().unwrap();
        assert_eq!((rev, root, rootprops.len()), (1, 0, 1));
        let mut labels = vec![];
        for c in &children {
            let Value::Structure(s) = &**c else { panic!("a child is a struct") };
            let f = s.fields();
            let (Value::I32(id), Value::Dict(props)) = (&f[0], &f[1]) else { panic!("(i a{{sv}} av)") };
            let label: Option<&str> = props.get(&"label").unwrap();
            let kind: Option<&str> = props.get(&"type").unwrap();
            labels.push((*id, label.map(String::from), kind.map(String::from)));
        }
        assert_eq!(labels.iter().filter(|(_, _, k)| k.as_deref() == Some("separator")).count(), 2);
        assert_eq!(labels[0], (1, Some("Show evevoid".into()), None));
        assert_eq!(labels.last().unwrap(), &(8, Some("Quit".into()), None));

        // every click lands as an event for the app
        let click = |id: i32| {
            menu_call(&shell, &service, "Event", &(id, "clicked", Value::I32(0), 0u32));
        };
        for (id, want) in [
            (1, Event::Show),
            (2, Event::Open("MKT".into())),
            (3, Event::Open("look".into())),
            (4, Event::Open("xcyos".into())),
            (6, Event::Url(NATIVE_PAGE.into())),
            (8, Event::Quit),
        ] {
            click(id);
            assert_eq!(next(&bus, |e| matches!(e, Event::Show | Event::Open(_) | Event::Url(_) | Event::Quit).then(|| e.clone())), want, "item {id}");
        }
        click(5);
        menu_call(&shell, &service, "Event", &(2i32, "hovered", Value::I32(0), 0u32));
        assert!(bus.events.recv_timeout(Duration::from_millis(200)).is_err(), "a separator and a hover do nothing");
        let unknown = menu_call(&shell, &service, "EventGroup", &(vec![(99i32, "clicked", Value::I32(0), 0u32)],)).body().deserialize::<Vec<i32>>().unwrap();
        assert_eq!(unknown, [99]);
        assert!(
            shell.call_method(Some(service.as_str()), MENU_PATH, Some("com.canonical.dbusmenu"), "GetLayout", &(77i32, 0i32, Vec::<String>::new())).is_err()
        );

        // the icon's own methods
        shell.call_method(Some(service.as_str()), ITEM_PATH, Some("org.kde.StatusNotifierItem"), "Activate", &(10i32, 20i32)).unwrap();
        assert_eq!(next(&bus, |e| matches!(e, Event::Show).then_some(())), ());

        // attention and the tooltip change what the shell reads
        bus.send(Req::Attention(true));
        bus.send(Req::Tooltip("downtime in 12m".into()));
        bus.send(Req::Probe);
        next(&bus, |e| matches!(e, Event::Status(_)).then_some(()));
        assert_eq!(String::try_from(item("Status")).unwrap(), "NeedsAttention");
        type Tip = (String, Vec<Pixmap>, String, String);
        let (_, _, title, text): Tip = item("ToolTip").try_into().unwrap_or_default();
        assert_eq!((title.as_str(), text.as_str()), ("evevoid", "downtime in 12m"));
    }

    #[test]
    fn a_shell_that_starts_after_the_app_gets_the_tray_when_it_arrives() {
        let d = Daemon::start();
        let bus = start(&d);
        bus.send(Req::Probe);
        let s = next(&bus, |e| if let Event::Status(s) = e { Some(s.clone()) } else { None });
        assert_eq!(s.tray, Tray::NoWatcher, "no watcher, and that is not a failure");
        assert!(s.server.is_err(), "no notification server either");
        let (_w, regs) = shell_watcher(&d);
        let t = next(&bus, |e| if let Event::Tray(t) = e { Some(t.clone()) } else { None });
        assert!(matches!(t, Tray::Registered(_)), "{t:?}");
        assert_eq!(regs.lock().unwrap().len(), 1);
    }

    #[test]
    fn the_dock_badge_is_a_launcher_entry_update() {
        let d = Daemon::start();
        let dock = d.conn().build().unwrap();
        let rule = MatchRule::builder().msg_type(MessageType::Signal).interface(UNITY).unwrap().member("Update").unwrap().build();
        let it = MessageIterator::for_match_rule(rule, &dock, None).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for m in it.flatten() {
                let _ = tx.send(m.body().deserialize::<(String, HashMap<String, OwnedValue>)>());
            }
        });
        let bus = start(&d);
        let seen = |b: Option<Badge>| {
            bus.send(Req::Badge(b));
            let (uri, p) = rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
            assert_eq!(uri, format!("application://{DESKTOP_FILE}"), "the id the dock matches its icons by");
            p
        };
        let p = seen(Some(Badge { count: Some(7), progress: Some(0.5) }));
        assert_eq!(i64::try_from(p["count"].try_clone().unwrap()).unwrap(), 7);
        assert!(bool::try_from(p["count-visible"].try_clone().unwrap()).unwrap());
        assert_eq!(f64::try_from(p["progress"].try_clone().unwrap()).unwrap(), 0.5);
        assert!(bool::try_from(p["progress-visible"].try_clone().unwrap()).unwrap());
        let p = seen(None);
        assert!(!bool::try_from(p["count-visible"].try_clone().unwrap()).unwrap());
        assert!(!bool::try_from(p["progress-visible"].try_clone().unwrap()).unwrap());
        let p = seen(Some(Badge { count: Some(-3), progress: Some(7.0) }));
        assert_eq!(i64::try_from(p["count"].try_clone().unwrap()).unwrap(), 0, "a count is never negative");
        assert_eq!(f64::try_from(p["progress"].try_clone().unwrap()).unwrap(), 1.0, "a progress is a fraction");
        assert!(!bool::try_from(p["count-visible"].try_clone().unwrap()).unwrap(), "no badge for nothing to count");
        let p = seen(Some(Badge { count: Some(0), progress: None }));
        assert!(!bool::try_from(p["count-visible"].try_clone().unwrap()).unwrap(), "a zero count shows no badge");
    }

    #[test]
    fn without_a_bus_every_request_says_why_and_nothing_hangs() {
        let bus = Bus::start(Some("unix:path=/nonexistent/evevoid-test.sock".into()), Arc::new(|| {}));
        bus.send(Req::Probe);
        let s = next(&bus, |e| if let Event::Status(s) = e { Some(s.clone()) } else { None });
        assert!(s.bus.as_ref().is_err_and(|e| e.contains("no session bus")), "{:?}", s.bus);
        bus.send(Req::Notify(Note::new("x", "")));
        assert!(notified(&bus).is_err());
        bus.send(Req::Badge(None));
        bus.send(Req::Tooltip("x".into()));
    }

    #[test]
    fn the_icon_is_the_mark_at_every_size() {
        for n in [16u32, 22, 32, 48] {
            let (w, h, px) = pixmap(n);
            assert_eq!((w, h, px.len()), (n as i32, n as i32, (n * n * 4) as usize));
            let at = |x: u32, y: u32| &px[((y * n + x) * 4) as usize..][..4];
            assert_eq!(at(0, 0)[0], 0, "the corner outside the notched tile is clear");
            assert_eq!(at(n / 2, n / 2)[0], 255, "inside the tile it is solid");
            let accent = at(n * 94 / 128, n * 90 / 128);
            assert!(accent[1] > 200 && accent[2] < 90, "the accent square is red at {n}: {accent:?}");
        }
    }
}
