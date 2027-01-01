//! The Mac's part of the browser (web.rs): what a page is asked and done to through WebKit itself. All of it on the main
//! thread, with the page's own WKWebView; what answers later does so through a `Sender`.
use objc2::{ffi, msg_send, rc::Retained, runtime::{AnyObject, Bool, Imp, NSObject, Sel}, sel, AnyThread, DefinedClass, MainThreadMarker};
use objc2_app_kit::{NSBackingStoreType, NSBitmapImageFileType, NSBitmapImageRep, NSEvent, NSEventModifierFlags, NSEventType, NSImage, NSImageCompressionFactor, NSWindow, NSWindowCollectionBehavior, NSWindowSharingType, NSWindowStyleMask};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSPoint, NSRange, NSRect, NSSet, NSSize, NSString};
use objc2_web_kit::{WKContentWorld, WKSnapshotConfiguration, WKUserScript, WKUserScriptInjectionTime, WKWebView, WKWebsiteDataRecord, WKWebsiteDataStore};
use std::sync::mpsc::Sender;
use wry::{WebViewBuilder, WebViewBuilderExtDarwin, WebViewExtMacOS};

type View = Retained<WKWebView>;

fn view(w: &wry::WebView) -> View {
    // (wry's own class, a WKWebView under it)
    Retained::into_super(w.webview())
}

fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("the browser's page is asked on the main thread")
}

pub fn ready() -> Result<(), String> {
    super::super::own_stores().map_err(|_| "The browser needs macOS 14 or later.".into())
}

/// A builder of pages whose sign-ins and storage are the browser's own.
pub fn builder() -> WebViewBuilder<'static> {
    // (Safari's own words before tazuna's: sites choose what they send by them, and this is Safari's engine)
    let own = super::super::mac_version().unwrap_or("17.0");
    WebViewBuilder::new().with_data_store_identifier(super::super::store_id("the browser"))
        .with_user_agent(format!("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{own} Safari/605.1.15 tazuna/{}", env!("CARGO_PKG_VERSION")))
}

/// The page, in the window, on its way to `url`.
pub fn build(b: WebViewBuilder<'_>, main: &tauri::WebviewWindow, url: &str, from: Option<&str>) -> Result<wry::WebView, String> {
    let w = if from.is_some() { b } else { b.with_url(url) }.build_as_child(main).map_err(|e| e.to_string())?;
    if from.is_some() {
        follow(&w, from, || ());
        w.load_url(url).map_err(|e| e.to_string())?;
    }
    questions(&w);
    no_keyboard_by_itself(&w);
    no_pages_behind(&w);
    Ok(w)
}

thread_local! {
    /// tazuna's own world on every page. Held on to: WebKit drops a world, with all that was in it, when nobody holds it, and
    /// the next call by the same name would get an empty one.
    static WORLD: Retained<WKContentWorld> = unsafe { WKContentWorld::worldWithName(&NSString::from_str("tazuna"), main_thread()) };
}

/// `code`, the body of an async function in tazuna's own world on the page, or among the page's own scripts: what it returns,
/// as text, once it does.
pub fn run(w: &wry::WebView, code: &str, among: bool, done: impl FnOnce(Result<String, String>) + 'static) {
    let done = std::cell::Cell::new(Some(done));
    let block = block2::RcBlock::new(move |r: *mut AnyObject, e: *mut NSError| {
        let Some(done) = done.take() else { return };
        // SAFETY: WebKit hands over either an object or an error, alive for this call; the object is a string (`page_code`)
        done(unsafe {
            if let Some(e) = e.as_ref() {
                let said: Option<Retained<AnyObject>> = msg_send![&*e.userInfo(), objectForKey: &*NSString::from_str("WKJavaScriptExceptionMessage")];
                let said: Option<Retained<NSString>> = said.map(|s| msg_send![&*s, description]);
                Err(said.map_or_else(|| "gone".to_string(), |s| s.to_string()))
            } else if r.is_null() {
                Ok("null".into())
            } else {
                let s: Retained<NSString> = msg_send![r, description];
                Ok(s.to_string())
            }
        });
    });
    // SAFETY: on the main thread, the view alive; the block is copied by WebKit
    unsafe {
        let go = |world: &WKContentWorld| view(w).callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(&NSString::from_str(code), None, None, world, Some(&block));
        if among { go(&WKContentWorld::pageWorld(main_thread())) } else { WORLD.with(|world| go(world)) }
    }
}

/// A press at a point of the page (its own pixels): a real mouse event, handed to this view alone; the user's pointer stays
/// where it is, and no window comes to the front.
pub fn press(w: &wry::WebView, x: f64, y: f64, times: isize) {
    let v = view(w);
    // SAFETY: on the main thread; events made for the view's own window
    unsafe {
        let zoom = v.pageZoom();
        let (x, y) = (x * zoom, y * zoom);
        let at = v.convertPoint_toView(NSPoint::new(x, if v.isFlipped() { y } else { v.frame().size.height - y }), None);
        let window = v.window().map_or(0, |w| w.windowNumber());
        let event = |kind, n| NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(kind, at, NSEventModifierFlags::empty(), 0.0, window, None, 0, n, 1.0);
        if let Some(e) = event(NSEventType::MouseMoved, 0) {
            v.mouseMoved(&e);
        }
        for n in 1..=times {
            if let (Some(down), Some(up)) = (event(NSEventType::LeftMouseDown, n), event(NSEventType::LeftMouseUp, n)) {
                v.mouseDown(&down);
                v.mouseUp(&up);
            }
        }
    }
}

/// Text into what has the page's cursor, as an input method puts it there: any language, any editor.
pub fn insert(w: &wry::WebView, text: &str) {
    let nowhere = NSRange { location: isize::MAX as usize, length: 0 };
    // SAFETY: NSTextInputClient's own method, which a WKWebView has; NSNotFound: at the cursor
    unsafe {
        let _: () = msg_send![&*view(w), insertText: &*NSString::from_str(text), replacementRange: nowhere];
    }
}

/// A key by its name ("Enter", "ArrowDown", "a"), with `mods` ("cmd", "shift", "alt", "ctrl") held.
pub fn key(w: &wry::WebView, name: &str, mods: &[&str]) -> Result<(), String> {
    let (letters, code) = key_of(name).ok_or_else(|| format!("no key called {name}"))?;
    let mut flags = NSEventModifierFlags::empty();
    if letters.starts_with(|c: char| ('\u{F700}'..='\u{F8FF}').contains(&c)) {
        flags |= NSEventModifierFlags::Function | NSEventModifierFlags::NumericPad;
    }
    for m in mods {
        flags |= match *m {
            "cmd" => NSEventModifierFlags::Command,
            "shift" => NSEventModifierFlags::Shift,
            "alt" => NSEventModifierFlags::Option,
            "ctrl" => NSEventModifierFlags::Control,
            _ => return Err(format!("no key called {m}")),
        };
    }
    let v = view(w);
    let s = NSString::from_str(&letters);
    let window = v.window().map_or(0, |w| w.windowNumber());
    {
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            if let Some(e) = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(kind, NSPoint::new(0., 0.), flags, 0.0, window, None, &s, &s, false, code) {
                if kind == NSEventType::KeyDown { v.keyDown(&e) } else { v.keyUp(&e) }
            }
        }
    }
    Ok(())
}

/// A key's letters and its place on the keyboard (kVK_…): a page reads both (`key`, `code`).
fn key_of(name: &str) -> Option<(String, u16)> {
    let (s, code) = match name.to_ascii_lowercase().as_str() {
        "enter" | "return" => ("\r", 36),
        "escape" | "esc" => ("\u{1b}", 53),
        "tab" => ("\t", 48),
        "backspace" => ("\u{7f}", 51),
        "delete" => ("\u{F728}", 117),
        "space" | " " => (" ", 49),
        "arrowup" | "up" => ("\u{F700}", 126),
        "arrowdown" | "down" => ("\u{F701}", 125),
        "arrowleft" | "left" => ("\u{F702}", 123),
        "arrowright" | "right" => ("\u{F703}", 124),
        "home" => ("\u{F729}", 115),
        "end" => ("\u{F72B}", 119),
        "pageup" => ("\u{F72C}", 116),
        "pagedown" => ("\u{F72D}", 121),
        one if one.chars().count() == 1 => {
            let c = one.chars().next()?;
            const AT: [(char, u16); 36] = [('a', 0), ('s', 1), ('d', 2), ('f', 3), ('h', 4), ('g', 5), ('z', 6), ('x', 7), ('c', 8), ('v', 9), ('b', 11), ('q', 12), ('w', 13), ('e', 14), ('r', 15), ('y', 16), ('t', 17), ('1', 18), ('2', 19), ('3', 20), ('4', 21), ('6', 22), ('5', 23), ('9', 25), ('7', 26), ('8', 28), ('0', 29), ('o', 31), ('u', 32), ('i', 34), ('p', 35), ('l', 37), ('j', 38), ('k', 40), ('n', 45), ('m', 46)];
            return Some((name.to_string(), AT.iter().find(|(k, _)| *k == c).map_or(0, |(_, n)| *n)));
        }
        _ => return None,
    };
    Some((s.into(), code))
}

/// What a page is doing right now.
pub fn now(w: &wry::WebView) -> super::Now {
    let v = view(w);
    // SAFETY: plain reads on the main thread
    unsafe {
        super::Now {
            loading: v.isLoading(),
            url: v.URL().and_then(|u| u.absoluteString()).map(|s| s.to_string()).unwrap_or_default(),
            title: v.title().map(|s| s.to_string()).unwrap_or_default(),
            back: v.canGoBack(),
            forward: v.canGoForward(),
            size: { let f = v.frame().size; let z = v.pageZoom(); (f.width / z, f.height / z) },
        }
    }
}

pub fn step(w: &wry::WebView, what: &str) {
    let v = view(w);
    // SAFETY: on the main thread
    unsafe {
        match what {
            "back" => drop(v.goBack()),
            "forward" => drop(v.goForward()),
            _ => v.stopLoading(),
        }
    }
}

thread_local! {
    /// Where a page is while the agent works on it and the window does not show it: a window of its own, wholly transparent,
    /// behind everything, in no list and no recording of windows. A page in a window that is minimized, or in none, gets no
    /// frames and slow timers: menus stop half open and long lists stay empty. (On the screen, not beside it: wry takes the
    /// window's screen as given where a page opens a window, and ends the app without one.)
    static ROOM: Retained<NSWindow> = {
        let at = NSRect::new(NSPoint::new(0., 0.), NSSize::new(1100., 800.));
        // SAFETY: on the main thread; kept for as long as the app runs, so never released by a close
        let w = unsafe { NSWindow::initWithContentRect_styleMask_backing_defer(main_thread().alloc(), at, NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered, false) };
        unsafe { w.setReleasedWhenClosed(false) };
        w.setExcludedFromWindowsMenu(true);
        w.setCollectionBehavior(NSWindowCollectionBehavior::Transient | NSWindowCollectionBehavior::IgnoresCycle | NSWindowCollectionBehavior::Stationary);
        w.setHasShadow(false);
        w.setAlphaValue(0.);
        w.setCanHide(false);
        w.setSharingType(NSWindowSharingType::None);
        w.setIgnoresMouseEvents(true);
        w
    };
}

/// The page in the window's panel, at `x`, `y` from its top left; or, with no `at`, in the room of its own.
pub fn put(w: &wry::WebView, window: usize, at: Option<(f64, f64)>, size: (f64, f64)) {
    let v = view(w);
    let size = NSSize::new(size.0, size.1);
    // SAFETY: the main window's own NSWindow, alive while a page of its is laid out; on the main thread
    let Some(main) = (unsafe { (window as *const NSWindow).as_ref() }) else { return };
    let home = if at.is_some() { main.contentView() } else { ROOM.with(|r| r.contentView()) };
    let Some(home) = home else { return };
    // (its own window is on the screen's list only while a page is in it)
    if at.is_none() { ROOM.with(|r| { r.setContentSize(size); r.orderBack(None); }) }
    // SAFETY: plain reads and moves of views on the main thread
    unsafe {
        if v.superview().is_none_or(|s| !std::ptr::addr_eq(Retained::as_ptr(&s), Retained::as_ptr(&home))) { home.addSubview(&v); }
    }
    let (x, y) = at.unwrap_or((0., 0.));
    let y = if home.isFlipped() { y } else { home.frame().size.height - y - size.height };
    v.setFrame(NSRect::new(NSPoint::new(x, y), size));
    if at.is_some() { ROOM.with(|r| if r.contentView().is_some_and(|c| c.subviews().is_empty()) { r.orderOut(None) }) }
}

/// A page the agent works on goes on as in sight, whatever lies over the window. (WebKit's own switch for this, which the
/// system's automation uses; not in its public headers, so it is asked for first. Without it a page behind another window
/// waits until it is seen.)
pub fn awake(w: &wry::WebView, on: bool) {
    let v = view(w);
    // SAFETY: a setter of a BOOL, called only where the view answers it
    unsafe {
        let has: bool = msg_send![&*v, respondsToSelector: sel!(_setWindowOcclusionDetectionEnabled:)];
        if has { let _: () = msg_send![&*v, _setWindowOcclusionDetectionEnabled: !on]; }
    }
}

/// `code` (page/sound.js) at the start of every page and frame from now on, among its own scripts; None: no more.
pub fn follow(w: &wry::WebView, code: Option<&str>, done: impl FnOnce() + 'static) {
    // SAFETY: on the main thread, plain calls of the view's own list of scripts
    unsafe {
        let all = view(w).configuration().userContentController();
        // (one alone cannot be taken out)
        let own = |s: &WKUserScript| s.source().to_string().starts_with(&super::SOUND[..60]);
        let kept: Vec<Retained<WKUserScript>> = all.userScripts().iter().filter(|s| !own(s)).collect();
        all.removeAllUserScripts();
        for s in kept { all.addUserScript(&s) }
        if let Some(code) = code {
            all.addUserScript(&WKUserScript::initWithSource_injectionTime_forMainFrameOnly(main_thread().alloc(), &NSString::from_str(code), WKUserScriptInjectionTime::AtDocumentStart, false));
        }
    }
    done();
}

/// The page is not heard, whatever it plays. (WebKit's own switch, as Safari's speaker in a tab uses it; asked for first.)
pub fn quiet(w: &wry::WebView, on: bool) {
    let v = view(w);
    // (the checks' window is never heard: probe.rs `unseen`)
    let on = on || cfg!(feature = "probe");
    // SAFETY: a setter of an option set (1: its sound), called only where the view answers it
    unsafe {
        let has: bool = msg_send![&*v, respondsToSelector: sel!(_setPageMuted:)];
        if has { let _: () = msg_send![&*v, _setPageMuted: isize::from(on)]; }
    }
}

#[cfg(feature = "probe")]
pub fn heard_state(w: &wry::WebView) -> isize {
    let v = view(w);
    // SAFETY: a getter of an option set, called only where the view answers it
    unsafe { let has: bool = msg_send![&*v, respondsToSelector: sel!(_mediaMutedState)]; if has { msg_send![&*v, _mediaMutedState] } else { -1 } }
}

objc2::define_class!(
    // SAFETY: NSObject asks nothing of what is made from it
    #[unsafe(super(NSObject))]
    #[ivars = Box<dyn Fn(bool)>]
    struct Ears;

    impl Ears {
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn changed(&self, _: *mut AnyObject, v: Option<&AnyObject>, _: *mut AnyObject, _: *mut std::ffi::c_void) {
            // SAFETY: the view that said so, asked before whether it knows this
            if let Some(v) = v { self.ivars()(unsafe { msg_send![v, _isPlayingAudio] }) }
        }
    }
);

/// `said`: whenever the page begins to play something, or stops. (Told by WebKit as Safari's tabs hear it; asked for first.)
pub fn hears(w: &wry::WebView, said: impl Fn(bool) + 'static) {
    let v = view(w);
    let ears = Ears::alloc().set_ivars(Box::new(said));
    // SAFETY: on the main thread. The view holds on to who is told (an associated object), and lets go of them itself: a view that
    // ends takes its own observers off
    unsafe {
        let ears: Retained<Ears> = msg_send![super(ears), init];
        let has: bool = msg_send![&*v, respondsToSelector: sel!(_isPlayingAudio)];
        if !has { return }
        let path = NSString::from_str("_isPlayingAudio");
        let _: () = msg_send![&*v, addObserver: &*ears, forKeyPath: &*path, options: 0usize, context: std::ptr::null_mut::<std::ffi::c_void>()];
        ffi::objc_setAssociatedObject(Retained::as_ptr(&v).cast_mut().cast(), sel!(_isPlayingAudio).name().as_ptr().cast(), Retained::as_ptr(&ears).cast_mut().cast(), ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    }
}

/// (a picture leaves the page's size alone here)
pub fn settle(_: &wry::WebView) {}

/// The page's corners as round as its frame in the window.
pub fn round(w: &wry::WebView, radius: f64) {
    let v = view(w);
    v.setWantsLayer(true);
    // SAFETY: the view has a layer now
    unsafe {
        let layer: *mut AnyObject = msg_send![&*v, layer];
        if !layer.is_null() {
            let _: () = msg_send![layer, setCornerRadius: radius];
            let _: () = msg_send![layer, setMasksToBounds: true];
        }
    }
}

/// A picture of the page (`part`: x, y, width, height of it alone), `scale` pixels for each of the page's.
/// `light`: for the eye alone, a tenth of the size (JPEG); else every pixel as it is (PNG).
pub fn picture(w: &wry::WebView, part: Option<[f64; 4]>, scale: f64, light: bool, done: Sender<Result<super::Shot, String>>) {
    let v = view(w);
    // SAFETY: on the main thread; the block is copied by WebKit and gets a picture or nothing
    unsafe {
        let zoom = v.pageZoom();
        let whole = v.frame().size;
        let [x, y, wide, high] = part.map_or([0., 0., whole.width, whole.height], |p| p.map(|n| n * zoom));
        let config = WKSnapshotConfiguration::new(main_thread());
        config.setRect(NSRect::new(NSPoint::new(x, y), NSSize::new(wide, high)));
        // (`snapshotWidth` counts points, of which the screen has one or two pixels each)
        let dense = v.window().map_or(1.0, |w| w.backingScaleFactor());
        config.setSnapshotWidth(Some(&NSNumber::new_f64((wide / zoom * scale / dense).round().max(1.0))));
        let block = block2::RcBlock::new(move |i: *mut NSImage, _: *mut NSError| {
            let _ = done.send(i.as_ref().and_then(|i| shot(i, light)).ok_or_else(|| "the page could not be drawn".into()));
        });
        v.takeSnapshotWithConfiguration_completionHandler(Some(&config), &block);
    }
}

unsafe fn shot(i: &NSImage, light: bool) -> Option<super::Shot> {
    let mut whole = NSRect::new(NSPoint::new(0., 0.), i.size());
    let drawn = i.CGImageForProposedRect_context_hints(&mut whole, None, None)?;
    let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &drawn);
    let bytes = if light {
        let how = NSDictionary::from_retained_objects(&[NSImageCompressionFactor], &[Retained::cast_unchecked::<AnyObject>(NSNumber::new_f64(0.82))]);
        rep.representationUsingType_properties(NSBitmapImageFileType::JPEG, &how)?
    } else {
        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())?
    };
    Some(super::Shot { bytes: bytes.to_vec(), size: (rep.pixelsWide() as u32, rep.pixelsHigh() as u32) })
}

/// Everything a site left here is deleted: its cookies (the sign-in), its storage. `host`: with what is under it, as the
/// system groups it ("x.com" for "www.x.com").
pub fn forget(w: &wry::WebView, host: &str, done: Sender<Result<String, String>>) {
    let host = host.to_string();
    // SAFETY: on the main thread; both blocks are copied by WebKit
    unsafe {
        let store: Retained<WKWebsiteDataStore> = view(w).configuration().websiteDataStore();
        let kinds: Retained<NSSet<NSString>> = WKWebsiteDataStore::allWebsiteDataTypes(main_thread());
        let (s, k) = (store.clone(), kinds.clone());
        store.fetchDataRecordsOfTypes_completionHandler(&kinds, &block2::RcBlock::new(move |all: std::ptr::NonNull<NSArray<WKWebsiteDataRecord>>| {
            let its: Vec<_> = all.as_ref().iter().filter(|r| { let n = r.displayName().to_string(); host == n || host.ends_with(&format!(".{n}")) }).collect();
            let done = done.clone();
            s.removeDataOfTypes_forDataRecords_completionHandler(&k, &NSArray::from_retained_slice(&its), &block2::RcBlock::new(move || { let _ = done.send(Ok(String::new())); }));
        }));
    }
}

/// A page's own questions (`alert`, `confirm`, `prompt`): without these WebKit answers "no" to each of them, unseen, and a
/// site's Delete does nothing at all. Added to the class of wry's delegate, which has none of the three.
fn questions(w: &wry::WebView) {
    type Done = *mut AnyObject;
    fn text(s: *mut NSString) -> String {
        // SAFETY: WebKit's own string, alive for the call
        unsafe { s.as_ref() }.map(|s| s.to_string()).unwrap_or_default()
    }
    extern "C-unwind" fn alert(_: &AnyObject, _: Sel, v: *mut WKWebView, said: *mut NSString, _: *mut AnyObject, done: Done) {
        // SAFETY: WebKit's own block, copied before this returns; called once, on the main thread
        let done = unsafe { block2::RcBlock::copy(done.cast::<block2::Block<dyn Fn()>>()) };
        super::asked(v as usize, "alert", text(said), String::new(), Box::new(move |_| if let Some(d) = done { d.call(()) }));
    }
    extern "C-unwind" fn confirm(_: &AnyObject, _: Sel, v: *mut WKWebView, said: *mut NSString, _: *mut AnyObject, done: Done) {
        // SAFETY: as above
        let done = unsafe { block2::RcBlock::copy(done.cast::<block2::Block<dyn Fn(Bool)>>()) };
        super::asked(v as usize, "confirm", text(said), String::new(), Box::new(move |a| if let Some(d) = done { d.call((Bool::new(a.is_some()),)) }));
    }
    extern "C-unwind" fn prompt(_: &AnyObject, _: Sel, v: *mut WKWebView, said: *mut NSString, first: *mut NSString, _: *mut AnyObject, done: Done) {
        // SAFETY: as above; the answer's string lives until the block has returned
        let done = unsafe { block2::RcBlock::copy(done.cast::<block2::Block<dyn Fn(*mut NSString)>>()) };
        super::asked(v as usize, "prompt", text(said), text(first), Box::new(move |a| if let Some(d) = done { let s = a.map(|a| NSString::from_str(&a)); d.call((s.as_ref().map_or(std::ptr::null_mut(), |s| Retained::as_ptr(s).cast_mut()),)) }));
    }
    type Three = extern "C-unwind" fn(&'static AnyObject, Sel, *mut WKWebView, *mut NSString, *mut AnyObject, Done);
    type Four = extern "C-unwind" fn(&'static AnyObject, Sel, *mut WKWebView, *mut NSString, *mut NSString, *mut AnyObject, Done);
    let v = view(w);
    // SAFETY: on the main thread, with each method's own signature; the delegate is wry's, alive as long as the view. WebKit
    // notes what a delegate answers when it is set, so it is set again
    unsafe {
        let d: *mut AnyObject = msg_send![&*v, UIDelegate];
        let Some(o) = d.as_ref() else { return };
        let class = std::ptr::from_ref(o.class()).cast_mut();
        let (a, c, p): (Three, Three, Four) = (alert, confirm, prompt);
        ffi::class_addMethod(class, sel!(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:), std::mem::transmute::<Three, Imp>(a), c"v@:@@@@?".as_ptr());
        ffi::class_addMethod(class, sel!(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:), std::mem::transmute::<Three, Imp>(c), c"v@:@@@@?".as_ptr());
        ffi::class_addMethod(class, sel!(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:), std::mem::transmute::<Four, Imp>(p), c"v@:@@@@@?".as_ptr());
        let _: () = msg_send![&*v, setUIDelegate: std::ptr::null_mut::<AnyObject>()];
        let _: () = msg_send![&*v, setUIDelegate: d];
    }
}

/// Which view this is, as `asked` is told of it.
pub fn id(w: &wry::WebView) -> usize {
    Retained::as_ptr(&view(w)) as usize
}

/// Whether the keyboard is in this page.
pub fn has_keyboard(w: &wry::WebView) -> bool {
    let v = view(w);
    v.window().and_then(|w| w.firstResponder()).is_some_and(|r| std::ptr::addr_eq(Retained::as_ptr(&r), Retained::as_ptr(&v)))
}

/// The keyboard is the user's: a page that puts its cursor somewhere by itself, or because the agent types there, does not
/// take it from what they are writing (WebKit gives a page the whole window's keyboard for a `focus()`). A click on the page
/// still does. WebKit's own switch, not in its public headers, so it is asked for first.
fn no_keyboard_by_itself(w: &wry::WebView) {
    let v = view(w);
    // SAFETY: a setter of a BOOL, called only where the view answers it
    unsafe {
        let has: bool = msg_send![&*v, respondsToSelector: sel!(_setShouldSuppressFirstResponderChanges:)];
        if has { let _: () = msg_send![&*v, _setShouldSuppressFirstResponderChanges: true]; }
    }
}

/// WebKit keeps the last two pages one has left whole in memory, for a quicker way back: a process and 70 to 150 MB each.
/// Here "back" loads the page again.
fn no_pages_behind(w: &wry::WebView) {
    // SAFETY: a setter of a BOOL, called only where the preferences answer it
    unsafe {
        let p = view(w).configuration().preferences();
        let has: bool = msg_send![&*p, respondsToSelector: sel!(_setUsesPageCache:)];
        if has { let _: () = msg_send![&*p, _setUsesPageCache: false]; }
    }
}

/// The keyboard into this page, where it is in the window: the user went to it.
pub fn keyboard(w: &wry::WebView, window: usize) {
    let v = view(w);
    if let Some(home) = v.window().filter(|h| Retained::as_ptr(h) as usize == window) { home.makeFirstResponder(Some(&v)); }
}

/// The keyboard back to the window's own page.
pub fn keyboard_back(main: &tauri::WebviewWindow) {
    let _ = main.with_webview(|p| {
        // SAFETY: the window's own web view, alive during this call on the main thread
        let Some(v) = (unsafe { (p.inner() as *const WKWebView).as_ref() }) else { return };
        if let Some(home) = v.window() { home.makeFirstResponder(Some(v)); }
    });
}

/// The main window as `put` takes it.
pub fn window(w: &tauri::WebviewWindow) -> usize {
    w.ns_window().map_or(0, |p| p as usize)
}
