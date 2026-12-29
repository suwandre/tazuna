use super::*;
use crate::phone::pages;
use std::sync::mpsc::channel;

const S: &[u8] = b"a word";

/// The other computer `pc`, reached in this process: what it is asked goes to `pages::serve`, as it may (`writes`).
fn there(ways: &Ways, pc: &str, writes: bool) {
    type Send = Box<dyn Fn(Vec<u8>) -> bool + std::marker::Send>;
    let slot: [Arc<Mutex<Option<Send>>>; 2] = Default::default();
    let side = |w: &Arc<Mutex<Option<Send>>>| {
        let w = w.clone();
        Arc::new(Mux::new(false, move |b| held(&w).as_ref().is_some_and(|f| f(b))))
    };
    let (a, b) = (side(&slot[0]), side(&slot[1]));
    for (i, to) in [(0, b.clone()), (1, a.clone())] {
        let (tx, rx) = channel::<Vec<u8>>();
        std::thread::spawn(move || {
            for p in rx {
                for (what, s) in to.took(&p).unwrap() {
                    let by = pages::By { pc: "mac".into(), writes };
                    std::thread::spawn(move || drop(pages::serve(S, &by, &serde_json::from_str(&what).unwrap(), s)));
                }
            }
        });
        *held(&slot[i]) = Some(Box::new(move |p| tx.send(p).is_ok()));
    }
    ways.set(pc, Some(a));
}

struct Answer {
    code: String,
    head: String,
    body: String,
}

fn ask(url: &str, more: &str) -> Answer {
    let (host, path) = url.strip_prefix("http://").unwrap().split_once('/').unwrap();
    let port = host.rsplit(':').next().unwrap();
    let mut c = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
    write!(c, "GET /{path} HTTP/1.1\r\nHost: {host}\r\n{more}\r\n").unwrap();
    let mut b = vec![];
    c.read_to_end(&mut b).unwrap();
    let t = String::from_utf8_lossy(&b).into_owned();
    let (head, body) = t.split_once("\r\n\r\n").unwrap();
    Answer { code: head[9..12].into(), head: head.to_ascii_lowercase(), body: body.into() }
}

/// The browser that opened `url`: its cookie, and where it was sent.
fn enter(url: &str) -> (String, String) {
    let a = ask(url, "");
    assert_eq!(a.code, "303", "{}", a.head);
    let of = |k: &str| a.head.lines().find_map(|l| l.strip_prefix(k)).unwrap().trim().to_string();
    let host = &url[..url[7..].find('/').unwrap() + 7];
    // (the names in it were made small above, its value is not)
    let raw = { let mut c = TcpStream::connect(format!("127.0.0.1:{}", host.rsplit(':').next().unwrap())).unwrap(); write!(c, "GET {} HTTP/1.1\r\nHost: {}\r\n\r\n", &url[host.len()..], &host[7..]).unwrap(); let mut t = String::new(); c.read_to_string(&mut t).unwrap(); t };
    let cookie = raw.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap().split(';').next().unwrap().to_string();
    assert!(of("set-cookie:").contains("httponly; samesite=lax"));
    (format!("Cookie: a=1; {cookie}\r\n"), format!("{host}{}", of("location:")))
}

/// A server there that says what it was asked, sends `/go` on, and speaks on an upgraded connection.
fn server() -> (u16, std::sync::mpsc::Receiver<String>) {
    let (l, (tx, rx)) = (TcpListener::bind("127.0.0.1:0").unwrap(), channel());
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let (first, h) = ws::head(&mut c).unwrap();
                let of = |k: &str| ws::header(&h, k).unwrap_or("-").to_string();
                let _ = tx.send(format!("{first}|{}|{}|{}|{}", of("host"), of("origin"), of("cookie"), of("connection")));
                if first.contains(" /go ") {
                    let _ = write!(c, "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{port}/there?a=1\r\nAccess-Control-Allow-Origin: {}\r\nContent-Length: 0\r\n\r\n", of("origin"));
                } else if of("upgrade") == "websocket" {
                    c.write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n").unwrap();
                    let mut b = [0; 4];
                    while c.read_exact(&mut b).is_ok() {
                        c.write_all(&b).unwrap();
                    }
                    let _ = tx.send("closed".into());
                } else {
                    let n = of("content-length").parse().unwrap_or(0);
                    let mut b = vec![0; n];
                    c.read_exact(&mut b).unwrap();
                    let _ = write!(c, "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nX-Two: a\r\nX-Two: b\r\n\r\nyou said {}", String::from_utf8_lossy(&b));
                }
            });
        }
    });
    (port, rx)
}

#[test]
fn a_folders_page_is_shown_to_the_browser_that_was_let_in_alone() {
    let b = std::env::temp_dir().join(format!("tz-near-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&b);
    std::fs::create_dir_all(b.join("docs")).unwrap();
    std::fs::write(b.join("docs/a b.html"), "<img src=big.png>").unwrap();
    std::fs::write(b.join("docs/big.png"), vec![b'x'; 2_500_000]).unwrap();
    let ways = Arc::new(Ways::default());
    let mut near = Near::new(ways.clone());
    there(&ways, "pc", false);
    let by = pages::By { pc: "mac".into(), writes: false };
    let v = pages::page(S, &by, &b, "docs/a b.html?q=ä", false).unwrap();
    let (page, url) = near.files("pc", "PC 1", &v).unwrap();
    let origin = page["origin"].as_str().unwrap().to_string();
    assert!(origin.starts_with("http://127.0.0.1:") && page["root"] == v["root"]["dir"] && page["pc"] == "pc");
    let (cookie, at) = enter(&url);
    assert_eq!(at, format!("{origin}/docs/a%20b.html?q=ä"), "where the first look leads");
    let a = ask(&at.replace('ä', "%C3%A4"), &cookie);
    assert!(a.code == "200" && a.body == "<img src=big.png>" && a.head.contains("connection: close"), "{}", a.head);
    assert_eq!(ask(&format!("{origin}/docs/big.png"), &cookie).body.len(), 2_500_000);
    // another browser, another site, a name that leads here, a made-up key, one that leads away
    let at = format!("{origin}/docs/a%20b.html");
    assert_eq!(ask(&at, "").code, "403");
    assert_eq!(ask(&at, "Cookie: tazuna_page_1=x\r\n").code, "403");
    // another conversation's tazuna, in the same browser: neither puts the other out
    let mut second = Near::new(ways.clone());
    let (theirs, their) = enter(&second.files("pc", "PC 1", &v).unwrap().1);
    let one = |c: &str| c.trim_start_matches("Cookie: a=1; ").to_string();
    let both = format!("{}; {}", cookie.trim_end(), one(&theirs));
    assert_ne!(one(&cookie).split('=').next(), one(&theirs).split('=').next(), "{both}");
    assert_eq!((ask(&at, &both).code, ask(&their.replace('ä', "%C3%A4"), &both).code, ask(&at, &theirs).code), ("200".into(), "200".into(), "403".into()));
    assert_eq!(ask(&at, "Origin: http://localhost:3000\r\n").code, "403");
    let port = origin.rsplit(':').next().unwrap();
    let mut c = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
    write!(c, "GET / HTTP/1.1\r\nHost: evil.example:{port}\r\n{cookie}\r\n").unwrap();
    let mut t = String::new();
    c.read_to_string(&mut t).unwrap();
    assert!(t.starts_with("HTTP/1.1 403"));
    assert_eq!(ask(&format!("{origin}/__tazuna?k=abc&to=/"), "").code, "403");
    let again = near.files("pc", "PC 1", &v).unwrap();
    assert_eq!(again.0["origin"], origin.as_str(), "the same address again");
    assert_eq!(ask(&again.1.replace("to=/", "to=//evil.example/"), "").code, "403");
    // what was loaded, for the question whether it changed
    assert_eq!(ask(&format!("{origin}/gone.css"), &cookie).code, "404");
    let l = near.loaded("pc", &origin).unwrap();
    assert_eq!(l["were"].as_array().unwrap().iter().map(|w| w[0].as_str().unwrap()).collect::<Vec<_>>(), ["/docs/a%20b.html", "/docs/big.png", "/gone.css"]);
    assert_eq!((pages::changed(S, &by, &l).unwrap(), near.loaded("other", &origin).is_none()), (json!(false), true));
    std::fs::write(b.join("docs/a b.html"), "new").unwrap();
    assert_eq!(pages::changed(S, &by, &l).unwrap(), json!(true));
    // the other computer goes, and the page is told so; and the address ends with it
    ways.set("pc", None);
    let w = ways.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        there(&w, "pc", false);
    });
    assert_eq!(ask(&at, &cookie).body, "new", "it came back meanwhile");
    near.tidy(None);
    assert_eq!(near.pages.len(), 1);
    near.tidy(Some("pc"));
    assert!(near.pages.is_empty() && TcpStream::connect(format!("127.0.0.1:{port}")).and_then(|mut c| { write!(c, "GET / HTTP/1.1\r\n\r\n")?; c.read(&mut [0; 9]) }).map_or(true, |n| n == 0));
    std::fs::remove_dir_all(b).unwrap();
}

#[test]
fn what_runs_there_hears_a_browser_as_it_does_at_home() {
    let ways = Arc::new(Ways::default());
    let mut near = Near::new(ways.clone());
    there(&ways, "pc", true);
    let (port, said) = server();
    // (the port is taken here: by the server itself, as this is one computer)
    let (page, url) = near.port("pc", "PC 1", port, "/cart?a=1").unwrap();
    let origin = page["origin"].as_str().unwrap().to_string();
    let here: u16 = origin.rsplit(':').next().unwrap().parse().unwrap();
    assert!(here != port && page["server"] == format!("localhost:{port}") && origin.starts_with("http://localhost:"));
    let (cookie, at) = enter(&url);
    assert_eq!(at, format!("{origin}/cart?a=1"));
    let a = ask(&at, &format!("{cookie}Origin: {origin}\r\nContent-Length: 7\r\nConnection: keep-alive\r\n\r\nhello"));
    assert_eq!((a.code.as_str(), a.body.contains("you said hello"), a.body.matches("x-two").count()), ("100", true, 2), "{}", a.body);
    assert_eq!(said.recv().unwrap(), format!("GET /cart?a=1 HTTP/1.1|localhost:{port}|http://localhost:{port}|a=1|close"));
    let a = ask(&format!("{origin}/go"), &format!("{cookie}Origin: {origin}\r\n"));
    assert!(a.head.contains(&format!("location: {origin}/there?a=1")) && a.head.contains(&format!("access-control-allow-origin: {origin}")), "{}", a.head);
    said.recv().unwrap();
    // a connection that stays open, both ways, until the browser lets go of it
    let mut c = TcpStream::connect(("127.0.0.1", here)).unwrap();
    write!(c, "GET /hmr HTTP/1.1\r\nHost: localhost:{here}\r\n{cookie}Connection: Upgrade\r\nUpgrade: websocket\r\n\r\n").unwrap();
    let (first, _) = ws::head(&mut c).unwrap();
    assert!(first.contains("101") && said.recv().unwrap().ends_with("|Upgrade"));
    for w in [b"ping", b"pong"] {
        let mut b = [0; 4];
        c.write_all(w).unwrap();
        c.read_exact(&mut b).unwrap();
        assert_eq!(&b, w);
    }
    drop(c);
    assert_eq!(said.recv_timeout(Duration::from_secs(5)).unwrap(), "closed");
    // a page of one server there asks another one there; nobody else does
    let (other, heard) = server();
    near.port("pc", "PC 1", other, "/").unwrap();
    let to = near.pages[1].origin();
    assert_eq!((ask(&format!("{to}/go"), &format!("Origin: {origin}\r\n")).code.as_str(), ask(&format!("{to}/go"), "Origin: http://localhost:9\r\n").code.as_str()), ("302", "403"));
    // (its own page has the cookie: who names that one alone is none)
    assert_eq!(ask(&format!("{to}/go"), &format!("Origin: {to}\r\n")).code, "403");
    assert!(heard.recv().unwrap().contains(&format!("|http://localhost:{port}|")), "it hears the address the page has there");
    // one whose port is free here has the same address
    // (not one the system gives to the tests beside this one)
    let from = 15_000 + u16::from_be_bytes(seal::random()) % 4_000;
    let free = (from..from + 500).find(|p| listen(*p).is_ok()).unwrap();
    let since = Instant::now();
    // (it was just tried, and a program that a test beside this one starts holds what is open here for a moment more)
    while !near.pages.iter().any(|p| p.here == free) {
        assert!(since.elapsed() < Duration::from_secs(5), "it is free");
        near.beside("pc", "PC 1", [free, port, free].into_iter());
    }
    assert_eq!(near.pages.iter().filter(|p| p.here == free).count(), 1);
    assert!(near.pages.len() == 3 && near.loaded("pc", &origin).is_none());
    drop(near);
    // (its listeners go a moment after)
    let since = Instant::now();
    while dial(free).is_ok() {
        assert!(since.elapsed() < Duration::from_secs(5), "it still listens");
        std::thread::sleep(Duration::from_millis(5));
    }
    let gone = ways.to("pc", Duration::ZERO, || true).unwrap().open(json!({"port": free}).to_string()).unwrap();
    let mut t = String::new();
    (&gone).read_to_string(&mut t).unwrap();
    assert!(t.starts_with("HTTP/1.1 502") && t.contains("Nothing answers there"), "{t}");
}

#[test]
fn one_that_may_only_read_opens_no_port_and_an_unknown_folder_nothing() {
    let ways = Arc::new(Ways::default());
    let mut near = Near::new(ways.clone());
    there(&ways, "pc", false);
    let (port, said) = server();
    let (_, url) = near.port("pc", "PC 1", port, "/").unwrap();
    let (cookie, at) = enter(&url);
    let a = ask(&at, &cookie);
    assert!(a.code == "502" && a.body.contains("No page came from PC 1") && said.try_recv().is_err(), "{}", a.body);
    let (_, url) = near.files("pc", "PC 1", &json!({"root": {"dir": "/", "all": "whole", "page": null}, "seal": "x", "path": "/etc/hosts"})).unwrap();
    let (cookie, at) = enter(&url);
    assert_eq!(ask(&at, &cookie).code, "502");
}
