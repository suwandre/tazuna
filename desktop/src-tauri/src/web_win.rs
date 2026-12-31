//! Windows' part of the browser (web.rs): Edge's engine (WebView2), asked mostly through its own protocol for tools
//! (`cdp`), which presses, types and draws without the user's pointer, keyboard or screen. All of it on the main thread; what
//! answers later does so through a `Sender`.
use serde_json::{json, Value};
use std::{cell::{Cell, RefCell}, collections::{HashMap, HashSet}, sync::mpsc::Sender};
use webview2_com::{take_pwstr, AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler, IsDocumentPlayingAudioChangedEventHandler, ContentLoadingEventHandler, CallDevToolsProtocolMethodCompletedHandler, FocusChangedEventHandler, Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, ScriptDialogOpeningEventHandler};
use windows::{core::{Interface, HSTRING, PWSTR}, Win32::{Foundation::HWND, Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn}, UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT}}}};
use wry::{dpi::{LogicalPosition, LogicalSize}, Rect, WebContext, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

/// Where a page is while the window does not show it: beside the window's own area, drawn as if it were in sight.
const AWAY: f64 = -20_000.;

pub fn ready() -> Result<(), String> {
    Ok(())
}

/// A builder of pages whose sign-ins and storage are the browser's own.
pub fn builder() -> WebViewBuilder<'static> {
    thread_local! { static KEPT: *mut WebContext = Box::into_raw(Box::new(WebContext::new(Some(super::super::share_dir().join("browser"))))); }
    // SAFETY: made once, never freed, and borrowed by one builder at a time (each is used up before the next is made)
    WebViewBuilder::new_with_web_context(KEPT.with(|k| unsafe { &mut **k }))
        // (wry's own two; Edge's check of addresses stays on, these are pages of the web; and a page the agent works on goes on
        // while another window covers this one; the pages one has left are not kept in memory)
        .with_additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,CalculateNativeWinOcclusion,BackForwardCache --disable-backgrounding-occluded-windows")
}

thread_local! {
    /// The pages that are loading, and the one with the keyboard: Edge says when that changes, not how it stands.
    static LOADING: RefCell<HashSet<usize>> = RefCell::default();
    static KEYBOARD: Cell<usize> = const { Cell::new(0) };
}

/// The page, in the window, on its way to `url`.
pub fn build(b: WebViewBuilder<'_>, main: &tauri::WebviewWindow, url: &str, from: Option<&str>) -> Result<wry::WebView, String> {
    let w = b.build_as_child(main).map_err(|e| e.to_string())?;
    told(&w).map_err(|e| e.message())?;
    // (the page thinks it has the keyboard, as the one in front does: what opens on focus opens for the agent too)
    cdp(&w, "Emulation.setFocusEmulationEnabled", json!({"enabled": true}), |_| {});
    LOADING.with(|l| l.borrow_mut().insert(id(&w)));
    if from.is_some() {
        // (Edge takes the script in a moment later: the page is opened once it is there)
        let (v, url) = (w.webview(), HSTRING::from(url));
        // SAFETY: Edge's own object, on the thread it was made on
        follow(&w, from, move || { let _ = unsafe { v.Navigate(&url) }; });
    } else {
        w.load_url(url).map_err(|e| e.to_string())?;
    }
    Ok(w)
}

/// What Edge says of the page by itself, and how it is asked to say who it is.
fn told(w: &wry::WebView) -> windows::core::Result<()> {
    let (id, v, c) = (id(w), w.webview(), w.controller());
    let mut t = 0;
    // SAFETY: Edge's own objects, on the thread they were made on
    unsafe {
        let s = v.Settings()?;
        s.SetAreDefaultScriptDialogsEnabled(false)?;
        if let Ok(s) = s.cast::<ICoreWebView2Settings2>() {
            let mut own = PWSTR::null();
            s.UserAgent(&mut own)?;
            s.SetUserAgent(&HSTRING::from(format!("{} tazuna/{}", take_pwstr(own), env!("CARGO_PKG_VERSION"))))?;
        }
        v.add_ScriptDialogOpening(&ScriptDialogOpeningEventHandler::create(Box::new(move |_, a| a.map_or(Ok(()), |a| question(id, a)))), &mut t)?;
        v.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |_, _| { LOADING.with(|l| l.borrow_mut().insert(id)); Ok(()) })), &mut t)?;
        // (Edge shows a page of its own that says so: it is told as one that came to nothing, whenever it comes)
        v.add_ContentLoading(&ContentLoadingEventHandler::create(Box::new(move |_, a| {
            let (Some(a), mut its) = (a, windows::core::BOOL(0)) else { return Ok(()) };
            a.IsErrorPage(&mut its)?;
            if its.as_bool() { super::lost(id); }
            Ok(())
        })), &mut t)?;
        v.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |_, a| {
            LOADING.with(|l| l.borrow_mut().remove(&id));
            let (Some(a), mut fine, mut why) = (a, windows::core::BOOL(1), COREWEBVIEW2_WEB_ERROR_STATUS::default()) else { return Ok(()) };
            a.IsSuccess(&mut fine)?;
            a.WebErrorStatus(&mut why)?;
            // (an answer that says "not found" is a page too; stopped, a download, or another address meanwhile: nothing went
            // wrong)
            let mine = [COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED, COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED, COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN];
            if !fine.as_bool() { eprintln!("tazuna desktop: a page did not load ({})", why.0); }
            if !fine.as_bool() && !mine.contains(&why) { super::lost(id); }
            Ok(())
        })), &mut t)?;
        c.add_GotFocus(&FocusChangedEventHandler::create(Box::new(move |_, _| { KEYBOARD.with(|k| k.set(id)); Ok(()) })), &mut t)?;
        c.add_LostFocus(&FocusChangedEventHandler::create(Box::new(move |_, _| { KEYBOARD.with(|k| if k.get() == id { k.set(0) }); Ok(()) })), &mut t)?;
        c.add_AcceleratorKeyPressed(&AcceleratorKeyPressedEventHandler::create(Box::new(|_, a| {
            let (Some(a), mut kind, mut key) = (a, COREWEBVIEW2_KEY_EVENT_KIND::default(), 0) else { return Ok(()) };
            a.KeyEventKind(&mut kind)?;
            a.VirtualKey(&mut key)?;
            let held = |k: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| GetKeyState(k.0.into()) < 0;
            if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && held(VK_CONTROL) && !held(VK_MENU) && super::window_key(&letter(key), held(VK_SHIFT)) { a.SetHandled(true)?; }
            Ok(())
        })), &mut t)
    }
}

/// A key's name as a page would have it (`window_key`), by its number in Windows.
fn letter(key: u32) -> String {
    match key {
        0x30..=0x39 | 0x41..=0x5A => (key as u8 as char).to_ascii_lowercase().to_string(),
        0x09 => "Tab".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0xBC => ",".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDC => "\\".into(),
        _ => String::new(),
    }
}

/// One thing asked by Edge's protocol for tools, and what it answers.
fn cdp(w: &wry::WebView, what: &str, with: Value, done: impl FnOnce(Result<Value, String>) + 'static) {
    ask(&w.webview(), what, with, done);
}

fn ask(v: &ICoreWebView2, what: &str, with: Value, done: impl FnOnce(Result<Value, String>) + 'static) {
    let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |how, said| {
        let said: Value = serde_json::from_str(&said).unwrap_or_default();
        done(how.map(|()| said.clone()).map_err(|e| said["message"].as_str().map_or_else(|| e.message(), String::from)));
        Ok(())
    }));
    // SAFETY: on the main thread, the view alive; Edge keeps the handler until it has answered (a view that closes first drops
    // it, and with it the `Sender` in it)
    let _ = unsafe { v.CallDevToolsProtocolMethod(&HSTRING::from(what), &HSTRING::from(with.to_string()), &handler) };
}

thread_local! { /** page/sound.js as a view has it: its name there, by the view */ static FOLLOWS: RefCell<HashMap<usize, String>> = RefCell::default(); }

/// `code` (page/sound.js) at the start of every page and frame from now on, among its own scripts; None: no more.
pub fn follow(w: &wry::WebView, code: Option<&str>, done: impl FnOnce() + 'static) {
    let (v, id) = (w.webview(), id(w));
    // SAFETY: Edge's own object, on the thread it was made on
    unsafe {
        if let Some(was) = FOLLOWS.with(|f| f.borrow_mut().remove(&id)) { let _ = v.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(was)); }
        let Some(code) = code else { return done() };
        let there = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, name| { FOLLOWS.with(|f| f.borrow_mut().insert(id, name)); done(); Ok(()) }));
        let _ = v.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(code), &there);
    }
}

/// The page is not heard, whatever it plays.
pub fn quiet(w: &wry::WebView, on: bool) {
    // SAFETY: as above
    if let Ok(v) = w.webview().cast::<ICoreWebView2_8>() { let _ = unsafe { v.SetIsMuted(on) }; }
}

/// `said`: whenever the page begins to play something, or stops.
pub fn hears(w: &wry::WebView, said: impl Fn(bool) + 'static) {
    let (Ok(v), mut t) = (w.webview().cast::<ICoreWebView2_8>(), 0) else { return };
    // SAFETY: as above
    let _ = unsafe {
        v.add_IsDocumentPlayingAudioChanged(&IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |v, _| {
            let (Some(v), mut on) = (v.and_then(|v| v.cast::<ICoreWebView2_8>().ok()), windows::core::BOOL(0)) else { return Ok(()) };
            v.IsDocumentPlayingAudio(&mut on)?;
            said(on.as_bool());
            Ok(())
        })), &mut t)
    };
}

/// What a run of code came to, in Edge's words for it.
fn returned(r: Result<Value, String>) -> Result<String, String> {
    match r {
        Ok(r) if r["exceptionDetails"].is_object() => {
            let e = &r["exceptionDetails"];
            Err(e["exception"]["description"].as_str().or(e["text"].as_str()).unwrap_or_default().lines().next().unwrap_or_default().to_string())
        }
        Ok(r) => Ok(r["result"]["value"].as_str().unwrap_or("null").to_string()),
        Err(_) => Err("gone".into()),
    }
}

/// `code`, the body of an async function in tazuna's own world on the page, or among the page's own scripts: what it returns,
/// as text, once it does.
pub fn run(w: &wry::WebView, code: &str, among: bool, done: impl FnOnce(Result<String, String>) + 'static) {
    let (v, code) = (w.webview(), format!("(async () => {{ {code}\n}})()"));
    if among { return ask(&v, "Runtime.evaluate", json!({"expression": code, "awaitPromise": true, "returnByValue": true}), move |r| done(returned(r))) }
    let v2 = v.clone();
    // (the world is made once for a page and is the same one every time it is asked for by its name)
    ask(&v, "Page.getFrameTree", json!({}), move |t| {
        let Ok(t) = t else { return done(Err("gone".into())) };
        let v3 = v2.clone();
        ask(&v2, "Page.createIsolatedWorld", json!({"frameId": t["frameTree"]["frame"]["id"], "worldName": "tazuna"}), move |c| {
            let Ok(c) = c else { return done(Err("gone".into())) };
            ask(&v3, "Runtime.evaluate", json!({"expression": code, "contextId": c["executionContextId"], "awaitPromise": true, "returnByValue": true}), move |r| done(returned(r)));
        });
    });
}

/// How much larger than its own pixels the page is drawn, and how many of the screen's a point has.
fn scales(w: &wry::WebView) -> (f64, f64) {
    let mut zoom = 1.;
    // SAFETY: plain reads on the main thread
    unsafe {
        let _ = w.controller().ZoomFactor(&mut zoom);
        (if zoom > 0. { zoom } else { 1. }, f64::from(GetDpiForWindow(w.hwnd()).max(96)) / 96.)
    }
}

/// A press at a point of the page (its own pixels): a real mouse event, handed to this view alone; the user's pointer stays
/// where it is, and no window comes to the front.
pub fn press(w: &wry::WebView, x: f64, y: f64, times: isize) {
    let (zoom, _) = scales(w);
    let at = |kind: &str, n: isize, held: i32| json!({"type": kind, "x": x * zoom, "y": y * zoom, "button": if n > 0 { "left" } else { "none" }, "buttons": held, "clickCount": n});
    cdp(w, "Input.dispatchMouseEvent", at("mouseMoved", 0, 0), |_| {});
    for n in 1..=times {
        cdp(w, "Input.dispatchMouseEvent", at("mousePressed", n, 1), |_| {});
        cdp(w, "Input.dispatchMouseEvent", at("mouseReleased", n, 0), |_| {});
    }
}

/// Text into what has the page's cursor, as an input method puts it there: any language, any editor.
pub fn insert(w: &wry::WebView, text: &str) {
    cdp(w, "Input.insertText", json!({"text": text}), |_| {});
}

/// A key by its name ("Enter", "ArrowDown", "a"), with `mods` ("cmd", "shift", "alt", "ctrl") held; "cmd" is this system's Ctrl.
pub fn key(w: &wry::WebView, name: &str, mods: &[&str]) -> Result<(), String> {
    let (key, code, number, text) = key_of(name).ok_or_else(|| format!("no key called {name}"))?;
    let mut held = 0;
    for m in mods {
        held |= match *m { "alt" => 1, "cmd" | "ctrl" => 2, "shift" => 8, _ => return Err(format!("no key called {m}")) };
    }
    // (with Ctrl or Alt held a key writes nothing)
    let text = if held & 3 == 0 { text } else { String::new() };
    let key = if held & 8 != 0 && key.chars().count() == 1 { key.to_uppercase() } else { key };
    let one = |kind: &str| json!({"type": kind, "modifiers": held, "key": key, "code": code, "windowsVirtualKeyCode": number, "nativeVirtualKeyCode": number});
    let mut down = one(if text.is_empty() { "rawKeyDown" } else { "keyDown" });
    if !text.is_empty() { down["text"] = json!(if held & 8 != 0 { text.to_uppercase() } else { text }); }
    cdp(w, "Input.dispatchKeyEvent", down, |_| {});
    cdp(w, "Input.dispatchKeyEvent", one("keyUp"), |_| {});
    Ok(())
}

/// A key as a page reads it (`key`, `code`), its number in Windows, and what it writes.
fn key_of(name: &str) -> Option<(String, String, u32, String)> {
    let (key, code, number, text) = match name.to_ascii_lowercase().as_str() {
        "enter" | "return" => ("Enter", "Enter", 13, "\r"),
        "escape" | "esc" => ("Escape", "Escape", 27, ""),
        "tab" => ("Tab", "Tab", 9, ""),
        "backspace" => ("Backspace", "Backspace", 8, ""),
        "delete" => ("Delete", "Delete", 46, ""),
        "space" | " " => (" ", "Space", 32, " "),
        "arrowup" | "up" => ("ArrowUp", "ArrowUp", 38, ""),
        "arrowdown" | "down" => ("ArrowDown", "ArrowDown", 40, ""),
        "arrowleft" | "left" => ("ArrowLeft", "ArrowLeft", 37, ""),
        "arrowright" | "right" => ("ArrowRight", "ArrowRight", 39, ""),
        "home" => ("Home", "Home", 36, ""),
        "end" => ("End", "End", 35, ""),
        "pageup" => ("PageUp", "PageUp", 33, ""),
        "pagedown" => ("PageDown", "PageDown", 34, ""),
        one if one.chars().count() == 1 => {
            let c = one.chars().next()?;
            let (code, number) = match c {
                'a'..='z' => (format!("Key{}", c.to_ascii_uppercase()), c.to_ascii_uppercase() as u32),
                '0'..='9' => (format!("Digit{c}"), c as u32),
                _ => (String::new(), 0),
            };
            return Some((name.to_string(), code, number, name.to_string()));
        }
        _ => return None,
    };
    Some((key.into(), code.into(), number, text.into()))
}

/// What a page is doing right now.
pub fn now(w: &wry::WebView) -> super::Now {
    let (v, c) = (w.webview(), w.controller());
    let (zoom, dense) = scales(w);
    // SAFETY: plain reads on the main thread; each text is Edge's and freed by `take_pwstr`
    unsafe {
        let (mut url, mut title, mut back, mut forward, mut r) = (PWSTR::null(), PWSTR::null(), windows::core::BOOL(0), windows::core::BOOL(0), windows::Win32::Foundation::RECT::default());
        let _ = (v.Source(&mut url), v.DocumentTitle(&mut title), v.CanGoBack(&mut back), v.CanGoForward(&mut forward), c.Bounds(&mut r));
        super::Now {
            loading: LOADING.with(|l| l.borrow().contains(&id(w))),
            url: take_pwstr(url),
            title: take_pwstr(title),
            back: back.as_bool(),
            forward: forward.as_bool(),
            size: (f64::from(r.right - r.left) / dense / zoom, f64::from(r.bottom - r.top) / dense / zoom),
        }
    }
}

pub fn step(w: &wry::WebView, what: &str) {
    let v = w.webview();
    // SAFETY: on the main thread
    let _ = unsafe {
        match what {
            "back" => v.GoBack(),
            "forward" => v.GoForward(),
            _ => v.Stop(),
        }
    };
}

/// The page in the window's panel, at `x`, `y` from its top left; or, with no `at`, beside all of the window.
pub fn put(w: &wry::WebView, _: usize, at: Option<(f64, f64)>, size: (f64, f64)) {
    let (x, y) = at.unwrap_or((AWAY, 0.));
    let _ = w.set_bounds(Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(size.0, size.1).into() });
}

/// (a page beside the window, or under another one, goes on: `builder`)
pub fn awake(_: &wry::WebView, _: bool) {}

/// The page's corners as round as its frame in the window.
pub fn round(w: &wry::WebView, radius: f64) {
    let (_, dense) = scales(w);
    let Ok(b) = w.bounds() else { return };
    let size = b.size.to_physical::<i32>(dense);
    let r = (radius * 2. * dense).round() as i32;
    // SAFETY: the page's own window; Windows owns the shape once it is set
    unsafe { SetWindowRgn(w.hwnd(), if r > 0 { Some(CreateRoundRectRgn(0, 0, size.width + 1, size.height + 1, r, r)) } else { None }, true) };
}

/// After a picture during which the page was laid out: Edge puts back the size the page had when the picture began, and one
/// that is given again as it is changes nothing. So it goes by way of another.
pub fn settle(w: &wry::WebView) {
    let (c, mut r) = (w.controller(), windows::Win32::Foundation::RECT::default());
    // SAFETY: plain calls on the main thread
    unsafe {
        if c.Bounds(&mut r).is_err() || r.bottom - r.top < 2 { return }
        let _ = c.SetBounds(windows::Win32::Foundation::RECT { bottom: r.bottom - 1, ..r });
        let _ = c.SetBounds(r);
    }
}

/// A picture of the page (`part`: x, y, width, height of it alone), `scale` pixels for each of the page's.
/// `light`: for the eye alone, a tenth of the size (JPEG); else every pixel as it is (PNG).
pub fn picture(w: &wry::WebView, part: Option<[f64; 4]>, scale: f64, light: bool, done: Sender<Result<super::Shot, String>>) {
    let (v, (zoom, dense)) = (w.webview(), scales(w));
    // The page as it is on the screen, to stand for it there: pixel for pixel. (With a scale of its own the page itself is made
    // larger for a moment, in sight, and is left at a wrong size where the window is resized meanwhile.)
    if light && part.is_none() {
        // SAFETY: a plain read on the main thread
        let size = w.bounds().map(|b| b.size.to_physical::<u32>(dense)).map_or((0, 0), |s| (s.width, s.height));
        return ask(&v, "Page.captureScreenshot", json!({"format": "jpeg", "quality": 90}), move |r| {
            let bytes = r.map(|r| super::unbase64(r["data"].as_str().unwrap_or_default())).unwrap_or_default();
            let _ = done.send(if bytes.is_empty() { Err("the page could not be drawn".into()) } else { Ok(super::Shot { bytes, size }) });
        });
    }
    let v2 = v.clone();
    // (a part is told from the page's own top left, wherever it is scrolled to)
    ask(&v, "Page.getLayoutMetrics", json!({}), move |m| {
        let m = m.unwrap_or_default();
        let n = |k: &str| m["cssVisualViewport"][k].as_f64().unwrap_or(0.);
        let [x, y, wide, high] = part.unwrap_or([0., 0., n("clientWidth"), n("clientHeight")]);
        let clip = json!({"x": x + n("pageX"), "y": y + n("pageY"), "width": wide, "height": high, "scale": scale / (zoom * dense)});
        let how = if light { json!({"format": "jpeg", "quality": 82, "clip": clip}) } else { json!({"format": "png", "clip": clip}) };
        ask(&v2, "Page.captureScreenshot", how, move |r| {
            let bytes = r.map(|r| super::unbase64(r["data"].as_str().unwrap_or_default())).unwrap_or_default();
            // (a PNG says its size in its first lines)
            let at = |i: usize| bytes.get(i..i + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
            let size = if light { ((wide * scale) as u32, (high * scale) as u32) } else { (at(16), at(20)) };
            let _ = done.send(if bytes.is_empty() { Err("the page could not be drawn".into()) } else { Ok(super::Shot { bytes, size }) });
        });
    });
}

/// Everything a site left here is deleted: its cookies (the sign-in), its storage. `host`: with what is under it and over it
/// ("x.com" for "www.x.com").
pub fn forget(w: &wry::WebView, host: &str, done: Sender<Result<String, String>>) {
    let v = w.webview();
    let base = host.strip_prefix("www.").unwrap_or(host);
    for h in [base, &format!("www.{base}")] {
        for s in ["https", "http"] { cdp(w, "Storage.clearDataForOrigin", json!({"origin": format!("{s}://{h}"), "storageTypes": "all"}), |_| {}); }
    }
    // (a cookie is its name's, whatever the port)
    let name = |h: &str| h.split(':').next().unwrap_or(h).to_string();
    let (v2, host, base) = (v.clone(), name(host), name(base));
    ask(&v, "Storage.getCookies", json!({}), move |all| {
        for c in all.unwrap_or_default()["cookies"].as_array().into_iter().flatten() {
            let of = c["domain"].as_str().unwrap_or_default().trim_start_matches('.');
            let under = |a: &str, b: &str| a == b || a.ends_with(&format!(".{b}"));
            if !of.is_empty() && (under(&host, of) || under(of, &base)) { ask(&v2, "Network.deleteCookies", json!({"name": c["name"], "domain": c["domain"], "path": c["path"]}), |_| {}); }
        }
        // (one after the other: this is answered once all before it are done)
        ask(&v2, "Page.getFrameTree", json!({}), move |_| { let _ = done.send(Ok(String::new())); });
    });
}

/// A page's own question (`alert`, `confirm`, `prompt`), answered by tazuna (`asked`).
fn question(id: usize, a: ICoreWebView2ScriptDialogOpeningEventArgs) -> windows::core::Result<()> {
    // SAFETY: Edge's own objects, on the thread they were made on; the page waits until `later` is complete
    unsafe {
        let (mut kind, mut said, mut first) = (COREWEBVIEW2_SCRIPT_DIALOG_KIND::default(), PWSTR::null(), PWSTR::null());
        a.Kind(&mut kind)?;
        a.Message(&mut said)?;
        a.DefaultText(&mut first)?;
        let (said, first, later) = (take_pwstr(said), take_pwstr(first), a.GetDeferral()?);
        let kind = match kind {
            COREWEBVIEW2_SCRIPT_DIALOG_KIND_ALERT => "alert",
            COREWEBVIEW2_SCRIPT_DIALOG_KIND_CONFIRM => "confirm",
            COREWEBVIEW2_SCRIPT_DIALOG_KIND_PROMPT => "prompt",
            // ("Leave this page?": who opens another address means it)
            _ => { a.Accept()?; return later.Complete(); }
        };
        super::asked(id, kind, said, first, Box::new(move |yes| {
            if let Some(text) = yes {
                if kind == "prompt" { let _ = a.SetResultText(&HSTRING::from(text)); }
                let _ = a.Accept();
            }
            let _ = later.Complete();
        }));
    }
    Ok(())
}

/// Which view this is, as `asked` is told of it.
pub fn id(w: &wry::WebView) -> usize {
    let HWND(p) = w.hwnd();
    p as usize
}

/// Whether the keyboard is in this page.
pub fn has_keyboard(w: &wry::WebView) -> bool {
    KEYBOARD.with(|k| k.get() == id(w))
}

/// The keyboard into this page, where it is in the window: the user went to it.
pub fn keyboard(w: &wry::WebView, _: usize) {
    let shown = w.bounds().is_ok_and(|b| b.position.to_logical::<f64>(1.).x > AWAY / 2.);
    // SAFETY: on the main thread
    if shown { let _ = unsafe { w.controller().MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) }; }
}

/// The keyboard back to the window's own page.
pub fn keyboard_back(main: &tauri::WebviewWindow) {
    // SAFETY: the window's own web view, alive during this call on the main thread
    let _ = main.with_webview(|p| { let _ = unsafe { p.controller().MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) }; });
}

/// (a page is a child of the window as it is made)
pub fn window(_: &tauri::WebviewWindow) -> usize {
    0
}
