use super::*;

const S: &[u8] = b"a word of this computer's";

/// A folder with a project in it: `shop`, with a page, what it is made of, and what is nobody's business.
fn place(name: &str) -> PathBuf {
    let b = std::env::temp_dir().join(format!("tz-far-pages-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&b);
    for (f, t) in [("shop/docs/my report.html", "<link href=style.css><img src=\"img/a.png\">"), ("shop/docs/style.css", "b{}"), ("shop/docs/img/a.png", "\u{89}PNG"), ("shop/index.html", "<meta charset=latin1>x"),
        ("shop/.env", "KEY=1"), ("shop/.git/config", "x"), ("shop/src/main.rs", "fn main() {}"), ("shop/data.json", "{}"), ("shop/film.mp4", "0123456789"), ("other/page.html", "<p>"), ("other/notes.py", "x"), ("other/key.html", "k")] {
        let p = b.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }
    platform::plain_path(b.canonicalize().unwrap())
}

/// The other computer of these checks, which may read alone or more.
fn by(writes: bool) -> By {
    By { pc: "mac".into(), writes }
}

/// What is answered to a request for `path`, its headers and its words.
fn get(v: &Value, path: &str, more: &[(&str, &str)]) -> (String, String, String) {
    let h: Vec<(String, String)> = more.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let mut a = answer(&v["root"], &format!("GET {path} HTTP/1.1"), &h);
    let mut t = a.text.clone().into_bytes();
    if let Some((f, from)) = &mut a.from {
        f.seek(SeekFrom::Start(*from)).unwrap();
        f.take(a.len).read_to_end(&mut t).unwrap();
    }
    (a.code[..3].into(), format!("{}\r\n{}", a.kind, a.head), String::from_utf8_lossy(&t).into_owned())
}

#[test]
fn a_page_of_the_chats_folder_is_shown_with_what_it_is_made_of_and_nothing_hidden() {
    let b = place("whole");
    let shop = b.join("shop");
    let v = page(S, &by(false), &shop, "docs/my report.html?x=1#top", false).unwrap();
    assert_eq!((v["path"].as_str(), v["root"]["all"].as_str(), v["root"]["dir"].as_str()), (Some("/docs/my%20report.html?x=1#top"), Some("whole"), Some(platform::plain_path(shop.clone()).to_str().unwrap())));
    for file in ["./docs/my%20report.html".to_string(), shop.join("docs").join("my report.html").to_string_lossy().into_owned(), format!("file://{}", shop.join("docs/my report.html").display())] {
        assert_eq!(page(S, &by(false), &shop, &file, false).map(|p| p["path"].clone()).ok(), Some(json!("/docs/my%20report.html")), "{file}");
    }
    let (code, h, t) = get(&v, "/docs/my%20report.html?x=1", &[]);
    assert!(code == "200" && h.starts_with("text/html; charset=utf-8\r\n") && t.contains("img/a.png"), "{code} {h}");
    assert_eq!((get(&v, "/docs/img/a.png", &[]).0, get(&v, "/data.json", &[]).0), ("200".into(), "200".into()));
    // (`/` is its index page, which says itself how it is written; `/docs` is a folder without one)
    let (code, h, _) = get(&v, "/", &[]);
    assert!(code == "200" && h.starts_with("text/html\r\n"), "{h}");
    assert!(get(&v, "/docs", &[]).1.contains("Location: /docs/\r\n") && get(&v, "/docs/", &[]).0 == "404");
    for path in ["/.env", "/%2Eenv", "/.git/config", "/docs/../.env", "/docs/%2e%2e/.env", "/../other/page.html", "/%2E%2E/other/page.html", "//etc/hosts", "///etc", "/%2Fetc", "/%2F%2Fserver/share/a.html", "/%5C%5Cserver/share", "//docs", "/docs\0", "/gone.html", "", "*"] {
        assert_eq!(get(&v, path, &[("sec-fetch-dest", "document")]).0, "404", "{path:?}");
    }
    // what no page is made of: for the user who opens it, not for a script
    assert_eq!((get(&v, "/src/main.rs", &[]).0, get(&v, "/src/main.rs", &[("sec-fetch-dest", "empty")]).0), ("404".into(), "404".into()));
    let (code, h, t) = get(&v, "/src/main.rs", &[("sec-fetch-dest", "document")]);
    assert!(code == "200" && h.starts_with("text/plain") && t == "fn main() {}");
    assert!(answer(&v["root"], "POST /data.json HTTP/1.1", &[]).code.starts_with("405"));
    for (file, why) in [("gone.html", "There is no gone.html there"), (".env", "Hidden files"), (".git/config", "Hidden files"), ("", "There is no"), ("../other/page.html", "Only pages from the chat's own folder"), ("//server/share/a.html", "There is no"), ("~///server/share/a.html", "There is no"), ("~/%2Fserver/share/a.html", "There is no")] {
        let e = page(S, &by(false), &shop, file, false).unwrap_err().to_string();
        assert!(e.contains(why), "{file}: {e}");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(b.join("other/page.html"), shop.join("link.html")).unwrap();
        std::os::unix::fs::symlink(shop.join(".env"), shop.join("env.txt")).unwrap();
        assert_eq!((get(&v, "/link.html", &[]).0, get(&v, "/env.txt", &[]).0), ("404".into(), "404".into()), "where a link leads counts");
    }
    std::fs::remove_dir_all(b).unwrap();
}

#[test]
fn a_page_elsewhere_brings_only_what_pages_are_made_of() {
    let b = place("parts");
    let (shop, at) = (b.join("shop"), b.join("other/page.html").to_string_lossy().into_owned());
    assert!(page(S, &by(false), &shop, &at, false).is_err());
    let v = page(S, &by(true), &shop, &at, false).unwrap();
    assert_eq!((v["root"]["all"].as_str(), v["path"].as_str()), (Some("parts"), Some("/page.html")));
    let all = |v: &Value| [("/page.html"), "/key.html", "/notes.py"].map(|p| get(v, p, &[("sec-fetch-dest", "document")]).0);
    assert_eq!(all(&v), ["200", "200", "404"]);
    // who may only read gets it where the conversation shows it, and beside it what it names alone; what was opened as more than
    // that is over with it, and nothing opens for another computer
    let r = page(S, &by(false), &shop, &at, true).unwrap();
    assert_eq!((r["root"]["all"].as_str(), all(&r)), (Some("named"), ["200", "404", "404"].map(String::from)));
    let has = |by: By, v: &Value| by.has(S, v).is_ok() && changed(S, &by, v).is_ok();
    assert_eq!((has(by(true), &v), has(by(false), &v), has(by(true), &r), has(by(false), &r)), (true, false, true, true));
    assert!(!has(By { pc: "phone".into(), writes: true }, &r));
    // no page: a file of settings a conversation happens to name; and nothing in a hidden folder, whoever asks
    std::fs::create_dir_all(b.join("other/.config/x")).unwrap();
    for f in ["other/keys.json", "other/.config/x/a.html", "other/.config/x/keys.json"] {
        std::fs::write(b.join(f), "x").unwrap();
    }
    for (file, why) in [("notes.py", "That is not a page."), ("keys.json", "That is not a page."), (".config/x/a.html", "Hidden files"), (".config/x/keys.json", "Hidden files")] {
        for writes in [false, true] {
            let e = page(S, &by(writes), &shop, &b.join("other").join(file).to_string_lossy(), true).unwrap_err().to_string();
            assert!(e.contains(why), "{file}: {e}");
        }
    }
    // where the folder is the home folder (or holds it) only what the page names
    let v = json!({"root": {"dir": b.join("shop/docs"), "all": "named", "page": "my%20report.html"}});
    std::fs::write(b.join("shop/docs/secret.html"), "x").unwrap();
    std::fs::create_dir_all(b.join("shop/docs/tax")).unwrap();
    std::fs::write(b.join("shop/docs/tax/a.png"), "x").unwrap();
    assert_eq!(["/my%20report.html", "/style.css", "/img/a.png", "/secret.html", "/tax/a.png"].map(|p| get(&v, p, &[]).0), ["200", "200", "200", "404", "404"]);
    std::fs::remove_dir_all(b).unwrap();
}

#[test]
fn a_film_comes_in_parts_and_a_file_that_did_not_change_not_again() {
    let b = place("parts-of");
    let v = page(S, &by(false), &b.join("shop"), "index.html", false).unwrap();
    let part = |r: &str| {
        let (code, h, t) = get(&v, "/film.mp4", &[("range", r)]);
        (code, h.lines().find_map(|l| l.strip_prefix("Content-Range: ")).unwrap_or_default().to_string(), t)
    };
    let is = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
    assert_eq!(part("bytes=2-4"), is("206", "bytes 2-4/10", "234"));
    assert_eq!(part("bytes=7-"), is("206", "bytes 7-9/10", "789"));
    assert_eq!(part("bytes=-3"), is("206", "bytes 7-9/10", "789"));
    assert_eq!(part("bytes=8-99"), is("206", "bytes 8-9/10", "89"));
    assert_eq!(part("bytes=10-"), is("416", "bytes */10", ""));
    assert_eq!(part("lines=1-2"), is("200", "", "0123456789"));
    let tag = get(&v, "/film.mp4", &[]).1.lines().find_map(|l| l.strip_prefix("ETag: ").map(String::from)).unwrap();
    assert_eq!((get(&v, "/film.mp4", &[("if-none-match", &tag)]).0, get(&v, "/film.mp4", &[("if-none-match", "\"x\"")]).0), ("304".into(), "200".into()));
    assert_eq!((get(&v, "/film.mp4", &[("range", "bytes=1-1"), ("if-range", &tag)]).0, get(&v, "/film.mp4", &[("range", "bytes=1-1"), ("if-range", "\"x\"")]).0), ("206".into(), "200".into()));
    // whether something of a page is another one now
    let asked = |were: Value| changed(S, &by(false), &json!({"root": v["root"], "seal": v["seal"], "were": were})).unwrap();
    assert_eq!((asked(json!([["/film.mp4", tag], ["/gone.png", ""]])), asked(json!([["/gone.png", "\"1\""]]))), (json!(false), json!(true)));
    std::fs::write(b.join("shop/gone.png"), "x").unwrap();
    assert_eq!(asked(json!([["/film.mp4", tag], ["/gone.png", ""]])), json!(true));
    std::fs::write(b.join("shop/film.mp4"), "01234567890").unwrap();
    assert_eq!(asked(json!([["/film.mp4", tag]])), json!(true));
    // a folder nobody sealed here
    let mut other = v["root"].clone();
    other["dir"] = json!(b.join("other"));
    assert!(changed(S, &by(false), &json!({"root": other, "seal": v["seal"], "were": []})).is_err() && changed(b"x", &by(false), &json!({"root": v["root"], "seal": v["seal"], "were": []})).is_err());
    std::fs::remove_dir_all(b).unwrap();
}

/// Where nothing listens the answer is there at once, and so is a server on `::1` alone (Windows would take two seconds over
/// each no).
#[test]
fn a_port_here_answers_at_once_or_not_at_all() {
    let quick = |f: &dyn Fn()| {
        let t = std::time::Instant::now();
        f();
        assert!(t.elapsed() < Duration::from_millis(900), "took {:?}", t.elapsed());
    };
    quick(&|| assert!(dial(1).is_err()));
    for at in ["127.0.0.1:0", "[::1]:0"] {
        // (Some computers have no second address. And another test's server may have the same number on 127.0.0.1, which is
        // asked first: then another port.)
        let alone = |l: &std::net::TcpListener| l.local_addr().is_ok_and(|a| a.is_ipv4() || local(&([127, 0, 0, 1], a.port()).into()).is_err());
        let Some(l) = (0..20).map_while(|_| std::net::TcpListener::bind(at).ok()).find(alone) else { continue };
        let port = l.local_addr().unwrap().port();
        quick(&|| {
            let mut c = dial(port).unwrap();
            assert_eq!(c.peer_addr().unwrap(), l.local_addr().unwrap());
            c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            c.set_nodelay(true).unwrap();
            let (mut there, _) = l.accept().unwrap();
            let mut b = [0; 4];
            c.write_all(b"ping").unwrap();
            there.read_exact(&mut b).unwrap();
            there.write_all(&b).unwrap();
            drop(there);
            let mut all = vec![];
            c.try_clone().unwrap().read_to_end(&mut all).unwrap();
            assert_eq!(all, b"ping");
        });
    }
}

#[test]
fn what_runs_here_is_told_by_its_project() {
    let lsof_says = "p812\ncnode\nn127.0.0.1:5173\nn[::1]:5173\np900\ncpostgres\nn*:5432\np1000\ncx\nn*:80\n";
    assert_eq!(lsof(lsof_says), [(812, "node".into(), 5173), (900, "postgres".into(), 5432)]);
    let tcp = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0100007F:1435 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 4242 1\n   1: 0100007F:1F90 0100007F:0050 01 00000000:00000000 00:00000000 00000000  1000        0 4243 1\n";
    assert_eq!(proc_net(tcp), [(4242, 5173)]);
    let win = "5173\tnode.exe\t\"C:\\Program Files\\nodejs\\node.exe\" \"C:\\Users\\Ann Lee\\code\\shop\\node_modules\\.bin\\\\..\\vite\\bin\\vite.js\"\r\n8000\tpython.exe\tpython -m http.server 8000\r\n\
        49664\tlsass.exe\t\r\n3000\tserver.exe\tC:/Users/Ann Lee/code/api/target/debug/server.exe --port 3000\r\n6463\tDiscord.exe\t\"C:\\Users\\Ann Lee\\AppData\\Local\\Discord\\Discord.exe\"\r\n";
    let said = windows_said(win, "C:\\Users\\Ann Lee", &[]);
    assert_eq!(said, [(5173, "shop, vite".into()), (8000, "python".into()), (3000, "api, server".into())]);
    // a project beside the home folder, once tazuna worked in it
    let win = "5174\tnode.exe\t\"C:\\Program Files\\nodejs\\node.exe\" \"D:\\Code\\shop\\node_modules\\vite\\bin\\vite.js\"\n8080\tapi.exe\tD:\\code\\shop\\target\\debug\\api.exe\n8081\tother.exe\tD:\\code\\shopping\\other.exe\n";
    assert_eq!(windows_said(win, "C:\\Users\\Ann", &["D:\\code\\shop".into()]), [(5174, "shop, vite".into()), (8080, "shop, api".into())]);
    assert_eq!(windows_said(win, "C:\\Users\\Ann", &[]), [(5174, "node".into())]);
    let home = platform::home().unwrap();
    let known = [PathBuf::from("/work/shop"), home.clone(), PathBuf::from("/")];
    for (dir, mine) in [(home.join("code/shop"), true), (home.clone(), false), (home.join("Library/x"), false), ("/work/shop/api".into(), true), ("/work/shopping".into(), false), ("/".into(), false), ("/usr/lib".into(), false)] {
        assert_eq!(cfg!(windows) || own(&dir, &known) == mine, true, "{}", dir.display());
    }
    // one that answers a browser, and one that does not
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let t = std::thread::spawn(move || {
        for says in ["HTTP/1.0 404 Not Found\r\n\r\n", "-ERR what\r\n"] {
            let (mut c, _) = l.accept().unwrap();
            let _ = ws::head(&mut c);
            c.write_all(says.as_bytes()).unwrap();
        }
    });
    assert_eq!((answers(port), answers(port)), (true, false));
    t.join().unwrap();
    // tazuna's own are nobody's project
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, here) = (l.local_addr().unwrap().port(), std::env::current_dir().unwrap());
    assert!(!listening(&[here]).iter().any(|s| s.0 == port));
    #[cfg(windows)]
    {
        let (all, since) = (asked(0), std::time::Instant::now());
        let line = all.lines().find(|l| l.starts_with(&format!("{port}\t"))).unwrap_or_else(|| panic!("{port} is not in\n{all}"));
        let own = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        assert!(line.split('\t').nth(1) == Some(&own) && line.split('\t').nth(2).unwrap().contains(own.trim_end_matches(".exe")), "{line}");
        assert!(!asked(std::process::id()).contains(&format!("{port}\t")) && since.elapsed() < Duration::from_secs(2), "{:?}", since.elapsed());
    }
    assert_eq!(answers_at(1).unwrap_err().to_string(), "Nothing runs on localhost:1 there.");
}
