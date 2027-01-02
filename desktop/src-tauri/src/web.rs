//! The browser of the work panel: one page for each conversation, the user's and the agent's together. The page is the
//! system's own web view, laid over the panel's frame (`place`), with sign-ins of its own, apart from the user's browser. It
//! is made through wry itself, not as a child of Tauri's: a page has no way at all to tazuna's commands, and the main
//! window's own view stays as it is (Tauri's child views take ⌘ and a key from the page of every view in the window).
//!
//! The window asks by `browser` and hears `tazuna-browser`. The core asks one thing at a time (`from_core`, a `browse` line
//! on its stdout) and gets a `browsed` op back; what may be done without asking the user first is the core's to decide.
//! Views live on the main thread (`VIEWS`); every request runs in a thread of its own and hands its work over there.
use serde_json::{json, Value};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc, sync::{mpsc, Arc, Mutex, OnceLock}, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager};
use wry::{dpi::{LogicalPosition, LogicalSize}, PageLoadEvent, Rect, WebView};

// what each system's own web view is asked and done to
#[cfg_attr(target_os = "macos", path = "web_mac.rs")]
#[cfg_attr(target_os = "linux", path = "web_linux.rs")]
#[cfg_attr(windows, path = "web_win.rs")]
mod os;

const HAND: &str = include_str!("page/hand.js");
const READ: &str = include_str!("page/read.js");
const DESIGN: &str = include_str!("page/design.js");
const SOUND: &str = include_str!("page/sound.js");
/// How wide and high a page is laid out: `fit` is the panel's own size (this one while nobody sees it).
const SIZES: [(&str, f64, f64); 4] = [("fit", 1100., 800.), ("phone", 390., 760.), ("tablet", 820., 1100.), ("desktop", 1280., 860.)];
/// A page nobody looked at or worked on for this long lets go of its memory; its address stays, and it loads again when seen.
const REST: Duration = Duration::from_secs(30 * 60);

/// What a page is doing right now (os::now).
pub struct Now { loading: bool, url: String, title: String, back: bool, forward: bool, size: (f64, f64) }
/// A picture of a page: a PNG, and its size in pixels.
pub struct Shot { bytes: Vec<u8>, size: (u32, u32) }
type Answer = Box<dyn FnOnce(Option<String>)>;

thread_local! { static VIEWS: RefCell<HashMap<String, Rc<WebView>>> = RefCell::default(); }
static APP: OnceLock<AppHandle> = OnceLock::new();

/// Where the window shows a page: its frame's box, its corners, how much smaller than laid out it is drawn, and whether
/// something of the window lies over it (a menu, a question): the page is above all of that, so a picture takes its place.
#[derive(Clone, Copy, PartialEq)]
struct Place { x: f64, y: f64, w: f64, h: f64, r: f64, zoom: f64, covered: bool }

/// A sound that was heard, as the agent was told of it: its name there (s1, heard), whose it is and its name on the page, what
/// it is called and where it is from.
#[derive(Clone, Default)]
struct Kept { id: String, who: String, own: String, what: String, url: String }

#[derive(Default)]
struct Tab {
    url: String, title: String, loading: bool, back: bool, forward: bool, failed: String,
    /** "" (you), agent, taken, login, asks (lib/browser.ts, Holder) */ holder: &'static str, doing: String,
    size: String, picking: bool, picks: Vec<Value>, place: Option<Place>, still: bool,
    /** a picture to stand for the page is on its way (`place`) */ drawing: bool, /** that picture is kept new (`renew`), and the agent takes its own just now */ renews: bool, looks: bool, /** one picture of it at a time (`picture`) */ one: Arc<Mutex<()>>, /** how often it was laid out (`lay`) */ laid: u64, /** the last the window said of its place, by its number */ said: u64,
    /** pages begun, so that a load that never began one is told as failed */ pages: u64, /** the one of them that came to nothing (`lost`) */ lost: u64, /** the agent's turns on it */ run: u64,
    used: Option<Instant>, view: usize, /** the page's own question answered during a press, and whether to say yes */ asked: Option<Value>, yes: bool, saved: Option<String>, servers: Vec<Value>,
    /** what page/sound.js is called on its pages ("": never listened to), whether each new page has it from its start, and what was heard last; `signed`: the user signed in meanwhile */
    ears: String, follows: bool, heard: Vec<Kept>, listens: Option<Instant>, signed: bool,
    /** a page that plays something, and one the user wants no sound of */ loud: bool, muted: bool,
    /** the sites opened in the conversation */ been: Vec<Been>,
}

/// A site opened in a conversation: the page it was left on, or why it did not open.
#[derive(Clone, PartialEq)]
struct Been { url: String, title: String, failed: String }
/// As many of them are kept, the latest.
const SITES: usize = 24;

fn site_of(url: &str) -> String {
    let h = host_of(url);
    h.strip_prefix("www.").map(String::from).unwrap_or(h)
}

/// One page is open at a time, so each site opened is written down, once, in the order they came: the tab leads back to it.
/// (A sign-in on the way is none, and a site that opened before stays when a page of it does not.) True: something is new.
fn been(all: &mut Vec<Been>, url: &str, title: &str, failed: &str) -> bool {
    let site = site_of(url);
    if site.is_empty() || signing(url) { return false }
    let new = Been { url: url.into(), title: title.chars().take(120).collect(), failed: failed.into() };
    match all.iter_mut().find(|b| site_of(&b.url) == site) {
        Some(b) if *b == new || !failed.is_empty() && b.failed.is_empty() => return false,
        Some(b) => *b = new,
        None => { all.push(new); if all.len() > SITES { all.remove(0); } }
    }
    true
}

/// Whether the page shown is one that came. (Edge shows a page of its own for one that did not, and it ends loading like any
/// other, perhaps before `arrived` has written down why: `lost` is told before that.)
fn came(t: &Tab) -> bool {
    t.failed.is_empty() && (t.pages == 0 || t.lost != t.pages)
}

/// The page that is there now, among the sites opened.
fn is_there(app: &AppHandle, tid: &str) {
    if app.state::<Web>().tab(tid, |t| came(t) && been(&mut t.been, &t.url, &t.title, "")) { tell(app, tid); }
}

#[derive(Default)]
pub struct Web { tabs: Mutex<HashMap<String, Tab>> }

impl Web {
    fn tab<R>(&self, tid: &str, f: impl FnOnce(&mut Tab) -> R) -> R {
        f(self.tabs.lock().unwrap().entry(tid.to_string()).or_default())
    }
}

fn on_main<R: Send + 'static>(app: &AppHandle, f: impl FnOnce() -> R + Send + 'static) -> Result<R, String> {
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || { let _ = tx.send(f()); }).map_err(|e| e.to_string())?;
    rx.recv().map_err(|_| "the window is closing".to_string())
}

fn view_of(tid: &str) -> Option<Rc<WebView>> {
    VIEWS.with(|v| v.borrow().get(tid).cloned())
}

/// Something done with a conversation's view, on the main thread.
fn with<R: Send + 'static>(app: &AppHandle, tid: &str, f: impl FnOnce(&WebView) -> R + Send + 'static) -> Result<R, String> {
    let t = tid.to_string();
    on_main(app, move || view_of(&t).map(|w| f(&w)))?.ok_or_else(|| "no page is open".into())
}

/// `body` in tazuna's own world on the page, beside hand.js (`T`).
fn page_code(body: &str) -> String {
    format!("{HAND}\nconst said = await (async () => {{ {body}\n}})(); return JSON.stringify(said === undefined ? null : said);")
}

/// `body` run on the page, and what it returned. "gone": the page went to another while it ran (one that is kept for "back"
/// never answers any more).
pub fn ask(app: &AppHandle, tid: &str, body: &str, wait: Duration) -> Result<Value, String> {
    said(app, tid, page_code(body), false, wait)
}

/// What `code` returned: in tazuna's own world on the page, or (`among`) among the page's own scripts.
fn said(app: &AppHandle, tid: &str, code: String, among: bool, wait: Duration) -> Result<Value, String> {
    serde_json::from_str(&answer(app, tid, code, among, wait)?).map_err(|e| e.to_string())
}

fn answer(app: &AppHandle, tid: &str, code: String, among: bool, wait: Duration) -> Result<String, String> {
    let (tx, rx) = mpsc::channel();
    let pages = || app.state::<Web>().tab(tid, |t| t.pages);
    let (before, from) = (pages(), Instant::now());
    with(app, tid, move |w| os::run(w, &code, among, move |r| { let _ = tx.send(r); }))?;
    loop {
        match rx.recv_timeout(Duration::from_millis(60)) {
            Ok(r) => return r,
            Err(_) if pages() != before => return Err("gone".into()),
            Err(_) if from.elapsed() > wait => return Err("the page did not answer".into()),
            Err(_) => {}
        }
    }
}

const NO_PAGE: &str = "tazuna's browser opens web pages: an address with http or https";

fn web_url(url: &str) -> Option<tauri::Url> {
    tauri::Url::parse(url).ok().filter(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some())
}

pub fn host_of(url: &str) -> String {
    let Some(u) = web_url(url) else { return String::new() };
    let h = u.host_str().unwrap_or_default();
    u.port().map_or_else(|| h.to_string(), |p| format!("{h}:{p}"))
}

/// This computer's own pages: never asked about, never in the lists of sites.
fn is_local(host: &str) -> bool {
    let h = host.rsplit_once(':').filter(|(_, p)| p.parse::<u16>().is_ok()).map_or(host, |(h, _)| h);
    matches!(h, "localhost" | "127.0.0.1" | "[::1]" | "0.0.0.0") || h.ends_with(".localhost")
}

// ── what is kept: the sites that need no asking, where the user signed in, the last pages (browser.json) ──

fn kept_file() -> PathBuf {
    super::share_dir().join("browser.json")
}

fn kept() -> Value {
    super::read_json(&kept_file()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn keep(change: impl FnOnce(&mut Value)) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();
    let mut v = kept();
    change(&mut v);
    let _ = super::write_atomic(&kept_file(), &v);
}

fn visited(url: &str, title: &str) {
    let host = host_of(url);
    if host.is_empty() || title.is_empty() { return }
    keep(|v| {
        // (an address can carry a sign-in's code: the page alone)
        let plain = web_url(url).map(|mut u| { u.set_query(None); u.set_fragment(None); u.to_string() }).unwrap_or_default();
        let mut all: Vec<Value> = v["lately"].as_array().cloned().unwrap_or_default();
        all.retain(|p| p["url"] != plain.as_str());
        all.insert(0, json!({"url": plain, "title": title.chars().take(120).collect::<String>()}));
        all.truncate(8);
        v["lately"] = json!(all);
        if !is_local(&host) && v["sites"][&host].is_null() {
            v["sites"][&host] = json!({"may": "ask"});
        }
    });
}

/// Every site known, the last allowed first, for "Sites and sign-ins"; this computer in one line.
fn sites(v: &Value) -> Vec<Value> {
    let mut all: Vec<Value> = v["sites"].as_object().into_iter().flatten()
        .map(|(h, s)| json!({"host": h, "may": if s["may"] == "always" { "always" } else { "ask" }, "signedIn": s["in"] == true})).collect();
    all.sort_by_key(|s| (s["may"] != "always", s["signedIn"] != true, s["host"].as_str().unwrap_or_default().to_string()));
    all.push(json!({"host": "localhost", "may": "always", "signedIn": false, "local": true}));
    all
}

// ── what the window sees ──

fn told(t: &Tab, kept: &Value) -> Value {
    json!({"url": t.url, "title": t.title, "loading": t.loading, "back": t.back, "forward": t.forward, "failed": t.failed,
        "holder": if t.holder.is_empty() { "you" } else { t.holder }, "doing": t.doing, "size": if t.size.is_empty() { "fit" } else { &t.size },
        "sound": if t.muted { "off" } else if t.loud { "on" } else { "" }, "picking": t.picking, "picks": t.picks, "servers": t.servers, "lately": kept["lately"].as_array().cloned().unwrap_or_default(), "sites": sites(kept),
        "been": t.been.iter().map(|b| json!({"url": b.url, "title": b.title, "failed": b.failed})).collect::<Vec<_>>()})
}

fn tell(app: &AppHandle, tid: &str) {
    // (read and sent in one go: of two threads that tell at the same time, the one with the older state came last)
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let page = app.state::<Web>().tab(tid, |t| told(t, &kept()));
    let is = json!({"tid": tid, "page": page});
    #[cfg(feature = "probe")]
    crate::probe::told(&is);
    let _ = app.emit_to("main", "tazuna-browser", is);
}

/// Whose the page is from now on, and what is done on it.
fn hold(app: &AppHandle, tid: &str, holder: &'static str, doing: &str) {
    let new = app.state::<Web>().tab(tid, |t| {
        let new = t.holder != holder || t.doing != doing;
        (t.holder, t.used) = (holder, Some(Instant::now()));
        t.doing = doing.to_string();
        new
    });
    if new {
        tell(app, tid);
    }
}

// ── the view itself ──

/// The view where it belongs: over its frame, drawn as large as the window says; in a room of its own, awake, while the agent
/// works on it and the window does not show it (another conversation in front, the window minimized); asleep otherwise, or
/// under a picture of itself, once that is the last one (`renew`: a page asleep comes out black on Linux).
fn lay(app: &AppHandle, tid: &str) {
    let (a, t) = (app.clone(), tid.to_string());
    let _ = with(app, tid, move |w| {
        let Some(main) = a.get_webview_window("main") else { return };
        // (as it is by now: of two that lay it out at the same time, the one with the older place may come last)
        let (place, still, busy, size, muted) = a.state::<Web>().tab(&t, |t| { t.laid += 1; (t.place, t.still, t.renews || matches!(t.holder, "agent" | "asks" | "login"), t.size.clone(), t.muted) });
        let away = busy && (main.is_minimized().unwrap_or(false) || !main.is_visible().unwrap_or(true));
        let (at, wide, high, zoom) = match place {
            Some(p) => (Some((p.x, p.y)), p.w, p.h, p.zoom),
            None => { let s = SIZES.iter().find(|s| s.0 == size).unwrap_or(&SIZES[0]); (None, s.1, s.2, 1.) }
        };
        // (a page that goes out of sight with the keyboard in it left the window without one)
        if (place.is_none() || still) && os::has_keyboard(w) { os::keyboard_back(&main); }
        os::put(w, os::window(&main), at.filter(|_| !away && !(still && busy)), (wide, high));
        let _ = w.zoom(zoom);
        os::round(w, place.map_or(0., |p| p.r));
        os::awake(w, busy);
        // (a page the agent works on out of sight is not heard either: it hears the page itself, page/sound.js)
        os::quiet(w, muted || busy && (away || place.is_none()));
        let _ = w.set_visible(busy || place.is_some() && !still);
    });
}

/// The page's title, address and the ways back and forward, read from the view after something changed them.
fn look_again(app: &AppHandle, tid: &str) {
    let Ok(now) = with(app, tid, os::now) else { return };
    app.state::<Web>().tab(tid, |t| {
        if !now.url.is_empty() && now.url != "about:blank" { t.url = now.url; }
        (t.title, t.back, t.forward, t.loading) = (now.title, now.back, now.forward, now.loading);
    });
    tell(app, tid);
}

fn make(app: &AppHandle, tid: &str, url: &str) -> Result<(), String> {
    os::ready()?;
    let _ = APP.set(app.clone());
    let (a, t, url) = (app.clone(), tid.to_string(), url.to_string());
    let from = app.state::<Web>().tab(tid, |t| t.follows.then(|| sound_code(&t.ears, true)));
    let id = on_main(app, move || -> Result<usize, String> {
        let window = a.get_webview_window("main").ok_or("the window is closing")?;
        let own = || (a.clone(), t.clone());
        // (where each file goes, by its address: the Mac does not tell it again once the file is there)
        let files = Rc::new(RefCell::new(HashMap::<String, PathBuf>::new()));
        let b = os::builder().with_focused(false).with_accept_first_mouse(true).with_back_forward_navigation_gestures(true)
            .with_background_throttling(wry::BackgroundThrottlingPolicy::Throttle)
            .with_bounds(Rect { position: LogicalPosition::new(-20_000., 200.).into(), size: LogicalSize::new(SIZES[0].1, SIZES[0].2).into() })
            // the web alone: no file of this computer, no page of tazuna's own
            .with_navigation_handler(|u| matches!(u.split(':').next(), Some("http" | "https" | "about" | "blob" | "data")) && !matches!(web_url(&u).as_ref().and_then(|u| u.host_str()), Some("tauri.localhost" | "ipc.localhost" | "tzwidget.localhost" | "tzplugin.localhost")))
            // the camera, the microphone, the place: the user has a browser of their own for these
            .with_permission_handler(|_| wry::PermissionResponse::Deny)
            .with_new_window_req_handler({ let (a, t) = own(); move |url, f| new_window(&a, &t, url, f) })
            .with_document_title_changed_handler({ let (a, t) = own(); move |_| soon(&a, &t) })
            .with_on_page_load_handler({ let (a, t) = own(); move |e, u| loaded(&a, &t, matches!(e, PageLoadEvent::Finished), &u) })
            .with_download_started_handler({ let ((a, t), files) = (own(), files.clone()); move |url, to| {
                *to = free_name(&downloads(&a), &file_name(&url, to));
                a.state::<Web>().tab(&t, |t| t.saved = Some(to.to_string_lossy().into_owned()));
                files.borrow_mut().insert(url, to.clone());
                true
            } })
            .with_download_completed_handler({ let (a, t) = own(); move |url, to, ok| { let kept = files.borrow_mut().remove(&url); let to = to.or(kept); let _ = a.emit_to("main", "tazuna-browser-saved", json!({"tid": t, "path": to, "ok": ok})); } });
        let w = os::build(b, &window, &url, from.as_deref())?;
        let id = os::id(&w);
        os::hears(&w, { let (a, t) = own(); move |loud| sounds(&a, &t, loud) });
        VIEWS.with(|v| v.borrow_mut().insert(t.clone(), Rc::new(w)));
        Ok(id)
    })??;
    app.state::<Web>().tab(tid, |t| t.view = id);
    rest(app);
    lay(app, tid);
    Ok(())
}

/// The page began to be heard, or stopped: kept in the order it is told in, and passed on off the call it is told by.
fn sounds(app: &AppHandle, tid: &str, loud: bool) {
    if app.state::<Web>().tab(tid, |t| std::mem::replace(&mut t.loud, loud) == loud) { return }
    let (a, t) = (app.clone(), tid.to_string());
    std::thread::spawn(move || tell(&a, &t));
}

/// `look_again`, off the call it is told by (a view cannot be asked while it is telling).
fn soon(app: &AppHandle, tid: &str) {
    let (a, t) = (app.clone(), tid.to_string());
    std::thread::spawn(move || look_again(&a, &t));
}

fn loaded(app: &AppHandle, tid: &str, finished: bool, url: &str) {
    if url == "about:blank" { return }
    app.state::<Web>().tab(tid, |t| {
        t.loading = !finished;
        if !finished { t.pages += 1; t.failed.clear(); t.picking = false; }
        t.url = url.to_string();
    });
    let (a, t) = (app.clone(), tid.to_string());
    std::thread::spawn(move || {
        look_again(&a, &t);
        if finished {
            let (url, title, came) = a.state::<Web>().tab(&t, |t| (t.url.clone(), t.title.clone(), came(t)));
            if came { visited(&url, &title); }
            is_there(&a, &t);
            let t2 = t.clone();
            let a2 = a.clone();
            let _ = on_main(&a, move || watch(&a2, &t2));
        }
    });
}

/// A key pressed with Ctrl in a page: the window's own ones (lib/keys.ts, the palette, the settings) are the window's there
/// too, with the keyboard back in it. On a Mac its menu bar sees to that. False: the page's.
#[cfg(not(target_os = "macos"))]
fn window_key(key: &str, shift: bool) -> bool {
    let its = if shift { matches!(key, "b" | "g" | "l" | "m" | "u" | "Tab") } else { matches!(key, "w" | "k" | "n" | "o" | "j" | "\\" | "," | "/" | "`" | "Tab" | "PageUp" | "PageDown") || matches!(key.as_bytes(), [b'1'..=b'9']) };
    if !its { return false }
    // (off the call it is told by: a view that is telling of a key cannot be asked for the keyboard)
    let key = key.to_string();
    std::thread::spawn(move || {
        let Some(app) = APP.get() else { return };
        let a = app.clone();
        let _ = on_main(app, move || if let Some(main) = a.get_webview_window("main") { os::keyboard_back(&main); });
        // (Ctrl+W closes the page's tab, not the conversation)
        let _ = if key == "w" { app.emit_to("main", "menu", "close-page") } else { app.emit_to("main", "tazuna-browser-key", json!({"key": key, "shift": shift})) };
    });
    true
}

/// The page a view has just begun came to nothing: some engines begin one before anything has answered.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn lost(view: usize) {
    let Some(app) = APP.get() else { return };
    if let Some(t) = app.state::<Web>().tabs.lock().unwrap().values_mut().find(|t| t.view == view) { t.lost = t.pages; }
}

/// What the user does on the page, told by the page itself as it happens (hand.js, `T.watch`): one question that stays open
/// until there is something to say, and is asked again then. A page that goes ends it.
fn watch(app: &AppHandle, tid: &str) {
    let Some(w) = view_of(tid) else { return };
    let (a, t) = (app.clone(), tid.to_string());
    os::run(&w, &page_code("return await T.watch();"), false, move |r| {
        let Some(v) = r.ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(Value::is_object) else { return };
        if v.get("touch").is_some() {
            if a.state::<Web>().tab(&t, |t| t.holder == "agent") { hold(&a, &t, "taken", ""); }
        } else if let Some(p) = v.get("pick") {
            a.state::<Web>().tab(&t, |t| {
                t.picking = false;
                if p.is_object() { let mut p = p.clone(); p["id"] = json!(format!("{}-{}", t.run, super::now_ms())); t.picks.push(p); }
            });
            tell(&a, &t);
        } else {
            soon(&a, &t);
        }
        watch(&a, &t);
    });
}

/// A window the page opens: a small one (a sign-in's) is one, as the page needs it to be; a link that asks for a new tab
/// opens in this page.
fn new_window(app: &AppHandle, tid: &str, url: String, how: wry::NewWindowFeatures) -> wry::NewWindowResponse {
    let web = web_url(&url).is_some();
    if !web && url != "about:blank" { return wry::NewWindowResponse::Deny; }
    let here = { let (a, t) = (app.clone(), tid.to_string()); move || if web {
        std::thread::spawn(move || { let _ = with(&a, &t, move |w| w.load_url(&url).map_err(|e| e.to_string())); });
    } };
    // (Linux tells a window's size only once there is a view for it)
    #[cfg(target_os = "linux")]
    return wry::NewWindowResponse::Create { webview: os::small(&how.opener.webview, here) };
    #[cfg(not(target_os = "linux"))]
    {
        if how.size.is_some() { return wry::NewWindowResponse::Allow; }
        here();
        wry::NewWindowResponse::Deny
    }
}

/// A page's own question (`alert`, `confirm`, `prompt`). The user's page: a window of the system's. The agent's: answered at
/// once, "no" unless the user has said yes to this press, and told to the agent with its words.
fn asked(view: usize, kind: &'static str, text: String, first: String, done: Answer) {
    let Some(app) = APP.get() else { return done(None) };
    let web = app.state::<Web>();
    let Some(tid) = web.tabs.lock().unwrap().iter().find(|(_, t)| t.view == view).map(|(k, _)| k.clone()) else { return done(None) };
    let (mine, yes, url) = web.tab(&tid, |t| (t.holder == "agent", t.yes, t.url.clone()));
    if mine {
        web.tab(&tid, |t| t.asked = Some(json!({"kind": kind, "text": text.chars().take(600).collect::<String>(), "yes": yes})));
        return done(yes.then_some(first));
    }
    #[cfg(target_os = "linux")]
    return os::question(view, &host_of(&url), &text, kind != "alert", move |ok| done(ok.then_some(first)));
    #[cfg(not(target_os = "linux"))]
    dialog(app, &host_of(&url), text, kind, first, done);
}

/// The question in a window of the system's.
#[cfg(not(target_os = "linux"))]
fn dialog(app: &AppHandle, from: &str, text: String, kind: &str, first: String, done: Answer) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
    /// The answer is given on the main thread, where it came from (`run_on_main_thread`), wherever the dialog ends.
    struct Main(Answer);
    // SAFETY: only moved between the threads, called on the main one
    unsafe impl Send for Main {}
    let (done, app) = (Main(done), app.clone());
    app.dialog().message(text).title(from).buttons(if kind == "alert" { MessageDialogButtons::Ok } else { MessageDialogButtons::OkCancel })
        .show({ let app = app.clone(); move |ok| { let _ = app.run_on_main_thread(move || { let done = done; (done.0)(ok.then_some(first)); }); } });
}

fn close(app: &AppHandle, tid: &str) {
    let t = tid.to_string();
    let _ = on_main(app, move || VIEWS.with(|v| v.borrow_mut().remove(&t)).is_some());
}

/// The conversation is closed: its page with it.
pub fn gone(app: &AppHandle, tid: &str) {
    if app.state::<Web>().tabs.lock().unwrap().remove(tid).is_some() { close(app, tid); }
}

/// The window's page loads again, or the window goes.
pub fn all_gone(app: &AppHandle) {
    app.state::<Web>().tabs.lock().unwrap().clear();
    let _ = app.run_on_main_thread(|| VIEWS.with(|v| v.borrow_mut().clear()));
}

/// Pages nobody used for a while (and that play nothing) let go of their memory (REST); looked at every few minutes, only while there are any.
fn rest(app: &AppHandle) {
    static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::SeqCst;
    if ON.swap(true, SeqCst) { return }
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(REST / 6);
        let old: Vec<String> = app.state::<Web>().tabs.lock().unwrap().iter_mut()
            .filter(|(_, t)| t.view != 0 && t.place.is_none() && t.holder.is_empty() && (!t.loud || t.muted) && t.used.is_none_or(|u| u.elapsed() > REST))
            .map(|(k, t)| { t.view = 0; k.clone() }).collect();
        for tid in old { close(&app, &tid); }
        if app.state::<Web>().tabs.lock().unwrap().values().all(|t| t.view == 0) { ON.store(false, SeqCst); return }
    });
}

// ── opening a page ──

fn has_view(app: &AppHandle, tid: &str) -> bool {
    app.state::<Web>().tab(tid, |t| t.view != 0)
}

/// Opens an address and waits until it is there to be read: loaded, or drawn and still fetching this or that. Err: in words.
fn load(app: &AppHandle, tid: &str, url: &str) -> Result<(), String> {
    let asked = web_url(url).ok_or(NO_PAGE)?;
    let before = app.state::<Web>().tab(tid, |t| { t.url = asked.to_string(); t.title.clear(); t.failed.clear(); t.loading = true; t.used = Some(Instant::now()); t.pages });
    tell(app, tid);
    if has_view(app, tid) {
        let u = asked.to_string();
        with(app, tid, move |w| w.load_url(&u).map_err(|e| e.to_string()))??;
    } else {
        make(app, tid, asked.as_str()).inspect_err(|e| { app.state::<Web>().tab(tid, |t| { t.loading = false; t.failed = e.clone(); }); tell(app, tid); })?;
    }
    arrived(app, tid, before, asked.as_str())
}

/// Until the page begun after `before` is there.
fn arrived(app: &AppHandle, tid: &str, before: u64, url: &str) -> Result<(), String> {
    let from = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let now = with(app, tid, os::now)?;
        let (pages, lost) = app.state::<Web>().tab(tid, |t| (t.pages, t.lost > before && t.lost == t.pages));
        if !now.loading && from.elapsed() > Duration::from_millis(150) {
            // (the same page at another place of it begins none)
            if !lost && (pages > before || now.url.split('#').next() == url.split('#').next() && pages > 0) { break }
            let host = host_of(url);
            let why = if is_local(&host) { format!("Nothing answers at {host}. Is its server running?") } else { format!("{host} could not be reached.") };
            app.state::<Web>().tab(tid, |t| { t.loading = false; t.failed = why.clone(); t.url = url.to_string(); been(&mut t.been, url, "", &why); });
            tell(app, tid);
            return Err(why);
        }
        // a page that never ends loading (a stream, a slow advertisement) is there once it is drawn
        if pages > before && from.elapsed() > Duration::from_secs(6) && ask(app, tid, "return document.readyState !== \"loading\";", Duration::from_secs(2)).is_ok_and(|r| r == true) { break }
        if from.elapsed() > Duration::from_secs(25) { return Err(format!("{} takes too long to answer.", host_of(url))) }
    }
    look_again(app, tid);
    is_there(app, tid);
    Ok(())
}

/// The page has come to rest after something was done on it, on whatever page it is now. `more`: something else follows.
fn settle(app: &AppHandle, tid: &str, before: u64, more: bool) -> Result<(), String> {
    let (quiet, most) = if more { (70, 900) } else { (220, 2500) };
    for _ in 0..3 {
        let r = ask(app, tid, &format!("const r = await T.settle({quiet}, {most}); T.mine = 0; return r;"), Duration::from_secs(8));
        let now = with(app, tid, os::now)?;
        if now.loading || r.is_err() {
            let url = now.url;
            // (a load that leads nowhere, a download for one, leaves the page as it was)
            let _ = arrived(app, tid, if now.loading { app.state::<Web>().tab(tid, |t| t.pages) } else { before }, &url);
            continue;
        }
        break;
    }
    look_again(app, tid);
    Ok(())
}

/// A page just opened that says it is still loading (its frame is there, what it is for is not): until something comes.
fn filled(app: &AppHandle, tid: &str) {
    let _ = ask(app, tid, "const has = () => document.body.innerText.length, was = has(), from = performance.now(); while (T.waiting() && has() < was + 60 && performance.now() - from < 4000) { await T.change(1500); await T.settle(150, 900); } return true;", Duration::from_secs(8));
}

// ── the window's side ──

/// What the window asks of a conversation's page (lib/browser.ts).
#[tauri::command]
pub async fn browser(app: AppHandle, tid: String, msg: Value) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || from_window(&app, &tid, &msg)).await.map_err(|e| e.to_string())?
}

pub fn from_window(app: &AppHandle, tid: &str, m: &Value) -> Result<(), String> {
    let web = app.state::<Web>();
    let text = |k: &str| m[k].as_str().unwrap_or_default().to_string();
    // a hand of the user's on a page the agent works on takes it over
    let mine = || if web.tab(tid, |t| t.holder == "agent") { hold(app, tid, "taken", "") };
    match m["do"].as_str().unwrap_or_default() {
        "state" => {
            tell(app, tid);
            if web.tab(tid, |t| t.url.is_empty()) {
                let found = servers();
                web.tab(tid, |t| t.servers = found);
                tell(app, tid);
            }
        }
        // (each comes on a thread of its own: one that was overtaken is no news)
        "place" => {
            let n = m["n"].as_u64().unwrap_or(0);
            if n > 0 && web.tab(tid, |t| if n < t.said { true } else { t.said = n; false }) { return Ok(()) }
            return place(app, tid, &m["box"]);
        }
        "go" => { web_url(&text("url")).ok_or(NO_PAGE)?; mine(); let _ = load(app, tid, &text("url")); }
        "reload" => {
            mine();
            let (url, loading, failed) = web.tab(tid, |t| (t.url.clone(), t.loading, !t.failed.is_empty()));
            if loading { with(app, tid, |w| os::step(w, "stop"))?; look_again(app, tid); }
            else if failed || !has_view(app, tid) { let _ = load(app, tid, &url); }
            else { with(app, tid, |w| w.reload().map_err(|e| e.to_string()))??; }
        }
        w @ ("back" | "forward") => { mine(); let w = w.to_string(); with(app, tid, move |v| os::step(v, &w))?; }
        "size" => { web.tab(tid, |t| t.size = text("size")); tell(app, tid); if web.tab(tid, |t| t.place.is_none()) { lay(app, tid); } }
        "pick" => {
            let on = m["on"] == true;
            ask(app, tid, &format!("return T.pick({on});"), Duration::from_secs(3))?;
            web.tab(tid, |t| t.picking = on);
            tell(app, tid);
        }
        "unpick" => { let id = text("id"); web.tab(tid, |t| if id.is_empty() { t.picks.clear() } else { t.picks.retain(|p| p["id"] != id.as_str()) }); tell(app, tid); }
        "take" => mine(),
        "mute" => { let on = m["on"] == true; web.tab(tid, |t| t.muted = on); lay(app, tid); tell(app, tid); }
        "give" => if web.tab(tid, |t| t.holder == "taken") { hold(app, tid, "agent", "Looking at the page again") },
        "keys" => { let a = app.clone(); with(app, tid, move |w| if let Some(main) = a.get_webview_window("main") { os::keyboard(w, os::window(&main)) })?; }
        "outside" => return super::open_link(web.tab(tid, |t| t.url.clone())),
        "site" => {
            let (host, may) = (text("host"), text("may"));
            if may == "forget" { return forget(app, tid, &host) }
            keep(|v| v["sites"][&host]["may"] = json!(if may == "always" { "always" } else { "ask" }));
            tell(app, tid);
        }
        other => return Err(format!("the browser has no “{other}”")),
    }
    Ok(())
}

fn forget(app: &AppHandle, tid: &str, host: &str) -> Result<(), String> {
    // (allowed as "a.example", opened as "www.a.example")
    let its = |url: &str| site_of(url) == host.strip_prefix("www.").unwrap_or(host);
    keep(|v| { if let Some(s) = v["sites"].as_object_mut() { s.remove(host); } if let Some(l) = v["lately"].as_array_mut() { l.retain(|p| !its(p["url"].as_str().unwrap_or_default())); } });
    app.state::<Web>().tabs.lock().unwrap().values_mut().for_each(|t| t.been.retain(|b| !its(&b.url)));
    // (the store is reached through a page: one is made for it if none is open)
    if !has_view(app, tid) { make(app, tid, "about:blank")?; }
    let (tx, rx) = mpsc::channel();
    // (Edge keeps a page's storage by its whole address, port and all; the others by its name)
    let h = if cfg!(windows) { host } else { host.split(':').next().unwrap_or(host) }.to_string();
    with(app, tid, move |w| os::forget(w, &h, tx))?;
    let _ = rx.recv_timeout(Duration::from_secs(10));
    if host_of(&app.state::<Web>().tab(tid, |t| t.url.clone())) == host { let _ = with(app, tid, |w| w.reload().map_err(|e| e.to_string())); }
    tell(app, tid);
    Ok(())
}

/// Where the window shows the page now, or that it does not. Under something of the window's (`covered`) a picture of the
/// page is shown in the frame first (`tazuna-browser-still`) and the view goes then; the other way round when it is free again.
fn place(app: &AppHandle, tid: &str, b: &Value) -> Result<(), String> {
    let n = |k: &str| b[k].as_f64().unwrap_or(0.);
    let new = b.is_object().then(|| Place { x: n("x"), y: n("y"), w: n("w").max(1.), h: n("h").max(1.), r: n("r"), zoom: if n("zoom") > 0. { n("zoom") } else { 1. }, covered: b["covered"] == true });
    let web = app.state::<Web>();
    let (was, still, url) = web.tab(tid, |t| { t.used = Some(Instant::now()); (std::mem::replace(&mut t.place, new), t.still, t.url.clone()) });
    if new.is_some() && !url.is_empty() && !has_view(app, tid) && web.tab(tid, |t| t.failed.is_empty() && !t.loading) {
        web.tab(tid, |t| t.loading = true);
        return load(app, tid, &url);
    }
    if !has_view(app, tid) { return Ok(()) }
    let mut said = Ok(());
    match new {
        Some(p) if p.covered && !still => {
            // (as it lies now: the picture is of the page in its frame)
            if was.is_none_or(|w| (w.w, w.h) != (p.w, p.h)) { lay(app, tid); }
            // (a window that is resized says it many times over: one picture is on its way, and looks at the size itself)
            if !web.tab(tid, |t| std::mem::replace(&mut t.drawing, true)) {
                // (and again where it was free and covered anew just now, by who saw one on its way)
                while {
                    said = cover(app, tid);
                    web.tab(tid, |t| { t.drawing = said.is_ok() && !t.still && t.place.is_some_and(|p| p.covered); t.drawing })
                } {}
            }
        }
        Some(p) if p.covered => {}
        _ if still => {
            web.tab(tid, |t| t.still = false);
            lay(app, tid);
            std::thread::sleep(Duration::from_millis(60));
            let _ = app.emit_to("main", "tazuna-browser-still", json!({"tid": tid, "src": null}));
        }
        _ => {}
    }
    lay(app, tid);
    said
}

/// A picture of the page into its frame, and the page away from under what covers it.
fn cover(app: &AppHandle, tid: &str) -> Result<(), String> {
    let web = app.state::<Web>();
    let size = || web.tab(tid, |t| t.place.filter(|p| p.covered).map(|p| (p.w, p.h)));
    let Some(mut now) = size() else { return Ok(()) };
    let mut shot = picture(app, tid, None, 2., true)?;
    // (its frame got another size meanwhile: once more, and what a drag still changes after that is not run after)
    for _ in 0..2 {
        let Some(s) = size().filter(|s| *s != now) else { break };
        now = s;
        shot = picture(app, tid, None, 2., true)?;
    }
    if size().is_none() { return Ok(()) }
    let _ = app.emit_to("main", "tazuna-browser-still", json!({"tid": tid, "src": format!("data:image/jpeg;base64,{}", super::base64(&shot.bytes))}));
    std::thread::sleep(Duration::from_millis(50));
    // (free again meanwhile: who said so found no picture to take away)
    if !web.tab(tid, |t| { t.still = t.place.is_some_and(|p| p.covered); t.still }) {
        let _ = app.emit_to("main", "tazuna-browser-still", json!({"tid": tid, "src": null}));
    }
    renew(app, tid);
    Ok(())
}

/// The picture that stands for a page shows what the agent does there: a new one twice a second while it works, and a last one
/// when it is done. (Taken once, it stood for as long as a notice lay on the page: the steps said "clicked", and nothing was
/// seen to happen, 2027-01-01.) Each holds the page's animations for a moment, so no more than a tenth of the time goes into
/// them, and none comes between the agent's own.
fn renew(app: &AppHandle, tid: &str) {
    let works = |t: &Tab| t.still && t.holder == "agent";
    if !app.state::<Web>().tab(tid, |t| works(t) && !std::mem::replace(&mut t.renews, true)) { return }
    let (app, tid) = (app.clone(), tid.to_string());
    std::thread::spawn(move || {
        let (web, mut last, mut pause) = (app.state::<Web>(), vec![], Duration::from_millis(500));
        loop {
            std::thread::sleep(pause);
            let (on, still, looks) = web.tab(&tid, |t| (works(t), t.still, t.looks));
            if still && !looks {
                let from = Instant::now();
                if let Some(shot) = picture(&app, &tid, None, 2., true).ok().filter(|s| s.bytes != last) {
                    let _ = app.emit_to("main", "tazuna-browser-still", json!({"tid": tid, "src": format!("data:image/jpeg;base64,{}", super::base64(&shot.bytes))}));
                    last = shot.bytes;
                    // (the page is back meanwhile: as in `cover`)
                    if !web.tab(&tid, |t| t.still) { let _ = app.emit_to("main", "tazuna-browser-still", json!({"tid": tid, "src": null})); }
                }
                pause = Duration::from_millis(500).max(from.elapsed() * 9);
            }
            // (the last one is taken: the page may sleep now, `lay`. Unless the agent has begun again meanwhile)
            if !on && !web.tab(&tid, |t| { t.renews = works(t); t.renews }) { return lay(&app, &tid) }
        }
    });
}

/// One at a time: of two at once Edge puts back after the second what the first had changed for itself, and the page stayed
/// twice as large, cut off on its right (a user's window on Windows, 2026-12-31).
fn picture(app: &AppHandle, tid: &str, part: Option<[f64; 4]>, scale: f64, light: bool) -> Result<Shot, String> {
    let one = app.state::<Web>().tab(tid, |t| t.one.clone());
    let _one = one.lock().unwrap_or_else(|e| e.into_inner());
    let laid = || app.state::<Web>().tab(tid, |t| t.laid);
    let before = laid();
    let shot = drawn(app, tid, part, scale, light);
    if laid() != before { let _ = with(app, tid, os::settle); }
    shot
}

fn drawn(app: &AppHandle, tid: &str, part: Option<[f64; 4]>, scale: f64, light: bool) -> Result<Shot, String> {
    let (tx, rx) = mpsc::channel();
    let held = ask(app, tid, "return T.hold(true);", Duration::from_secs(2)).is_ok_and(|n| n != 0);
    with(app, tid, move |w| os::picture(w, part, scale, light, tx))?;
    let shot = rx.recv_timeout(Duration::from_secs(10));
    if held { let _ = ask(app, tid, "return T.hold(false);", Duration::from_secs(2)); }
    shot.map_err(|_| "the page could not be drawn".to_string())?
}

/// Whether the keyboard is in a conversation's page: ⌘W closes the page's tab then, not the conversation (`window_key`
/// elsewhere).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn has_keyboard() -> bool {
    VIEWS.with(|v| v.borrow().values().any(|w| os::has_keyboard(w)))
}

/// What WebKit says of each page's sound, for the checks: 1 is none of it heard.
#[cfg(all(feature = "probe", target_os = "macos"))]
pub fn silent() -> Vec<isize> {
    VIEWS.with(|v| v.borrow().values().map(|w| os::heard_state(w)).collect())
}

// ── the agent's side ──

/// A `browse` line of the core's ({"type":"browse","id":n,"do":{…}}): done in a thread of its own, answered with `browsed`.
pub fn from_core(app: &AppHandle, tid: &str, m: &Value) {
    let (app, tid, id, m) = (app.clone(), tid.to_string(), m["id"].clone(), m["do"].clone());
    std::thread::spawn(move || {
        let answer = act(&app, &tid, &m).unwrap_or_else(|e| json!({"error": e}));
        let _ = super::write(&app.state::<super::Core>(), &tid, json!({"op": "browsed", "id": id, "answer": answer}));
    });
}

/// While the user has the page the agent waits; true: it was given back meanwhile. Err: the turn is over.
fn turn(app: &AppHandle, tid: &str, run: u64) -> Result<bool, String> {
    let web = app.state::<Web>();
    let mut waited = false;
    loop {
        let (holder, now) = web.tab(tid, |t| (t.holder, t.run));
        if now != run { return Err("stopped".into()) }
        if holder != "taken" { return Ok(waited) }
        waited = true;
        std::thread::sleep(Duration::from_millis(80));
    }
}

pub fn act(app: &AppHandle, tid: &str, m: &Value) -> Result<Value, String> {
    let web = app.state::<Web>();
    let what = m["do"].as_str().unwrap_or_default();
    let run = web.tab(tid, |t| t.run);
    match what {
        // the reply is over (or stopped): the page is the user's again, and whatever still waits ends
        "end" => {
            let followed = web.tab(tid, |t| { t.run += 1; t.listens = None; std::mem::take(&mut t.follows) });
            hold(app, tid, "", "");
            if followed && has_view(app, tid) {
                let _ = with(app, tid, |w| os::follow(w, None, || ()));
                let _ = ears(app, tid, "await S.ask(\"end\");", Duration::from_secs(2));
            }
            if has_view(app, tid) { let _ = ask(app, tid, "return T.leave();", Duration::from_secs(2)); lay(app, tid); }
            return Ok(json!({}));
        }
        "allow" => { let h = m["host"].as_str().unwrap_or_default().to_string(); keep(|v| v["sites"][&h]["may"] = json!("always")); tell(app, tid); return Ok(json!({})); }
        // (before a page is opened: it is to have it from its start)
        "listen" if m["ahead"] == true => return follow(app, tid).map(|_| json!({})),
        "where" => return Ok(web.tab(tid, |t| json!({"url": t.url, "title": t.title, "open": t.view != 0, "size": t.size}))),
        _ => {}
    }
    let given = turn(app, tid, run)?;
    let doing = m["doing"].as_str().unwrap_or_default();
    if what == "open" && web.tab(tid, |t| t.view == 0) { let _ = app.emit_to("main", "tazuna-browser-open", tid); }
    if !matches!(what, "find" | "mark" | "login") { hold(app, tid, "agent", doing); }
    if what != "open" && !has_view(app, tid) {
        // (closed after a long rest: the same page again)
        let url = web.tab(tid, |t| t.url.clone());
        if url.is_empty() { return Err("no page is open: open one first".into()) }
        load(app, tid, &url)?;
    }
    lay(app, tid);
    renew(app, tid);
    if what == "look" { web.tab(tid, |t| t.looks = true); }
    let said = done(app, tid, what, m, run);
    if what == "look" { web.tab(tid, |t| t.looks = false); }
    let mut said = said?;
    if said.is_object() {
        web.tab(tid, |t| {
            t.used = Some(Instant::now());
            said["url"] = json!(t.url);
            said["title"] = json!(t.title);
            if let Some(q) = t.asked.take() { said["asked"] = q; }
            if let Some(f) = t.saved.take() { said["saved"] = json!(f); }
        });
        if given || web.tab(tid, |t| t.holder == "taken") { said["given"] = json!(true); }
    }
    Ok(said)
}

const SOON: Duration = Duration::from_secs(5);

fn done(app: &AppHandle, tid: &str, what: &str, m: &Value, run: u64) -> Result<Value, String> {
    let web = app.state::<Web>();
    let on = || m["on"].as_u64().or_else(|| m["on"].as_str().and_then(|s| s.trim().parse().ok()));
    let text = m["text"].as_str().unwrap_or_default();
    let more = m["more"] == true;
    let before = web.tab(tid, |t| { t.asked = None; t.yes = m["yes"] == true; t.pages });
    let seen = web.tab(tid, |t| t.place.is_some() && !t.still);
    let gone = || "that number is not on the page any more: read it again".to_string();
    match what {
        "open" => {
            // (the core asks about the site as it reads the address: where this reads another one, nothing is opened)
            let to = host_of(m["url"].as_str().unwrap_or_default());
            if m["host"].as_str().is_some_and(|h| h != to) { return Err(if to.is_empty() { NO_PAGE.into() } else { format!("that address leads to {to}: open it by that name") }) }
            load(app, tid, m["url"].as_str().unwrap_or_default())?; let _ = settle(app, tid, before + 1, more); filled(app, tid); Ok(json!({})) }
        "read" => { let mut r = ask(app, tid, READ, Duration::from_secs(15)); if r.as_ref().is_err_and(|e| e == "gone") { settle(app, tid, before, false)?; r = ask(app, tid, READ, Duration::from_secs(15)); } r }
        "find" if m["focus"] == true => ask(app, tid, "return T.focus();", SOON),
        "find" => ask(app, tid, &format!("return T.find({});", on().ok_or_else(gone)?), SOON),
        "under" => {
            let n = |i: usize| m["at"][i].as_f64().unwrap_or(-1.);
            let r = ask(app, tid, &format!("return await T.under({}, {}, {});", on().unwrap_or(0), n(0), n(1)), SOON)?;
            if r["gone"] == true { return Err(gone()) }
            if r["none"] == true { return Err("\"at\" is a point of a picture: look at it first".into()) }
            if r["out"] == true { return Err("nothing is at that point of the page".into()) }
            Ok(r)
        }
        "click" | "type" => {
            if what == "click" || on().is_some() {
                let k = on().ok_or_else(gone)?;
                // (one point of it, from its own corner on: `under`)
                let to = m["to"].as_array().map_or("null".to_string(), |t| json!(t).to_string());
                let f = ask(app, tid, &format!("const f = T.find({k}); const e = T.el({k}); if (e?.localName === \"select\") f.options = [...e.options].slice(0, 60).map((o) => o.text.trim()); return f;"), SOON)?;
                if f["gone"] == true { return Err(gone()) }
                if f["type"] == "password" && what == "type" { return Err("a password is the user's to type: use login".into()) }
                if f["type"] == "file" { return Err("a file is chosen here: the user has to do that".into()) }
                if f["tag"] == "select" {
                    if what == "click" { return Ok(json!({"name": f["name"], "options": f["options"]})) }
                    let r = ask(app, tid, &format!("T.mine = 1; return T.choose({k}, {});", json!(text)), SOON)?;
                    if r["none"].is_array() { return Err(format!("it has no “{text}”, but: {}", r["none"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))) }
                    settle(app, tid, before, more)?;
                    return Ok(json!({"name": f["name"], "chose": r["chose"]}));
                }
                // a drop-down made of boxes: opened, and the entry with these words pressed
                if what == "type" && matches!(f["role"].as_str(), Some("combobox" | "listbox")) && !matches!(f["tag"].as_str(), Some("input" | "textarea")) && f["edits"] != true {
                    let entry = |t: &str| ask(app, tid, &format!("return T.entry({});", json!(t)), SOON);
                    let mut e = entry(text)?;
                    if e["on"].is_null() {
                        act(app, tid, &json!({"do": "click", "on": k, "more": true}))?;
                        ask(app, tid, "await T.settle(80, 700); return true;", SOON)?;
                        e = entry(text)?;
                    }
                    let Some(o) = e["on"].as_u64() else {
                        return Err(format!("it has no “{text}”, but: {}", e["none"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")))
                    };
                    let r = act(app, tid, &json!({"do": "click", "on": o, "more": more}))?;
                    return Ok(json!({"name": f["name"], "chose": r["name"]}));
                }
                let at = ask(app, tid, &format!("T.mine = 1; const r = await T.at({k}, {}, {to}); if (r.px != null && !r.covered && {seen}) await T.go(r, {more}); return r;", seen && !more), SOON)?;
                if at["gone"] == true { return Err(gone()) }
                if f["off"] == true { return Err(format!("“{}” is switched off on the page right now", f["name"].as_str().unwrap_or_default())) }
                if at["covered"].is_string() && what == "click" { return Err(format!("“{}” is covered: {}", f["name"].as_str().unwrap_or_default(), at["covered"].as_str().unwrap_or_default())) }
                turn(app, tid, run)?;
                // (measured again: the page may have moved under the pointer)
                let at = ask(app, tid, &format!("const r = await T.at({k}, false, {to}); if ({seen}) T.press(); T.arm(T.el({k})); return r;"), SOON)?;
                if at["gone"] == true { return Err(gone()) }
                let (x, y) = (at["px"].as_f64().unwrap_or(0.), at["py"].as_f64().unwrap_or(0.));
                if what == "click" {
                    let times = if m["twice"] == true { 2 } else { 1 };
                    with(app, tid, move |w| os::press(w, x, y, times))?;
                    let leads = ask(app, tid, "return await T.landed;", SOON).is_ok_and(|r| r == true);
                    settle(app, tid, before, more)?;
                    // (a link to a page or a file, and nothing of it has begun: soon)
                    let begun = || with(app, tid, os::now).is_ok_and(|n| n.loading) || web.tab(tid, |t| t.pages != before || t.saved.is_some());
                    if leads && !begun() {
                        let from = Instant::now();
                        while !begun() && from.elapsed() < Duration::from_millis(1500) { std::thread::sleep(Duration::from_millis(40)); }
                        settle(app, tid, before, more)?;
                    }
                    return Ok(json!({"name": f["name"]}));
                }
                with(app, tid, move |w| os::press(w, x, y, 1))?;
                ask(app, tid, "await T.landed; await T.settle(40, 300); return true;", SOON)?;
                ask(app, tid, &format!("const e = T.el({k}); if (!e) return false; const own = document.activeElement; return T.ready(e.contains(own) && own !== document.body && !e.isContentEditable ? own : e);"), SOON)?;
            }
            if ask(app, tid, "return T.own()?.type === \"password\";", SOON)? == true { return Err("a password is the user's to type: use login".into()) }
            let t = text.to_string();
            with(app, tid, move |w| os::insert(w, &t))?;
            let k = on().map_or("null".into(), |k| k.to_string());
            // where the keyboard's way did not reach it, the page's own way (a field that takes no typing at all says so)
            let said = ask(app, tid, &format!("await T.settle(40, 400); const own = document.activeElement?.shadowRoot?.activeElement ?? document.activeElement, e = (own && own !== document.body ? own : T.el({k})); if (!e || T.blind(e)) return {{ blind: true }}; const want = {}; if (\"value\" in e && T.value(e) !== want && !T.value(e).includes(want)) {{ Object.getOwnPropertyDescriptor(Object.getPrototypeOf(e), \"value\")?.set?.call(e, want); e.dispatchEvent(new InputEvent(\"input\", {{ bubbles: true, data: want, inputType: \"insertText\" }})); }} return {{ value: T.value(e).slice(0, 400), name: T.name(e, 60) }};", json!(text)), SOON)?;
            if m["enter"] == true { with(app, tid, |w| os::key(w, "Enter", &[]))??; }
            settle(app, tid, before, more)?;
            Ok(json!({"name": said["name"], "value": said["value"], "blind": said["blind"]}))
        }
        "key" => {
            let (mods, key) = text.rsplit_once('+').filter(|(_, k)| !k.is_empty()).map_or((vec![], text), |(m, k)| (m.split('+').map(|m| m.trim().to_ascii_lowercase()).collect(), k));
            let (mods, key): (Vec<String>, String) = (mods, key.to_string());
            ask(app, tid, "T.mine = 1; return true;", SOON)?;
            for _ in 0..m["times"].as_u64().unwrap_or(1).clamp(1, 50) {
                let (mods, key) = (mods.clone(), key.clone());
                with(app, tid, move |w| os::key(w, &key, &mods.iter().map(String::as_str).collect::<Vec<_>>()))??;
            }
            settle(app, tid, before, more)?;
            Ok(json!({}))
        }
        "scroll" => {
            let js = match (on(), text) {
                (k, "down" | "up" | "top" | "bottom") => format!("return T.scroll({}, {});", json!(text), json!(k)),
                (Some(k), _) => format!("const r = await T.at({k}, {seen}); return !r.gone;"),
                _ => format!("return T.words({});", json!(text)),
            };
            let r = ask(app, tid, &js, SOON)?;
            if r == false { return Err(on().map_or_else(|| format!("“{text}” is not on the page"), |_| gone())) }
            // (a list that loads more at its end is given the time to)
            if r["end"] == true && !more { let _ = ask(app, tid, "return T.settle(420, 2500);", Duration::from_secs(4)); }
            settle(app, tid, before, more)?;
            Ok(json!({"end": r["end"] == true, "high": r["high"], "room": r["room"]}))
        }
        "around" => ask(app, tid, &format!("return {{ on: T.around({}) }};", json!(text)), SOON),
        "look" => look(app, tid, on(), m),
        "size" => {
            if !SIZES.iter().any(|s| s.0 == text) { return Err("a size is phone, tablet, desktop or fit".into()) }
            web.tab(tid, |t| t.size = text.to_string());
            tell(app, tid);
            if web.tab(tid, |t| t.place.is_none()) { lay(app, tid); }
            std::thread::sleep(Duration::from_millis(if seen { 260 } else { 30 }));
            settle(app, tid, before, more)?;
            let (w, h) = with(app, tid, |w| os::now(w).size)?;
            Ok(json!({"size": [w.round(), h.round()]}))
        }
        "back" => { with(app, tid, |w| os::step(w, "back"))?; std::thread::sleep(Duration::from_millis(60)); settle(app, tid, before, more)?; Ok(json!({})) }
        // (until something comes, at the end of a list that loads as one scrolls)
        "wait" if m["change"].is_u64() => { ask(app, tid, &format!("await T.change({}); await T.settle(70, 900); return true;", m["change"].as_u64().unwrap_or(700).min(5000)), Duration::from_secs(8))?; Ok(json!({})) }
        "wait" => {
            let most = Duration::from_millis(m["ms"].as_u64().unwrap_or(10_000).min(30_000));
            let from = Instant::now();
            while from.elapsed() < most {
                turn(app, tid, run)?;
                if !text.is_empty() && ask(app, tid, &format!("return document.body.innerText.toLowerCase().includes({}.toLowerCase());", json!(text)), SOON).is_ok_and(|r| r == true) { return Ok(json!({})) }
                std::thread::sleep(Duration::from_millis(200).min(most.saturating_sub(from.elapsed())));
            }
            if text.is_empty() { Ok(json!({})) } else { Err(format!("“{text}” did not appear")) }
        }
        "design" => { let el = on().map_or("null".to_string(), |k| format!("T.el({k})")); ask(app, tid, &DESIGN.replacen("$el", &el, 1), Duration::from_secs(20)).map(|t| json!({"design": t})) }
        "listen" => listen(app, tid),
        "heard" => heard(app, tid, m, run),
        "hosts" => hosts(app, tid, m),
        "files" => files(app, tid, m),
        // a question about a place on the page: it is marked there, and a picture of it goes along: for a window that does not
        // show the page, and for a phone
        "mark" => {
            let Some(k) = on() else { let _ = ask(app, tid, "return T.mark(null);", SOON); hold(app, tid, "agent", ""); return Ok(json!({})) };
            hold(app, tid, "asks", "");
            let at = ask(app, tid, &format!("return await T.mark({k}, {});", m["to"]), SOON)?;
            if at == false { return Err(gone()) }
            let (w, h) = with(app, tid, |w| os::now(w).size)?;
            let (n, wide, high) = (|k: &str| at[k].as_f64().unwrap_or(0.), 460f64.min(w), 260f64.min(h));
            let part = [(n("x") + n("w") / 2. - wide / 2.).clamp(0., w - wide), (n("y") + n("h") / 2. - high / 2.).clamp(0., h - high), wide, high];
            Ok(json!({"shot": format!("data:image/jpeg;base64,{}", super::base64(&picture(app, tid, Some(part), 1.6, true)?.bytes))}))
        }
        "login" => login(app, tid, run),
        other => Err(format!("the browser has no “{other}”")),
    }
}

/// About what a page as a whole may cost a model that sees: a megapixel, some 1,300 tokens on Claude, however large it is.
const PIXELS: f64 = 1.0e6;

/// The page as a picture, or one thing on it; several over a time (`times`, `over` ms) share the same room.
fn look(app: &AppHandle, tid: &str, on: Option<u64>, m: &Value) -> Result<Value, String> {
    let (w, h) = with(app, tid, |w| os::now(w).size)?;
    let part = match on {
        None => None,
        Some(k) => {
            let r = ask(app, tid, &format!("return await T.at({k}, false);"), SOON)?;
            if r["gone"] == true { return Err("that number is not on the page any more: read it again".into()) }
            let n = |k: &str| r[k].as_f64().unwrap_or(0.);
            let (x, y) = ((n("x") - 12.).max(0.), (n("y") - 12.).max(0.));
            Some([x, y, (n("x") + n("w") + 12.).min(w) - x, (n("y") + n("h") + 12.).min(h) - y]).filter(|p| p[2] > 4. && p[3] > 4.)
        }
    };
    let times = m["times"].as_u64().unwrap_or(1).clamp(1, 9);
    let every = Duration::from_millis(m["over"].as_u64().unwrap_or(900).min(20_000)) / times.saturating_sub(1).max(1) as u32;
    let (pw, ph) = part.map_or((w, h), |p| (p[2], p[3]));
    // (no longer than a model takes a picture without making it smaller: a point of it is one of the page's, `under`)
    let scale = (PIXELS / times as f64 / (pw * ph)).sqrt().min(2.).min(1568. / pw.max(ph));
    // (its own pointer is not part of the page)
    let _ = ask(app, tid, "return T.show(false);", SOON);
    let (mut all, from) = (vec![], Instant::now());
    for n in 0..times as u32 {
        std::thread::sleep((every * n).saturating_sub(from.elapsed()));
        let at = from.elapsed().as_millis() as u64;
        match picture(app, tid, part, scale, false) {
            Ok(s) => all.push(json!({"at": at, "png": super::base64(&s.bytes), "size": s.size})),
            Err(e) => { let _ = ask(app, tid, "return T.show(true);", SOON); return Err(e) }
        }
    }
    let _ = ask(app, tid, "return T.show(true);", SOON);
    // (as large as it came out: some engines draw no more than the screen has)
    let drawn = all.last().and_then(|p| p["size"][0].as_f64()).unwrap_or(pw * scale);
    let whole = ask(app, tid, &format!("T.looked({}, {}, {}, {}); const h = document.documentElement; return [h.scrollWidth, h.scrollHeight];", on.unwrap_or(0), part.map_or(0., |p| p[0]), part.map_or(0., |p| p[1]), drawn / pw), SOON).unwrap_or_default();
    Ok(json!({"pictures": all, "page": [w.round(), h.round()], "whole": whole}))
}

/// The user signs in: over when the place for a password is gone and the page has moved on from its sign-in, or the core asks
/// for something else (the user said so).
fn login(app: &AppHandle, tid: &str, run: u64) -> Result<Value, String> {
    hold(app, tid, "login", "");
    app.state::<Web>().tab(tid, |t| t.signed = true);
    let web = app.state::<Web>();
    let mut quiet: Option<Instant> = None;
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let (holder, now, url) = web.tab(tid, |t| (t.holder, t.run, t.url.clone()));
        if now != run { return Err("stopped".into()) }
        if holder != "login" { return Ok(json!({"in": "said"})) }
        let inside = ask(app, tid, "const s = [...document.querySelectorAll(\"input[type=password], input[autocomplete=one-time-code]\")].some((e) => e.checkVisibility()); return { form: s, ready: document.readyState !== \"loading\" };", SOON)
            .is_ok_and(|r| r["form"] == false && r["ready"] == true) && !signing(&url) && !web.tab(tid, |t| t.loading);
        if !inside { quiet = None; continue }
        if quiet.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(1100) {
            let host = host_of(&url);
            if !is_local(&host) { keep(|v| v["sites"][&host]["in"] = json!(true)); }
            tell(app, tid);
            return Ok(json!({"in": "seen"}));
        }
    }
}

/// An address that is a step of signing in.
fn signing(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    let after = u.split_once("://").map_or(u.as_str(), |(_, r)| r);
    let (host, path) = after.split_once('/').unwrap_or((after, ""));
    let path = path.split(['?', '#']).next().unwrap_or_default();
    ["accounts.", "login.", "auth.", "signin.", "sso.", "id."].iter().any(|p| host.starts_with(p))
        || path.split(['/', '.', '-', '_']).any(|p| matches!(p, "login" | "signin" | "logon" | "auth" | "oauth" | "oauth2" | "sso" | "2fa" | "mfa" | "otp" | "challenge" | "checkpoint" | "verify"))
        || ["sign-in", "sign_in", "log-in", "log_in", "two-factor", "two_factor"].iter().any(|w| path.contains(w))
}

// ── what a page plays (page/sound.js), for the agent ──

fn sound_code(key: &str, begin: bool) -> String {
    SOUND.replace("$key", key).replace("$begin", if begin { "true" } else { "false" })
}

/// From now on each page that is opened is followed from its first moment, until the reply is over. What its script is called there.
fn follow(app: &AppHandle, tid: &str) -> Result<String, String> {
    let (key, new) = app.state::<Web>().tab(tid, |t| {
        if t.ears.is_empty() {
            let mut b = [0; 12];
            let _ = rustls::crypto::ring::default_provider().secure_random.fill(&mut b);
            t.ears = b.iter().fold("tz".into(), |s, b| format!("{s}{b:02x}"));
        }
        (t.ears.clone(), !std::mem::replace(&mut t.follows, true))
    });
    if new { app.state::<Web>().tab(tid, |t| t.signed = false); }
    if new && has_view(app, tid) {
        // (some systems take it in a moment later: the next page is opened once it is there)
        let (code, (tx, rx)) = (sound_code(&key, true), mpsc::channel());
        with(app, tid, move |w| os::follow(w, Some(&code), move || { let _ = tx.send(()); }))?;
        let _ = rx.recv_timeout(Duration::from_secs(3));
    }
    Ok(key)
}

/// `body` among the page's own scripts, beside sound.js (`S`), as text; "": nothing listens there (another page by now). The
/// page's scripts have a say in all of it: no more than `most` characters are taken.
fn ears_text(app: &AppHandle, tid: &str, body: &str, most: usize, wait: Duration) -> Result<String, String> {
    let key = app.state::<Web>().tab(tid, |t| t.ears.clone());
    let r = answer(app, tid, format!("const S = window[\"{key}\"]; if (!S) return \"\"; const said = await (async () => {{ {body}\n}})(); return typeof said === \"string\" && said.length <= {most} ? said : \"\";"), true, wait)?;
    if r.len() > most * 3 { Err("the page answered with more than fits".into()) } else { Ok(r) }
}

fn ears(app: &AppHandle, tid: &str, body: &str, wait: Duration) -> Result<Value, String> {
    let r = ears_text(app, tid, &format!("return JSON.stringify((await (async () => {{ {body}\n}})()) ?? null);"), 4_000_000, wait)?;
    if r.is_empty() { Ok(Value::Null) } else { serde_json::from_str(&r).map_err(|e| e.to_string()) }
}

/// The page is listened to from here on; one opened for it already is.
fn listen(app: &AppHandle, tid: &str) -> Result<Value, String> {
    let key = follow(app, tid)?;
    said(app, tid, format!("{}\nreturn \"null\";", sound_code(&key, false)), true, SOON)?;
    if ears(app, tid, "if (!S.on) await S.ask(\"begin\"); return true;", SOON)? != true { return Err("this page does not let itself be listened to".into()) }
    app.state::<Web>().tab(tid, |t| t.listens = Some(Instant::now()));
    Ok(json!({}))
}

/// What was played since: once it is quiet, or after `most` seconds (`given`: exactly so long). The frames of the page tell
/// what they heard each for itself; here it becomes one list, by one clock.
fn heard(app: &AppHandle, tid: &str, m: &Value, run: u64) -> Result<Value, String> {
    let web = app.state::<Web>();
    let most = Duration::from_secs_f64(m["most"].as_f64().unwrap_or(8.).clamp(0.5, 60.));
    let from = Instant::now();
    let since = web.tab(tid, |t| t.listens.unwrap_or(from));
    while from.elapsed() < most {
        turn(app, tid, run)?;
        if m["given"] != true {
            // (each frame: how long it has been quiet, null: nothing was played; and how much was)
            let q = ears(app, tid, "return await S.ask(\"quiet\");", SOON).unwrap_or_default();
            let quiet = q.as_array().into_iter().flatten().filter_map(|f| f["for"].as_f64()).fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.min(b))));
            if quiet.map_or(from.elapsed() > Duration::from_secs(4), |q| q > 1200.) { break }
        }
        std::thread::sleep(Duration::from_millis(200).min(most.saturating_sub(from.elapsed())));
    }
    let secs = since.elapsed().as_secs_f64();
    let frames = ears(app, tid, "return await S.ask(\"heard\");", Duration::from_secs(40))?;
    let Some((mut r, kept)) = one_list(&frames) else { return Err("the page has moved on, and what it played is gone with it: listen again".into()) };
    r["secs"] = json!(secs);
    // (what was typed to sign in is nobody's to read, not even where it was no field)
    if web.tab(tid, |t| { t.heard = kept; t.listens = None; std::mem::take(&mut t.signed) }) { r["presses"] = json!([]); }
    Ok(r)
}

/// What the page and its frames say they played, as one list by one clock, and what each sound is called from now on. Their own
/// scripts have a say in it: only what has the right shape is taken, and so much of it.
fn one_list(frames: &Value) -> Option<(Value, Vec<Kept>)> {
    const MOST: usize = 2000;
    let frames: Vec<&Value> = frames.as_array()?.iter().filter(|f| f.is_object()).take(40).collect();
    let page = *frames.first()?;
    let zero = |f: &Value| f["zero"].as_f64().unwrap_or(0.);
    let first = frames.iter().map(|f| zero(f)).fold(f64::MAX, f64::min);
    let word = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let (mut kept, mut sounds, mut all, mut presses, mut mix) = (vec![], vec![], vec![], vec![], vec![]);
    for f in &frames {
        let (who, late) = (word(&f["who"]), zero(f) - first);
        let list = |k: &str, most: usize| f[k].as_array().into_iter().flatten().filter(|x| x.is_object()).take(most).cloned().collect::<Vec<_>>();
        let from = kept.len();
        for mut s in list("sounds", 200 - sounds.len().min(200)) {
            let id = format!("s{}", sounds.len() + 1);
            kept.push(Kept { id: id.clone(), who: who.clone(), own: word(&s["id"]), what: word(&s["what"]), url: web_url(&word(&s["url"])).map(String::from).unwrap_or_default() });
            s["id"] = json!(id);
            sounds.push(s);
        }
        for mut e in list("all", MOST - all.len().min(MOST)) {
            if let Some(k) = kept[from..].iter().find(|k| e["id"] == k.own.as_str()) { e["id"] = json!(k.id); }
            e["t"] = json!(e["t"].as_f64().unwrap_or(0.) + late);
            all.push(e);
        }
        presses.extend(f["presses"].as_array().into_iter().flatten().take(MOST - presses.len().min(MOST)).map(|p| json!([p[0].as_f64().unwrap_or(0.) + late, p[1]])));
        for (i, mut x) in list("mix", 8 - mix.len().min(8)).into_iter().enumerate() {
            let id = if mix.is_empty() { "heard".to_string() } else { format!("heard-{}", mix.len() + 1) };
            kept.push(Kept { id: id.clone(), who: who.clone(), own: format!("mix{i}"), what: id.clone(), url: String::new() });
            x["id"] = json!(id);
            mix.push(x);
        }
    }
    let at = |v: &Value, k: &str| if k.is_empty() { v[0].as_f64() } else { v[k].as_f64() }.unwrap_or(0.);
    all.sort_by(|a, b| at(a, "t").total_cmp(&at(b, "t")));
    presses.sort_by(|a, b| at(a, "").total_cmp(&at(b, "")));
    let others: Vec<String> = page["others"].as_array().into_iter().flatten().filter_map(|u| web_url(u.as_str()?)).map(String::from).take(3).collect();
    Some((json!({"sounds": sounds, "all": all, "presses": presses, "mix": mix, "late": page["late"] == true, "others": others}), kept))
}

/// The bytes of a sound that was heard. Err: in words; or the address it is to be had from, as it was told.
fn sound(app: &AppHandle, tid: &str, k: &Kept) -> Result<Vec<u8>, Result<String, String>> {
    let r = ears_text(app, tid, &format!("return await S.ask(\"bytes\", [{}, {}]);", json!(k.who), json!(k.own)), FILE_MAX / 3 * 4 + 4, Duration::from_secs(60)).unwrap_or_default();
    match r.as_str() {
        "" if !k.url.is_empty() => Err(Ok(k.url.clone())),
        "" if k.what == "a sound its script handed over" => Err(Err("the page streams it and does not hand it over as a file".into())),
        "" => Err(Err("it is gone with its page: listen again, and save it in the same call".into())),
        "-" => Err(Err("larger than 64 MB".into())),
        b => Ok(unbase64(b)),
    }
}

/// The name of a sound's file: as it was told, with the ending its bytes have. None: these bytes are no sound.
fn sound_name(k: &Kept, bytes: &[u8]) -> Option<String> {
    let at = |i: usize, w: &[u8]| bytes.get(i..i + w.len()) == Some(w);
    let ends: &[&str] = if at(0, b"OggS") { &["ogg", "oga", "opus"] } else if at(0, b"RIFF") && at(8, b"WAVE") { &["wav"] } else if at(0, b"fLaC") { &["flac"] } else if at(4, b"ftyp") { &["m4a", "mp4", "mov"] }
        else if at(0, b"FORM") && at(8, b"AIF") { &["aiff", "aif"] } else if at(0, b"\x1a\x45\xdf\xa3") { &["weba", "webm"] } else if at(0, b"ID3") || bytes.len() > 1 && bytes[0] == 255 && bytes[1] & 224 == 224 { &["mp3", "aac"] } else { return None };
    // (what its script made has no name of its own)
    let name = file_name("", std::path::Path::new(if k.what.is_empty() || k.what.starts_with("a sound ") { &k.id } else { &k.what }));
    let (stem, end) = name.rsplit_once('.').filter(|(s, e)| !s.is_empty() && (1..=5).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric())).unwrap_or((&name, ""));
    Some(if ends.contains(&end.to_ascii_lowercase().as_str()) { name.clone() } else { format!("{stem}.{}", ends[0]) })
}

// ── files a page loaded, for the project ──

const FILE_MAX: usize = 64 << 20;

/// Where files would come from, before one of them is fetched: their whole addresses, the sites of all, and the sites of those
/// the page has not loaded by itself (`new`: they learn of it only now). A sound that was heard keeps its name (s1); one a
/// script made is from nowhere.
fn hosts(app: &AppHandle, tid: &str, m: &Value) -> Result<Value, String> {
    let page = app.state::<Web>().tab(tid, |t| t.url.clone());
    let base = web_url(&page).ok_or("no page is open")?;
    let heard = |u: &str| app.state::<Web>().tab(tid, |t| t.heard.iter().find(|k| k.id == u).map(|k| k.url.clone()));
    let (names, full): (Vec<String>, Vec<String>) = m["urls"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|u| match heard(u) {
        Some(from) => (u.to_string(), from),
        None => (whole(&base, u), whole(&base, u)),
    }).unzip();
    let has = ask(app, tid, &format!("return T.loaded({});", json!(full)), SOON)?;
    let of = |all: bool| full.iter().enumerate().filter(|(i, _)| all || has[*i] != true).map(|(_, u)| host_of(u)).filter(|h| !h.is_empty()).collect::<std::collections::BTreeSet<_>>();
    Ok(json!({"urls": names, "hosts": of(true), "new": of(false)}))
}

/// An address as it stands on a page, whole ("" where it is none).
fn whole(base: &tauri::Url, u: &str) -> String {
    if u.starts_with("data:") || u.starts_with("blob:") { u.to_string() } else { base.join(u).map(|u| u.to_string()).unwrap_or_default() }
}

/// Each address fetched into `dir` (the core's, outside the project; it puts them where they belong): by tazuna itself first,
/// without the user's cookies; what the site gives only to its page, through the page.
fn files(app: &AppHandle, tid: &str, m: &Value) -> Result<Value, String> {
    let dir = PathBuf::from(m["dir"].as_str().unwrap_or_default());
    if !dir.is_absolute() || !dir.is_dir() { return Err("no folder to put them in".into()) }
    let page = app.state::<Web>().tab(tid, |t| t.url.clone());
    let base = web_url(&page).ok_or("no page is open")?;
    let (mut out, mut sum) = (vec![], 0);
    for asked in m["urls"].as_array().into_iter().flatten().filter_map(Value::as_str).take(60) {
        // (what was heard has names of its own: s1, heard)
        let heard = app.state::<Web>().tab(tid, |t| t.heard.iter().find(|k| k.id == asked).cloned());
        let got = match heard.as_ref().map(|k| sound(app, tid, k)) {
            None if recording(asked) => Err("there is no such recording (any more): listen again".into()),
            None => bring(app, tid, &base, asked),
            Some(Err(Ok(url))) => bring(app, tid, &base, &url),
            Some(Err(Err(e))) => Err(e),
            Some(Ok(b)) => Ok((b, String::new())),
        };
        let done = got.and_then(|(bytes, name)| {
            let name = match &heard { None => name, Some(k) => sound_name(k, &bytes).ok_or("what the page gave is no sound")? };
            sum += bytes.len();
            if sum > 4 * FILE_MAX { return Err("more than 256 MB in one call".into()) }
            let to = free_name(&dir, &name);
            std::fs::write(&to, &bytes).map_err(|e| e.to_string())?;
            Ok(json!({"url": asked, "path": to, "bytes": bytes.len()}))
        });
        out.push(done.unwrap_or_else(|e: String| json!({"url": asked, "error": e})));
    }
    Ok(json!({"files": out}))
}

/// heard, heard-2, s1: a name listen gives (the core's `is_recorded`), never a page's address.
fn recording(name: &str) -> bool {
    let n = |r: &str| !r.is_empty() && r.len() < 5 && r.bytes().all(|b| b.is_ascii_digit());
    name == "heard" || name.strip_prefix("heard-").is_some_and(n) || name.strip_prefix('s').is_some_and(n)
}

/// What is at an address, and the name of its file: by tazuna itself, or through the page.
fn bring(app: &AppHandle, tid: &str, base: &tauri::Url, u: &str) -> Result<(Vec<u8>, String), String> {
    let full = whole(base, u);
    let got = if full.starts_with("http") { tauri::async_runtime::block_on(fetch(&full, base.as_str())) } else { Err(String::new()) };
    let (bytes, kind) = got.or_else(|why| {
        let r = ask(app, tid, &format!("const r = await fetch({}); if (!r.ok) throw new Error(\"the site answered with an error (\" + r.status + \")\"); const b = new Uint8Array(await r.arrayBuffer()); if (b.length > {FILE_MAX}) throw new Error(\"larger than 64 MB\"); let s = \"\"; for (let i = 0; i < b.length; i += 32768) s += String.fromCharCode(...b.subarray(i, i + 32768)); return {{ type: r.headers.get(\"content-type\") ?? \"\", b64: btoa(s) }};", json!(full)), Duration::from_secs(60));
        r.map(|r| (unbase64(r["b64"].as_str().unwrap_or_default()), r["type"].as_str().unwrap_or_default().to_string())).map_err(|e| if why.is_empty() { e } else { why })
    })?;
    Ok((bytes, with_ending(&file_name(&full, &PathBuf::new()), &kind)))
}

/// An address inside this computer or its network: a page from outside may name one, tazuna does not go there for it.
fn inward(url: &tauri::Url) -> bool {
    let h = url.host_str().unwrap_or_default().trim_end_matches('.');
    let v4 = |a: std::net::Ipv4Addr| a.is_loopback() || a.is_private() || a.is_link_local() || a.is_unspecified();
    match h.trim_matches(['[', ']']).parse() {
        Ok(std::net::IpAddr::V4(a)) => v4(a),
        Ok(std::net::IpAddr::V6(a)) => a.is_loopback() || a.is_unspecified() || a.segments()[0] & 0xfe00 == 0xfc00 || a.segments()[0] & 0xffc0 == 0xfe80 || a.to_ipv4_mapped().is_some_and(v4),
        Err(_) => is_local(h) || h.ends_with(".local") || !h.contains('.'),
    }
}

async fn fetch(url: &str, page: &str) -> Result<(Vec<u8>, String), String> {
    if rustls::crypto::CryptoProvider::get_default().is_none() { let _ = rustls::crypto::ring::default_provider().install_default(); }
    let said = |e: reqwest::Error| if e.is_timeout() { "the site did not answer in time" } else { "the site could not be reached" }.to_string();
    let (near, inside) = (web_url(page).is_some_and(|p| inward(&p)), "this address is inside your own network, and the page is not");
    if !near && web_url(url).is_none_or(|u| inward(&u)) { return Err(inside.into()) }
    let steps = reqwest::redirect::Policy::custom(move |a| if a.previous().len() > 5 || !near && inward(a.url()) { a.stop() } else { a.follow() });
    let client = reqwest::Client::builder().user_agent(concat!("tazuna/", env!("CARGO_PKG_VERSION"))).redirect(steps).timeout(Duration::from_secs(60)).build().map_err(said)?;
    let mut r = client.get(url).header("referer", page).send().await.map_err(said)?;
    if !r.status().is_success() { return Err(format!("the site answered with an error ({})", r.status().as_u16())) }
    let kind = r.headers().get("content-type").and_then(|t| t.to_str().ok()).unwrap_or_default().to_string();
    let mut bytes = vec![];
    while let Some(part) = r.chunk().await.map_err(said)? {
        if bytes.len() + part.len() > FILE_MAX { return Err("larger than 64 MB".into()) }
        bytes.extend_from_slice(&part);
    }
    Ok((bytes, kind))
}

fn unbase64(s: &str) -> Vec<u8> {
    let six = |b: u8| match b { b'A'..=b'Z' => b - b'A', b'a'..=b'z' => b - b'a' + 26, b'0'..=b'9' => b - b'0' + 52, b'+' => 62, _ => 63 } as u32;
    let b: Vec<u8> = s.bytes().filter(|b| *b != b'=').collect();
    b.chunks(4).flat_map(|c| { let n = c.iter().fold(0, |n, b| n << 6 | six(*b)) << (6 * (4 - c.len())); (0..c.len().saturating_sub(1)).map(move |i| (n >> (16 - 8 * i)) as u8).collect::<Vec<_>>() }).collect()
}

/// A file's name from its address, in letters every system takes; never a path.
fn file_name(url: &str, given: &std::path::Path) -> String {
    let own = given.file_name().map(|n| n.to_string_lossy().into_owned());
    let last = own.or_else(|| web_url(url).and_then(|u| u.path_segments().and_then(|mut s| s.next_back().map(str::to_string)))).unwrap_or_default();
    let name: String = last.chars().map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') { c } else { '-' }).collect();
    let name = name.trim_matches(|c| matches!(c, '.' | ' ')).chars().rev().take(90).collect::<Vec<_>>().into_iter().rev().collect::<String>();
    if name.is_empty() { "file".into() } else { name }
}

/// A name without an ending gets its kind's.
fn with_ending(name: &str, kind: &str) -> String {
    if name.rsplit_once('.').is_some_and(|(n, e)| !n.is_empty() && (1..=5).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric())) { return name.into() }
    const ENDS: [(&str, &str); 20] = [("audio/mpeg", "mp3"), ("audio/ogg", "ogg"), ("audio/wav", "wav"), ("audio/x-wav", "wav"), ("audio/mp4", "m4a"), ("audio/webm", "weba"), ("video/mp4", "mp4"), ("video/webm", "webm"), ("image/png", "png"), ("image/jpeg", "jpg"), ("image/webp", "webp"), ("image/gif", "gif"), ("image/svg+xml", "svg"), ("image/avif", "avif"), ("font/woff2", "woff2"), ("font/woff", "woff"), ("model/gltf-binary", "glb"), ("application/json", "json"), ("text/css", "css"), ("text/javascript", "js")];
    let kind = kind.split(';').next().unwrap_or_default().trim();
    ENDS.iter().find(|(k, _)| *k == kind).map_or_else(|| name.to_string(), |(_, e)| format!("{name}.{e}"))
}

fn free_name(dir: &std::path::Path, name: &str) -> PathBuf {
    let (stem, end) = name.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map_or((name.to_string(), String::new()), |(s, e)| (s.to_string(), format!(".{e}")));
    (1..).map(|n| dir.join(if n == 1 { name.to_string() } else { format!("{stem}-{n}{end}") })).find(|p| !p.exists()).unwrap_or_else(|| dir.join(name))
}

/// The user's folder for downloads (the system's own answer first: it can have another name, or lie elsewhere).
fn downloads(app: &AppHandle) -> PathBuf {
    let all = [app.path().download_dir().ok(), Some(super::home_dir().join("Downloads"))];
    all.into_iter().flatten().find(|d| d.is_dir()).unwrap_or_else(super::home_dir)
}

// ── what runs on this computer (the empty tab's list) ──

/// Servers a page can be opened from: what listens on this computer and is somebody's project (its program's folder names
/// it), the lowest ports first.
fn servers() -> Vec<Value> {
    #[cfg(unix)]
    {
        let run = |args: &[&str]| std::process::Command::new("lsof").args(args).stderr(std::process::Stdio::null()).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let found = listening(&run(&["-nP", "-iTCP", "-sTCP:LISTEN", "-Fpcn"]));
        let home = super::home_dir();
        found.into_iter().filter_map(|(pid, program, port)| {
            let dir = run(&["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"]);
            let dir = PathBuf::from(dir.lines().find_map(|l| l.strip_prefix('n'))?);
            // (a program of the system's or an app's runs in "/" or in the home folder)
            (dir.starts_with(&home) && dir != home && !dir.starts_with(home.join("Library"))).then(|| json!({"url": format!("http://localhost:{port}/"), "what": format!("{}, {program}", dir.file_name().unwrap_or_default().to_string_lossy())}))
        }).take(6).collect()
    }
    #[cfg(not(unix))]
    Vec::new()
}

/// `lsof -Fpcn`: each process by its number and name, then what it listens on.
#[cfg_attr(not(unix), allow(dead_code))]
fn listening(said: &str) -> Vec<(u32, String, u16)> {
    let (mut pid, mut program, mut out) = (0, String::new(), Vec::<(u32, String, u16)>::new());
    for l in said.lines() {
        match l.split_at_checked(1) {
            Some(("p", n)) => pid = n.parse().unwrap_or(0),
            Some(("c", n)) => program = n.to_string(),
            Some(("n", at)) => if let Some(port) = at.rsplit(':').next().and_then(|p| p.parse().ok()) {
                if pid != 0 && port >= 1024 && !out.iter().any(|(_, _, p)| *p == port) { out.push((pid, program.clone(), port)); }
            },
            _ => {}
        }
    }
    out.sort_by_key(|(_, _, p)| *p);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_told_apart() {
        for l in ["localhost", "localhost:5173", "127.0.0.1:80", "[::1]:3000", "shop.localhost:8080"] { assert!(is_local(l), "{l}"); }
        for l in ["localhost.example", "example.com", "127.0.0.1.example.com", "10.0.0.2", ""] { assert!(!is_local(l), "{l}"); }
        assert_eq!(host_of("https://x.example:8443/a?b"), "x.example:8443");
        assert_eq!(host_of("https://x.example:443/a"), "x.example");
        // (what the core has to ask about, however it is written)
        for odd in ["https:///x.example/a", "https:\\\\x.example/a", "https:/x.example", "https://a@x.example\\@localhost/"] { assert_eq!(host_of(odd), "x.example", "{odd}"); }
        let base = web_url("http://localhost:3000/a/").unwrap();
        for (u, h) in [("/x.png", "localhost:3000"), ("//x.example/a", "x.example"), ("\\\\x.example\\a", "x.example"), ("ht\ttps://x.example/", "x.example"), ("data:,x", ""), ("blob:https://x.example/1", "")] { assert_eq!(host_of(&whole(&base, u)), h, "{u}"); }
        for no in ["file:///etc/hosts", "javascript:alert(1)", "tauri://localhost", "x", ""] { assert!(web_url(no).is_none() && host_of(no).is_empty(), "{no}"); }
        for s in ["https://accounts.example.com/v3/x", "https://a.example/login", "https://a.example/u/sign-in?next=/", "https://a.example/oauth/authorize"] { assert!(signing(s), "{s}"); }
        for s in ["https://a.example/", "https://a.example/catalogue", "https://a.example/home?from=login", "https://ideas.example/authors"] { assert!(!signing(s), "{s}"); }
    }

    #[test]
    fn each_site_opened_is_written_down_once() {
        let mut all = vec![];
        for (u, t) in [("https://www.a.example/", "A"), ("https://b.example/x?q=1", "B"), ("https://a.example/two", "A, two"), ("http://localhost:5173/", "Shop")] { assert!(been(&mut all, u, t, ""), "{u}"); }
        let row = |all: &[Been]| all.iter().map(|b| format!("{} {}{}", b.url, b.title, b.failed)).collect::<Vec<_>>();
        assert_eq!(row(&all), ["https://a.example/two A, two", "https://b.example/x?q=1 B", "http://localhost:5173/ Shop"], "in the order they came, on the page last seen");
        assert!(!been(&mut all, "https://a.example/two", "A, two", "") && !been(&mut all, "https://accounts.c.example/login", "Sign in", "") && !been(&mut all, "about:blank", "", ""), "nothing new, a sign-in, no page");
        assert!(!been(&mut all, "https://b.example/gone", "", "no answer") && been(&mut all, "https://d.example/", "", "no answer") && been(&mut all, "https://d.example/", "D", ""), "one that opened stays; one that did not may later");
        assert_eq!(row(&all)[1..], ["https://b.example/x?q=1 B", "http://localhost:5173/ Shop", "https://d.example/ D"]);
        (0..SITES).for_each(|i| { been(&mut all, &format!("https://n{i}.example/"), "", ""); });
        assert!(all.len() == SITES && all[0].url == "https://n0.example/", "the latest");
        // the page Edge shows for one that did not come is none, before the reason is written down and after
        let page = |pages, lost, failed: &str| came(&Tab { pages, lost, failed: failed.into(), ..Tab::default() });
        assert_eq!((page(0, 0, ""), page(3, 0, ""), page(3, 2, ""), page(3, 3, ""), page(3, 0, "no answer")), (true, true, true, false, false));
    }

    #[test]
    fn files_get_plain_names() {
        let n = |u: &str| file_name(u, std::path::Path::new(""));
        assert_eq!((n("https://a.example/s/theme.mp3?v=2").as_str(), n("https://a.example/").as_str(), n("https://a.example/a%2F..%2Fb").as_str()), ("theme.mp3", "file", "a-2F..-2Fb"));
        assert_eq!(file_name("https://a.example/x", std::path::Path::new("/tmp/../report.pdf")), "report.pdf");
        assert_eq!((with_ending("theme", "audio/mpeg; x=1"), with_ending("a.png", "audio/mpeg"), with_ending("a", "x/y")), ("theme.mp3".into(), "a.png".into(), "a".into()));
        let dir = std::env::temp_dir().join(format!("tz-web-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.png"), b"x").unwrap();
        assert_eq!(free_name(&dir, "a.png"), dir.join("a-2.png"));
        assert_eq!(free_name(&dir, "b"), dir.join("b"));
        std::fs::remove_dir_all(&dir).unwrap();
        for b in [&b""[..], b"f", b"fo", b"foo", b"\x00\xff\x10\x80"] { assert_eq!(unbase64(&crate::base64(b)), b); }
    }

    #[test]
    fn what_a_page_says_it_played_is_taken_in_its_shape_alone() {
        let f = json!([{"who": "a", "zero": 1000., "late": true, "others": ["https://play.example/g", "file:///etc/hosts", 4, "javascript:1"], "sounds": [{"id": "s1", "what": "click.wav", "url": "https://a.example/click.wav"}, 1, "x", [2], null],
            "all": [{"t": 50., "id": "s1"}, 7, [1], "s1"], "presses": [[10., "key a"], 3, {}], "mix": [{"secs": 1}, 5, {"secs": 2}]},
            4, "x", {"who": "b", "zero": 1500., "sounds": [{"id": "s1", "what": "a sound its script handed over", "url": "blob:x"}], "all": [{"t": "x", "id": "s1"}], "mix": [{"secs": 3}]}]);
        let (r, k) = one_list(&f).unwrap();
        assert_eq!(k.iter().map(|k| [&*k.id, &*k.who, &*k.own, &*k.url]).collect::<Vec<_>>(), [["s1", "a", "s1", "https://a.example/click.wav"], ["heard", "a", "mix0", ""], ["heard-2", "a", "mix1", ""], ["s2", "b", "s1", ""], ["heard-3", "b", "mix0", ""]]);
        assert_eq!((r["all"].clone(), r["others"].clone(), r["late"] == true), (json!([{"t": 50., "id": "s1"}, {"t": 500., "id": "s2"}]), json!(["https://play.example/g"]), true));
        assert_eq!(r["presses"], json!([[0., null], [0., null], [10., "key a"]]));
        for no in [json!(null), json!([]), json!([1, "x", [2]]), json!({"sounds": []}), json!("x")] { assert!(one_list(&no).is_none(), "{no}"); }
        assert_eq!(one_list(&json!([{"sounds": 1, "all": {}, "presses": "x", "mix": null, "others": 3}])).unwrap().0["all"], json!([]));
        // as much of it as somebody reads
        let much = json!([{"sounds": vec![json!({}); 900], "all": vec![json!({}); 9000], "presses": vec![json!([1, "x"]); 9000], "mix": vec![json!({}); 90]}, {"sounds": [{}], "all": [{}], "presses": [[]], "mix": [{}]}]);
        let (r, k) = one_list(&much).unwrap();
        assert_eq!((["sounds", "all", "presses", "mix"].map(|n| r[n].as_array().unwrap().len()), k.len()), ([200, 2000, 2000, 8], 208));
    }

    #[test]
    fn a_sound_is_saved_as_a_sound_under_the_name_it_was_told_with() {
        let n = |what: &str, b: &[u8]| sound_name(&Kept { id: "s3".into(), what: what.into(), ..Kept::default() }, b);
        let (wav, ogg, mp3) = (&b"RIFF\x10\0\0\0WAVEfmt "[..], &b"OggS\0"[..], &b"\xff\xfb\x90\x44"[..]);
        for (what, b, is) in [("click.wav", wav, "click.wav"), ("Theme.OGA", ogg, "Theme.OGA"), ("theme.mp3", ogg, "theme.ogg"), ("theme", mp3, "theme.mp3"), ("CLAUDE.md", mp3, "CLAUDE.mp3"), ("../../.zshrc", mp3, "zshrc.mp3"),
            ("a sound its script filled in", wav, "s3.wav"), ("heard", wav, "heard.wav"), ("", b"ID3\x04", "s3.mp3"), ("a.m4a", b"\0\0\0\x20ftypM4A ", "a.m4a"), ("v1.2 theme", b"fLaC\0", "v1.2 theme.flac"), ("a.AIF", b"FORM\0\0\0\x09AIFF", "a.AIF"), ("a", b"\x1a\x45\xdf\xa3", "a.weba")] {
            assert_eq!(n(what, b).as_deref(), Some(is), "{what}");
        }
        for no in [&b"# How to work here"[..], b"", b"\xff", b"RIFF\x10\0\0\0WEBP", b"#EXTM3U\n", b"import os"] { assert_eq!(n("click.mp3", no), None, "{no:?}"); }
    }

    #[test]
    fn a_page_from_outside_sends_nobody_into_the_network_at_home() {
        let u = |s: &str| inward(&web_url(s).unwrap());
        for s in ["http://localhost:8000/", "http://127.0.0.1/", "http://2130706433/", "http://0.0.0.0/", "http://[::1]/", "http://192.168.1.1/a", "http://10.0.0.2/", "http://172.20.0.1/", "http://169.254.169.254/x", "http://[fd00::1]/", "http://[fe80::1]/", "http://[::ffff:192.168.0.1]/", "http://printer.local/", "http://router/", "http://localhost./"] { assert!(u(s), "{s}"); }
        for s in ["https://a.example/", "http://1.1.1.1/", "https://[2606:4700::1]/", "https://local.example/", "http://172.32.0.1/"] { assert!(!u(s), "{s}"); }
        let get = |to: &str, page: &str| tauri::async_runtime::block_on(fetch(to, page)).unwrap_err();
        assert!(get("http://127.0.0.1:1/a.mp3", "https://a.example/").contains("inside your own network"));
        assert!(!get("http://127.0.0.1:1/a.mp3", "http://localhost:4871/").contains("inside your own network"));
    }

    #[test]
    fn what_listens_is_found_once() {
        let said = "p10\ncnode\nf20\nn*:5173\nf21\nn[::1]:5173\np11\ncpostgres\nf3\nn127.0.0.1:5432\np12\ncrapportd\nn*:80\n";
        assert_eq!(listening(said), vec![(10, "node".into(), 5173), (11, "postgres".into(), 5432)]);
        assert!(listening("").is_empty() && listening("garbage\n\n").is_empty());
    }

    #[test]
    fn sites_come_with_their_permission() {
        let v = json!({"sites": {"b.example": {"may": "ask"}, "a.example": {"may": "ask", "in": true}, "c.example": {"may": "always"}, "d.example": {}}});
        let all = sites(&v);
        assert_eq!(all.iter().map(|s| s["host"].as_str().unwrap()).collect::<Vec<_>>(), ["c.example", "a.example", "b.example", "d.example", "localhost"]);
        assert!(all[3]["may"] == "ask" && all[1]["signedIn"] == true && all[4]["local"] == true);
        assert_eq!(sites(&json!({})).len(), 1);
    }
}
