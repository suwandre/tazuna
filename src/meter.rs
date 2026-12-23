//! What a run on SubRouter was charged (review 44). SubRouter answers a model with whichever of its providers it picks, each
//! at a price of its own (in its list of 2026-12-23 the dearest of a model is 11 times the cheapest in the middle case, 229
//! times for one), and neither the reply nor a header says which one or what it cost: only the account's request log does.
//! tazuna counts the cheapest, so a receipt and the spend cap were far too low. What the account has used so far can be
//! read with the key itself (`models::subrouter_used`, as its balance is): before a run and after it, the difference is
//! what the run was charged. It is taken only when it lies between what the run's tokens cost at the cheapest and at the
//! dearest provider (another program on the same account meanwhile, or a booking that comes late, does not), and only when
//! the reading before it was in by the time the first call was charged; else the run counts as at the cheapest, or at the
//! part such a late reading shows, and is said to be "at least" that.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

/// Input, cached and output price, per token.
type Price = (f64, f64, f64);

type Reading = std::thread::JoinHandle<Option<f64>>;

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
}

thread_local! {
    /// The loop's own thread's; a subagent's calls are counted by the loop they report to.
    static METER: RefCell<Option<Meter>> = const { RefCell::new(None) };
    /// Where the cost of this run's calls on a route it has left is from (`switch`).
    static LEFT: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// The calls from here on go to `model` at `url`. True where what they cost depends on a provider nobody names.
pub fn route(url: &str, key: &str, model: &str) -> bool {
    let m = crate::models::subrouter_base(url).and_then(|b| Some((b, crate::models::subrouter_range(model)?)));
    let on = m.is_some();
    METER.with_borrow_mut(|at| *at = m.map(|(b, range)| Meter { base: b.into(), key: key.into(), range, before: None, start: None, late: false, counted: 0.0, least: 0.0, most: 0.0, asked: None, seen: (0.0, 0.0) }));
    on
}

/// The run goes on at another route: what its calls so far were charged is settled first. What to add to their cost, and
/// `route`'s answer for the new one.
pub fn switch(url: &str, key: &str, model: &str) -> (f64, bool) {
    let left = settle(true);
    let on = route(url, key, model);
    begin();
    LEFT.set(left.map(|x| x.1));
    (left.map_or(0.0, |x| x.0), on)
}

/// A run begins: what the account has used before it is read beside its first call.
pub fn begin() {
    LEFT.set(None);
    METER.with_borrow_mut(|m| if let Some(m) = m {
        (m.counted, m.least, m.most, m.seen, m.start, m.late, m.asked) = (0.0, 0.0, 0.0, (0.0, 0.0), None, false, None);
        m.before = Some(m.read());
    });
}

/// A call answered: its uncached, cached and written tokens, and what it was counted at.
pub fn call([input, cached, out]: [u64; 3], counted: f64) {
    METER.with_borrow_mut(|m| if let Some(m) = m {
        m.late |= !m.began(false);
        let at = |p: &Price| input as f64 * p.0 + cached as f64 * p.1 + out as f64 * p.2;
        m.counted += counted;
        m.least += at(&m.range[0]).min(counted);
        m.most += at(&m.range[1]).max(counted);
    });
}

impl Meter {
    /// What the account has used by now.
    fn read(&self) -> Reading {
        let (b, k) = (self.base.clone(), self.key.clone());
        std::thread::spawn(move || crate::models::subrouter_used(&b, &k))
    }

    /// The reading from before the run is in (waited for in `settle`): the account is not read again before it.
    fn began(&mut self, wait: bool) -> bool {
        if let Some(h) = self.before.take_if(|h| wait || h.is_finished()) {
            self.start = h.join().ok().flatten();
        }
        self.before.is_none()
    }

    /// What the account was charged since the run began, where it has used `now`.
    fn charged(&self, now: Option<f64>) -> Option<f64> {
        Some(now? - self.start?)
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
    METER.with_borrow_mut(|m| {
        let Some(m) = m else { return false };
        if let Some((h, least, most)) = m.asked.take_if(|a| a.0.is_finished()) {
            let now = h.join().ok().flatten();
            if let Some(c) = m.charged(now).filter(|c| fits(*c, least, most, m.late)) {
                m.seen = (c, most);
            }
        }
        let before = spent - m.counted;
        let over = before + m.seen.0 >= cap;
        if !over && m.asked.is_none() && m.began(false) && before + m.seen.0 + m.most - m.seen.1 >= cap {
            m.asked = Some((m.read(), m.least, m.most));
        }
        over
    })
}

/// The run has ended: what to add to what it was counted at, and where that is from ("balance"), or 0 and "at_least".
/// None: one price, nothing to correct. A booking may come a moment after the reply; not waited for after a stop.
pub fn settle(stopped: bool) -> Option<(f64, &'static str)> {
    let left = LEFT.take().map(|from| (0.0, from));
    let now = settle_here(stopped);
    // a floor anywhere makes the whole a floor
    if left.is_some_and(|l| l.1 == "at_least") { Some((now.map_or(0.0, |n| n.0), "at_least")) } else { now.or(left) }
}

fn settle_here(stopped: bool) -> Option<(f64, &'static str)> {
    METER.with_borrow_mut(|m| {
        let m = m.as_mut()?;
        let (counted, spread) = (m.counted, m.most > m.least * 1.001);
        if !spread {
            m.before = None;
            return None;
        }
        m.began(true);
        let until = Instant::now() + Duration::from_millis(if stopped { 0 } else { 1200 });
        let charged = loop {
            let now = crate::models::subrouter_used(&m.base, &m.key);
            let c = m.charged(now);
            if c.is_none_or(|c| c >= m.least * 0.98) || Instant::now() >= until {
                break c;
            }
            std::thread::sleep(Duration::from_millis(400));
        };
        let got = charged.filter(|c| fits(*c, m.least, m.most, m.late));
        (m.counted, m.least, m.most) = (0.0, 0.0, 0.0);
        Some(match got {
            Some(c) if m.late => ((c - counted).max(0.0), "at_least"),
            Some(c) => (c - counted, "balance"),
            None => (0.0, "at_least"),
        })
    })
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
        METER.set(Some(Meter { base, key: "k".into(), range, before: None, start: None, late: false, counted: 0.0, least: 0.0, most: 0.0, asked: None, seen: (0.0, 0.0) }));
        begin();
    }

    #[test]
    fn a_run_costs_what_its_account_was_charged() {
        // 100,000 in and 10,000 out: $0.14 at the cheapest, $1.40 at the dearest
        let run = || call([100_000, 0, 10_000], 0.14);
        for (what, cents, add, from) in [
            ("charged $0.50", vec![1000.0, 1050.0], 0.36, "balance"),
            ("booked a moment late", vec![1000.0, 1000.0, 1050.0], 0.36, "balance"),
            ("another program spent $9 there meanwhile", vec![1000.0, 1900.0], 0.0, "at_least"),
            ("nothing booked", vec![1000.0], 0.0, "at_least"),
        ] {
            meter(account(cents));
            run();
            let got = settle(false).unwrap();
            assert!((got.0 - add).abs() < 1e-9 && got.1 == from, "{what}: {got:?}");
        }
        meter("http://127.0.0.1:9".into());
        run();
        assert_eq!(settle(false), Some((0.0, "at_least")), "the account does not answer");
        meter(account(vec![0.0]));
        assert_eq!(settle(false), None, "no call");
        METER.set(None);
        run();
        assert_eq!(settle(false), None, "no such route");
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
        METER.with_borrow_mut(|m| m.as_mut().unwrap().began(true));
        // the cap goes by that part, not by the cheapest price alone
        assert!(!over(0.28, 0.5));
        while METER.with_borrow(|m| m.as_ref().unwrap().asked.as_ref().is_some_and(|a| !a.0.is_finished())) {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(over(0.28, 0.5));
        let got = settle(false).unwrap();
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
        assert!(!over(5.0, 1.0));
    }

    #[test]
    fn a_route_left_in_the_middle_of_a_run_keeps_its_say() {
        meter(account(vec![1000.0, 1050.0]));
        call([100_000, 0, 10_000], 0.14);
        let (add, on) = switch("https://openrouter.ai/api/v1", "k", "m");
        assert!((add - 0.36).abs() < 1e-9 && !on);
        assert_eq!(settle(false), Some((0.0, "balance")));
        assert_eq!(settle(false), None);
    }
}
