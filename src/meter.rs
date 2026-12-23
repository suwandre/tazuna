//! What a run on SubRouter was charged (review 44). SubRouter answers a model with whichever of its providers it picks, each
//! at a price of its own (in its list of 2026-12-23 the dearest of a model is 11 times the cheapest in the middle case, 229
//! times for one), and neither the reply nor a header says which one or what it cost: only the account's request log does.
//! tazuna counts the cheapest, so a receipt and the spend cap were far too low. What the account has used so far can be
//! read with the key itself (`models::subrouter_used`, as its balance is): before a run and after it, the difference is
//! what the run was charged. It is taken only when it lies between what the run's tokens cost at the cheapest and at the
//! dearest provider (another program on the same account meanwhile does not), and only when the reading before it was in by
//! the time the first call was charged; else the run counts as at the cheapest, or at the part such a late reading shows,
//! and is said to be "at least" that.
//!
//! The account books a call seconds after it ended (0 to 5.3 s in two real runs, review 49): a run ends at once, "at least"
//! its cheapest price, and the figure follows once the account has it (`settle`). It was waited for before "Done", 1.3 s,
//! and the last call was still missing from it.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A figure counts once it was asked for this long after the run's last call and is the one of `BETWEEN` before: a booking
/// that comes later still shows as a change, and is waited for again, until `GIVE_UP`.
const BOOKED: Duration = Duration::from_millis(if cfg!(test) { 120 } else { 6000 });
const BETWEEN: Duration = Duration::from_millis(if cfg!(test) { 40 } else { 2000 });
const GIVE_UP: Duration = Duration::from_millis(if cfg!(test) { 400 } else { 15_000 });

/// Input, cached and output price, per token.
type Price = (f64, f64, f64);

type Reading = std::thread::JoinHandle<Option<f64>>;

/// What to add to what a run's calls on one route were counted at, and where that is from: "balance"; "rest_next", the next
/// run began before all of it was booked, and what came later is in that one's figure; "at_least".
type Part = std::thread::JoinHandle<(f64, &'static str)>;

/// The account, read on after a run has ended (`settle`).
struct Watch {
    /// The run that ended, with what was charged for it by the last figure (`now`).
    run: Mutex<Meter>,
    /// The next run's first call was charged: a figure from now on may have it in.
    over: AtomicBool,
    /// It was read to its end: nothing of the run is still to come.
    done: AtomicBool,
}

struct Meter {
    base: String,
    key: String,
    /// The model's lowest and highest price among SubRouter's providers.
    range: [Price; 2],
    /// The account's use before the run, being read.
    before: Option<Reading>,
    start: Option<f64>,
    /// It came after the first call was charged, and may have that call in it: what was charged since is a part of the run's
    /// ("about $0.50" stood at a run that cost $1.00, review 48).
    late: bool,
    /// This run's calls: as counted, at the cheapest and at the dearest provider.
    counted: f64,
    least: f64,
    most: f64,
    /// The account being read during the run (`over`), with `least` and `most` as they were then.
    asked: Option<(Reading, f64, f64)>,
    /// The last such reading: what was charged by then, and `most` then.
    seen: (f64, f64),
    /// The run before this one, while its bookings come in.
    last: Option<Arc<Watch>>,
    /// What it was counted at and the account had not booked by this one's first charge, and how much of it may still come:
    /// both in what the account says of this run.
    owed: (f64, f64),
    /// The account's last figure (`Watch`).
    now: Option<f64>,
}

thread_local! {
    /// The loop's own thread's; a subagent's calls are counted by the loop they report to.
    static METER: RefCell<Option<Meter>> = const { RefCell::new(None) };
    /// This run's calls on routes it has left (`switch`).
    static LEFT: RefCell<Vec<Part>> = const { RefCell::new(Vec::new()) };
    /// What the account said on top of every counted cost so far, and that figure when the task began (`more`).
    static MORE: RefCell<Arc<Mutex<f64>>> = RefCell::default();
    static MORE_BEFORE: Cell<f64> = const { Cell::new(0.0) };
    /// The last run's figure on its way (`wait`).
    static SETTLING: RefCell<Option<std::thread::JoinHandle<()>>> = const { RefCell::new(None) };
}

/// The calls from here on go to `model` at `url`. True where what they cost depends on a provider nobody names.
pub fn route(url: &str, key: &str, model: &str) -> bool {
    let m = crate::models::subrouter_base(url).and_then(|b| Some((b, crate::models::subrouter_range(model)?)));
    let on = m.is_some();
    METER.with_borrow_mut(|at| {
        // (the figure is the account's: another key of it, a fallback, goes on from the same one)
        let last = at.take().filter(|o| m.as_ref().is_some_and(|(b, _)| *b == o.base)).and_then(|o| o.last);
        *at = m.map(|(b, range)| Meter { last, ..Meter::new(b.into(), key.into(), range) });
    });
    on
}

/// The run goes on at another route: what its calls so far were charged is read beside it. `route`'s answer for the new one.
pub fn switch(url: &str, key: &str, model: &str) -> bool {
    if let Some(p) = part() {
        LEFT.with_borrow_mut(|l| l.push(p));
    }
    let on = route(url, key, model);
    read_before();
    on
}

/// A run begins: what the account has used before it is read beside its first call. `followup`: a round of the same task.
pub fn begin(followup: bool) {
    if !followup {
        MORE_BEFORE.set(MORE_BEFORE.get() + more());
    }
    read_before();
}

/// What the account said on top of the counted cost since the task began, for its cap. A run before it whose figure came
/// only since is in it: the cap was worked out without that (engine.rs `task_cap` reads the log once).
pub fn more() -> f64 {
    MORE.with_borrow(|m| *m.lock().unwrap()) - MORE_BEFORE.get()
}

fn read_before() {
    METER.with_borrow_mut(|m| if let Some(m) = m {
        (m.counted, m.least, m.most, m.seen, m.start, m.late, m.asked, m.owed) = (0.0, 0.0, 0.0, (0.0, 0.0), None, false, None, (0.0, 0.0));
        m.before = Some(m.read());
    });
}

/// A call answered: its uncached, cached and written tokens, and what it was counted at.
pub fn call([input, cached, out]: [u64; 3], counted: f64) {
    METER.with_borrow_mut(|m| if let Some(m) = m {
        m.began();
        // the run before: what the account booked of it by now is its, the rest falls to this one
        if let Some(w) = m.last.take() {
            let mut run = w.run.lock().unwrap();
            w.over.store(true, Ordering::SeqCst);
            if let Some(v) = run.now {
                (m.start, m.before) = (Some(m.start.map_or(v, |s| s.max(v))), None);
            }
            if m.start.is_some() {
                run.now = m.start;
            }
            if w.done.load(Ordering::SeqCst) {
                // nothing of it comes any more
            } else if let Some(booked) = run.charged(m.start).filter(|_| !run.late) {
                m.owed = ((run.counted - booked).max(0.0), (run.most + run.owed.1 - booked).max(0.0));
            } else {
                // how much of it is still to come nobody knows: this one's figure would have it in
                (m.start, m.before) = (None, None);
            }
        }
        m.late |= m.before.is_some();
        let at = |p: &Price| input as f64 * p.0 + cached as f64 * p.1 + out as f64 * p.2;
        m.counted += counted;
        m.least += at(&m.range[0]).min(counted);
        m.most += at(&m.range[1]).max(counted);
    });
}

impl Meter {
    fn new(base: String, key: String, range: [Price; 2]) -> Meter {
        Meter { base, key, range, before: None, start: None, late: false, counted: 0.0, least: 0.0, most: 0.0, asked: None, seen: (0.0, 0.0), last: None, owed: (0.0, 0.0), now: None }
    }

    /// The dearest provider asks more for this run's calls than the cheapest.
    fn spread(&self) -> bool {
        self.most > self.least * 1.001
    }

    /// What the account has used by now.
    fn read(&self) -> Reading {
        let (b, k) = (self.base.clone(), self.key.clone());
        std::thread::spawn(move || crate::models::subrouter_used(&b, &k))
    }

    /// The reading from before the run is in: the account is not read again before it.
    fn began(&mut self) -> bool {
        if let Some(h) = self.before.take_if(|h| h.is_finished()) {
            self.start = h.join().ok().flatten();
        }
        self.before.is_none()
    }

    /// What the account was charged since the run began, where it has used `now`.
    fn charged(&self, now: Option<f64>) -> Option<f64> {
        Some(now? - self.start? - self.owed.0)
    }

    /// The same, where the run's own tokens can explain it (`fits`).
    fn own(&self, now: Option<f64>, least: f64, most: f64, part: bool) -> Option<f64> {
        self.charged(now).filter(|c| fits(*c, least, most + self.owed.1, part))
    }
}

/// A charge the run's own tokens can explain, between the cheapest and the dearest provider (with room for rounding); a
/// `part` of it may be less.
fn fits(charged: f64, least: f64, most: f64, part: bool) -> bool {
    (part || charged >= least * 0.98) && charged <= most * 1.02
}

/// Whether a run that counts `spent` so far has reached `cap` by the account's figure. The account is read beside the next
/// call, and only while the calls since its last reading could have reached the cap at the dearest provider's price: a run
/// ends about a call late, and none waits for it.
pub fn over(spent: f64, cap: f64) -> bool {
    let spent = spent + more();
    METER.with_borrow_mut(|m| {
        let Some(m) = m else { return spent >= cap };
        if let Some((h, least, most)) = m.asked.take_if(|a| a.0.is_finished()) {
            let now = h.join().ok().flatten();
            if let Some(c) = m.own(now, least, most, m.late) {
                m.seen = (c, most);
            }
        }
        let before = spent - m.counted;
        let over = before + m.seen.0.max(m.counted) >= cap;
        if !over && m.asked.is_none() && m.began() && before + m.seen.0 + m.most - m.seen.1 >= cap {
            m.asked = Some((m.read(), m.least, m.most));
        }
        over
    })
}

/// The run that ends now has calls whose cost only the account knows: `settle` will say it.
pub fn settles() -> bool {
    LEFT.with_borrow(|l| !l.is_empty()) || METER.with_borrow(|m| m.as_ref().is_some_and(Meter::spread))
}

/// The run has ended, and nobody waits: once the account has booked its calls, `say` hears what to add to what they were
/// counted at and where that is from (`Part`). Not called for a run at one price (`settles`).
pub fn settle(say: impl FnOnce(f64, &'static str) + Send + 'static) {
    let mut parts = LEFT.take();
    parts.extend(part());
    if parts.is_empty() {
        return;
    }
    SETTLING.set(Some(std::thread::spawn(move || {
        let got: Vec<_> = parts.into_iter().map(|p| p.join().unwrap_or((0.0, "at_least"))).collect();
        // a floor anywhere makes the whole a floor; what one part passed on is in the next
        let from = if got.iter().any(|g| g.1 == "at_least") { "at_least" } else { got.last().map_or("at_least", |g| g.1) };
        say(got.iter().map(|g| g.0).sum(), from);
    })));
}

/// Until the last run's figure is said (`GIVE_UP` at most): for a process that ends with its answer.
pub fn wait() {
    if let Some(h) = SETTLING.take() {
        let _ = h.join();
    }
}

/// This run's calls on the route of now: the account is read until it has booked them.
fn part() -> Option<Part> {
    let (w, before) = METER.with_borrow_mut(|m| {
        let m = m.as_mut()?;
        let before = m.before.take();
        if !m.spread() {
            return None;
        }
        let run = Meter { start: m.start, late: m.late, counted: m.counted, least: m.least, most: m.most, owed: m.owed, ..Meter::new(m.base.clone(), m.key.clone(), m.range) };
        let w = Arc::new(Watch { run: Mutex::new(run), over: AtomicBool::new(false), done: AtomicBool::new(false) });
        m.last = Some(w.clone());
        (m.counted, m.least, m.most) = (0.0, 0.0, 0.0);
        Some((w, before))
    })?;
    let (ended, more) = (Instant::now(), MORE.with_borrow(Arc::clone));
    Some(std::thread::spawn(move || {
        if let Some(h) = before {
            let start = h.join().ok().flatten();
            w.run.lock().unwrap().start = start;
        }
        let (base, key) = { let m = w.run.lock().unwrap(); (m.base.clone(), m.key.clone()) };
        let over = || w.over.load(Ordering::SeqCst);
        let mut booked = false;
        while !booked && !over() && ended.elapsed() < GIVE_UP {
            let asked = Instant::now();
            let now = crate::models::subrouter_used(&base, &key);
            let mut m = w.run.lock().unwrap();
            if now.is_some() && !over() {
                booked = now == m.now && asked >= ended + BOOKED && (m.late || m.charged(now).is_none_or(|c| c >= m.least * 0.98));
                m.now = now;
            }
            drop(m);
            while !booked && !over() && asked.elapsed() < BETWEEN {
                std::thread::sleep(BETWEEN / 50);
            }
        }
        let m = w.run.lock().unwrap();
        w.done.store(!over(), Ordering::SeqCst);
        let floor = m.late || !booked;
        let got = match m.own(m.now, m.least, m.most, floor) {
            Some(c) if floor => ((c - m.counted).max(0.0), if over() && !m.late { "rest_next" } else { "at_least" }),
            Some(c) => (c - m.counted, "balance"),
            None => (0.0, "at_least"),
        };
        *more.lock().unwrap() += got.0;
        got
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// An account whose usage reads as each of `cents` in turn, the last one from then on.
    fn account(cents: Vec<f64>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut n = 0;
            for c in l.incoming() {
                let Ok(mut c) = c else { return };
                let mut b = [0u8; 2048];
                let k = c.read(&mut b).unwrap_or(0);
                let body = if String::from_utf8_lossy(&b[..k]).starts_with("GET /api/status") {
                    r#"{"data":{"quota_display_type":"USD"}}"#.to_string()
                } else {
                    n += 1;
                    format!(r#"{{"object":"list","total_usage":{}}}"#, cents[(n - 1).min(cents.len() - 1)])
                };
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        at
    }

    /// The cheapest provider asks $1, $0.10 and $4 per million, the dearest ten times that. The run's first reading is in.
    fn meter(base: String) {
        started(base);
        while METER.with_borrow(|m| m.as_ref().unwrap().before.as_ref().is_some_and(|h| !h.is_finished())) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn started(base: String) {
        let range = [(1e-6, 1e-7, 4e-6), (1e-5, 1e-6, 4e-5)];
        METER.set(Some(Meter::new(base, "k".into(), range)));
        begin(false);
    }

    /// The run ends: what is said of its cost, None where nothing is. `then`: what happens before that.
    fn settled(then: impl FnOnce()) -> Option<(f64, &'static str)> {
        let (tx, rx) = std::sync::mpsc::channel();
        let more = settles();
        let at = Instant::now();
        settle(move |add, from| tx.send((add, from)).unwrap());
        assert!(at.elapsed() < Duration::from_millis(100), "the run waits for nothing");
        then();
        wait();
        let got = rx.try_recv().ok();
        assert_eq!(got.is_some(), more);
        got
    }

    /// The account reads as `cents` from now on.
    fn set(at: &Arc<Mutex<f64>>, cents: f64) {
        *at.lock().unwrap() = cents;
    }

    /// An account that reads as it was last set.
    fn live_account(cents: f64) -> (Arc<Mutex<f64>>, String) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (at, now) = (format!("http://{}", l.local_addr().unwrap()), Arc::new(Mutex::new(cents)));
        let told = now.clone();
        std::thread::spawn(move || {
            for mut c in l.incoming().map_while(Result::ok) {
                let mut b = [0u8; 2048];
                let k = c.read(&mut b).unwrap_or(0);
                let body = if String::from_utf8_lossy(&b[..k]).starts_with("GET /api/status") { r#"{"data":{"quota_display_type":"USD"}}"#.to_string() }
                    else { format!(r#"{{"object":"list","total_usage":{}}}"#, told.lock().unwrap()) };
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        (now, at)
    }

    #[test]
    fn a_run_costs_what_its_account_was_charged() {
        // 100,000 in and 10,000 out: $0.14 at the cheapest, $1.40 at the dearest
        let run = || call([100_000, 0, 10_000], 0.14);
        for (what, cents, add, from) in [
            ("charged $0.50", vec![1000.0, 1050.0], 0.36, "balance"),
            ("booked a moment late", vec![1000.0, 1000.0, 1050.0], 0.36, "balance"),
            ("booked in parts, the last one after the time bookings take", vec![1000.0, 1020.0, 1020.0, 1030.0, 1040.0, 1050.0], 0.36, "balance"),
            ("another program spent $9 there meanwhile", vec![1000.0, 1900.0], 0.0, "at_least"),
            ("nothing booked", vec![1000.0], 0.0, "at_least"),
        ] {
            meter(account(cents));
            run();
            let got = settled(|| {}).unwrap();
            assert!((got.0 - add).abs() < 1e-9 && got.1 == from, "{what}: {got:?}");
        }
        meter("http://127.0.0.1:9".into());
        run();
        assert_eq!(settled(|| {}), Some((0.0, "at_least")), "the account does not answer");
        meter(account(vec![0.0]));
        assert_eq!(settled(|| {}), None, "no call");
        METER.set(None);
        run();
        assert_eq!(settled(|| {}), None, "no such route");
    }

    /// The next message goes out while the last one's bookings come in: what the account shows by that run's first charge is
    /// the last one's, and what comes later is counted once, in the next.
    #[test]
    fn a_booking_that_comes_after_the_next_run_began_is_counted_once() {
        let (cents, at) = live_account(1000.0);
        meter(at);
        call([100_000, 0, 10_000], 0.14);
        call([100_000, 0, 10_000], 0.14);
        let read = |c: f64| while METER.with_borrow(|m| m.as_ref().unwrap().last.as_ref().unwrap().run.lock().unwrap().now != Some(c / 100.0)) { std::thread::sleep(Duration::from_millis(2)) };
        // $0.50 each; the second is booked once the next run's first call has ended
        set(&cents, 1050.0);
        let first = settled(|| {
            read(1050.0);
            begin(false);
            call([100_000, 0, 10_000], 0.14);
            set(&cents, 1100.0);
        }).unwrap();
        assert!((first.0 - 0.22).abs() < 1e-9 && first.1 == "rest_next", "{first:?}");
        set(&cents, 1150.0);
        let next = settled(|| {}).unwrap();
        assert!((next.0 - 0.86).abs() < 1e-9 && next.1 == "balance", "{next:?}");
        assert!((0.42 + first.0 + next.0 - 1.5).abs() < 1e-9, "the three calls cost $1.50");
        // and where the account had booked nothing of the first by then: that stays at what it was counted at, and the next
        // one's figure is without it
        set(&cents, 1200.0);
        begin(false);
        while !METER.with_borrow_mut(|m| m.as_mut().unwrap().began()) {
            std::thread::sleep(Duration::from_millis(2));
        }
        call([100_000, 0, 10_000], 0.14);
        let first = settled(|| {
            read(1200.0);
            begin(false);
            call([100_000, 0, 10_000], 0.14);
        }).unwrap();
        assert_eq!(first, (0.0, "rest_next"));
        set(&cents, 1300.0);
        let next = settled(|| {}).unwrap();
        assert!((0.28 + next.0 - 1.0).abs() < 1e-9 && next.1 == "balance", "{next:?}");
        // a round of the same task: its cap knows what the round before it was charged on top; a new task's does not
        begin(true);
        assert!(over(0.14, 0.85) && !over(0.14, 0.9), "$0.14 and $0.72 on top");
        begin(false);
        assert!(!over(0.14, 1.0));
        // a cap reached by what was counted and what the account said together needs no answer from it
        begin(true);
        call([100_000, 0, 10_000], 0.14);
        MORE.with_borrow(|m| *m.lock().unwrap() += 0.8);
        assert!(over(0.28, 1.05) && !over(0.28, 1.1));
        // a run whose figure comes only after the next one has begun: that one's cap did not know it
        begin(false);
        MORE.with_borrow(|m| *m.lock().unwrap() += 0.9);
        assert!((more() - 0.9).abs() < 1e-9 && over(0.14, 1.0));
        METER.set(None);
    }

    /// A run whose start the account did not say, and the one after it: once the first is long booked nothing of it is in the
    /// second's figure; while it is not, nobody knows how much is.
    #[test]
    fn a_run_without_a_start_leaves_the_next_one_right() {
        for (waits, want) in [(true, (0.36, "balance")), (false, (0.0, "at_least"))] {
            let (cents, at) = live_account(1000.0);
            meter(at);
            METER.with_borrow_mut(|m| (m.as_mut().unwrap().before, m.as_mut().unwrap().start) = (None, None)); // it did not answer
            call([100_000, 0, 10_000], 0.14);
            set(&cents, 1050.0);
            let next = || {
                begin(false);
                while !METER.with_borrow_mut(|m| m.as_mut().unwrap().began()) {
                    std::thread::sleep(Duration::from_millis(2));
                }
                call([100_000, 0, 10_000], 0.14);
                set(&cents, 1100.0);
            };
            let first = settled(|| if !waits { next() });
            assert_eq!(first, Some((0.0, "at_least")));
            if waits { next() }
            let got = settled(|| {}).unwrap();
            assert!((got.0 - want.0).abs() < 1e-9 && got.1 == want.1, "{waits}: {got:?}");
        }
        METER.set(None);
    }

    /// The first call was charged before the account had said what was used before it: that figure may have the call in it.
    #[test]
    fn a_first_reading_that_comes_after_the_first_charge_shows_a_part() {
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        let real = account(vec![1050.0, 1100.0]);
        std::thread::spawn(move || {
            // answers nobody until told to, then as the account does
            let first = l.accept().unwrap().0;
            wait.recv().unwrap();
            for c in std::iter::once(first).chain(l.incoming().map_while(Result::ok)) {
                let (mut c, mut up) = (c, std::net::TcpStream::connect(real.trim_start_matches("http://")).unwrap());
                let mut b = [0u8; 2048];
                let k = c.read(&mut b).unwrap_or(0);
                let _ = up.write_all(&b[..k]);
                let _ = std::io::copy(&mut up, &mut c);
            }
        });
        started(at);
        call([100_000, 0, 10_000], 0.14);
        go.send(()).unwrap();
        call([100_000, 0, 10_000], 0.14);
        while !METER.with_borrow_mut(|m| m.as_mut().unwrap().began()) {
            std::thread::sleep(Duration::from_millis(2));
        }
        // the cap goes by that part, not by the cheapest price alone
        assert!(!over(0.28, 0.5));
        while METER.with_borrow(|m| m.as_ref().unwrap().asked.as_ref().is_some_and(|a| !a.0.is_finished())) {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(over(0.28, 0.5));
        let got = settled(|| {}).unwrap();
        assert!((got.0 - 0.22).abs() < 1e-9 && got.1 == "at_least", "the run cost $1.00, $0.50 of it after the reading: {got:?}");
        METER.set(None);
    }

    #[test]
    fn a_cap_goes_by_the_account_once_the_dearest_provider_would_reach_it() {
        meter(account(vec![1000.0, 1050.0]));
        call([100_000, 0, 10_000], 0.14);
        let asks = || METER.with_borrow(|m| m.as_ref().unwrap().asked.is_some());
        let answered = || while METER.with_borrow(|m| m.as_ref().unwrap().asked.as_ref().is_some_and(|a| !a.0.is_finished())) { std::thread::sleep(Duration::from_millis(2)) };
        assert!(!over(0.14, 2.0) && !asks(), "not even at the dearest");
        assert!(!over(0.14, 1.0) && asks(), "at the dearest it would: the account is read, and nobody waits");
        answered();
        assert!(!over(0.14, 1.0) && !asks(), "it says $0.50, and nothing ran since");
        assert!(over(0.14, 0.4) && over(1.14, 1.5), "what was spent before the run counts too");
        // another call: up to $1.40 more
        call([100_000, 0, 10_000], 0.14);
        assert!(!over(0.28, 2.0) && !asks() && !over(0.28, 1.6) && asks());
        METER.set(None);
        assert!(!over(0.9, 1.0), "no such route: the count alone");
    }

    #[test]
    fn a_route_left_in_the_middle_of_a_run_keeps_its_say() {
        meter(account(vec![1000.0, 1050.0]));
        call([100_000, 0, 10_000], 0.14);
        assert!(!switch("https://openrouter.ai/api/v1", "k", "m"));
        assert!(settles());
        let got = settled(|| {}).unwrap();
        assert!((got.0 - 0.36).abs() < 1e-9 && got.1 == "balance", "{got:?}");
        assert_eq!(settled(|| {}), None);
        // to another key of the same account, before it has booked the first call: each is counted once
        let (cents, at) = live_account(1000.0);
        meter(at.clone());
        call([100_000, 0, 10_000], 0.14);
        LEFT.with_borrow_mut(|l| l.push(part().unwrap()));
        METER.with_borrow_mut(|m| {
            let o = m.take().unwrap();
            *m = Some(Meter { last: o.last, ..Meter::new(at, "k2".into(), o.range) });
        });
        read_before();
        while !METER.with_borrow_mut(|m| m.as_mut().unwrap().began()) {
            std::thread::sleep(Duration::from_millis(2));
        }
        call([100_000, 0, 10_000], 0.14);
        set(&cents, 1100.0);
        let got = settled(|| {}).unwrap();
        assert!((got.0 - 0.72).abs() < 1e-9 && got.1 == "balance", "two calls of $0.50: {got:?}");
        METER.set(None);
    }
}
