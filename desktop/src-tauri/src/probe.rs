//! The app asked over stdin, for tests (bench/browser/window.mjs); in no build that goes out (the feature `probe`). A line in
//! is one request with its `id`, a line out its answer or an event of the window. Requests: `act` (what the agent does on the
//! page), `win` (what the window asks of it), `raw` (a script in the page), `js` (one in the window), `keys` (who has the
//! keyboard), `silent` (macOS: that nothing of it is heard), `at` (where the window lies on the screen), `hand` (Windows: the pointer and the keys, as from the user's), `shot`
//! (macOS: a picture of the window, which is not in sight there).
use crate::web;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tauri::{Listener, Manager};

fn say(v: Value) {
    println!("{v}");
}

/// What the window is told of its page, as it is sent and in that order: a listener here gets it later, or after a newer one,
/// when something else is sent at the same moment (tauri keeps it back then; what goes to the window it never does).
pub fn told(is: &Value) {
    say(json!({"event": "tazuna-browser", "is": is}));
}

pub fn start(app: &tauri::App) {
    #[cfg(target_os = "macos")]
    unseen(app);
    for n in ["tazuna-browser-still", "tazuna-browser-open", "tazuna-browser-saved", "menu", "tazuna-view"] {
        app.listen_any(n, move |e| {
            let is: Value = serde_json::from_str(e.payload()).unwrap_or_default();
            if n != "tazuna-view" { return say(json!({"event": n, "is": is})); }
            if is["msg"]["type"] == "view" { say(json!({"event": "view", "tid": is["tid"], "cwd": is["msg"]["cwd"], "asking": is["msg"]["asking"], "activity": is["msg"]["activity"]})); }
        });
    }
    let app = app.handle().clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let (Ok(m), app) = (serde_json::from_str::<Value>(&line), app.clone()) else { continue };
            std::thread::spawn(move || one(&app, &m));
        }
        std::process::exit(0);
    });
}

fn one(app: &tauri::AppHandle, m: &Value) {
    let (id, tid, from) = (m["id"].clone(), m["tid"].as_str().unwrap_or("t1"), Instant::now());
    let Some(main) = app.get_webview_window("main") else { return };
    if let Some(js) = m["js"].as_str() {
        let _ = main.eval_with_callback(js, move |r| say(json!({"id": id, "ok": serde_json::from_str::<Value>(&r).unwrap_or_default()})));
        return;
    }
    if m["keys"] == true {
        let w = main.clone();
        let _ = app.run_on_main_thread(move || {
            let page = web::has_keyboard();
            let _ = main.with_webview(move |p| say(json!({"id": id, "ok": {"window": window_has(&w, &p, page), "page": page, "at": at()}})));
        });
        return;
    }
    #[cfg(target_os = "macos")]
    if m["silent"] == true { return silent(&main, id); }
    #[cfg(target_os = "macos")]
    if let Some(file) = m["shot"].as_str() { return shot(&main, id, file.to_string()); }
    let r = if let Some(code) = m["raw"].as_str() {
        web::ask(app, tid, code, Duration::from_secs(9))
    } else if m["win"].is_object() {
        web::from_window(app, tid, &m["win"]).map(|()| json!(true))
    } else if m["act"].is_object() {
        web::act(app, tid, &m["act"])
    } else if m["at"] == true {
        main.inner_position().map(|p| json!([p.x, p.y])).map_err(|e| e.to_string())
    } else {
        hand(&main, &m["hand"])
    };
    let ms = from.elapsed().as_millis() as u64;
    say(match r { Ok(v) => json!({"id": id, "ok": v, "ms": ms}), Err(e) => json!({"id": id, "err": e, "ms": ms}) });
}

/// Whether the keyboard is in the window's own page.
#[cfg(target_os = "macos")]
fn window_has(w: &tauri::WebviewWindow, _: &tauri::webview::PlatformWebview, _: bool) -> bool {
    // SAFETY: the window is alive, and this is the main thread
    let who = unsafe { w.ns_window().ok().and_then(|n| (*(n as *const objc2_app_kit::NSWindow)).firstResponder()) };
    who.is_some_and(|r| format!("{r:?}").contains("WryWebView"))
}

#[cfg(target_os = "linux")]
fn window_has(_: &tauri::WebviewWindow, p: &tauri::webview::PlatformWebview, _: bool) -> bool {
    gtk::prelude::WidgetExt::is_focus(&p.inner())
}

#[cfg(windows)]
fn window_has(_: &tauri::WebviewWindow, p: &tauri::webview::PlatformWebview, _: bool) -> bool {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::IsChild};
    let mut own = HWND::default();
    // SAFETY: the window's own web view, on its thread
    unsafe { p.controller().ParentWindow(&mut own).is_ok() && focused().is_some_and(|f| f == own || IsChild(own, f).as_bool()) }
}

/// The window with the keyboard, as Windows has it (of the program in front).
#[cfg(windows)]
fn focused() -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{GetGUIThreadInfo, GUITHREADINFO};
    let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // SAFETY: a whole struct with its size
    unsafe { GetGUIThreadInfo(0, &mut i) }.ok().map(|()| i.hwndFocus).filter(|h| !h.is_invalid())
}

/// Where the keyboard is, in Windows' own words: the kinds of windows from the one that has it up to the outermost.
#[cfg(windows)]
fn at() -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetClassNameW, GA_PARENT};
    let (mut all, mut w) = (Vec::new(), focused());
    while let Some(h) = w.filter(|h| !h.is_invalid() && all.len() < 9) {
        let mut name = [0u16; 64];
        // SAFETY: a window's handle, which may be gone by now: both say so
        let n = unsafe { GetClassNameW(h, &mut name) } as usize;
        all.push(format!("{}:{:x}", String::from_utf16_lossy(&name[..n]), h.0 as usize));
        w = Some(unsafe { GetAncestor(h, GA_PARENT) });
    }
    all.join(" < ")
}

#[cfg(not(windows))]
fn at() -> &'static str {
    ""
}

#[cfg(not(windows))]
fn hand(_: &tauri::WebviewWindow, _: &Value) -> Result<Value, String> {
    Err("not a request".into())
}

/// The user's own pointer and keys: `{to: [x, y]}` moves there and presses, `{keys: ["ctrl", "k"]}` holds all but the last,
/// `{text}` writes.
#[cfg(windows)]
fn hand(w: &tauri::WebviewWindow, m: &Value) -> Result<Value, String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let key = |vk: u16, unit: u16, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: unit,
        dwFlags: KEYBD_EVENT_FLAGS((if up { KEYEVENTF_KEYUP.0 } else { 0 }) | if vk == 0 { KEYEVENTF_UNICODE.0 } else { 0 }), ..Default::default() } } };
    let mouse = |flags| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, ..Default::default() } } };
    // SAFETY: whole INPUTs, and their size
    let send = |all: &[INPUT]| unsafe { SendInput(all, size_of::<INPUT>() as i32) } as usize == all.len();
    let done = if let Some(to) = m["to"].as_array() {
        let at = |i: usize| to.get(i).and_then(Value::as_f64).unwrap_or(0.);
        w.set_cursor_position(tauri::LogicalPosition::new(at(0), at(1))).map_err(|e| e.to_string())?;
        std::thread::sleep(Duration::from_millis(120));
        send(&[mouse(MOUSEEVENTF_LEFTDOWN), mouse(MOUSEEVENTF_LEFTUP)])
    } else if let Some(keys) = m["keys"].as_array() {
        let all: Vec<u16> = keys.iter().filter_map(Value::as_str).map(|k| match k { "ctrl" => 0x11, "shift" => 0x10, "escape" => 0x1B, "enter" => 0x0D, one => one.to_ascii_uppercase().bytes().next().unwrap_or(0).into() }).collect();
        send(&all.iter().map(|&k| key(k, 0, false)).chain(all.iter().rev().map(|&k| key(k, 0, true))).collect::<Vec<_>>())
    } else if let Some(text) = m["text"].as_str() {
        send(&text.encode_utf16().flat_map(|u| [key(0, u, false), key(0, u, true)]).collect::<Vec<_>>())
    } else {
        return Err("not a request".into());
    };
    if done { Ok(json!(true)) } else { Err("Windows took no input".into()) }
}

/// On the Mac the window is never in sight of who works there: no picture of the screen has it, no click reaches it. Nor is it
/// heard: checks that press Play, or open a page that sounds, beeped out of the user's Mac for days (2027-01-01).
#[cfg(target_os = "macos")]
fn unseen(app: &tauri::App) {
    let _ = app.handle().set_activation_policy(tauri::ActivationPolicy::Accessory);
    let Some(w) = app.get_webview_window("main") else { return };
    let Ok(n) = w.ns_window() else { return };
    // SAFETY: the window is alive, and this is the main thread
    unsafe {
        let n = &*(n as *const objc2_app_kit::NSWindow);
        n.setAlphaValue(0.);
        n.setIgnoresMouseEvents(true);
        n.setSharingType(objc2_app_kit::NSWindowSharingType::None);
        n.orderBack(None);
    }
    // (its page goes on as if it were seen)
    let _ = w.with_webview(|p| unsafe { let v = &*(p.inner() as *const objc2::runtime::AnyObject); let _: () = objc2::msg_send![v, _setWindowOcclusionDetectionEnabled: false]; let _: () = objc2::msg_send![v, _setPageMuted: 1isize]; });
}

/// What WebKit says of the sound of the window and of each page in it (1: none of it is heard; -1: it does not say).
#[cfg(target_os = "macos")]
fn silent(main: &tauri::WebviewWindow, id: Value) {
    let _ = main.with_webview(move |p| {
        // SAFETY: the web view is alive, and this is the main thread; the getter is asked for first
        let own: isize = unsafe { let v = &*(p.inner() as *const objc2::runtime::AnyObject); let has: bool = objc2::msg_send![v, respondsToSelector: objc2::sel!(_mediaMutedState)]; if has { objc2::msg_send![v, _mediaMutedState] } else { -1 } };
        let all = [vec![own], web::silent()].concat();
        say(json!({"id": id, "ok": all}));
    });
}

#[cfg(target_os = "macos")]
fn shot(main: &tauri::WebviewWindow, id: Value, file: String) {
    let _ = main.with_webview(move |p| {
        // SAFETY: the web view is alive, and this is the main thread
        let v = unsafe { &*(p.inner() as *const objc2_web_kit::WKWebView) };
        let done = block2::RcBlock::new(move |img: *mut objc2_app_kit::NSImage, _: *mut objc2_foundation::NSError| {
            // SAFETY: WebKit's picture, alive during this call
            let tiff = unsafe { img.as_ref() }.and_then(|i| i.TIFFRepresentation());
            say(json!({"id": id, "ok": tiff.is_some_and(|t| std::fs::write(&file, t.to_vec()).is_ok())}));
        });
        unsafe { v.takeSnapshotWithConfiguration_completionHandler(None, &done) };
    });
}
