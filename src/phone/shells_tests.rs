use super::*;
use crate::phone::tunnel::Mux;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::mpsc::channel;

fn plain(dir: &Path) -> CommandBuilder {
    let mut c = CommandBuilder::new(if cfg!(windows) { "cmd.exe" } else { "/bin/sh" });
    c.cwd(dir);
    c.env("PS1", "$ ");
    c.env("TERM", "xterm");
    c
}

/// Shells that are not the user's own, whose start may take a while and say anything.
pub fn there() -> Arc<Shells> {
    Arc::new(Shells::with(plain))
}

/// A line to `shells` as computer `pc`, the end here: it breaks when that is told to end.
fn line(pc: &'static str, shells: &Arc<Shells>) -> Arc<Mux> {
    let ((a_tx, a_rx), (b_tx, b_rx)) = (channel::<Vec<u8>>(), channel::<Vec<u8>>());
    let a = Arc::new(Mux::new(false, move |p| a_tx.send(p).is_ok()));
    let b = Arc::new(Mux::new(false, move |p| b_tx.send(p).is_ok()));
    let (at, shells) = (b.clone(), shells.clone());
    std::thread::spawn(move || {
        for p in a_rx {
            for (what, s) in at.took(&p).unwrap() {
                let (shells, leave) = (shells.clone(), shells.leave(pc));
                std::thread::spawn(move || shells.serve(pc, leave, &serde_json::from_str(&what).unwrap(), s));
            }
        }
        at.end();
    });
    let weak = Arc::downgrade(&a);
    std::thread::spawn(move || {
        for p in b_rx {
            let Some(a) = weak.upgrade() else { return };
            let _ = a.took(&p);
        }
    });
    a
}

/// A terminal here: what it says and hears.
pub struct Term {
    s: TcpStream,
    pub heard: Vec<u8>,
}

impl Term {
    pub fn new(ways: &Arc<Ways>, closed: &Closed, pc: &str, dir: &Path) -> Self {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let s = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (there, _) = l.accept().unwrap();
        let (ways, closed, m) = (ways.clone(), closed.clone(), json!({"pc": pc, "dir": dir, "cols": 80, "rows": 24}));
        std::thread::spawn(move || {
            carry(&ways, &closed, &m, there.try_clone().unwrap(), &there);
            let _ = there.shutdown(Shutdown::Both);
        });
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        Self { s, heard: vec![] }
    }

    fn says(&mut self, kind: u8, b: &[u8]) {
        put(&mut self.s, kind, b).unwrap();
    }

    pub fn types(&mut self, t: &str) {
        self.says(pty::INPUT, format!("{t}{}", if cfg!(windows) { "\r" } else { "\n" }).as_bytes());
    }

    /// What it wrote is kept. (Windows' terminal begins with the question where the cursor is, and waits for the answer.)
    fn hears(&mut self, b: &[u8]) {
        self.heard.extend(b);
        if b.windows(4).any(|w| w == b"\x1b[6n") {
            self.says(pty::INPUT, b"\x1b[1;1R");
        }
    }

    /// Until what it wrote holds `t`.
    pub fn until(&mut self, t: &str) -> String {
        loop {
            let s = String::from_utf8_lossy(&self.heard).into_owned();
            if s.contains(t) {
                return s;
            }
            match take(&mut self.s) {
                Ok((pty::OUTPUT, b)) => self.hears(&b),
                Ok(_) => {}
                Err(e) => panic!("{e}, before {t:?}: {s}"),
            }
        }
    }

    /// The next frame of `kind`.
    pub fn next(&mut self, kind: u8) -> Vec<u8> {
        loop {
            match take(&mut self.s).unwrap() {
                (k, b) if k == kind => return b,
                (pty::OUTPUT, b) => self.hears(&b),
                _ => {}
            }
        }
    }
}

fn soon(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn setting() -> (Arc<Shells>, Arc<Ways>, Closed, std::path::PathBuf) {
    (there(), Arc::default(), Closed::default(), crate::platform::plain_path(std::env::temp_dir().canonicalize().unwrap()))
}

/// What the shell answers is not what was typed.
pub const SUM: &str = if cfg!(windows) { "set /a 40+2" } else { "echo $((40+2))" };

#[test]
fn a_shell_there_works_in_its_folder_and_says_how_it_ended() {
    let (shells, ways, closed, dir) = setting();
    ways.set("pc", Some(line("pc", &shells)));
    let mut t = Term::new(&ways, &closed, "pc", &dir);
    assert_eq!(t.next(pty::FROM), [0; 8], "that it is there is said before anything of it");
    t.types(if cfg!(windows) { "cd" } else { "pwd" });
    t.until(dir.file_name().unwrap().to_str().unwrap());
    t.types(SUM);
    t.until("42");
    assert!(shells.any());
    t.types("exit 3");
    let v: Value = serde_json::from_slice(&t.next(pty::ENDED)).unwrap();
    assert_eq!(v["code"], 3);
    drop(t);
    soon("it is gone", || held(&shells.all).is_empty());
    assert!(!shells.any() && held(&closed).is_empty());
}

#[cfg(unix)]
#[test]
fn a_broken_line_loses_nothing_that_ran_there() {
    let (shells, ways, closed, dir) = setting();
    let mux = line("pc", &shells);
    ways.set("pc", Some(mux.clone()));
    let mut t = Term::new(&ways, &closed, "pc", &dir);
    t.types("i=0; while [ $i -lt 300 ]; do i=$((i+1)); echo \"line-$i.\"; sleep 0.005; done; echo all-$((5+5))");
    t.until("line-40.");
    ways.set("pc", None);
    mux.end();
    soon("it lets go", || held(&shells.all).iter().all(|s| held(&s.log).who == 0));
    std::thread::sleep(Duration::from_millis(400));
    ways.set("pc", Some(line("pc", &shells)));
    let all = t.until("all-10");
    let n: Vec<usize> = all.split("line-").filter_map(|l| l.split('.').next()?.parse().ok()).collect();
    assert_eq!(n, (1..=300).collect::<Vec<_>>());
    // what is typed after it is heard as before
    t.types(SUM);
    t.until("42");
    assert_eq!(held(&shells.all).len(), 1);
    // closing it ends it there
    t.says(pty::CLOSE, b"");
    soon("it is closed", || held(&shells.all).is_empty());
    assert!(held(&closed).is_empty());
}

#[test]
fn one_that_begins_as_it_is_taken_back_does_not_stay() {
    let (shells, _, _, dir) = setting();
    let begin = |leave, id: &str| shells.start("pc", leave, id, dir.to_str().unwrap(), 80, 24).map(|_| ()).map_err(|e| e.to_string());
    let was = shells.leave("pc");
    assert_eq!(begin(was, "a-shell-1"), Ok(()));
    shells.end_of("pc");
    assert_eq!(begin(was, "a-shell-2"), Err("It may have no terminal there any more.".into()), "asked for before, there after");
    assert!(!shells.any());
    let now = shells.leave("pc");
    assert_eq!((begin(now, "a-shell-3"), begin(now, "a-shell-3").is_err()), (Ok(()), true));
    // another computer's stay
    assert!(shells.start("mac", shells.leave("mac"), "a-shell-4", dir.to_str().unwrap(), 80, 24).is_ok());
    shells.end_of("pc");
    assert_eq!(held(&shells.all).iter().map(|s| s.pc.clone()).collect::<Vec<_>>(), ["mac"]);
}

#[cfg(unix)]
#[test]
fn a_flood_while_nobody_looks_is_cut_to_its_end() {
    let (shells, ways, closed, dir) = setting();
    let mux = line("pc", &shells);
    ways.set("pc", Some(mux.clone()));
    let mut t = Term::new(&ways, &closed, "pc", &dir);
    t.types("sleep 0.3; yes 0123456789abcdef | head -c 4000000; echo; echo the-$((1+1))-end");
    t.until("0.3");
    ways.set("pc", None);
    mux.end();
    soon("it ran on alone", || held(&shells.all).iter().all(|s| held(&s.log).end > 4_235_300));
    let had = t.heard.len();
    ways.set("pc", Some(line("pc", &shells)));
    let all = t.until("the-2-end");
    let new = all.len() - had;
    // (and what was on the way when it broke)
    assert!((KEPT - 4096..KEPT + (512 << 10)).contains(&new), "{new}");
    assert!(all.contains("\x1b[0m\r\n"));
}

#[test]
fn one_closed_while_the_other_could_not_be_reached_is_told_later() {
    let (shells, ways, closed, dir) = setting();
    let mux = line("pc", &shells);
    ways.set("pc", Some(mux.clone()));
    let mut t = Term::new(&ways, &closed, "pc", &dir);
    t.types(SUM);
    t.until("42");
    ways.set("pc", None);
    mux.end();
    soon("the line is off", || held(&shells.all).iter().all(|s| held(&s.log).who == 0));
    std::thread::sleep(Duration::from_millis(300));
    drop(t);
    soon("it is noted", || held(&closed).len() == 1);
    let (pc, id) = held(&closed).pop().unwrap();
    shells.close("another", &id);
    assert_eq!(held(&shells.all).len(), 1);
    shells.close(&pc, &id);
    assert!(held(&shells.all).is_empty());
}

#[test]
fn what_cannot_be_is_said_in_a_sentence() {
    let (shells, ways, closed, dir) = setting();
    ways.set("pc", Some(line("pc", &shells)));
    let mut t = Term::new(&ways, &closed, "pc", &dir.join("not there"));
    let said = String::from_utf8(t.next(pty::NONE)).unwrap();
    assert!(said.contains("not there"), "{said}");
    // one that has ended is not begun anew by coming back
    let s = ways.to("pc", Duration::from_secs(1), || true).unwrap().open(json!({"shell": "12345678", "at": 9}).to_string()).unwrap();
    let (kind, b) = take(&mut &s).unwrap();
    assert_eq!((kind, &b[..]), (pty::NONE, &b"This terminal has ended there."[..]));
    let s = ways.to("pc", Duration::from_secs(1), || true).unwrap().open(json!({"new": true}).to_string()).unwrap();
    assert_eq!(take(&mut &s).unwrap().0, pty::NONE);
    assert!(held(&shells.all).is_empty());
}

#[test]
fn a_computer_has_so_many_and_forgotten_ones_make_room() {
    let (shells, _, _, dir) = setting();
    let mux = line("pc", &shells);
    let open = |id: usize| {
        let s = mux.open(json!({"shell": format!("shell-{id:04}"), "dir": dir, "new": true}).to_string()).unwrap();
        let first = take(&mut &s).unwrap();
        (s, first)
    };
    let mut mine: Vec<_> = (0..MOST).map(open).collect();
    assert!(mine.iter().all(|(_, (k, _))| *k == pty::FROM));
    let (_, (kind, said)) = open(90);
    assert_eq!((kind, String::from_utf8(said).unwrap().contains("Close one first")), (pty::NONE, true));
    // (another computer has its own)
    let other = line("other", &shells);
    let s = other.open(json!({"shell": "of-the-other", "dir": dir, "new": true}).to_string()).unwrap();
    assert_eq!(take(&mut &s).unwrap().0, pty::FROM);
    drop(mine.remove(3));
    soon("it is let go", || held(&shells.all).iter().any(|s| held(&s.log).left.is_some()));
    let (_s, (kind, _)) = open(91);
    assert_eq!(kind, pty::FROM);
    assert!(!held(&shells.all).iter().any(|s| s.id == "shell-0003"));
    shells.end_of("pc");
    assert_eq!(held(&shells.all).iter().map(|s| s.pc.clone()).collect::<Vec<_>>(), ["other"]);
    shells.tidy();
    assert_eq!(held(&shells.all).len(), 1);
}
