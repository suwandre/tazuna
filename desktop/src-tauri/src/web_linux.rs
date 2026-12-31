//! Linux's part of the browser (web.rs): what a page is asked and done to through WebKitGTK itself. All of it on the main
//! thread, with the page's own WebKitWebView; what answers later does so through a `Sender`.
use gtk::{cairo, gdk, gio, glib, glib::translate::{from_glib_none, IntoGlib, ToGlibPtr}, prelude::*};
use std::{cell::{Cell, RefCell}, collections::HashMap, sync::mpsc::Sender};
use javascriptcore::ValueExt;
use webkit2gtk::{JavascriptError, NetworkError, PolicyDecisionExt, PolicyError, ScriptDialogType, SettingsExt, SnapshotOptions, SnapshotRegion, UserContentInjectedFrames, UserContentManagerExt, UserScript, UserScriptInjectionTime, WebView, WebViewExt,
    WebsiteDataManagerExt, WebsiteDataManagerExtManual, WebsiteDataTypes};
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

const WORLD: &str = "tazuna";
const NOW: Option<&gio::Cancellable> = None;

pub fn ready() -> Result<(), String> {
    Ok(())
}

/// A builder of pages whose sign-ins and storage are the browser's own.
pub fn builder() -> WebViewBuilder<'static> {
    thread_local! { static KEPT: *mut WebContext = Box::into_raw(Box::new(WebContext::new(Some(super::super::share_dir().join("browser"))))); }
    // SAFETY: made once, never freed, and borrowed by one builder at a time (each is used up before the next is made)
    WebViewBuilder::new_with_web_context(KEPT.with(|k| unsafe { &mut **k }))
}

/// The page, in the window's layer for pages, on its way to `url`.
pub fn build(b: WebViewBuilder<'_>, main: &tauri::WebviewWindow, url: &str, from: Option<&str>) -> Result<wry::WebView, String> {
    // (WebKit's own words before tazuna's: sites choose what they send by them)
    let own = webkit2gtk::Settings::new().user_agent().unwrap_or_default();
    let w = b.with_user_agent(format!("{own} tazuna/{}", env!("CARGO_PKG_VERSION"))).build_gtk(&layer(main).ok_or("the window is closing")?).map_err(|e| e.to_string())?;
    // (a world nobody holds is dropped with all that was in it: this script, of nothing, holds it for as long as the page is open)
    if let Some(all) = w.webview().user_content_manager() {
        all.add_script(&UserScript::for_world("", UserContentInjectedFrames::TopFrame, UserScriptInjectionTime::Start, WORLD, &[], &[]));
    }
    // (the pages one has left are not kept in memory, tens of MB each: "back" loads one again)
    if let Some(s) = webkit2gtk::WebViewExt::settings(&w.webview()) { s.set_enable_page_cache(false); }
    w.webview().connect_hierarchy_changed(|v, _| if MOVES.get() { v.stop_signal_emission_by_name("hierarchy-changed") });
    questions(&w);
    failures(&w);
    shortcuts(&w);
    if from.is_some() { follow(&w, from, || ()); }
    w.load_url(url).map_err(|e| e.to_string())?;
    Ok(w)
}

thread_local! {
    /// Where pages lie in the window: over the window's own page, letting through what is not on one of them.
    static LAYER: RefCell<Option<gtk::Fixed>> = const { RefCell::new(None) };
    /// A page goes to ROOM or comes from there, and is not told. WebKit takes one in there for a page in no window, and lets no
    /// video and no sound file in it begin to load: as far as it knows, the page stays in the window it was made in.
    static MOVES: Cell<bool> = const { Cell::new(false) };
    /// Where a page is while the agent works on it and the window does not show it: a window that is drawn like any other and
    /// on no screen. A page in a hidden window gets no frames and slow timers: menus stop half open, long lists stay empty.
    static ROOM: gtk::Fixed = {
        let (window, all) = (gtk::OffscreenWindow::new(), gtk::Fixed::new());
        window.add(&all);
        window.show_all();
        all
    };
}

fn layer(main: &tauri::WebviewWindow) -> Option<gtk::Fixed> {
    if let Some(l) = LAYER.with(|l| l.borrow().clone()) { return Some(l) }
    // Tauri's window is a box with its web view in it: an overlay takes the view's place, the view and the layer go into that
    let all = main.default_vbox().ok()?;
    let own = all.children().into_iter().find(|c| c.is::<WebView>())?;
    let (over, l) = (gtk::Overlay::new(), gtk::Fixed::new());
    all.remove(&own);
    over.add(&own);
    over.add_overlay(&l);
    over.set_overlay_pass_through(&l, true);
    all.pack_start(&over, true, true, 0);
    over.show_all();
    own.grab_focus();
    LAYER.with(|k| *k.borrow_mut() = Some(l.clone()));
    Some(l)
}

thread_local! { /** page/sound.js as a view has it, by the view */ static FOLLOWS: RefCell<HashMap<usize, UserScript>> = RefCell::default(); }

/// `code` (page/sound.js) at the start of every page and frame from now on, among its own scripts; None: no more.
pub fn follow(w: &wry::WebView, code: Option<&str>, done: impl FnOnce() + 'static) {
    if let Some(all) = w.webview().user_content_manager() {
        if let Some(s) = FOLLOWS.with(|f| f.borrow_mut().remove(&id(w))) { all.remove_script(&s); }
        if let Some(code) = code {
            let s = UserScript::new(code, UserContentInjectedFrames::AllFrames, UserScriptInjectionTime::Start, &[], &[]);
            all.add_script(&s);
            FOLLOWS.with(|f| f.borrow_mut().insert(id(w), s));
        }
    }
    done();
}

/// The page is not heard, whatever it plays.
pub fn quiet(w: &wry::WebView, on: bool) {
    w.webview().set_is_muted(on);
}

/// `said`: whenever the page begins to play something, or stops.
pub fn hears(w: &wry::WebView, said: impl Fn(bool) + 'static) {
    w.webview().connect_is_playing_audio_notify(move |v| said(v.is_playing_audio()));
}

/// `code`, the body of an async function in tazuna's own world on the page, or among the page's own scripts: what it returns,
/// as text, once it does.
pub fn run(w: &wry::WebView, code: &str, among: bool, done: impl FnOnce(Result<String, String>) + 'static) {
    w.webview().call_async_javascript_function(code, None, if among { None } else { Some(WORLD) }, None, NOW, move |r| done(match r {
        Ok(v) if v.is_null() || v.is_undefined() => Ok("null".into()),
        Ok(v) => Ok(v.to_str().to_string()),
        Err(e) if e.matches(JavascriptError::ScriptFailed) => Err(e.message().to_string()),
        Err(_) => Err("gone".into()),
    }));
}

/// An event of the system's for the page's own window, filled in by `with` (the part of it that is of its kind), handed to
/// the page alone.
fn event(v: &WebView, kind: gdk::EventType, with: impl FnOnce(&mut gdk::ffi::GdkEvent)) {
    let Some(at) = v.window() else { return };
    // SAFETY: made and freed by GDK; the window and the device it is given are alive, each with a reference of the event's
    unsafe {
        let e = gdk::ffi::gdk_event_new(kind.into_glib());
        (*e).any.window = at.to_glib_full();
        (*e).any.send_event = 1;
        let keys = matches!(kind, gdk::EventType::KeyPress | gdk::EventType::KeyRelease);
        if let Some(seat) = v.display().default_seat() {
            if let Some(d) = if keys { seat.keyboard() } else { seat.pointer() } { gdk::ffi::gdk_event_set_device(e, d.to_glib_none().0); }
        }
        with(&mut *e);
        // (WebKit takes the window's keyboard with a press: it is the user's, who may be writing)
        let can = v.can_focus();
        if !v.is_focus() { v.set_can_focus(false); }
        gtk::ffi::gtk_widget_event(AsRef::<gtk::Widget>::as_ref(v).to_glib_none().0, e);
        v.set_can_focus(can);
        gdk::ffi::gdk_event_free(e);
    }
}

/// A press at a point of the page (its own pixels): a real mouse event, handed to this view alone; the user's pointer stays
/// where it is, and no window comes to the front.
pub fn press(w: &wry::WebView, x: f64, y: f64, times: isize) {
    let v = w.webview();
    let zoom = v.zoom_level();
    let (x, y) = (x * zoom, y * zoom);
    // SAFETY: each fills in the part of the event that its kind has
    event(&v, gdk::EventType::MotionNotify, |e| { let m = unsafe { &mut e.motion }; (m.x, m.y, m.x_root, m.y_root) = (x, y, x, y); });
    // (GDK tells a second press twice, once as a press and once as a double one)
    for n in 1..=times {
        let kinds: &[gdk::EventType] = match n { 1 => &[gdk::EventType::ButtonPress], 2 => &[gdk::EventType::ButtonPress, gdk::EventType::DoubleButtonPress], _ => &[gdk::EventType::ButtonPress, gdk::EventType::TripleButtonPress] };
        let state = |down: bool| if down { gdk::ModifierType::BUTTON1_MASK.bits() } else { 0 };
        for k in kinds { event(&v, *k, |e| { let b = unsafe { &mut e.button }; (b.x, b.y, b.x_root, b.y_root, b.button, b.state) = (x, y, x, y, 1, state(false)); }); }
        event(&v, gdk::EventType::ButtonRelease, |e| { let b = unsafe { &mut e.button }; (b.x, b.y, b.x_root, b.y_root, b.button, b.state) = (x, y, x, y, 1, state(true)); });
    }
}

/// Text into what has the page's cursor, as an input method puts it there: any language, any editor.
pub fn insert(w: &wry::WebView, text: &str) {
    w.webview().execute_editing_command_with_argument("InsertText", text);
}

/// A key by its name ("Enter", "ArrowDown", "a"), with `mods` ("cmd", "shift", "alt", "ctrl") held; "cmd" is this system's Ctrl.
pub fn key(w: &wry::WebView, name: &str, mods: &[&str]) -> Result<(), String> {
    use gdk::keys::constants as k;
    let val = match name.to_ascii_lowercase().as_str() {
        "enter" | "return" => k::Return,
        "escape" | "esc" => k::Escape,
        "tab" => k::Tab,
        "backspace" => k::BackSpace,
        "delete" => k::Delete,
        "space" | " " => k::space,
        "arrowup" | "up" => k::Up,
        "arrowdown" | "down" => k::Down,
        "arrowleft" | "left" => k::Left,
        "arrowright" | "right" => k::Right,
        "home" => k::Home,
        "end" => k::End,
        "pageup" => k::Page_Up,
        "pagedown" => k::Page_Down,
        one if one.chars().count() == 1 => gdk::keys::Key::from_unicode(name.chars().next().unwrap_or(' ')),
        _ => return Err(format!("no key called {name}")),
    };
    let mut state = gdk::ModifierType::empty();
    for m in mods {
        state |= match *m {
            "cmd" | "ctrl" => gdk::ModifierType::CONTROL_MASK,
            "shift" => gdk::ModifierType::SHIFT_MASK,
            "alt" => gdk::ModifierType::MOD1_MASK,
            _ => return Err(format!("no key called {m}")),
        };
    }
    let v = w.webview();
    // (its place on the keyboard: a page reads both, `key` and `code`)
    let code = gdk::Keymap::for_display(&v.display()).and_then(|m| m.entries_for_keyval(*val).first().map(|e| e.keycode())).unwrap_or(0);
    for kind in [gdk::EventType::KeyPress, gdk::EventType::KeyRelease] {
        // SAFETY: a key's event has a key's part
        event(&v, kind, |e| { let k = unsafe { &mut e.key }; (k.keyval, k.hardware_keycode, k.state) = (*val, code as u16, state.bits()); });
    }
    Ok(())
}

/// What a page is doing right now.
pub fn now(w: &wry::WebView) -> super::Now {
    let v = w.webview();
    let z = v.zoom_level();
    super::Now {
        loading: v.is_loading(),
        url: v.uri().map(|s| s.to_string()).unwrap_or_default(),
        title: v.title().map(|s| s.to_string()).unwrap_or_default(),
        back: v.can_go_back(),
        forward: v.can_go_forward(),
        size: (f64::from(v.allocated_width()) / z, f64::from(v.allocated_height()) / z),
    }
}

pub fn step(w: &wry::WebView, what: &str) {
    let v = w.webview();
    match what {
        "back" => v.go_back(),
        "forward" => v.go_forward(),
        _ => v.stop_loading(),
    }
}

/// The page in the window's panel, at `x`, `y` from its top left; or, with no `at`, in the room of its own.
pub fn put(w: &wry::WebView, window: usize, at: Option<(f64, f64)>, size: (f64, f64)) {
    let v = w.webview();
    let home = match at {
        // SAFETY: the window's layer (`window`), alive as long as the window is
        Some(_) if window != 0 => unsafe { from_glib_none::<*mut gtk::ffi::GtkFixed, gtk::Fixed>(window as *mut _) },
        Some(_) => return,
        None => ROOM.with(gtk::Fixed::clone),
    };
    let (x, y) = at.map_or((0, 0), |(x, y)| (x.round() as i32, y.round() as i32));
    v.set_size_request(size.0.round() as i32, size.1.round() as i32);
    // (GTK keeps the size it worked out before when a view out of sight gets another one, and lays it out with that again
    // once it is shown: a page resized under a menu stayed as large as it was)
    v.queue_resize();
    let was = v.parent().and_then(|p| p.downcast::<gtk::Fixed>().ok());
    if was.as_ref() == Some(&home) { home.move_(&v, x, y); return }
    let room = |f: &gtk::Fixed| ROOM.with(|r| r == f);
    MOVES.set(room(&home) || was.as_ref().is_some_and(room));
    if let Some(p) = was { p.remove(&v); }
    MOVES.set(room(&home));
    home.put(&v, x, y);
    MOVES.set(false);
}

/// (a page in a window of this system's goes on whatever lies over it)
pub fn awake(_: &wry::WebView, _: bool) {}

/// (a picture leaves the page's size alone here)
pub fn settle(_: &wry::WebView) {}

/// The page's corners as round as its frame in the window.
pub fn round(w: &wry::WebView, radius: f64) {
    const KEY: &str = "tazuna-corners";
    let v = w.webview();
    // SAFETY: set here alone, always with this type, and read while the view is alive
    unsafe {
        if let Some(r) = v.data::<Cell<f64>>(KEY) {
            if r.as_ref().replace(radius) != radius { v.queue_draw(); }
            return;
        }
        v.set_data(KEY, Cell::new(radius));
    }
    v.connect_draw(|v, c| {
        // SAFETY: as above
        let r = unsafe { v.data::<Cell<f64>>(KEY).map_or(0., |r| r.as_ref().get()) };
        if r > 0. {
            let (w, h) = (f64::from(v.allocated_width()), f64::from(v.allocated_height()));
            use std::f64::consts::{FRAC_PI_2, PI};
            c.new_path();
            c.arc(w - r, r, r, -FRAC_PI_2, 0.);
            c.arc(w - r, h - r, r, 0., FRAC_PI_2);
            c.arc(r, h - r, r, FRAC_PI_2, PI);
            c.arc(r, r, r, PI, 3. * FRAC_PI_2);
            c.close_path();
            c.clip();
        }
        glib::Propagation::Proceed
    });
}

/// A picture of the page (`part`: x, y, width, height of it alone), `scale` pixels for each of the page's, no more than the
/// screen has. `light`: for the eye alone, a tenth of the size (JPEG); else every pixel as it is (PNG).
pub fn picture(w: &wry::WebView, part: Option<[f64; 4]>, scale: f64, light: bool, done: Sender<Result<super::Shot, String>>) {
    let v = w.webview();
    let (zoom, dense) = (v.zoom_level(), f64::from(v.scale_factor()));
    let whole = [0., 0., f64::from(v.allocated_width()) / zoom, f64::from(v.allocated_height()) / zoom];
    v.snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, NOW, move |r| {
        let _ = done.send(r.ok().and_then(|s| shot(&s, part.unwrap_or(whole), zoom, scale.min(zoom * dense), light)).ok_or_else(|| "the page could not be drawn".into()));
    });
}

fn shot(page: &cairo::Surface, [x, y, w, h]: [f64; 4], zoom: f64, scale: f64, light: bool) -> Option<super::Shot> {
    let (wide, high) = (((w * scale).round() as i32).max(1), ((h * scale).round() as i32).max(1));
    let to = cairo::ImageSurface::create(cairo::Format::Rgb24, wide, high).ok()?;
    let c = cairo::Context::new(&to).ok()?;
    c.set_source_rgb(1., 1., 1.);
    c.paint().ok()?;
    // (the picture counts the view's points, a page's pixel is `zoom` of them)
    c.scale(scale / zoom, scale / zoom);
    c.set_source_surface(page, -x * zoom, -y * zoom).ok()?;
    c.paint().ok()?;
    drop(c);
    let all = gdk::pixbuf_get_from_surface(&to, 0, 0, wide, high)?;
    let bytes = if light { all.save_to_bufferv("jpeg", &[("quality", "82")]) } else { all.save_to_bufferv("png", &[]) }.ok()?;
    Some(super::Shot { bytes, size: (wide as u32, high as u32) })
}

/// Everything a site left here is deleted: its cookies (the sign-in), its storage. `host`: with what is under it, as the
/// system groups it ("x.com" for "www.x.com").
pub fn forget(w: &wry::WebView, host: &str, done: Sender<Result<String, String>>) {
    let host = host.to_string();
    let Some(store) = w.webview().website_data_manager() else { let _ = done.send(Ok(String::new())); return };
    store.clone().fetch(WebsiteDataTypes::ALL, NOW, move |all| {
        let its: Vec<_> = all.unwrap_or_default().into_iter().filter(|d| d.name().is_some_and(|n| host == n.as_str() || host.ends_with(&format!(".{n}")))).collect();
        if its.is_empty() { let _ = done.send(Ok(String::new())); return }
        store.remove(WebsiteDataTypes::ALL, &its.iter().collect::<Vec<_>>(), NOW, move |_| { let _ = done.send(Ok(String::new())); });
    });
}

/// A page's own questions (`alert`, `confirm`, `prompt`), answered by tazuna (`asked`). WebKit closes one once nobody holds it
/// any more: closing it here as well freed it twice.
fn questions(w: &wry::WebView) {
    let id = id(w);
    w.webview().connect_script_dialog(move |_, d| {
        let (d, said) = (d.clone(), d.message().map(|m| m.to_string()).unwrap_or_default());
        match d.dialog_type() {
            ScriptDialogType::Alert => super::asked(id, "alert", said, String::new(), Box::new(move |_| drop(d))),
            ScriptDialogType::Confirm => super::asked(id, "confirm", said, String::new(), Box::new(move |a| d.confirm_set_confirmed(a.is_some()))),
            ScriptDialogType::Prompt => {
                let first = d.prompt_get_default_text().map(|t| t.to_string()).unwrap_or_default();
                super::asked(id, "prompt", said, first, Box::new(move |a| if let Some(a) = a { d.prompt_set_text(&a) }));
            }
            // ("Leave this page?": who opens another address means it)
            _ => d.confirm_set_confirmed(true),
        }
        true
    });
}

/// A page's question to the user, in a window of the system's: Enter says yes, Escape no, as in any browser.
pub fn question(view: usize, from: &str, text: &str, two: bool, done: impl FnOnce(bool) + 'static) {
    let main = LAYER.with(|l| l.borrow().clone()).filter(|_| view != 0).and_then(|l| l.toplevel()).and_then(|t| t.downcast::<gtk::Window>().ok());
    let d = gtk::MessageDialog::new(main.as_ref(), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, gtk::MessageType::Question, if two { gtk::ButtonsType::OkCancel } else { gtk::ButtonsType::Ok }, from);
    d.set_title(from);
    d.set_secondary_text(Some(text));
    d.set_default_response(gtk::ResponseType::Ok);
    let done = Cell::new(Some(done));
    d.connect_response(move |d, r| if let Some(done) = done.take() {
        done(r == gtk::ResponseType::Ok);
        // SAFETY: made here, and closed once, with its answer
        unsafe { d.destroy() };
    });
    d.show_all();
}

/// The view for a window a page opens. One the page gives a size (a sign-in's) becomes a window of its own that can answer
/// the page; any other, a link for a new tab, loads nothing and is `here` instead. Which of the two, WebKit tells just before
/// the view would load.
pub fn small(from: &WebView, here: impl FnOnce() + 'static) -> WebView {
    let v = WebView::with_related_view(from);
    if let Some(s) = webkit2gtk::WebViewExt::settings(from) { v.set_settings(&s); }
    let (here, shown) = (Cell::new(Some(here)), std::rc::Rc::new(Cell::new(false)));
    // (held until it is a window's or gone: nobody else does)
    let own = std::rc::Rc::new(RefCell::new(Some(v.clone())));
    v.connect_decide_policy({ let shown = shown.clone(); move |_, d, _| { if !shown.get() { d.ignore(); } !shown.get() } });
    v.connect_ready_to_show({ let from = from.clone(); move |v| {
        // (one without a size is told as 100 by 100, the least a page can ask for)
        let size = v.window_properties().map(|p| p.property::<gdk::Rectangle>("geometry")).filter(|g| g.width() > 100 || g.height() > 100);
        let kept = own.borrow_mut().take();
        let Some(size) = size else {
            if let Some(here) = here.take() { here(); }
            // (not while it is telling)
            glib::idle_add_local_once(move || drop(kept));
            return;
        };
        shown.set(true);
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        let or = |n: i32, usual: i32| if n > 100 { n.min(2000) } else { usual };
        window.set_default_size(or(size.width(), 500), or(size.height(), 640));
        if let Some(main) = from.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) { window.set_transient_for(Some(&main)); }
        // (it has no address line: its title says whose page it is)
        let named = { let window = window.clone(); move |v: &WebView| window.set_title(&super::host_of(v.uri().as_deref().unwrap_or_default())) };
        named(v);
        v.connect_uri_notify(named);
        window.add(v);
        // SAFETY: the page closes itself: its window goes with it
        v.connect_close({ let window = window.clone(); move |_| unsafe { window.destroy() } });
        window.show_all();
    } });
    v
}

/// A load that came to nothing: WebKit would show a page of its own that says so, and tazuna says it itself (`lost`).
fn failures(w: &wry::WebView) {
    let id = id(w);
    w.webview().connect_load_failed(move |_, _, _, e| {
        // (stopped, a download, or another address meanwhile: nothing went wrong)
        if !e.matches(NetworkError::Cancelled) && !e.matches(PolicyError::FrameLoadInterruptedByPolicyChange) { super::lost(id); }
        true
    });
}

/// The window's shortcuts, pressed in a page (`window_key`).
fn shortcuts(w: &wry::WebView) {
    w.webview().connect_key_press_event(|_, e| {
        let held = e.state();
        // (one the agent presses is the page's: `event` marks it)
        let sent = unsafe { (*e.as_ptr()).any.send_event } != 0;
        if sent || !held.contains(gdk::ModifierType::CONTROL_MASK) || held.contains(gdk::ModifierType::MOD1_MASK) { return glib::Propagation::Proceed }
        use gdk::keys::constants as k;
        let val = e.keyval();
        let name = match val { k::Tab | k::ISO_Left_Tab => "Tab".into(), k::Page_Up => "PageUp".into(), k::Page_Down => "PageDown".into(), v => v.to_unicode().map(|c| c.to_lowercase().to_string()).unwrap_or_default() };
        if super::window_key(&name, held.contains(gdk::ModifierType::SHIFT_MASK)) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
}

/// Which view this is, as `asked` is told of it.
pub fn id(w: &wry::WebView) -> usize {
    w.webview().as_ptr() as usize
}

/// Whether the keyboard is in this page.
pub fn has_keyboard(w: &wry::WebView) -> bool {
    w.webview().is_focus()
}

/// The keyboard into this page, where it is in the window: the user went to it.
pub fn keyboard(w: &wry::WebView, window: usize) {
    let v = w.webview();
    if v.parent().is_some_and(|p| p.as_ptr() as usize == window) { v.grab_focus(); }
}

/// The keyboard back to the window's own page.
pub fn keyboard_back(main: &tauri::WebviewWindow) {
    let _ = main.with_webview(|p| p.inner().grab_focus());
}

/// The main window as `put` takes it.
pub fn window(w: &tauri::WebviewWindow) -> usize {
    layer(w).map_or(0, |l| l.as_ptr() as usize)
}
