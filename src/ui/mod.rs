//! Rendering. Two designs (zen and cockpit) share one transcript builder, one palette and one overlay frame, and differ
//! in chrome and layout. Until 0.1.193 there were four: aurora and timeline went (design review 11).

pub mod cockpit;
pub mod ask;
pub mod pcs;
pub mod phone;
mod steps;
pub mod sync;
mod zen;

use crate::session::{Activity, Basis, Block, Located, Session, Tool, change_at, change_counts, line_diff};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use tachyonfx::{ColorSpace, Effect, Interpolation::*, fx};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The colours, named as the desktop app's tokens (desktop/DESIGN.md) so both apps read as one. How they are used:
/// `accent` for the live state or the thing to act on, `ok` and `err` for results only, `warn` for limits, risk and a
/// question that waits for you; the text levels are `text`, `ink2` (names and labels), `dim` and `faint`.
#[derive(Clone, PartialEq)]
pub struct Theme {
    /// The background colours are mixed from, and the ink on the accent's tile.
    pub bg: Color,
    /// What the screen is painted with: `bg`, or the terminal's own (Color::Reset) with `--theme terminal`.
    pub canvas: Color,
    pub surface: Color,
    /// Behind code, as the desktop's `field`.
    pub field: Color,
    pub border: Color,
    pub text: Color,
    pub ink2: Color,
    pub dim: Color,
    pub faint: Color,
    pub accent: Color,
    pub warn: Color,
    pub err: Color,
    pub ok: Color,
}

const fn hex(c: u32) -> Color {
    Color::Rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

// One palette for both designs: synced to desktop/DESIGN.md Ai tokens so both apps read as one.
// bg the sheet a conversation lies on in the window (`main` in dark, `canvas` in light), surface card, border line-strong (the
// hairline `line` is lost on a terminal's cell grid), dim muted.
const DARK: Theme = Theme {
    bg: hex(0x171613), canvas: hex(0x171613), surface: hex(0x1f1e1a), field: hex(0x26241f), border: hex(0x3c3933), text: hex(0xf5f1e9), ink2: hex(0xd8d3c9),
    dim: hex(0xaaa499), faint: hex(0x9a9489), accent: hex(0x86b9db), warn: hex(0xe0b46a), err: hex(0xe08b7f), ok: hex(0x7cc08f),
};
const LIGHT: Theme = Theme {
    bg: hex(0xf6f4ef), canvas: hex(0xf6f4ef), surface: hex(0xfffefb), field: hex(0xefebe3), border: hex(0xd8d2c5), text: hex(0x23221e), ink2: hex(0x3f3c35),
    dim: hex(0x5b574f), faint: hex(0x625e56), accent: hex(0x1d5f86), warn: hex(0x8c5811), err: hex(0xaa4236), ok: hex(0x347045),
};

/// The light palette (`--theme light`, or a light terminal), and a terminal that does not say it takes 24-bit colour: set
/// once at start (`setup_colors`).
static LIGHT_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static INDEXED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `--theme terminal`: the palette on the terminal's own background, built once at start.
static TERMINAL: std::sync::OnceLock<Theme> = std::sync::OnceLock::new();
/// The terminal's background as it was before tazuna, where it said (`ground`).
static GROUND: std::sync::OnceLock<Option<(u8, u8, u8)>> = std::sync::OnceLock::new();

/// What sets the terminal's own background to tazuna's while its screen is up (OSC 11), or gives it back: a window's margin
/// around the cells kept the terminal's colour, so tazuna stood in it as a slab of another (review 55). None where the
/// terminal did not say what it was: one that takes a colour and can't be asked might keep it. Nor on 256 colours, where the
/// cells' ground is only near tazuna's.
fn ground(canvas: Color, was: Option<(u8, u8, u8)>, on: bool) -> Option<String> {
    let (Color::Rgb(r, g, b), Some(was)) = (canvas, was) else { return None };
    let set = |(r, g, b): (u8, u8, u8)| format!("\x1b]11;rgb:{r:02x}/{g:02x}/{b:02x}\x1b\\");
    // back to what it said, then to its own default, which follows its settings again (OSC 111; not every terminal has it)
    Some(if on { set((r, g, b)) } else { set(was) + "\x1b]111\x1b\\" })
}

/// `ground` on this terminal: when the live screen opens, and whichever way it ends.
pub fn set_ground(on: bool) {
    use std::io::Write;
    if INDEXED.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if let Some(say) = ground(Design::Zen.theme().canvas, GROUND.get().copied().flatten(), on) {
        let mut out = std::io::stdout();
        let _ = out.write_all(say.as_bytes()).and_then(|_| out.flush());
    }
}

/// True when the terminal is known to support 24-bit RGB colour: `COLORTERM=truecolor|24bit`, Windows Terminal
/// (`WT_SESSION`), or modern terminals (`iTerm.app`, `WezTerm`, `ghostty`, `vscode`, `kitty`, `alacritty`).
fn supports_truecolor() -> bool {
    if matches!(std::env::var("COLORTERM").as_deref(), Ok("truecolor" | "24bit")) {
        return true;
    }
    if std::env::var_os("WT_SESSION").is_some() {
        return true;
    }
    matches!(
        std::env::var("TERM_PROGRAM").as_deref(),
        Ok("iTerm.app" | "WezTerm" | "ghostty" | "vscode" | "Hyper" | "Tabby" | "WarpTerminal")
    )
}

/// The theme, and whether colours go out as 24-bit: where the terminal supports truecolor (COLORTERM, Windows Terminal's
/// WT_SESSION, or modern TERM_PROGRAM), else as the nearest of the 256. `theme` is `--theme`'s word; `bg` the background
/// the terminal reported (`terminal_background`): auto and terminal take light or dark from it.
pub fn setup_colors(theme: &str, bg: Option<(u8, u8, u8)>) {
    use std::sync::atomic::Ordering::Relaxed;
    let light = light_for(theme, bg);
    LIGHT_ON.store(light, Relaxed);
    INDEXED.store(!supports_truecolor(), Relaxed);
    let _ = GROUND.set(bg);
    if theme == "terminal" {
        let _ = TERMINAL.set(on_terminal(if light { &LIGHT } else { &DARK }, bg));
    }
}

/// The light palette for `--theme light`, and for auto and terminal on a light background (its perceived brightness past
/// half); dark without an answer.
fn light_for(theme: &str, bg: Option<(u8, u8, u8)>) -> bool {
    match theme {
        "light" => true,
        "dark" => false,
        _ => bg.is_some_and(|(r, g, b)| 299 * r as u32 + 587 * g as u32 + 114 * b as u32 > 127_500),
    }
}

/// `base` on the terminal's own background: the canvas left to the terminal, so its colour and padding show no frame
/// around tazuna; panels, bands and pills on a surface a step from what it reported. A terminal that did not say (Windows,
/// screen, mosh, tmux before 3.3) keeps the theme's canvas: under its unknown colour a band could vanish or glare.
fn on_terminal(base: &Theme, bg: Option<(u8, u8, u8)>) -> Theme {
    let Some((r, g, b)) = bg else { return Theme { ..*base } };
    let ground = Color::Rgb(r, g, b);
    Theme { bg: ground, canvas: Color::Reset, surface: lerp(ground, base.text, 0.06), field: lerp(ground, base.text, 0.10), ..*base }
}

/// What the terminal said when asked at start (`terminal_background`): its background, the keys typed while it answered
/// (read with the answers, so they go into the message box), and whether it left the question open: an answer may still
/// come, and the live screen drops it if it does.
#[derive(Default)]
pub struct Probe {
    pub bg: Option<(u8, u8, u8)>,
    pub typed: String,
    /// An Enter typed after them: the draft is sent, as an Enter typed while tazuna starts sends it (0.1.194).
    pub enter: bool,
    /// Ctrl-C among them: tazuna ends before its screen opens, as it would have on that key.
    pub quit: bool,
    pub unanswered: bool,
}

/// The terminal's background as it reports it (OSC 11), for `--theme auto|terminal`. A device-attributes query goes
/// behind it: terminals answer that one, in order, so one that keeps quiet about its background (tmux before 3.3) is known
/// at once; one that answers neither gets 150 ms, over ssh a second. Asked in raw mode, so no answer is echoed. Not asked
/// at all while keys wait in the input: they would be read with the answers (type-ahead kept since 0.1.194); keys that
/// come during the wait are handed back in `typed`. On stdin, not /dev/tty: macOS's poll() reports /dev/tty invalid at
/// once, and a read then waited for ever on a terminal that never answers.
#[cfg(unix)]
pub fn terminal_background() -> Probe {
    use std::io::Write;
    let ready = |ms: i32| {
        let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
        // SAFETY: one pollfd on stdin
        unsafe { libc::poll(&mut p, 1, ms) > 0 && p.revents & libc::POLLIN != 0 }
    };
    // SAFETY: plain libc calls on stdin's descriptor; termios is plain data, filled by tcgetattr before use
    unsafe {
        if libc::isatty(0) != 1 || libc::isatty(1) != 1 || ready(0) {
            return Probe::default();
        }
        let mut old: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(0, &mut old) != 0 {
            return Probe::default();
        }
        let mut raw = old;
        libc::cfmakeraw(&mut raw);
        libc::tcsetattr(0, libc::TCSANOW, &raw);
        let mut out = std::io::stdout();
        let _ = out.write_all(b"\x1b]11;?\x1b\\\x1b[c").and_then(|_| out.flush());
        let remote = std::env::var_os("SSH_CONNECTION").is_some() || std::env::var_os("SSH_TTY").is_some();
        let end = std::time::Instant::now() + std::time::Duration::from_millis(if remote { 1000 } else { 150 });
        let (mut got, mut answered) = (Vec::new(), false);
        while !answered {
            let left = end.saturating_duration_since(std::time::Instant::now()).as_millis() as i32;
            if left <= 0 || !ready(left) {
                break;
            }
            let mut buf = [0u8; 256];
            match libc::read(0, buf.as_mut_ptr().cast(), buf.len()) {
                n if n > 0 => got.extend_from_slice(&buf[..n as usize]),
                _ => break,
            }
            answered = attributes_answered(&got);
        }
        libc::tcsetattr(0, libc::TCSANOW, &old);
        Probe { unanswered: !answered, ..split_answers(&got) }
    }
}

/// Fast kitty-keyboard-protocol check (150 ms cap on Unix instead of crossterm's hardcoded 2,000 ms timeout; review 24, C1).
/// Terminals that answer DA1 (`\x1b[?...c`) resolve in <5 ms; silent PTYs / screen / old tmux wait at most 150 ms.
#[cfg(unix)]
pub fn keyboard_enhancement_fast() -> bool {
    use std::io::Write;
    let ready = |ms: i32| {
        let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
        // SAFETY: one pollfd on stdin
        unsafe { libc::poll(&mut p, 1, ms) > 0 && p.revents & libc::POLLIN != 0 }
    };
    // SAFETY: plain libc calls on stdin; raw mode is already enabled by caller
    unsafe {
        if libc::isatty(0) != 1 || libc::isatty(1) != 1 || ready(0) {
            return false;
        }
        let mut out = std::io::stdout();
        let _ = out.write_all(b"\x1b[?u\x1b[c").and_then(|_| out.flush());
        let end = std::time::Instant::now() + std::time::Duration::from_millis(150);
        let mut got = Vec::new();
        while !attributes_answered(&got) {
            let left = end.saturating_duration_since(std::time::Instant::now()).as_millis() as i32;
            if left <= 0 || !ready(left) { break; }
            let mut buf = [0u8; 256];
            match libc::read(0, buf.as_mut_ptr().cast(), buf.len()) {
                n if n > 0 => got.extend_from_slice(&buf[..n as usize]),
                _ => break,
            }
        }
        // kitty protocol reply is ESC [ ? <flags> u
        got.windows(3).enumerate().filter(|(_, w)| w == b"\x1b[?").any(|(i, _)| {
            got[i + 3..].iter().position(|b| !b.is_ascii_digit()).is_some_and(|k| k > 0 && got[i + 3 + k] == b'u')
        })
    }
}

#[cfg(not(unix))]
pub fn keyboard_enhancement_fast() -> bool {
    ratatui::crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false)
}

#[cfg(windows)]
pub fn terminal_background() -> Probe {
    use std::ffi::c_void;
    use std::io::Write;
    // Windows Terminal & modern ConPTY answer OSC 11 + DA1 when VT input/output is active.
    if std::env::var_os("WT_SESSION").is_none() && std::env::var_os("TERM_PROGRAM").is_none() {
        return Probe::default();
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn GetConsoleMode(h: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(h: *mut c_void, mode: u32) -> i32;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        fn ReadFile(h: *mut c_void, buf: *mut u8, len: u32, read: *mut u32, overlapped: *mut c_void) -> i32;
    }
    const STD_INPUT_HANDLE: u32 = (-10i32) as u32;
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
    const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    const ENABLE_LINE_INPUT: u32 = 0x0002;
    const ENABLE_ECHO_INPUT: u32 = 0x0004;
    const WAIT_OBJECT_0: u32 = 0;
    unsafe {
        let hin = GetStdHandle(STD_INPUT_HANDLE);
        let hout = GetStdHandle(STD_OUTPUT_HANDLE);
        let (mut old_in, mut old_out) = (0u32, 0u32);
        if GetConsoleMode(hin, &mut old_in) == 0 || GetConsoleMode(hout, &mut old_out) == 0 {
            return Probe::default();
        }
        // Skip if keystrokes are already queued.
        if WaitForSingleObject(hin, 0) == WAIT_OBJECT_0 {
            return Probe::default();
        }
        let raw_in = (old_in & !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT)) | ENABLE_VIRTUAL_TERMINAL_INPUT;
        let _ = SetConsoleMode(hin, raw_in);
        let _ = SetConsoleMode(hout, old_out | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        let mut out = std::io::stdout();
        let _ = out.write_all(b"\x1b]11;?\x1b\\\x1b[c").and_then(|_| out.flush());
        let end = std::time::Instant::now() + std::time::Duration::from_millis(150);
        let (mut got, mut answered) = (Vec::new(), false);
        while !answered {
            let left = end.saturating_duration_since(std::time::Instant::now()).as_millis() as u32;
            if left == 0 || WaitForSingleObject(hin, left) != WAIT_OBJECT_0 {
                break;
            }
            let mut buf = [0u8; 256];
            let mut n = 0u32;
            if ReadFile(hin, buf.as_mut_ptr(), buf.len() as u32, &mut n, std::ptr::null_mut()) == 0 || n == 0 {
                break;
            }
            got.extend_from_slice(&buf[..n as usize]);
            answered = attributes_answered(&got);
        }
        let _ = SetConsoleMode(hin, old_in);
        let _ = SetConsoleMode(hout, old_out);
        Probe { unanswered: !answered, ..split_answers(&got) }
    }
}

#[cfg(not(any(unix, windows)))]
pub fn terminal_background() -> Probe {
    Probe::default()
}

/// What came in while the terminal was asked: its background (OSC 11) and the keys typed meanwhile, as the message box
/// would have taken them: the answers and any other escape sequence (an arrow key's) dropped whole, backspace applied, a
/// last Enter sending the draft (`Probe::enter`) and Ctrl-C ending tazuna (`Probe::quit`).
fn split_answers(got: &[u8]) -> Probe {
    let (bg, text) = (osc11_colour(got), String::from_utf8_lossy(got));
    let (mut typed, mut quit, mut c) = (String::new(), false, text.chars().peekable());
    while let Some(ch) = c.next() {
        match ch {
            '\x1b' => match c.next() {
                // OSC (the background's answer): to BEL or ST
                Some(']') => while let Some(x) = c.next() {
                    if x == '\x07' || (x == '\x1b' && c.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                },
                // CSI (the device attributes' answer, an arrow key): to its final byte
                Some('[') => while c.next().is_some_and(|x| !('\x40'..='\x7e').contains(&x)) {},
                // SS3 (an arrow key in application mode), or Alt and a key: one more
                Some('O') => _ = c.next(),
                _ => {}
            },
            '\x7f' | '\x08' => _ = typed.pop(),
            '\x03' => quit = true,
            '\r' | '\n' => typed.push('\n'),
            x if !x.is_control() => typed.push(x),
            _ => {}
        }
    }
    let enter = typed.ends_with('\n');
    Probe { bg, typed: typed.trim_end_matches('\n').to_string(), enter, quit, unanswered: false }
}

/// The device-attributes answer (`ESC [ ? 62;22 c`) is in: nothing more is coming.
fn attributes_answered(got: &[u8]) -> bool {
    got.windows(3).enumerate().filter(|(_, w)| w == b"\x1b[?").any(|(i, _)| {
        got[i + 3..].iter().position(|b| !(b.is_ascii_digit() || *b == b';')).is_some_and(|k| got[i + 3 + k] == b'c')
    })
}

/// The colour in an OSC 11 answer, `ESC ] 11 ; rgb:RRRR/GGGG/BBBB` (1 to 4 hex digits a channel) ended by BEL or ST.
fn osc11_colour(got: &[u8]) -> Option<(u8, u8, u8)> {
    let text = String::from_utf8_lossy(got);
    let rest = &text[text.find("]11;")? + 4..];
    let body = rest.split(['\x07', '\x1b']).next()?;
    let mut ch = body.strip_prefix("rgb:").or_else(|| body.strip_prefix("rgba:"))?.split('/').map(|h| {
        let v = u32::from_str_radix(h, 16).ok().filter(|_| (1..=4).contains(&h.len()))?;
        Some((v * 255 / ((1 << (4 * h.len())) - 1)) as u8)
    });
    Some((ch.next()??, ch.next()??, ch.next()??))
}

/// The terminal as tazuna draws to it: crossterm's, with the frame drawn here (`draw`), the size asked through the open
/// output (platform.rs `screen_size`: crossterm opens the terminal for every ask, 8% of the UI's busy time while a reply
/// streamed, 0.4.10's profile), and one write a frame.
pub struct Tty<W: std::io::Write = std::io::Stdout> {
    inner: ratatui::backend::CrosstermBackend<W>,
    /// What each cell on the terminal shows: drawn by this backend since the last clear.
    shown: Shown,
    /// Rows that moved are moved by the terminal (`Shown::scroll`); TAZUNA_NO_SCROLL=1 draws them, for a terminal that
    /// gets scroll margins wrong.
    scroll: bool,
    /// Where the hidden cursor was left, while nothing was sent since (`hide_cursor`).
    left: Option<(u16, u16)>,
}

thread_local! {
    /// Where the frame's typing goes (`caret_in`): the terminal's own cursor rests there.
    static CARET: std::cell::Cell<Option<(u16, u16)>> = const { std::cell::Cell::new(None) };
}

/// The cells the terminal shows (None: not known). A space whose text colour alone changed looks the same, and is not
/// sent: streamed text fades in, and the spaces after the newest line went out again in each frame of the fade for a
/// colour no one sees (half a frame's bytes, PC benchmark 0.4.12). Kept whole, so a frame that moves rows up or down
/// can have the terminal move them (`scroll`).
#[derive(Default)]
struct Shown {
    width: usize,
    cells: Vec<Option<Seen>>,
    /// Each row's key (`row_key`) as last worked out, None where the row changed since.
    keys: Vec<Option<Option<u64>>>,
}

/// A row's cells folded into one number, the same for rows that look the same; None with a cell not known.
fn row_key(row: &[Option<Seen>]) -> Option<u64> {
    row.iter().try_fold(0, |acc, c| c.map(|c| c.hash(acc)))
}

/// A cell as the terminal shows it: one character (a cell of more, an emoji with its variation, is not kept: not known),
/// or TAIL, the right half of a wide one. 20 bytes, where ratatui's cell takes 48.
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    ch: char,
    fg: ratatui::style::Color,
    bg: ratatui::style::Color,
    underline: ratatui::style::Color,
    modifier: ratatui::style::Modifier,
}

/// The column a wide character covers past its own.
const TAIL: char = '\0';

impl Seen {
    fn of(c: &ratatui::buffer::Cell) -> Option<Seen> {
        let mut chars = c.symbol().chars();
        let ch = chars.next().filter(|&ch| ch != TAIL && chars.next().is_none())?;
        Some(Seen { ch, fg: c.fg, bg: c.bg, underline: c.underline_color, modifier: c.modifier })
    }

    fn tail(c: &ratatui::buffer::Cell) -> Seen {
        Seen { ch: TAIL, fg: c.fg, bg: c.bg, underline: c.underline_color, modifier: c.modifier }
    }

    /// A space shows no text colour.
    fn plain_space(&self) -> bool {
        self.ch == ' ' && !space_shows(self.modifier)
    }

    fn looks(&self, o: &Seen) -> bool {
        self == o || self.plain_space() && o.plain_space() && (self.bg, self.underline, self.modifier) == (o.bg, o.underline, o.modifier)
    }

    /// The same for cells that `looks` the same (a row's, folded: `h` is the cells before). Not SipHash: rows are compared
    /// after their keys match.
    fn hash(&self, h: u64) -> u64 {
        let fg = if self.plain_space() { ratatui::style::Color::Reset } else { self.fg };
        let mix = |h: u64, n: u64| (h.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        let a = u64::from(self.ch) | u64::from(self.modifier.bits()) << 32 | (colour_bits(self.underline) as u64) << 48;
        mix(mix(h, a), colour_bits(fg) | colour_bits(self.bg) << 32)
    }

    fn cell(&self) -> ratatui::buffer::Cell {
        let mut c = ratatui::buffer::Cell::default();
        c.set_char(self.ch);
        (c.fg, c.bg, c.underline_color, c.modifier) = (self.fg, self.bg, self.underline, self.modifier);
        c
    }
}

/// A colour as one number, different for different colours (the underline's is cut to 16 bits: keys are compared, and
/// the rows they match checked cell by cell).
fn colour_bits(c: ratatui::style::Color) -> u64 {
    use ratatui::style::Color::*;
    match c {
        Reset => 0,
        Indexed(i) => 0x100 | u64::from(i),
        Rgb(r, g, b) => 0x0100_0000 | u64::from(r) << 16 | u64::from(g) << 8 | u64::from(b),
        Black => 1, Red => 2, Green => 3, Yellow => 4, Blue => 5, Magenta => 6, Cyan => 7, Gray => 8, DarkGray => 9,
        LightRed => 10, LightGreen => 11, LightYellow => 12, LightBlue => 13, LightMagenta => 14, LightCyan => 15, White => 16,
    }
}

/// Rows a frame moved: `top..=bottom` scrolled up `up` rows (down where negative).
struct Scroll {
    top: usize,
    bottom: usize,
    up: isize,
}

impl Shown {
    /// The rows that moved, where the terminal moving them (ESC[top;bottom r, ESC[n S) leaves fewer rows to draw: streamed
    /// text pushes the transcript up a row at a time, and every row of it went out again (59% of a scripted session's
    /// bytes, PC benchmark 0.4.15). `next`: the frame as it will show (`self` with `content`).
    /// `touched`: the rows the frame draws in, as they will show (the others stay as they are). Their keys only are worked
    /// out, and the rows' that changed since the last time: the whole screen's, copied and hashed for every frame of a
    /// fade, cost a streamed session 8% more CPU.
    fn scroll(&mut self, touched: &[(usize, Vec<Option<Seen>>)]) -> Option<Scroll> {
        let w = self.width;
        let h = if w == 0 { 0 } else { self.cells.len() / w };
        if h < 4 || touched.len() < 3 {
            return None;
        }
        self.keys.resize(h, None);
        for r in 0..h {
            if self.keys[r].is_none() {
                self.keys[r] = Some(row_key(&self.cells[r * w..(r + 1) * w]));
            }
        }
        let was: Vec<Option<u64>> = self.keys.iter().map(|k| k.flatten()).collect();
        let (mut now, mut drawn) = (was.clone(), vec![None; h]);
        for (n, (r, row)) in touched.iter().enumerate() {
            (now[*r], drawn[*r]) = (row_key(row), Some(n));
        }
        let next = |r: usize| drawn[r].map_or(&self.cells[r * w..(r + 1) * w], |n: usize| &touched[n].1[..]);
        let same = |a: usize, b: usize| now[a].is_some() && now[a] == was[b] && next(a).iter().zip(&self.cells[b * w..(b + 1) * w]).all(|(n, s)| n.zip(*s).is_some_and(|(n, s)| n.looks(&s)));
        // the move that matches most rows that changed
        let mut best: Option<(usize, isize)> = None;
        for k in 1..h as isize {
            for up in [k, -k] {
                let n = (0..h).filter(|&r| now[r] != was[r] && (r as isize + up) >= 0 && ((r as isize + up) as usize) < h && same(r, (r as isize + up) as usize)).count();
                if n >= 3 && best.is_none_or(|(b, _)| n > b) {
                    best = Some((n, up));
                }
            }
        }
        let (_, up) = best?;
        let moved: Vec<usize> = (0..h).filter(|&r| now[r] != was[r] && (r as isize + up) >= 0 && ((r as isize + up) as usize) < h && same(r, (r as isize + up) as usize)).collect();
        let (first, last) = (*moved.first()?, *moved.last()?);
        let (top, bottom) = if up > 0 { (first, last + up as usize) } else { ((first as isize + up) as usize, last) };
        let plan = Scroll { top, bottom, up };
        // rows to draw after the move against rows to draw without it; every row drawn after it must be known
        let after = (top..=bottom).filter(|&r| plan.from(r).is_none_or(|b| !same(r, b))).collect::<Vec<_>>();
        let before = (top..=bottom).filter(|&r| now[r] != was[r] || now[r].is_none()).count();
        (after.len() + 2 <= before && after.iter().all(|&r| next(r).iter().all(Option::is_some))).then_some(plan)
    }

    /// Moves the rows as the terminal did; the rows it opened are not known.
    fn shift(&mut self, s: &Scroll) {
        let w = self.width;
        let old = self.cells[s.top * w..(s.bottom + 1) * w].to_vec();
        for r in s.top..=s.bottom {
            let row = &mut self.cells[r * w..(r + 1) * w];
            match s.from(r) {
                Some(b) => row.copy_from_slice(&old[(b - s.top) * w..(b - s.top + 1) * w]),
                None => row.fill(None),
            }
        }
        // a moved row keeps its key
        if self.keys.len() > s.bottom {
            let keys = self.keys[s.top..=s.bottom].to_vec();
            for r in s.top..=s.bottom {
                self.keys[r] = s.from(r).and_then(|b| keys[b - s.top]);
            }
        }
    }

    fn stale(&mut self, r: usize) {
        if let Some(k) = self.keys.get_mut(r) {
            *k = None;
        }
    }

    fn at(&mut self, x: u16, y: u16) -> Option<&mut Option<Seen>> {
        let (x, y) = (x as usize, y as usize);
        if x >= self.width {
            // a wider frame than before: what was known goes (a resize clears the screen anyway)
            self.width = x + 1;
            self.forget();
        }
        let i = y * self.width + x;
        if i >= self.cells.len() {
            self.cells.resize(i + 1, None);
        }
        self.cells.get_mut(i)
    }

    fn forget(&mut self) {
        self.cells.clear();
        self.keys.clear();
    }
}

/// `cells` (rows of `w`) once `cell` is drawn at `x`, `y`, as a terminal does it: over either half of a wide character the
/// other half goes blank (in colours not known here), and a wide one covers the column after it.
fn put(cells: &mut [Option<Seen>], w: usize, x: usize, y: usize, cell: &ratatui::buffer::Cell) {
    let wide = unicode_width::UnicodeWidthStr::width(cell.symbol()).max(1);
    let tail = |c: &Option<Seen>| c.is_some_and(|s| s.ch == TAIL);
    let i = y * w + x;
    if x > 0 && cells.get(i).is_some_and(tail) {
        cells[i - 1] = None;
    }
    if x + wide < w && cells.get(i + wide).is_some_and(tail) {
        cells[i + wide] = None;
    }
    if let Some(c) = cells.get_mut(i) {
        *c = Seen::of(cell);
    }
    for k in 1..wide {
        if x + k < w && let Some(c) = cells.get_mut(i + k) {
            *c = Some(Seen::tail(cell));
        }
    }
}

impl Scroll {
    /// The row that row `r` shows after the move, None for a row it opened.
    fn from(&self, r: usize) -> Option<usize> {
        let b = r as isize + self.up;
        (b >= self.top as isize && b <= self.bottom as isize).then_some(b as usize)
    }
}

/// The modifiers a space shows: an underline, a line through, or the colours swapped (the text colour as its ground).
fn space_shows(m: ratatui::style::Modifier) -> bool {
    use ratatui::style::Modifier;
    m.intersects(Modifier::UNDERLINED | Modifier::CROSSED_OUT | Modifier::REVERSED)
}

pub type Term = ratatui::Terminal<Tty>;

/// `ratatui::init` on that backend: raw mode, the alternate screen and the panic hook that restores them are ratatui's.
pub fn init_term() -> Term {
    drop(ratatui::init());
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |why| {
            set_ground(false);
            hook(why);
        }));
    });
    let mut tty = Tty::new(std::io::stdout());
    tty.blank();
    ratatui::Terminal::new(tty).expect("failed to initialize terminal")
}

impl<W: std::io::Write> Tty<W> {
    /// The screen is blank (cleared, or the alternate screen just entered), in the colours of no style: its cells are known.
    /// Where they were not, rows moved over the terminal's own background were never found the same (`--theme terminal`
    /// draws no ground).
    fn blank(&mut self) {
        use ratatui::backend::Backend;
        match self.size() {
            Ok(size) => self.blank_at(size),
            Err(_) => self.shown.forget(),
        }
    }

    fn blank_at(&mut self, size: ratatui::layout::Size) {
        use ratatui::style::{Color, Modifier};
        self.shown.forget();
        self.left = None;
        let blank = Seen { ch: ' ', fg: Color::Reset, bg: Color::Reset, underline: Color::Reset, modifier: Modifier::empty() };
        self.shown.width = size.width as usize;
        self.shown.cells = vec![Some(blank); size.width as usize * size.height as usize];
    }

    pub fn new(writer: W) -> Self {
        Tty { inner: ratatui::backend::CrosstermBackend::new(writer), shown: Shown::default(), scroll: std::env::var_os("TAZUNA_NO_SCROLL").is_none(), left: None }
    }
}

impl<W: std::io::Write> ratatui::backend::Backend for Tty<W> {
    type Error = std::io::Error;

    /// ratatui's crossterm `draw`, sending less for the same screen: a space that would look the same is not sent (a short
    /// run of them before more text is, as spaces: a jump over it costs more); a space keeps the text colour in use, which it
    /// does not show; a jump along the row is a relative move (ESC[5C, not ESC[35;87H) where the cursor's place is certain;
    /// a colour change sends the colour that changed, not both; and the frame ends in one reset (ESC[0m) where it sent four
    /// (20 bytes a frame).
    fn draw<'a, I: Iterator<Item = (u16, u16, &'a ratatui::buffer::Cell)>>(&mut self, content: I) -> std::io::Result<()> {
        use ratatui::crossterm::{cursor::{MoveRight, MoveTo}, queue, style::{Attribute, Colors, Print, SetAttribute, SetBackgroundColor, SetColors, SetForegroundColor, SetUnderlineColor}};
        use ratatui::backend::IntoCrossterm;
        use ratatui::style::{Color, Modifier};
        let (mut fg, mut bg, mut underline, mut modifier) = (Color::Reset, Color::Reset, Color::Reset, Modifier::empty());
        // where the next character prints, when certain (after a one-column character)
        let mut cursor: Option<(u16, u16)> = None;
        // the cells to draw, as references (a list of the cells themselves took 300 KB for a full frame at 120x40)
        let given: Vec<(u16, u16, &'a ratatui::buffer::Cell)> = content.collect();
        if !given.is_empty() {
            self.left = None;
        }
        // the cells a move leaves to draw that the frame did not give (they were the same where they were)
        let mut made: Vec<ratatui::buffer::Cell> = Vec::new();
        // rows that moved: the terminal moves them, and what still differs is drawn, in this order (Ok: one of `given`,
        // Err: one of `made`)
        let mut order: Option<Vec<(u16, u16, Result<usize, usize>)>> = None;
        let width = self.shown.width;
        let rows = if width == 0 { 0 } else { self.shown.cells.len() / width };
        if self.scroll && given.len() >= 2 * width && width > 0 && given.iter().all(|(x, y, _)| (*x as usize) < width && (*y as usize) < rows)
            && given.windows(2).all(|p| (p[0].1, p[0].0) < (p[1].1, p[1].0))
        {
            // the rows the frame draws in, as they will show, and where each of their cells is in `given`
            let mut touched: Vec<(usize, Vec<Option<Seen>>)> = Vec::new();
            let mut at: Vec<Vec<u32>> = Vec::new();
            for (n, (x, y, c)) in given.iter().enumerate() {
                let y = *y as usize;
                if touched.last().is_none_or(|t| t.0 != y) {
                    touched.push((y, self.shown.cells[y * width..(y + 1) * width].to_vec()));
                    at.push(vec![u32::MAX; width]);
                }
                put(&mut touched.last_mut().expect("pushed").1, width, *x as usize, 0, c);
                at.last_mut().expect("pushed")[*x as usize] = n as u32;
            }
            if let Some(s) = self.shown.scroll(&touched) {
                // row by row: the rows above, the moved ones (what still differs once they moved, worked out before the move:
                // the row it brings is still where it was), the rows below
                let mut list: Vec<(u16, u16, Result<usize, usize>)> = (0..given.len()).filter(|&i| (given[i].1 as usize) < s.top).map(|i| (given[i].0, given[i].1, Ok(i))).collect();
                for r in s.top..=s.bottom {
                    let drawn = touched.iter().position(|t| t.0 == r);
                    let row = drawn.map_or(&self.shown.cells[r * width..(r + 1) * width], |n| &touched[n].1[..]);
                    for x in 0..width {
                        let (shows, n) = (s.from(r).and_then(|b| self.shown.cells[b * width + x]), row[x]);
                        if n.is_some_and(|n| n.ch == TAIL || shows.is_some_and(|s| s.looks(&n))) {
                            continue;
                        }
                        match (drawn.map(|d| at[d][x]).filter(|&i| i != u32::MAX), n) {
                            (Some(i), _) => list.push((x as u16, r as u16, Ok(i as usize))),
                            (None, Some(n)) => {
                                made.push(n.cell());
                                list.push((x as u16, r as u16, Err(made.len() - 1)));
                            }
                            (None, None) => {}
                        }
                    }
                }
                list.extend((0..given.len()).filter(|&i| (given[i].1 as usize) > s.bottom).map(|i| (given[i].0, given[i].1, Ok(i))));
                order = Some(list);
                let w = self.inner.writer_mut();
                // VT100's own: a line feed on the region's last row moves it up, a reverse index (ESC M) on its first down
                // (ESC[n S is not in every terminal: pyte, the PC benchmark's, has no such thing)
                let (edge, step) = if s.up > 0 { (s.bottom, "\n") } else { (s.top, "\x1bM") };
                write!(w, "\x1b[{};{}r\x1b[{};1H{}\x1b[r", s.top + 1, s.bottom + 1, edge + 1, step.repeat(s.up.unsigned_abs()))?;
                self.shown.shift(&s);
            }
        }
        let content: Vec<(u16, u16, &ratatui::buffer::Cell)> = match order {
            Some(o) => o.into_iter().map(|(x, y, c)| (x, y, match c { Ok(i) => given[i].2, Err(j) => &made[j] })).collect(),
            None => given,
        };
        // spaces left out since the last character sent, in a row from it
        let mut held: Vec<(u16, u16, &ratatui::buffer::Cell)> = Vec::new();
        let w = self.inner.writer_mut();
        let mut send = |x: u16, y: u16, cell: &ratatui::buffer::Cell, cursor: &mut Option<(u16, u16)>| -> std::io::Result<()> {
            match *cursor {
                Some((cx, cy)) if cy == y && cx == x => {}
                Some((cx, cy)) if cy == y && cx < x => queue!(w, MoveRight(x - cx))?,
                _ => queue!(w, MoveTo(x, y))?,
            }
            if cell.modifier != modifier {
                // what goes off: all off, then what stays on comes back with the colours
                if !(modifier - cell.modifier).is_empty() {
                    queue!(w, SetAttribute(Attribute::Reset))?;
                    (fg, bg, underline, modifier) = (Color::Reset, Color::Reset, Color::Reset, Modifier::empty());
                }
                for (m, a) in [(Modifier::BOLD, Attribute::Bold), (Modifier::DIM, Attribute::Dim), (Modifier::ITALIC, Attribute::Italic),
                    (Modifier::UNDERLINED, Attribute::Underlined), (Modifier::SLOW_BLINK, Attribute::SlowBlink),
                    (Modifier::RAPID_BLINK, Attribute::RapidBlink), (Modifier::REVERSED, Attribute::Reverse),
                    (Modifier::HIDDEN, Attribute::Hidden), (Modifier::CROSSED_OUT, Attribute::CrossedOut)] {
                    if cell.modifier.contains(m) && !modifier.contains(m) {
                        queue!(w, SetAttribute(a))?;
                    }
                }
                modifier = cell.modifier;
            }
            // a space shows no text colour: it keeps the one in use
            let ink = if cell.symbol() == " " && !space_shows(cell.modifier) { fg } else { cell.fg };
            // only the colour that changed (crossterm's SetColors sends both, and a fade changes the text colour alone)
            match (ink != fg, cell.bg != bg) {
                (true, true) => queue!(w, SetColors(Colors::new(ink.into_crossterm(), cell.bg.into_crossterm())))?,
                (true, false) => queue!(w, SetForegroundColor(ink.into_crossterm()))?,
                (false, true) => queue!(w, SetBackgroundColor(cell.bg.into_crossterm()))?,
                (false, false) => {}
            }
            (fg, bg) = (ink, cell.bg);
            if cell.underline_color != underline {
                queue!(w, SetUnderlineColor(cell.underline_color.into_crossterm()))?;
                underline = cell.underline_color;
            }
            queue!(w, Print(cell.symbol()))?;
            // past a wide or unusual character the terminal may differ on the column: the next move is absolute
            let one = cell.symbol().len() == 1 || unicode_width::UnicodeWidthStr::width(cell.symbol()) == 1 && cell.symbol().chars().count() == 1;
            *cursor = (one && x + 1 < u16::MAX).then_some((x + 1, y));
            Ok(())
        };
        for &(x, y, cell) in &content {
            let seen = Seen::of(cell);
            if seen.is_some_and(|n| n.plain_space() && self.shown.at(x, y).as_deref().is_some_and(|s| s.is_some_and(|s| s.looks(&n)))) {
                // left out, unless more is sent right after it
                if held.last().map_or(cursor == Some((x, y)), |&(hx, hy, _)| hy == y && hx + 1 == x) {
                    held.push((x, y, cell));
                } else {
                    held.clear();
                }
                continue;
            }
            if self.shown.at(x, y).is_some() {
                put(&mut self.shown.cells, self.shown.width, x as usize, y as usize, cell);
                self.shown.stale(y as usize);
            }
            // the held spaces lead up to this one: as spaces they cost less than the move over them
            if held.last().is_some_and(|&(hx, hy, _)| hy == y && hx + 1 == x) && held.len() <= 6 {
                for (hx, hy, hc) in held.drain(..) {
                    send(hx, hy, hc, &mut cursor)?;
                }
            }
            held.clear();
            send(x, y, cell, &mut cursor)?;
        }
        if (fg, bg, underline, modifier) != (Color::Reset, Color::Reset, Color::Reset, Modifier::empty()) {
            queue!(w, SetAttribute(Attribute::Reset))?;
        }
        Ok(())
    }
    fn append_lines(&mut self, n: u16) -> std::io::Result<()> {
        self.shown.forget();
        self.left = None;
        self.inner.append_lines(n)
    }
    /// ratatui's, after every frame: hidden, and left where the typing goes. It stayed where the last cell was drawn (the
    /// clock, a spinner), and that is where an input method opens its window and what a magnifier follows (review 39). A
    /// frame that drew nothing sends nothing.
    fn hide_cursor(&mut self) -> std::io::Result<()> {
        let to = CARET.get();
        if to.is_some() && to == self.left {
            return Ok(());
        }
        // queued, not sent (`inner.hide_cursor` sends): it goes out with the frame, in one write
        ratatui::crossterm::queue!(self.inner.writer_mut(), ratatui::crossterm::cursor::Hide)?;
        if let Some((x, y)) = to {
            ratatui::crossterm::queue!(self.inner.writer_mut(), ratatui::crossterm::cursor::MoveTo(x, y))?;
            self.left = to;
        }
        Ok(())
    }
    /// ratatui's last act as well (its `Drop`), which prints what failed: with the terminal gone that failed too, and every
    /// closed window ended as a crash, with macOS's report of one (review 55).
    fn show_cursor(&mut self) -> std::io::Result<()> {
        self.left = None;
        match self.inner.show_cursor() {
            Err(_) if crate::platform::told_to_leave() => Ok(()),
            r => r,
        }
    }
    fn get_cursor_position(&mut self) -> std::io::Result<ratatui::layout::Position> {
        self.inner.get_cursor_position()
    }
    fn set_cursor_position<P: Into<ratatui::layout::Position>>(&mut self, position: P) -> std::io::Result<()> {
        self.left = None;
        self.inner.set_cursor_position(position)
    }
    fn clear(&mut self) -> std::io::Result<()> {
        self.inner.clear()?;
        self.blank();
        Ok(())
    }
    fn clear_region(&mut self, clear_type: ratatui::backend::ClearType) -> std::io::Result<()> {
        self.shown.forget();
        self.left = None;
        self.inner.clear_region(clear_type)
    }
    fn size(&self) -> std::io::Result<ratatui::layout::Size> {
        crate::platform::screen_size().map_or_else(|| self.inner.size(), |(w, h)| Ok(ratatui::layout::Size::new(w, h)))
    }
    fn window_size(&mut self) -> std::io::Result<ratatui::backend::WindowSize> {
        self.inner.window_size()
    }
    fn flush(&mut self) -> std::io::Result<()> {
        ratatui::backend::Backend::flush(&mut self.inner)
    }
}

/// The frame's colours as the nearest of the 256, where the terminal takes no more. On the drawn cells, not on the
/// theme: the effects mix colours of their own.
pub fn fit_colors(buf: &mut ratatui::buffer::Buffer) {
    use std::sync::atomic::Ordering::Relaxed;
    if INDEXED.load(Relaxed) {
        fit_to_256(buf, Design::Zen.theme(), LIGHT_ON.load(Relaxed));
    }
}

/// The colours a frame mixes for the diff's bands and marks and for a pill's ground, and the cube colour each takes in 256
/// colours ([dark, light]): the nearest of the 256 rounded a 16% tint into the background's own grey, so the bands and the
/// pills vanished (design review 13).
fn tints(th: &Theme) -> [(Color, [u8; 2]); 6] {
    [(lerp(th.bg, th.err, 0.16), [52, 224]), (lerp(th.bg, th.ok, 0.16), [22, 194]), (lerp(th.bg, th.err, 0.38), [88, 217]),
        (lerp(th.bg, th.ok, 0.38), [28, 157]), (lerp(th.bg, th.warn, 0.18), [58, 223]), (th.surface, [236, 254])]
}

fn fit_to_256(buf: &mut ratatui::buffer::Buffer, th: &Theme, light: bool) {
    let tints = tints(th);
    let fit = |c: Color| match (tints.iter().find(|(t, _)| *t == c), c) {
        (Some((_, cube)), _) => Color::Indexed(cube[usize::from(light)]),
        (None, Color::Rgb(r, g, b)) => Color::Indexed(to_256(r, g, b)),
        _ => c,
    };
    // a run of cells shares its colours: the last one fitted is kept, for the ink and for the ground (to_256 for every
    // cell of every frame was 9% of the UI's busy time while a reply streamed, 0.4.10's profile)
    let reset = (Color::Reset, fit(Color::Reset));
    let (mut ink, mut ground) = (reset, reset);
    for cell in &mut buf.content {
        for (c, last) in [(&mut cell.fg, &mut ink), (&mut cell.bg, &mut ground)] {
            if *c != last.0 {
                *last = (*c, fit(*c));
            }
            *c = last.1;
        }
    }
}

/// The nearest xterm colour: of the 6x6x6 cube (16-231) or the 24 greys (232-255), whichever is closer.
fn to_256(r: u8, g: u8, b: u8) -> u8 {
    const STEPS: [i32; 6] = [0, 95, 135, 175, 215, 255];
    let near = |x: u8| (0..6).min_by_key(|&i| (STEPS[i] - x as i32).abs()).unwrap_or(0);
    let off = |x: i32, y: i32, z: i32| (x - r as i32).pow(2) + (y - g as i32).pow(2) + (z - b as i32).pow(2);
    let (ri, gi, bi) = (near(r), near(g), near(b));
    let grey = ((r as i32 + g as i32 + b as i32) / 3 - 3).clamp(0, 235) / 10;
    let level = 8 + 10 * grey.min(23);
    if off(level, level, level) < off(STEPS[ri], STEPS[gi], STEPS[bi]) { (232 + grey.min(23)) as u8 } else { (16 + 36 * ri + 6 * gi + bi) as u8 }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Design {
    Cockpit,
    Zen,
}

impl Design {
    /// One palette for every design (they differ in arrangement); the light one on a light terminal or with `--theme
    /// light`, on the terminal's own background with `--theme terminal`.
    pub fn theme(self) -> &'static Theme {
        TERMINAL.get().unwrap_or(if LIGHT_ON.load(std::sync::atomic::Ordering::Relaxed) { &LIGHT } else { &DARK })
    }

    /// `--design zen|cockpit` (and `2|3` as compatibility aliases; `1`/`4` still map to zen with a note).
    pub fn from_arg(s: &str) -> Option<(Design, Option<&'static str>)> {
        match s.trim().to_ascii_lowercase().as_str() {
            "cockpit" => Some((Design::Cockpit, None)),
            "zen" => Some((Design::Zen, None)),
            other => {
                let n: usize = other.parse().ok()?;
                Some((Design::from_number(n)?, Design::gone(n)))
            }
        }
    }

    /// `--design N`, a replay's digit and the saved choice. The numbers are the ones scripts know from the four designs:
    /// 2 cockpit, 3 zen; 1 (aurora) and 4 (timeline) are gone since 0.1.193 and open zen (`gone` names them).
    pub fn from_number(n: usize) -> Option<Design> {
        match n {
            2 => Some(Design::Cockpit),
            1 | 3 | 4 => Some(Design::Zen),
            _ => None,
        }
    }

    /// The design number `n` named until 0.1.193, when it opens zen now: said once, quietly.
    pub fn gone(n: usize) -> Option<&'static str> {
        match n {
            1 => Some("aurora"),
            4 => Some("timeline"),
            _ => None,
        }
    }

    /// The words for that, in the message box for a moment, with the key that switches here (`key`: ctrl-t in a
    /// session, tab in a replay, where ctrl-t does nothing).
    pub fn gone_note(name: &str, key: &str) -> String {
        format!("{name} is gone: this is zen, {key} for cockpit")
    }

    pub fn number(self) -> usize {
        match self {
            Design::Cockpit => 2,
            Design::Zen => 3,
        }
    }

    /// The other one (ctrl-t).
    pub fn next(self) -> Design {
        match self {
            Design::Cockpit => Design::Zen,
            Design::Zen => Design::Cockpit,
        }
    }

    /// Its name, said once when ctrl-t switches to it (the names left the screens' headers in design review 10).
    pub fn name(self) -> &'static str {
        match self {
            Design::Cockpit => "cockpit",
            Design::Zen => "zen",
        }
    }

    /// The design the terminal opens in without --design: the last one chosen with ctrl-t, else Zen: a transcript and
    /// one quiet row, as Claude Code, Codex, pi and OpenCode open (design review 9, the user's choice 2026-11-20; until
    /// 0.1.189 Cockpit for someone with a run log and Aurora on a fresh install, and until 0.1.179 always Cockpit). A
    /// choice made with ctrl-t stays. With it, the design a saved 1 or 4 named (now zen; the file then says 3, so this is
    /// said once).
    pub fn saved() -> (Design, Option<&'static str>) {
        crate::labels::dir().map_or((Design::Zen, None), |d| Design::saved_in(&d))
    }

    fn saved_in(dir: &std::path::Path) -> (Design, Option<&'static str>) {
        let n: Option<usize> = std::fs::read_to_string(dir.join("design")).ok().and_then(|t| t.trim().parse().ok());
        (n.and_then(Design::from_number).unwrap_or(Design::Zen), n.and_then(Design::gone))
    }

    /// A saved 1 or 4 becomes zen's 3, so the note about it is said once: called when a session or a replay opens its
    /// screen. Reading the choice wrote it until review 11, so `--run`, `--help` and the window's app-server (which never
    /// show the note) used it up.
    pub fn settle() {
        if let Ok(dir) = crate::labels::dir() {
            Design::settle_in(&dir);
        }
    }

    fn settle_in(dir: &std::path::Path) {
        if Design::saved_in(dir).1.is_some() {
            Design::Zen.save_in(dir);
        }
    }

    pub fn save(self) {
        if let Ok(dir) = crate::labels::dir() {
            self.save_in(&dir);
        }
    }

    fn save_in(self, dir: &std::path::Path) {
        let _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(dir.join("design"), format!("{}\n", self.number())));
    }
}

pub struct View {
    pub design: Design,
    pub expand_all: bool,
    /// Blocks opened by a click (their full input and output), and the block under the mouse (shaded: a click opens it).
    pub open: std::collections::HashSet<usize>,
    pub hover: Option<usize>,
    /// Where the mouse is (column, row): a link under it is drawn highlighted.
    pub mouse: Option<(u16, u16)>,
    /// The same while a picker is open (`mouse` is empty then: nothing behind it answers).
    pub over: Option<(u16, u16)>,
    /// When the conversation on screen began (ms into tazuna's run): `/new` and `/resume` start the elapsed clock again.
    pub since_ms: f64,
    /// A short note in the composer for a moment ("copied 42 chars"), and when it came.
    pub toast: Option<(String, std::time::Instant)>,
    /// The files this conversation changed (git), and the `/diff` view of them when open.
    pub changed: Vec<Changed>,
    pub diff: Option<DiffPanel>,
    /// A tool's calls or the model calls (cockpit), over the screen.
    pub list: Option<ListPanel>,
    /// `/phone`
    pub phone: Option<phone::PhonePanel>,
    /// `/sync`
    pub sync: Option<sync::SyncPanel>,
    /// another of the user's computers asks to see the conversations here
    pub asks_here: Option<pcs::AsksHere>,
    /// Claude's own questions, where `asking` is about them
    pub questions: Option<ask::Questions>,
    /// The model call under the mouse in the tokens chart.
    pub hover_call: Option<usize>,
    /// Lines scrolled up from the bottom; 0 follows the live tail.
    pub scroll: usize,
    pub clock_ms: f64,
    pub speed: f64,
    pub paused: bool,
    /// Live mode: the user drives a real claude process and the composer takes input.
    pub live: bool,
    pub input: String,
    /// Byte index of the cursor in `input`.
    pub cursor: usize,
    /// Text selected in `input` with the mouse (byte range), drawn highlighted.
    pub select: Option<(usize, usize)>,
    /// A permission question waiting for y/a/n: "Bash: npm test".
    pub asking: Option<String>,
    /// Permission mode (auto, ask, edits, plan).
    pub mode: String,
    /// Tab completions for the word at the cursor (`@` files).
    pub hints: Vec<String>,
    /// The command menu over the message box while it holds only `/...`: each command and what it does, and the one
    /// selected (up and down move, enter runs it, tab puts it in the box).
    pub menu: Vec<(String, String)>,
    pub menu_sel: usize,
    /// Background tasks still running (shown by the composer).
    pub bg_running: usize,
    /// Those tasks: a footer under the transcript follows them live.
    pub running: Vec<TaskRow>,
    /// The ctrl-b view of background tasks, when open.
    pub tasks: Option<TasksPanel>,
    /// The /rewind picker, when open.
    pub rewind: Option<RewindPanel>,
    pub sessions: Option<SessionsPanel>,
    /// The /model picker, when open.
    pub models: Option<ModelsPanel>,
    /// /login, when open.
    pub login: Option<LoginPanel>,
    /// The cache has expired: what the next message re-reads without it.
    pub cold: crate::session::Cold,
    /// "y" chose "allow once" on a destructive command auto asked about: enter confirms it, any other key lets it go (a
    /// message typed into the question can start with "y", design review 13).
    pub confirm: bool,
    /// The question in front is a destructive command auto asked about (live.rs risky), whichever note it shows.
    pub ask_risky: bool,
    /// Whose call the question is about, where an agent's: "the agent “check the tests”"; empty for the conversation's own.
    pub ask_by: String,
    /// The questions waiting behind this one.
    pub ask_more: usize,
    /// Vim mode's state for the composer ("NORMAL", "INSERT"); empty when vim mode is off.
    pub vim: &'static str,
    /// The session is on Claude and Claude cannot run (not installed, signed out): why, for the status in place of "ready"
    /// (design review 14), the header and the welcome.
    pub cant_run: Option<CantRun>,
    /// The last conversation of this folder, for the start screen: when ("2h ago"), and its name or its last message.
    pub last_here: Option<(String, String)>,
}

/// Why no message can run now (`View.cant_run`; main.rs `cant_run`).
#[derive(Clone, Debug, PartialEq)]
pub enum CantRun {
    /// Nobody chose a model and none can run: a first start with nothing set up. Claude is not installed, or signed out;
    /// `keys`: providers whose key is there (in the environment, mostly) but who may not see the code yet.
    NoModel { signed_out: bool, keys: Vec<String> },
    /// Nobody chose a model; these providers are ready, and theirs bill: tazuna starts none of them on its own.
    Choose(Vec<String>),
    /// Claude was asked for (`--model claude-…`, `-c`, a conversation on it) and cannot run.
    Claude { signed_out: bool },
}

impl CantRun {
    /// The status: what to do about it; on a narrow screen the command alone, so the message box keeps its place.
    pub fn status(&self, narrow: bool) -> &'static str {
        match (self, narrow) {
            (CantRun::NoModel { .. }, false) => "add a model with /login",
            (CantRun::NoModel { .. }, true) => "/login",
            (CantRun::Choose(_), false) => "pick a model with /model",
            (_, true) => "/model",
            (CantRun::Claude { signed_out: true }, _) => "Claude isn't signed in: /model",
            (CantRun::Claude { signed_out: false }, _) => "Claude isn't installed: /model",
        }
    }
}

/// Nobody chose a model and none runs: there is none to name, nor a cost.
fn no_model(v: &View) -> bool {
    matches!(v.cant_run, Some(CantRun::NoModel { .. } | CantRun::Choose(_)))
}

/// The header's model and effort. While none was chosen and none runs it says so: it named the lane's Claude model with an
/// effort and a cost on a machine without Claude (review 38).
fn header_model(s: &Session, v: &View) -> (String, String) {
    match () {
        _ if no_model(v) => ("no model yet".into(), String::new()),
        _ if !v.live && s.model.is_empty() => ("recorded session".into(), s.effort.clone()),
        _ => (model_short(&s.model), s.effort.clone()),
    }
}

/// What a click in an open picker is on (`Areas::hits`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    /// A row of its list, by its place in the panel's rows.
    Row(usize),
    /// `/model`: a provider.
    Group(usize),
    /// `/model`: an effort level.
    Level(usize),
    /// `/login`: the address where keys are made.
    Page,
}

/// A picker as drawn: its frame (a click outside closes it), and what is under each place in it.
struct Opened {
    frame: Rect,
    hits: Vec<(Rect, Hit)>,
}

/// `/login`: the providers (name, its state now), and a provider's page while its key is typed.
#[derive(Default)]
pub struct LoginPanel {
    /// Each provider: its name, its state, the line on its terms (empty: none). How each logs in went with 0.1.196's
    /// longer names: an API key for all but Claude, whose state says it, and the column cut the state at 80 columns.
    pub rows: Vec<(String, String, String)>,
    pub selected: usize,
    pub form: Option<LoginForm>,
    /// What was typed to find a provider (the rows are the ones it finds).
    pub filter: String,
    /// How many of the first rows have a key or a sign-in already (a heading of their own, as the window's Yours).
    pub yours: usize,
    /// The selected one's key is saved here and can be taken out (ctrl-x); the question that asks before it is.
    pub removable: bool,
    pub ask: Option<String>,
    /// What a key's removal did, and whether it went well.
    pub said: Option<(String, bool)>,
}

/// A provider's login page, OMP-style: where keys are made (opened in the browser), the key typed so far (its length
/// only: it shows masked), what saving it does.
#[derive(Default)]
pub struct LoginForm {
    pub name: String,
    pub page: String,
    pub opened: bool,
    pub place: String,
    pub example: String,
    pub typed: usize,
    pub host: String,
    pub var: String,
    /// Where its key comes from now (`models::key_source`); empty: none.
    pub has: String,
    /// The line on its terms (`models::Login::note`); empty: none.
    pub note: String,
    /// A sign-in instead of a key (oauth.rs): how it goes; empty for a key.
    pub sign_in: String,
    /// The sign-in's warning (its note) not confirmed yet: the enter that signs in confirms it.
    pub confirm: bool,
    /// Another account can take its place (ChatGPT): `a`.
    pub other: bool,
    /// Antseed: the gateway in use, which an address typed here changes (None: not a gateway's page).
    pub gateway: Option<String>,
    /// What is typed, shown as it is: a gateway's address, not a key (None: masked).
    pub address: Option<String>,
    /// The key it has is saved here and can be taken out (ctrl-x).
    pub removable: bool,
    /// The provider is being asked about the typed key; what it said, or why nothing was saved (false: a refusal).
    pub asking: bool,
    pub said: Option<(String, bool)>,
}

/// `/resume`: this repo's earlier sessions, newest first ("8m ago · 2 messages · fix the login"), and the one selected.
#[derive(Default)]
pub struct SessionsPanel {
    pub rows: Vec<String>,
    /// each row's project ("" none): a heading starts each group when any row is in one
    pub groups: Vec<String>,
    /// how many of the first rows are pinned (the window's or `p`'s): a group of their own
    pub pins: usize,
    pub selected: usize,
    /// a new name being typed for the selected one (r)
    pub rename: Option<String>,
    /// a project being typed for the selected one (m)
    pub filing: Option<String>,
    /// how many were removed (d) while it is open: u puts the last one back
    pub gone: usize,
    /// active `/` search filter (Some("") when search box is open)
    pub filter: Option<String>,
    /// total rows before filtering, for the count badge
    pub total: usize,
    /// the user's computers, this one first, once another one is linked; whose rows these are; and what is said over them
    /// (offline, not shared yet) with the rows that can't be opened then
    pub computers: Vec<Computer>,
    pub computer: usize,
    pub about: String,
    pub shut: Vec<bool>,
    /// it shows them here; else it was asked for them, and shows the number this one shows
    pub open: bool,
    pub asked: bool,
    /// it can be asked: its tazuna was heard of
    pub able: bool,
    /// the number both screens show while it was asked, to compare
    pub number: Option<String>,
    /// they can be answered, renamed and removed from here, and new ones started
    pub writes: bool,
}

/// One of the computers over `/resume`'s list.
#[derive(Clone, Default)]
pub struct Computer {
    pub name: String,
    pub off: bool,
    pub asks: bool,
    pub works: bool,
}

pub struct RewindPanel {
    /// The messages sent so far, oldest first.
    pub items: Vec<String>,
    pub selected: usize,
    /// a conversation of another computer's: the files alone are put back there
    pub far: bool,
}

pub struct ModelsPanel {
    pub rows: Vec<ModelRow>,
    pub selected: usize,
    /// What has been typed to narrow the list.
    pub filter: String,
    /// The left pane, OMP-style: "All models" then each provider (name, how many models, usable now, why not and the line
    /// on its terms), the one
    /// selected, and whether the keys move in the right pane (its models) or in the left (the providers).
    pub groups: Vec<(String, usize, bool, String)>,
    pub group: usize,
    pub in_models: bool,
    /// A model chosen, its effort being picked: (its label, its levels, the one selected, the key line, what the switch
    /// costs where it rebuilds Claude's cache; empty: nothing to say).
    pub effort: Option<(String, Vec<String>, usize, &'static str, String)>,
}

#[derive(Default)]
pub struct ModelRow {
    pub label: String,
    /// Whose it is, said after its name in faint where the list mixes providers ("Mistral"); empty: not said.
    pub provider: String,
    /// One model at several providers: its rows stand together under its name (the number is the same for all of them), each
    /// by its provider and, where that is not enough, what tells it from the others ("Fast", its own id).
    pub same: Option<usize>,
    pub more: String,
    /// The selected row's effort levels ("effort low to max"), and whether tab pins one of several providers behind it.
    pub levels: String,
    pub pins: bool,
    pub place: String,
    pub price: String,
    pub note: String,
    /// "6.8 (308)": our judge and its runs; "32": Artificial Analysis' index (empty where unknown).
    pub bench: String,
    pub aa: String,
    /// 0 ready, 1 no key, 2 provider not trusted (the code would go there), 3 unchecked route, 4 not allowed on the key
    pub state: u8,
    /// Why it cannot be picked and what to do (the key variable, the trusted list's path), where it cannot.
    pub why: String,
    pub stale: bool,
    pub current: bool,
}

pub struct TasksPanel {
    pub rows: Vec<TaskRow>,
    pub selected: usize,
}

#[derive(Clone)]
pub struct TaskRow {
    pub kind: String,
    pub description: String,
    pub status: String,
    pub secs: u64,
    pub output: String,
    /// A subagent's type, tokens and tool calls so far, and what it is doing now.
    pub agent: String,
    pub tokens: u64,
    pub tools: u64,
    pub doing: String,
}

/// Screen regions the effects target.
#[derive(Default)]
pub struct Areas {
    /// Flashes when a tool finishes.
    pub pulse: Rect,
    /// Rows of the newest block, when it is on screen at the bottom.
    pub last_block: Option<Rect>,
    /// Where the transcript is drawn: mouse selection stays inside it.
    pub transcript: Rect,
    /// The block shown on each row of the transcript (None: a gap), for clicks and hovering.
    pub rows: Vec<Option<usize>>,
    /// Links on screen and where they open to: a click opens one in the browser.
    pub links: Vec<(Rect, String)>,
    /// The files panel (cockpit): a click there opens the changed files and their diffs.
    pub files: Option<Rect>,
    /// The cost panel (cockpit): a click there opens /usage, every account.
    pub cost: Option<Rect>,
    /// The diff view's file rows and which file each is: a click opens that file in the editor.
    pub diff_files: Vec<(Rect, usize)>,
    /// The tools panel's rows and the tool on each (cockpit): a click lists that tool's calls.
    pub tool_rows: Vec<(Rect, String)>,
    /// The tokens panel (cockpit): a click lists every model call.
    pub tokens: Option<Rect>,
    /// The bar chart of output per call and the call its first bar is: the mouse over a bar names that call.
    pub bars: Option<(Rect, usize)>,
    /// The transcript line on the transcript's first row.
    pub top_line: usize,
    /// The composer's text area (inside its border): a click there puts the cursor under it, a drag selects.
    pub composer: Option<Rect>,
    /// A list modal: where it is (a click outside closes it), its link labels (a click opens one) and its rows (a
    /// click unfolds one).
    pub list: Option<Rect>,
    pub list_links: Vec<(Rect, String)>,
    pub list_rows: Vec<(Rect, usize)>,
    /// How far up from its end the transcript stands (`stay`): the caller holds `View::scroll` to it.
    pub scroll: usize,
    /// The open list's last scroll that still fills its panel: the caller holds the list's scroll to it.
    pub list_top: Option<usize>,
    /// The open `/diff` preview's last scroll that still fills its right pane (prevents PgDn/j overshoot; review 25, C3).
    pub diff_max_scroll: Option<usize>,
    /// ctrl-b's task rows: a click opens one.
    pub task_rows: Vec<(Rect, usize)>,
    /// Cockpit's pinned question over the stream, where it shows: the overlays still open over both.
    pub pin: Option<Rect>,
    /// `/model`, `/login`, `/resume` or `/rewind`, while one is open: its frame, and what a click in it is on.
    pub picker: Option<Rect>,
    pub hits: Vec<(Rect, Hit)>,
}

/// One file this conversation changed, with its lines added and removed (git).
#[derive(Clone)]
pub struct Changed {
    /// From the repository's root (`changed_at` finds it).
    pub path: String,
    /// The name it had, for a renamed one.
    pub from: Option<String>,
    pub added: u64,
    pub removed: u64,
    /// The diff as the agent's edit tools wrote it, for a file git shows no change in now (committed during the
    /// conversation, or outside the repo); None: git has the diff.
    pub diff: Option<Vec<String>>,
}

/// A list over the screen (cockpit): a tool's calls, or every model call. ↑↓ and the wheel scroll it, esc closes.
/// How a list row is drawn: plain, failed (red), a section's heading, a note (dimmed), or a line across the panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tone {
    #[default]
    Plain,
    Bad,
    Head,
    Dim,
    Rule,
    /// a name (a key, a command), and from column `PAIR` on what it is: that wraps under itself
    Pair,
}

/// Where a `Tone::Pair` row's second column begins.
const PAIR: usize = 18;

pub struct ListPanel {
    pub title: String,
    /// The column heads, drawn above the rows.
    pub head: String,
    pub rows: Vec<(String, Tone)>,
    pub scroll: usize,
    /// A row's link (a fetched page): its text from `link_from` on is drawn as a link, a click opens it.
    pub links: Vec<Option<String>>,
    pub link_from: usize,
    /// Columns scrolled to the right (←/→, shift+wheel): long rows ran off the modal with no way to read them.
    pub hscroll: usize,
    /// A row's whole text (a long command), unfolded under it when the row is clicked; rows show cut to the modal.
    pub details: Vec<Option<String>>,
    pub open: std::collections::BTreeSet<usize>,
    /// Still being read (/usage asks several accounts): the first row turns with a spinner until the rows come.
    pub pending: bool,
}

/// `/diff` (or a click on the files panel): the changed files, the selected one's diff, how far it is scrolled,
/// whether generated caches/build output are shown (`g`), and whether long diff lines wrap (`w`).
pub struct DiffPanel {
    pub selected: usize,
    pub diff: Vec<String>,
    pub scroll: usize,
    pub show_gen: bool,
    pub wrap: bool,
}

// Terminal height of the current frame, so `welcome()` drops to a compact badge on short screens (< 22 rows)
// without decapitating the 11×5 Stroke Order mark (review 24, C7).
thread_local! { static SCREEN_HEIGHT: std::cell::Cell<u16> = const { std::cell::Cell::new(40) }; }

/// Whether `path` is build output or a cache that should fold out of `/diff` and Cockpit `files` by default
/// (matches Desktop `generated()` in `desktop/src/lib/types.ts`).
pub fn is_generated(path: &str) -> bool {
    let p = path.replace('\\', "/");
    let segs: Vec<&str> = p.split('/').collect();
    if segs.iter().any(|s| matches!(*s, "__pycache__" | ".pytest_cache" | ".mypy_cache" | ".ruff_cache" | "node_modules" | ".next" | ".vite" | ".turbo" | ".cache" | ".DS_Store")) {
        return true;
    }
    let lower = p.to_ascii_lowercase();
    lower.ends_with(".pyc") || lower.ends_with(".pyo") || lower.ends_with(".o") || lower.ends_with(".class") || lower.ends_with(".tsbuildinfo")
}

/// Cache hit share to a tenth of a percent (matching Desktop `pct1`/`pctText`), never rounding <100% up to 100%.
pub fn pct_tenths(part: u64, whole: u64) -> String {
    if whole == 0 || part == 0 {
        return "0".into();
    }
    if part >= whole {
        return "100".into();
    }
    let p = (((part as f64 / whole as f64) * 1000.0).round() / 10.0).clamp(0.1, 99.9);
    if p.fract().abs() < 0.05 { format!("{p:.0}") } else { format!("{p:.1}") }
}

pub fn draw(f: &mut Frame, s: &Session, v: &View) -> Areas {
    SCREEN_HEIGHT.set(f.area().height);
    let th = v.design.theme();
    f.render_widget(ratatui::widgets::Block::new().style(Style::new().bg(th.canvas)), f.area());
    let areas = match v.design {
        Design::Cockpit => cockpit::draw(f, s, v, th),
        Design::Zen => zen::draw(f, s, v, th),
    };
    let mut areas = areas;
    areas.links = link_cells(f.buffer_mut(), areas.transcript, &links_in(s, &areas.rows));
    // the link under the mouse, highlighted (reversed): it is clickable, and without a change it looked like plain text
    if let Some((x, y)) = v.mouse {
        let pos = ratatui::layout::Position::new(x, y);
        if let Some((r, _)) = areas.links.iter().find(|(r, _)| r.contains(pos)) {
            let buf = f.buffer_mut();
            for cy in r.y..r.y + r.height {
                for cx in r.x..r.x + r.width {
                    if let Some(c) = buf.cell_mut((cx, cy)) {
                        c.modifier.insert(Modifier::REVERSED);
                    }
                }
            }
        }
    }
    // a modal over the screen: what is behind it fades to the border colour, so the modal reads on its own (a user
    // found the list mixed into the transcript and panels, 2026-11-05; a terminal cannot blur)
    let over = v.tasks.is_some() || v.rewind.is_some() || v.sessions.is_some() || v.diff.is_some() || v.models.is_some() || v.list.is_some() || v.login.is_some() || v.phone.is_some() || v.sync.is_some() || v.asks_here.is_some();
    if over {
        let area = f.area();
        // (a message held for want of a model stays readable: the list opened because of it, review 38)
        let held = areas.composer.filter(|_| v.cant_run.is_some() && !v.input.is_empty());
        let buf = f.buffer_mut();
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                if let Some(c) = buf.cell_mut((x, y)) {
                    let ink = if held.is_some_and(|r| r.contains(ratatui::layout::Position::new(x, y))) { th.dim } else { th.border };
                    c.set_style(Style::new().fg(ink).bg(th.canvas).remove_modifier(Modifier::all()));
                    // words fade; the start screen's mark goes: what opens lies over half of it, and the other half stood
                    // under /usage as a broken piece (review 55)
                    if matches!(c.symbol(), "▄" | "▀" | "█") {
                        c.set_symbol(" ");
                    }
                }
            }
        }
    }
    // where every overlay opens: one column (zen's own; in cockpit the same width over the screen's middle), over the
    // transcript's rows, so the message box stays in sight; a screen too short for that gives all of itself. Until
    // 0.1.193 each overlay had a width and a place of its own (five of them, design review 11).
    let full = f.area();
    let w = full.width.saturating_sub(4).min(zen::MAX_WIDTH).max(full.width.min(20));
    // the stream with the pin over it: under the pin's rows a short screen's overlays covered the header and the box
    let stream = areas.pin.map_or(areas.transcript, |p| p.union(areas.transcript));
    let band = if stream.height >= 8 { Rect { x: full.x + (full.width - w) / 2, width: w, y: stream.y, height: stream.height } } else { full };
    // the box holds only `/…`: its commands over it, or that none matches (the menu just went)
    let slash = v.asking.is_none() && v.input.len() > 1 && v.input.starts_with('/') && !v.input.contains(char::is_whitespace);
    if v.live && (!v.menu.is_empty() || (slash && v.hints.is_empty())) {
        draw_menu(f, v, th, Rect { x: full.x + (full.width - w) / 2, width: w, y: stream.y, height: stream.height });
    }
    if let Some(p) = &v.tasks {
        areas.task_rows = draw_tasks(f, p, th, band);
    }
    let mut picker = None;
    if let Some(p) = &v.rewind {
        picker = Some(draw_rewind(f, p, th, band));
    }
    if let Some(p) = &v.sessions {
        picker = Some(draw_sessions(f, p, th, band));
    }
    if let Some(p) = &v.diff {
        let (hits, max_scroll) = draw_diff(f, &v.changed, p, th, v.mouse, band, s.on.is_some());
        areas.diff_files = hits;
        areas.diff_max_scroll = Some(max_scroll);
    }
    if let Some(p) = &v.models {
        picker = Some(draw_models(f, p, th, band));
    }
    if let Some(p) = &v.login {
        picker = Some(draw_login(f, p, th, band));
    }
    if let Some(p) = &v.phone {
        picker = Some(phone::draw(f, p, th, band, crate::phone::now()));
    }
    if let Some(p) = &v.sync {
        picker = Some(sync::draw(f, p, th, band, crate::phone::now()));
    }
    if let Some(p) = &v.asks_here {
        picker = Some(pcs::draw(f, p, th, band));
    }
    if let Some(Opened { frame, hits }) = picker {
        // the row under the mouse, lifted a little: a click selects it
        let under = v.over.and_then(|(x, y)| hits.iter().find(|(r, _)| r.contains(ratatui::layout::Position::new(x, y))));
        for (x, y) in under.into_iter().flat_map(|(r, _)| (r.y..r.bottom()).flat_map(|y| (r.x..r.right()).map(move |x| (x, y)))) {
            if let Some(c) = f.buffer_mut().cell_mut((x, y)).filter(|c| !c.modifier.contains(Modifier::REVERSED)) {
                c.set_bg(th.surface);
            }
        }
        (areas.picker, areas.hits) = (Some(frame), hits);
    }
    if let Some(p) = &v.list {
        let top;
        (areas.list, areas.list_links, areas.list_rows, top) = draw_list(f, p, th, v.clock_ms, band);
        areas.list_top = Some(top);
    }
    // (zen names its box only while something is typed: it is what is under the transcript)
    let below = Rect { y: areas.transcript.bottom(), height: full.bottom().saturating_sub(areas.transcript.bottom()), ..full };
    CARET.set(caret_in(f.buffer_mut(), (!over).then_some(areas.composer.unwrap_or(below)), th));
    areas
}

/// Where typing goes in this frame: the drawn cursor in the message box (the question's "?" while one waits there and
/// nothing is typed), or, in what opened over the screen (no box then), its field's or the row that is picked.
fn caret_in(buf: &ratatui::buffer::Buffer, composer: Option<Rect>, th: &Theme) -> Option<(u16, u16)> {
    let find_cell = |r: Rect, ours: &dyn Fn(&ratatui::buffer::Cell) -> bool| {
        (r.y..r.bottom()).rev().flat_map(|y| (r.x..r.right()).map(move |x| (x, y))).find(|&at| buf.cell(at).is_some_and(ours))
    };
    let find = |r: Rect, mark: &str, ours: &dyn Fn(&ratatui::buffer::Cell) -> bool| find_cell(r, &|c| c.symbol() == mark && ours(c));
    match composer {
        // (vim's block has the letter it stands on)
        Some(r) => find(r, CURSOR, &|_| true).or_else(|| find_cell(r, &|c| c.fg == th.accent && c.modifier.contains(Modifier::REVERSED))).or_else(|| find(r, "?", &|c| c.fg == th.warn)),
        // what is behind it has lost its colours: the mark in the accent, or in the picked row's fill, is its own
        None => [CURSOR, "›"].iter().find_map(|mark| find(buf.area, mark, &|c| c.fg == th.accent || c.modifier.contains(Modifier::REVERSED))),
    }
}

/// One frame for everything that opens over the screen: a rounded grey border matching Cockpit, the title on its left
/// (bold; what follows "   " faint), a count on its right, the keys along the bottom (whole ones only). Returns its inside.
fn overlay(f: &mut Frame, th: &Theme, area: Rect, title: &str, count: &str, keys: &str) -> Rect {
    use ratatui::widgets::{Block, BorderType, Borders, Clear};
    f.render_widget(Clear, area);
    let room = (area.width as usize).saturating_sub(4);
    let (name, more) = title.split_once("   ").unwrap_or((title, ""));
    // the count only where the title's name fits whole beside it
    let count = if name.width() + count.width() + 4 <= room { count } else { "" };
    let left = room.saturating_sub(if count.is_empty() { 0 } else { count.width() + 4 });
    let name = ellipsis(name, left);
    let more = if more.is_empty() || left < name.width() + 6 { String::new() } else { format!("  {}", ellipsis(&undot(more), left - name.width() - 2)) };
    let mut block = Block::new().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(st(th.border)).style(Style::new().bg(th.canvas))
        .title_top(Line::from(vec![Span::raw(" "), Span::styled(name, st(th.text).add_modifier(Modifier::BOLD)), Span::styled(more, st(th.faint)), Span::raw(" ")]));
    if !count.is_empty() {
        block = block.title_top(Line::from(vec![Span::styled(format!(" {count} "), st(th.faint)), Span::styled("─", st(th.border))]).right_aligned());
    }
    let keys = match keys.rsplit_once("   ").filter(|(_, last)| last.starts_with("esc ")) {
        // the way out is said last and always: at 40 columns "↑↓ move   enter runs" left no room for it
        Some((first, esc)) if esc.width() <= room => [whole_hints(first, room.saturating_sub(esc.width() + 3)), esc.to_string()].into_iter().filter(|k| !k.is_empty()).collect::<Vec<_>>().join("   "),
        _ => whole_hints(keys, room),
    };
    if !keys.is_empty() {
        block = block.title_bottom(Line::from(Span::styled(format!(" {keys} "), st(th.faint))));
    }
    let inner = block.inner(area);
    f.render_widget(block, area);
    inner
}

/// Stable viewport scroll offset per list slot: moves the top only when `selected` reaches above or below the visible
/// window, instead of shifting the whole list on every Up press.
fn stable_first(slot: usize, selected: usize, len: usize, room: usize) -> usize {
    thread_local! { static TOPS: std::cell::RefCell<[usize; 8]> = const { std::cell::RefCell::new([0; 8]) }; }
    let room = room.max(1);
    // A filter can remove the selection (/login uses usize::MAX for no match).
    let selected = selected.min(len.saturating_sub(1));
    TOPS.with(|t| {
        let mut tops = t.borrow_mut();
        let mut top = tops[slot].min(len.saturating_sub(room));
        if selected < top {
            top = selected;
        } else if selected >= top + room {
            top = selected + 1 - room;
        }
        tops[slot] = top;
        top
    })
}

/// A list's rows with a heading over each group (`group`: the one a row is in; None: in none), as the lines they take: a
/// row, or (with true) the heading of the row after it.
fn with_heads<K: PartialEq>(len: usize, group: &dyn Fn(usize) -> Option<K>) -> Vec<(usize, bool)> {
    (0..len).flat_map(|i| {
        let g = group(i);
        let starts = g.is_some() && (i == 0 || group(i - 1) != g);
        [starts.then_some((i, true)), Some((i, false))]
    }).flatten().collect()
}

/// The `room` of those lines that show: the selected row, with its heading over it when it is a group's first; a group that
/// began further up is named on the first line, in place of a row.
fn heads_in_view<K: PartialEq>(slot: usize, lines: &[(usize, bool)], group: &dyn Fn(usize) -> Option<K>, selected: usize, room: usize) -> Vec<(usize, bool)> {
    let at = lines.iter().position(|l| *l == (selected, false)).unwrap_or(0);
    let mut top = stable_first(slot, at, lines.len(), room);
    let inside = |t: usize| room > 2 && lines.get(t).is_some_and(|l| !l.1 && group(l.0).is_some());
    if at == top && inside(top) {
        top -= 1;
    }
    let mut out: Vec<(usize, bool)> = lines.iter().skip(top).take(room).copied().collect();
    if inside(top) {
        out[0].1 = true;
    }
    out
}

/// What is typed in a field: too long for it, its end ("…the end"), where the typing goes on.
fn typed_end(t: &str, room: usize) -> String {
    if t.width() <= room {
        return t.to_string();
    }
    let (mut used, mut from) = (1, t.len());
    for (i, g) in t.grapheme_indices(true).rev() {
        used += g.width();
        if used > room {
            break;
        }
        from = i;
    }
    format!("…{}", &t[from..])
}

/// A page's parts in `room` lines, each with how soon it goes when they are too many: the highest first, 0 never. What is
/// still too long ends in "…".
fn fit_parts(mut parts: Vec<(u8, Vec<Line<'static>>)>, room: usize, width: usize) -> Vec<Line<'static>> {
    while parts.iter().map(|p| p.1.len()).sum::<usize>() > room {
        let Some(k) = parts.iter().enumerate().rev().filter(|(_, p)| p.0 > 0).max_by_key(|(_, p)| p.0).map(|(k, _)| k) else { break };
        parts.remove(k);
    }
    cut_lines(parts.into_iter().flat_map(|p| p.1).collect(), room, width)
}

/// The first `n` of `lines`; what follows them shows as a "…" at the end of the last one.
fn cut_lines(mut lines: Vec<Line<'static>>, n: usize, width: usize) -> Vec<Line<'static>> {
    if lines.len() > n {
        lines.truncate(n);
        if let Some(s) = lines.last_mut().and_then(|l| l.spans.last_mut()) {
            let t = s.content.trim_end();
            s.content = if t.width() < width { format!("{t}…") } else { ellipsis(&format!("{t}…"), width) }.into();
        }
    }
    lines
}

/// An overlay's place in the band: `rows` of content high (as many as fit), from the band's top; a completion menu sits
/// at its bottom, over the message box.
fn overlay_area(band: Rect, rows: usize, bottom: bool) -> Rect {
    let h = (rows.min(u16::MAX as usize - 2) as u16 + 2).min(band.height);
    Rect { y: if bottom { band.bottom() - h } else { band.y }, height: h, ..band }
}

/// The selected row of every list: the accent as a fill, bold; each list marks it with `›` too, so it shows without
/// colour. The model list's was the row's own ink reversed, /rewind's the accent without a fill (design review 11).
fn picked(th: &Theme) -> Style {
    Style::new().fg(th.accent).bg(th.bg).add_modifier(Modifier::REVERSED | Modifier::BOLD)
}

/// The command menu, just over the message box (the transcript's bottom): up to 10 rows, the selected one marked and
/// kept in view.
fn draw_menu(f: &mut Frame, v: &View, th: &Theme, over: Rect) {
    if over.height < 4 || over.width < 20 {
        return;
    }
    let none = v.menu.is_empty();
    // Claude's commands after tazuna's, under a heading of their own (editor::command_menu): one row more
    let claude_at = v.menu.iter().position(|(_, d)| crate::editor::claude_row(d).is_some());
    let area = overlay_area(over, if none { 1 } else { (v.menu.len() + claude_at.is_some() as usize).min(10) }, true);
    let sel = v.menu_sel.min(v.menu.len().saturating_sub(1));
    let count = if none { String::new() } else { format!("{}/{}", sel + 1, v.menu.len()) };
    // esc clears the draft, and the menu goes with it ("esc closes" promised the draft would stay, design review 11)
    let inner = overlay(f, th, area, "commands", &count, if none { "esc clears" } else { "↑↓ move   enter runs   tab fills in   esc clears" });
    let w = inner.width as usize;
    if none {
        // the menu just went when nothing matched, as if the box had stopped completing (design review 11)
        let said = Line::from(vec![Span::styled(" no command matches ", st(th.faint)), Span::styled(ellipsis(&plain(&v.input), w.saturating_sub(21)), st(th.text))]);
        f.render_widget(Paragraph::new(said), inner);
        return;
    }
    // by the rows the box shows, which may be fewer than the list's ten: in a short window the selected row scrolled out
    // of sight under the border (design review 11)
    let shown = inner.height as usize;
    // the rows drawn: a command by its index, the heading as None
    let rows: Vec<Option<usize>> = (0..v.menu.len()).flat_map(|i| [(claude_at == Some(i)).then_some(None), Some(Some(i))]).flatten().collect();
    let at = rows.iter().position(|r| *r == Some(sel)).unwrap_or(0);
    let first = stable_first(6, at, rows.len(), shown);
    let name_w = v.menu.iter().map(|(c, _)| c.width()).max().unwrap_or(8).min(24) + 3;
    let lines: Vec<Line> = rows.iter().skip(first).take(shown).map(|r| {
        let Some(i) = *r else { return Line::from(Span::styled(" Claude", st(th.faint).add_modifier(Modifier::BOLD))) };
        let (c, d) = &v.menu[i];
        // "Clear the conversation", as tazuna's own read
        let d: String = match crate::editor::claude_row(d) {
            Some(r) => r.chars().take(1).flat_map(char::to_uppercase).chain(r.chars().skip(1)).collect(),
            None => d.clone(),
        };
        let on = i == sel;
        // the selected row has a mark too, as the model and session lists: with NO_COLOR the terminal library resets
        // every attribute with its (empty) colour, so the fill alone left no row marked (design review 11)
        let name: String = format!("{}{c:<n$}", if on { "›" } else { " " }, n = name_w - 1).chars().take(name_w).collect();
        // a description cut short ends in "…" (cockpit's narrower menu cut "(enable, disca" with nothing, design review 10)
        let about = ellipsis(&d, w.saturating_sub(name_w + 1));
        let pad = " ".repeat(w.saturating_sub(name.width() + about.width()));
        let style = if on { picked(th) } else { st(th.text).add_modifier(Modifier::BOLD) };
        Line::from(vec![Span::styled(name, style), Span::styled(about, if on { style.remove_modifier(Modifier::BOLD) } else { st(th.dim) }), Span::styled(pad, style)])
    }).collect();
    f.render_widget(Paragraph::new(lines), inner);
}

/// The hints of `keys` (apart by three spaces) that fit whole in `room` columns, from the first on: a row cut at the edge read
/// "enter ch" and "tab provi" (design review 11).
fn whole_hints(keys: &str, room: usize) -> String {
    let mut out = String::new();
    for k in keys.split("   ") {
        let next = if out.is_empty() { k.to_string() } else { format!("{out}   {k}") };
        if next.trim_end().width() > room {
            break;
        }
        out = next;
    }
    out
}

/// A meter's row with its bar (█ used, ░ left) `by` cells shorter, at least 6, the used share kept.
fn shrink_bar(r: &str, by: usize) -> String {
    let n = r.chars().filter(|c| matches!(c, '█' | '░')).count();
    let to = n.saturating_sub(by).max(6.min(n));
    let full = (r.chars().filter(|&c| c == '█').count() * to + n / 2) / n.max(1);
    let (mut out, mut done) = (String::new(), false);
    for c in r.chars() {
        if !matches!(c, '█' | '░') {
            out.push(c);
        } else if !std::mem::replace(&mut done, true) {
            out.push_str(&"█".repeat(full));
            out.push_str(&"░".repeat(to - full));
        }
    }
    out
}

/// `t` in at most `w` columns, ending in "…" when it had to be cut.
pub fn ellipsis(t: &str, w: usize) -> String {
    if w == 0 { return String::new(); }
    if t.width() <= w {
        return t.to_string();
    }
    let mut out = String::new();
    let mut used = 1;
    for c in t.graphemes(true) {
        used += c.width();
        if used > w { break; }
        out.push_str(c);
    }
    // "Z.ai Coding …" read as a word left out: the cut ends on the last letter (design review 13)
    out.truncate(out.trim_end().len());
    out + "…"
}

/// A ListPanel in the middle of the screen: its title, the column heads, the rows that fit (failed ones in red).
/// The list drawn, its links and rows for clicks, and the last scroll that still fills the panel (the caller holds
/// `scroll` to it).
fn draw_list(f: &mut Frame, p: &ListPanel, th: &Theme, clock_ms: f64, band: Rect) -> (Option<Rect>, Vec<(Rect, String)>, Vec<(Rect, usize)>, usize) {
    // a rule straight under a heading is not drawn: a section is its bold heading, as the window's (v8.html)
    let ruled = |i: usize| p.rows[i].1 == Tone::Rule && i > 0 && p.rows[i - 1].1 == Tone::Head;
    // the text's width: the band less the border and a column of margin on each side
    let width = band.width.saturating_sub(4) as usize;
    // the meters' bars shrink together, down to 6 cells, before a row is cut: "5-hour session ▬▬▬▬▬▬▬▬ 15%   resets …" at
    // 80 columns (/usage, design review 13)
    let meter = |r: &str| r.contains('█') || r.contains('░');
    let over = p.rows.iter().filter(|r| meter(&r.0)).map(|r| r.0.width().saturating_sub(width)).max().unwrap_or(0);
    let fit = |r: &str| if over > 0 && p.hscroll == 0 && meter(r) { shrink_bar(r, over) } else { r.to_string() };
    // sideways scrolled: the text from there on; else cut to the modal with "…" (a click unfolds it)
    let cut = |t: &str| -> String {
        let t: String = t.chars().skip(p.hscroll).collect();
        if p.hscroll == 0 && t.width() > width { format!("{}…", t.chars().take(width.saturating_sub(1)).collect::<String>()) } else { t }
    };
    // a note (dim prose) longer than the panel wraps, its later lines under its text: "55%  Review sessions…" ended
    // "8 or m…" at 80 columns (the user, 2026-11-24). Meters, links and tables keep their columns and scroll sideways.
    // So does a sentence, and what a key does: a phone's terminal has some 40 columns, and /keys lost half of each there.
    let alone = |i: usize| p.details.get(i).is_none_or(Option::is_none) && p.links.get(i).is_none_or(Option::is_none);
    let wraps = |i: usize| p.hscroll == 0 && p.rows[i].0.width() > width && match p.rows[i].1 {
        Tone::Dim | Tone::Pair => true,
        Tone::Plain => alone(i) && !(p.pending && i == 0) && !p.rows[i].0.trim().contains("  ") && !meter(&p.rows[i].0),
        _ => false,
    };
    let wrapped = |i: usize| -> Vec<String> {
        let r = p.rows[i].0.as_str();
        let indent = r.len() - r.trim_start().len();
        let body = r.trim_start();
        // "55%  " leads, the text's own column holds the later lines
        let at = if p.rows[i].1 == Tone::Pair { r.char_indices().nth(PAIR).map(|c| c.0 - indent) } else { body.find("  ").filter(|&k| k <= 5).map(|k| k + 2) };
        let (lead, rest) = body.split_at(at.unwrap_or(0));
        let hang = indent + lead.width();
        wrap_words(rest, width.saturating_sub(hang).max(10)).into_iter().enumerate()
            .map(|(n, l)| if n == 0 { format!("{}{lead}{l}", " ".repeat(indent)) } else { format!("{}{l}", " ".repeat(hang)) }).collect()
    };
    let detail_lines = |i: usize| p.open.contains(&i).then(|| p.details.get(i).cloned().flatten()).flatten()
        .map_or(0, |d| d.chars().count().div_ceil(width.saturating_sub(p.link_from.min(width / 3)).max(10)));
    let height = |i: usize| if ruled(i) { 0 } else { (if wraps(i) { wrapped(i).len() } else { 1 }) + detail_lines(i) };
    // as tall as its rows as drawn: a note's wrapped lines counted, its last line ("…Atlassian Rovo" / "1%") fell under the
    // panel's edge (design review 13)
    let drawn: usize = (0..p.rows.len()).map(height).sum();
    let total_rows = drawn + usize::from(!p.head.is_empty());
    let area = overlay_area(band, total_rows, false);
    let scrolls = total_rows > area.height.saturating_sub(2) as usize;
    // only advertise keys that actually do something here (hide ↑↓ scroll when every row already fits, e.g. /usage)
    let cut_row = p.hscroll > 0 || p.rows.iter().enumerate().any(|(i, r)| !wraps(i) && fit(&r.0).width() > width);
    let keys = [if scrolls { "↑↓ scroll" } else { "" }, if p.details.iter().any(Option::is_some) { "click unfolds a row" } else { "" }, if cut_row { "←→ sideways" } else { "" }, "esc closes"]
        .into_iter().filter(|k| !k.is_empty()).collect::<Vec<_>>().join("   ");
    let inner = overlay(f, th, area, &p.title, "", &keys);
    let inner = Rect { x: inner.x + 1, width: inner.width.saturating_sub(2), ..inner };
    let room = inner.height as usize;
    // the last top that still fills the panel: scrolling went on to the last row alone, a page of empty space under it
    // (/usage, the user, 2026-11-24)
    let (mut top_max, mut used) = (p.rows.len(), usize::from(!p.head.is_empty()));
    while top_max > 0 && used + height(top_max - 1) <= room {
        top_max -= 1;
        used += height(top_max);
    }
    let mut lines = if p.head.is_empty() { vec![] } else { vec![Line::from(Span::styled(cut(&p.head), st(th.faint)))] };
    let (mut links, mut rows) = (vec![], vec![]);
    for (i, (r, tone)) in p.rows.iter().enumerate().skip(p.scroll.min(top_max)) {
        if lines.len() >= room {
            break;
        }
        if ruled(i) {
            continue;
        }
        let y = inner.y + lines.len() as u16;
        let color = match tone {
            Tone::Bad => st(th.err),
            Tone::Head => st(th.text).add_modifier(Modifier::BOLD),
            Tone::Dim => st(th.faint),
            Tone::Plain | Tone::Pair | Tone::Rule => st(th.text),
        };
        if *tone == Tone::Rule {
            lines.push(Line::from(Span::styled("─".repeat(width), st(th.border))));
            continue;
        }
        let shown = if p.pending && i == 0 { cut(&format!("{} {r}", spinner(clock_ms))) } else { cut(&fit(r)) };
        rows.push((Rect::new(inner.x, y, inner.width, 1), i));
        match p.links.get(i).cloned().flatten() {
            None if wraps(i) => {
                for l in wrapped(i) {
                    if lines.len() >= room {
                        break;
                    }
                    lines.push(Line::from(Span::styled(l, color)));
                }
            }
            Some(url) => {
                // the label after the fixed columns is the link: underlined, opened on a click
                let at = p.link_from.saturating_sub(p.hscroll).min(shown.chars().count());
                let (a, b): (String, String) = (shown.chars().take(at).collect(), shown.chars().skip(at).collect());
                links.push((Rect::new(inner.x + at as u16, y, (b.width() as u16).min(inner.width.saturating_sub(at as u16)), 1), url));
                lines.push(Line::from(vec![Span::styled(a, color), Span::styled(b, st(th.accent).add_modifier(Modifier::UNDERLINED))]));
            }
            // a meter (█ used, ░ left in its row's text) as a thin bar: the used part heavy in the accent (red on a failed
            // row), the rest a light line, so it reads without colour too
            None if shown.contains('█') || shown.contains('░') => {
                let bar = if *tone == Tone::Bad { st(th.err) } else { st(th.accent) };
                let mut spans: Vec<Span> = vec![];
                for c in shown.chars() {
                    let (c, s) = match c { '█' => ('━', bar), '░' => ('─', st(th.border)), _ => (c, color) };
                    match spans.last_mut() {
                        Some(last) if last.style == s => last.content.to_mut().push(c),
                        _ => spans.push(Span::styled(c.to_string(), s)),
                    }
                }
                lines.push(Line::from(spans));
            }
            None => lines.push(Line::from(Span::styled(shown, color))),
        }
        // an unfolded row: its whole text under it, wrapped, indented to the label's column, dimmed
        if let Some(d) = p.open.contains(&i).then(|| p.details.get(i).cloned().flatten()).flatten() {
            let indent = p.link_from.min(width / 3);
            let w = width.saturating_sub(indent).max(10);
            for chunk in d.chars().collect::<Vec<_>>().chunks(w) {
                if lines.len() >= room {
                    break;
                }
                lines.push(Line::from(Span::styled(format!("{}{}", " ".repeat(indent), chunk.iter().collect::<String>()), st(th.dim))));
            }
        }
    }
    f.render_widget(Paragraph::new(lines), inner);
    (Some(area), links, rows, top_max)
}

/// The files the agent's edit tools wrote that `skip` (git's list) leaves out, each with a diff built from the calls
/// themselves: an edit's old text as removed lines and its new text as added ones, a write's content as added. For a
/// file committed during the conversation, or one outside the repo: git shows no change there (a user's panel read
/// "no changes in the repo · 5 files written outside it" with nothing to open, 2026-11-05).
pub fn written_by_tools(s: &Session, skip: &[String]) -> Vec<Changed> {
    let mut out: Vec<Changed> = Vec::new();
    for b in &s.blocks {
        let Block::Tool(t) = b else { continue };
        let path = tool_arg(t, "path");
        if path.is_empty() || t.error {
            continue;
        }
        let Some(pairs) = t.replaced() else { continue };
        let f = repo_path(&s.cwd, path);
        if skip.contains(&f) {
            continue;
        }
        let i = match out.iter().position(|c| c.path == f) {
            Some(i) => i,
            None => {
                out.push(Changed { path: f.clone(), from: None, added: 0, removed: 0, diff: Some(vec!["as the agent wrote it: git shows no change here since tazuna opened".into()]) });
                out.len() - 1
            }
        };
        let c = &mut out[i];
        let d = c.diff.get_or_insert_with(Vec::new);
        d.push(format!("@@ {} @@", if t.name.eq_ignore_ascii_case("write") { "written" } else { "edit" }));
        for (old, new) in pairs {
            d.extend(old.lines().map(|l| format!("-{l}")));
            d.extend(new.lines().map(|l| format!("+{l}")));
            c.removed += old.lines().count() as u64;
            c.added += new.lines().count() as u64;
        }
    }
    out
}

/// The span of `a` that differs from `b`, in characters, a word it cuts through taken whole ("tries = 3" beside "tries =
/// 30"), one it ends beside left alone ("tries = 3)" beside "tries = 3, sleep = wait)": the 3 stood as changed until review
/// 55): None where the two share nothing at either end (the whole line is new), or `a` lost nothing.
fn changed_span(a: &str, b: &str) -> Option<(usize, usize)> {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let pre = x.iter().zip(&y).take_while(|(p, q)| p == q).count();
    let suf = x[pre..].iter().rev().zip(y[pre..].iter().rev()).take_while(|(p, q)| p == q).count();
    let word = |c: &char| c.is_alphanumeric() || *c == '_';
    let cut = |i: usize, j: usize| [(&x, i), (&y, j)].iter().any(|(l, i)| *i > 0 && *i < l.len() && word(&l[i - 1]) && word(&l[*i]));
    let start = (0..=pre).rev().find(|&i| i == 0 || !cut(pre, pre) || !word(&x[i - 1])).unwrap_or(0);
    let whole = cut(x.len() - suf, y.len() - suf);
    let end = (x.len() - suf..=x.len()).find(|&i| i == x.len() || !whole || !word(&x[i])).unwrap_or(x.len());
    (pre + suf > 0 && start < end).then_some((start, end))
}

/// An edit as diff rows the column's width (desktop/mockups/v10.html T3): the old and new line numbers in a gutter where
/// the file shows where it went (else the bar), a line of the file above and under it and the lines it kept as context,
/// its removed and added lines on bands of the err and ok colours mixed into the background, and the words a line changed
/// on a stronger band against the line that replaced it. No syntax colours: a grammar engine is not worth its size here.
fn diff_rows(old: &str, new: &str, at: Option<Located>, th: &Theme, width: usize, limit: usize, left_out: &dyn Fn(usize) -> String) -> Vec<Prefixed> {
    let tabs = |l: &str| l.replace('\t', "    ");
    let (o, n): (Vec<String>, Vec<String>) = (old.lines().map(tabs).collect(), new.lines().map(tabs).collect());
    let (or, nr): (Vec<&str>, Vec<&str>) = (o.iter().map(String::as_str).collect(), n.iter().map(String::as_str).collect());
    let d = line_diff(&or, &nr);
    let same = |x: &&crate::session::Paired| x.0.is_some() && x.1.is_some();
    let p = d.iter().take_while(same).count();
    let q = d[p..].iter().rev().take_while(same).count();
    let start = at.as_ref().map(|a| a.0);
    let num = |k: usize| start.map(|s| s + k);
    // (old line, new line, sign, text, the changed span)
    let mut rows: Vec<(Option<usize>, Option<usize>, char, String, Option<(usize, usize)>)> = Vec::new();
    // context past three lines folds to a `⋯` row, and the file's line above or under goes with it: it sat beside lines it
    // is not next to
    let skipped = (None, None, '⋯', String::new(), None);
    match &at {
        _ if p > 3 => rows.push(skipped.clone()),
        Some((line, Some(above), _)) => rows.push((Some(line - 1), Some(line - 1), ' ', tabs(above), None)),
        _ => {}
    }
    rows.extend((p.saturating_sub(3)..p).map(|k| (num(k), num(k), ' ', o[k].clone(), None)));
    let mut k = p;
    while k < d.len() - q {
        // the lines it kept between two changes: once, as context
        let kept = d[k..].iter().take_while(same).count();
        for (j, x) in d[k..k + kept].iter().enumerate() {
            let &(Some(a), Some(b)) = x else { continue };
            match j {
                3 if kept > 7 => rows.push(skipped.clone()),
                4.. if kept > 7 && j < kept - 3 => {}
                _ => rows.push((num(a), num(b), ' ', o[a].clone(), None)),
            }
        }
        k += kept;
        let (gone, came) = change_at(&d, k);
        rows.extend(gone.iter().enumerate().map(|(j, &a)| (num(a), None, '-', o[a].clone(), came.get(j).and_then(|&b| changed_span(&o[a], &n[b])))));
        rows.extend(came.iter().enumerate().map(|(j, &b)| (None, num(b), '+', n[b].clone(), gone.get(j).and_then(|&a| changed_span(&n[b], &o[a])))));
        k += gone.len() + came.len();
    }
    rows.extend((0..q.min(3)).map(|j| (num(o.len() - q + j), num(n.len() - q + j), ' ', o[o.len() - q + j].clone(), None)));
    match &at {
        _ if q > 3 => rows.push(skipped),
        Some((_, _, Some(under))) => rows.push((num(o.len()), num(n.len()), ' ', tabs(under), None)),
        _ => {}
    }
    let w = rows.iter().flat_map(|r| [r.0, r.1]).flatten().max().map_or(0, |m| m.to_string().len());
    let cell = |x: Option<usize>| x.map_or(String::new(), |x| x.to_string());
    let mut out: Vec<Prefixed> = Vec::new();
    for (i, (a, b, sign, text, mark)) in rows.iter().enumerate() {
        if i == limit {
            out.push((Line::from(vec![Span::raw("    "), Span::styled(left_out(rows.len() - limit), st(th.faint))]), vec![]));
            break;
        }
        let (fg, band) = match sign {
            '-' => (th.err, Some(lerp(th.bg, th.err, 0.16))),
            '+' => (th.ok, Some(lerp(th.bg, th.ok, 0.16))),
            _ => (th.dim, None),
        };
        let on = |s: Style| band.map_or(s, |c| s.bg(c));
        let gutter = if start.is_some() { format!("    {:>w$} {:>w$} ", cell(*a), cell(*b)) } else { format!("    {BAR}") };
        if *sign == '⋯' {
            out.push((Line::from(vec![Span::raw(" ".repeat(gutter.width())), Span::styled("⋯", st(th.faint))]), vec![]));
            continue;
        }
        let body: Vec<char> = format!("{sign} {text}").chars().collect();
        let mut spans = vec![Span::styled(gutter.clone(), on(st(th.faint)))];
        let (x, y) = mark.map_or((body.len(), body.len()), |(x, y)| (x + 2, y + 2));
        spans.push(Span::styled(body[..x].iter().collect::<String>(), on(st(fg))));
        spans.push(Span::styled(body[x..y].iter().collect::<String>(), st(fg).bg(lerp(th.bg, fg, 0.38))));
        spans.push(Span::styled(body[y..].iter().collect::<String>(), on(st(fg))));
        spans.retain(|s| !s.content.is_empty());
        let cont = [Span::styled(" ".repeat(gutter.width() + 2), on(Style::new()))];
        for mut l in wrap(Line::from(spans), width.max(10), &cont) {
            if let Some(c) = band {
                l.spans.push(Span::styled(" ".repeat(width.max(10).saturating_sub(l.width())), Style::new().bg(c)));
            }
            out.push((l, vec![]));
        }
    }
    out
}

/// The ctrl-b view: background tasks with status and age, and the latest output of the selected one.
fn draw_tasks(f: &mut Frame, p: &TasksPanel, th: &Theme, band: Rect) -> Vec<(Rect, usize)> {
    // no task: the sentence in a frame its size (a 28-row empty box held it, design review 11); else the list and, under
    // it, the selected task's output, in the band's height
    let area = if p.rows.is_empty() { overlay_area(band, 1, false) } else { band };
    let count = if p.rows.is_empty() { String::new() } else { format!("{}/{}", p.selected.min(p.rows.len() - 1) + 1, p.rows.len()) };
    let inner = overlay(f, th, area, "background tasks", &count, if p.rows.is_empty() { "esc closes" } else { "↑↓ move   enter opens an agent   x stops   esc closes" });
    let mut lines: Vec<Line<'static>> = Vec::new();
    if p.rows.is_empty() {
        lines.push(Line::from(Span::styled(" no background task in this conversation yet", st(th.faint))));
    }
    // a long list scrolls with the selection: the window kept the first rows, and the selected one went off its bottom
    // edge (a session with 30-odd tasks, 2026-11-10); the output below keeps a third of the height
    let list_room = (inner.height as usize).saturating_sub(2 + (inner.height as usize / 3)).max(3);
    let (first, last) = if p.rows.len() <= list_room {
        (0, p.rows.len())
    } else {
        let room = list_room.saturating_sub(2).max(1); // a line each for "↑ N earlier" and "↓ N more"
        let first = stable_first(7, p.selected, p.rows.len(), room);
        (first, (first + room).min(p.rows.len()))
    };
    if first > 0 {
        lines.push(Line::from(Span::styled(format!("  ↑ {first} earlier"), st(th.faint))));
    }
    let mut rows = vec![];
    for (i, r) in p.rows.iter().enumerate().take(last).skip(first) {
        rows.push((Rect::new(inner.x, inner.y + lines.len() as u16, inner.width, 1), i));
        let mark = if i == p.selected { "›" } else { " " };
        let age = if r.secs >= 60 { format!("{}m{:02}s", r.secs / 60, r.secs % 60) } else { format!("{}s", r.secs) };
        let colour = if r.status == "running" { th.accent } else if r.status == "completed" { th.faint } else { th.warn };
        let row = format!("{mark} {:<10} {:>7}  {:<11} {}", plain(&r.status), age, plain(&r.kind), plain(&r.description).replace('\n', " "));
        // the selected row in reverse video, as in the other lists: bold alone on a completed (faint) row was hard to find
        let style = if i == p.selected { picked(th) } else { st(colour) };
        lines.push(Line::from(Span::styled(format!("{:<w$}", row.chars().take(inner.width as usize).collect::<String>(), w = inner.width as usize), style)));
    }
    if p.rows.len() > last {
        lines.push(Line::from(Span::styled(format!("  ↓ {} more", p.rows.len() - last), st(th.faint))));
    }
    if let Some(r) = p.rows.get(p.selected) {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(format!("── output of: {} ──", plain(&r.description).replace('\n', " ")).chars().take(inner.width as usize).collect::<String>(), st(th.faint))));
        let text = plain(&r.output);
        let room = (inner.height as usize).saturating_sub(lines.len());
        let out: Vec<&str> = text.lines().collect();
        let shown = if r.kind == "local_agent" { vec!["(a subagent: enter or a click opens its conversation)"] } else if out.is_empty() { vec!["(no output yet)"] } else { out[out.len().saturating_sub(room)..].to_vec() };
        for l in shown {
            lines.push(Line::from(Span::styled(l.chars().take(inner.width as usize).collect::<String>(), st(th.text))));
        }
    }
    f.render_widget(Paragraph::new(lines), inner);
    rows.retain(|(r, _)| r.y < inner.bottom());
    rows
}

/// The files this conversation changed beside the selected one's diff (line numbers, syntax tinting, word-level marks,
/// wrapping, and scroll counter). Filters generated caches/build output by default (`g` toggles), keeps split mode
/// stable even on binary files, omits `+0`/`−0`, and fits height to content instead of leaving 20 blank rows (review 24, C2).
/// `far`: the files are on another computer, so what is there of them here says nothing.
fn draw_diff(f: &mut Frame, files: &[Changed], p: &DiffPanel, th: &Theme, mouse: Option<(u16, u16)>, band: Rect, far: bool) -> (Vec<(Rect, usize)>, usize) {
    let real_idx: Vec<usize> = files.iter().enumerate().filter(|(_, c)| !is_generated(&c.path)).map(|(i, _)| i).collect();
    let gen_n = files.len() - real_idx.len();
    let vis_idx: Vec<usize> = if p.show_gen || real_idx.is_empty() { (0..files.len()).collect() } else { real_idx };
    let (add, del) = vis_idx.iter().map(|&i| &files[i]).fold((0, 0), |(a, d), c| (a + c.added, d + c.removed));
    let most = vis_idx.iter().map(|&i| files[i].added + files[i].removed).max().unwrap_or(1).max(1);
    let sel_vis = vis_idx.iter().position(|&i| i == p.selected).unwrap_or(0);
    let sel_file = vis_idx.get(sel_vis).and_then(|&i| files.get(i));
    let split = band.width >= 76;

    // pre-render right diff rows so overlay height fits content (never 21 blank rows on a 3-line edit)
    let left_w = if split { (band.width.saturating_sub(2) as usize * 2 / 5).clamp(24, 40) as u16 } else { band.width.saturating_sub(2) };
    let rw = if split { band.width.saturating_sub(left_w + 4) as usize } else { 0 };
    let diff_lines = if split { render_diff_preview(&p.diff, sel_file.map(|c| c.path.as_str()).unwrap_or(""), th, rw.max(10), p.wrap) } else { vec![] };
    let list_rows = vis_idx.len().max(1) + usize::from(gen_n > 0 && !p.show_gen && !vis_idx.is_empty());
    let want_rows = if split { list_rows.max(diff_lines.len()).clamp(4, band.height.saturating_sub(2) as usize) } else { list_rows };
    let area = overlay_area(band, want_rows, false);

    let mut counts_title = String::new();
    if add > 0 { counts_title.push_str(&format!("+{add}")); }
    if del > 0 { if !counts_title.is_empty() { counts_title.push(' '); } counts_title.push_str(&format!("−{del}")); }
    let title = if counts_title.is_empty() { format!("{} changed", files_n(vis_idx.len())) } else { format!("{} changed   {counts_title}", files_n(vis_idx.len())) };
    let inner_h = area.height.saturating_sub(2) as usize;
    let max_scroll = diff_lines.len().saturating_sub(inner_h);
    let scroll_at = p.scroll.min(max_scroll);
    let count = if vis_idx.is_empty() {
        String::new()
    } else if split && !diff_lines.is_empty() {
        let end = (scroll_at + inner_h).min(diff_lines.len());
        format!("{}/{}   {}-{}/{}", sel_vis + 1, vis_idx.len(), scroll_at + 1, end, diff_lines.len())
    } else {
        format!("{}/{}", sel_vis + 1, vis_idx.len())
    };
    let keys = match (split, gen_n > 0) {
        // (nothing to open here)
        (true, true) if far => "↑↓ files   j/k scroll   w wrap   g generated   esc closes",
        (true, false) if far => "↑↓ files   j/k scroll   w wrap   esc closes",
        (false, _) if far => "↑↓ move   76 columns show the diff   esc closes",
        (true, true) => "↑↓ files   j/k scroll   w wrap   g generated   o editor   esc closes",
        (true, false) => "↑↓ files   j/k scroll   w wrap   o editor   esc closes",
        (false, true) => "↑↓ move   g generated   enter opens in editor   esc closes",
        (false, false) => "↑↓ move   enter opens it in your editor   esc closes",
    };
    let inner = overlay(f, th, area, &title, &count, keys);
    let left_area = Rect { width: left_w.min(inner.width), ..inner };
    let show_gen_hint = gen_n > 0 && !p.show_gen && !vis_idx.is_empty();
    let list_room = (left_area.height as usize).saturating_sub(usize::from(show_gen_hint)).max(1);
    let first = stable_first(4, sel_vis, vis_idx.len(), list_room);
    let bars = !split && left_area.width >= 60;
    let fmt_counts = |c: &Changed| -> (String, String) {
        (if c.added > 0 { format!("+{}", c.added) } else { String::new() },
         if c.removed > 0 { format!("−{}", c.removed) } else { String::new() })
    };
    let max_counts = if split { vis_idx.iter().map(|&i| { let (a, d) = fmt_counts(&files[i]); a.width() + d.width() + usize::from(!a.is_empty()) + usize::from(!d.is_empty()) }).max().unwrap_or(0) } else { 0 };
    let room = (left_area.width as usize).saturating_sub(if bars { 32 } else if split { max_counts + 3 } else { 20 }).max(6);
    let mut hits = vec![];
    let mut lines: Vec<Line> = vis_idx.iter().enumerate().skip(first).take(list_room).map(|(vi, &fi)| {
        let c = &files[fi];
        let y = left_area.y + (vi - first) as u16;
        let r = Rect::new(left_area.x, y, left_area.width, 1);
        hits.push((r, fi));
        let hover = mouse.is_some_and(|(x, my)| r.contains(ratatui::layout::Position::new(x, my)));
        // alone, a renamed file has both its names; beside the diff that says the old one
        let path = plain(&c.from.as_ref().filter(|_| !split).map_or(c.path.clone(), |was| format!("{was} → {}", c.path)));
        let gone = !far && c.diff.is_some() && !changed_at(&c.path).exists();
        let name = if path.width() > room { format!("…{}", path.chars().rev().take(room.saturating_sub(1)).collect::<Vec<_>>().into_iter().rev().collect::<String>()) } else { path };
        let (a, d) = fmt_counts(c);
        let (ba, bd) = ((c.added as f64 / most as f64 * 12.0).ceil() as usize, (c.removed as f64 / most as f64 * 12.0).ceil() as usize);
        let on = vi == sel_vis;
        let base = if hover && !on { Style::new().bg(th.surface) } else { Style::new() };
        let mut l = vec![
            Span::styled(if on { "› " } else { "  " }, if on { picked(th) } else { st(th.accent) }),
            Span::styled(format!("{name:<room$}"), if on { picked(th) } else if hover { st(th.accent).add_modifier(Modifier::UNDERLINED) } else { st(th.text) }),
        ];
        if !a.is_empty() { l.push(Span::styled(if split { format!(" {a}") } else { format!(" {a:>6}") }, st(th.ok))); }
        if !d.is_empty() { l.push(Span::styled(if split { format!(" {d}") } else { format!(" {d:>6}") }, st(th.err))); }
        if bars {
            l.push(Span::raw(" "));
            l.push(Span::styled("▮".repeat(ba.min(12)), st(th.ok)));
            l.push(Span::styled("▮".repeat(bd.min(12 - ba.min(12))), st(th.err)));
        }
        if gone {
            l.push(Span::styled(" gone", st(th.faint)));
        }
        Line::from(l).style(base)
    }).collect();
    if show_gen_hint {
        lines.push(Line::from(Span::styled(format!("  +{gen_n} generated (g to show)"), st(th.faint))));
    }
    f.render_widget(Paragraph::new(lines), left_area);
    if split {
        let sep_x = left_area.right();
        let sep: Vec<Line<'static>> = (0..inner.height).map(|_| Line::from(Span::styled("│", st(th.border)))).collect();
        f.render_widget(Paragraph::new(sep), Rect::new(sep_x, inner.y, 1, inner.height));
        let right = Rect::new(sep_x + 2, inner.y, inner.width.saturating_sub(left_w + 2), inner.height);
        if diff_lines.is_empty() {
            f.render_widget(Paragraph::new(Line::from(Span::styled("nothing to show", st(th.faint)))), right);
        } else {
            let slice: Vec<Line<'static>> = diff_lines.into_iter().skip(scroll_at).take(right.height as usize).collect();
            f.render_widget(Paragraph::new(slice), right);
        }
    }
    (hits, max_scroll)
}

/// Renders unified diff lines for `/diff`'s right pane with line numbers, syntax tinting, word-level change marks,
/// and optional line wrapping (matching `diff_rows` and Desktop `CodeRow`).
fn render_diff_preview(diff: &[String], path: &str, th: &Theme, rw: usize, do_wrap: bool) -> Vec<Line<'static>> {
    if diff.is_empty() {
        return vec![];
    }
    // what there is to say of the file beside its lines ("new file", "renamed from a.rs"), over its pieces
    let (notes, body) = diff.split_at(diff.iter().position(|l| l.starts_with("@@")).unwrap_or(diff.len()));
    let lang = path.rsplit('.').next().and_then(code_lang_of);
    // first pass: attach (old_line, new_line, kind, text)
    let mut parsed: Vec<(Option<usize>, Option<usize>, char, String)> = Vec::with_capacity(body.len());
    let (mut old_n, mut new_n) = (0usize, 0usize);
    for raw in body {
        if let Some(h) = raw.strip_prefix("@@ ") {
            old_n = h.split_whitespace().find_map(|p| p.strip_prefix('-')).and_then(|p| p.split(',').next()?.parse().ok()).unwrap_or(0);
            new_n = h.split_whitespace().find_map(|p| p.strip_prefix('+')).and_then(|p| p.split(',').next()?.parse().ok()).unwrap_or(0);
            parsed.push((None, None, '@', plain(raw)));
        } else if let Some(rest) = raw.strip_prefix('+') && !raw.starts_with("+++") {
            let n = (new_n > 0).then_some(new_n);
            if new_n > 0 { new_n += 1; }
            parsed.push((None, n, '+', plain(rest).replace('\t', "    ")));
        } else if let Some(rest) = raw.strip_prefix('-') && !raw.starts_with("---") {
            let o = (old_n > 0).then_some(old_n);
            if old_n > 0 { old_n += 1; }
            parsed.push((o, None, '-', plain(rest).replace('\t', "    ")));
        } else {
            let rest = raw.strip_prefix(' ').unwrap_or(raw);
            let o = (old_n > 0).then_some(old_n);
            let n = (new_n > 0).then_some(new_n);
            if old_n > 0 { old_n += 1; }
            if new_n > 0 { new_n += 1; }
            parsed.push((o, n, ' ', plain(rest).replace('\t', "    ")));
        }
    }
    // pair adjacent -/+ runs for word-level diff marks
    let mut marks: Vec<Option<(usize, usize)>> = vec![None; parsed.len()];
    let mut idx = 0;
    while idx < parsed.len() {
        if parsed[idx].2 == '-' {
            let d0 = idx;
            while idx < parsed.len() && parsed[idx].2 == '-' { idx += 1; }
            let a0 = idx;
            while idx < parsed.len() && parsed[idx].2 == '+' { idx += 1; }
            let pairs = (a0 - d0).min(idx - a0);
            for k in 0..pairs {
                if let Some(m) = changed_span(&parsed[d0 + k].3, &parsed[a0 + k].3) { marks[d0 + k] = Some(m); }
                if let Some(m) = changed_span(&parsed[a0 + k].3, &parsed[d0 + k].3) { marks[a0 + k] = Some(m); }
            }
        } else {
            idx += 1;
        }
    }
    let has_nums = parsed.iter().any(|r| r.0.is_some() || r.1.is_some());
    let nw = parsed.iter().flat_map(|r| [r.0, r.1]).flatten().max().map_or(0, |m| m.to_string().len());
    let cell = |x: Option<usize>| x.map_or(String::new(), |x| x.to_string());
    let mut out: Vec<Line<'static>> = notes.iter().flat_map(|n| wrap_words(&plain(n), rw.max(8))).map(|n| Line::from(Span::styled(n, st(th.dim)))).collect();
    for (i, (a, b, kind, text)) in parsed.into_iter().enumerate() {
        if kind == '@' {
            out.push(Line::from(Span::styled(ellipsis(&text, rw), st(th.accent))));
            continue;
        }
        let (fg, band) = match kind {
            '+' => (th.ok, Some(lerp(th.bg, th.ok, 0.16))),
            '-' => (th.err, Some(lerp(th.bg, th.err, 0.16))),
            _ => (th.dim, None),
        };
        let on = |s: Style| band.map_or(s, |c| s.bg(c));
        let gut = if has_nums { format!("{:>nw$} {:>nw$} ", cell(a), cell(b)) } else { String::new() };
        let sign = match kind { '-' => "− ", '+' => "+ ", _ => "  " };
        let mut spans = vec![Span::styled(gut.clone(), on(st(th.faint))), Span::styled(sign, on(st(fg)))];
        if let Some((x, y)) = marks[i] {
            let chars: Vec<char> = text.chars().collect();
            let (x, y) = (x.min(chars.len()), y.min(chars.len()));
            let pre: String = chars[..x].iter().collect();
            let mid: String = chars[x..y].iter().collect();
            let post: String = chars[y..].iter().collect();
            if !pre.is_empty() { spans.extend(tint_code(&pre, lang, th, on(st(th.ink2)))); }
            if !mid.is_empty() { spans.push(Span::styled(mid, st(th.text).bg(lerp(th.bg, fg, 0.38)))); }
            if !post.is_empty() { spans.extend(tint_code(&post, lang, th, on(st(th.ink2)))); }
        } else if band.is_some() || lang.is_some() {
            spans.extend(tint_code(&text, lang, th, on(st(if band.is_some() { th.ink2 } else { th.dim }))));
        } else {
            spans.push(Span::styled(text, st(th.dim)));
        }
        let cont = [Span::styled(" ".repeat(gut.width() + 2), on(Style::new()))];
        let rows = if do_wrap {
            wrap(Line::from(spans), rw.max(8), &cont)
        } else {
            let mut l = Line::from(spans);
            let mut cut_spans = Vec::new();
            let mut rem = rw;
            for sp in l.spans.drain(..) {
                let sw = sp.content.width();
                if sw <= rem { rem -= sw; cut_spans.push(sp); }
                else if rem > 0 { cut_spans.push(Span::styled(ellipsis(&sp.content, rem), sp.style)); break; }
                else { break; }
            }
            vec![Line::from(cut_spans)]
        };
        for mut l in rows {
            if let Some(c) = band {
                l.spans.push(Span::styled(" ".repeat(rw.saturating_sub(l.width())), Style::new().bg(c)));
            }
            out.push(l);
        }
    }
    out
}

/// The new-file line where a diff's first change is (its first added line; a deletion: where it was), for opening the
/// file there. 1 when the diff has no hunk (a new file).
pub fn first_change(diff: &[String]) -> u32 {
    let mut line = 0;
    for l in diff {
        if let Some(h) = l.strip_prefix("@@ ") {
            // "@@ -a,b +c,d @@": the new file's hunk starts at c
            line = h.split_whitespace().find_map(|p| p.strip_prefix('+')).and_then(|p| p.split(',').next()?.parse().ok()).unwrap_or(1);
        } else if line > 0 {
            if l.starts_with('+') || l.starts_with('-') {
                return line.max(1);
            }
            line += 1;
        }
    }
    1
}

/// "1 file", "3 files".
pub fn files_n(n: usize) -> String {
    if n == 1 { "1 file".into() } else { format!("{n} files") }
}

/// The computers over the list, the one whose rows these are filled: a question waiting there, work going on, out of reach.
fn computers_line(p: &SessionsPanel, th: &Theme) -> (Line<'static>, Vec<(usize, usize)>) {
    let mut out = vec![Span::raw(" ")];
    let mut at = vec![];
    for (i, c) in p.computers.iter().enumerate() {
        let from: usize = out.iter().map(Span::width).sum();
        at.push((from, c.name.width() + 2));
        let on = i == p.computer;
        let base = if on { Style::new().fg(th.text).bg(th.field).add_modifier(Modifier::BOLD) } else { st(if c.off { th.faint } else { th.dim }) };
        out.push(Span::styled(format!(" {} ", c.name), base));
        let mark = if c.off { Some(("○", th.faint)) } else if c.asks { Some(("●", th.warn)) } else if c.works { Some(("●", th.accent)) } else { None };
        if let Some((glyph, color)) = mark {
            out.push(Span::styled(format!("{glyph} "), base.fg(color)));
        }
        out.push(Span::raw(" "));
    }
    (Line::from(out), at)
}

fn draw_sessions(f: &mut Frame, p: &SessionsPanel, th: &Theme, band: Rect) -> Opened {
    // the pinned ones, then by project once any is in one: a heading where each group starts (the rows come in that order,
    // main.rs by_project)
    let filed = p.groups.iter().any(|g| !g.is_empty());
    let far = p.computer > 0;
    let group = |i: usize| (filed || p.pins > 0).then(|| (i < p.pins, if i < p.pins { "" } else { p.groups.get(i).map_or("", String::as_str) }));
    let lines_all = with_heads(p.rows.len(), &group);
    let keys = match (&p.rename, &p.filter, p.rows.is_empty(), p.gone > 0) {
        _ if p.filing.is_some() => "enter files it in that project (none: out of its project)   esc keeps it".to_string(),
        (Some(_), ..) => "enter saves the name   esc keeps the old one".into(),
        (None, Some(_), true, _) => "esc clears search".into(),
        (None, Some(_), ..) => "type to filter   ↑↓ move   enter opens   esc clears search".into(),
        (None, None, true, true) => "u puts it back   esc closes".into(),
        (None, None, true, false) if far => format!("{}esc closes", match () { _ if p.asked => "c takes it back   ", _ if !p.open => if p.able { "enter asks   " } else { "" }, _ if p.writes => "n new   ", _ => "" }),
        (None, None, true, false) => "esc closes".into(),
        (None, None, false, gone) if far => format!("↑↓ move   enter opens   {}/ find   {}esc closes", if gone { "u puts it back   " } else { "" }, if p.writes { "n new   r renames   d removes   " } else { "" }),
        (None, None, false, gone) => format!("↑↓ move   enter opens   {}/ find   p {}   r renames   m moves   d removes   esc closes",
            if gone { "u puts it back   " } else { "" }, if p.selected < p.pins { "unpins" } else { "pins" }),
    };
    // the keys that found no room in the frame are said here (d, which removes one, was said at no width until 0.11)
    let narrow = keys.width() > (band.width as usize).saturating_sub(4) || band.width < 80;
    let about = match () {
        // (nothing to use them on; one taken out can still come back)
        _ if far && narrow && p.writes && !p.rows.is_empty() && p.filter.is_none() => wrap_words(&format!("{} n starts a new one, r renames, d removes.", p.about), (band.width as usize).saturating_sub(3).max(10)),
        _ if !p.about.is_empty() => wrap_words(&p.about, (band.width as usize).saturating_sub(3).max(10)),
        _ if band.height < 10 || (p.rows.is_empty() && p.filter.is_none()) => vec![],
        _ if narrow && band.height < 16 => wrap_words("c fresh with a summary, / find, p pin, i copy ID, r rename, m move, d remove", (band.width as usize).saturating_sub(3).max(10)),
        _ => wrap_words(if narrow { "c starts fresh with a summary, / finds, p pins, i copies its ID, r renames, m moves, d removes." }
            else if filed { "By project, newest first. Enter resumes on the last model. c starts fresh with a summary. i copies its ID." }
            else { "Enter resumes on the last model. c starts fresh with a summary. i copies its ID, to name it in a message." }, (band.width as usize).saturating_sub(3).max(10)),
    };
    let search_h = usize::from(p.filter.is_some()) + if p.computers.is_empty() { 0 } else { 2 } + if p.number.is_some() { 2 } else { 0 };
    let gap = usize::from(band.height >= 14);
    let area = overlay_area(band, lines_all.len().max(1) + about.len() + gap + search_h, false);
    let count = if p.rows.is_empty() { String::new() } else if p.total > p.rows.len() { format!("{}/{} ({})", p.selected.min(p.rows.len() - 1) + 1, p.rows.len(), p.total) } else { format!("{}/{}", p.selected.min(p.rows.len() - 1) + 1, p.rows.len()) };
    let inner = overlay(f, th, area, "resume a conversation", &count, &keys);
    let room = (inner.height as usize).saturating_sub(about.len() + gap + search_h).max(1);
    let iw = (inner.width as usize).saturating_sub(2);
    let mut lines: Vec<Line<'static>> = vec![];
    let mut hits = vec![];
    if !p.computers.is_empty() {
        let (mut line, at) = computers_line(p, th);
        // (the key beside what it switches, where it is no letter of something being typed)
        let (used, tab) = (line.width(), if p.rename.is_some() || p.filing.is_some() || p.filter.is_some() { "" } else { "tab switches" });
        if used + tab.width() + 2 <= inner.width as usize {
            line.push_span(Span::styled(format!("{tab:>w$}", w = inner.width as usize - used - 1), st(th.faint)));
        }
        hits.extend(at.into_iter().enumerate().filter(|(_, (x, _))| *x < inner.width as usize).map(|(i, (x, w))| (Rect::new(inner.x + x as u16, inner.y, (w as u16).min(inner.width - x as u16), 1), Hit::Group(i))));
        lines.extend([line, Line::from("")]);
    }
    lines.extend(about.into_iter().map(|l| Line::from(Span::styled(format!(" {l}"), st(if p.about.is_empty() { th.faint } else { th.dim })))));
    if let Some(n) = &p.number {
        lines.extend([Line::from(""), Line::from(Span::styled(format!(" {}", plain(n)), st(th.accent).add_modifier(Modifier::BOLD)))]);
    }
    if let Some(q) = &p.filter {
        lines.push(Line::from(vec![Span::styled(" › ", st(th.accent)), Span::styled(typed_end(q, iw.saturating_sub(3)), st(th.text)), Span::styled("▍", st(th.accent)),
            Span::styled(if q.is_empty() { "   type to filter" } else { "" }, st(th.faint))]));
    }
    if gap > 0 {
        lines.push(Line::from(""));
    }
    if p.rows.is_empty() && (!far || p.filter.is_some()) {
        lines.push(Line::from(Span::styled(if p.filter.is_some() { " no conversation matches" } else { " Nothing here yet: your conversations in this folder will be listed here." }, st(th.faint))));
    }
    for (i, head) in heads_in_view(2, &lines_all, &group, p.selected, room) {
        if head {
            let (text, color) = match p.groups.get(i).map_or("", String::as_str) {
                _ if i < p.pins => ("pinned".to_string(), th.accent),
                g @ "newest first" => (g.to_string(), th.faint),
                g @ "needs you" => (g.to_string(), th.warn),
                "" => (if filed { "not in a project" } else { "newest first" }.to_string(), th.faint),
                g => (ellipsis(g, iw), th.accent),
            };
            lines.push(Line::from(Span::styled(format!(" {text}"), st(color))));
            continue;
        }
        let row = &p.rows[i];
        hits.push((Rect::new(inner.x, inner.y + lines.len() as u16, inner.width, 1), Hit::Row(i)));
        let on = i == p.selected;
        let mark = if on { "›" } else { " " };
        let style = if on { picked(th) } else { st(th.text) };
        if let Some((what, name)) = p.filing.as_ref().map(|n| ("project", n)).or(p.rename.as_ref().map(|n| ("new name", n))).filter(|_| on) {
            let text = format!("{mark} {what}: {}▍", typed_end(name, iw.saturating_sub(what.len() + 5)));
            let pad = " ".repeat(iw.saturating_sub(text.width()));
            lines.push(Line::from(vec![Span::raw(" "), Span::styled(format!("{text}{pad}"), style)]));
            continue;
        }
        // Rows with tab-separated columns ("age\tmsgs\ttitle\tmodel") lay out into right-aligned tabular age/msgs and a
        // pinned right-aligned model column so long prompts never clip the model off the screen (review 25, C5).
        let parts: Vec<&str> = row.split('\t').collect();
        if parts.len() == 4 && iw >= 32 {
            let (age_s, cnt_s, title_s, model_s) = (parts[0], parts[1], plain(parts[2]).replace('\n', " ⏎ "), plain(parts[3]));
            let head = if iw < 56 { format!("{mark} {age_s:>4}  ") } else { format!("{mark} {age_s:>4}  {cnt_s:<6}  ") };
            let model_w = model_s.width().min(18).min(iw.saturating_sub(head.width() + 16));
            let tail_reserve = if model_w > 0 { model_w + 2 } else { 0 };
            let title_room = iw.saturating_sub(head.width() + tail_reserve).max(8);
            let title_fit = ellipsis(&title_s, title_room);
            let model_fit = if model_w > 0 { ellipsis(&model_s, model_w) } else { String::new() };
            let gap = " ".repeat(iw.saturating_sub(head.width() + title_fit.width() + model_fit.width()));
            if on {
                lines.push(Line::from(vec![Span::raw(" "), Span::styled(format!("{head}{title_fit}{gap}{model_fit}"), style)]));
            } else {
                lines.push(Line::from(vec![
                    Span::raw(" "),
                    Span::styled(head, st(th.faint)),
                    Span::styled(title_fit, st(if p.shut.get(i) == Some(&true) { th.faint } else { th.text })),
                    Span::raw(gap),
                    Span::styled(model_fit, st(th.dim)),
                ]));
            }
        } else {
            let text = ellipsis(&format!("{mark} {}", plain(row).replace('\n', " ⏎ ")), iw);
            let pad = if on { " ".repeat(iw.saturating_sub(text.width())) } else { String::new() };
            lines.push(Line::from(vec![Span::raw(" "), Span::styled(format!("{text}{pad}"), style)]));
        }
    }
    f.render_widget(Paragraph::new(lines), inner);
    Opened { frame: area, hits }
}

fn draw_login(f: &mut Frame, p: &LoginPanel, th: &Theme, band: Rect) -> Opened {
    let iw = band.width.saturating_sub(4) as usize;
    let high = band.height.saturating_sub(2) as usize;
    let wrapped = |text: &str, c: Color| -> Vec<Line<'static>> {
        wrap_words(&commas(text), iw).into_iter().map(|l| Line::from(Span::styled(l, st(c)))).collect()
    };
    let blank = || (9, vec![Line::from("")]);
    // what saving allows is said on every page, however short: whole where all of the page fits, else in a line or two
    let page = |parts: Vec<(u8, Vec<Line<'static>>)>, whole: &str, short: &str, after: Vec<Line<'static>>| {
        let (whole, short) = (wrapped(whole, th.dim), wrapped(short, th.dim));
        let fits = parts.iter().map(|p| p.1.len()).sum::<usize>() + whole.len() + after.len() <= high;
        fit_parts(parts.into_iter().chain([(0, if fits { whole } else { short }), (4, after)]).collect(), high, iw)
    };
    // each row's line, for a click
    let mut rows: Vec<(usize, Hit)> = vec![];
    let (title, keys, lines) = match &p.form {
        // a sign-in's page: its warning first where it has one, how it goes, where the tokens stay
        Some(fm) if !fm.sign_in.is_empty() => {
            let mut parts = vec![blank()];
            if !fm.note.is_empty() {
                parts.extend([(if fm.confirm { 0 } else { 5 }, wrapped(&fm.note, if fm.confirm { th.warn } else { th.faint })), blank()]);
            }
            parts.push((if fm.confirm { 3 } else { 1 }, wrapped(&fm.sign_in, th.text)));
            if fm.has == "signed in" {
                parts.push((2, wrapped(&format!("Signed in now: enter signs in again{}, s signs out.", if fm.other { ", a signs in with another account" } else { "" }), th.ok)));
            } else if fm.has.starts_with("signed in") {
                parts.push((2, wrapped("Signed in, but ChatGPT plan use was not allowed: enter signs in again and asks for it.", th.warn)));
            }
            parts.push(blank());
            let lines = page(parts, &format!("{} will see the code of the sessions you run on it, so signing in also puts {} on your trusted providers. \
                The tokens stay in ~/.config/tazuna/logins/, readable by you only, never in the environment the agent's commands see.", fm.name, fm.host),
                &format!("{} will see the code you run on it (signing in trusts {}). The tokens stay on this machine, for you only.", fm.name, fm.host), vec![]);
            let keys = match (fm.confirm, fm.has.starts_with("signed in"), fm.other) {
                (true, ..) if iw < 42 => "enter: yes, sign in   esc back",
                (true, ..) => "enter: I understand, sign in   esc back",
                (false, true, true) => "enter signs in again   a another account   s signs out   esc back",
                (false, true, false) => "enter signs in again   s signs out   esc back",
                (false, false, _) => "enter signs in   esc back",
            };
            (format!("sign in to {}", fm.name), keys, lines)
        }
        Some(fm) => {
            let link = Line::from(Span::styled(ellipsis(&fm.page, iw), st(th.accent).add_modifier(Modifier::UNDERLINED)));
            let mut parts = vec![blank(), (1, vec![link]), (6, wrapped(if fm.opened { "opened in your browser" } else { "open it in your browser" }, th.faint)), blank(),
                (7, wrapped(&format!("Create or copy your API key in {}.", fm.place), th.warn)), blank(),
                (3, vec![Line::from(Span::styled(ellipsis(&format!("Paste your {} API key", fm.name), iw), st(th.text).add_modifier(Modifier::BOLD)))])];
            if !fm.example.is_empty() {
                parts.push((8, vec![Line::from(Span::styled(format!("e.g. {}", fm.example), st(th.faint)))]));
            }
            if !fm.note.is_empty() {
                parts.push((2, wrapped(&fm.note, th.warn)));
            }
            // Antseed: the gateway the key is for, and how to use one elsewhere
            if let Some(gw) = &fm.gateway {
                parts.push((4, wrapped(&format!("Gateway: {gw}. A gateway on another machine: type its address (https://…) and enter first, \
                    then its key; http://localhost:8379 goes back to this machine's."), th.faint)));
            }
            let typed = match &fm.address {
                Some(a) => typed_end(a, iw.saturating_sub(3)),
                None => "•".repeat(fm.typed.min(iw.saturating_sub(3))),
            };
            parts.push((0, vec![Line::from(vec![Span::styled("› ", st(th.accent)), Span::styled(typed, st(th.text)), Span::styled("▍", st(th.accent))])]));
            // what came of the last enter stands under the field: it went into the transcript behind the page until 0.11
            if fm.asking {
                parts.push((0, wrapped(&format!("asking {} whether it takes this key…", fm.name), th.dim)));
            } else if let Some((said, ok)) = &fm.said {
                parts.push((0, wrapped(said, if *ok { th.ok } else { th.err })));
            // Mistral's unsure key: said where enter's meaning is, so it fits the page at 80x24
            } else if fm.has.starts_with("same key as") {
                parts.push((2, wrapped("The same key is saved for Mistral and Mistral Vibe: tazuna cannot tell whether it bills per token or the \
                    Vibe plan, so neither uses it. Enter with nothing typed keeps it as this provider's key and removes it from the other.", th.warn)));
            } else if fm.has.starts_with("kept from before") {
                parts.push((2, wrapped("This key was saved for both Mistral and Mistral Vibe before; a new key replaced it under Mistral. Enter \
                    with nothing typed keeps it as your Vibe key; ctrl-x removes it.", th.warn)));
            } else if !fm.has.is_empty() {
                parts.push((5, wrapped(&format!("Enter with nothing typed keeps the key it has{}.", if fm.removable { "; ctrl-x removes it" } else { "" }), th.faint)));
            }
            parts.push(blank());
            let after = if fm.has == "key in this terminal only" {
                wrapped(&format!("{} is set in this terminal only: tazuna started in another terminal or folder does not see it. \
                    Enter with nothing typed saves it for every folder.", fm.var), th.warn)
            } else if fm.has.starts_with("key in the environment") {
                wrapped(&format!("{} is set in your environment, and it wins over a key saved here.", fm.var), th.dim)
            } else {
                vec![]
            };
            let lines = page(parts, &format!("{} will see the code of the sessions you run on it, so saving also puts {} on your trusted providers. \
                The key stays in ~/.config/tazuna/keys.json, readable by you only, and out of the agent's commands.", fm.name, fm.host),
                &format!("{} will see the code you run on it (saving trusts {}). The key stays on this machine, for you only.", fm.name, fm.host), after);
            rows.extend(lines.iter().position(|l| l.spans.first().is_some_and(|s| s.style.add_modifier.contains(Modifier::UNDERLINED))).map(|y| (y, Hit::Page)));
            (format!("log in to {}", fm.name), if fm.asking { "esc cancels" } else { "enter saves the key   esc cancels" }, lines)
        }
        None => {
            // (a short window's rows go to the providers)
            let short = high < 14;
            let mut lines = if short { vec![] } else { wrapped("Choose a provider to sign in or add an API key. Pick its model in /model.", th.faint) };
            if !short {
                lines.push(Line::from(""));
            }
            // the search, as /model's: what was typed, or how to start one
            lines.push(if p.filter.is_empty() {
                Line::from(Span::styled("  type to search", st(th.faint)))
            } else {
                let found = match p.rows.len() { 0 => "   no provider matches".to_string(), 1 => "   1 provider".to_string(), n => format!("   {n} providers") };
                let found = if found.len() + 15 > iw { String::new() } else { found };
                Line::from(vec![Span::styled("› ", st(th.accent)), Span::styled(typed_end(&p.filter, iw.saturating_sub(found.len() + 3)), st(th.text)), Span::styled("▍", st(th.accent)), Span::styled(found, st(th.faint))])
            });
            if !short {
                lines.push(Line::from(""));
            }
            if p.rows.is_empty() {
                lines.extend(wrapped("Try a shorter name or press Esc to show all providers.", th.dim));
            }
            // under the rows: what is asked before a key goes, what came of it, else the selected one's terms
            let tail = match (&p.ask, &p.said, p.rows.get(p.selected).filter(|r| !r.2.is_empty())) {
                (Some(q), ..) => wrapped(q, th.warn),
                (None, Some((said, ok)), _) => wrapped(said, if *ok { th.ok } else { th.err }),
                (None, None, Some(r)) => wrapped(&r.2, th.warn),
                _ => vec![],
            };
            let tail = cut_lines(tail, if p.ask.is_some() { high.saturating_sub(4) } else { (high / 3).max(2) }, iw);
            // the ones with a key or a sign-in first, under a heading of their own (some 90 providers: which were yours showed
            // nowhere without reading them all)
            let group = |i: usize| (p.yours > 0).then_some(i < p.yours);
            let all = with_heads(p.rows.len(), &group);
            let avail = high.saturating_sub(lines.len() + tail.len() + usize::from(!tail.is_empty())).max(2);
            let room = if all.len() > avail { avail.saturating_sub(1).max(2) } else { avail };
            let shown = heads_in_view(3, &all, &group, p.selected, room);
            // the state keeps its words beside a long name ("not l…" at 40 columns); two names cut alike keep their ends
            let nw = p.rows.iter().map(|r| r.0.width()).max().unwrap_or(0).min(iw.saturating_sub(18)).max(8);
            let name_of = |i: usize| {
                let cut = ellipsis(&p.rows[i].0, nw);
                let stem = cut.trim_end_matches('…');
                if cut != p.rows[i].0 && p.rows.iter().enumerate().any(|(j, r)| j != i && r.0.starts_with(stem)) { mid_cut(&p.rows[i].0, nw, 0) } else { cut }
            };
            for &(i, head) in &shown {
                if head {
                    lines.push(Line::from(Span::styled(if i < p.yours { "  yours" } else { "  more providers" }, st(th.faint))));
                    continue;
                }
                rows.push((lines.len(), Hit::Row(i)));
                let (_, state, _) = &p.rows[i];
                let on = i == p.selected;
                let mark = if on { "›" } else { " " };
                let ok = !state.contains("not ");
                let name = name_of(i);
                let row = format!("{mark} {name}{}  ", " ".repeat(nw.saturating_sub(name.width())));
                let st_txt = ellipsis(&undot(state), iw.saturating_sub(row.width()));
                if on {
                    let full = format!("{row}{st_txt}");
                    let pad = " ".repeat(iw.saturating_sub(full.width()));
                    lines.push(Line::from(Span::styled(format!("{full}{pad}"), picked(th))));
                } else {
                    lines.push(Line::from(vec![
                        Span::styled(row, st(th.text)),
                        Span::styled(st_txt, st(if ok { th.ok } else { th.faint })),
                    ]));
                }
            }
            let below = p.rows.len() - shown.iter().rev().find(|l| !l.1).map_or(0, |l| l.0 + 1).min(p.rows.len());
            if below > 0 {
                lines.push(Line::from(Span::styled(format!("  ↓ {below} more"), st(th.faint))));
            }
            if !tail.is_empty() {
                lines.push(Line::from(""));
                lines.extend(tail);
            }
            let keys = match (p.ask.is_some(), p.rows.is_empty(), p.filter.is_empty(), p.removable) {
                (true, ..) => "enter removes it   esc keeps it",
                (_, true, ..) => "esc clears the search",
                (_, _, true, true) => "↑↓ move   enter opens   ctrl-x removes key   type to search   esc closes",
                (_, _, true, false) => "↑↓ move   enter logs in   type to search   esc closes",
                (_, _, false, true) if iw >= 66 => "↑↓ move   enter opens   ctrl-x removes key   esc clears the search",
                _ if iw < 46 => "↑↓ move   enter opens   esc clears",
                _ => "↑↓ move   enter logs in   esc clears the search",
            };
            ("login".to_string(), keys, lines)
        }
    };
    let area = overlay_area(band, lines.len(), false);
    let inner = overlay(f, th, area, &title, "", keys);
    let text = Rect::new(inner.x + 1, inner.y, inner.width.saturating_sub(2), inner.height);
    let hits = rows.into_iter().filter(|(y, _)| *y < text.height as usize).map(|(y, h)| {
        let wide = if h == Hit::Page { lines[y].width() as u16 } else { text.width };
        (Rect::new(text.x, text.y + y as u16, wide.min(text.width), 1), h)
    }).collect();
    f.render_widget(Paragraph::new(lines), text);
    Opened { frame: area, hits }
}

fn draw_rewind(f: &mut Frame, p: &RewindPanel, th: &Theme, band: Rect) -> Opened {
    let keys = if p.far { "↑↓ move   enter files + conversation   c conversation   esc closes" } else { "↑↓ move   enter files + conversation   f files   c conversation   esc closes" };
    // where the frame has no room for the keys, what each undoes is said over the list
    let about = if keys.width() <= (band.width as usize).saturating_sub(4) { "Undo the chosen message and everything after it." }
        else if p.far { "Undo from the chosen message on: enter files + conversation, c conversation." } else { "Undo from the chosen message on: enter files + conversation, f files, c conversation." };
    let mut lines: Vec<Line<'static>> = wrap_words(about, (band.width as usize).saturating_sub(3).max(10)).into_iter().map(|l| Line::from(Span::styled(format!(" {l}"), st(th.faint)))).collect();
    if band.height >= 14 {
        lines.push(Line::from(""));
    }
    let area = overlay_area(band, p.items.len().max(1) + lines.len(), false);
    let count = if p.items.is_empty() { String::new() } else { format!("{}/{}", p.selected.min(p.items.len() - 1) + 1, p.items.len()) };
    let inner = overlay(f, th, area, "rewind to before", &count, keys);
    let room = (inner.height as usize).saturating_sub(lines.len()).max(1);
    let first = stable_first(5, p.selected, p.items.len(), room);
    let mut hits = vec![];
    for (i, text) in p.items.iter().enumerate().skip(first).take(room) {
        hits.push((Rect::new(inner.x, inner.y + lines.len() as u16, inner.width, 1), Hit::Row(i)));
        let on = i == p.selected;
        let row = ellipsis(&format!("{} {:>2}. {}", if on { "›" } else { " " }, i + 1, plain(text).replace('\n', " ⏎ ")), inner.width as usize);
        let pad = " ".repeat(if on { (inner.width as usize).saturating_sub(row.width()) } else { 0 });
        lines.push(Line::from(Span::styled(format!("{row}{pad}"), if on { picked(th) } else { st(th.text) })));
    }
    f.render_widget(Paragraph::new(lines), inner);
    Opened { frame: area, hits }
}

/// `name` cut in its middle to `room` characters: the head keeps at least `keep` of them where it can (what tells it from a
/// row that would read the same), the tail a third of the rest (", fast").
fn mid_cut(name: &str, room: usize, keep: usize) -> String {
    let n = name.chars().count();
    let room = room.max(2);
    if n <= room {
        return name.to_string();
    }
    if keep >= room - 1 {
        // the difference lies past the room: the stretch that ends with it
        return format!("…{}", name.chars().skip(keep.min(n) + 1 - room).take(room - 1).collect::<String>());
    }
    let tail = ((room - 1) / 3).min(room - 1 - keep);
    format!("{}…{}", name.chars().take(room - 1 - tail).collect::<String>(), name.chars().skip(n - tail).collect::<String>())
}

/// The model column of the rows on screen, (name, whose it is) in `lw` columns. The model's name comes first: whose it is
/// shortens (to 4 characters and "…") or goes before the name is cut; at 100 columns the name gave way to the provider and
/// "Mistral …tral Mistral Vibe" stood three times (design review 13). Rows that would then read the same keep what tells
/// them apart: one model at two providers its providers, the name giving way (design review 11), two names their first
/// differing characters.
fn model_cells(rows: &[(&str, &str)], lw: usize) -> Vec<(String, String)> {
    let one = |name: &str, prov: &str| -> (String, String) {
        let (n, p) = (name.chars().count(), prov.chars().count());
        match prov {
            "" => (mid_cut(name, lw, 0), String::new()),
            _ if n + 1 + p <= lw => (name.to_string(), prov.to_string()),
            _ if n + 1 + 5 <= lw => (name.to_string(), ellipsis(prov, lw - n - 1)),
            _ => (mid_cut(name, lw, 0), String::new()),
        }
    };
    let base: Vec<(String, String)> = rows.iter().map(|(n, p)| one(n, p)).collect();
    let common = |a: &str, b: &str| a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    (0..rows.len()).map(|i| {
        let (name, prov) = rows[i];
        let same: Vec<usize> = (0..rows.len()).filter(|&j| j != i && base[j] == base[i] && rows[j] != rows[i]).collect();
        if same.is_empty() {
            base[i].clone()
        } else if same.iter().any(|&j| rows[j].0 == name) {
            // a provider and its region's twin ("MiniMax Plan", "MiniMax Plan China") shortened alike keep their ends
            let twin = same.iter().any(|&j| rows[j].0 == name && rows[j].1 != prov && ellipsis(rows[j].1, lw / 2) == ellipsis(prov, lw / 2));
            let prov = if prov.is_empty() { String::new() } else if twin { mid_cut(prov, lw / 2, 0) } else { ellipsis(prov, lw / 2) };
            (mid_cut(name, lw.saturating_sub(prov.chars().count() + usize::from(!prov.is_empty())), 0), prov)
        } else {
            let keep = same.iter().map(|&j| common(name, rows[j].0)).max().unwrap_or(0) + 1;
            let p = &base[i].1;
            (mid_cut(name, lw.saturating_sub(p.chars().count() + usize::from(!p.is_empty())), keep), p.clone())
        }
    }).collect()
}

/// /model: Claude's models and the checked routes; ready ones in the text colour, a missing key greyed out, an untrusted
/// provider (the code would go there) in the warning colour, a route checked long ago marked stale. The columns fit the
/// panel's width: the label gives way first (cut in the middle, so "fast" stays), then the scores go; the price always
/// shows. The selected row in full (provider, price, cache, age, the reason it cannot be picked) wraps below the list.
/// The models list's price heading: USD per million tokens, input / cached input / output.
const PRICE_HEAD: &str = "$/M in/cached/out";

fn draw_models(f: &mut Frame, p: &ModelsPanel, th: &Theme, band: Rect) -> Opened {
    // OMP's layout: the providers on the left, the selected one's models on the right. A narrow screen shows the one the
    // keys are in: it kept the models until 0.11, and ↑↓ moved through providers nobody saw
    let two = band.width >= 70 && !p.groups.is_empty();
    let solo = !two && !p.groups.is_empty() && !p.in_models && p.effort.is_none();
    let mut hits: Vec<(Rect, Hit)> = vec![];
    // the providers' pane as wide as its longest row, but at 80 columns no wider than before 0.1.196's long names (they
    // took 11 columns from the models' names, review 11: 19, as then); wider screens give it more, up to 30
    let gw = if solo { band.width.saturating_sub(3) as usize }
        else if two { p.groups.iter().map(|(n, c, ..)| n.chars().count() + c.to_string().len() + 6).max().unwrap_or(18).clamp(18, (band.width as usize).saturating_sub(60).clamp(19, 30)) } else { 0 };
    // our judge's score without its runs ("6.8", the runs are in the details under the list): two numbers to the right
    // under "bench" and "AA", where "bench (runs)" and "AA index" stood as one double heading (design review 11)
    let score = |b: &str| b.split(" (").next().unwrap_or_default().to_string();
    // column widths: as wide as their header or longest entry
    let width = |head: &str, f: &dyn Fn(&ModelRow) -> usize| p.rows.iter().map(f).chain([head.chars().count()]).max().unwrap_or(0);
    // three prices tight in the column ("0.039/0.0039/0.19"), spaced in the details: the names keep their room at 80
    let tight = |p: &str| if p.matches(" / ").count() == 2 { p.replace(" / ", "/") } else { p.to_string() };
    let pw = width(PRICE_HEAD, &|r| tight(&r.price).chars().count());
    let bw = width("bench", &|r| score(&r.bench).chars().count());
    let aw = width("AA", &|r| r.aa.chars().count());
    let longest = width("model", &|r| r.label.width() + if r.provider.is_empty() { 0 } else { r.provider.width() + 1 });
    let clears = if band.width < 60 { "esc clears" } else { "esc clears the search" };
    let on_row = p.rows.get(p.selected);
    let keys = if let Some((_, _, _, k, _)) = &p.effort {
        k.to_string()
    } else if solo {
        "↑↓ move   → models   type to search   esc closes".into()
    } else if p.rows.is_empty() && !p.filter.is_empty() {
        clears.into()
    } else if p.in_models || !two {
        // a model whose provider has no key (or is not trusted yet): enter goes to that provider's page (review 38)
        let enter = if on_row.is_some_and(|r| matches!(r.state, 1 | 2) && r.why.contains("/login")) { "enter logs in" } else { "enter chooses" };
        format!("↑↓ move   {enter}   ← providers{}{}   {}", if on_row.is_some_and(|r| r.pins) { "   tab pins a provider" } else { "" },
            // esc empties the search first (it said "esc closes", design review 11)
            if p.filter.is_empty() { "   type to search" } else { "" }, if p.filter.is_empty() { "esc closes" } else { clears })
    } else {
        "↑↓ providers   → its models   type to search   esc closes".into()
    };
    // the band's width and height while it is open: filtering does not make it jump
    let count = if solo { format!("{} providers", p.groups.len().saturating_sub(1)) } else { format!("{} model{}", p.rows.len(), if p.rows.len() == 1 { "" } else { "s" }) };
    let body = overlay(f, th, band, "model", &count, &keys);
    let (gname, _, gok, gwhy) = p.groups.get(p.group).cloned().unwrap_or_else(|| ("models".into(), p.rows.len(), true, String::new()));
    let right = if two { Rect::new(body.x + gw as u16 + 2, body.y, body.width.saturating_sub(gw as u16 + 2), body.height) } else { body };
    let iw = right.width as usize;
    // the details under the list: the selected model in full, wrapped; with the providers in hand, the provider's state
    let said = |text: &str, c: Color| wrap_words(&commas(text), iw.saturating_sub(1)).into_iter().map(|l| Line::from(Span::styled(format!(" {l}"), st(c)))).collect::<Vec<Line<'static>>>();
    let detail: Vec<Line<'static>> = if !p.in_models && !p.groups.is_empty() {
        let state = if gok || p.group == 0 { format!("{} model{}, enter or → to pick one", p.rows.len(), if p.rows.len() == 1 { "" } else { "s" }) } else { gwhy.clone() };
        let terms = if gok && p.group > 0 { gwhy.clone() } else { String::new() };
        [(gname.clone(), th.text), (state, if gok || p.group == 0 { th.dim } else { th.warn }), (terms, th.warn)].into_iter().filter(|(t, _)| !t.is_empty())
            // a provider's reasons (why it cannot be picked, its terms) a line each: as one wrapped row two sentences ran together
            .flat_map(|(t, c)| t.split('\n').flat_map(|part| wrap_words(part, iw.saturating_sub(1))).map(|l| Line::from(Span::styled(format!(" {l}"), st(c)))).collect::<Vec<_>>()).collect()
    } else {
        on_row.map(|r| {
            // "free", "free until Dec 9", "via OmniRoute" as they are; only prices in dollars
            let price = match r.price.as_str() { "plan" => "on the plan".to_string(),
                p if p.starts_with(crate::models::FROM) => format!("from ${} per M tokens (in / cached / out), by the provider that answers", p[crate::models::FROM.len()..].replace(" / ", " / $").replace("$–", "–")),
                p if p.matches(" / ").count() == 2 => format!("${} per M tokens (in / cached / out)", p.replace(" / ", " / $").replace("$–", "–")),
                p if p.contains(" / ") => format!("${} per M tokens (in / out)", p.replace(" / ", " / $")), p => p.to_string() };
            let scores = [(!r.bench.is_empty()).then(|| format!("bench {}", r.bench)), (!r.aa.is_empty()).then(|| format!("AA {}", r.aa)), Some(r.levels.clone())];
            let blocked = matches!(r.state, 1 | 2 | 4) && !r.why.is_empty();
            let why = if blocked { r.why.clone() } else if r.stale { format!("stale: {}", r.note) } else { r.note.clone() };
            let color = match r.state { 1 | 4 => th.faint, 2 => th.warn, _ if r.stale => th.warn, _ => th.dim };
            // (in a model's group the row says the provider and the heading the name: both, here)
            let whose = r.same.map(|_| r.provider.clone());
            let head: Vec<String> = [Some(commas(&r.label)), whose, Some(price)].into_iter().chain(scores).flatten().filter(|t| !t.is_empty()).collect();
            // what keeps it from running comes before where it is: a short screen has room for the first of them
            let mut parts = [(head.join(", "), th.text), (r.place.clone(), th.dim), (why, color)];
            if blocked {
                parts.swap(1, 2);
            }
            parts.into_iter().filter(|(text, _)| !text.is_empty()).flat_map(|(text, c)| said(&text, c)).collect()
        }).unwrap_or_default()
    };
    // Rows of one model at several providers stand under its name. The list keeps at least half the height (it was one row at
    // 60x20 under a provider's long note, until 0.11): the details give way, cut with a "…".
    let group = |i: usize| p.rows[i].same;
    let all = if solo { vec![] } else { with_heads(p.rows.len(), &group) };
    let high = right.height.saturating_sub(if solo { 1 } else { 2 }) as usize; // search, header; or the providers' heading
    let keep = if solo { p.groups.len() } else { all.len() }.min(high.div_ceil(2)).max(1);
    let detail = cut_lines(detail, high.saturating_sub(keep + 1), iw.saturating_sub(1));
    let dh = detail.len() as u16;
    let under = usize::from(dh) + usize::from(dh > 0); // (a gap before the details)
    // the left pane: All models, then the providers, ● usable now, ○ not (no key, not trusted)
    if two || solo {
        let mut lines = vec![Line::from(Span::styled(" providers", st(th.faint)))];
        let total = p.groups.len();
        let avail = (body.height as usize).saturating_sub(1 + if solo { under } else { 0 }).max(1);
        let room = if total > avail { avail.saturating_sub(1).max(1) } else { avail };
        let first = stable_first(0, p.group, total, room);
        for (i, (name, n, ok, _)) in p.groups.iter().enumerate().skip(first).take(room) {
            hits.push((Rect::new(body.x, body.y + lines.len() as u16, gw as u16, 1), Hit::Group(i)));
            let mark = if i == p.group { "›" } else { " " };
            let dot = if i == 0 { "◆" } else if name == "Pinned & recent" { "★" } else if *ok { "●" } else { "○" };
            let count = if i == 0 { format!(" {n}") } else { format!("  {n}") };
            let room = gw.saturating_sub(4 + count.len());
            let label = ellipsis(name, room);
            let text = format!("{mark}{dot} {label:<room$}{count}");
            let color = if *ok || i == 0 { th.text } else { th.faint };
            let style = match (i == p.group, p.in_models) {
                (true, false) => picked(th),
                (true, true) => st(th.accent).add_modifier(Modifier::BOLD),
                _ => st(color),
            };
            let mut spans = vec![Span::styled(text, style)];
            if *ok && i > 0 && !(i == p.group && !p.in_models) {
                let t = spans.remove(0).content.to_string();
                let (head, tail) = t.split_at(t.char_indices().nth(1).map_or(t.len(), |(b, _)| b));
                let (dot_s, rest) = tail.split_at(tail.char_indices().nth(1).map_or(tail.len(), |(b, _)| b));
                spans = vec![Span::styled(head.to_string(), style), Span::styled(dot_s.to_string(), st(th.ok)), Span::styled(rest.to_string(), style)];
            }
            lines.push(Line::from(spans));
        }
        let below = total.saturating_sub(first + room);
        if below > 0 {
            lines.push(Line::from(Span::styled(format!("  ↓ {below} more"), st(th.faint))));
        }
        f.render_widget(Paragraph::new(lines), Rect::new(body.x, body.y, gw as u16, body.height));
        if two {
            let sep: Vec<Line<'static>> = (0..body.height).map(|_| Line::from(Span::styled("│", st(th.border)))).collect();
            f.render_widget(Paragraph::new(sep), Rect::new(body.x + gw as u16, body.y, 1, body.height));
        }
    }
    let details_at = Rect::new(right.x, right.bottom() - dh, right.width, dh);
    if solo {
        f.render_widget(Paragraph::new(detail), details_at);
        return Opened { frame: band, hits };
    }
    // a model chosen: the right pane picks its effort (with Desktop's measured bench hints per level; review 24, C6)
    if let Some((label, levels, at, _, note)) = &p.effort {
        let hint = |l: &str| match l.to_ascii_lowercase().as_str() {
            "default" => "Use the provider's default",
            "none" | "off" => "No thinking: coding runs often go wrong",
            "minimal" | "low" => "Much faster, less thorough",
            "max" => "Slowest and dearest, rarely better",
            _ => "",
        };
        let high = right.height as usize;
        let wrapped = |t: &str, c: Color| wrap_words(t, iw).into_iter().map(|l| Line::from(Span::styled(l, st(c)))).collect::<Vec<Line<'static>>>();
        let name = Line::from(vec![Span::styled(ellipsis(&commas(label), iw.saturating_sub(9)), st(th.text).add_modifier(Modifier::BOLD)), Span::styled("   effort", st(th.faint))]);
        // what the switch costs stays on screen: it was the last line, and went first in a short window
        let price = cut_lines(if note.is_empty() { vec![] } else { wrapped(&commas(note), th.warn) }, high.saturating_sub(4).max(1), iw);
        let about = wrapped("A higher level thinks longer and costs more. /effort changes it later; the conversation goes on.", th.faint);
        let rest = high.saturating_sub(1 + price.len());
        let room = levels.len().min(rest).max(1);
        let gaps = (rest - room.min(rest)).min(1 + usize::from(!price.is_empty()));
        let about = if about.len() + 1 + room + gaps <= rest { about } else { vec![] };
        let lw = levels.iter().map(|l| l.len()).max().unwrap_or(6);
        let mut lines = vec![name];
        lines.extend((gaps > 0).then(|| Line::from("")));
        let first = stable_first(4, *at, levels.len(), room);
        for (i, l) in levels.iter().enumerate().skip(first).take(room) {
            hits.push((Rect::new(right.x, right.y + lines.len() as u16, right.width, 1), Hit::Level(i)));
            let h = hint(l);
            let style = if i == *at { picked(th) } else { st(th.text) };
            let h_style = if i == *at { style.remove_modifier(Modifier::BOLD) } else if matches!(l.as_str(), "none" | "off" | "max") { st(th.warn) } else { st(th.faint) };
            let head = format!("{} {l:<lw$}", if i == *at { "›" } else { " " });
            let tail = if h.is_empty() { String::new() } else { format!("  {}", ellipsis(h, iw.saturating_sub(head.width() + 2))) };
            let pad = if i == *at { " ".repeat(iw.saturating_sub(head.width() + tail.width())) } else { String::new() };
            lines.push(Line::from(vec![Span::styled(head, style), Span::styled(tail, h_style), Span::styled(pad, style)]));
        }
        if !about.is_empty() {
            lines.push(Line::from(""));
            lines.extend(about);
        }
        if !price.is_empty() {
            lines.extend((gaps > 1).then(|| Line::from("")));
            lines.extend(price);
        }
        f.render_widget(Paragraph::new(lines), right);
        return Opened { frame: band, hits };
    }
    let room = high.saturating_sub(under);
    let fixed = 2 + pw;
    // hide bench and AA columns when no row in the visible list has any score (matching Desktop)
    let has_scores = p.rows.iter().any(|r| !r.bench.is_empty() || !r.aa.is_empty());
    // Give model + provider a usable column first. Scores stay in the selected row's details.
    let scores = has_scores && iw >= fixed + 2 + bw + 2 + aw + 1 + 30.min(longest);
    let lw = iw.saturating_sub(fixed + 1 + if scores { bw + aw + 4 } else { 0 }).max(4);
    let cols = |mark: &str, name: &str, provider: &str, pr: &str, b: &str, a: &str, base: Style, on: bool| -> Line<'static> {
        let prov = if provider.is_empty() { String::new() } else { format!(" {provider}") };
        let pad = " ".repeat(lw.saturating_sub(name.width() + prov.width()));
        let price = if on { base } else { match pr { "plan" => st(th.faint), p if p.starts_with("free") => st(th.ok), _ => base } };
        let mut sp = vec![Span::styled(format!("{mark} {name}"), base), Span::styled(prov, if on { base } else { st(th.faint) }), Span::styled(format!("{pad} "), base),
            Span::styled(format!("{pr:<pw$}"), price)];
        if scores {
            sp.push(Span::styled(format!("  {b:>bw$}  {a:>aw$}"), base));
        }
        if on {
            let used: usize = sp.iter().map(|x| x.content.width()).sum();
            sp.push(Span::styled(" ".repeat(iw.saturating_sub(used)), base));
        }
        Line::from(sp)
    };
    let search = if p.filter.is_empty() {
        Line::from(Span::styled(ellipsis(&format!(" {gname}"), iw), st(th.faint)))
    } else {
        Line::from(vec![Span::styled("› ", st(th.accent)), Span::styled(typed_end(&p.filter, iw.saturating_sub(3)), st(th.text)), Span::styled("▍", st(th.accent))])
    };
    let mut lines: Vec<Line<'static>> = vec![search, cols(" ", "model", "", PRICE_HEAD, "bench", "AA", st(th.faint), false)];
    let view = heads_in_view(1, &all, &group, p.selected, room);
    // a label from before 0.3.7 ("deepseek-v4.1-flash-1017 · fast") with a comma for its dot
    let labels: Vec<String> = view.iter().map(|l| commas(&p.rows[l.0].label)).collect();
    // under a model's name a row is its provider's, a step in, and what tells it from the provider's other row
    let shown: Vec<(&str, &str)> = view.iter().zip(&labels).map(|(l, label)| match &p.rows[l.0] { r if r.same.is_some() => (r.provider.as_str(), r.more.as_str()), r => (label.as_str(), r.provider.as_str()) }).collect();
    let step = if iw < 36 { "" } else { "  " };
    let (alone, grouped) = (model_cells(&shown, lw), model_cells(&shown, lw.saturating_sub(step.len())));
    for (k, &(i, head)) in view.iter().enumerate() {
        let r = &p.rows[i];
        if head {
            // the group's name: its shortest ("Opus 5.6" of "Claude Opus 5.6"), and how many providers have it
            let ours = |x: &&ModelRow| x.same == r.same;
            let mine = || p.rows[i..].iter().take_while(ours).chain(p.rows[..i].iter().rev().take_while(ours));
            let name = mine().map(|x| commas(&x.label)).min_by_key(|l| l.chars().count()).unwrap_or_default();
            let mut who: Vec<&str> = mine().map(|x| x.provider.as_str()).collect();
            who.sort_unstable();
            who.dedup();
            let n = format!("  {}{}", who.len(), if name.width() + 16 <= iw { " providers" } else { "" });
            lines.push(Line::from(vec![Span::styled(format!("  {}", ellipsis(&name, iw.saturating_sub(n.len() + 2))), st(th.text).add_modifier(Modifier::BOLD)), Span::styled(n, st(th.faint))]));
            continue;
        }
        hits.push((Rect::new(right.x, right.y + lines.len() as u16, right.width, 1), Hit::Row(i)));
        let on = i == p.selected && (p.in_models || !two);
        let mark = if on { "›" } else if r.current { "•" } else { " " };
        let color = match r.state { 1 | 4 => th.faint, 2 => th.warn, 3 => th.dim, _ if r.stale => th.warn, _ => th.text };
        let (name, prov) = if r.same.is_some() { (format!("{step}{}", grouped[k].0), &grouped[k].1) } else { (alone[k].0.clone(), &alone[k].1) };
        // the selected row as every list's: the accent fill (it was the row's own ink reversed)
        lines.push(cols(mark, &name, prov, &tight(&r.price), &score(&r.bench), &r.aa, if on { picked(th) } else { st(color) }, on));
    }
    if p.rows.is_empty() {
        lines.truncate(1);
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(" no model matches", st(th.dim))));
        if !p.filter.is_empty() {
            lines.extend(wrap_words(" Try a model or provider name, or press Esc to reset.", iw).into_iter().map(|l| Line::from(Span::styled(l, st(th.faint)))));
        }
    }
    f.render_widget(Paragraph::new(lines), right);
    f.render_widget(Paragraph::new(detail), details_at);
    Opened { frame: band, hits }
}

/// `s` in lines of at most `w` characters, broken between words (a word longer than a line is split).
fn wrap_words(s: &str, w: usize) -> Vec<String> {
    let w = w.max(1);
    let mut out: Vec<String> = vec![];
    let mut line = String::new();
    for word in s.split(' ').filter(|x| !x.is_empty()) {
        let mut word = word;
        let n = line.width();
        if n > 0 && n + 1 + word.width() > w {
            out.push(std::mem::take(&mut line));
        }
        // columns, not characters: 日本語 takes six (review 39)
        while word.width() > w {
            let mut taken = 0;
            let cut = word.char_indices().find(|(k, c)| { taken += c.width().unwrap_or(0); taken > w && *k > 0 }).map_or(word.len(), |(k, _)| k);
            out.push(word[..cut].to_string());
            word = &word[cut..];
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() || out.is_empty() {
        out.push(line);
    }
    out
}

/// Command output (untrusted: whatever a command printed) as plain text for the screen. Escape sequences go entirely:
/// CSI (colours, cursor moves), OSC up to BEL or ST (window titles, clipboard writes), DCS/APC/PM/SOS strings and
/// two-character ones. Carriage returns go; any other control or invisible character (C1 controls such as U+009B, BEL,
/// backspace, bidi overrides) becomes a visible `�`, as in permission questions (`session::shown`).
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\x1b' => match it.next() {
                Some('[') => {
                    // parameters and intermediates, up to the final byte @ ... ~
                    while let Some(n) = it.next() {
                        if ('@'..='~').contains(&n) {
                            break;
                        }
                    }
                }
                Some(']' | 'P' | '_' | '^' | 'X') => {
                    while let Some(n) = it.next() {
                        if n == '\x07' {
                            break;
                        }
                        if n == '\x1b' && it.peek() == Some(&'\\') {
                            it.next();
                            break;
                        }
                    }
                }
                _ => {} // a two-character sequence: both dropped
            },
            '\r' => {}
            '\n' | '\t' => out.push(c),
            c if c.is_control() || crate::session::invisible(c) => out.push('\u{FFFD}'),
            c => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------- effects

// Every fade is the text coming up from the background in RGB, under 200 ms: tachyonfx blends colours in HSL by default,
// and the accent (232°) coming from the warm background (45°) went the short way round the hue circle, through magenta,
// for the 0.7-1.4 s the fades lasted; a finished answer dimmed for 1.2 s in zen; sweeps, coalesce and a dissolve on quit
// came and went with it (design review 10).
fn fade_in(d: Design, ms: u32) -> Effect {
    fx::fade_from_fg(d.theme().bg, (ms, QuadOut)).with_color_space(ColorSpace::Rgb)
}

pub fn boot_fx(d: Design) -> Effect {
    fade_in(d, 180)
}

pub fn block_fx(d: Design) -> Effect {
    fade_in(d, 160)
}

/// Whether the newest block only grows a folded run of tool calls (zen draws one line for them): that line is already on
/// screen, and fading it in again at each call kept it near the background for most of a run (design review 9).
pub fn grows_a_fold(d: Design, s: &Session) -> bool {
    let fold = |b: &Block| matches!(b, Block::Tool(_) | Block::Thinking { .. });
    d == Design::Zen && s.blocks.len() > 1 && s.blocks[s.blocks.len() - 2..].iter().all(fold)
}

pub fn pulse_fx(d: Design) -> Effect {
    // lighter for a moment, the hue and saturation as they are: a flash of another colour is not in the palette
    let shift = match d {
        Design::Zen => [0.0, 0.0, 8.0],
        _ => [0.0, 0.0, 14.0],
    };
    fx::ping_pong(fx::hsl_shift_fg(shift, (90, QuadOut)))
}

// ---------------------------------------------------------------- shared pieces

pub fn st(c: Color) -> Style {
    Style::new().fg(c)
}

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// A step's or a reply's spinner, in its colour; a chat whose computer can't be reached stands still, and so does one held
/// until the plan has room again.
fn spin_of(s: &Session, v: &View, th: &Theme) -> (&'static str, Color) {
    match (s.on.as_ref().is_some_and(|o| o.off.is_some()), &s.paused) {
        (true, _) => ("○", th.accent),
        (_, Some(_)) => ("‖", th.warn),
        _ => (spinner(v.clock_ms), th.accent),
    }
}

pub fn spinner(clock_ms: f64) -> &'static str {
    SPINNER[(clock_ms / 80.0) as usize % SPINNER.len()]
}

/// Glyph, label and color for what the agent is doing right now. Every working state takes the accent (the one live
/// state); a question, a refused call and a failed run each read as what they are, where all three said "thinking" or
/// "done" (design review, 2026-11-19).
pub fn activity(s: &Session, v: &View, th: &Theme) -> (&'static str, String, Color) {
    // Before a recording's init event there is no live agent to connect to or animate as thinking.
    if !v.live && s.model.is_empty() && matches!(s.activity, Activity::Starting) {
        return ("·", "recorded".into(), th.dim);
    }
    let spin = spinner(v.clock_ms);
    // a permission question: nothing runs until it is answered, so no spinner; it and ready are words in their colour, no
    // dot (design review 14)
    if v.asking.is_some() {
        return ("", "needs you".into(), th.warn);
    }
    if s.on.as_ref().is_some_and(|o| o.off.is_some()) {
        return ("", "only to read".into(), th.faint);
    }
    // held until the plan has room again (pause.rs): nothing moves, so no spinner
    if let Some((_, until, _)) = &s.paused {
        return ("", format!("paused until {}", crate::pause::moment(*until)), th.warn);
    }
    if let Some(secs) = s.retry_in(v.clock_ms) {
        return (spin, if secs > 0.0 { format!("retrying in {}", wait_str(secs)) } else { "retrying".into() }, th.err);
    }
    match s.activity {
        // the turn is over, but claude's background work goes on: say so where "done" would be (ctrl-b lists it)
        Activity::Ready | Activity::Done if v.bg_running > 0 => (spin, format!("{} working in background   ctrl-b", v.bg_running), th.accent),
        Activity::Ready if let Some(why) = &v.cant_run => ("!", why.status(false).into(), th.warn),
        Activity::Ready => ("", "ready".into(), th.dim),
        // a compaction (claude's or the own loop's): its own word, not "thinking" nor the provider's queue in warn
        Activity::Starting | Activity::Waiting | Activity::Thinking if s.compacting.is_some() => (spin, "compacting".into(), th.accent),
        // a step at work: its name, also once the message box or another step's end has spoken since ("thinking" stood over a
        // command that ran for a minute, review 43)
        Activity::Waiting | Activity::Thinking | Activity::Tool if !s.open_calls().is_empty() => (spin, format!("running {}", short_name(&s.open_calls()[0].name)), th.accent),
        // keep-alive pings and no output (the own loop's provider queueing it), or no word at all for half a minute: said, so
        // it does not look like tazuna hangs
        Activity::Waiting if s.waiting_note.is_some() => (spin, "no output yet".into(), th.warn),
        _ if s.silent_for(v.clock_ms).is_some() => (spin, "no output".into(), th.warn),
        // from Enter to the first output it reads "thinking" throughout: "starting", "waiting for model" and then "thinking"
        // a second or more later looked like three different hold-ups (2026-11-16)
        Activity::Starting | Activity::Waiting | Activity::Thinking => (spin, "thinking".into(), th.accent),
        Activity::Writing => (spin, "writing".into(), th.accent),
        // (the model's words after a step, before the next one begins)
        Activity::Tool => (spin, "thinking".into(), th.accent),
        Activity::Verifying => (spin, "verifying".into(), th.accent),
        Activity::Done if matches!(s.blocks.iter().rev().find_map(|b| if let Block::Done(d) = b { Some(d) } else { None }), Some(d) if !d.ok && !d.stopped) => {
            ("✗", "failed".into(), th.err)
        }
        // stopped with esc: the row above says "■ Stopped", and the status said a green "✓ done" (design review 11)
        // (esc while the tests ran too: the reply's own end row is a finished one)
        Activity::Done if s.verify_cancelled || matches!(s.blocks.iter().rev().find_map(|b| if let Block::Done(d) = b { Some(d) } else { None }), Some(d) if d.stopped) => ("■", "stopped".into(), th.dim),
        // the answer ended, its checks fail: a green "✓ done" stood under them (review 44)
        Activity::Done if s.checks_fail() => ("✗", "checks fail".into(), th.err),
        Activity::Done => ("✓", "done".into(), th.ok),
    }
}

/// Seconds to a tenth: "1.5 s", and "<0.1 s" for less, never "0.0s" (design review 14).
pub fn tenths(secs: f64) -> String {
    if secs < 0.05 { "<0.1 s".into() } else { format!("{secs:.1} s") }
}

/// A wait in the units the line under an answer uses: "8 s", "4 min 52 s", "2 h 05 min".
pub fn wait_str(secs: f64) -> String {
    match secs.ceil() as u64 {
        s @ 0..60 => format!("{s} s"),
        s @ 60..3600 => format!("{} min {:02} s", s / 60, s % 60),
        s => format!("{} h {:02} min", s / 3600, s % 3600 / 60),
    }
}

/// An open call that has not begun: its own question waits behind the one on screen, or it is the own loop's and one before
/// it is at work or asks (it runs a reply's calls one after another, agents aside). Four spinners stood beside one question
/// (review 43).
fn behind(t: &Tool, s: &Session, v: &View) -> bool {
    t.open() && !asked(t, s, v) && (s.asked.iter().any(|(n, i)| *n == t.name && *i == t.input)
        || !s.on_claude() && !matches!(t.name.as_str(), "agent" | "helper") && (v.asking.is_some() || s.open_calls().first().is_some_and(|f| !std::ptr::eq(*f, t))))
}

/// The call the permission question is about, while a question is open: the open call with the question's tool and
/// input (then its tool alone, then the oldest open call: a question is asked in the calls' order). It waits for the
/// user, so it draws no spinner. It was the newest open call: with two edits in one message the second was marked while
/// the question was about the first (design review 11).
fn asked(t: &Tool, s: &Session, v: &View) -> bool {
    if v.asking.is_none() || t.result.is_some() || t.done_ms.is_some() {
        return false;
    }
    s.asked_call().is_some_and(|i| matches!(&s.blocks[i], Block::Tool(x) if std::ptr::eq(x, t)))
}

/// Money and plan apart: "$0.50 + $7.46 on Claude plan"; "$7.46 on Claude plan" when only claude ran, "$0.50" when only the own loop did.
/// A plan's own loop says its plan ("$0.12 on Mistral Vibe plan"), and the plan alone where it has no reference price.
pub fn cost_str(s: &Session) -> String {
    let (paid, plan) = s.split_cost();
    // "≥": counted at the cheapest of the providers SubRouter picks from, until its account has said more
    let working = s.floor && !matches!(s.activity, Activity::Ready | Activity::Done);
    let about = if s.is_floor() || working { "≥" } else if s.estimated { "≈" } else { "" };
    let (word, unpriced) = plan_label(&s.plans);
    let is_free = s.price_m == Some((0.0, 0.0, 0.0)) && s.unpriced_plan_now().is_none() && paid == 0.0 && plan == 0.0;
    if is_free {
        return "free".into();
    }
    match s.exact_cost {
        // before the first result: an unpriced plan's estimate is no price either
        None => s.unpriced_plan_now().map_or_else(|| format!("{}{}", if s.floor { "≥" } else { "≈" }, usd(s.cost())), plan_word),
        Some(_) if paid > 0.0 && plan > 0.0 => format!("{about}{} + {} {word}", usd(paid), usd(plan)),
        Some(_) if paid > 0.0 => format!("{about}{}", usd(paid)),
        Some(c) if plan > 0.0 => format!("{about}{} {word}", usd(c)),
        Some(_) if unpriced => word,
        Some(c) => format!("{about}{}", usd(c)),
    }
}

/// Whose plan the plan money is on, from the plans that paid (name, no reference price): "on Claude plan" (also where none
/// is known), "on Mistral Vibe plan", "on Z.ai Coding Plan", "on plans" where several mixed; and whether one had no
/// reference price. It said "on Claude plan" under a Mistral Vibe run (the user, 2026-11-25).
fn plan_label(plans: &[(String, bool)]) -> (String, bool) {
    let mut names: Vec<&str> = plans.iter().map(|p| p.0.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let word = match names[..] {
        [] => "on Claude plan".to_string(),
        [one] => plan_word(one),
        _ => "on plans".to_string(),
    };
    (word, plans.iter().any(|p| p.1))
}

/// "on Mistral Vibe plan"; a name that says plan already once: "on Alibaba Coding Plan China".
fn plan_word(name: &str) -> String {
    if name.split_whitespace().any(|w| w.eq_ignore_ascii_case("plan")) { format!("on {name}") } else { format!("on {name} plan") }
}

/// Dollars in cents, and below a cent in two significant digits: a cheap model's whole task ($0.00019 on DeepSeek,
/// 2026-11-01) read as $0.00.
pub fn usd(x: f64) -> String {
    if x <= 0.0 {
        "$0".into()
    } else if x < 0.01 {
        format!("${x:.*}", (1 - x.log10().floor() as i32) as usize)
    } else {
        format!("${x:.2}")
    }
}

/// The cold cache in the message box, as much of it as `room` columns hold (`brief`: Zen's words); None while it is warm. A
/// guess says so, and what the next message then costs.
fn cold_said(c: crate::session::Cold, brief: bool, room: usize) -> Option<String> {
    let (n, tokens, next) = (human(c.tokens), if brief { "" } else { " tokens" }, if brief { "next" } else { "the next message" });
    let whole = format!("  [cache {}: {next} re-reads {n}{tokens}]", if c.guess { "probably expired" } else { "cold" });
    let priced = c.usd.filter(|u| *u > 0.0).map(|u| format!("{}, about {}]", whole.trim_end_matches(']'), usd(u)));
    let least = format!("  [cache {}cold: {n} tokens]", if c.guess { "probably " } else { "" });
    priced.into_iter().chain([whole, least]).find(|t| c.tokens > 0 && t.width() <= room)
}

/// A line that names commands ("run `claude auth login` in a terminal") with each as a reply shows code, its marks gone.
fn with_commands(text: &str, style: Style, th: &Theme) -> Vec<Span<'static>> {
    let (mut out, mut rest) = (vec![], text);
    while let Some((before, (code, after))) = rest.split_once('`').and_then(|(b, r)| Some((b, r.split_once('`')?))).filter(|x| !x.1.0.is_empty()) {
        out.extend([Span::styled(before.to_string(), style), Span::styled(code.to_string(), st(th.text).bg(th.field))]);
        rest = after;
    }
    out.push(Span::styled(rest.to_string(), style));
    out.retain(|s| !s.content.is_empty());
    out
}

/// A notice that carries a provider's raw error ("provider error in stream: {\"message\":\"[404]: … not found.\", …}",
/// cut at 300 characters, so no longer JSON) as its message alone: "provider error: [404]: … not found.".
pub fn readable_notice(text: &str) -> Option<String> {
    let (before, rest) = text.split_once("provider error in stream: ")?;
    let start = rest.find("\"message\":\"")? + "\"message\":\"".len();
    let mut msg = String::new();
    let mut chars = rest[start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => if let Some(n) = chars.next() { msg.push(if n == 'n' { ' ' } else { n }) },
            '"' => break,
            c => msg.push(c),
        }
    }
    // a retry's notice already starts "provider: " (" · " before 0.3.7)
    let before = before.strip_suffix("provider: ").or_else(|| before.strip_suffix("provider · ")).unwrap_or(before);
    let msg = without_repeated_code(msg.trim());
    (!msg.is_empty()).then(|| format!("{before}provider error: {msg}"))
}

/// A provider's message without a leading "[404]: " when the code comes again in it: "[404]: Antigravity upstream error
/// (404): …" said 404 twice (design review 9). The window does the same (desktop/src/lib/fromView.ts, readableError).
fn without_repeated_code(msg: &str) -> &str {
    let rest = msg.strip_prefix('[').and_then(|r| r.split_once("]: ")).filter(|(code, rest)| code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit()) && rest.contains(*code));
    rest.map_or(msg, |(_, rest)| rest)
}

/// The plan's windows as spans, each in its own colour (dim, amber from 75%, red from 90%, as the desktop app's): one
/// colour by the higher made "5h 13%" red beside a week at 85% (2026-11-19).
pub fn plan_spans(s: &Session, th: &Theme) -> Option<Vec<Span<'static>>> {
    let (h5, d7) = s.limits?;
    let c = |x: f64| if x >= 90.0 { th.err } else if x >= 75.0 { th.warn } else { th.dim };
    Some(vec![Span::styled(format!("5h {h5:.0}%"), st(c(h5))), Span::raw("  "), Span::styled(format!("wk {d7:.0}%"), st(c(d7))),
        Span::styled(limits_age(s), st(th.faint))])
}

/// How old the plan's reading is, when 10 minutes or more: " · 2h ago".
fn limits_age(s: &Session) -> String {
    s.limits_at.map(|t| crate::session::unix_now().saturating_sub(t)).filter(|a| *a >= 600).map_or(String::new(), |a| match a {
        0..3600 => format!("  {}m ago", a / 60),
        3600..86_400 => format!("  {}h ago", a / 3600),
        _ => format!("  {}d ago", a / 86_400),
    })
}

/// The cost box's two account rows: the account this session runs on (Claude's plan windows; a provider's balance where
/// its API tells, short, "plan" for a subscription), then another only when it needs you (Claude's plan at 80% or more, a
/// reading the core says needs you: low, used up, past zero, a key that may not read it). It named Claude and SubRouter always and no other provider (the user,
/// 2026-11-23: "how will users know the current usage remaining of other providers"); every account is in /usage.
pub fn account_rows(s: &Session, th: &Theme) -> (Line<'static>, Line<'static>) {
    let name = |n: &str| Span::styled(format!("{n} "), st(th.ink2).add_modifier(Modifier::BOLD));
    let on_claude = s.provider.is_none() && s.price_m.is_none();
    let first = if on_claude {
        match plan_spans(s, th) {
            Some(plan) => Line::from([vec![name("Claude")], plan].concat()),
            None => Line::from(Span::styled(if s.exact_cost.is_some() && !s.estimated { "exact (reported)" } else { "estimate (list prices)" }, st(th.faint))),
        }
    } else if let Some(p) = s.provider.as_ref().filter(|p| !crate::models::on_this_machine(p)) {
        let reading = s.credits.iter().find(|(n, ..)| n == p).and_then(|(_, l, needs)| Some((l.clone()?, *needs)));
        let plan = crate::models::LOGINS.iter().any(|l| l.name == p && l.plan);
        match reading {
            Some((left, needs)) => Line::from(vec![name(p), Span::styled(left, st(if needs { th.warn } else { th.dim }))]),
            None => Line::from(vec![name(p), Span::styled(if plan { "plan" } else { "no balance it reports" }, st(th.faint))]),
        }
    } else {
        // the same before the first message and after it: the own loop names no provider where nobody is paid
        Line::from(Span::styled("on this machine", st(th.faint)))
    };
    // another account, only when it needs you
    let claude_high = s.limits.filter(|(h5, d7)| !on_claude && (*h5 >= 80.0 || *d7 >= 80.0));
    let second = if let Some(plan) = claude_high.and_then(|_| plan_spans(s, th)) {
        Line::from([vec![name("Claude")], plan].concat())
    } else if let Some((n, left)) = s.credits.iter().filter(|(n, ..)| Some(n) != s.provider.as_ref())
        .find_map(|(n, l, needs)| l.as_ref().filter(|_| *needs).map(|l| (n, l))) {
        Line::from(vec![name(n), Span::styled(left.clone(), st(th.warn))])
    } else {
        Line::default()
    };
    (first, second)
}

/// Compact spans for Zen's header showing ONLY the active conversation's provider quota/balance (matching Cockpit's
/// `account_rows` first line: Devin shows Devin's weekly %, Qwen shows Qwen Plan, Claude shows 5h/wk; never Claude +
/// SubRouter while running on another provider; review 24, C4).
pub fn active_account_spans(s: &Session, th: &Theme) -> Vec<Span<'static>> {
    let on_claude = s.provider.is_none() && s.price_m.is_none();
    if on_claude {
        return plan_spans(s, th).map(|p| [vec![Span::styled("Claude ", st(th.dim))], p].concat()).unwrap_or_default();
    }
    if let Some(p) = &s.provider {
        if let Some((_, Some(left), needs)) = s.credits.iter().find(|(n, ..)| n == p) {
            return vec![Span::styled(format!("{p} "), st(th.dim)), Span::styled(left.clone(), st(if *needs { th.warn } else { th.dim }))];
        }
        if p == "SubRouter" && let Some(b) = balance_str(s) {
            return vec![Span::styled(b, st(th.dim))];
        }
        if crate::models::LOGINS.iter().any(|l| l.name == p && l.plan) {
            return vec![Span::styled(p.clone(), st(th.dim))];
        }
    }
    vec![]
}

/// "SubRouter $8.82 left", where a SubRouter key is set.
pub fn balance_str(s: &Session) -> Option<String> {
    s.balance.map(|b| format!("SubRouter {} left", usd(b)))
}

pub fn clock_str(ms: f64) -> String {
    let secs = (ms / 1000.0) as u64;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }
}

/// The replay's speed ("▶ 4.0×", "⏸ paused"); nothing in a live session, where it is no control of the user's (until
/// 0.1.180 a live Aurora, Zen and Timeline showed "▶ 1.0×", and Zen the replay's keys "1-4 · e · q").
pub fn play_str(v: &View, paused: &str) -> String {
    match (v.live, v.paused) {
        (true, _) => String::new(),
        (false, true) => paused.into(),
        (false, false) => format!("▶ {:.1}×", v.speed),
    }
}

/// Replay's secondary controls live above the conversation, leaving a single strip for state and essential keys.
fn draw_replay_metadata(f: &mut Frame, area: Rect, v: &View, th: &Theme) {
    let speed = if v.speed < 1.0 { format!("{}×", v.speed) } else { format!("{:.1}×", v.speed) };
    let details = format!("{}  {speed}  ←/→ speed   ↑/↓ scroll", clock_str((v.clock_ms - v.since_ms).max(0.0)));
    split_row(f, area, Line::from(Span::styled("Offline recording", st(th.dim))),
        Line::from(Span::styled(details, st(th.dim))), None);
}

/// Compact strip A: no input caret or live placeholder; always keep the way out when narrower than 80 columns.
fn draw_replay_footer(f: &mut Frame, area: Rect, v: &View, th: &Theme) {
    let [rule, row] = ratatui::layout::Layout::vertical([ratatui::layout::Constraint::Length(1), ratatui::layout::Constraint::Min(0)]).areas(area);
    f.render_widget(Paragraph::new(Span::styled("─".repeat(rule.width as usize), st(th.border))), rule);
    let state = format!("Replay {}", if v.paused { "paused" } else { "playing" });
    let label = if row.width as usize >= state.width() + 10 { state.as_str() } else { "Replay" };
    let mut keys = vec![format!("Space {}", if v.paused { "resume" } else { "pause" }), "Tab layout".into(),
        format!("e {}", if v.expand_all { "fold" } else { "expand" }), "q quit".into()];
    while keys.len() > 1 && 1 + label.width() + 3 + keys.join("  ").width() > row.width as usize {
        keys.remove(if keys.len() > 2 { 1 } else { 0 });
    }
    f.render_widget(ratatui::widgets::Block::new().style(Style::new().bg(th.field)), row);
    f.render_widget(Paragraph::new(Line::from(vec![Span::styled(format!(" {label}   "), st(th.accent)),
        Span::styled(keys.join("  "), st(th.text))])), row);
}

pub fn human(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..999_950 => format!("{:.1}k", n as f64 / 1e3), // (then "1.00M", not "1000.0k")
        999_950..9_995_000 => format!("{:.2}M", n as f64 / 1e6),
        9_995_000..999_950_000 => format!("{:.1}M", n as f64 / 1e6),
        _ => format!("{:.2}B", n as f64 / 1e9),
    }
}

/// One name per kind of tool, whichever profile ran it: the lean tools (`mcp__lean__edit`) and Claude Code's own (`Edit`).
pub fn short_name(name: &str) -> &str {
    match crate::session::own_name(name) {
        "Edit" | "MultiEdit" => "edit",
        "Write" => "write",
        "Read" => "read",
        "Bash" => "bash",
        n => n,
    }
}

/// A tool argument under either profile's key: lean `path`/`old`/`new`, Claude Code `file_path`/`old_string`/`new_string`.
pub fn tool_arg<'a>(t: &'a Tool, key: &str) -> &'a str {
    let keys: &[&str] = match key {
        "path" => &["path", "file_path", "notebook_path"],
        "old" => &["old", "old_string"],
        "new" => &["new", "new_string"],
        k => return t.input[k].as_str().unwrap_or_default(),
    };
    keys.iter().find_map(|k| t.input[*k].as_str()).unwrap_or_default()
}

pub fn model_short(m: &str) -> String {
    // OmniRoute's ids carry their level (agy/gemini-4-argon-high), which the effort beside the name already says; a
    // pinned Antseed seller's its peer id (<peerId>@deepseek-v4.1-flash), which the model picker names
    let m = crate::models::unpinned(m);
    let m = if m.contains('/') { crate::models::tier_of(m).map_or(m, |(base, _)| base) } else { m };
    if m.is_empty() {
        return "connecting…".into();
    }
    pretty_model(m)
}

/// A model's name as people say it, from its id, by the desktop app's rule (desktop/src/lib/types.ts modelLabel, whose
/// MODEL_NAMES are the cases of both): "claude-opus-5-5" is "Opus 5.5", "deepseek-v4.1-flash-1017-fast" "DeepSeek V4.1
/// Flash 1017 Fast", "gpt-6.1-sol" "GPT-6.1 Sol" (design review 6: only Claude's were named, the rest showed their id).
pub fn pretty_model(id: &str) -> String {
    let m = id.trim().split_whitespace().next().unwrap_or_default();
    let bare = m.strip_prefix("claude-").unwrap_or(m);
    if let Some((fam, ver)) = bare.split_once('-') && ["opus", "sonnet", "haiku", "fable"].contains(&fam) {
        let v: Vec<&str> = ver.split(['-', '.']).take_while(|p| p.len() <= 2 && p.chars().all(|c| c.is_ascii_digit())).take(2).collect();
        if !v.is_empty() {
            // a thinking variant (Antigravity's "claude-opus-4-6-thinking"), context suffix (-1m, -500k), and
            // level/speed variants (Devin's "claude-opus-5-5-low-fast", "claude-sonnet-4-6-1m")
            let thinking = if ver.split('-').any(|p| p == "thinking") { " thinking" } else { "" };
            let ctx: Vec<String> = ver.split(['-', '_']).filter(|p| matches!(p.to_ascii_lowercase().as_str(), "1m" | "2m" | "500k" | "200k"))
                .map(|w| w.to_ascii_uppercase()).collect();
            let levels: Vec<String> = ver.split(['-', '_']).filter(|p| matches!(*p, "minimal" | "low" | "medium" | "high" | "xhigh" | "max" | "fast" | "lightning" | "priority"))
                .map(|w| if w == "xhigh" { "XHigh".into() } else { format!("{}{}", w[..1].to_uppercase(), &w[1..]) }).collect();
            let ctx_s = if ctx.is_empty() { String::new() } else { format!(" {}", ctx.join(" ")) };
            let lvl = if levels.is_empty() { String::new() } else { format!(" {}", levels.join(" ")) };
            return format!("{}{} {}{thinking}{ctx_s}{lvl}", fam[..1].to_uppercase(), &fam[1..], v.join("."));
        }
    }
    const BRAND: [(&str, &str); 23] = [("zai", "Z.ai"), ("swe", "SWE"), ("mimo", "MiMo"), ("deepseek", "DeepSeek"), ("gpt", "GPT"), ("glm", "GLM"), ("qwen", "Qwen"), ("gemini", "Gemini"), ("gemma", "Gemma"),
        ("grok", "Grok"), ("mistral", "Mistral"), ("codestral", "Codestral"), ("devstral", "Devstral"), ("ernie", "ERNIE"), ("nemotron", "Nemotron"),
        ("kimi", "Kimi"), ("llama", "Llama"), ("muse", "Muse"), ("minimax", "MiniMax"), ("phi", "Phi"), ("olmo", "OLMo"), ("hermes", "Hermes"), ("sonar", "Sonar")];
    const UPPER: [&str; 10] = ["oss", "ud", "vl", "hc", "it", "xxs", "xs", "moe", "r1", "v3"];
    let (route, rest) = m.split_once('/').unwrap_or(("", m));
    let free = rest.ends_with(":free");
    let mut rest = rest.trim_end_matches(":free").to_string();
    if route == "agy" {
        for l in ["-low", "-medium", "-high", "-xhigh", "-max"] {
            if let Some(r) = rest.strip_suffix(l) { rest = r.to_string(); break; }
        }
    }
    let t: Vec<&str> = rest.split('-').filter(|w| !w.is_empty()).collect();
    let digit = |s: &str| s.chars().next().is_some_and(|c| c.is_ascii_digit());
    let (mut out, mut i): (Vec<String>, usize) = (vec![], 0);
    while i < t.len() {
        let mut w = t[i].to_string();
        let versionish = !w.contains('.') && (w.chars().all(|c| c.is_ascii_digit()) || (w.starts_with(['v', 'V']) && digit(&w[1..]))
            || (w.chars().last().is_some_and(|c| c.is_ascii_digit()) && w.chars().next().is_some_and(|c| c.is_ascii_alphabetic())));
        if versionish && t.get(i + 1).is_some_and(|n| n.len() == 1 && digit(n)) {
            w = format!("{w}.{}", t[i + 1]);
            i += 1;
        }
        let lower = w.to_lowercase();
        let brand = BRAND.iter().find(|(b, _)| lower == *b || (lower.starts_with(b) && digit(&lower[b.len()..])));
        let short_code = lower.len() <= 8 && lower.chars().any(|c| c.is_ascii_digit()) && lower.chars().any(|c| c.is_ascii_alphabetic())
            && lower.chars().take_while(|c| c.is_ascii_alphabetic()).count() <= 3 && lower.chars().skip_while(|c| c.is_ascii_alphabetic()).next().is_some_and(|c| c.is_ascii_digit());
        let word = match brand {
            Some((b, name)) => format!("{name}{}", &w[b.len()..]),
            None if lower == "xhigh" => "XHigh".into(),
            None if UPPER.contains(&lower.as_str()) || short_code => w.to_uppercase(),
            None if lower.starts_with('v') && digit(&lower[1..]) => format!("V{}", &w[1..]),
            None => { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }
        };
        if let Some(last) = out.last_mut() && (last == "GPT" || last == "GLM") && digit(&word) {
            last.push('-');
            last.push_str(&word);
        } else {
            out.push(word);
        }
        i += 1;
    }
    out.join(" ") + if free { " (free)" } else { "" }
}

/// A model switch said as 0.1.181 says it, for recordings made before: "model: claude-fable-5-2 at high for the rest of
/// the session (…)" is "model: Fable 5.2 (high) from here on (…)".
pub fn model_notice(text: &str) -> Option<String> {
    let rest = text.strip_prefix("model: ")?;
    let (model, after) = rest.split_once(" at ")?;
    let (effort, tail) = after.split_once(" for the rest of the session").or_else(|| after.split_once(": "))?;
    let tail = tail.trim_start_matches(':').trim();
    Some(format!("model: {} ({effort}){}{}", model_short(model), if after.contains(" for the rest of the session") { " from here on" } else { ":" },
        if tail.is_empty() { String::new() } else { format!(" {tail}") }))
}

/// A /model row's label by name: "deepseek-v4.1-flash-1017 (fast)" is "DeepSeek V4.1 Flash 1017 (fast)"; a label that is
/// already a name ("Opus 5.5", "Gemini 4 Argon (no thinking)") stays (design review 7: the desktop's picker named them,
/// the terminal's showed ids).
pub fn pretty_label(label: &str) -> String {
    let (name, rest) = crate::models::label_tail(label).unwrap_or((label, ""));
    if name.contains(' ') {
        // normalize "SWE-2.1 Medium" -> "SWE 2.1 Medium" so /model picker matches session header (pretty_model)
        let norm = if name.starts_with("SWE-") && name.as_bytes().get(4).is_some_and(u8::is_ascii_digit) {
            format!("SWE {}", &name[4..])
        } else {
            name.to_string()
        };
        return if rest.is_empty() { norm } else { format!("{norm} ({rest})") };
    }
    let n = pretty_model(name);
    if rest.is_empty() { n } else { format!("{n} ({rest})") }
}

/// "$ per M in / cached / out" said evenly, as the desktop's picker: "0.017 / 0.0017 / 0.068" for "0.0169 / 0.00169 /
/// 0.0677", "free" for "0 / – / 0" (nothing in or out); "–" (a cached price not listed) stays. A pair "in / out" too.
pub fn even_price(p: &str) -> String {
    // the lowest of several providers' ("from 0.03 / – / 0.06"): never "free", whatever the numbers
    if let Some(low) = p.strip_prefix(crate::models::FROM) {
        return format!("{}{}", crate::models::FROM, even_price(low).replace("free", "0"));
    }
    let parts: Vec<&str> = p.split('/').map(str::trim).collect();
    let n: Vec<Option<f64>> = parts.iter().map(|x| x.parse::<f64>().ok()).collect();
    let (a, b, cached) = match (&n[..], &parts[..]) {
        ([Some(a), Some(b)], _) => (*a, *b, None),
        ([Some(a), c, Some(b)], [_, s, _]) if c.is_some() || *s == "–" => (*a, *b, Some(*c)),
        _ => return p.to_string(),
    };
    if a == 0.0 && b == 0.0 {
        return "free".into();
    }
    let one = |x: f64| {
        if x == 0.0 {
            "0".to_string()
        } else if x >= 1.0 {
            format!("{x:.2}").trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            let digits = (1 - x.log10().floor() as i32).max(0) as usize;
            format!("{x:.digits$}").trim_end_matches('0').trim_end_matches('.').to_string()
        }
    };
    match cached {
        None => format!("{} / {}", one(a), one(b)),
        Some(c) => format!("{} / {} / {}", one(a), c.map_or("–".into(), one), one(b)),
    }
}

/// session::CLAUDE_NOT_SIGNED_IN as the terminal says it: no Settings page, no Retry button.
const CLAUDE_NOT_SIGNED_IN: &str = "Claude Code isn't signed in. Run `claude auth login` in a terminal, then send your message again.";

/// The lane's notice at a session's start, said plainly: "lane default: opus-5-5 medium, repo profile (…)" is "started
/// on Opus 5.5 (medium), repo profile (…)" (it read as a debug line at the top of every recording, design review 5).
/// Recordings before 0.3.7 joined its parts with " · ".
pub fn lane_notice(text: &str) -> Option<String> {
    let rest = text.strip_prefix("lane ")?.split_once(": ")?.1;
    let (model_effort, profile) = rest.split_once(" · ").or_else(|| rest.split_once(", ")).unwrap_or((rest, ""));
    let (model, effort) = model_effort.rsplit_once(' ').unwrap_or((model_effort, ""));
    Some(format!("started on {}{}{}", model_short(model), if effort.is_empty() { String::new() } else { format!(" ({effort})") },
        if profile.is_empty() { String::new() } else { format!(", {}", profile.replace(" · ", ", ")) }))
}

/// Files the agent touched, most recent first: tool paths plus file-looking words in shell commands.
/// Files the agent wrote with an edit tool (Write, Edit, MultiEdit, NotebookEdit; the own loop's write and edit), newest
/// first. Commands are not parsed for paths: that counted grep patterns and scratch files as files.
pub fn files_touched(s: &Session) -> Vec<String> {
    const EDITS: [&str; 6] = ["Write", "Edit", "MultiEdit", "NotebookEdit", "write", "edit"];
    let mut out: Vec<String> = Vec::new();
    for b in s.blocks.iter().rev() {
        let Block::Tool(t) = b else { continue };
        let p = tool_arg(t, "path");
        if EDITS.contains(&t.name.as_str()) && !p.is_empty() {
            let f = rel(s, p);
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    out
}

fn rel(s: &Session, p: &str) -> String {
    rel_to(&s.cwd, p)
}

/// A file a tool named (absolute, or under `cwd`) as git names it: from the repository's root, with `/`, so one file is
/// one file beside git's list from a subfolder or on Windows (the exit's recap counted it twice, design review 13).
/// Outside a repository, as `rel`: from `cwd`.
pub fn repo_path(cwd: &str, path: &str) -> String {
    let slashes = |p: String| if cfg!(windows) { p.replace('\\', "/") } else { p };
    // (a folder of another computer's, as its own system writes it: far/term.rs)
    if !cwd.is_empty() && !std::path::Path::new(cwd).is_dir() {
        let same = |p: &str| if cwd.contains('\\') { p.replace('\\', "/") } else { p.to_string() };
        return rel_to(&same(cwd), &same(path));
    }
    let joined = std::path::Path::new(cwd).join(path);
    let full = slashes(std::fs::canonicalize(&joined).unwrap_or_else(|_| joined.clone()).to_string_lossy().into_owned());
    match repo_root(cwd) {
        Some(root) => full.strip_prefix(&root).and_then(|r| r.strip_prefix('/')).map_or(full.clone(), str::to_string),
        None => slashes(rel_to(cwd, &joined.to_string_lossy())),
    }
}

fn rel_to(cwd: &str, p: &str) -> String {
    // (at a folder's end only: "/a/b" is no part of "/a/bc/d")
    p.strip_prefix(cwd).filter(|r| !cwd.is_empty() && (r.is_empty() || r.starts_with(['/', '\\']) || cwd.ends_with(['/', '\\']))).map(|r| r.trim_start_matches(['/', '\\'])).unwrap_or(p).to_string()
}

/// Where a changed file is on disk: its path starts at the repository's root, not at the folder tazuna was started in.
pub fn changed_at(path: &str) -> std::path::PathBuf {
    let cwd = std::env::current_dir().unwrap_or_default();
    repo_root(&cwd.to_string_lossy()).map_or(cwd, std::path::PathBuf::from).join(path)
}

/// The repository root above `cwd` (git rev-parse --show-toplevel, canonical, with `/`), asked once per folder.
pub fn repo_root(cwd: &str) -> Option<String> {
    static KEPT: std::sync::Mutex<Vec<(String, Option<String>)>> = std::sync::Mutex::new(Vec::new());
    let mut kept = KEPT.lock().ok()?;
    if let Some((_, root)) = kept.iter().find(|(c, _)| c == cwd) {
        return root.clone();
    }
    let dir = if cwd.is_empty() { std::env::current_dir().ok()? } else { std::path::PathBuf::from(cwd) };
    let root = std::process::Command::new("git").args(["rev-parse", "--show-toplevel"]).current_dir(&dir).output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|r| !r.is_empty())
        .map(|r| std::fs::canonicalize(&r).map_or(r, |p| p.to_string_lossy().into_owned())).map(|r| if cfg!(windows) { r.replace('\\', "/") } else { r });
    kept.push((cwd.to_string(), root.clone()));
    root
}

pub fn tool_summary(t: &Tool, s: &Session) -> String {
    let i = &t.input;
    let arg = |k: &str| tool_arg(t, k);
    match short_name(&t.name) {
        _ if i.is_null() => "…".to_string(), // input is still streaming
        "bash" => match command_lines(t, s).split_first() {
            Some((first, rest)) if !rest.is_empty() => format!("{first} … +{}", lines_n(rest.len())),
            first => first.map_or(String::new(), |(l, _)| l.to_string()),
        },
        "read" | "write" | "edit" => rel(s, arg("path")),
        "Grep" | "Glob" => format!("{} {}", arg("pattern"), rel(s, arg("path"))).trim().to_string(),
        // a subagent: who and what for; its prompt shows when the call is opened
        "agent" => i["description"].as_str().unwrap_or_default().to_string(),
        "helper" => format!("{}: {}", i["role"].as_str().or(i["to"].as_str()).unwrap_or("worker"), crate::team::plain(i["description"].as_str().unwrap_or_default())),
        // what changed of the plan, in its own words where it is short
        "plan" => plan_said(i),
        "Agent" | "Task" => format!("{}: {}", i["subagent_type"].as_str().unwrap_or("agent"), crate::team::plain(i["description"].as_str().unwrap_or_default())),
        "WebSearch" | "ToolSearch" | "search" => i["query"].as_str().unwrap_or_default().to_string(),
        "fetch" | "WebFetch" => fetch_label(t),
        "Skill" => i["skill"].as_str().or(i["name"].as_str()).unwrap_or_default().to_string(),
        "earlier" => earlier_label(t, s),
        "browser" => crate::browse::label(i),
        "hear" => hear_label(t, s),
        "see" => rel(s, tool_arg(t, "path").trim_start_matches('@')),
        "make" => i["title"].as_str().filter(|x| !x.is_empty()).or(i["prompt"].as_str()).unwrap_or("pictures").to_string(),
        _ => i.to_string(),
    }
}

/// A command's lines, without its `cd <the project's folder> &&` (`strip_cd`).
fn command_lines<'a>(t: &'a Tool, s: &Session) -> Vec<&'a str> {
    strip_cd(tool_arg(t, "command").trim(), &s.cwd).lines().collect()
}

/// A command without a leading `cd <the project's folder> &&`: models put it before most commands, and the folder is where
/// they run anyway. The window drops it from its step titles (desktop lib/steps.ts `stripCd`); the terminal showed it on
/// every row, half the line at 80 columns (design reviews 15 and 16). A cd anywhere else stays in the command.
pub fn strip_cd<'a>(cmd: &'a str, cwd: &str) -> &'a str {
    let Some(rest) = cmd.trim_start().strip_prefix("cd ").map(str::trim_start) else { return cmd };
    let quoted = |q: char| rest.strip_prefix(q).and_then(|r| r.split_once(q));
    let (dir, after) = match quoted('"').or_else(|| quoted('\'')) {
        Some(x) => x,
        None if rest.starts_with(['"', '\'']) => return cmd,
        None => rest.split_at(rest.find(char::is_whitespace).unwrap_or(rest.len())),
    };
    let Some(after) = after.trim_start().strip_prefix("&&") else { return cmd };
    // macOS gives /tmp as /private/tmp in one place and not the other
    let norm = |p: &str| p.trim_end_matches('/').trim_start_matches("/private").to_string();
    if dir == "." || (!cwd.is_empty() && norm(dir) == norm(cwd)) { after.trim_start() } else { cmd }
}

/// A command as itself, to tell one run again from another command: without its `cd <project> &&`, what only trims its output
/// ("2>&1", "| tail -15") and a program's version digits ("python -m pytest" and "python3 -m pytest").
pub fn run_key(t: &Tool, cwd: &str) -> String {
    let c = strip_cd(tool_arg(t, "command"), cwd).replace(" 2>&1", "");
    let c = match c.rsplit_once('|') { Some((head, tail)) if ["tail", "head"].contains(&tail.trim_start().split(' ').next().unwrap_or("")) => head, _ => &c };
    let mut w = c.split_whitespace();
    // a program's version ("python3"), not what a variable is set to or a script's own number: `SEED=1 cargo test` failed,
    // `SEED=2 cargo test` passed, and one row said they had (review 55)
    let first = w.next().unwrap_or_default();
    let first = if first.contains(['=', '/']) { first } else { first.trim_end_matches(|ch: char| ch.is_ascii_digit() || ch == '.') };
    w.fold(first.to_string(), |a, b| a + " " + b)
}

/// A fetch call as its page's title (from the result's first line) or the URL's host and path, not the URL in full
/// (a user found the raw `{"url":...}` rows hard to read, 2026-11-05).
pub fn fetch_label(t: &Tool) -> String {
    let url = t.input["url"].as_str().unwrap_or_default();
    let title = t.result.as_deref().and_then(|r| r.lines().next()).and_then(|l| l.split_once(" titled \"").or_else(|| l.split_once(" · \""))).and_then(|(_, r)| r.split_once("\", HTTP")).map(|(t, _)| t.to_string());
    // (who read it, where that was not tazuna: its address went there, firecrawl.rs)
    let by = if t.result.as_deref().and_then(|r| r.lines().next()).is_some_and(|l| l.starts_with("[fetched ") && l.contains(", HTTP 200 through Firecrawl, as ")) { " (through Firecrawl)" } else { "" };
    title.unwrap_or_else(|| {
        let bare = url.split_once("://").map_or(url, |(_, r)| r);
        let bare = bare.split(['?', '#']).next().unwrap_or(bare).trim_end_matches('/');
        bare.chars().take(80).collect()
    }) + by
}

/// A recording that was listened to: its file, or that it is the page's, the part, and how long it is (src/hear.rs says it).
fn hear_label(t: &Tool, s: &Session) -> String {
    let path = tool_arg(t, "path");
    let what = if crate::browse::is_recorded(path) { "the page's recording".to_string() } else { rel(s, path) };
    let secs = |k: &str| t.input[k].as_f64().map(|n| format!("{n}"));
    let part = match (secs("from"), secs("to")) { (None, None) => String::new(), (a, None) => format!(" from {} s", a.unwrap_or_default()), (a, Some(b)) => format!(" {} to {b} s", a.unwrap_or("0".into())) };
    let long = t.result.as_deref().and_then(|r| r.lines().find_map(|l| l.strip_prefix("Measured: "))).and_then(|m| m.split(", ").next()).filter(|m| m.starts_with(|c: char| c.is_ascii_digit()));
    format!("{what}{part}{}", long.map_or(String::new(), |l| format!(", {l}")))
}

/// A look at earlier conversations: the words searched for, or the conversation read by its title (a search before it in this
/// one named it, or the user's message did) and the message, not the code the tool calls it by. The window says the same
/// (desktop lib/earlier.ts).
fn earlier_label(t: &Tool, s: &Session) -> String {
    let i = &t.input;
    let said = |k: &str| i[k].as_str().map(str::trim).filter(|x| !x.is_empty());
    let message = i["message"].as_u64().map(|n| n.to_string()).or(said("message").map(String::from)).map(|n| format!("message {n}"));
    let title = said("conversation").map(|c| c.trim_start_matches("chat ").trim_matches(['[', ']']).to_ascii_lowercase()).map(|c| {
        let named = format!("[{c}] “");
        s.blocks.iter().find_map(|b| match b {
            Block::Tool(x) => x.result.as_deref()?.split_once(&named)?.1.split_once('”').map(|(title, _)| title.to_string()),
            Block::Earlier(r) => r.chats.iter().find(|x| x.handle == c).map(|x| x.title.clone()),
            _ => None,
        }).map_or("an earlier conversation".to_string(), |title| format!("“{title}”"))
    });
    match (title, message) {
        (Some(t), None) if let Some(q) = said("query") => format!("{q} in {t}"),
        (Some(t), Some(m)) => format!("{t}, {m}"),
        (Some(x), None) | (None, Some(x)) => x,
        (None, None) => said("query").unwrap_or("the latest").to_string(),
    }
}

/// A closed line of tazuna's own shows this many characters; opened, all of it.
const NOTICE_CHARS: usize = 160;
/// A notice this long (four or five rows) is shown whole; a longer one its first half until it is opened.
const NOTICE_WHOLE: usize = 400;

/// A closed call's summary is cut to this many characters (about two rows); opened, it shows whole.
const SUMMARY_CHARS: usize = 160;

// ---------------------------------------------------------------- transcript

/// How a design wants the shared transcript drawn.
pub struct Opts {
    /// Collapse runs of finished tool calls into one line (unless expanded).
    pub group_tools: bool,
    /// Show how long each tool took.
    pub durations: bool,
}

type Prefixed = (Line<'static>, Vec<Span<'static>>);

/// The bar down the side of what is set apart: your message, a quote, a tool's output. One glyph for the three; the
/// output's was the box-drawing line (design review 11).
const BAR: &str = "▎ ";

const PROMPT_LINES: usize = 8;
/// Of those, the ones from its end.
const PROMPT_END: usize = 2;
/// A folded message's rows at most: a longer line is cut at a row's end. A paste of one 1 MiB line was kept whole, 14,000
/// rows cached and copied into each frame (the UI at 67 MiB after sending it with the box's rows fixed, PC benchmark).
const PROMPT_ROWS: usize = 24;
const TOOL_LINES: usize = 10;

/// A transcript as drawn: the rows of what can no longer change, kept from frame to frame, then this frame's own.
#[derive(Default)]
pub struct Rows {
    kept: std::rc::Rc<Settled>,
    lines: Vec<Line<'static>>,
    /// The block each of `lines` belongs to (None: the gap between blocks).
    owners: Vec<Option<usize>>,
    /// How many rows the newest block takes and how many rows under it are not its own (the working row), for the effect
    /// that fades a new block in.
    last: (usize, usize),
    /// The rows under the mouse, by owner, and their shade: a click opens or closes them.
    shade: Option<(usize, Color)>,
}

impl Rows {
    pub fn len(&self) -> usize {
        self.kept.lines.len() + self.lines.len()
    }

    /// The block row `i` belongs to.
    pub fn owner(&self, i: usize) -> Option<usize> {
        self.kept.owners.get(i).or_else(|| self.owners.get(i - self.kept.owners.len())).copied().flatten()
    }

    /// The first row of `range` whose owner is what `f` asks for.
    pub fn find(&self, mut range: std::ops::Range<usize>, f: impl Fn(Option<usize>) -> bool) -> Option<usize> {
        range.find(|&i| f(self.owner(i)))
    }

    fn line(&self, i: usize) -> Line<'static> {
        let mut l = self.kept.lines.get(i).unwrap_or_else(|| &self.lines[i - self.kept.lines.len()]).clone();
        if let Some((_, shade)) = self.shade.filter(|(o, _)| self.owner(i) == Some(*o)) {
            l.style = l.style.bg(shade);
        }
        l
    }

    fn gap(&mut self, more: impl IntoIterator<Item = Line<'static>>) {
        self.lines.push(Line::default());
        self.lines.extend(more);
        self.owners.resize(self.lines.len(), None);
    }
}

/// The rows of the transcript's start, up to the first block that may still change them: item by item (a block, or a run of
/// steps), with what they were made of. Every frame built all of them again, 25 times a second while a reply streamed: a
/// quarter of a processor core at 150 messages, two thirds at 600 (Sign-off, 2026-12-23).
#[derive(Default)]
struct Settled {
    of: (u64, usize, [bool; 6]),
    theme: Option<Theme>,
    cwd: String,
    profile: String,
    open: std::collections::HashSet<usize>,
    check_at: Option<usize>,
    /// The conversation's figures an opened "Done" shows (0: none is open).
    sums: u64,
    items: Vec<Item>,
    lines: Vec<Line<'static>>,
    owners: Vec<Option<usize>>,
}

struct Item {
    /// The block after it.
    end: usize,
    /// Its first row.
    row: usize,
    run: bool,
    /// What comes later in its message changes it (`waits`).
    waits: bool,
}

thread_local! { static SETTLED: std::cell::RefCell<std::rc::Rc<Settled>> = std::cell::RefCell::default(); }

/// Nothing but a change of the block itself changes it from here on: it doesn't stream, run, or count down.
fn at_rest(b: &Block) -> bool {
    match b {
        Block::Text { live, .. } | Block::Thinking { live, .. } => !live,
        Block::Tool(t) => !t.open(),
        Block::Verify(x) => x.ok.is_some(),
        Block::Retry(r) => r.next_ms.is_none(),
        Block::Prompt(_) | Block::Done(_) | Block::Notice { .. } | Block::News(_) | Block::Earlier(_) => true,
    }
}

/// What comes after it in its message changes how it is drawn: a later check folds a check, a notice hides a chat's hand-off.
fn waits(b: &Block) -> bool {
    match b {
        Block::Verify(_) => true,
        Block::Text { text, .. } => crate::session::may_hand_off(text, false),
        _ => false,
    }
}

impl Settled {
    /// The items from the first that says yes on go.
    fn cut(&mut self, f: impl FnMut(&Item) -> bool) {
        if let Some(k) = self.items.iter().position(f) {
            self.lines.truncate(self.items[k].row);
            self.owners.truncate(self.items[k].row);
            self.items.truncate(k);
        }
    }

    /// Drops the rows that are no longer what a fresh render makes, then adds those of the items that have settled since.
    fn follow(&mut self, s: &Session, v: &View, th: &Theme, o: &Opts, width: usize, whole: &Whole) {
        let blocks = &s.blocks;
        let light = LIGHT_ON.load(std::sync::atomic::Ordering::Relaxed);
        let of = (blocks.id, width, [light, o.group_tools, o.durations, v.expand_all, v.live, free_now(s)]);
        // (asked first: what changed counts from this frame on, whichever rows are kept)
        let changed = blocks.take_drawn();
        if self.of != of || self.theme.as_ref() != Some(th) || self.cwd != s.cwd || self.profile != s.profile {
            *self = Settled { of, theme: Some(th.clone()), cwd: s.cwd.clone(), profile: s.profile.clone(), ..Default::default() };
        }
        // (a run's rows go on with what is beside it)
        self.cut(|x| x.end > changed || x.end >= blocks.len() || x.end == changed && x.run && foldable(&blocks[x.end]));
        let message = blocks[..changed].iter().rposition(|b| matches!(b, Block::Prompt(_))).unwrap_or(0);
        self.cut(|x| x.waits && x.end > message);
        if self.open != v.open {
            let first = self.open.symmetric_difference(&v.open).map(|i| if *i >= RUN_ROW { i - RUN_ROW } else { *i }).min();
            self.cut(|x| first.is_some_and(|i| x.end > i));
            self.open = v.open.clone();
        }
        if self.check_at != s.check_at {
            let first = self.check_at.into_iter().chain(s.check_at).min();
            self.cut(|x| first.is_some_and(|i| x.end > i));
            self.check_at = s.check_at;
        }
        let opened = if v.expand_all { Some(0) } else { v.open.iter().filter(|i| matches!(blocks.get(**i), Some(Block::Done(_)))).min().copied() };
        let sums = opened.map_or(0, |_| {
            use std::hash::{Hash, Hasher};
            let (files, speed) = whole.get(s, v);
            let mut h = std::hash::DefaultHasher::new();
            (files, s.calls_sum(), [speed.0, speed.1, speed.2].map(|x| x.map(f64::to_bits))).hash(&mut h);
            h.finish().max(1)
        });
        if self.sums != sums {
            self.cut(|x| opened.is_some_and(|i| x.end > i));
            self.sums = sums;
        }
        let was = self.items.last().map_or(0, |x| x.end);
        let mut i = was;
        while i < blocks.len() {
            let (end, run) = item_end(s, v, o, i);
            let waiting = blocks[i..end].iter().any(waits);
            if end >= blocks.len() || !blocks[i..end].iter().all(at_rest) || waiting && !blocks[end..].iter().any(|b| matches!(b, Block::Prompt(_))) {
                break;
            }
            self.items.push(Item { end, row: self.lines.len(), run, waits: waiting });
            item_rows(i, end, run, s, v, th, o, width, whole, &mut self.lines, &mut self.owners);
            i = end;
        }
        // their rows are here now
        KEPT_ROWS.with_borrow_mut(|k| k.rows.iter_mut().take(i).skip(was).for_each(|r| *r = None));
    }
}

/// The conversation's figures so far, which an opened "Done" shows: worked out once a frame, and only when one is open. Each
/// closed one added them up again, over all calls (Sign-off, 2026-12-23).
#[derive(Default)]
struct Whole(std::cell::OnceCell<(usize, (Option<f64>, Option<f64>, Option<f64>))>);

impl Whole {
    /// The files changed, and the speed of the calls (`session::speed`).
    fn get(&self, s: &Session, v: &View) -> (usize, (Option<f64>, Option<f64>, Option<f64>)) {
        // the repo's changes when there are any (git); else the files an edit tool wrote: a path guessed from a command
        // line counted grep patterns and /tmp scripts as files (2026-11-04)
        *self.0.get_or_init(|| (if v.changed.is_empty() { files_touched(s).len() } else { v.changed.len() }, crate::session::speed(&s.calls)))
    }
}

/// The model picked now costs nothing.
fn free_now(s: &Session) -> bool {
    s.price_m == Some((0.0, 0.0, 0.0)) && s.unpriced_plan_now().is_none()
}

/// Where the item at block `i` ends, and whether it is a run of steps: those collapse into one line in grouped designs.
fn item_end(s: &Session, v: &View, o: &Opts, i: usize) -> (usize, bool) {
    let run = o.group_tools && !v.expand_all && foldable(&s.blocks[i]);
    (if run { run_end(&s.blocks, i) } else { i + 1 }, run)
}

/// The router's line at a session's start ("lane default: opus-5-6 low, lean profile (…)").
fn lane_note(b: &Block) -> bool {
    matches!(b, Block::Notice { text, .. } if text.starts_with("lane "))
}

/// The rows of the item of blocks `i..end`, with the gap over it; returns how many are its own (none: nor a gap).
#[allow(clippy::too_many_arguments)]
fn item_rows(i: usize, end: usize, run: bool, s: &Session, v: &View, th: &Theme, o: &Opts, width: usize, whole: &Whole, lines: &mut Vec<Line<'static>>, owners: &mut Vec<Option<usize>>) -> usize {
    let b = &s.blocks[i];
    let wrapped = |body: Vec<Prefixed>| body.into_iter().flat_map(|(l, cont)| wrap(l, width.max(10), &cont)).collect::<Vec<_>>();
    // the router's line of a session's start: the welcome says its facts, the header its model. It stood over the first
    // message of every conversation as two rows of tazuna's own business ("started on …, lean profile (…)", review 55)
    if lane_note(b) && !v.expand_all {
        return 0;
    }
    // (a hidden note above is nothing to keep a gap to)
    let above = i > 0 && (v.expand_all || !s.blocks[..i].iter().all(lane_note));
    if run {
        let rows = steps::rows(i, &s.blocks[i..end], s, v, th, o, whole, width);
        if above && !rows.is_empty() {
            lines.push(Line::default());
            owners.push(None);
        }
        let before = lines.len();
        for (row, owner) in rows {
            lines.extend(wrapped(vec![row]));
            owners.resize(lines.len(), Some(owner));
        }
        return lines.len() - before;
    }
    let open = v.expand_all || v.open.contains(&i);
    let after_tool = i > 0 && matches!((&s.blocks[i - 1], b), (Block::Tool(_), Block::Tool(_))) || matches!(b, Block::Done(d) if d.made);
    if above && !after_tool {
        lines.push(Line::default());
        owners.push(None);
    }
    let before = lines.len();
    let rows = || wrapped(block_lines(b, i, s, v, th, o, open, width, whole));
    match steady(b, i, s, v, open) {
        Some(key) => lines.extend(kept_rows(i, key, th, width, s.blocks.len(), rows)),
        None => lines.extend(rows()),
    }
    // your message on a band the column's width, so it stands out when you scroll back (design review 13)
    if matches!(b, Block::Prompt(_)) {
        for l in &mut lines[before..] {
            l.spans.push(Span::raw(" ".repeat(width.saturating_sub(l.width()))));
            l.style = l.style.bg(th.surface);
        }
    }
    owners.resize(lines.len(), Some(i));
    lines.len() - before
}

/// Builds the wrapped transcript.
pub fn transcript_rows(s: &Session, v: &View, th: &Theme, o: &Opts, width: usize) -> Rows {
    let mut out = Rows::default();
    let whole = Whole::default();
    // a live session before its first message opens on who and where it is, as Claude Code's does; the lane's notice
    // ("lane default: opus-5-5 medium · repo profile (…)") is in it (until 0.1.180 that debug line was the whole screen)
    // (once the lane is known, and only while nothing but notices has come)
    let fresh = v.live && s.blocks.iter().all(|b| matches!(b, Block::Notice { .. } | Block::News(_))) && s.blocks.iter().any(lane_note);
    let mut i = 0;
    if fresh {
        out.lines = welcome(s, v, th, width);
        out.owners.resize(out.lines.len(), None);
    } else {
        SETTLED.with_borrow_mut(|k| {
            if std::rc::Rc::get_mut(k).is_none() {
                *k = Default::default();
            }
            if let Some(kept) = std::rc::Rc::get_mut(k) {
                kept.follow(s, v, th, o, width, &whole);
                i = kept.items.last().map_or(0, |x| x.end);
            }
            out.kept = k.clone();
        });
        #[cfg(debug_assertions)]
        {
            let (mut at, mut lines, mut owners) = (0, vec![], vec![]);
            while at < i {
                let (end, run) = item_end(s, v, o, at);
                item_rows(at, end, run, s, v, th, o, width, &whole, &mut lines, &mut owners);
                at = end;
            }
            assert!(at == i && lines == out.kept.lines && owners == out.kept.owners, "kept rows differ from a fresh render's");
        }
    }
    while i < s.blocks.len() {
        if fresh && lane_note(&s.blocks[i]) {
            i += 1;
            continue;
        }
        let (end, run) = item_end(s, v, o, i);
        out.last.0 = item_rows(i, end, run, s, v, th, o, width, &whole, &mut out.lines, &mut out.owners);
        i = end;
    }
    // the block under the mouse is shaded: a click opens or closes it. Your message is on the surface already: a step
    // past it, so a folded long one shows it opens (design review 13)
    out.shade = v.hover.filter(|o| *o < TASK_ROW).map(|o| (o, if matches!(s.blocks.get(o), Some(Block::Prompt(_))) { th.field } else { th.surface }));
    // the run at work, at the live end: rows of no block, so a new block's fade leaves them be (design review 13)
    let before = out.lines.len();
    if (working(s, v) || s.paused.is_some()) && out.len() > 0 {
        out.gap(wrap(working_row(s, v, th), width.max(10), &[Span::raw("   ")]));
    }
    // messages typed during the run wait under it, dim, until they go: they were drawn as sent, amid its retries (design
    // review 14)
    for (i, q) in s.queued.iter().enumerate() {
        let more = if q.trim_end().contains('\n') { " …" } else { "" };
        let first = ellipsis(q.lines().next().unwrap_or_default(), width.saturating_sub(4 + more.len()));
        let mut rows = vec![Line::from(vec![Span::styled(BAR, st(th.faint)), Span::styled(format!("{first}{more}"), st(th.dim))])];
        // the agent takes what waits at its next step, where it can still change what it does (claude; the own loop since
        // 0.17.1), and tazuna after the tests
        let n = s.queued.len();
        let who = if s.on_claude() { "Claude" } else { "the model" };
        let when = match (s.activity != Activity::Verifying, n) {
            // held until the plan has room again: the row above says when
            _ if s.paused.is_some() && n == 1 => "queued, goes then".to_string(),
            _ if s.paused.is_some() => format!("{n} queued, they go then"),
            (true, 1) => format!("queued, {who} reads it after this step"),
            (true, _) => format!("{n} queued, {who} reads them after this step"),
            (_, 1) => "queued, goes after this reply".to_string(),
            _ => format!("{n} queued, they go after this reply"),
        };
        // (said once, under the last, without the bar: beside it, it read as one more line you had typed, review 48)
        if i + 1 == n {
            rows.push(Line::from(vec![Span::raw("  "), Span::styled(when, st(th.faint).add_modifier(Modifier::ITALIC))]));
        }
        out.gap(rows);
    }
    if let Some(t) = asked_elsewhere(s, v) {
        let rows = if o.group_tools { steps::question(&t, s, v, th, o, width) } else { tool_lines(&t, s, v, th, o, true, true, width) };
        out.gap(rows.into_iter().flat_map(|(l, cont)| wrap(l, width.max(10), &cont)));
    }
    out.last.1 = out.lines.len() - before;
    let mut footer = background_lines(s, v, th, width);
    footer.extend(plan_lines(s, v, th, width));
    if !footer.is_empty() {
        out.last.0 = 0; // the newest block is no longer the bottom rows: no effect on them
        for (line, owner) in footer {
            out.lines.push(line);
            out.owners.push(owner);
        }
    }
    out
}

/// The same as whole lines: them, the newest block's rows and those under it, and the block each belongs to.
#[cfg(test)]
pub fn transcript(s: &Session, v: &View, th: &Theme, o: &Opts, width: usize) -> (Vec<Line<'static>>, (usize, usize), Vec<Option<usize>>) {
    let r = transcript_rows(s, v, th, o, width);
    ((0..r.len()).map(|i| r.line(i)).collect(), r.last, (0..r.len()).map(|i| r.owner(i)).collect())
}

/// The call the question is about, where no step here is that call: an agent asks for one of its own. Its step is drawn at
/// the end of this conversation, so that what the question's box has no room for can be read here too.
fn asked_elsewhere(s: &Session, v: &View) -> Option<Tool> {
    let (name, input) = s.asked.front().filter(|_| v.asking.is_some())?;
    let here = s.asked_call().is_some_and(|i| matches!(&s.blocks[i], Block::Tool(x) if x.name == *name && x.input == *input));
    // (Firecrawl's notice is about the page or the search that is at work, no call of its own)
    (!here && !matches!(name.as_str(), "ExitPlanMode" | "AskUserQuestion" | crate::firecrawl::TOOL | crate::make::TOOL)).then(|| Tool {
        id: String::new(), name: name.clone(), input: input.clone(), result: None, error: false, started_ms: v.clock_ms, done_ms: None, sub: None, at: None, tests: None, word: None, lines: None,
    })
}

/// A folded run's row that stands for several calls (zen: the files read, a command that ran again) is owned by `RUN_ROW +
/// the first of them`: a click there shows them under it, or folds them again. One that stands for one call is that call's.
pub const RUN_ROW: usize = usize::MAX / 2;

/// A block a run folds into one line with the ones beside it.
fn foldable(b: &Block) -> bool {
    matches!(b, Block::Tool(_) | Block::Thinking { .. })
}

/// Where the run of steps that starts at block `i` ends.
fn run_end(blocks: &[Block], i: usize) -> usize {
    i + blocks[i..].iter().take_while(|b| foldable(b)).count()
}

/// A click on the transcript's row of `row` (a block, or a folded run's row of several) opens it, or closes it again. The
/// line clicked stays where it is.
pub fn toggle(s: &Session, v: &mut View, row: usize) {
    HOLD.set(true);
    let calls = match row.checked_sub(RUN_ROW).filter(|i| *i < s.blocks.len()) {
        Some(i) => steps::calls_of(i, s, v),
        None => vec![],
    };
    // (its own steps opened under it fold with it)
    if v.open.contains(&row) || calls.iter().any(|k| v.open.contains(k)) {
        v.open.retain(|k| *k != row && !calls.contains(k));
    } else {
        v.open.insert(row);
    }
}

/// The rows of the blocks that no longer change (a finished reply, your message), kept from frame to frame. Every frame
/// parsed and wrapped the whole conversation's markdown again: 1.9 ms a frame at 60 turns, so the UI's CPU while a reply
/// streamed grew with the conversation (0.4.10's profile). Each entry holds what its rows are made of; the theme and the
/// width are the whole cache's.
#[derive(Default)]
struct Kept {
    theme: Option<Theme>,
    light: bool,
    width: usize,
    rows: Vec<Option<(u8, String, Vec<Line<'static>>)>>,
}

thread_local! { static KEPT_ROWS: std::cell::RefCell<Kept> = std::cell::RefCell::default(); }

/// What a block's rows are made of when they stay put: flags for what changes them, and its words. None for a block that
/// changes as it is drawn (a live reply, a tool, a spinner) or reads the clock or the session around it.
fn steady<'a>(b: &'a Block, i: usize, s: &Session, v: &View, open: bool) -> Option<(u8, &'a str)> {
    match b {
        Block::Text { text, live: false } => Some((1 | (open as u8) << 1 | (s.check_split(i).is_some() as u8) << 2 | (s.hidden(i) as u8) << 3, text.as_str())),
        Block::Prompt(p) => Some((16 | (open as u8) << 1 | (v.live as u8) << 2, p.as_str())),
        _ => None,
    }
}

/// Block `i`'s rows from the cache when they are made of the same things, else `make`'s, kept for the next frame.
fn kept_rows(i: usize, (flags, words): (u8, &str), th: &Theme, width: usize, blocks: usize, make: impl FnOnce() -> Vec<Line<'static>>) -> Vec<Line<'static>> {
    KEPT_ROWS.with_borrow_mut(|k| {
        let light = LIGHT_ON.load(std::sync::atomic::Ordering::Relaxed);
        if k.theme.as_ref() != Some(th) || k.light != light || k.width != width {
            *k = Kept { theme: Some(th.clone()), light, width, rows: Vec::new() };
        }
        k.rows.resize_with(blocks, || None);
        if let Some((f, w, rows)) = &k.rows[i] && *f == flags && w == words {
            return rows.clone();
        }
        let rows = make();
        k.rows[i] = Some((flags, words.to_string(), rows.clone()));
        rows
    })
}

/// A run is at work and nothing else speaks for it (a question and a retry's wait have words of their own): the working row
/// shows, and zen's status says it in short. Through a provider's keep-alives too: the row and its clock went away after
/// 30 s of them, just when the time began to matter (review 43).
pub fn working(s: &Session, v: &View) -> bool {
    v.live && v.asking.is_none() && !s.on.as_ref().is_some_and(|o| o.off.is_some()) && s.retry_in(v.clock_ms).is_none()
        && matches!(s.activity, Activity::Starting | Activity::Waiting | Activity::Thinking | Activity::Writing | Activity::Tool | Activity::Verifying)
}

/// The working row: the pulsing Ai spinner, "Working" with one cell lit in the accent, then the time, output so far
/// and current step. Zero generic system-font kanji inline.
fn working_row(s: &Session, v: &View, th: &Theme) -> Line<'static> {
    if let Some((window, until, _)) = &s.paused {
        let facts = [format!("goes on {}", crate::pause::when(*until)), "/pause-at-limit skip: now".into()];
        return Line::from(vec![Span::styled(whole(&format!("Paused at 99% of the {window}")), st(th.warn).add_modifier(Modifier::BOLD)),
            Span::styled(format!("  {}", facts.iter().map(|f| whole(f)).collect::<Vec<_>>().join("\u{a0}\u{a0} ")), st(th.faint))]);
    }
    const WORD: &str = "Working";
    let frame = (v.clock_ms / 80.0) as usize;
    let pulse = 0.5 + 0.5 * (frame as f64 / 20.0 * std::f64::consts::TAU).cos();
    let mut spans = vec![Span::styled(spinner(v.clock_ms), st(lerp(lerp(th.accent, th.bg, 0.35), th.accent, pulse)).add_modifier(Modifier::BOLD)), Span::raw(" ")];
    let lit = frame % (WORD.len() + 5);
    spans.extend(WORD.chars().enumerate().map(|(i, c)| Span::styled(c.to_string(), st(if i == lit { th.accent } else { th.dim }).add_modifier(Modifier::BOLD))));
    let mut facts = vec![wait_str(s.working_for(v.clock_ms) / 1000.0)];
    if s.run_output() > 0 {
        facts.push(format!("↓ {} tokens", human(s.run_output())));
    }
    facts.extend(doing(s).map(String::from));
    // a call held open with nothing coming: how long, from half a minute on
    if let Some(secs) = s.silent_for(v.clock_ms) {
        facts.push(format!("no output for {}", wait_str(secs.floor())));
    }
    // each fact whole, the gap held to the one before it: the row breaks between facts at 60 columns
    spans.push(Span::styled(format!("  {}", facts.iter().map(|f| whole(f)).collect::<Vec<_>>().join("\u{a0}\u{a0} ")), st(th.faint)));
    Line::from(spans)
}

/// What the run does now, in a word or two. A step at work has its row right above ("⠋ running  make all"): saying it again
/// here showed one command twice, with two spinners beside it (review 55).
fn doing(s: &Session) -> Option<&'static str> {
    Some(match s.activity {
        Activity::Verifying => "running the tests",
        // claude's or the own loop's summary call: no output streams while it runs (a minute on a 900k context)
        _ if s.compacting.is_some() => "compacting the conversation",
        _ if !s.open_calls().is_empty() => return None,
        Activity::Writing => "writing",
        _ if s.waiting_note.is_some() => "waiting for the provider",
        _ => "thinking",
    })
}

/// The rows of a running background task under the transcript are owned by `TASK_ROW + its place in View::running`, not
/// by a block: a click there opens the task.
pub const TASK_ROW: usize = usize::MAX - 64;
/// The plan's row there (team.rs): in `View::open`, its whole list stands.
pub const PLAN_ROW: usize = TASK_ROW - 1;

/// A `plan` call in a few words: "6 steps", "2 done, at 3".
fn plan_said(i: &serde_json::Value) -> String {
    let n = |k: &str| i[k].as_array().map_or(usize::from(!i[k].is_null()), Vec::len);
    let list = |k: &str| i[k].as_array().map_or(std::slice::from_ref(&i[k]), |a| &a[..]).iter().map(|x| x.to_string().trim_matches('"').to_string()).collect::<Vec<_>>().join(", ");
    let steps = |n: usize| format!("{n} step{}", if n == 1 { "" } else { "s" });
    let mut out: Vec<String> = vec![];
    if n("steps") > 0 { out.push(steps(n("steps"))) }
    if n("done") > 0 { out.push(format!("{} done", list("done"))) }
    if n("doing") > 0 { out.push(format!("at {}", list("doing"))) }
    if n("dropped") > 0 { out.push(format!("{} left out", list("dropped"))) }
    if n("add") > 0 { out.push(format!("{} more", steps(n("add")))) }
    if out.is_empty() { "looked at the plan".into() } else { out.join(", ") }
}

/// The plan under the transcript: how far, and the steps it is at; opened (a click, ctrl-p), each step on a row of its own.
fn plan_lines(s: &Session, v: &View, th: &Theme, width: usize) -> Vec<(Line<'static>, Option<usize>)> {
    let (all, over) = (s.plan.len(), s.plan.iter().filter(|p| p.over()).count());
    if s.planning() {
        return vec![(Line::default(), None), (Line::from(vec![Span::raw(" "), Span::styled("◌ ", st(th.accent)), Span::styled(ellipsis("Reading the project first, then the plan", width.saturating_sub(4)), st(th.dim))]), None)];
    }
    if all == 0 {
        return vec![];
    }
    let (open, whole) = (v.open.contains(&PLAN_ROW), over == all);
    let at: Vec<String> = s.plan.iter().filter(|p| p.status == "doing").map(|p| plain(&p.text)).collect();
    let live = !matches!(s.activity, Activity::Ready | Activity::Done);
    let (mark, ink) = if whole { ("☑", th.ok) } else if live { ("◐", th.accent) } else { ("◐", th.dim) };
    let head = if whole { format!("All {all} done") } else { format!("{over} of {all}") };
    let key = if open { "ctrl-p: close" } else { "ctrl-p: the plan" };
    let room = width.saturating_sub(head.width() + key.len() + 10);
    let now = if open || whole { String::new() } else if at.is_empty() { if live { String::new() } else { "not finished".into() } } else { ellipsis(&at.join(", "), room) };
    let gap = width.saturating_sub(4 + head.width() + now.width() + key.len() + if now.is_empty() { 0 } else { 2 }).max(2);
    let mut row = vec![Span::raw(" "), Span::styled(format!("{mark} "), st(ink)), Span::styled(head, st(th.text).add_modifier(Modifier::BOLD))];
    if !now.is_empty() {
        row.push(Span::styled(format!("  {now}"), st(th.dim)));
    }
    row.extend([Span::raw(" ".repeat(gap)), Span::styled(key, st(th.faint))]);
    let mut out = vec![(Line::default(), None), (Line::from(row), Some(PLAN_ROW))];
    if open {
        for (i, p) in s.plan.iter().enumerate() {
            let by = s.helper_at(i).map(|x| x.kind.clone()).filter(|_| p.status != "todo");
            let end = by.or_else(|| p.secs.map(|t| if t < 60.0 { format!("{t:.0}s") } else { format!("{}m {:02}s", t as u64 / 60, t as u64 % 60) })).unwrap_or_default();
            let (mark, mark_ink, ink) = match p.status {
                "done" => ("☑", th.ok, th.dim),
                "doing" => ("◐", if live { th.accent } else { th.dim }, th.text),
                "dropped" => ("–", th.faint, th.faint),
                _ => ("☐", th.faint, th.ink2),
            };
            let text = ellipsis(&plain(&p.text), width.saturating_sub(end.width() + 9));
            let gap = width.saturating_sub(5 + text.width() + end.width()).max(1);
            out.push((Line::from(vec![Span::raw("   "), Span::styled(format!("{mark} "), st(mark_ink)), Span::styled(text, st(ink)), Span::raw(" ".repeat(gap)), Span::styled(end, st(th.faint))]), Some(PLAN_ROW)));
        }
    }
    out
}

/// Under the transcript while background tasks run: a slowly pulsing line (the screen otherwise looks still while the
/// agent waits on them), then one row per task with what Claude Code shows for it: its time, and for a subagent its
/// tokens, tool calls and current step, as they come.
fn background_lines(s: &Session, v: &View, th: &Theme, width: usize) -> Vec<(Line<'static>, Option<usize>)> {
    let n = v.running.len();
    if n == 0 {
        return vec![];
    }
    let pulse = lerp(th.dim, th.accent, 0.5 + 0.5 * (v.clock_ms / 1600.0 * std::f64::consts::TAU).sin());
    let waiting = matches!(s.activity, Activity::Ready | Activity::Done);
    let head = format!("{} {}{n} {}{}", spinner(v.clock_ms), if waiting { "waiting on " } else { "" }, if v.running.iter().all(|t| t.kind == "local_agent") { "subagent" } else { "background task" }, if n == 1 { "" } else { "s" });
    let mut out = vec![(Line::default(), None), (Line::from(vec![Span::styled(head, st(pulse).add_modifier(Modifier::ITALIC)), Span::styled("  click one to open it   ctrl-b: all of them", st(th.faint))]), None)];
    let cut = |s: String| if s.width() > width { format!("{}…", s.chars().take(width.saturating_sub(1)).collect::<String>()) } else { s };
    for (i, t) in v.running.iter().enumerate().take(4) {
        let who = if !t.agent.is_empty() { t.agent.clone() } else { t.kind.trim_start_matches("local_").to_string() };
        let time = if t.secs >= 60 { format!("{}m {:02}s", t.secs / 60, t.secs % 60) } else { format!("{}s", t.secs) };
        let mut facts = vec![time];
        if t.tokens > 0 {
            facts.push(format!("{} tokens", human(t.tokens)));
        }
        if t.tools > 0 {
            facts.push(format!("{} tool call{}", t.tools, if t.tools == 1 { "" } else { "s" }));
        }
        out.push((Line::from(vec![Span::styled(cut(format!("  {who}   {}   {}", t.description, facts.join("   "))), st(th.dim))]), Some(TASK_ROW + i)));
        if !t.doing.is_empty() {
            out.push((Line::from(Span::styled(cut(format!("    └ {}", t.doing)), st(th.faint))), Some(TASK_ROW + i)));
        }
    }
    if n > 4 {
        out.push((Line::from(Span::styled(format!("  +{} more", n - 4), st(th.faint))), None));
    }
    out
}

/// A colour between `a` (t = 0) and `b` (t = 1); `b` itself when either is not RGB.
fn lerp(a: Color, b: Color, t: f64) -> Color {
    match (a, b) {
        (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) => {
            let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t.clamp(0.0, 1.0)).round() as u8;
            Color::Rgb(m(r1, r2), m(g1, g2), m(b1, b2))
        }
        _ => b,
    }
}

/// What is above the transcript's top row, said in the row over it (zen's air under the header, cockpit's box title): cut at
/// its top edge the transcript said nothing of the lines over it, so a new user did not know it scrolls (design reviews 15
/// and 16). Empty when nothing is above.
pub fn above_note(top_line: usize) -> String {
    if top_line == 0 { String::new() } else { format!("↑ {} above (wheel or PgUp)", lines_n(top_line)) }
}

/// Where the last frame's transcript stood: whose it was, its length, its place on screen, how far up it was, its first line,
/// and that line as the block it belongs to and how far into it (blocks come and fold above it, lines only under it).
#[derive(Clone, Copy)]
struct Place { of: usize, len: usize, area: Rect, scroll: usize, top: usize, at: Option<(usize, usize)> }

thread_local! {
    static PLACE: std::cell::Cell<Option<Place>> = const { std::cell::Cell::new(None) };
    /// The next frame starts with the line this one did, at the end too: a step was opened (`toggle`).
    static HOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The rows up from the end that keep what is being read where it is: scrolled up, a reply that went on ran away under the
/// reader, a paragraph each 80 ms, and a step opened at the end pushed its own line out of sight (review 39). Never past the
/// start, so that scrolling back down answers at once.
fn stay(of: usize, area: Rect, rows: &Rows, scroll: usize) -> usize {
    let (len, height) = (rows.len(), area.height as usize);
    let hold = HOLD.take();
    let clamped = |scroll: usize| if len <= height { 0 } else { scroll.min(len - height + usize::from(height > 2)) };
    let Some(was) = PLACE.get().filter(|p| p.of == of && (hold || p.scroll > 0 && scroll > 0)) else { return clamped(scroll) };
    let top = was.at.and_then(|(o, by)| {
        // a step alone, or in a row with others: zen folds what cockpit lists
        let of = |x: usize| if (RUN_ROW..TASK_ROW).contains(&x) { x - RUN_ROW } else { x };
        let first = |o: usize| rows.find(0..len, |x| x == Some(o));
        let near = |o: usize| (0..len).rev().find(|k| rows.owner(*k).is_some_and(|x| of(x) <= o));
        let from = first(o).or_else(|| first(of(o))).or_else(|| near(of(o)))?;
        let to = rows.find(from..len, |x| x.is_some() && x != rows.owner(from)).unwrap_or(len);
        Some((from + by).min(to.saturating_sub(1)))
    }).unwrap_or(was.top);
    if !hold && top == was.top && len == was.len && area == was.area {
        return clamped(scroll);
    }
    let top = (top + was.scroll).saturating_sub(scroll);
    if top + height >= len { 0 } else { len - height + usize::from(height > 2) - top }
}

/// Draws the transcript's lines that fit, `scroll` rows up from the end, or what `stay` makes of that (`of`: whose
/// transcript it is). Returns the newest block's rows (when at the bottom), the block on each screen row, the transcript
/// line on the area's first row (a mouse selection holds lines, not rows), and the rows up from the end it stands at.
pub fn render_transcript(f: &mut Frame, area: Rect, all: Rows, scroll: usize, of: usize, th: &Theme) -> (Option<Rect>, Vec<Option<usize>>, usize, usize) {
    let (len, (last_rows, tail)) = (all.len(), all.last);
    let scroll = stay(of, area, &all, scroll);
    let (start, h, marked) = transcript_window(len, area.height, scroll);
    let max_scroll = len.saturating_sub(h);
    let on_screen = start..len.min(start + h);
    let visible: Vec<Line> = on_screen.clone().map(|i| all.line(i)).collect();
    let shown = visible.len();
    f.render_widget(Paragraph::new(visible), area);
    if marked {
        let pill = format!(" ↓ {} ", lines_n(scroll.min(max_scroll)));
        let w = (pill.width() as u16).min(area.width);
        let at = Rect { x: area.x + (area.width - w) / 2, y: area.bottom() - 1, width: w, height: 1 };
        f.render_widget(Paragraph::new(Span::styled(pill, Style::new().fg(th.ink2).bg(th.field))), at);
    }

    let at = (0..len.min(start + 1)).rev().find_map(|k| Some((k, all.owner(k)?))).map(|(k, o)| {
        let from = (0..k).rev().find(|j| all.owner(*j).is_some_and(|x| x != o)).map_or(0, |j| j + 1);
        let from = all.find(from..k + 1, |x| x.is_some()).unwrap_or(k);
        (o, start - from)
    });
    PLACE.set(Some(Place { of, len, area, scroll, top: start, at }));
    let rows = on_screen.map(|i| all.owner(i)).collect();
    // the newest block's rows, above the rows of no block under it
    let last = (scroll == 0 && last_rows > 0 && shown > tail).then(|| {
        let rows = last_rows.min(shown - tail) as u16;
        Rect { y: area.y + (shown - tail) as u16 - rows, height: rows, ..area }
    });
    (last, rows, start, scroll)
}

/// The transcript's lines `height` rows show, `scroll` rows up from the end: the first, how many, and whether the last
/// row says how far the end is (scrolled up: nothing said the view was not at the end, design review 11; the transcript
/// keeps the rows above it).
pub fn transcript_window(len: usize, height: u16, scroll: usize) -> (usize, usize, bool) {
    let marked = scroll > 0 && height > 2 && len > height as usize;
    let h = height as usize - usize::from(marked);
    let max_scroll = len.saturating_sub(h);
    (max_scroll.saturating_sub(scroll.min(max_scroll)), h, marked)
}

/// The line tazuna leaves in the terminal after a conversation, over the way back to it (design review 13,
/// desktop/mockups/v10.html T6): "手 tazuna   3 turns   2 files changed +5 −1   $0.04   4 min" (dots until 2026-11-29). This sitting's runs only:
/// those after the ones a continued (`-c`) or resumed (/resume) conversation opened with (`Session::sitting`). Its files are git's since the conversation began (`git`) and those its runs' edit tools
/// changed outside git; the money as the header splits it (`cost_str`); the time is the runs' own. None before a run
/// finished: the last line was a session file's path, or nothing.
pub fn recap(s: &Session, git: &[Changed]) -> Option<String> {
    let runs: Vec<&crate::session::Summary> = s.blocks.iter().filter_map(|b| if let Block::Done(d) = b { Some(d) } else { None }).skip(s.sitting).collect();
    if runs.is_empty() {
        return None;
    }
    let mut files: Vec<(&str, u64, u64)> = git.iter().map(|c| (c.path.as_str(), c.added, c.removed)).collect();
    for c in runs.iter().flat_map(|d| &d.changes) {
        match files.iter().position(|f| f.0 == c.path) {
            Some(k) if k >= git.len() => (files[k].1, files[k].2) = (files[k].1 + c.added, files[k].2 + c.removed),
            Some(_) => {}
            None => files.push((&c.path, c.added, c.removed)),
        }
    }
    let mut parts = vec!["tazuna".to_string(), format!("{} turn{}", runs.len(), if runs.len() == 1 { "" } else { "s" })];
    if !files.is_empty() {
        let (added, removed) = files.iter().fold((0, 0), |(a, r), f| (a + f.1, r + f.2));
        parts.push(format!("{} changed +{added} −{removed}", files_n(files.len())));
    }
    // (what listened to a recording is paid for, on a plan too)
    // (its helpers' part is what they were: paid, or a plan's)
    let known: Vec<(f64, bool)> = runs.iter().filter_map(|d| d.run_cost.map(|c| (d, c, d.heard.iter().map(|h| h.1).sum::<f64>())))
        .flat_map(|(d, c, heard)| { let of = |plan: bool| d.helped.iter().filter(|h| h.2 == plan).map(|h| h.1).sum::<f64>();
            [(c - heard - of(true) - of(false), d.bill.as_ref().is_some_and(|b| b.plan)), (heard + of(false), false), (of(true), true)] }).collect();
    let about = near(runs.iter().any(|d| d.estimate || d.run_cost.is_none()), Basis::of_sum(runs.iter().copied()));
    let (paid, plan): (f64, f64) = (known.iter().filter(|k| !k.1).map(|k| k.0).sum(), known.iter().filter(|k| k.1).map(|k| k.0).sum());
    let plans: Vec<(String, bool)> = runs.iter().filter_map(|d| d.bill.as_ref()).filter_map(|b| Some((b.plan_name()?.to_string(), b.unpriced_plan()))).collect();
    let (word, unpriced) = plan_label(&plans);
    parts.push(match (known.is_empty(), paid > 0.0, plan > 0.0) {
        (true, ..) => "cost not known".to_string(),
        (_, true, true) => format!("{about}{} + {} {word}", usd(paid), usd(plan)),
        (_, false, true) => format!("{about}{} {word}", usd(plan)),
        // a plan without a reference price: the plan, no money (cost_str)
        (_, false, false) if unpriced => word,
        _ => format!("{about}{}", usd(paid)),
    });
    let secs: f64 = runs.iter().map(|d| d.secs).sum();
    parts.push(if secs < 60.0 { format!("{secs:.0} s") } else { format!("{} min", (secs / 60.0).round() as u64) });
    Some(parts.join("   "))
}

/// Pixel-exact 11×5 half-block rendering of desktop/app-icon.svg's Stroke Order mark (warm paper #ece8df on warm ink #2a2824).
/// Works in every UTF-8 terminal with zero image-protocol hacks; 11 cols × 5 rows forms a crisp ~1:1 square tile.
pub fn logo_tile() -> Vec<Span<'static>> {
    const ROWS: [&str; 5] = [
        "      ▄▄▄  ",
        "   ▀▀▀ ▄   ",
        "   ▀▀▀ █   ",
        "  ▀▀▀▀ █   ",
        "    ▀▀▀▀   ",
    ];
    let style = Style::new().fg(hex(0xece8df)).bg(hex(0x2a2824));
    ROWS.iter().map(|r| Span::styled(*r, style)).collect()
}

/// Compact 1-row warm-ink wordmark badge for Cockpit's top bar and narrow headers (zero generic CJK font kanji).
pub fn mark(_th: &Theme) -> Vec<Span<'static>> {
    vec![Span::styled(" tazuna ", Style::new().fg(hex(0xece8df)).bg(hex(0x2a2824)).add_modifier(Modifier::BOLD))]
}

/// The first screen of a live session: the pixel-exact 11×5 Stroke Order logo tile beside tazuna's version, folder &
/// branch, and start facts (falling back to compact 1-row badge on ultra-narrow screens < 36 cols or short screens < 22 rows
/// so row 1 of the mark is never decapitated by scroll; review 24, C7). The mark stands on the column's edge, as the
/// header, the rule and the prompt do (one column in from it until review 38). Where no model can run yet it says so, and
/// under it the ways to one (`ways_to_a_model`).
fn welcome(s: &Session, v: &View, th: &Theme, width: usize) -> Vec<Line<'static>> {
    let dir = std::env::current_dir().unwrap_or_default();
    // (one on another computer works there: its folder as that writes it, or none, for a plain chat)
    let cwd = match &s.on {
        Some(_) if s.cwd.is_empty() || s.profile == "chat" => "a new chat".into(),
        Some(_) => s.cwd.clone(),
        None => tilde(&dir, crate::platform::home().as_deref()),
    };
    let height = SCREEN_HEIGHT.get() as usize;
    let wide = width >= 36 && height >= 22;
    let room = width.saturating_sub(if wide { 14 } else { 1 });
    // Keep the repository name and a short branch even inside deeply nested worktrees.
    let branch = if let Some(on) = &s.on { Some(on.name.clone()) } else { branch_of(&dir) }.filter(|b| b.width() + 18 <= room);
    let cwd = cockpit::fit_path(&cwd, room.saturating_sub(branch.as_ref().map_or(0, |b| b.width() + 6)));
    let mut place = vec![Span::styled(cwd, st(th.ink2))];
    if let Some(b) = branch {
        place.extend([Span::styled("  on ", st(th.faint)), Span::styled(b, st(th.text))]);
    }
    // what stands beside the mark's foot: the start's facts and the first commands, or how a first model gets here
    let (says, keys) = match &v.cant_run {
        Some(CantRun::NoModel { .. }) => (Span::styled(fits(&["One model is all it takes to start.", "One model is all it takes.", "No model yet."], room), st(th.text)), ["/login   /model   /keys", "/login   /model", "/login"]),
        Some(CantRun::Choose(ready)) => (Span::styled(ready_line(ready, room), st(th.text)), ["/model   /login   /keys", "/model   /login", "/model"]),
        _ if s.on.is_some() => (Span::styled(fits(&["It runs there, and you see it here live.", "It runs there."], room), st(th.faint)), ["/model   /resume   /back", "/model   /back", "/back"]),
        _ => (Span::styled(start_facts(s, room), st(th.faint)), ["/model   /resume   /login", "/model   /resume", "/model"]),
    };
    let keys = Span::styled(fits(&keys, room), st(th.accent));
    if !wide {
        let mut top = mark(th);
        top.push(Span::styled(format!(" {}", env!("CARGO_PKG_VERSION")), st(th.faint)));
        let mut out = vec![Line::from(top), Line::from(place), Line::from(says)];
        if v.cant_run.is_some() {
            out.push(Line::from(keys));
        }
        return out;
    }
    let head = vec![Span::styled("tazuna", st(th.text).add_modifier(Modifier::BOLD)), Span::styled(format!(" {}", env!("CARGO_PKG_VERSION")), st(th.faint))];
    let tile = logo_tile();
    let row = |i: usize, right: Vec<Span<'static>>| Line::from([vec![tile[i].clone(), Span::raw("  ")], right].concat());
    let mut out = vec![row(0, head), row(1, place), row(2, vec![]), row(3, vec![says]), row(4, vec![keys])];
    let more = match &v.cant_run {
        Some(CantRun::NoModel { signed_out, keys }) => ways_to_a_model(*signed_out, keys, th, width),
        Some(CantRun::Choose(_)) => wrap_words("tazuna never picks a paid model on its own.", width).into_iter().map(|l| Line::from(Span::styled(l, st(th.faint)))).collect(),
        // what was going on here: /resume, above it, goes on with it. It comes a moment after the rest, below it (nothing moves)
        _ => v.last_here.iter().map(|(ago, what)| {
            let when = format!("Last here, {ago}: ");
            let what = ellipsis(what, width.saturating_sub(when.width()));
            Line::from(vec![Span::styled(when, st(th.faint)), Span::styled(what, st(th.ink2))])
        }).collect(),
    };
    // only where they fit whole under the mark (the header, the rule and the message box take nine rows)
    if !more.is_empty() && out.len() + 1 + more.len() + 9 <= height {
        out.push(Line::default());
        out.extend(more);
    }
    out
}

/// The first of `texts` (the longest first) that fits `room`; the last one cut where none does.
fn fits(texts: &[&str], room: usize) -> String {
    texts.iter().find(|t| t.width() <= room).map_or_else(|| ellipsis(texts.last().unwrap_or(&""), room), |t| t.to_string())
}

/// "DeepSeek is ready: pick a model with /model", with two names at most ("DeepSeek, Mistral and 3 more are ready").
fn ready_line(ready: &[String], room: usize) -> String {
    let (who, are) = match ready {
        [] => ("A provider".to_string(), "is"),
        [a] => (a.clone(), "is"),
        [a, b] => (format!("{a} and {b}"), "are"),
        [a, b, rest @ ..] => (format!("{a}, {b} and {} more", rest.len()), "are"),
    };
    let n = match ready.len() { 0 | 1 => "A provider is ready".to_string(), n => format!("{n} providers are ready") };
    fits(&[&format!("{who} {are} ready: pick a model with /model."), &format!("{who} {are} ready: /model"), &format!("{n}: /model"), "Pick a model: /model"], room)
}

/// The three ways to a first model, in the window's own words (Setup.tsx): a row each, name and what to do, or one under
/// the other in a narrow column. No carousel, no keys of its own: `/login` and another terminal do the work, and a message
/// typed before that waits in the box (main.rs `look_again`).
fn ways_to_a_model(signed_out: bool, keys: &[String], th: &Theme, width: usize) -> Vec<Line<'static>> {
    const NAME: usize = 30;
    // a key that is there already is the shortest way: /login opens on its provider
    let other = match keys {
        [] => "/login to sign in or add a key; some are free".to_string(),
        [one] => format!("{one} key found: /login to allow it"),
        more => format!("{} keys found: /login to allow one", more.len()),
    };
    let ways = [
        ("Claude on your subscription", if signed_out { "run `claude auth login` in another terminal" } else { "not installed: https://claude.com/claude-code" }),
        ("Other models", other.as_str()),
        ("On this computer", "LM Studio or Ollama, found once it runs"),
    ];
    let beside = ways.iter().all(|w| NAME + w.1.width() <= width);
    let mut out = vec![];
    for (name, what) in ways {
        if beside {
            out.push(Line::from(vec![Span::styled(format!("{name:<NAME$}"), st(th.ink2)), Span::styled(what.to_string(), st(th.dim))]));
        } else {
            out.push(Line::from(Span::styled(ellipsis(name, width), st(th.ink2))));
            out.extend(wrap_words(what, width.saturating_sub(2)).into_iter().map(|l| Line::from(Span::styled(format!("  {l}"), st(th.dim)))));
        }
    }
    out.push(Line::default());
    out.extend(wrap_words("Write your message any time: it waits in the box until a model is ready.", width).into_iter().map(|l| Line::from(Span::styled(l, st(th.faint)))));
    out
}

/// The welcome's own line, from the router's start (the "started on …" note's facts): "lean profile · 3 tracked files ·
/// /keys for every key", outside a project "chat · /keys for every key". It was a first thing to try, as Claude Code's
/// (design review 14). Where `room` is short whole facts go, the file count first, then the profile ("… /keys for every…"
/// at 60 columns); the keys' hint is cut last.
fn start_facts(s: &Session, room: usize) -> String {
    let profile = match s.profile.as_str() {
        "" => None,
        "chat" => Some("chat".to_string()),
        p => Some(format!("{p} profile")),
    };
    // the reason reads "tiny repo, 3 tracked files" or "4150 tracked files; no repo config"
    let files = s.lane["reason"].as_str().unwrap_or_default().split([',', ';']).map(str::trim).find(|p| p.ends_with(" tracked files") || p.ends_with(" tracked file"));
    let mut facts: Vec<String> = profile.into_iter().chain(files.map(String::from)).collect();
    loop {
        let line = facts.iter().map(String::as_str).chain(["/keys for every key"]).collect::<Vec<_>>().join("   ");
        if line.width() <= room || facts.is_empty() {
            return ellipsis(&line, room);
        }
        facts.pop();
    }
}

/// The branch checked out in `dir`'s repository, from its HEAD file (no git process: the welcome is drawn every frame,
/// so the answer is kept for a second); None outside a repository and on a detached HEAD.
fn branch_of(dir: &std::path::Path) -> Option<String> {
    thread_local! { static KEPT: std::cell::RefCell<Option<(std::path::PathBuf, std::time::Instant, Option<String>)>> = const { std::cell::RefCell::new(None) }; }
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        if let Some((_, _, b)) = k.as_ref().filter(|(d, at, _)| d == dir && at.elapsed().as_secs() < 1) {
            return b.clone();
        }
        let b = read_branch(dir);
        *k = Some((dir.to_path_buf(), std::time::Instant::now(), b.clone()));
        b
    })
}

/// `dir` as `~/…` under `home`, at a path boundary only (HOME /Users/al made /Users/alice/x read "~ice/x", design review 11).
pub fn tilde(dir: &std::path::Path, home: Option<&std::path::Path>) -> String {
    match home.filter(|h| !h.as_os_str().is_empty()).and_then(|h| dir.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => dir.display().to_string(),
    }
}

/// HEAD's `ref: refs/heads/<name>`; anything else (a detached HEAD's hash, a reftable repo's stub `refs/heads/.invalid`)
/// names no branch.
fn read_branch(dir: &std::path::Path) -> Option<String> {
    let git = dir.ancestors().map(|d| d.join(".git")).find(|g| g.exists())?;
    // a worktree's (and a submodule's) .git is a file that names the directory
    let git = if git.is_file() { git.parent()?.join(std::fs::read_to_string(&git).ok()?.trim().strip_prefix("gitdir: ")?) } else { git };
    Some(std::fs::read_to_string(git.join("HEAD")).ok()?.trim().strip_prefix("ref: refs/heads/")?.to_string()).filter(|b| !b.is_empty() && b != ".invalid")
}

/// What esc does now, said beside a run's state: " · esc stops" stood while a draft was typed, which the first esc
/// clears (design review 11). Nothing in a replay, nor in vim's modes, where esc changes mode or leaves the draft.
pub fn esc_hint(v: &View) -> &'static str {
    match (v.live, v.vim, v.input.is_empty()) {
        (false, ..) | (true, "INSERT", _) | (true, "NORMAL", false) => "",
        (true, _, true) => "   esc stops",
        _ => "   esc clears the draft",
    }
}

/// The whole transcript as the current design draws it at `width`, for copying a selection that runs off screen.
pub fn transcript_lines(s: &Session, v: &View, width: u16) -> Vec<Line<'static>> {
    let th = v.design.theme();
    let o = match v.design {
        Design::Cockpit => &cockpit::OPTS,
        Design::Zen => &zen::OPTS,
    };
    let r = transcript_rows(s, v, th, o, width as usize);
    (0..r.len()).map(|i| r.line(i)).collect()
}

/// The update's block: "↑ updated to 0.1.199  from 0.1.197", up to three versions with their titles, then /changelog.
#[inline(never)]
fn news_lines(n: &crate::versions::News, th: &Theme) -> Vec<Prefixed> {
    const SHOWN: usize = 3;
    let from = match n.items.len() {
        0 | 1 => format!("  from {}", n.from),
        k => format!("  from {}, {k} versions", n.from),
    };
    let mut out: Vec<Prefixed> = vec![(
        Line::from(vec![
            Span::styled("↑ ", st(th.accent)),
            Span::styled(format!("updated to {}", n.to), st(th.accent).add_modifier(Modifier::BOLD)),
            Span::styled(from, st(th.faint)),
        ]),
        vec![Span::raw("  ")],
    )];
    let pad = n.items.iter().take(SHOWN).map(|(v, _)| v.chars().count()).max().unwrap_or(0) + 2;
    for (v, t) in n.items.iter().take(SHOWN) {
        out.push((
            Line::from(vec![Span::raw("  "), Span::styled(format!("{v:<pad$}"), st(th.faint)), Span::styled(t.clone(), st(th.text))]),
            vec![Span::raw(" ".repeat(2 + pad))],
        ));
    }
    let more = n.items.len().saturating_sub(SHOWN);
    out.push((
        Line::from(vec![
            Span::raw("  "),
            Span::styled(if more > 0 { format!("and {more} more: ") } else { String::new() }, st(th.faint)),
            Span::styled("/changelog", st(th.accent)),
            Span::styled(if more > 0 { " has them all" } else { " has every note" }, st(th.faint)),
        ]),
        vec![Span::raw("  ")],
    ));
    out
}

fn block_lines(b: &Block, i: usize, s: &Session, v: &View, th: &Theme, o: &Opts, open: bool, width: usize, whole_so_far: &Whole) -> Vec<Prefixed> {
    match b {
        Block::Prompt(p) => prompt_lines(p, th, open, width, v.live),
        Block::Verify(x) => {
            // a later check of the same message says how it is now: this one's output folds
            let later = s.blocks[i + 1..].iter().take_while(|b| !matches!(b, Block::Prompt(_))).any(|b| matches!(b, Block::Verify(y) if y.ok.is_some()));
            verify_lines(x, v, th, later, open, width)
        }
        // (what another computer set up for a chat started there: its model and mode are on the screen's edges)
        Block::Notice { text, error: false, .. } if s.on.is_some() && (text.starts_with("mode: ") || text.starts_with("model: ")) && !s.blocks.iter().take(i).any(|b| matches!(b, Block::Prompt(_))) => vec![],
        // a long notice (a provider's error) shows its start until clicked, then all of it
        // a provider's error reads as its message ("provider error: [404] … not found"), the raw reply on a click
        Block::Notice { text, error, .. } => {
            // claude not signed in: without the window's Settings and Retry
            let text = if text == crate::session::CLAUDE_NOT_SIGNED_IN { CLAUDE_NOT_SIGNED_IN } else { text.as_str() };
            // tazuna's joins as commas, opened too: notices are mostly tazuna's own wording, and ctrl-o opens them all (a
            // provider's own rare " · " reads as well as a comma)
            let shown = if open { commas(&lane_notice(text).unwrap_or_else(|| text.to_string())) } else { commas(&readable_notice(text).or_else(|| lane_notice(text)).or_else(|| model_notice(text)).unwrap_or_else(|| text.to_string())) };
            // (a page of an error is the provider's; tazuna's own words are asked for, /data's among them)
            let most = if *error { NOTICE_WHOLE } else { NOTICE_WHOLE * 2 };
            // cut only where that saves rows: "(+6 chars · click to show)" took 26 to hide 6 (design review 11), and a
            // refusal of three rows hid its last 50, which said how to go on (review 55)
            let shown = if open || shown.chars().count() <= most { shown } else {
                format!("{}… (+{} chars, {})", shown.chars().take(most / 2).collect::<String>().trim_end(), shown.chars().count() - most / 2, if v.live { "click to show" } else { "e to expand" })
            };
            let mut line = vec![Span::styled(if *error { "! " } else { "· " }, st(if *error { th.err } else { th.faint }))];
            line.extend(with_commands(&shown, st(if *error { th.err } else { th.dim }), th));
            vec![(Line::from(line), vec![Span::raw("  ")])]
        }
        // the first session after an upgrade (versions::update_news): a heading, then a line per version brought (its
        // title under the version, wrapped beside it), then where every note is. One dim line of "   " gaps read as a run-on
        // sentence (the user, 2026-11-23: "it should be new line with styling so its obvious")
        Block::News(n) => news_lines(n, th),
        // the earlier conversation picked for the message above (recap.rs): what it is and how much went; opened, the text
        Block::Earlier(r) => {
            let mut out = vec![(
                Line::from(vec![
                    Span::styled("↳ ", st(th.faint)),
                    // (the chats it names stand in the message, by their titles)
                    Span::styled(match r.chats.len() {
                        0 => format!("continues from “{}”", crate::session::shown(&r.title, 60)),
                        1 => "with a summary of that chat".into(),
                        n => format!("with a summary of those {n} chats"),
                    }, st(th.dim)),
                    Span::styled(format!("  about {} tokens sent{}", human(r.text.chars().count().div_ceil(4) as u64), if open { "" } else if v.live { ", click to show" } else { ", e to expand" }), st(th.faint)),
                ]),
                vec![Span::raw("  ")],
            )];
            if open {
                out.extend(r.text.lines().map(|l| (Line::from(Span::styled(l.to_string(), st(th.dim))), vec![Span::raw("  ")])));
            }
            out
        }
        // a refused call being tried again: what failed, which try, what happens next and the key that stops it, in the
        // error colour while it lasts; the provider's own words when the block is opened
        Block::Retry(r) => {
            let loud = r.next_ms.is_some() || r.gave_up;
            let color = if loud { th.err } else { th.dim };
            let tries = if r.tries == 1 { "1 try".to_string() } else { format!("{} tries", r.tries) };
            let of = r.of.map_or(String::new(), |n| format!(" of {n}"));
            // the wait, then the try itself ("trying again in 0 s" stood through a try of a minute); and from half a minute on
            // how long it has been failing: ten tries go on for minutes
            let next = |t: f64| {
                let (left, went) = ((t - v.clock_ms) / 1000.0, (v.clock_ms - r.since_ms) / 1000.0);
                let now = if left > 0.0 { format!("trying again in {}", wait_str(left)) } else { "trying again now".to_string() };
                let since = if went >= 30.0 { format!(", failing for {}", wait_str(went.floor())) } else { String::new() };
                format!("{now}{since}{}", esc_hint(v))
            };
            let (state, next) = match (r.next_ms, r.gave_up) {
                (Some(t), _) => (format!("try {}{of} failed", r.tries), next(t)),
                (None, true) => (format!("gave up after {tries}"), "send the message again, or pick another model with /model".to_string()),
                (None, false) => (format!("{tries} failed"), String::new()),
            };
            let mut out = vec![(
                Line::from(vec![
                    Span::styled(if loud { "! " } else { "· " }, st(if loud { th.err } else { th.faint })),
                    Span::styled(commas(&r.why), st(color).add_modifier(if loud { Modifier::BOLD } else { Modifier::empty() })),
                    Span::styled(format!("  {}", whole(&state)), st(color)),
                    Span::styled(if open { FOLD_OPEN } else { FOLD_SHUT }, st(th.faint)),
                ]),
                vec![Span::raw("  ")],
            )];
            for (text, c) in [(next, th.dim), (if open { r.raw.clone() } else { String::new() }, th.faint)] {
                if !text.is_empty() {
                    out.push((Line::from(vec![Span::raw("  "), Span::styled(text, st(c))]), vec![Span::raw("  ")]));
                }
            }
            out
        }
        Block::Text { text, live } => {
            // the reply's answer to the pass note (session check_split) is no answer to the user: one quiet line before the
            // rest, cut as a notice is, whole when opened (review 16: "The diff matches the request exactly…" opened answers)
            let check = s.check_split(i).filter(|_| !s.hidden(i));
            let mut head = vec![];
            if let Some((c, _)) = check {
                let c = c.split_whitespace().collect::<Vec<_>>().join(" ");
                let shown = if open || c.chars().count() <= NOTICE_CHARS { c } else { format!("{}…", c.chars().take(NOTICE_CHARS).collect::<String>()) };
                head.push((Line::from(vec![Span::styled("· ", st(th.faint)), Span::styled(format!("checked the diff: {shown}"), st(th.dim))]), vec![Span::raw("  ")]));
                head.push((Line::default(), vec![]));
            }
            // no mark before a reply in either design: zen had none, cockpit a ▸ that was also the fold's arrow (design
            // review 11)
            let mut out = markdown(if s.hidden(i) { "" } else if let Some((_, rest)) = check { rest } else { text }, th, width);
            if !head.is_empty() {
                head.append(&mut out);
                out = head;
            }
            if out.is_empty() {
                out.push((Line::default(), vec![]));
            }
            if *live {
                if let Some((l, _)) = out.last_mut() {
                    // in a code block's row the cursor takes the first cell of the fill, not one past the block's edge
                    match l.spans.last().filter(|p| !p.content.is_empty() && p.content.chars().all(|c| c == ' ')).map(|p| p.style) {
                        Some(fill) => {
                            let at = l.spans.len() - 1;
                            l.spans[at].content = l.spans[at].content[1..].to_string().into();
                            l.spans.insert(at, Span::styled("▍", fill.fg(th.accent)));
                        }
                        None => l.spans.push(Span::styled("▍", st(th.accent))),
                    }
                }
            }
            out
        }
        Block::Thinking { tokens, live, exact, text } => {
            let glyph = if *live { spinner(v.clock_ms) } else { "⌁" };
            let mut spans = vec![Span::styled(format!("{glyph} "), st(if *live { th.accent } else { th.faint })), Span::styled("thinking", st(th.dim).add_modifier(Modifier::ITALIC))];
            let shown = if *live { s.thinking_shown(*tokens, v.clock_ms) } else { *tokens };
            if shown > 0 {
                spans.push(Span::styled(format!("   {}{shown} tok", if *exact { "" } else { "~" }), st(th.faint)));
            }
            let has_text = !text.trim().is_empty();
            if has_text {
                spans.push(Span::styled(if open { FOLD_OPEN } else { FOLD_SHUT }, st(th.faint)));
            }
            let mut out = vec![(Line::from(spans), vec![])];
            if open && has_text {
                let gutter = || vec![Span::raw("    "), Span::styled(BAR, st(th.faint))];
                let full = v.open.contains(&i);
                let limit = if full { 400 } else { TOOL_LINES * 2 };
                let body: Vec<&str> = text.trim().lines().collect();
                for l in body.iter().take(limit) {
                    let mut sp = gutter();
                    sp.push(Span::styled(l.replace('\t', "    "), st(th.dim).add_modifier(Modifier::ITALIC)));
                    out.push((Line::from(sp), gutter()));
                }
                if body.len() > limit {
                    let mut sp = gutter();
                    sp.push(Span::styled(format!("… +{}{}", lines_n(body.len() - limit), if v.live && !full { ", click to show" } else { "" }), st(th.faint)));
                    out.push((Line::from(sp), gutter()));
                }
            }
            out
        }
        Block::Tool(t) => tool_lines(t, s, v, th, o, open, v.open.contains(&i), width),
        // pictures the user asked for (`/image`): where they are, what they cost, or why there are none, under their row
        Block::Done(d) if d.made => {
            let Some(Block::Tool(t)) = i.checked_sub(1).map(|p| &s.blocks[p]) else { return vec![] };
            let home = crate::platform::home();
            t.result.as_deref().unwrap_or_default().lines().map(|l| {
                (Line::from(vec![Span::raw("  "), Span::styled(tilde(std::path::Path::new(l), home.as_deref()), st(th.dim))]), vec![Span::raw("  ")])
            }).collect()
        }
        Block::Done(d) => {
            let (glyph, word, color) = match (d.stopped, d.ok) {
                (true, _) => ("■", "Stopped", th.dim),
                (false, true) => ("✓", "Done", th.ok),
                (false, false) if d.cut => ("✗", "Cut off", th.err),
                (false, false) => ("✗", "Failed", th.err),
            };
            let u = &d.usage;
            // one short line under each answer: how long and what it cost (design review, 2026-11-19). The second
            // line of numbers was the whole conversation's so far, the same under every answer and wrapping onto two
            // lines: it shows when the line is clicked, or with everything expanded.
            // tenths under 10 s: "Done 0 s" for a quick turn (design review 14)
            let took = if d.secs < 10.0 { tenths(d.secs) } else if d.secs < 60.0 { format!("{:.0} s", d.secs) } else { format!("{} min {:02} s", d.secs as u64 / 60, d.secs as u64 % 60) };
            // an estimate says so, and a cost nobody can tell is not shown as one (design review 12); a plan without a
            // reference price: the plan, not "$0" (the user, 2026-11-25)
            let is_free = d.run_cost == Some(0.0) && (d.bill.as_ref().is_some_and(|b| !b.plan && b.price_m == Some((0.0, 0.0, 0.0))) || free_now(s));
            let cost = match d.bill.as_ref() {
                Some(b) if b.unpriced_plan() => plan_word(b.plan_name().unwrap_or_default()),
                _ if is_free => "free".into(),
                _ => d.run_cost.map_or("cost not known".into(), |c| format!("{}{}", near(d.estimate, d.basis), usd(c))),
            };
            let files = &d.changes;
            let mut first = vec![Span::styled(format!("{glyph} {word}"), st(color).add_modifier(Modifier::BOLD))];
            if o.group_tools {
                // zen: what came of it in one row: the files and their lines, its tests, the money. The files' names are on
                // their own rows above, and under this one once it is opened (review 55)
                first.push(Span::styled(format!("  {}", whole(&took)), st(th.dim)));
                first.extend(if steps::on_rows(files, s, i) { files_whole(files, th) } else { file_spans(files, th) });
                if let Some((passed, failed)) = d.tests {
                    let all = passed + failed;
                    first.push(if failed == 0 { Span::styled(format!("   {}", whole(&format!("{all} test{} pass", if all == 1 { "" } else { "s" }))), st(th.dim)) }
                        else { Span::styled(format!("   {}", whole(&format!("{failed} of {all} tests fail"))), st(th.err)) });
                }
                first.push(Span::styled(format!("   {}", whole(&cost)), st(th.ink2)));
                first.push(Span::styled(if open { FOLD_OPEN } else { FOLD_SHUT }, st(th.faint)));
            } else {
                first.push(Span::styled(format!("  {}  {}", whole(&took), whole(&cost)), st(th.dim)));
                first.extend(file_spans(files, th));
            }
            if o.group_tools {
            } else if !files.is_empty() && !v.expand_all {
                first.push(Span::styled(format!("   {}", whole(if v.live { "ctrl-o steps" } else { "e steps" })), st(th.faint)));
            } else if files.is_empty() && !open {
                first.push(Span::styled(FOLD_SHUT, st(th.faint)));
            }
            let mut out = vec![(Line::from(first), vec![Span::raw("  ")])];
            if v.live && !d.ok && !d.stopped && i + 1 == s.blocks.len() {
                // what sets it right first, where that is known; ↑ has the message for another go
                let first = match d.need {
                    Some(crate::session::Need::Key) => "/login for its key   ",
                    Some(crate::session::Need::SignIn) => "/login to sign in again   ",
                    // broken off after some steps: the model knows them (S4)
                    _ if d.cut && s.blocks[..i].iter().rev().take_while(|b| !matches!(b, Block::Prompt(_))).any(|b| matches!(b, Block::Tool(_))) => "“go on” continues   ",
                    _ => "",
                };
                out.push((Line::from(Span::styled(format!("  {first}↑ your message again   /model to switch"), st(th.accent))), vec![Span::raw("  ")]));
            }
            // opened in zen: what it read and wrote, then each changed file, then each call
            if o.group_tools && open {
                let ru = &d.run_usage;
                let rin = ru.total_in();
                if rin > 0 || ru.output > 0 {
                    let cached = if ru.cache_read > 0 { format!(" ({}% cached)", pct_tenths(ru.cache_read, rin)) } else { String::new() };
                    let sent = if rin > 0 { format!("{} in{cached}   ", human(rin)) } else { String::new() };
                    out.push((Line::from(Span::styled(format!("  {sent}{} out", human(ru.output)), st(th.dim))), vec![Span::raw("  ")]));
                }
                if files.len() > 1 {
                    for f in files.iter().take(12) {
                        let mut row = file_spans(std::slice::from_ref(f), th);
                        row[0].content = row[0].content.trim_start().to_string().into();
                        row.insert(0, Span::raw("  "));
                        out.push((Line::from(row), vec![Span::raw("    ")]));
                    }
                    if files.len() > 12 {
                        out.push((Line::from(Span::styled(format!("  +{} more", files.len() - 12), st(th.faint))), vec![Span::raw("  ")]));
                    }
                }
            }
            if open {
                // In Zen mode, unfolding `✓ Done` reveals a compact per-call mini-receipt table (matching Desktop AnswerSlip; review 25, S1)
                if o.group_tools {
                    let tcalls = s.turn_calls(i);
                    if !tcalls.is_empty() {
                        // The full row needs 71 columns before long percentages or prices.
                        // Reserve the right edge for cost, not an ellipsis in the price.
                        let wide = width >= 76;
                        let label_width = width.saturating_sub(28).clamp(4, 18);
                        let head = if wide {
                            format!("  {:>2}  {:<18} {:>6} {:>11} {:>5} {:>6} {:>6} {:>7}", "#", "Call", "In", "Cached", "Out", "TTFT", "Speed", "Price")
                        } else {
                            format!("  {:>2}  {:<label_width$} {:>6} {:>5} {:>8}", "#", "Call", "In", "Out", "Price")
                        };
                        out.push((Line::from(Span::styled(ellipsis(&head, width), st(th.faint))), vec![Span::raw("  ")]));
                        for (ci, tc) in tcalls.iter().enumerate().take(12) {
                            let label_raw = if tc.role.is_empty() { model_short(&tc.model) } else { format!("{} {}", model_short(&tc.model), tc.role) };
                            let price_s = tc.cost.map_or("–".into(), |c| if is_free && c == 0.0 { "free".into() } else { usd(c) });
                            let row = if wide {
                                let name = ellipsis(&label_raw, 18);
                                let c_pct = if tc.total_in > 0 && tc.cached > 0 { format!("{} {}%", human(tc.cached), pct_tenths(tc.cached, tc.total_in)) } else { "–".into() };
                                let ttft_s = tc.ttft_ms.map_or("–".into(), |ms| tenths(ms / 1000.0));
                                let tps_s = tc.tps.map_or("–".into(), |r| format!("{r:.0}t/s"));
                                format!("  {:>2}  {:<18} {:>6} {:>11} {:>5} {:>6} {:>6} {:>7}", ci + 1, name, human(tc.total_in), c_pct, human(tc.out), ttft_s, tps_s, price_s)
                            } else {
                                let name = ellipsis(&label_raw, label_width);
                                let pad = " ".repeat(label_width.saturating_sub(name.width()));
                                format!("  {:>2}  {name}{pad} {:>6} {:>5} {:>8}", ci + 1, human(tc.total_in), human(tc.out), price_s)
                            };
                            out.push((Line::from(Span::styled(ellipsis(&row, width), st(th.dim))), vec![Span::raw("  ")]));
                        }
                        if tcalls.len() > 12 {
                            out.push((Line::from(Span::styled(format!("  … +{} more calls", tcalls.len() - 12), st(th.faint))), vec![Span::raw("  ")]));
                        }
                    }
                }
                // the calls that read next to nothing from the cache, and why (the user, 2026-12-30: a /compact after four hours
                // read 0 of 243k, and nothing said it was the pause)
                let calls = s.turn_calls(i);
                for (n, l) in calls.iter().enumerate().filter_map(|(n, c)| Some((n + 1, c.lost?))).take(3) {
                    let which = if calls.len() > 1 { format!("call {n}: ") } else { String::new() };
                    out.push((Line::from(Span::styled(format!("  {which}{}", l.said()), st(th.dim))), vec![Span::raw("  ")]));
                }
                // its helpers on other models too (team.rs), and whether a plan had them
                for (via, c, plan) in &d.helped {
                    out.push((Line::from(Span::styled(format!("  {} of it by subagents, {}", usd(*c), if *plan { format!("on your {via} plan, not billed") } else { format!("paid to {via}") }), st(th.dim))), vec![Span::raw("  ")]));
                }
                // what listened to a recording is in the sum and in no call; paid on a plan too (hear.rs)
                for (via, c, what) in &d.heard {
                    let what = match what.as_str() { "see" => "looking at pictures", "make" => "what was made", _ => "listening" };
                    out.push((Line::from(Span::styled(format!("  {} of it for {what}, paid to {via}", usd(*c)), st(th.dim))), vec![Span::raw("  ")]));
                }
                let who = d.bill.as_ref().and_then(|b| b.provider.as_deref()).unwrap_or("the provider");
                let from = match d.basis {
                    Basis::Balance => format!("≈: your {who} balance went down by this while it ran; the calls are at its cheapest price"),
                    Basis::AtLeast => format!("≥: at the cheapest price on {who}, which doesn't say what it charged"),
                    Basis::RestNext => format!("≥: the next message went out before {who} had booked it all; the rest is in that one's cost"),
                    Basis::Told => String::new(),
                };
                if !from.is_empty() {
                    out.push((Line::from(Span::styled(format!("  {from}"), st(th.dim))), vec![Span::raw("  ")]));
                }
                // the session in one row: sent ↑, calls, the cache's share and size, output ↓, files, and how fast
                let (files, (ttft, tps, e2e)) = whole_so_far.get(s, v);
                let mut facts = vec![format!("↑ {}", human(u.total_in())), format!("{} call{}", s.turns, if s.turns == 1 { "" } else { "s" }),
                    format!("cache {:.0}% ({})", u.cache_hit() * 100.0, human(u.cache_read)), format!("↓ {}", human(u.output)), files_n(files)];
                if let Some(f) = ttft {
                    facts.push(format!("{} to first token", tenths(f / 1000.0)));
                }
                // writing (after the first token) and end to end (the waits included), each where known
                match (tps, e2e) {
                    (Some(r), Some(e)) => facts.extend([format!("{r:.0} t/s writing"), format!("{e:.0} end to end")]),
                    (Some(r), None) => facts.push(format!("{r:.0} t/s writing")),
                    (None, Some(e)) => facts.push(format!("{e:.0} t/s end to end")),
                    (None, None) => {}
                }
                // rows of whole facts, the separator between two on a row only: it wrapped as "· 424" / "tok/s end to end"
                // (design review 13), then with a "·" left at a row's end (14)
                for row in fact_rows("so far:", &facts, width.saturating_sub(2)) {
                    out.push((Line::from(Span::styled(format!("  {row}"), st(th.dim))), vec![Span::raw("  ")]));
                }
            }
            out
        }
    }
}

/// The files a run changed, as a whole: one by its name, more as how many, with the lines they gained and lost. For a run
/// whose rows name them all (`steps::on_rows`).
fn files_whole(files: &[crate::session::FileChange], th: &Theme) -> Vec<Span<'static>> {
    if files.len() < 2 {
        return file_spans(files, th);
    }
    let counted: Vec<_> = files.iter().filter(|f| !f.uncounted && !f.rewritten).collect();
    let (added, removed) = counted.iter().fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
    let mut out = vec![Span::styled(format!("   {}", whole(&files_n(files.len()))), st(th.text))];
    if added > 0 {
        out.push(Span::styled(format!("\u{a0}+{added}"), st(th.ok)));
    }
    if removed > 0 {
        out.push(Span::styled(format!("\u{a0}−{removed}"), st(th.err)));
    }
    out
}

/// The files a run changed, for the line under it: the first four by name with their lines, then how many more.
fn file_spans(files: &[crate::session::FileChange], th: &Theme) -> Vec<Span<'static>> {
    const SHOWN: usize = 4;
    let mut out = vec![];
    for (k, c) in files.iter().take(SHOWN).enumerate() {
        out.push(Span::styled(format!("{}{}", if k == 0 { "   " } else { "  " }, whole(&c.path)), st(th.text)));
        if c.rewritten {
            out.push(Span::styled("\u{a0}rewritten", st(th.dim)));
        } else if !c.uncounted {
            if c.added > 0 || c.removed == 0 {
                out.push(Span::styled(format!("\u{a0}+{}", c.added), st(th.ok)));
            }
            if c.removed > 0 {
                out.push(Span::styled(format!("\u{a0}−{}", c.removed), st(th.err)));
            }
        }
    }
    if files.len() > SHOWN {
        out.push(Span::styled(format!("  {}", whole(&format!("+{} more", files.len() - SHOWN))), st(th.faint)));
    }
    out
}

/// "≈", "≥" or nothing before an amount: how near it is.
fn near(estimate: bool, basis: Basis) -> &'static str {
    match basis {
        Basis::AtLeast | Basis::RestNext => "≥",
        Basis::Balance => "≈",
        Basis::Told => if estimate { "≈" } else { "" },
    }
}

const VERIFY_FAIL_LINES: usize = 8;

/// tazuna's own checks after an answer (its tests, a type check): how they went, then the command; the end of a failure's
/// output; and under the last one what all rounds came to. `later`: another check has said more since, so this one is its
/// line alone until clicked.
fn verify_lines(x: &crate::session::Verify, v: &View, th: &Theme, later: bool, open: bool, width: usize) -> Vec<Prefixed> {
    let fixes = x.whole.as_ref().map_or(0, |w| w.fixes);
    let (glyph, color, state, took) = match x.ok {
        _ if x.stopped => ("■", th.dim, "checks stopped".to_string(), true),
        _ if x.no_tests => ("·", th.faint, "no tests found".to_string(), false),
        _ if x.timed_out => ("·", th.faint, format!("checks stopped after {}, not verified", wait_str(x.secs)), false),
        _ if x.cannot_run => ("·", th.faint, "checks can't run here, not verified".to_string(), false),
        None => (spinner(v.clock_ms), th.accent, "checking".to_string(), false),
        Some(true) => ("✓", th.ok, "checks passed".to_string(), true),
        Some(false) => ("✗", th.err, if fixes > 0 { "checks still fail" } else { "checks failed" }.to_string(), true),
    };
    let lines: Vec<&str> = x.output.lines().filter(|l| !l.trim().is_empty()).collect();
    let more = x.ok == Some(false) && !later && lines.len() > VERIFY_FAIL_LINES;
    let mut first = vec![Span::styled(format!("{glyph} "), st(color)), Span::styled(whole(&state), st(if x.ok == Some(false) && !x.stopped { th.err } else { th.ink2 }).add_modifier(Modifier::BOLD))];
    if took {
        first.push(Span::styled(format!("  {}", whole(&tenths(x.secs))), st(th.dim)));
    }
    first.push(Span::styled(format!("   {}", x.cmd), st(th.faint)));
    if later || more {
        first.push(Span::styled(if open { FOLD_OPEN } else { FOLD_SHUT }, st(th.faint)));
    }
    let mut out = vec![(Line::from(first), vec![Span::raw("  ")])];
    if x.ok == Some(false) && !x.stopped && (!later || open) {
        // a runner's rules ("-----", "=====") say nothing; its last lines, whole once it is open
        let said: Vec<&&str> = lines.iter().filter(|l| open || !l.trim().chars().all(|c| "-=_".contains(c))).collect();
        for l in &said[if open { 0 } else { said.len().saturating_sub(VERIFY_FAIL_LINES) }..] {
            let l = l.replace('\t', "    ");
            let l = if open { l } else { ellipsis(&l, width.saturating_sub(6)) };
            out.push((Line::from(vec![Span::raw("    "), Span::styled(BAR, st(th.faint)), Span::styled(l, st(th.err))]), vec![Span::raw("      ")]));
        }
    }
    if let Some(w) = &x.whole {
        let mut all = vec![Span::styled("  in\u{a0}all", st(th.dim))];
        all.extend(file_spans(&w.files, th));
        let cost = w.cost.map_or("cost not known".into(), |c| if c == 0.0 && !w.plan { "free".into() } else { format!("{}{}", near(w.estimate, w.basis), usd(c)) });
        for fact in [format!("{} fix round{}", w.fixes, if w.fixes == 1 { "" } else { "s" }), cost, if w.secs < 10.0 { tenths(w.secs) } else { wait_str(w.secs) }] {
            all.push(Span::styled(format!("   {}", whole(&fact)), st(th.dim)));
        }
        out.push((Line::from(all), vec![Span::raw("  ")]));
    }
    out
}

/// Your message, the same in both designs: an accent bar down its side and literal upright text in the second ink,
/// on a band (`transcript`). Rendered literally (like Desktop's `UserMessage`) so pasted `# comments`, `---` rules,
/// and ```` ```python ```` fences are never mangled or stripped (review 24, C5).
fn prompt_lines(p: &str, th: &Theme, open: bool, width: usize, live: bool) -> Vec<Prefixed> {
    // a pasted image by its file's name, a chat by its title, as in the box
    let named: String;
    let p = match crate::editor::pieces(p) {
        pics if pics.is_empty() => p,
        pics => {
            let mut at = 0;
            named = pics.iter().map(|(all, name)| format!("{}`{}`", &p[std::mem::replace(&mut at, all.end)..all.start], name.of(p))).collect::<String>() + &p[pics[pics.len() - 1].0.end..];
            &named
        }
    };
    let raw_lines: Vec<&str> = if p.is_empty() { vec![""] } else { p.lines().collect() };
    let fold_hint = if live { "click to show" } else { "e to expand" };
    let bar = || Span::styled(BAR, st(th.accent));
    let styled = |line: &str| {
        let mut spans = vec![bar()];
        // highlight single non-empty `inline code` spans gently without ever stripping `` or ``` fences
        let mut rest = line;
        while !rest.is_empty() {
            if let Some(pos) = rest.find('`') {
                let run = rest[pos..].bytes().take_while(|&b| b == b'`').count();
                if run == 1 && let Some(end) = rest[pos + 1..].find('`') && end > 0 && rest[pos + 1 + end..].bytes().take_while(|&b| b == b'`').count() == 1 {
                    if pos > 0 { spans.push(Span::styled(rest[..pos].to_string(), st(th.ink2))); }
                    spans.push(Span::styled(rest[pos + 1..pos + 1 + end].to_string(), Style::new().fg(th.text).bg(th.field)));
                    rest = &rest[pos + 2 + end..];
                    continue;
                }
                let take = pos + run;
                spans.push(Span::styled(rest[..take].to_string(), st(th.ink2)));
                rest = &rest[take..];
            } else {
                spans.push(Span::styled(rest.to_string(), st(th.ink2)));
                break;
            }
        }
        Line::from(spans)
    };
    if open {
        return raw_lines.into_iter().map(|line| (styled(line), vec![bar()])).collect();
    }
    // folded: the first lines and the last two, wrapped here to count their rows (the transcript's wrap leaves a row that fits
    // as it is). The question under a long paste was in what was folded away (review 42)
    let long = raw_lines.len() > PROMPT_LINES;
    let (room, tail) = (width.max(10), if long { PROMPT_END } else { 0 });
    let fit = |line: &str, left: usize| {
        // as much of the line as could fill the rows left: a paste's megabyte is not wrapped only to be cut
        let mut w = 0;
        let most = line.char_indices().find(|(_, c)| { w += c.width().unwrap_or(0); w > (left + 1) * room }).map_or(line.len(), |(i, _)| i);
        let mut rows = wrap(styled(&line[..most]), room, &[bar()]);
        let cut = rows.len() > left || most < line.len();
        rows.truncate(left);
        (rows.into_iter().map(|r| (r, vec![bar()])).collect::<Vec<Prefixed>>(), cut)
    };
    let (mut left, mut out, mut shown, mut cut) = (PROMPT_ROWS - 2 * tail, Vec::new(), 0, false);
    for line in &raw_lines[..raw_lines.len().min(PROMPT_LINES) - tail] {
        if left == 0 || cut {
            break;
        }
        let rows;
        (rows, cut) = fit(line, left);
        left -= rows.len();
        shown += 1;
        out.extend(rows);
    }
    let end: Vec<Prefixed> = raw_lines[raw_lines.len() - tail..].iter().flat_map(|l| {
        let (mut rows, cut) = fit(l, 2);
        if cut && let Some((row, _)) = rows.last_mut() {
            let before: usize = row.spans[..row.spans.len() - 1].iter().map(Span::width).sum();
            *row = cut_lines(vec![std::mem::take(row), Line::default()], 1, room - before).remove(0);
        }
        rows
    }).collect();
    let more = if cut {
        // the characters past the cut: the message's less those drawn (the bar and the line ends aside)
        let drawn: usize = out.iter().chain(&end).flat_map(|(l, _)| l.spans.iter().skip(1)).map(|s| s.content.chars().count()).sum();
        let hidden = p.chars().count().saturating_sub(drawn + shown + tail - 1);
        format!("{} more characters", human(hidden as u64))
    } else {
        let n = raw_lines.len() - shown - tail;
        format!("{n} more {}", if n == 1 { "line" } else { "lines" })
    };
    if cut || shown + tail < raw_lines.len() {
        out.push((Line::from(vec![bar(), Span::styled(format!("… {more}, {fold_hint}"), st(th.faint))]), vec![bar()]));
    }
    out.extend(end);
    out
}

/// `full`: a click opened this one call, so it shows whole; ctrl-o opens every call, each up to a screenful.
#[allow(clippy::too_many_arguments)]
fn tool_lines(t: &Tool, s: &Session, v: &View, th: &Theme, o: &Opts, open: bool, full: bool, width: usize) -> Vec<Prefixed> {
    tool_rows(false, t, s, v, th, o, open, full, width)
}

/// `under`: only what stands under the call's own row, which a folded run's row takes the place of (steps.rs).
#[allow(clippy::too_many_arguments)]
fn tool_rows(under: bool, t: &Tool, s: &Session, v: &View, th: &Theme, o: &Opts, open: bool, full: bool, width: usize) -> Vec<Prefixed> {
    let arg = |k: &str| tool_arg(t, k);
    let name = short_name(&t.name);
    // the call a question is about shows what it would do, all of it: a script stood here as its first line, and the
    // question under it as its first rows, so "y" allowed lines nobody had seen (review 39). An agent at work is no such
    // thing: the question is about a call of its own (`asked_elsewhere` draws that one, without an id)
    let itself = || s.asked.front().is_some_and(|(n, i)| *n == t.name && *i == t.input);
    let waits = (asked(t, s, v) && !matches!(name, "ExitPlanMode" | "AskUserQuestion") && (!matches!(name, "Agent" | "Task" | "helper") || itself())) || t.id.is_empty();
    let open = open || waits;
    let (glyph, gcolor) = match &t.result {
        None if waits || asked(t, s, v) => ("?", th.warn),
        // cut off when its run was stopped: it has an end and no result
        None if t.done_ms.is_some() => ("■", th.dim),
        None if behind(t, s, v) => ("·", th.faint),
        None => spin_of(s, v, th),
        Some(_) if t.declined() || t.stopped() => ("■", th.dim),
        Some(_) if t.failed() => ("✗", th.err),
        // a pipe hides how it went
        Some(_) if t.unclear() => ("⌁", th.faint),
        Some(_) => ("✓", th.ok),
    };
    // each fact whole, so the row's fold mark takes no half of one with it (`wrap`)
    let mut meta = whole(&match (&t.result, name) {
        (Some(_), _) if t.declined() => t.no().unwrap_or_default().to_string(),
        (Some(_), _) if t.stopped() => "stopped".to_string(),
        // a failed command says how it ended ("exit 1"), or its tests did, anything else "error"
        (Some(r), _) if t.error => crate::session::exit_line(r).and_then(|l| l.strip_prefix("[exit ")).map_or("error".to_string(), |c| format!("exit {}", c.trim_end_matches(']'))),
        (Some(_), _) if t.failed() => t.tests.map_or("failed".to_string(), |n| format!("{} failed", n.1)),
        (Some(_), "edit") => {
            let (added, removed) = change_counts(arg("old"), arg("new"));
            format!("+{added} −{removed}")
        }
        (Some(_), "write") => lines_n(arg("content").lines().count()),
        (Some(r), _) => lines_n(t.lines.unwrap_or_else(|| r.lines().count())),
        (None, _) if t.done_ms.is_some() => "stopped".to_string(),
        (None, _) if waits || asked(t, s, v) => "waits for your answer".to_string(),
        (None, _) => String::new(),
    });
    if let Some((n, last)) = &t.sub {
        // a running subagent: its progress, not its whole transcript
        let last: String = last.chars().take(60).collect();
        meta = if meta.is_empty() { format!("{}   {last}", whole(&steps_n(*n))) } else { format!("{meta}   {}", whole(&steps_n(*n))) };
    }
    if let (true, Some(secs)) = (o.durations, t.secs()) {
        meta.push_str(&format!("   {}", tenths(secs)));
    }
    let gutter = || vec![Span::raw("    "), Span::styled(BAR, st(th.faint))];
    // closed, the call is one short summary (a subagent's whole prompt ran 25 rows, 2026-11-02); opened (a click, or
    // ctrl-o for all), its full input and output. A command of several lines: the first and how many follow, opened all of
    // them under each other (a script ran as "python3 - <<'PY'", and what it did stood nowhere, review 39)
    // a character that hides or turns words round shows as the question shows it, `�`: here is where a command is read
    let safe = |l: &str| crate::session::shown(&l.replace('\t', "    "), usize::MAX);
    let mut script: Vec<String> = if name == "bash" { command_lines(t, s).into_iter().map(safe).collect() } else { vec![] };
    let summary = match (script.is_empty(), name) {
        (false, _) => script.remove(0),
        // asked about: what the question asks with, whole, not the call's short name ("fetch example.com")
        (_, "read" | "write" | "edit" | "Grep" | "Glob") => tool_summary(t, s),
        _ if waits => safe(&t.input["url"].as_str().map_or_else(|| t.input.to_string(), String::from)),
        _ => tool_summary(t, s),
    };
    let long = !open && summary.chars().count() > SUMMARY_CHARS;
    let mut summary = if long { format!("{}…", summary.chars().take(SUMMARY_CHARS).collect::<String>()) } else { summary };
    if !open && !script.is_empty() {
        summary.push_str(&format!("{} +{}", if long { "" } else { " …" }, whole(&lines_n(script.len()))));
    }
    let cut = long || !script.is_empty();
    let prompt = if matches!(name, "Agent" | "Task" | "helper") { t.input["prompt"].as_str().unwrap_or_default() } else { "" };
    let more = cut || !prompt.is_empty() || (!t.unsaid() && t.result.as_deref().is_some_and(|r| !r.trim().is_empty()));
    if more && !matches!(name, "edit" | "TodoWrite") {
        meta.push_str(if open { FOLD_OPEN } else { FOLD_SHUT });
    }
    // the counts and time on the same row when it all fits, else on a row of their own under the summary (wrapped
    // straight after a long command they were hard to find)
    let meta = if meta.is_empty() { String::new() } else { format!("   {meta}") };
    let fits = 2 + name.width().max(6) + 1 + summary.width() + meta.width() <= width;
    let mut head = vec![
        Span::styled(format!("{glyph} "), st(gcolor)),
        Span::styled(format!("{name:<6}"), st(th.ink2).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" {summary}"), st(th.dim)),
    ];
    if fits {
        head.push(Span::styled(meta.clone(), st(th.faint)));
    }
    let mut out = if under { vec![] } else { vec![(Line::from(head), vec![Span::raw("         ")])] };
    let name_at = if under { steps::NAME } else { 9 };
    // a click opens one call whole; ctrl-o opens all, each up to a screenful
    let limit = if name == "edit" && !open { TOOL_LINES } else if name == "TodoWrite" { 30 } else if full { 400 } else { TOOL_LINES * 2 };
    // what the limit leaves out, and that a click has it (the mouse opens no replay's rows)
    let left_out = |n: usize| format!("… +{}{}", lines_n(n), if v.live && !full { ", click to show" } else { "" });
    if open {
        let most = if waits { script.len() } else { limit };
        out.extend(script.iter().take(most).map(|l| {
            let in_at = name_at + l.len() - l.trim_start().len();
            (Line::from(vec![Span::raw(" ".repeat(name_at)), Span::styled(l.clone(), st(th.dim))]), vec![Span::raw(" ".repeat((in_at + 2).min(width / 2)))])
        }));
        if script.len() > most {
            out.push((Line::from(vec![Span::raw(" ".repeat(name_at)), Span::styled(left_out(script.len() - most), st(th.faint))]), vec![Span::raw(" ".repeat(name_at))]));
        }
    }
    if !fits && !meta.is_empty() && !under {
        out.push((Line::from(vec![Span::raw("         "), Span::styled(meta.trim_start().to_string(), st(th.faint))]), vec![Span::raw("         ")]));
    }
    // edits always show their diff: it is the most useful thing on screen; an opened write its content, as all new
    match name {
        "edit" => return [out, diff_rows(arg("old"), arg("new"), t.at.clone(), th, width, limit, &left_out)].concat(),
        "write" if open => return [out, diff_rows("", arg("content"), Some((1, None, None)), th, width, limit, &left_out)].concat(),
        "read" if open && !t.declined() && !t.error => {
            // strip internal "[read #N]" header and draw clean tabular line numbers in a faint gutter
            let raw = t.result.as_deref().unwrap_or_default();
            let raw_lines: Vec<&str> = raw.lines().collect();
            let body = if raw_lines.first().is_some_and(|l| l.starts_with("[read #") && l.ends_with(']')) { &raw_lines[1..] } else { &raw_lines[..] };
            let start_n: usize = t.input["offset"].as_u64().or_else(|| t.input["offset"].as_str().and_then(|s| s.split(',').next()?.parse().ok())).map_or(1, |n| n.max(1) as usize);
            let shown = body.len().min(limit);
            let nw = (start_n + shown).to_string().len().max(2);
            let lang = code_lang_of(arg("path"));
            for (k, l) in body.iter().take(limit).enumerate() {
                let (num, code_str) = match l.split_once('→').filter(|(p, _)| !p.trim().is_empty() && p.trim().bytes().all(|b| b.is_ascii_digit())) {
                    Some((p, rest)) => (p.trim().parse().unwrap_or(start_n + k), rest),
                    None => (start_n + k, *l),
                };
                let mut sp = vec![Span::raw("    "), Span::styled(format!("{num:>nw$} "), st(th.faint))];
                sp.extend(tint_code(&code_str.replace('\t', "    "), lang, th, Style::new()));
                out.push((Line::from(sp), vec![Span::raw(" ".repeat(5 + nw))]));
            }
            if body.len() > limit {
                out.push((Line::from(vec![Span::raw("    "), Span::styled(left_out(body.len() - limit), st(th.faint))]), vec![]));
            }
            return out;
        }
        _ => {}
    }
    let body: Vec<(String, Color)> = match name {
        // an opened subagent: its prompt, then its answer
        "Agent" | "Task" | "helper" if open => prompt.lines().map(|l| (l.to_string(), th.text))
            .chain(t.result.as_deref().unwrap_or_default().lines().map(|l| (l.to_string(), th.dim))).collect(),
        // the to-do list as a checklist, always: it is short and it is the plan
        "TodoWrite" => t.input["todos"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| {
                let (mark, c) = match x["status"].as_str() {
                    Some("completed") => ("☑", th.ok),
                    Some("in_progress") => ("◐", th.accent),
                    _ => ("☐", th.dim),
                };
                (format!("{mark} {}", x["content"].as_str().unwrap_or_default()), c)
            })
            .collect(),
        // a JSON reply laid out, and a line past three screen widths cut: one 4,000-character line of a gh query filled
        // the screen as a wall (design review 5)
        _ if open && !t.unsaid() => {
            // (npm and others open their output with an empty line)
            let raw = t.result.as_deref().unwrap_or_default().trim_start_matches(['\r', '\n']);
            let pretty = raw.trim_start().starts_with(['{', '[']).then(|| serde_json::from_str::<serde_json::Value>(raw).ok()).flatten()
                .and_then(|j| serde_json::to_string_pretty(&j).ok());
            let room = width.max(40) * 3;
            pretty.as_deref().unwrap_or(raw).lines().map(|l| {
                let l = if l.chars().count() > room { format!("{}…", l.chars().take(room).collect::<String>()) } else { l.to_string() };
                (l, if t.error { th.err } else { th.dim })
            }).collect()
        }
        _ => vec![],
    };
    for (l, c) in body.iter().take(limit) {
        let mut spans = gutter();
        spans.push(Span::styled(l.replace('\t', "    "), st(*c)));
        out.push((Line::from(spans), gutter()));
    }
    if body.len() > limit {
        let mut spans = gutter();
        spans.push(Span::styled(left_out(body.len() - limit), st(th.faint)));
        out.push((Line::from(spans), gutter()));
    }
    out
}

/// "1 step", "2 steps": a subagent's calls.
fn steps_n(n: usize) -> String {
    if n == 1 { "1 step".into() } else { format!("{n} steps") }
}

/// "1 line", "2 lines".
fn lines_n(n: usize) -> String {
    if n == 1 { "1 line".into() } else { format!("{n} lines") }
}


/// Just enough markdown for agent replies, read as the window reads it (desktop lib/markdown.tsx): headings, lists, quotes
/// (what is in one is read the same way), code fences, tables, rules, TeX, `code`, **bold**, *italic*.
fn markdown(text: &str, th: &Theme, width: usize) -> Vec<Prefixed> {
    md_blocks(&text.lines().collect::<Vec<_>>(), th, width, 0)
}

/// A code fence's opening line: the columns before it, its mark, how many of them, and what follows. Three or more, and as
/// many close it, so an example with ``` in it stands whole in ````; a line with more backticks after them is a code word
/// in a paragraph ("```x```").
fn fence(line: &str) -> Option<(usize, char, usize, &str)> {
    let t = line.trim_start();
    let mark = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let n = t.chars().take_while(|c| *c == mark).count();
    (n >= 3 && !(mark == '`' && t[n..].contains('`'))).then(|| (line.len() - t.len(), mark, n, t[n..].trim()))
}

fn closes_fence(line: &str, mark: char, n: usize) -> bool {
    let t = line.trim();
    t.len() >= n && t.chars().all(|c| c == mark)
}

/// A line without the first `inset` columns of its indentation: code fenced inside a list's item, whose own that is.
fn without_inset(line: &str, inset: usize) -> &str {
    &line[line.bytes().take(inset).take_while(|b| matches!(b, b' ' | b'\t')).count()..]
}

/// The last fenced code block of a text, as `/copy code` takes it (one still being written too).
pub fn last_code(md: &str) -> Option<String> {
    let (mut last, mut lines) = (None, md.lines());
    while let Some(l) = lines.next() {
        if let Some((inset, mark, n, _)) = fence(l) {
            last = Some(lines.by_ref().take_while(|l| !closes_fence(l, mark, n)).map(|l| without_inset(l, inset)).collect::<Vec<_>>().join("\n"));
        }
    }
    last.filter(|s| !s.trim().is_empty())
}

/// A row that is drawn already (code, a table) moved `by` columns in, as what it belongs to is.
fn moved_in(rows: Vec<Prefixed>, by: usize) -> Vec<Prefixed> {
    if by == 0 {
        return rows;
    }
    rows.into_iter().map(|(mut l, cont)| {
        l.spans.insert(0, Span::raw(" ".repeat(by)));
        (l, cont)
    }).collect()
}

fn md_blocks(lines: &[&str], th: &Theme, width: usize, depth: usize) -> Vec<Prefixed> {
    let mut out: Vec<Prefixed> = Vec::new();
    // how far in a line starts: a tab as four columns, and never past half of a narrow column
    let indent = |l: &str| l.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>().min(width / 2);
    let mut i = 0;
    while i < lines.len() {
        let raw = lines[i];
        i += 1;
        // a table: a row of cells, then a `|---|---|` rule (its outer pipes may be missing, then as many cells in both)
        if let Some(rule) = lines.get(i).filter(|n| is_rule(n)) && (raw.trim_start().starts_with('|') || raw.contains('|') && cells(raw).len() == cells(rule).len()) {
            let piped = raw.trim_start().starts_with('|');
            let mut rows = vec![cells(raw)];
            let align: Vec<char> = cells(rule).iter().map(|c| match (c.starts_with(':'), c.ends_with(':')) { (true, true) => 'c', (false, true) => 'r', _ => 'l' }).collect();
            i += 1;
            while i < lines.len() && if piped { lines[i].trim_start().starts_with('|') } else { lines[i].contains('|') } {
                rows.push(cells(lines[i]));
                i += 1;
            }
            out.extend(moved_in(table(&rows, &align, th, width - indent(raw)), indent(raw)));
            continue;
        }
        if let Some((inset, mark, n, lang)) = fence(raw) {
            let tag = lang.split_whitespace().next();
            let (by, mut rows) = (indent(raw), vec![]);
            let width = width - by;
            // A fence with no language still needs a visible boundary.
            if width >= 8 {
                let label = format!(" {} ", ellipsis(tag.unwrap_or("code"), width - 4));
                let tail = "─".repeat(width.saturating_sub(2 + label.width()));
                rows.push((Line::from(vec![Span::styled("──", st(th.border)), Span::styled(label, st(th.faint)), Span::styled(tail, st(th.border))]), vec![]));
            }
            while i < lines.len() && !closes_fence(lines[i], mark, n) {
                let l = without_inset(lines[i], inset);
                let hang = 1 + l.chars().take_while(|c| c.is_whitespace()).count() + 4;
                rows.extend(code_rows(l, hang, st(th.ink2), tag, th, width));
                i += 1;
            }
            i += 1; // the closing line
            out.extend(moved_in(rows, by));
            continue;
        }
        let t = raw.trim_start();
        if let Some(close) = match t.trim_end() { "$$" => Some("$$"), "\\[" => Some("\\]"), _ => None }
            && let Some(len) = lines[i..].iter().position(|l| l.trim() == close)
        {
            let body = &lines[i..i + len];
            let set: Option<Vec<String>> = body.iter().map(|l| math(l.trim())).collect();
            match set.filter(|_| body.iter().any(|l| looks_like_tex(l, true))) {
                Some(rows) => out.extend(rows.into_iter().map(|m| (Line::from(Span::styled(m, st(th.text).add_modifier(Modifier::ITALIC))), vec![]))),
                None => out.extend(lines[i - 1..=i + len].iter().map(|l| (Line::from(Span::styled(l.to_string(), st(th.text))), vec![]))),
            }
            i += len + 1;
            continue;
        }
        if t.len() >= 3 && ["-", "*", "_"].iter().any(|c| t.trim_end().chars().all(|x| c.starts_with(x))) {
            out.push((Line::from(Span::styled("─".repeat(width.max(1)), st(th.border))), vec![]));
            continue;
        }
        if t.starts_with('>') {
            // a quote's lines behind one bar, what is in them read as an answer's are: a list, code, a quote of its own (its
            // text was drawn as written). GitHub's "[!NOTE]" is its title
            let mut quoted = vec![];
            i -= 1;
            while let Some(q) = lines.get(i).and_then(|l| l.trim_start().strip_prefix('>')) {
                quoted.push(q.strip_prefix(' ').unwrap_or(q));
                i += 1;
            }
            let title = quoted[0].trim().strip_prefix("[!").and_then(|k| k.strip_suffix(']')).filter(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_uppercase()))
                .map(|k| format!("**{}{}**", &k[..1], k[1..].to_lowercase()));
            if let Some(t) = &title {
                quoted[0] = t;
            }
            let bar = || Span::styled(BAR, st(th.accent));
            let rows = if depth < 8 && width > 12 { md_blocks(&quoted, th, width - BAR.width(), depth + 1) } else { quoted.iter().map(|l| (Line::from(inline(l, th)), vec![])).collect() };
            out.extend(rows.into_iter().map(|(mut l, mut cont)| {
                for w in l.spans.iter_mut().filter(|w| w.style.fg == Some(th.text)) {
                    w.style = w.style.fg(th.ink2);
                }
                l.spans.insert(0, bar());
                cont.insert(0, bar());
                (l, cont)
            }));
            continue;
        }
        // the words of a line in rows: `<br>` starts another under the first one's words (`hang`)
        let words = |lead: Vec<Span<'static>>, text: &str, hang: usize| -> Vec<Prefixed> {
            let cont = if hang > 0 { vec![Span::raw(" ".repeat(hang))] } else { vec![] };
            split_br(text).into_iter().enumerate().map(|(k, part)| (Line::from([if k == 0 { lead.clone() } else { cont.clone() }, inline(part, th)].concat()), cont.clone())).collect()
        };
        let by = indent(raw);
        let pad = Span::raw(" ".repeat(by));
        if let Some(h) = t.strip_prefix('#').filter(|h| h.trim_start_matches('#').starts_with(char::is_whitespace)) {
            if out.last().is_some_and(|(l, _)| l.width() > 0) {
                out.push((Line::default(), vec![]));
            }
            let level = 1 + h.bytes().take_while(|&b| b == b'#').count();
            // "## Title ##": the marks after a space are none of its words
            let title = h.trim_start_matches('#').trim();
            let title = Some(title.trim_end_matches('#')).filter(|t| t.ends_with(' ')).map_or(title, str::trim_end);
            let (mark, style) = match level {
                1 => ("▍ ", st(th.text).add_modifier(Modifier::BOLD)),
                2 => ("▎ ", st(th.text).add_modifier(Modifier::BOLD)),
                _ => ("", st(th.ink2).add_modifier(Modifier::BOLD)),
            };
            let mut spans = vec![];
            if !mark.is_empty() {
                spans.push(Span::styled(mark, st(th.accent)));
            }
            spans.extend(inline(title, th).into_iter().map(|s| {
                let ink = if s.style.fg == Some(th.text) { style } else { s.style.add_modifier(Modifier::BOLD) };
                s.style(ink)
            }));
            out.push((Line::from(spans), vec![Span::raw(if mark.is_empty() { "" } else { "  " })]));
        } else if let Some((num, item)) = t.split_once([' ', '\t']).filter(|(n, _)| (2..=4).contains(&n.len()) && n.ends_with(['.', ')']) && n[..n.len() - 1].bytes().all(|b| b.is_ascii_digit())) {
            out.extend(words(vec![pad, Span::styled(format!("{num} "), st(th.dim))], item.trim_start(), by + num.len() + 1));
        } else if let Some(item) = t.strip_prefix(['-', '*', '+']).and_then(|r| r.strip_prefix([' ', '\t'])) {
            let (mark, item) = match item.get(..4) {
                Some("[x] " | "[X] ") => (Span::styled("☑ ", st(th.ok)), &item[4..]),
                Some("[ ] ") => (Span::styled("☐ ", st(th.faint)), &item[4..]),
                _ => (Span::styled("• ", st(th.dim)), item),
            };
            out.extend(words(vec![pad, mark], item.trim_start(), by + 2));
        } else {
            // more of an item, or a paragraph: its rows under each other (a backslash that ends one only breaks the line)
            let t = t.strip_suffix('\\').filter(|b| !b.ends_with('\\') && lines.get(i).is_some_and(|n| !n.trim().is_empty())).unwrap_or(t);
            out.extend(words(if by > 0 { vec![pad] } else { vec![] }, t, by));
        }
    }
    out
}

/// A line cut where it says `<br>`, but not in a code word.
fn split_br(text: &str) -> Vec<&str> {
    let (mut out, mut from, mut at, mut code) = (vec![], 0, 0, false);
    while let Some(k) = text[at..].find(['`', '<']) {
        at += k;
        let tag = ["<br>", "<br/>", "<br />"].into_iter().find(|t| text[at..].starts_with(t)).filter(|_| !code);
        match tag {
            Some(t) => {
                out.push(text[from..at].trim_end());
                at += t.len();
                from = at + (text[at..].len() - text[at..].trim_start().len());
                at = from;
            }
            None => {
                code ^= text[at..].starts_with('`');
                at += 1;
            }
        }
    }
    out.push(&text[from..]);
    out
}

/// Inline markdown: handles nested **`code`** without leaking bold across the rest of the line, keeping `code` literal.
/// "***both***" is bold and italic, "``a ` b``" one code word, and a mark behind a backslash is only itself.
fn inline(s: &str, th: &Theme) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let (mut bold, mut both) = (false, false);
    let mut buf = String::new();
    let flush_buf = |buf: &mut String, bold: bool, both: bool, spans: &mut Vec<Span<'static>>| {
        if buf.is_empty() { return; }
        let seg = std::mem::take(buf);
        let style = if bold { st(th.text).add_modifier(Modifier::BOLD) } else { st(th.text) };
        let style = if both { style.add_modifier(Modifier::ITALIC) } else { style };
        // plain words, most of a reply: nothing below would change them
        if !seg.bytes().any(|b| b"[$\\&<~*_".contains(&b)) && !seg.contains("://") {
            spans.push(Span::styled(seg, style));
            return;
        }
        for (text, url) in links(&seg) {
            if url.is_some() {
                spans.push(Span::styled(text, style.fg(th.accent).add_modifier(Modifier::UNDERLINED)));
                continue;
            }
            for (run, maths) in tex(&text) {
                if maths {
                    spans.push(Span::styled(run, style.add_modifier(Modifier::ITALIC)));
                    continue;
                }
                let run = put_by(&run);
                let struck = run.matches("~~").count() % 2 == 0;
                for (k, piece) in if struck { run.split("~~").collect() } else { vec![run.as_str()] }.into_iter().enumerate() {
                    let base = if k % 2 == 1 { style.add_modifier(Modifier::CROSSED_OUT) } else { style };
                    for (part, em) in emphasis(piece) {
                        spans.push(Span::styled(said_plain(&part), if em { base.add_modifier(Modifier::ITALIC) } else { base }));
                    }
                }
            }
        }
    };
    let mut rest = s;
    // no closing `**` further on: not looked for again at each one that opens (a long text of them took its length squared)
    let mut unclosed = false;
    while !rest.is_empty() {
        if rest.starts_with('`') {
            let n = rest.bytes().take_while(|b| *b == b'`').count();
            let after = &rest[n..];
            // as many backticks close it
            let mut at = 0;
            let end = loop {
                let Some(k) = after[at..].find('`').map(|k| at + k) else { break None };
                let run = after[k..].bytes().take_while(|b| *b == b'`').count();
                if run == n { break Some(k); }
                at = k + run;
            };
            if let Some(end) = end {
                flush_buf(&mut buf, bold, both, &mut spans);
                let mut cs = Style::new().fg(th.text).bg(th.field);
                if bold { cs = cs.add_modifier(Modifier::BOLD); }
                spans.push(Span::styled(if n > 1 { after[..end].trim() } else { &after[..end] }.to_string(), cs));
                rest = &after[end + n..];
            } else {
                buf.push_str(&rest[..n]);
                rest = after;
            }
            continue;
        }
        // a link whole: `links` reads it, the marks in its title with it
        if let Some((_, _, len)) = rest.starts_with('[').then(|| link_at(rest, buf.ends_with('!'))).flatten() {
            buf.push_str(&rest[..len]);
            rest = &rest[len..];
            continue;
        }
        // a mark behind a backslash: both go on, `put_by` takes the backslash out where the words are read
        if rest.starts_with('\\') && rest[1..].starts_with(['*', '`']) {
            buf.push_str(&rest[..2]);
            rest = &rest[2..];
            continue;
        }
        // the star of an italic word that ends with the bold ("**a *b***")
        if bold && !both && rest.starts_with("***") && !rest.starts_with("****") && buf.matches('*').count() % 2 == 1 {
            buf.push('*');
            rest = &rest[1..];
            continue;
        }
        if let Some(after) = rest.strip_prefix("**") {
            let closes = |a: &str| a.match_indices("**").any(|(k, _)| k > 0 && !a[..k].ends_with(char::is_whitespace));
            if bold || (!unclosed && !after.starts_with(char::is_whitespace) && closes(after)) {
                flush_buf(&mut buf, bold, both, &mut spans);
                // the third star of "***" is the italic one's: it opens after the bold and closes before it
                let third = after.starts_with('*') && if bold { both } else { !after[1..].starts_with(['*', ' ']) && after[1..].contains("***") };
                both = if bold { false } else { third };
                bold = !bold;
                rest = if third { &after[1..] } else { after };
                continue;
            }
            unclosed |= !bold && !after.starts_with(char::is_whitespace);
        }
        // on to the next byte that can be a mark (all ASCII, so never inside a character)
        let first = rest.chars().next().map_or(0, char::len_utf8);
        let to = first + rest[first..].bytes().position(|b| b"`[\\*".contains(&b)).unwrap_or(rest.len() - first);
        buf.push_str(&rest[..to]);
        rest = &rest[to..];
    }
    flush_buf(&mut buf, bold, both, &mut spans);
    spans.retain(|s| !s.content.is_empty());
    spans
}

/// The marks a backslash makes plain (`put_by`), each held as a noncharacter (Unicode's, no text has one) until its words are read.
const PLAIN_MARKS: [char; 10] = ['*', '_', '~', '`', '#', '|', '<', '>', '&', '$'];

/// Words without the few tags and entities answers use for want of a mark ("H<sub>2</sub>O", "a &lt; b"), and with each
/// mark behind a backslash held apart, so that emphasis does not take it.
fn put_by(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    'next: while let Some(k) = rest.find(['\\', '&', '<']) {
        out.push_str(&rest[..k]);
        rest = &rest[k..];
        if let Some(i) = rest.strip_prefix('\\').and_then(|r| PLAIN_MARKS.iter().position(|m| r.starts_with(*m))) {
            out.extend(char::from_u32(0xFDD0 + i as u32));
            rest = &rest[2..];
            continue;
        }
        for (mark, said) in [("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&#39;", "'"), ("&nbsp;", " ")] {
            if let Some(r) = rest.strip_prefix(mark) {
                out.push_str(said);
                rest = r;
                continue 'next;
            }
        }
        for (open, close, said) in [("<kbd>", "</kbd>", ""), ("<sub>", "</sub>", ""), ("<sup>", "</sup>", "^")] {
            if let Some((what, r)) = rest.strip_prefix(open).and_then(|r| r.split_once(close)).filter(|(w, _)| !w.is_empty() && !w.contains('<')) {
                out.push_str(said);
                out.push_str(what);
                rest = r;
                continue 'next;
            }
        }
        out.push_str(&rest[..1]);
        rest = &rest[1..];
    }
    out + rest
}

fn said_plain(s: &str) -> String {
    s.chars().map(|c| (c as u32).checked_sub(0xFDD0).and_then(|i| PLAIN_MARKS.get(i as usize)).copied().unwrap_or(c)).collect()
}

/// Text split into plain runs and simple maths (true), the maths as text (`math`) without its `$$…$$`, `\(…\)`, `\[…\]`
/// or `$…$` fences. Only what reads as TeX counts (`looks_like_tex`): shell and regular expressions use the same marks
/// ("$XDG_CONFIG_HOME/$APP_NAME", "cd $(git rev-parse …)/$DIR", "kill $$", "\(abc\)" in a BRE), and a formula `math` cannot
/// set stays as written, fences and all: half-converted TeX reads worse than its source. A `$…$` also counts only as Pandoc
/// reads it (no space inside either `$`, no digit after the closing one, design review 13). Beside a formula, a small one is
/// one too ("attempt $n$ is $t_n = 2^{n-1}$"): alone, "a $x$ variable" stays as it is (review 55).
fn tex(s: &str) -> Vec<(String, bool)> {
    let sure = tex_runs(s, false);
    if sure.iter().any(|r| r.1) { tex_runs(s, true) } else { sure }
}

fn tex_runs(s: &str, small: bool) -> Vec<(String, bool)> {
    let (mut out, mut plain, mut rest) = (vec![], String::new(), s);
    while let Some(at) = rest.find(['$', '\\']) {
        let fence = [("$$", "$$"), ("\\(", "\\)"), ("\\[", "\\]"), ("$", "$")].into_iter().find(|(o, _)| rest[at..].starts_with(o));
        let found = fence.and_then(|(o, c)| {
            let from = at + o.len();
            let end = from + rest[from..].find(c)?;
            let body = &rest[from..end];
            let pandoc = o != "$" || !(body.starts_with([' ', '(', '{']) || body.ends_with(' ') || rest[end + 1..].starts_with(|d: char| d.is_ascii_digit()));
            if pandoc && (looks_like_tex(body, o == "$$") || small && small_tex(body)) { math(body).map(|m| (m, end + c.len())) } else { None }
        });
        match found {
            Some((m, end)) => {
                plain.push_str(&rest[..at]);
                out.push((std::mem::take(&mut plain), false));
                out.push((m, true));
                rest = &rest[end..];
            }
            None => {
                let step = at + 1; // `$` and `\` are one byte
                plain.push_str(&rest[..step]);
                rest = &rest[step..];
            }
        }
    }
    plain.push_str(rest);
    out.push((plain, false));
    out.retain(|(t, _)| !t.is_empty());
    out
}

/// TeX and not shell or a pattern: a command (`\Theta`) or a braced index or power (`_{`, `^{`); a bare `^` only in a
/// display formula (`display`: `$$`), as "/^start$/,/^end$/" and "$x^2$y" are patterns and shell. Words, a lone `_` and
/// brackets are not enough: "$HOME_DIR/$X", "$(cmd)" and "\(abc\)" read as maths with them.
fn looks_like_tex(body: &str, display: bool) -> bool {
    (display && body.contains('^')) || body.contains("_{") || body.contains("^{") || body.as_bytes().windows(2).any(|w| w[0] == b'\\' && w[1].is_ascii_alphabetic())
}

/// A formula of a letter or few ("n", "t_n", "n = 3"), where the text beside it has one that is sure.
fn small_tex(body: &str) -> bool {
    let mut c = body.chars();
    c.next().is_some_and(|f| f.is_ascii_alphabetic()) && body.len() <= 24 && body.chars().all(|c| c.is_ascii_alphanumeric() || " _^+-=<>.,()'".contains(c))
        && (body.len() == 1 || body.contains(['_', '^', '+', '=', '<', '>', '(']))
}

/// TeX as text: Greek letters and symbols as Unicode, powers raised where every character has a raised form (`2^{n-1}` as
/// 2ⁿ⁻¹, `x^{ab}` as x^ab, `x^{a+b}` as x^(a+b)), `\frac{a+b}{2}` as (a+b)/2, a sum with its bounds. None for what has no
/// form in a line (a matrix, an aligned block, a command not known here). Braces were dropped without a word until 0.17:
/// `2^{n-1}` read "2^n-1", another number (review 55).
fn math(body: &str) -> Option<String> {
    let (out, rest) = tex_text(body.trim(), 0)?;
    rest.is_empty().then(|| beside(&out).split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The marks `tex_command` puts round a fraction and a root, until all of the formula is there (`beside`).
const FRACTION: char = '\u{e000}';
const ROOT: char = '\u{e001}';
const END: char = '\u{e002}';

/// Those marks taken out: a fraction or a root that touches something gets what keeps its value, brackets or a space.
/// `2\frac{1}{2}` read "21/2", and `\sqrt{2}x` and `\sqrt{2x}` both "√2x" (review 55).
fn beside(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let (mut out, mut open) = (String::new(), vec![]);
    for (i, x) in c.iter().enumerate() {
        match *x {
            FRACTION | ROOT => open.push((*x, out.len())),
            END => {
                let Some((mark, at)) = open.pop() else { continue };
                let next = c.get(i + 1).copied().unwrap_or(' ');
                let raised = "^_!⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽ⁿ₀₁₂₃₄₅₆₇₈₉".contains(next);
                let touches = next.is_alphanumeric() || matches!(next, '(' | '[' | '√' | '∑' | '∏' | '∫' | FRACTION | ROOT);
                let (was, far) = (out[..at].chars().next_back().unwrap_or(' '), out[..at].trim_end());
                let whole = |t: &str| t.chars().all(|c| c.is_ascii_digit() || c == '/');
                if mark == ROOT && touches && !raised {
                    out.push(' ');
                } else if mark == FRACTION && was.is_ascii_digit() && !touches && !raised && whole(&out[at..]) {
                    // a mixed number: two and a half
                    out.insert(at, ' ');
                } else if raised || mark == FRACTION && (touches || was.is_alphanumeric() || matches!(was, ')' | ']' | '\'') || far.ends_with(['/', '÷'])
                    || ["log", "ln", "exp", "sin", "cos", "tan", "gcd"].iter().any(|f| far.strip_suffix(f).is_some_and(|b| !b.ends_with(char::is_alphabetic)))) {
                    out.insert(at, '(');
                    out.push(')');
                }
            }
            x => out.push(x),
        }
    }
    out
}

/// `rest` as text up to the brace that closes it (`depth` over 0) or its end, and what is left after that.
fn tex_text(mut rest: &str, depth: u8) -> Option<(String, &str)> {
    let mut out = String::new();
    while let Some(c) = rest.chars().next() {
        match c {
            '}' if depth > 0 => return Some((out, &rest[1..])),
            '}' | '&' => return None,
            '{' | '\\' => {
                let (t, r) = tex_arg(rest, depth)?;
                out.push_str(&t);
                rest = r;
            }
            '_' | '^' => {
                let (t, r) = tex_arg(&rest[1..], depth)?;
                out.push_str(&shifted(c, &t));
                rest = r;
            }
            _ => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    (depth == 0).then_some((out, ""))
}

/// The one thing at the start of `rest`: a group, a command with what it takes, or a character.
fn tex_arg(rest: &str, depth: u8) -> Option<(String, &str)> {
    let rest = rest.trim_start();
    match rest.chars().next()? {
        _ if depth > 12 => None,
        '{' => tex_text(&rest[1..], depth + 1),
        '\\' => tex_command(&rest[1..], depth),
        '}' | '&' => None,
        c => Some((c.to_string(), &rest[c.len_utf8()..])),
    }
}

fn tex_command(rest: &str, depth: u8) -> Option<(String, &str)> {
    const NAMES: [(&str, &str); 95] = [("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ε"), ("varepsilon", "ε"), ("zeta", "ζ"),
        ("eta", "η"), ("theta", "θ"), ("iota", "ι"), ("kappa", "κ"), ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"), ("pi", "π"), ("rho", "ρ"),
        ("sigma", "σ"), ("tau", "τ"), ("phi", "φ"), ("varphi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"), ("Gamma", "Γ"), ("Delta", "Δ"),
        ("Theta", "Θ"), ("Lambda", "Λ"), ("Xi", "Ξ"), ("Pi", "Π"), ("Sigma", "Σ"), ("Phi", "Φ"), ("Psi", "Ψ"), ("Omega", "Ω"), ("times", "×"),
        ("cdot", "·"), ("le", "≤"), ("leq", "≤"), ("ge", "≥"), ("geq", "≥"), ("ne", "≠"), ("neq", "≠"), ("to", "→"), ("infty", "∞"), ("approx", "≈"),
        ("in", "∈"), ("notin", "∉"), ("subset", "⊂"), ("subseteq", "⊆"), ("cup", "∪"), ("cap", "∩"), ("emptyset", "∅"), ("forall", "∀"), ("exists", "∃"),
        ("pm", "±"), ("div", "÷"), ("ldots", "…"), ("dots", "…"), ("cdots", "…"), ("rightarrow", "→"), ("leftarrow", "←"), ("Rightarrow", "⇒"), ("implies", "⇒"),
        ("iff", "⇔"), ("mid", "|"), ("sim", "~"), ("propto", "∝"), ("equiv", "≡"), ("lfloor", "⌊"), ("rfloor", "⌋"), ("lceil", "⌈"), ("rceil", "⌉"),
        ("partial", "∂"), ("nabla", "∇"), ("ell", "ℓ"), ("circ", "∘"), ("ll", "≪"), ("gg", "≫"), ("land", "∧"), ("lor", "∨"), ("neg", "¬"),
        // names of functions, read as words
        ("log", "log"), ("ln", "ln"), ("exp", "exp"), ("sin", "sin"), ("cos", "cos"), ("tan", "tan"), ("gcd", "gcd"), ("bmod", "mod"), ("deg", "deg"),
        // the size of a bracket and spaces have no form here
        ("left", ""), ("right", ""), ("quad", " "), ("qquad", " "), ("displaystyle", "")];
    let name = &rest[..rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len())];
    if name.is_empty() {
        let c = rest.chars().next()?;
        let t = match c { ',' | ';' | ':' | ' ' => " ".to_string(), '!' => String::new(), '{' | '}' | '%' | '$' | '#' | '_' | '&' => c.to_string(), '|' => "‖".into(), _ => return None };
        return Some((t, &rest[c.len_utf8()..]));
    }
    let after = &rest[name.len()..];
    // whole as they are: a letter, a number, a name, with what is raised or lowered on it
    let plain = |t: &str| t.chars().all(|c| c.is_alphanumeric() || "._^√∞⁺⁻⁼⁽⁾".contains(c) || matches!(c, ROOT | END));
    let one = |t: &str| if plain(t) { t.to_string() } else { format!("({t})") };
    // several things beside each other ("2x", "x²y"): over a line they stand as they are, under one and under a root not
    let several = |t: &str| {
        let kind = |c: char| if c.is_ascii_digit() || c == '.' { 1 } else if c.is_alphabetic() && c != 'ⁿ' { 2 } else if c.is_alphanumeric() { 3 } else { 0 };
        t.chars().zip(t.chars().skip(1)).any(|(a, b)| matches!((kind(a), kind(b)), (1, 2) | (2, 1) | (3, 1) | (3, 2)))
    };
    let under = |t: &str| if plain(t) && !several(t) { t.to_string() } else { format!("({t})") };
    match name {
        "text" | "mathrm" | "textbf" | "textit" | "mathbf" | "mathit" | "operatorname" | "mathcal" | "mathsf" | "mathtt" | "mbox" => {
            let body = after.trim_start().strip_prefix('{')?;
            let end = body.find('}')?;
            (!body[..end].contains(['{', '\\'])).then(|| (body[..end].to_string(), &body[end + 1..]))
        }
        "mathbb" => {
            let (t, r) = tex_arg(after, depth)?;
            let set = [("R", "ℝ"), ("N", "ℕ"), ("Z", "ℤ"), ("Q", "ℚ"), ("C", "ℂ"), ("P", "ℙ")].into_iter().find(|(k, _)| *k == t).map_or(t.clone(), |(_, v)| v.to_string());
            Some((set, r))
        }
        "frac" | "dfrac" | "tfrac" => {
            let (a, r) = tex_arg(after, depth)?;
            let (b, r) = tex_arg(r, depth)?;
            Some((format!("{FRACTION}{}/{}{END}", one(a.trim()), under(b.trim())), r))
        }
        "sqrt" if !after.starts_with('[') => {
            let (t, r) = tex_arg(after, depth)?;
            Some((format!("{ROOT}√{}{END}", under(t.trim())), r))
        }
        "sum" | "prod" | "int" | "lim" | "max" | "min" => {
            let sign = match name { "sum" => "∑", "prod" => "∏", "int" => "∫", n => n };
            let (mut low, mut high, mut r) = (None, None, after);
            while let Some(k) = r.chars().next().filter(|k| matches!(k, '_' | '^')) {
                let (t, left) = tex_arg(&r[1..], depth)?;
                *(if k == '_' { &mut low } else { &mut high }) = Some(t);
                r = left;
            }
            let bounds = match (low, high) { (Some(l), Some(h)) => format!("({l}…{h}) "), (Some(l), None) => format!("({l}) "), (None, Some(h)) => format!("(…{h}) "), (None, None) => String::new() };
            Some((format!("{sign}{bounds}"), r))
        }
        _ => NAMES.iter().find(|(n, _)| *n == name).map(|(_, t)| (t.to_string(), after)),
    }
}

/// `t` as a power (`^`) or an index (`_`): in the raised or lowered characters where each has one, else after its mark, in
/// brackets where it is more than a name or a number.
fn shifted(mark: char, t: &str) -> String {
    let t = t.trim();
    let of = |from: &str, to: &str| {
        let to: Vec<char> = to.chars().collect();
        t.chars().map(|c| from.chars().position(|f| f == c).map(|i| to[i])).collect::<Option<String>>().filter(|s| !s.is_empty())
    };
    let small = if mark == '^' { of("0123456789+-=()n∘", "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿ°") } else { of("0123456789", "₀₁₂₃₄₅₆₇₈₉") };
    small.unwrap_or_else(|| if t.chars().all(|c| c.is_alphanumeric() || c == '*' || c == '\'') { format!("{mark}{t}") } else { format!("{mark}({t})") })
}

/// Text split into plain runs and `*emphasised*` or `_emphasised_` ones (true), without their marks. A mark counts only
/// where emphasis can start or end: not before or after a space, and not inside a word, so `a * b`, `2*3*4`, `*.rs`,
/// `snake_case` and `__init__` stay as they are.
fn emphasis(s: &str) -> Vec<(String, bool)> {
    let c: Vec<char> = s.chars().collect();
    let beside = |m: char, x: Option<&char>| x.is_none_or(|x| !(x.is_alphanumeric() || m == '_' && *x == '_'));
    let opens = |i: usize| matches!(c[i], '*' | '_') && c.get(i + 1).is_some_and(|n| !n.is_whitespace() && *n != c[i]) && beside(c[i], i.checked_sub(1).map(|p| &c[p]));
    let closes = |m: char, i: usize| c[i] == m && !c[i - 1].is_whitespace() && c[i - 1] != m && beside(m, c.get(i + 1));
    let (mut out, mut plain, mut i) = (vec![], String::new(), 0);
    // a mark with no close further on is not looked for again
    let mut open: Vec<char> = vec!['*', '_'];
    while i < c.len() {
        if open.contains(&c[i]) && opens(i) {
            if let Some(end) = (i + 2..c.len()).find(|&k| closes(c[i], k)) {
                out.push((std::mem::take(&mut plain), false));
                out.push((c[i + 1..end].iter().collect(), true));
                i = end + 1;
                continue;
            }
            open.retain(|m| *m != c[i]);
        }
        plain.push(c[i]);
        i += 1;
    }
    out.push((plain, false));
    out.retain(|(t, _)| !t.is_empty());
    out
}

/// Text split into plain runs and links: `[title](https://...)` as its title, a bare http(s) address as itself.
fn links(s: &str) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = vec![];
    let mut text = String::new();
    let mut rest = s;
    let flush = |text: &mut String, out: &mut Vec<(String, Option<String>)>| {
        // bare addresses inside plain text
        let mut t = text.as_str();
        while let Some(at) = [t.find("https://"), t.find("http://")].into_iter().flatten().min() {
            let end = t[at..].find(|c: char| c.is_whitespace() || matches!(c, '<' | '>')).map_or(t.len(), |e| at + e);
            // what ends the sentence is none of it, but a bracket it opened itself is ("…/wiki/Rust_(lang)")
            let mut url = &t[at..end];
            while let Some(c) = url.chars().last().filter(|c| matches!(c, '.' | ',' | ';' | ':' | '!' | '?') || *c == ')' && url.matches('(').count() < url.matches(')').count()) {
                url = &url[..url.len() - c.len_utf8()];
            }
            if !safe_url(url) {
                break;
            }
            let (before, after) = (&t[..at], &t[at + url.len()..]);
            // "<https://…>": the brackets are its marks
            let (before, after) = before.strip_suffix('<').zip(after.strip_prefix('>')).unwrap_or((before, after));
            out.push((before.to_string(), None));
            out.push((url.to_string(), Some(url.to_string())));
            t = after;
        }
        out.push((t.to_string(), None));
        text.clear();
    };
    while let Some(open) = rest.find('[') {
        match link_at(&rest[open..], rest[..open].ends_with('!')) {
            Some((title, url, len)) => {
                // a picture's "!" goes with its marks: it is its words here
                text.push_str(rest[..open].strip_suffix('!').unwrap_or(&rest[..open]));
                flush(&mut text, &mut out);
                out.push((title, url));
                rest = &rest[open + len..];
            }
            None => {
                text.push_str(&rest[..open + 1]);
                rest = &rest[open + 1..];
            }
        }
    }
    text.push_str(rest);
    flush(&mut text, &mut out);
    out
}

/// The `[title](address)` that `s` starts with: its title without marks of its own ("[`main.rs`](src/main.rs)"), where it
/// goes (None: a file here, its path in the title), and how long it is. `picture`: it is one, whose title may be missing.
fn link_at(s: &str, picture: bool) -> Option<(String, Option<String>, usize)> {
    // (a title of 2,000 at most: a line of brackets is not read to its end at each of them)
    let close = s.as_bytes().windows(2).take(2000).position(|w| w == b"](")?;
    // the bracket that ends the address, past those it holds itself
    let mut deep = 0;
    let end = close + 2 + s[close + 2..].char_indices().take(2048).find(|(_, c)| { deep += i32::from(*c == '(') - i32::from(*c == ')'); deep < 0 || c.is_whitespace() })?.0;
    let (title, url) = (s[1..close].replace(['`'], "").replace("**", ""), &s[close + 2..end]);
    let title = if title.is_empty() && picture { url.to_string() } else { title };
    if deep >= 0 || title.is_empty() || title.contains('[') {
        return None;
    }
    if safe_url(url) {
        return Some((title, Some(url.to_string()), end + 1));
    }
    // A project reference is readable text, never an OSC 8 link or a file to launch.
    let path = url.strip_prefix("./").unwrap_or(url);
    let file = path.split('#').next()?.rsplit('/').next()?;
    if !file.contains('.') || path.starts_with('/') || path.contains("..") || !path.chars().all(|c| c.is_alphanumeric() || "-._/#:".contains(c)) {
        return None;
    }
    // (named once: "src/retry.ts:14 (src/retry.ts)" said it twice, review 55)
    Some((if title.contains(path) { title } else { format!("{title} ({url})") }, None, end + 1))
}

/// An address safe to hand to a terminal or a browser: http(s), printable ASCII, no spaces or control characters (it
/// goes into an escape sequence, so nothing in it may end one).
pub fn safe_url(u: &str) -> bool {
    (u.starts_with("https://") || u.starts_with("http://")) && u.len() > 8 && u.len() < 2048 && u.bytes().all(|b| b.is_ascii_graphic())
}

/// Every link in the agent's replies on screen (`rows`: the block on each row): (what is shown, where it goes).
fn links_in(s: &Session, rows: &[Option<usize>]) -> Vec<(String, String)> {
    let mut on: Vec<usize> = rows.iter().flatten().copied().collect();
    on.dedup();
    on.into_iter().filter_map(|i| if let Some(Block::Text { text, .. }) = s.blocks.get(i) { Some(reply_links(text)) } else { None }).flatten().collect()
}

/// A reply's links as drawn: bold marks out first, as `inline` takes them out before it finds links. A bare address in
/// **bold** carried the closing marks into its address ("…/pull/1437**": a 404 from cmd-click and Copy Link, 2026-11-09).
fn reply_links(text: &str) -> Vec<(String, String)> {
    links(&text.replace("**", " ")).into_iter().filter_map(|(text, url)| url.map(|u| (text, u))).collect()
}

/// Makes the drawn links real terminal hyperlinks (OSC 8: cmd-click opens them where the terminal supports it) and
/// returns where each one is, for a click to open it. A link is a run of underlined cells; its address is that of the
/// first link whose title contains the run (a title wrapped over two rows is two runs, both found).
fn link_cells(buf: &mut ratatui::buffer::Buffer, area: Rect, links: &[(String, String)]) -> Vec<(Rect, String)> {
    use ratatui::buffer::CellDiffOption;
    let mut found = vec![];
    if links.is_empty() {
        return found;
    }
    for y in area.top()..area.bottom() {
        let mut x = area.left();
        while x < area.right() {
            if !buf[(x, y)].modifier.contains(Modifier::UNDERLINED) {
                x += 1;
                continue;
            }
            let start = x;
            while x < area.right() && buf[(x, y)].modifier.contains(Modifier::UNDERLINED) {
                x += 1;
            }
            let run: String = (start..x).map(|c| buf[(c, y)].symbol().to_string()).collect();
            let Some((_, url)) = links.iter().find(|(t, _)| !run.trim().is_empty() && t.contains(run.trim())) else { continue };
            // each cell opens and closes the link itself: ratatui writes only the cells that changed, and an opening on
            // the first cell without the closing on the last left everything drawn after it a link, underlined by the
            // terminal (2026-11-11). The id joins the cells into one link for the terminal's hover
            let id = url.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
            let mut c = start;
            while c < x {
                let sym = buf[(c, y)].symbol().to_string();
                let w = std::num::NonZeroU16::new(sym.width().max(1) as u16).expect("at least 1");
                buf[(c, y)].set_symbol(&format!("\x1b]8;id={id:x};{url}\x1b\\{sym}\x1b]8;;\x1b\\")).set_diff_option(CellDiffOption::ForcedWidth(w));
                c += w.get(); // a wide character's second cell stays as ratatui left it
            }
            found.push((Rect::new(start, y, x - start, 1), url.clone()));
        }
    }
    found
}

/// A table row's cells: `| a | b |` -> ["a", "b"].
fn cells(row: &str) -> Vec<String> {
    let r = row.trim();
    let r = r.strip_prefix('|').unwrap_or(r);
    let r = r.strip_suffix('|').unwrap_or(r);
    // A shell pipeline in an inline code span is one cell; an escaped pipe is literal, there too.
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut code = false;
    let mut chars = r.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '`' => { code = !code; cell.push(c); }
            '\\' if chars.peek() == Some(&'|') => cell.extend(chars.next()),
            '|' if !code => { cells.push(cell.trim().to_string()); cell.clear(); }
            _ => cell.push(c),
        }
    }
    cells.push(cell.trim().to_string());
    cells
}

/// The `|---|:---:|` line under a table's header (its outer pipes may be missing).
fn is_rule(line: &str) -> bool {
    let c = cells(line);
    line.contains('|') && !c.is_empty() && c.iter().all(|x| x.contains('-') && x.chars().all(|ch| matches!(ch, '-' | ':' | ' ')))
}

/// Extension/info-string -> normalized language id for CLI syntax tinting.
fn code_lang_of(path_or_tag: &str) -> Option<&'static str> {
    let ext = path_or_tag.rsplit('.').next().unwrap_or(path_or_tag).trim().to_ascii_lowercase();
    match ext.as_str() {
        "rs" | "rust" => Some("rs"),
        "py" | "python" => Some("py"),
        "ts" | "tsx" | "typescript" | "js" | "jsx" | "javascript" => Some("js"),
        "go" | "golang" => Some("go"),
        "sh" | "bash" | "zsh" | "shell" => Some("sh"),
        "sql" => Some("sql"),
        "yaml" | "yml" | "toml" | "json" => Some("data"),
        "md" | "markdown" | "txt" | "text" | "plain" | "diff" => Some("plain"),
        _ => None,
    }
}

/// Lightweight 4-token syntax tinting matching Desktop's quiet palette (keywords in accent, strings warm ochre,
/// numbers plum, comments faint italic); markdown/text stay plain.
fn tint_code(text: &str, lang: Option<&str>, th: &Theme, bg: Style) -> Vec<Span<'static>> {
    if lang == Some("plain") || text.len() > 1200 {
        return vec![Span::styled(text.to_string(), bg.fg(th.ink2))];
    }
    let light = LIGHT_ON.load(std::sync::atomic::Ordering::Relaxed);
    let str_c = if light { hex(0x7a5a1c) } else { hex(0xd6b878) };
    let num_c = if light { hex(0x8a4a6b) } else { hex(0xd9a0c0) };
    let hash_comment = matches!(lang, Some("py" | "sh" | "data"));
    let dash_comment = lang == Some("sql");
    let data_only = lang == Some("data");
    const KW: &[&str] = &["fn", "let", "mut", "const", "var", "function", "return", "if", "else", "for", "while", "loop", "match", "in", "of",
        "import", "export", "from", "as", "use", "pub", "struct", "enum", "impl", "trait", "type", "interface", "class", "def", "self", "this",
        "new", "await", "async", "try", "catch", "except", "finally", "raise", "throw", "true", "false", "null", "None", "True", "False", "nil",
        "package", "func", "go", "defer", "break", "continue", "switch", "case", "default", "where", "with", "yield", "elif", "lambda", "pass", "not", "and", "or"];
    const SQL_KW: &[&str] = &["select", "from", "where", "join", "left", "right", "inner", "outer", "on", "insert", "into", "values", "update", "set",
        "delete", "create", "table", "index", "alter", "drop", "order", "by", "group", "having", "limit", "offset", "distinct", "as", "and", "or", "not", "null", "is", "in"];
    const LIT: &[&str] = &["true", "false", "null", "None", "True", "False", "nil"];
    let mut out = vec![];
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut plain_start = 0;
    let flush = |start: usize, end: usize, out: &mut Vec<Span<'static>>| {
        if end > start { out.push(Span::styled(text[start..end].to_string(), bg.fg(th.ink2))); }
    };
    while i < bytes.len() {
        let b = bytes[i];
        // line comments
        if (!hash_comment && b == b'/' && bytes.get(i + 1) == Some(&b'/') && (i == 0 || bytes[i - 1] != b':'))
            || (hash_comment && b == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()))
            || (dash_comment && b == b'-' && bytes.get(i + 1) == Some(&b'-'))
        {
            flush(plain_start, i, &mut out);
            out.push(Span::styled(text[i..].to_string(), bg.fg(th.faint).add_modifier(Modifier::ITALIC)));
            return out;
        }
        // strings
        if b == b'"' || b == b'\'' {
            let mut j = i + 1;
            while j < bytes.len() {
                if bytes[j] == b'\\' { j += 2; continue; }
                if bytes[j] == b { j += 1; break; }
                j += 1;
            }
            if j <= bytes.len() && bytes.get(j - 1) == Some(&b) && j > i + 1 {
                flush(plain_start, i, &mut out);
                out.push(Span::styled(text[i..j].to_string(), bg.fg(str_c)));
                i = j; plain_start = j;
                continue;
            }
        }
        // numbers
        if b.is_ascii_digit() && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_')) {
            let mut j = i + 1;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'_' || bytes[j] == b'.') { j += 1; }
            flush(plain_start, i, &mut out);
            out.push(Span::styled(text[i..j].to_string(), bg.fg(num_c)));
            i = j; plain_start = j;
            continue;
        }
        // identifiers & keywords
        if b.is_ascii_alphabetic() || b == b'_' {
            let mut j = i + 1;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') { j += 1; }
            let word = &text[i..j];
            let is_kw = if data_only { LIT.contains(&word) }
                else if lang == Some("sql") { SQL_KW.contains(&word.to_ascii_lowercase().as_str()) || LIT.contains(&word) }
                else { KW.contains(&word) };
            if is_kw {
                flush(plain_start, i, &mut out);
                out.push(Span::styled(word.to_string(), bg.fg(th.accent)));
                plain_start = j;
            }
            i = j;
            continue;
        }
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
    flush(plain_start, bytes.len(), &mut out);
    out
}

/// One line of a code block as rows of the block's whole width: wrapped under `hang` columns, every row filled to
/// `width` on the field colour, with quiet 4-token syntax tinting when `lang` is a code language.
fn code_rows(text: &str, hang: usize, style: Style, lang: Option<&str>, th: &Theme, width: usize) -> Vec<Prefixed> {
    let bg = Style::new().bg(th.field);
    let width = width.max(4);
    let line = if style.fg == Some(th.ink2) {
        let norm = lang.and_then(code_lang_of);
        let mut sp = vec![Span::styled(" ", bg)];
        sp.extend(tint_code(text, norm, th, bg));
        Line::from(sp)
    } else {
        Line::from(Span::styled(format!(" {text}"), style.bg(th.field)))
    };
    wrap(line, width - 1, &[Span::styled(" ".repeat(hang.min(width / 2)), bg)]).into_iter().map(|mut l| {
        let fill = width.saturating_sub(l.width());
        l.spans.push(Span::styled(" ".repeat(fill), bg));
        (l, vec![])
    }).collect()
}

/// A markdown table as the window draws it: a quiet header, one rule under it, the rows under each other with no grid
/// and no blank row between them; a `---:` column stands to the right, a `:---:` one in the middle. Its columns are fitted
/// to `width`: a column wider than its share wraps inside its cell, between words. Where the columns cannot hold their
/// words, each row is a block of its own (`table_as_blocks`): eight columns each cut "billing-worker" in three. Until
/// 0.1.193 a full grid of box lines with a rule between wrapped rows (design review 11, desktop/mockups/v8.html).
fn table(rows: &[Vec<String>], align: &[char], th: &Theme, width: usize) -> Vec<Prefixed> {
    let n = rows.iter().map(Vec::len).max().unwrap_or(0);
    // each cell's lines (`<br>` starts another), read once
    let cells: Vec<Vec<Vec<Line<'static>>>> = rows.iter().enumerate().map(|(r, row)| (0..n).map(|c| {
        split_br(row.get(c).map_or("", String::as_str)).into_iter().map(|t| {
            let spans = inline(t, th).into_iter();
            Line::from(if r == 0 { spans.map(|s| { let st = s.style.fg(th.faint); s.style(st) }).collect() } else { spans.collect::<Vec<_>>() })
        }).collect()
    }).collect()).collect();
    let room = width.saturating_sub(2 * n.saturating_sub(1));
    let widest = |c: usize, of: &dyn Fn(&Line) -> usize| cells.iter().flat_map(|r| &r[c]).map(of).max().unwrap_or(0).max(1);
    let natural: Vec<usize> = (0..n).map(|c| widest(c, &|l| l.width())).collect();
    let mut w = natural.clone();
    if natural.iter().sum::<usize>() > room {
        // a short column (12 or less) stays whole, a long one keeps its longest word whole (a path cut mid-word reads
        // badly) and 16 columns for its words; then a word past 20 is cut, then a short column wraps between its words. The
        // rest is shared in proportion to what each still wants.
        let word = |c: usize| widest(c, &|l| l.spans.iter().flat_map(|s| s.content.split(' ')).map(|x| x.width()).max().unwrap_or(0));
        let words: Vec<usize> = (0..n).map(word).collect();
        let base = [(12, usize::MAX), (12, 20), (0, 20)].into_iter()
            .map(|(short, most)| (0..n).map(|c| if natural[c] <= short { natural[c] } else { natural[c].min(words[c].min(most).max(if natural[c] > 32 { 16 } else { 1 })) }).collect::<Vec<_>>())
            .find(|b| b.iter().sum::<usize>() <= room);
        let Some(base) = base else { return table_as_blocks(&cells, th, width) };
        let spare = room - base.iter().sum::<usize>();
        let want: usize = natural.iter().zip(&base).map(|(a, b)| a - b).sum();
        w = natural.iter().zip(&base).map(|(&a, &b)| b + (a - b) * spare / want.max(1)).collect();
    }
    let mut out: Vec<Prefixed> = vec![];
    for (r, row) in cells.iter().enumerate() {
        let cols: Vec<Vec<Line<'static>>> = row.iter().zip(&w).map(|(cell, w)| in_column(cell, *w)).collect();
        for k in 0..cols.iter().map(Vec::len).max().unwrap_or(1) {
            let mut sp = vec![];
            for (c, col) in cols.iter().enumerate() {
                let l = col.get(k).cloned().unwrap_or_default();
                let pad = w[c].saturating_sub(l.width());
                let left = match align.get(c) { Some('r') => pad, Some('c') => pad / 2, _ => 0 };
                if left > 0 {
                    sp.push(Span::raw(" ".repeat(left)));
                }
                sp.extend(l.spans);
                if c + 1 < n {
                    sp.push(Span::raw(" ".repeat(pad - left + 2)));
                }
            }
            out.push((Line::from(sp), vec![]));
        }
        if r == 0 {
            out.push((Line::from(Span::styled("─".repeat(w.iter().sum::<usize>() + 2 * (n - 1)), st(th.border))), vec![]));
        }
    }
    out
}

/// A cell's lines wrapped to its column, no space left at a row's end.
fn in_column(cell: &[Line<'static>], w: usize) -> Vec<Line<'static>> {
    let mut rows: Vec<Line<'static>> = cell.iter().flat_map(|l| wrap(l.clone(), w, &[])).collect();
    for last in rows.iter_mut().filter_map(|l| l.spans.last_mut()) {
        last.content = last.content.trim_end().to_string().into();
    }
    rows
}

/// A table too wide for its place: a block per row, each cell beside its column's name, the first one in bold.
fn table_as_blocks(cells: &[Vec<Vec<Line<'static>>>], th: &Theme, width: usize) -> Vec<Prefixed> {
    let names: Vec<Line<'static>> = cells[0].iter().map(|c| Line::from(c.iter().enumerate().flat_map(|(k, l)| [vec![Span::raw(if k > 0 { " " } else { "" })], l.spans.clone()].concat()).collect::<Vec<_>>())).collect();
    let name_w = names.iter().map(Line::width).max().unwrap_or(0).clamp(1, (width * 2 / 5).max(1));
    let value_w = width.saturating_sub(name_w + 2).max(1);
    let mut out: Vec<Prefixed> = vec![];
    // only its header so far (the reply is being written): the names
    if cells.len() == 1 {
        return names.into_iter().flat_map(|l| in_column(&[l], width.max(1))).map(|l| (l, vec![])).collect();
    }
    for row in &cells[1..] {
        if !out.is_empty() {
            out.push((Line::default(), vec![]));
        }
        for (c, cell) in row.iter().enumerate() {
            let empty = cell.iter().all(|l| l.width() == 0);
            let mut value = if empty { vec![Line::from(Span::styled("–", st(th.faint)))] } else { in_column(cell, value_w) };
            if c == 0 {
                value.iter_mut().flat_map(|l| &mut l.spans).for_each(|s| s.style = s.style.add_modifier(Modifier::BOLD));
            }
            let name = in_column(&names[c..=c], name_w);
            for k in 0..value.len().max(name.len()) {
                let mut l = name.get(k).cloned().unwrap_or_default();
                l.spans.push(Span::raw(" ".repeat(name_w + 2 - l.width())));
                l.spans.extend(value.get(k).cloned().unwrap_or_default().spans);
                out.push((l, vec![]));
            }
        }
    }
    out
}

/// Word-wraps a styled line to `width`, starting continuation rows with `cont`.
/// Every transcript row passes through here, so this is where text from outside (model replies, tool output, notices with
/// file names or errors) is made inert: escape sequences dropped, other control characters shown as `�` (`plain`).
pub fn wrap(mut line: Line<'static>, width: usize, cont: &[Span<'static>]) -> Vec<Line<'static>> {
    for span in &mut line.spans {
        if span.content.chars().any(|c| c.is_control() || crate::session::invisible(c)) {
            span.content = plain(&span.content).replace('\t', "    ").replace('\n', " ").into();
        }
    }
    let cont_w: usize = cont.iter().map(|s| s.content.width()).sum();
    let mut out = Vec::new();
    // `start` is the width of the current row's prefix (0 on the first row, `cont_w` after a wrap)
    // (a line that begins with that prefix itself, a message's bar: a path longer than the row left the bar alone on it)
    let lead = !cont.is_empty() && line.spans.len() > cont.len() && line.spans.iter().zip(cont).all(|(a, b)| a.content == b.content);
    let (mut cur, mut w, mut start): (Vec<Span<'static>>, usize, usize) = (Vec::new(), 0, if lead { cont_w } else { 0 });
    let flush = |cur: &mut Vec<Span<'static>>, w: &mut usize, start: &mut usize, out: &mut Vec<Line<'static>>| {
        out.push(Line::from(std::mem::take(cur)).style(line.style));
        cur.extend_from_slice(cont);
        *w = cont_w;
        *start = cont_w;
    };
    // the words in order, each with its style. No-break spaces (`whole`) hold an item together, and a word that starts with
    // one holds on to the word before it: a row's "▸" went alone to the next line (design review 13)
    // (only one right after it: after a plain space a row may break there as anywhere)
    let words: Vec<(&str, Style)> = line.spans.iter().flat_map(|s| s.content.split_inclusive(' ').map(move |x| (x, s.style))).collect();
    for (k, &(word, style)) in words.iter().enumerate() {
        let ww = word.trim_end().width();
        let glued: usize = if word.ends_with(' ') { 0 } else {
            words[k + 1..].iter().take_while(|(x, _)| x.starts_with(NBSP)).map(|(x, _)| x.trim_end().width()).sum()
        };
        let held = word.starts_with(NBSP) && k > 0 && !words[k - 1].0.ends_with(' ');
        if w + ww + glued > width && w > start && !held {
            flush(&mut cur, &mut w, &mut start, &mut out);
        }
        // a gap's spaces do not start a row (three-space gaps left one or two there, 2026-11-29)
        if w == start && !out.is_empty() && word.trim().is_empty() {
            continue;
        }
        let word = word.replace(NBSP, " ");
        if ww > width.saturating_sub(w) {
            // longer than a whole row: split by character
            let mut buf = String::new();
            for ch in word.chars() {
                let cw = ch.width().unwrap_or(0);
                if w + cw > width && w > start {
                    cur.push(Span::styled(std::mem::take(&mut buf), style));
                    flush(&mut cur, &mut w, &mut start, &mut out);
                }
                buf.push(ch);
                w += cw;
            }
            cur.push(Span::styled(buf, style));
        } else {
            w += word.width();
            cur.push(Span::styled(word, style));
        }
    }
    out.push(Line::from(cur).style(line.style));
    out
}

/// `facts` after `head`, as many on a row as fit in `room` columns (each whole, three spaces between two on one row).
fn fact_rows(head: &str, facts: &[String], room: usize) -> Vec<String> {
    let mut rows = vec![head.to_string()];
    for f in facts.iter().map(|f| whole(f)) {
        let last = rows.last_mut().expect("one row at least");
        let sep = if *last == head { " " } else { "   " };
        if last.width() + sep.width() + f.width() <= room {
            last.push_str(sep);
            last.push_str(&f);
        } else {
            rows.push(f);
        }
    }
    rows
}

/// The no-break space: `wrap` breaks a row only at plain spaces.
const NBSP: char = '\u{a0}';
/// A block's fold mark, held to the word before it.
const FOLD_SHUT: &str = "\u{a0}\u{a0}▸";
const FOLD_OPEN: &str = "\u{a0}\u{a0}▾";

/// `s` as one item for `wrap`: its spaces do not break it ("2 failed", "424 tok/s end to end").
fn whole(s: &str) -> String {
    s.replace(' ', "\u{a0}")
}

/// Text tazuna built before 0.3.7 (a title, a provider's state, in a recording), shown on one row: its " · " joins as the
/// terminal's spacing (the user, 2026-11-27: middle dots read as AI slop). Its width stays, so columns hold. Not for a
/// command, a message or a provider's own words, which are shown as they are, nor for text wrapped by words (`commas`).
fn undot(t: &str) -> String {
    t.replace(" · ", "   ")
}

/// The same for text wrapped by words: its joins as commas, as the window's unDot (a wrap keeps one space between words,
/// so the spacing ran two parts together). Text from before 0.3.7 and claude's own words still have them.
pub(crate) fn commas(t: &str) -> String {
    said_together(t.split(" · "))
}

/// Parts of one line said as a sentence: apart by commas, and a part that ends a sentence starts the next one ("…at your
/// own risk., on your Devin subscription" in /model, the user, 2026-12-01). Empty parts are left out. No middle dots
/// (the user, 2026-11-27: they read as AI slop).
pub fn said_together<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    let mut out = String::new();
    for (i, part) in parts.into_iter().filter(|p| !p.is_empty()).enumerate() {
        if i == 0 {
            out.push_str(part);
        } else if out.ends_with(['.', '!', '?']) {
            let mut c = part.chars();
            out.push(' ');
            out.extend(c.next().map(|f| f.to_uppercase().collect::<String>()));
            out.push_str(c.as_str());
        } else {
            out.push_str(", ");
            out.push_str(part);
        }
    }
    out
}

const REPLAY_KEYS: &str = "tab design   space pause   ←/→ speed   ↑/↓ scroll   e expand   q quit";

/// As many whole key hints (apart by three spaces in `keys`) as fit in `room` columns, most used first, shown apart by spacing;
/// "/keys all" ends them when some are left out.
fn fitted_keys(keys: &str, room: usize) -> String {
    let all: Vec<&str> = keys.split("   ").collect();
    let mut shown: Vec<&str> = vec![];
    for (i, k) in all.iter().enumerate() {
        let more = if i + 1 < all.len() { "   /keys all".width() } else { 0 };
        if shown.iter().map(|s| s.width() + 3).sum::<usize>() + k.width() + more > room {
            shown.push("/keys all");
            return shown.join("   ");
        }
        shown.push(k);
    }
    shown.join("   ")
}

/// The composer row: typed text with a cursor in live mode, a placeholder and key hints otherwise.
pub fn composer_line(v: &View, th: &Theme, glyph: &str, placeholder: &str, width: u16) -> Line<'static> {
    let mut spans = vec![Span::styled(format!(" {glyph} "), st(th.accent).add_modifier(Modifier::BOLD))];
    if v.live && !v.input.is_empty() {
        // one row (zen's footer): the end of what is being typed, newlines as ⏎
        let text = with_cursor(v).replace('\n', " ⏎ ");
        let room = (width as usize).saturating_sub(6);
        let shown: String = text.chars().rev().take(room).collect::<Vec<_>>().into_iter().rev().collect();
        spans.push(Span::styled(shown, st(th.text)));
        if !v.vim.is_empty() {
            spans.push(Span::styled(format!("  -- {} --", v.vim), st(th.accent)));
        }
    } else {
        // the mode, always (auto too; full in the warning colour, so it is never on unnoticed), and what is going on
        let mut tail = vec![];
        if v.live {
            tail.push(Span::raw("  "));
            tail.extend(mode_pill(&v.mode, th, false));
        }
        if v.bg_running > 0 {
            tail.push(Span::styled(format!("  [{} background, ctrl-b]", v.bg_running), st(th.accent)));
        }
        if let Some(said) = cold_said(v.cold, false, (width as usize).saturating_sub(3 + usize::from(v.live) + Line::from(tail.clone()).width())) {
            tail.push(Span::styled(said, st(th.warn)));
        }
        // the placeholder gives way first, whole: to the cold cache's count and to "shift-tab mode" (design review 14)
        let used = 3 + usize::from(v.live) + Line::from(tail.clone()).width() + if v.live { "   shift-tab mode   /keys all".width() } else { 0 };
        if v.live {
            spans.push(empty_cursor(v, th));
        }
        spans.push(Span::styled(placeholder_fit(placeholder, (width as usize).saturating_sub(used)).to_string(), st(th.faint)));
        spans.extend(tail);
        if let Some((t, _)) = &v.toast {
            spans.push(Span::styled(format!("   {t}"), st(th.ok)));
        } else {
            let used: usize = spans.iter().map(|s| s.content.width()).sum::<usize>() + 2;
            // two hints and the way to the rest: seven of them read as a manual in the message box (design review 4); no
            // "@ files", which the placeholder says
            let keys = if v.live { fitted_keys("shift-tab mode   ctrl-v image   /keys all", (width as usize).saturating_sub(used)) } else { REPLAY_KEYS.to_string() };
            let sep = if v.live && spans.last().is_some_and(|s| s.content.ends_with(' ')) { "  " } else { "   " };
            spans.push(Span::styled(format!("{sep}{keys}"), st(th.faint)));
        }
    }
    Line::from(spans)
}

/// The cursor in an empty box.
fn empty_cursor(v: &View, th: &Theme) -> Span<'static> {
    if on_letter(v) { Span::styled(" ", st(th.accent).add_modifier(Modifier::REVERSED)) } else { Span::styled(CURSOR, st(th.accent)) }
}

/// Vim's mode, beside the permission mode: it stood after the first line's text and moved with every letter typed.
fn vim_pill(v: &View, th: &Theme) -> Vec<Span<'static>> {
    if v.vim.is_empty() { vec![] } else { vec![Span::styled(format!(" {} ", v.vim), if on_letter(v) { st(th.accent).add_modifier(Modifier::BOLD) } else { st(th.dim) })] }
}

/// The placeholder in `room` columns, never cut: whole, its first part ("/ for commands"), or nothing.
pub fn placeholder_fit(placeholder: &str, room: usize) -> &str {
    [placeholder, placeholder.split(", ").next().unwrap_or_default()].into_iter().find(|p| p.width() <= room).unwrap_or_default()
}

/// Rows the composer box may grow to while typing (multi-line input); the latest rows stay visible.
const COMPOSER_MAX_ROWS: usize = 6;

/// The composer box: typed text on real lines (wrapped to `width`, the box's inside), or the one-line placeholder.
pub fn composer_rows(v: &View, th: &Theme, glyph: &str, placeholder: &str, width: u16) -> Vec<Line<'static>> {
    composer_rows_in(v, th, glyph, placeholder, width, COMPOSER_MAX_ROWS)
}

/// The same with at most `max` rows of the draft (zen in a short window: six rows and the completions under them pushed
/// its header and the completions off the screen, design review 11).
// ponytail: a click in a draft taller than a box capped under six rows lands by the six-row scroll (composer_index);
// give composer_index the cap when someone edits long drafts in a 12-row window.
pub fn composer_rows_in(v: &View, th: &Theme, glyph: &str, placeholder: &str, width: u16, max: usize) -> Vec<Line<'static>> {
    let typed = v.live && !v.input.is_empty();
    COMPOSER_MORE.set((0, 0));
    // an open question over the draft: what is typed meanwhile stays in sight under it (design review 13)
    let ask = ask::rows(v, th, width, typed);
    if !ask.is_empty() && !typed {
        // a note for a moment ("answer first: …") in place of the answers' keys: beside them it narrowed the question to a
        // column of a few words (design review 14)
        let mut ask = ask;
        if let (Some((t, _)), Some(last)) = (&v.toast, ask.last_mut()) {
            *last = Line::from(Span::styled(format!("   {t}"), st(th.ok)));
        }
        return ask;
    }
    if !typed {
        return vec![composer_line(v, th, glyph, placeholder, width)];
    }
    let room = (width as usize).saturating_sub(4).max(1);
    let rows = composer_layout(v, room);
    let skip = composer_skip(&rows, cursor_at(v), max);
    COMPOSER_TOP.set((skip, max));
    COMPOSER_MORE.set((skip, rows.len().saturating_sub(skip + max)));
    let pics = crate::editor::pieces(&v.input);
    let hints = hint_row(v, th, width);
    let sel = v.select;
    let at = cursor_at(v);
    let block = st(th.accent).add_modifier(Modifier::REVERSED);
    let block_row = (on_letter(v) && sel.is_none()).then(|| cursor_row(&rows, at));
    let draft: Vec<Line<'static>> = rows.iter()
        .enumerate()
        .skip(skip)
        .take(max)
        .map(|(i, r)| {
            let mut cells = row_cells(&v.input, &pics, at, r);
            // the block at a line's end or on an empty one stands on a space
            if block_row == Some(i) && !cells.iter().any(|c| c.1 == Some(at)) {
                cells.push((" ", Some(at)));
            }
            let lead = if i == 0 { format!(" {glyph} ") } else { "   ".to_string() };
            let mut spans = vec![Span::styled(lead, st(th.accent).add_modifier(Modifier::BOLD))];
            // runs of one style: the text, the cursor, and a mouse selection shown reversed
            let mut run: Option<(Style, String)> = None;
            for (c, here) in cells {
                let style = match here {
                    None => st(th.accent),
                    Some(b) if block_row == Some(i) && b == at => block,
                    Some(b) if sel.is_some_and(|(a, z)| b >= a && b < z) => st(th.text).add_modifier(Modifier::REVERSED),
                    Some(b) if pics.iter().any(|p| p.0.start == b) => st(th.accent),
                    _ => st(th.text),
                };
                match &mut run {
                    Some((s0, t)) if *s0 == style => t.push_str(c),
                    _ => {
                        if let Some((s0, t)) = run.replace((style, c.to_string())) {
                            spans.push(Span::styled(t, s0));
                        }
                    }
                }
            }
            if let Some((s0, t)) = run {
                spans.push(Span::styled(t, s0));
            }
            Line::from(spans)
        })
        .chain(hints)
        .collect();
    ask.into_iter().chain(draft).collect()
}

/// A permission question as the box draws it: the question on its own row (in the warn colour), the reason under it, the
/// call itself whole up to ASK_ROWS rows, then the answers. One row with the call cut to fit ("sysctl vm.swapusa") was easy
/// to miss and hid what was allowed (the user, 2026-11-23: "quite hidden, sometimes i dont realize until way later").
/// Beside the question how many more wait behind it (`waiting`), and under it the agent whose call it is (`by`): four
/// questions in a row looked like one that came back at each answer (review 43).
fn asking_rows(q: &str, th: &Theme, width: u16, confirm: bool, typed: bool, (waiting, by): (usize, &str)) -> Vec<Line<'static>> {
    let (tool, note, call, more) = asking_parts(q, width);
    // the answers are what to act on: the brightest text, their keys in the accent (design review 2026-11-19); no
    // "always" where it is not given (main.rs question_parts)
    let key = |k: &'static str| Span::styled(k, st(th.accent).add_modifier(Modifier::BOLD));
    let word = |w: &'static str| Span::styled(w, st(th.text).add_modifier(Modifier::BOLD));
    // "Allow this command?" over its reason, wrapped whole: "allow bash?" with "once only · auto asks: git push --force: …"
    // beside it read as tazuna's internals (design review 14). The own loop names its tool with the reason ("edit (outside
    // the project)", engine.rs), which the row under it says already.
    let name = tool.split_once(" (").filter(|(_, r)| r.ends_with(')')).map_or(tool.as_str(), |(t, _)| t);
    // no permission but something to know (firecrawl.rs `told`): its own words and answers
    // (or the price of pictures, make.rs)
    let notice = [crate::firecrawl::PAGE_TITLE, crate::firecrawl::SEARCH_TITLE].contains(&tool.as_str()) || tool.starts_with("Make ") && tool.contains('?');
    let ask = match name {
        t if notice => t.to_string(),
        "Bash" | "bash" | "PowerShell" => "Allow this command?".to_string(),
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "edit" | "write" => "Allow this edit?".to_string(),
        t => format!("Allow {t}?"),
    };
    // (a chat on another computer: "on PC 1")
    let on = by.strip_prefix("on ");
    let (ask, by) = match on { Some(name) => (format!("{} on {name}{}", ask.trim_end_matches('?'), if notice { "" } else { "?" }), ""), None => (ask, by) };
    let mut out = vec![Line::from(vec![Span::styled(" ? ", st(th.warn).add_modifier(Modifier::BOLD)), Span::styled(ask, st(th.warn).add_modifier(Modifier::BOLD))])];
    if waiting > 0 {
        let room = (width as usize).saturating_sub(out[0].width());
        if let Some(more) = [format!("   {waiting} more waiting"), format!("   {waiting} more")].into_iter().find(|m| m.width() <= room) {
            out[0].spans.push(Span::styled(more, st(th.faint)));
        }
    }
    if !by.is_empty() {
        out.extend(wrap_words(&format!("asked by {by}"), (width as usize).saturating_sub(4).max(10)).into_iter().map(|l| Line::from(vec![Span::raw("   "), Span::styled(l, st(th.dim))])));
    }
    out.extend(note.into_iter().map(|l| Line::from(vec![Span::raw("   "), Span::styled(l, st(th.dim))])));
    out.extend(call.into_iter().map(|l| Line::from(vec![Span::raw("   "), Span::styled(l, st(th.text))])));
    // what does not fit here is above, whole: in its step, or in one drawn for it (`asked_elsewhere`)
    if more {
        out.push(Line::from(vec![Span::raw("   "), Span::styled("… it goes on: all of it is above", st(th.warn))]));
    }
    // a destructive command auto asked about: y chooses "allow", enter confirms it (main.rs question_key)
    let answers = |all: &'static str| {
        let mut keys = vec![Span::raw("   ")];
        if confirm {
            keys.extend([Span::styled("allow", picked(th)), Span::styled("  enter", st(th.accent).add_modifier(Modifier::BOLD)), word(" confirms   ")]);
        } else {
            keys.extend([key("y"), word(if notice { " ok   " } else { " allow   " })]);
        }
        if !q.contains("  (once only") {
            keys.extend([key("a"), word(all)]);
        }
        keys.extend([key("n"), word(if notice { " turn off" } else { " decline" })]);
        // (all of them at once: the run stops, and each gets a no)
        if waiting > 0 && !typed {
            keys.extend([Span::raw("   "), key("ctrl-c"), word(" stops all")]);
        }
        keys
    };
    // how far "a" goes, as the window's button says it ("Allow for session"); in a narrow box "always" (review 48)
    let fits = |k: &Vec<Span<'static>>| Line::from(k.clone()).width() <= width as usize;
    let mut keys = answers(" allow for this session   ");
    if !fits(&keys) {
        keys = answers(" always   ");
    }
    if waiting > 0 && !typed && !fits(&keys) {
        keys.truncate(keys.len() - 3);
    }
    // with a draft in the box every key types (main.rs): the answers wait for it to be empty, said beside them, or on a row
    // of its own where it does not fit (it was cut at 80 columns beside "a always")
    let empty_box = "   answer with an empty box";
    if typed && Line::from(keys.clone()).width() + empty_box.width() <= width as usize {
        keys.push(Span::styled(empty_box, st(th.faint)));
        out.push(Line::from(keys));
    } else {
        out.push(Line::from(keys));
        if typed {
            out.push(Line::from(Span::styled("   answer with an empty box", st(th.faint))));
        }
    }
    out
}

/// The rows of a call shown in a question at most.
const ASK_ROWS: usize = 6;

/// A question's tool, its reason and its call wrapped to the box ("Bash: ls -la  (always = this command)", main.rs question):
/// the reason by whole words on the rows it takes; a call's lines each on a row of its own, its indentation kept, their ⏎
/// (session::shown) at their ends, so no line passes for tazuna's; and whether it goes on past ASK_ROWS rows.
fn asking_parts(q: &str, width: u16) -> (String, Vec<String>, Vec<String>, bool) {
    let (head, note) = q.rsplit_once("  (").map_or((q, ""), |(h, n)| (h, n.strip_suffix(')').unwrap_or(n)));
    let (tool, call) = head.split_once(": ").unwrap_or(("this", head));
    let room = (width as usize).saturating_sub(4).max(10);
    let lines = call.split_inclusive(['\n', '⏎']).flat_map(|l| {
        let l = l.trim_end_matches('\n');
        let pad = " ".repeat((l.len() - l.trim_start().len()).min(room / 3));
        wrap_words(l.trim_start(), room - pad.len()).into_iter().map(move |r| format!("{pad}{r}"))
    });
    let mut rows: Vec<String> = lines.take(ASK_ROWS + 1).collect();
    let more = rows.len() > ASK_ROWS;
    rows.truncate(ASK_ROWS);
    let reason = commas(&reason(note));
    (tool.to_string(), if reason.is_empty() { vec![] } else { wrap_words(&reason, room) }, rows, more)
}

/// A question's note as the reason under it: the rule it met as a sentence ("once only, destructive: git push --force: rewrites
/// the remote's history" is "git push --force rewrites the remote's history"), and "once only: " gone (the answers leave
/// "always" out, which says it). "always = this command" is no reason: none.
fn reason(note: &str) -> String {
    if note.starts_with("always = ") {
        return String::new();
    }
    // "once only, auto asks: " before 0.20.1, "once only · auto asks: " before 0.3.7
    if let Some(why) = note.strip_prefix("once only, destructive: ").or_else(|| note.strip_prefix("once only, auto asks: ")).or_else(|| note.strip_prefix("once only · auto asks: ")) {
        // risky.rs words its rules "CMD: WHAT": "dd: a disk or system tool", "rm outside the project: /x" stays as it is
        return match why.split_once(": ") {
            Some((cmd, rest)) if rest.starts_with("a ") => format!("{cmd} is {rest}"),
            Some((cmd, rest)) if !cmd.ends_with("outside the project") => format!("{cmd} {rest}"),
            _ => why.to_string(),
        };
    }
    note.strip_prefix("once only: ").unwrap_or(note).to_string()
}

/// The typed text as the composer draws it: wrapped rows of (char, its byte index in the input; None for the cursor),
/// each with the index a click past its end lands on. Drawing and clicking share it, so a click lands where it looks.
/// While text is selected the cursor is not drawn: its cell would shift the text under a drag.
fn composer_layout(v: &View, room: usize) -> Vec<Row> {
    // (vim's normal mode has its cursor on a letter, `composer_rows_in`: no cell of its own)
    text_rows(&v.input, cursor_at(v), v.select.is_none() && !on_letter(v), room)
}

/// A drawn row of the draft: its characters are `input[from..to]`, the cursor's cell among them when `cursor`, and `end`
/// is where a click past its end lands. Rows hold no cells: a 1 MiB paste made 24 bytes a character for the whole draft,
/// twice, more than once a frame (the UI went from 19 to 124 MiB with it in the box, PC benchmark 0.4.11).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Row {
    from: usize,
    to: usize,
    cursor: bool,
    end: usize,
}

/// What the box draws in one piece, as (what it shows, where it starts and ends in the draft): a letter with its marks, a tab
/// as four spaces (it took no column, and pasted code lost its indentation: review 42), a pasted image as its file's name.
/// The same units as the editor's and ratatui's, so a joined emoji is never split under the pointer.
type Unit<'a> = (&'a str, usize, usize);

fn units<'a>(input: &'a str, pics: &'a [crate::editor::Piece], from: usize, to: usize) -> impl Iterator<Item = Unit<'a>> {
    let mut edges: Vec<usize> = pics.iter().filter(|p| p.0.start >= from && p.0.end <= to).flat_map(|p| [p.0.start, p.0.end]).collect();
    edges.insert(0, from);
    edges.push(to);
    (0..edges.len() - 1).flat_map(move |k| {
        let (a, z) = (edges[k], edges[k + 1]);
        // between two edges: text, or (every other one) an image
        let pic = (k % 2 == 1).then(|| pics.iter().find(|p| p.0.start == a)).flatten().map(|p| (p.1.of(input), a, z));
        pic.into_iter().chain(input[a..if pic.is_some() { a } else { z }].grapheme_indices(true).map(move |(i, c)| (if c == "\t" { TAB } else { c }, a + i, a + i + c.len())))
    })
}

const TAB: &str = "    ";

/// A row's cells: (what it shows, its byte offset; None for the cursor).
fn row_cells<'a>(input: &'a str, pics: &'a [crate::editor::Piece], at: usize, r: &Row) -> Vec<(&'a str, Option<usize>)> {
    let mut cells: Vec<_> = units(input, pics, r.from, r.to).map(|(c, i, _)| (c, Some(i))).collect();
    if r.cursor {
        let k = cells.iter().position(|(_, i)| *i == Some(at)).unwrap_or(cells.len());
        cells.insert(k, (CURSOR, None));
    }
    cells
}

/// The wrapping itself: `cursor` draws the cursor's cell at `at` (it takes a column, so the rows after it shift by one).
fn text_rows(input: &str, at: usize, cursor: bool, room: usize) -> Vec<Row> {
    // Keep the large ASCII paste path cheap. CRLF is one grapheme and a single break.
    let pics = crate::editor::pieces(input);
    if input.is_ascii() && !input.contains('\r') && pics.is_empty() {
        wrap_draft(input, at, cursor, room, (0..input.len()).map(|i| (if input.as_bytes()[i] == b'\t' { TAB } else { &input[i..i + 1] }, i, i + 1)))
    } else {
        wrap_draft(input, at, cursor, room, units(input, &pics, 0, input.len()))
    }
}

fn wrap_draft<'a>(input: &'a str, at: usize, cursor: bool, room: usize, units: impl Iterator<Item = Unit<'a>>) -> Vec<Row> {
    // the row being filled as cells (at most a row's worth); a finished one is kept as its range
    type Cell<'a> = (&'a str, Option<(usize, usize)>);
    let done = |row: &[Cell], end: usize| {
        let first = row.iter().find_map(|(_, i)| *i);
        let last = row.iter().rev().find_map(|(_, i)| *i);
        let has = row.iter().any(|(_, i)| i.is_none());
        // a row of only the cursor, or of nothing (an empty line): an empty range where it stands
        let from = first.map_or(if has { at } else { end }, |i| i.0);
        Row { from, to: last.map_or(from, |i| i.1), cursor: has, end }
    };
    let cells = units.flat_map(|(c, i, e)| (cursor && i == at).then_some((CURSOR, None)).into_iter().chain([(c, Some((i, e)))]))
        .chain((cursor && at == input.len()).then_some((CURSOR, None)));
    let (mut rows, mut row, mut w): (Vec<Row>, Vec<Cell>, usize) = (vec![], vec![], 0);
    for (c, i) in cells {
        if let (Some((i, _)), "\n" | "\r\n") = (i, c) {
            rows.push(done(&row, i));
            row.clear();
            w = 0;
            continue;
        }
        let cw = if c.len() == 1 { usize::from(c.as_bytes()[0] >= b' ') } else { c.width() };
        // a space past the row's end hangs there, in the box's spare column
        if !row.is_empty() && w + cw > room && !(c == " " && w <= room) {
            // a row breaks between words where the word fits on the next one ("…in the compos" / "er box", design review
            // 13): the word in progress goes down whole; one longer than a row breaks where it must
            let carry = match row.iter().rposition(|(x, _)| *x == " ") {
                Some(k) if c != " " && k > 0 && k + 1 < row.len() => row.split_off(k + 1),
                _ => vec![],
            };
            let end = carry.first().map_or(i, |&(_, j)| j).map_or(at, |i| i.0);
            rows.push(done(&std::mem::replace(&mut row, carry), end));
            w = row.iter().map(|(x, _)| x.width()).sum();
        }
        row.push((c, i));
        w += cw;
    }
    rows.push(done(&row, input.len()));
    rows
}

/// Vim's normal mode: the cursor is a block on a letter, not a bar between two (both looked the same, and `x` took the letter
/// after the bar: review 42).
fn on_letter(v: &View) -> bool {
    v.vim == "NORMAL"
}

fn cursor_at(v: &View) -> usize {
    let at = v.cursor.min(v.input.len());
    if v.input.is_char_boundary(at) { at } else { v.input.len() }
}

thread_local! {
    /// The draft's first row shown and the rows the box held when it was last drawn: the box scrolls only as far as the
    /// cursor needs, as a text field does, and a click maps onto the rows on screen. Worked out afresh each frame, the
    /// cursor's row was always the bottom one, so the row under it could not be reached (the user, 2026-11-23: "there is
    /// another line after … but i cannot use arrow down to reach it").
    static COMPOSER_TOP: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, COMPOSER_MAX_ROWS)) };
    /// The draft's rows above and below those the box shows.
    static COMPOSER_MORE: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// What of the draft the box doesn't show, for its upper edge ("↑ 294 lines   ctrl-g opens your editor"): a long paste showed its
/// last six rows and nothing said that there was more (review 42). Empty where all of it is on screen, or `room` is short.
fn box_more(room: usize) -> String {
    let (up, down) = COMPOSER_MORE.get();
    let lines = |arrow: &str, n: usize| (n > 0).then(|| format!("{arrow} {n} {}", if n == 1 { "line" } else { "lines" }));
    let mut parts: Vec<String> = [lines("↑", up), lines("↓", down)].into_iter().flatten().collect();
    if parts.is_empty() {
        return String::new();
    }
    parts.push("ctrl-g opens your editor".into());
    while !parts.is_empty() && parts.join("   ").width() + 2 > room {
        parts.pop();
    }
    if parts.is_empty() { String::new() } else { format!(" {} ", parts.join("   ")) }
}

/// The row the cursor is on: the one holding the cursor's cell, else the character at it, else the row it ends (the end of
/// the text, a row before a newline). A full row's end is also the next row's start: the next row is the cursor's.
fn cursor_row(rows: &[Row], at: usize) -> usize {
    rows.iter().position(|r| r.cursor || (r.from..r.to).contains(&at))
        .or_else(|| rows.iter().position(|r| r.end == at))
        .unwrap_or(rows.len().saturating_sub(1))
}

/// Rows scrolled off the top: the last frame's, moved only as far as keeps the cursor's row in view.
fn composer_skip(rows: &[Row], at: usize, max: usize) -> usize {
    let (max, row) = (max.max(1), cursor_row(rows, at));
    let top = COMPOSER_TOP.get().0.min(rows.len().saturating_sub(max));
    if row < top { row } else if row >= top + max { row + 1 - max } else { top }
}

/// The input's byte index under the mouse at (`col`, `row`) of the composer's text area, `width` wide: the same
/// wrapping and scrolling as drawn. A row below the text counts as the last one, so a drag past it keeps selecting.
/// None while there is nothing typed or a question owns the box.
pub fn composer_index(v: &View, width: u16, col: u16, row: i32) -> Option<usize> {
    if !v.live || v.input.is_empty() || v.asking.is_some() {
        return None;
    }
    let rows = composer_layout(v, (width as usize).saturating_sub(4).max(1));
    let at = cursor_at(v);
    let skip = composer_skip(&rows, at, COMPOSER_TOP.get().1);
    // a row above or below the box (a drag past its edge) is a row scrolled away: the cursor goes there, and the box
    // follows it on the next frame (the box did not scroll under a drag, the transcript did)
    let r = &rows[(skip as i64 + i64::from(row)).clamp(0, rows.len() as i64 - 1) as usize];
    let pics = crate::editor::pieces(&v.input);
    // the text starts after the 3-column lead (" › ")
    let mut x = 3;
    for (c, i) in row_cells(&v.input, &pics, at, r) {
        x += c.width();
        if (col as usize) < x {
            return Some(i.unwrap_or(at));
        }
    }
    Some(r.end)
}

/// Up or down a row of the draft as drawn (a long line wraps into several): the byte index under the cursor's column on
/// the row above or below. None on the first or last row, where up and down go through the history.
pub fn composer_step(v: &View, width: u16, down: bool) -> Option<usize> {
    if !v.live || v.input.is_empty() {
        return None;
    }
    // the rows as drawn, the cursor's cell in them: up and down follow the rows on screen
    let at = cursor_at(v);
    let rows = composer_layout(v, (width as usize).saturating_sub(4).max(1));
    let r = cursor_row(&rows, at);
    let next = rows.get(if down { r + 1 } else { r.checked_sub(1)? })?;
    let pics = crate::editor::pieces(&v.input);
    let col: usize = row_cells(&v.input, &pics, at, &rows[r]).iter().take_while(|(_, i)| i.is_some_and(|i| i < at)).map(|(c, _)| c.width()).sum();
    let mut x = 0;
    for (c, i) in row_cells(&v.input, &pics, at, next) {
        let Some(i) = i else { continue };
        x += c.width();
        if x > col {
            return Some(i);
        }
    }
    Some(next.end)
}

/// The permission mode as a word in its colour, auto included: ok for auto, accent for the modes that ask, and full in the
/// warn colour on a warn-tinted ground, saying what it means. The `[ask]` and `[full]` tags left auto unsaid (design review
/// 13); its dot went (design review 14: "● auto   ● ready" read as two lamps). `short`, where room is tight: full says "full".
pub fn mode_pill(mode: &str, th: &Theme, short: bool) -> Vec<Span<'static>> {
    let (word, style) = match (mode, short) {
        ("full", false) => (" full, never asks ".to_string(), st(th.warn).bg(lerp(th.bg, th.warn, 0.18))),
        ("full", true) => (" full ".to_string(), st(th.warn).bg(lerp(th.bg, th.warn, 0.18))),
        ("auto", _) => (" auto ".to_string(), st(th.ok)),
        _ => (format!(" {mode} "), st(th.accent)),
    };
    vec![Span::styled(word, style)]
}

/// One row under the input: a note for a moment ("copied 12 chars"), else the completions ("   tab › /compact  /clear").
fn hint_row(v: &View, th: &Theme, width: u16) -> Option<Line<'static>> {
    if let Some((t, _)) = &v.toast {
        return Some(Line::from(Span::styled(format!("   {t}"), st(th.ok))));
    }
    // what `!` does, while it is typed: it is not a shell alone, the output goes to the model and a turn starts
    if v.input.starts_with('!') {
        return Some(Line::from(Span::styled(format!("   {SHELL_HINT}"), st(th.dim))));
    }
    if v.hints.is_empty() {
        // "@xyz" with no such file: said, where the completions just went (design review 11)
        return at_nothing(v).map(|word| Line::from(vec![Span::styled("   no file matches ", st(th.faint)), Span::styled(ellipsis(word, (width as usize).saturating_sub(21)), st(th.dim))]))
            .or_else(|| crate::chats::missing_in(&v.input).map(|id| Line::from(vec![Span::styled("   no chat ", st(th.faint)), Span::styled(id, st(th.dim)), Span::styled(" on this computer", st(th.faint))])));
    }
    let mut spans = vec![Span::styled("   tab › ", st(th.faint))];
    let mut used = 9;
    for (i, h) in v.hints.iter().enumerate() {
        let w = h.width() + 2;
        if used + w > width as usize {
            // A long first path used to leave just “tab ›” with no suggestion.
            if i == 0 {
                let room = (width as usize).saturating_sub(used);
                let file = h.rsplit('/').next().unwrap_or(h);
                let label = if file != h && file.width() + 2 <= room { format!("…/{file}") } else { ellipsis(h, room) };
                spans.push(Span::styled(label, st(th.accent)));
            }
            break;
        }
        used += w;
        spans.push(Span::styled(format!("{h}  "), if i == 0 { st(th.accent) } else { st(th.dim) }));
    }
    Some(Line::from(spans))
}

/// The `@word` being typed at the cursor when no file completes it (and the box does not hold a `/command`).
fn at_nothing(v: &View) -> Option<&str> {
    if !v.live || !v.hints.is_empty() || v.input.starts_with('/') {
        return None;
    }
    let word = v.input[..cursor_at(v)].rsplit(char::is_whitespace).next()?;
    (word.len() > 1 && word.starts_with('@')).then_some(word)
}

const CURSOR: &str = "▍";

/// The empty message box's line, in both designs and the window's (design review 14: "say something…", "Message tazuna…").
const PLACEHOLDER: &str = "/ for commands, @ for files";

/// What an empty message box says: its keys, or why nothing can be sent.
fn placeholder(s: &Session) -> String {
    match &s.on {
        Some(crate::session::On { name, shut: true, .. }) => format!("{name} does not show its chats here any more: /resume asks it"),
        Some(crate::session::On { name, off: Some(ago), .. }) => format!("{name} is offline: this is the chat as it was {ago}"),
        Some(crate::session::On { name, reads: true, .. }) => format!("only for reading: to answer too, allow it on {name}"),
        _ => PLACEHOLDER.into(),
    }
}

/// The other computer an open chat runs on, beside the mark: " PC 1 ", and that it can't be reached.
fn on_computer(s: &Session, th: &Theme) -> Vec<Span<'static>> {
    let Some(crate::session::On { name, off, shut, .. }) = &s.on else { return vec![] };
    let mut out = vec![Span::raw("  "), Span::styled(format!(" {name} "), Style::new().fg(if off.is_some() { th.faint } else { th.text }).bg(th.field))];
    if off.is_some() && !shut {
        out.push(Span::styled(" offline", st(th.warn)));
    }
    out
}

/// Under a message that starts with `!`.
const SHELL_HINT: &str = "! runs it here, then sends the output to the model: a turn starts";

/// The input with the cursor drawn in at its position.
fn with_cursor(v: &View) -> String {
    let at = v.cursor.min(v.input.len());
    let at = if v.input.is_char_boundary(at) { at } else { v.input.len() };
    format!("{}{CURSOR}{}", &v.input[..at], &v.input[at..])
}

/// Height of a bordered composer box for this input at this outer width.
pub fn composer_height(v: &View, outer_width: u16) -> u16 {
    // a question's rows: what asks, its reason under it, the call, the answers (and the empty-box note under them), as
    // asking_rows draws them (its colours aside)
    let typed = v.live && !v.input.is_empty();
    let ask = ask::rows(v, &DARK, outer_width.saturating_sub(2), typed).len() as u16;
    if !typed {
        return if ask > 0 { ask + 2 } else { 3 };
    }
    let room = (outer_width as usize).saturating_sub(2 + 4).max(1);
    let rows = composer_layout(v, room).len();
    ask + rows.clamp(1, COMPOSER_MAX_ROWS) as u16 + 2 + u16::from(!v.hints.is_empty() || v.toast.is_some() || v.input.starts_with('!') || at_nothing(v).is_some() || (v.live && crate::chats::missing_in(&v.input).is_some()))
}

/// A row's two sides made to fit `width` by leaving whole parts out: the left's last first, then the right's, each down
/// to its first part; a separator left at an end goes too. At 40 columns the right side ran over the left ("手 taz● ready")
/// and a status row ended mid-word ("CAC", design review 11).
fn fit_row(mut left: Line<'static>, mut right: Line<'static>, width: usize) -> (Line<'static>, Line<'static>) {
    let drop_last = |l: &mut Line<'static>| {
        l.spans.pop();
        while l.spans.len() > 1 && l.spans.last().is_some_and(|s| matches!(s.content.trim(), "" | "│")) {
            l.spans.pop();
        }
    };
    let over = |l: &Line<'static>, r: &Line<'static>| l.width() + r.width() + usize::from(l.width() > 0 && r.width() > 0) > width;
    while left.spans.len() > 1 && over(&left, &right) {
        drop_last(&mut left);
    }
    while right.spans.len() > 1 && over(&left, &right) {
        drop_last(&mut right);
    }
    if over(&left, &right) {
        // one part a side and still too wide (a long tool's name in the status): it ends in "…" beside the mark, where it
        // ran over it
        let room = width.saturating_sub(left.width() + usize::from(left.width() > 0));
        if let Some(sp) = right.spans.first_mut() {
            *sp = Span::styled(ellipsis(&sp.content, room), sp.style);
        }
    }
    (left, right)
}

/// Left and right content on one row.
pub fn split_row(f: &mut Frame, area: Rect, left: Line<'static>, right: Line<'static>, bg: Option<Color>) {
    let (left, right) = fit_row(left, right, area.width as usize);
    // paint the row background first: a styled Paragraph would repaint over the spans' own colors
    if let Some(c) = bg {
        f.render_widget(ratatui::widgets::Block::new().style(Style::new().bg(c)), area);
    }
    f.render_widget(Paragraph::new(left), area);
    f.render_widget(Paragraph::new(right).right_aligned(), area);
}

#[cfg(test)]
mod tests {
    /// A live cockpit view with nothing open.
    fn live_view() -> View {
        View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None }
    }

    /// Finished blocks' rows come from the cache only while they are made of the same things: an edited reply, a fold, a
    /// new width, another session at the same place, a reply turning hidden, all draw as a fresh render does.
    #[test]
    fn the_terminals_ground_is_set_and_given_back() {
        let canvas = Design::Zen.theme().canvas;
        let Color::Rgb(r, g, b) = canvas else { panic!() };
        assert_eq!(ground(canvas, Some((1, 2, 3)), true).unwrap(), format!("\x1b]11;rgb:{r:02x}/{g:02x}/{b:02x}\x1b\\"));
        assert_eq!(ground(canvas, Some((1, 2, 3)), false).unwrap(), "\x1b]11;rgb:01/02/03\x1b\\\x1b]111\x1b\\", "what it said it was, then its own default");
        // one that did not say what it was may not be able to go back; --theme terminal leaves the terminal's own
        assert_eq!([ground(canvas, None, true), ground(Color::Reset, Some((1, 2, 3)), true)], [None, None]);
    }

    #[test]
    fn kept_rows_draw_as_fresh_ones() {
        let fresh = |s: &Session, v: &View, width: usize| {
            KEPT_ROWS.with_borrow_mut(|k| *k = Kept::default());
            SETTLED.with_borrow_mut(|k| *k = Default::default());
            transcript(s, v, Design::Zen.theme(), &zen::OPTS, width)
        };
        let text = |t: &(Vec<Line<'static>>, (usize, usize), Vec<Option<usize>>)| t.0.iter().map(|l| format!("{l:?}")).collect::<Vec<_>>();
        let mut s = Session::new("", "medium");
        let long = "a line long enough to wrap at forty columns and then some more words\n".repeat(8);
        s.blocks.push(Block::Prompt(long.clone()));
        s.blocks.push(Block::Text { text: "## Result\n\nThe **check** passed, see `x`.\n\n- one\n- two".into(), live: false });
        let mut v = live_view();
        v.design = Design::Zen;
        let draw = |s: &Session, v: &View, width: usize| transcript(s, v, Design::Zen.theme(), &zen::OPTS, width);
        for width in [100, 40, 100] {
            assert_eq!(text(&draw(&s, &v, width)), text(&fresh(&s, &v, width)));
            assert_eq!(text(&draw(&s, &v, width)), text(&fresh(&s, &v, width)), "a second, cached frame");
        }
        v.open.insert(0);
        assert_eq!(text(&draw(&s, &v, 100)), text(&fresh(&s, &v, 100)), "the message opened");
        v.hover = Some(1);
        let hovered = draw(&s, &v, 100);
        assert_eq!(text(&hovered), text(&fresh(&s, &v, 100)));
        v.hover = None;
        assert_eq!(text(&draw(&s, &v, 100)), text(&fresh(&s, &v, 100)), "the shade went with the mouse");
        s.blocks[1] = Block::Text { text: "Another reply, as long.\n\n- one\n- two".into(), live: false };
        let other = draw(&s, &v, 100);
        assert!(other.0.iter().any(|l| l.to_string().contains("Another reply")), "{:?}", text(&other));
        assert_eq!(text(&other), text(&fresh(&s, &v, 100)), "an edited reply");
        s.profile = "chat".into();
        s.blocks[1] = Block::Text { text: format!("{}x", crate::live::HANDOFF), live: false };
        assert_eq!(text(&draw(&s, &v, 100)), text(&fresh(&s, &v, 100)), "a reply hidden in a chat");
        let mut t = Session::new("", "medium");
        t.blocks.push(Block::Prompt("another session".into()));
        t.blocks.push(Block::Text { text: "its own reply".into(), live: false });
        assert_eq!(text(&draw(&t, &v, 100)), text(&fresh(&t, &v, 100)), "another session at the same places");
        // the text after a run of steps was taken back and a step came in its place: the run goes on
        let step = || Block::Tool(Tool { id: "t".into(), name: "Bash".into(), input: serde_json::json!({"command": "ls"}), result: Some("ok".into()), error: false, started_ms: 0.0, done_ms: Some(1.0), sub: None, at: None, tests: None, word: None, lines: None });
        let words = || Block::Text { text: "words".into(), live: false };
        t.blocks.extend([step(), words(), words()]);
        draw(&t, &v, 100);
        t.blocks.truncate(3);
        t.blocks.extend([step(), words()]);
        assert_eq!(text(&draw(&t, &v, 100)), text(&fresh(&t, &v, 100)), "a run that grew");
    }

    /// The rows kept from frame to frame are what a fresh render makes, whatever comes and whatever is opened, folded or
    /// resized in between; and only the end of a conversation is drawn again.
    #[test]
    fn kept_rows_follow_a_conversation() {
        let (mut kept, mut drawn) = (0, 0);
        for seed in 1..=24u64 {
            let mut v = live_view();
            let (mut width, mut opts) = (90, &zen::OPTS);
            crate::session::random_run(seed, |s, k, roll| {
                let any = roll(s.blocks.len().max(1) as u64) as usize;
                match roll(24) {
                    0 | 1 => toggle(s, &mut v, any),
                    2 => toggle(s, &mut v, RUN_ROW + any),
                    3 => v.hover = [None, Some(any), Some(RUN_ROW + any)][roll(3) as usize],
                    4 => v.expand_all = roll(3) == 0,
                    5 => width = [90, 40][roll(2) as usize],
                    6 => opts = [&zen::OPTS, &cockpit::OPTS][roll(2) as usize],
                    7 => s.check_at = [None, Some(any)][roll(2) as usize],
                    8 => s.cwd = ["", "/tmp"][roll(2) as usize].into(),
                    9 => s.price_m = [None, Some((0.0, 0.0, 0.0))][roll(2) as usize],
                    10 => v.changed = vec![],
                    _ => {}
                }
                v.clock_ms = k as f64 * 10.0;
                if roll(3) == 0 {
                    return;
                }
                let th = [Design::Zen, Design::Cockpit][usize::from(roll(40) == 0)].theme();
                let now = transcript_rows(s, &v, th, opts, width);
                (kept, drawn) = (kept + now.kept.lines.len(), drawn + now.lines.len());
                // (held on to, it would make the next one start anew)
                drop(now);
                let now = transcript(s, &v, th, opts, width);
                let was = SETTLED.take();
                let fresh = transcript(s, &v, th, opts, width);
                SETTLED.set(was);
                assert!(now == fresh, "seed {seed}, event {k}");
            });
        }
        // (these runs leave checks and calls open for ever, which end what is kept)
        assert!(kept > drawn / 2, "{kept} rows kept, {drawn} drawn again");
    }

    /// While a reply streams into a long conversation, a frame makes the rows of that reply and of nothing before it: the
    /// messages before stay as they are, and so do the finished steps of the message at work.
    #[test]
    fn a_frame_makes_the_rows_of_the_live_end_only() {
        let tool = |k: usize| Block::Tool(Tool { id: format!("t{k}"), name: "Bash".into(), input: serde_json::json!({"command": "ls"}), result: Some("ok".into()), error: false, started_ms: 0.0, done_ms: Some(1.0), sub: None, at: None, tests: None, word: None, lines: None });
        let text = |t: &str, live: bool| Block::Text { text: t.into(), live };
        for (o, th) in [(&zen::OPTS, Design::Zen.theme()), (&cockpit::OPTS, Design::Cockpit.theme())] {
            let mut s = Session::new("", "medium");
            for k in 0..50 {
                s.blocks.extend([Block::Prompt(format!("message {k}")), tool(k), tool(k), text("A reply.", false)]);
            }
            s.blocks.push(Block::Prompt("the last".into()));
            for k in 0..200 {
                s.blocks.extend([text("Next.", false), tool(k), tool(k)]);
            }
            s.blocks.push(text("a", true));
            let mut v = live_view();
            for k in 0..4 {
                if let Some(Block::Text { text, .. }) = s.blocks.last_mut() {
                    text.push_str(" word");
                }
                let r = transcript_rows(&s, &v, th, o, 90);
                assert!(r.lines.len() <= 4 && r.kept.lines.len() > 600, "frame {k}: {} kept, {} made", r.kept.lines.len(), r.lines.len());
            }
            // everything open: the same, the figures of the conversation being as they were
            v.expand_all = true;
            assert!(transcript_rows(&s, &v, th, o, 90).lines.len() <= 4);
        }
    }

    /// What a frame costs as the conversation grows (`cargo test --release -- --ignored --nocapture frame_cost`).
    #[test]
    #[ignore]
    fn frame_cost() {
        let reply = "## Result\n\nThe check passed. Here is what changed and why it matters for the **next** step:\n\n- the parser now keeps `offset` across calls\n- the cache is cleared on reload\n- errors carry the file name\n\n```rust\nfn main() {\n    let x = parse(\"input\");\n    println!(\"{x:?}\");\n}\n```\n\nRun `cargo test` to see it pass. Nothing else in the module needed to move, and the public API is unchanged.\n";
        for turns in [10, 30, 60] {
            let mut s = Session::new("", "medium");
            for t in 0..turns {
                s.blocks.push(Block::Prompt(format!("PC fixture: turn {t:03} of the steady session")));
                s.blocks.push(Block::Text { text: format!("{reply}end-{t:03}"), live: false });
            }
            let mut v = live_view();
            v.design = Design::Zen;
            let th = Design::Zen.theme();
            let n = 200;
            let t0 = std::time::Instant::now();
            for _ in 0..n {
                std::hint::black_box(transcript(&s, &v, th, &zen::OPTS, 118));
            }
            let per_transcript = t0.elapsed().as_secs_f64() * 1e6 / n as f64;
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
            let t0 = std::time::Instant::now();
            for _ in 0..n {
                term.draw(|f| { draw(f, &s, &v); }).unwrap();
            }
            let per_draw = t0.elapsed().as_secs_f64() * 1e6 / n as f64;
            eprintln!("turns {turns:3}: transcript {per_transcript:8.1} µs, whole draw {per_draw:8.1} µs");
        }
    }

    /// Under 110 columns the cockpit's header carries the cost, after the status: "ready   ≈$0", not "≈$0ready".
    #[test]
    fn the_narrow_header_puts_the_cost_after_the_status() {
        let s = Session::new("", "medium");
        let v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
        term.draw(|f| { draw(f, &s, &v); }).unwrap();
        let top = (0..80).map(|x| term.backend().buffer()[(x, 0)].symbol().to_string()).collect::<String>();
        let (status, cost) = (top.find(&activity(&s, &v, Design::Cockpit.theme()).1).unwrap(), top.find("$").unwrap());
        assert!(status < cost, "{top}");
    }

    #[test]
    fn replay_strip_keeps_state_and_real_keys_without_a_live_composer() {
        let mut s = Session::new("Why does the retry test fail?", "medium");
        for design in [Design::Cockpit, Design::Zen] {
            let mut v = View { design, expand_all: false, scroll: 0, clock_ms: 18_000.0, speed: 0.25, paused: false, live: false, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
            for (width, height) in [(40, 12), (80, 24), (120, 34), (160, 40)] {
                for paused in [false, true] { for expanded in [false, true] { for initialized in [false, true] {
                    (v.paused, v.expand_all) = (paused, expanded);
                    s.model = if initialized { "example-model".into() } else { String::new() };
                    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
                    term.draw(|f| assert!(draw(f, &s, &v).composer.is_none())).unwrap();
                    let buf = term.backend().buffer();
                    let rows = (0..height).map(|y| (0..width).map(|x| buf[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>();
                    let screen = rows.join("\n");
                    let strip = rows.last().unwrap();
                    assert!(strip.contains(if paused { "Replay paused" } else { "Replay playing" }) && strip.contains("q quit"), "{width} {design:?}: {screen}");
                    assert!(!screen.contains("connecting") && !screen.contains(PLACEHOLDER), "{screen}");
                    if !initialized { assert!(!screen.contains("thinking"), "{screen}"); }
                    assert!(screen.contains("Offline recording"), "{screen}");
                    if width >= 80 {
                        for key in [if paused { "Space resume" } else { "Space pause" }, "Tab layout", if expanded { "e fold" } else { "e expand" }] {
                            assert!(strip.contains(key), "{width} {design:?}: {strip}");
                        }
                        assert!(rows.iter().any(|r| r.contains("00:18") && r.contains("0.25×") && r.contains("←/→ speed") && r.contains("↑/↓ scroll")), "{screen}");
                    }
                } } }
                // The same layouts still expose a real draft area in live mode, never the replay strip.
                (v.live, v.input, v.cursor) = (true, "a draft".into(), 7);
                let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
                term.draw(|f| assert!(draw(f, &s, &v).composer.is_some())).unwrap();
                let screen = term.backend().buffer().content().iter().map(|c| c.symbol()).collect::<String>();
                assert!((width < 80 || screen.contains("a draft")) && !screen.contains("q quit") && !screen.contains("Offline recording"), "{screen}");
                (v.live, v.input, v.cursor) = (false, String::new(), 0);
            }
            // Missing model metadata must not hide a recording's actual completion state.
            s.model.clear();
            s.activity = Activity::Done;
            assert_eq!(activity(&s, &v, &DARK).1, "done");
            s.activity = Activity::Starting;
        }
    }

    #[test]
    fn model_rows_read_as_names_and_even_prices() {
        assert_eq!(super::pretty_label("deepseek-v4.1-flash-1017 (fast)"), "DeepSeek V4.1 Flash 1017 (fast)");
        assert_eq!(super::pretty_label("Gemini 4 Argon (no thinking)"), "Gemini 4 Argon (no thinking)");
        assert_eq!(super::pretty_label("Opus 5.5"), "Opus 5.5");
        assert_eq!([super::even_price("0.0169 / 0.0677"), super::even_price("0 / 0"), super::even_price("1.4 / 4.4"), super::even_price("0.15 / 0.6"), super::even_price("plan")],
            ["0.017 / 0.068", "free", "1.4 / 4.4", "0.15 / 0.6", "plan"].map(String::from));
        // with the cached price between: evened too, "–" where the list states none, free on nothing in or out
        assert_eq!([super::even_price("0.0693 / 0.00462 / 0.396"), super::even_price("0.3 / – / 0.9"), super::even_price("0 / – / 0"), super::even_price("0 / 0 / 0"), super::even_price("1 / x / 2")],
            ["0.069 / 0.0046 / 0.4", "0.3 / – / 0.9", "free", "free", "1 / x / 2"].map(String::from));
        // the lowest of several providers' is no price of its own, and never free
        assert_eq!([super::even_price("from 0.0307 / – / 0.0613"), super::even_price("from 0 / – / 0"), super::even_price("varies")], ["from 0.031 / – / 0.061", "from 0", "varies"].map(String::from));
    }

    #[test]
    fn model_names_match_the_desktop_app() {
        // the cases of desktop/src/lib/types.ts MODEL_NAMES
        for (id, want) in [("claude-opus-5-5", "Opus 5.5"), ("claude-haiku-4-5-20251001", "Haiku 4.5"), ("haiku", "Haiku"), ("claude-opus-4-6-thinking", "Opus 4.6 thinking"),
            ("claude-opus-4.6", "Opus 4.6"),
            ("deepseek-v4.1-flash-1017-fast", "DeepSeek V4.1 Flash 1017 Fast"), ("deepseek-v4-1-flash-1017", "DeepSeek V4.1 Flash 1017"),
            ("gpt-6.1-sol", "GPT-6.1 Sol"), ("gpt-5", "GPT-5"), ("glm-5.3-flash-ultrafast", "GLM-5.3 Flash Ultrafast"), ("mistral-small-2603", "Mistral Small 2603"),
            ("codestral-2508", "Codestral 2508"), ("grok-4.7", "Grok 4.7"), ("agy/gemini-4-hydrogen-high", "Gemini 4 Hydrogen"), ("muse-ember", "Muse Ember"),
            ("baidu/ernie-5.5-flash-preview:free", "ERNIE 5.5 Flash Preview (free)"), ("ernie-5-5-flash-preview", "ERNIE 5.5 Flash Preview"),
            ("nemotron-3.5-super-vl", "Nemotron 3.5 Super VL"), ("qwen3.8-flash-next-unsloth-ud-iq3_xxs", "Qwen3.8 Flash Next Unsloth UD IQ3_XXS"),
            ("qwen3-8-omni-flash", "Qwen3.8 Omni Flash"), ("gemma-3-4b-it", "Gemma 3 4B IT"), ("codestral-2508 off 0.3,0.03,0.9", "Codestral 2508"), ("zai-glm-5.3", "Z.ai GLM-5.3")] {
            assert_eq!(super::pretty_model(id), want, "{id}");
        }
    }

    #[test]
    fn models_and_the_lane_read_as_words() {
        assert_eq!([super::model_short("claude-opus-5-5"), super::model_short("fable-5-2"), super::model_short("claude-haiku-4-5-20251001"), super::model_short("gpt-6.2-sol")],
            ["Opus 5.5", "Fable 5.2", "Haiku 4.5", "GPT-6.2 Sol"].map(String::from));
        assert_eq!(super::model_notice("model: claude-fable-5-2 at high for the rest of the session (the conversation goes on; its cache is rebuilt once)").as_deref(),
            Some("model: Fable 5.2 (high) from here on (the conversation goes on; its cache is rebuilt once)"));
        assert_eq!(super::lane_notice("lane default: opus-5-5 medium, repo profile (4150 tracked files)").as_deref(), Some("started on Opus 5.5 (medium), repo profile (4150 tracked files)"));
        assert_eq!(super::lane_notice("lane default: opus-5-5 medium · repo profile (4150 tracked files)").as_deref(), Some("started on Opus 5.5 (medium), repo profile (4150 tracked files)"), "a recording from before 0.3.7");
    }

    /// A notice's commands are drawn as code, as in a reply and in the window; a mark without its pair stays what it is.
    #[test]
    fn a_notice_shows_its_commands_as_code() {
        let th = Design::Zen.theme();
        let parts = |t: &str| super::with_commands(t, st(th.err), th).into_iter().map(|s| (s.content.to_string(), s.style.bg == Some(th.field))).collect::<Vec<_>>();
        let own = |t: &str, code: bool| (t.to_string(), code);
        assert_eq!(parts("run `claude update` now"), [own("run ", false), own("claude update", true), own(" now", false)]);
        assert_eq!(parts("`a` or `b`"), [own("a", true), own(" or ", false), own("b", true)]);
        for plain in ["no marks", "one ` alone", "```json", "`` empty"] {
            assert_eq!(parts(plain), [own(plain, false)]);
        }
        assert!(parts("").is_empty());
        let mut s = Session::new("", "medium");
        s.blocks.push(Block::Notice { text: super::CLAUDE_NOT_SIGNED_IN.into(), error: true, ended: false });
        let rows = transcript(&s, &View { design: Design::Zen, ..live_view() }, th, &zen::OPTS, 120).0.iter().map(|l| l.to_string().trim_end().to_string()).collect::<Vec<_>>();
        assert!(rows.iter().any(|r| r.starts_with("! Claude Code isn't signed in. Run claude auth login in a terminal, then")), "{rows:#?}");
    }

    #[test]
    fn readable_notice_takes_the_message() {
        let old = r#"provider · provider error in stream: {"message":"[404]: x"#;
        assert_eq!(super::readable_notice(old).as_deref(), Some("provider error: [404]: x"), "a recording from before 0.3.7");
        let raw = r#"provider: provider error in stream: {"message":"[404]: Antigravity upstream error (404): Requested entity was not found.","type":"invalid_request_error","code"#;
        assert_eq!(super::readable_notice(raw).as_deref(), Some("provider error: Antigravity upstream error (404): Requested entity was not found."));
        assert_eq!(super::without_repeated_code("[429]: slow down"), "[429]: slow down", "a code said once stays");
        assert_eq!(super::readable_notice("route: HTTP 403: refused"), None);
    }

    use super::*;

    #[test]
    fn a_failed_command_run_again_and_passed_is_retried() {
        let tool = |cmd: &str, error: bool| Tool { id: String::new(), name: "bash".into(), input: serde_json::json!({"command": cmd}), result: Some("x".into()), error, started_ms: 0.0, done_ms: Some(1.0), sub: None, at: None, tests: None, word: None, lines: None };
        let cwd = "/p";
        assert_eq!(run_key(&tool("python -m pytest -q", true), cwd), run_key(&tool("cd /p && python3 -m pytest -q 2>&1 | tail -15", false), cwd));
        assert_ne!(run_key(&tool("npm test", true), cwd), run_key(&tool("ls", false), cwd));
        // another seed, another script: not the same command again (one row hid the one that failed, review 55)
        assert_ne!(run_key(&tool("SEED=1 cargo test", true), cwd), run_key(&tool("SEED=2 cargo test", false), cwd));
        assert_ne!(run_key(&tool("./day1", true), cwd), run_key(&tool("./day2", false), cwd));
    }

    #[test]
    fn a_cd_into_the_project_leaves_the_step_title() {
        let cwd = "/private/tmp/p/shelf";
        assert_eq!(strip_cd("cd /private/tmp/p/shelf && python3 -m pytest -q", cwd), "python3 -m pytest -q");
        assert_eq!(strip_cd("cd /tmp/p/shelf/ && ls", cwd), "ls", "/tmp is /private/tmp");
        assert_eq!(strip_cd("cd \"/private/tmp/p/shelf\" && git diff", cwd), "git diff");
        assert_eq!(strip_cd("cd . && make", cwd), "make");
        assert_eq!(strip_cd("cd /etc && ls", cwd), "cd /etc && ls", "elsewhere: kept");
        assert_eq!(strip_cd("cd /private/tmp/p/shelf; ls", cwd), "cd /private/tmp/p/shelf; ls", "no &&: kept");
        assert_eq!(strip_cd("cdk deploy", cwd), "cdk deploy");
    }

    #[test]
    fn a_link_redrawn_in_part_is_still_closed() {
        use ratatui::backend::Backend;
        let area = Rect::new(0, 0, 40, 1);
        let mut a = ratatui::buffer::Buffer::empty(area);
        a.set_string(0, 0, "see GitHub changelog now", Style::default());
        for x in 4..20 {
            a[(x, 0)].modifier.insert(Modifier::UNDERLINED);
        }
        link_cells(&mut a, area, &[("GitHub changelog".into(), "https://github.blog/c".into())]);
        // the next frame changes only the link's first cell (a drag selection that starts there): ratatui writes only
        // that cell, and an opening without its closing left every later cell a link, underlined (2026-11-11)
        let mut b = a.clone();
        b[(4, 0)].modifier.insert(Modifier::REVERSED);
        let mut out = Vec::new();
        ratatui::backend::CrosstermBackend::new(&mut out).draw(b.diff(&a).into_iter()).unwrap();
        let out = String::from_utf8_lossy(&out);
        let (all, closes) = (out.matches("\x1b]8;").count(), out.matches("\x1b]8;;\x1b\\").count());
        assert!(all > closes && all - closes == closes, "every opened link is closed: {out:?}");
    }

    #[test]
    fn claude_and_lean_edits_read_the_same() {
        let tool = |name: &str, input: serde_json::Value| Tool { id: String::new(), name: name.into(), input, result: None, error: false, started_ms: 0.0, done_ms: None, sub: None, at: None, tests: None, word: None, lines: None };
        let lean = tool("mcp__lean__edit", serde_json::json!({"path": "/r/a.ts", "old": "x", "new": "y"}));
        let claude = tool("Edit", serde_json::json!({"file_path": "/r/a.ts", "old_string": "x", "new_string": "y", "replace_all": false}));
        for t in [&lean, &claude] {
            assert_eq!(short_name(&t.name), "edit");
            assert_eq!((tool_arg(t, "path"), tool_arg(t, "old"), tool_arg(t, "new")), ("/r/a.ts", "x", "y"));
        }
        assert_eq!(short_name("Grep"), "Grep");
        assert_eq!(short_name("Bash"), "bash");
    }

    #[test]
    fn task_output_is_shown_as_plain_text() {
        assert_eq!(plain("\x1b[32mok\x1b[0m 3 passed\r\n\x1b[2Kdone"), "ok 3 passed\ndone");
        // untrusted output cannot drive the terminal: OSC (clipboard write, title) with either terminator, DCS, C1 CSI,
        // BEL, backspace and a bidi override are gone or visible
        assert_eq!(plain("a\x1b]52;c;cm0gLXJm\x07b\x1b]0;title\x1b\\c"), "abc");
        assert_eq!(plain("\x1bPq#0;2;0;0;0\x1b\\x"), "x");
        assert_eq!(plain("\u{9b}31m\x07\x08\u{202e}rm"), "\u{FFFD}31m\u{FFFD}\u{FFFD}\u{FFFD}rm");
        assert!(!plain("\x1b[?1049h\x1b(0\x1b=x").chars().any(|c| c.is_control()));
    }

    #[test]
    fn a_long_task_list_follows_the_selection() {
        let row = |i: usize| TaskRow { kind: "local_bash".into(), description: format!("task number {i}"), status: "completed".into(), secs: 2,
            output: String::new(), agent: String::new(), tokens: 0, tools: 0, doing: String::new() };
        let draw = |selected: usize| {
            let p = TasksPanel { rows: (0..40).map(row).collect(), selected };
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
            term.draw(|f| { draw_tasks(f, &p, Design::Cockpit.theme(), f.area()); }).unwrap();
            let b = term.backend().buffer().clone();
            (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>().join("\n")
        };
        let top = draw(0);
        assert!(top.contains("› completed") && top.contains("task number 0 ") && top.contains("more") && !top.contains("earlier"), "{top}");
        let low = draw(39);
        assert!(low.contains("task number 39") && low.contains("earlier") && !low.contains(" more"), "the last one in view: {low}");
        let mid = draw(20);
        assert!(mid.contains("task number 20") && mid.contains("earlier") && mid.contains("more"), "{mid}");
    }

    /// Rows break between items, each whole, a fold mark never alone, and the composer between words (design review 13).
    #[test]
    fn rows_break_between_items_and_the_composer_between_words() {
        let text = |l: &Line| l.spans.iter().map(|s| s.content.to_string()).collect::<String>();
        let tools = Line::from(vec![Span::raw("⌁ "), Span::raw(whole("ran 4 tools")), Span::raw(format!("   {}  {}   {}", whole("bash ×2"), whole("edit ×1"), whole("11 lines"))),
            Span::raw(format!("   {}", whole("thought ~20 tok"))), Span::raw(format!("   {}", whole("2 failed")))]);
        for width in [76usize, 60, 40] {
            let rows: Vec<String> = wrap(tools.clone(), width, &[Span::raw("  ")]).iter().map(text).collect();
            assert!(rows.iter().all(|r| !r.contains(NBSP) && r.width() <= width), "{width}: {rows:#?}");
            assert!(rows.iter().any(|r| r.contains("2 failed")) && rows.iter().any(|r| r.contains("thought ~20 tok")), "{width}: {rows:#?}");
        }
        let done = Line::from(vec![Span::raw("✓ Done"), Span::raw(format!("  {}  {}", whole("2 min 03 s"), whole("cost not known"))), Span::raw(FOLD_SHUT)]);
        let rows: Vec<String> = wrap(done, 33, &[]).iter().map(text).collect();
        assert!(rows.iter().all(|r| r.trim() != "▸") && rows.last().unwrap().ends_with("cost not known  ▸"), "{rows:#?}");
        // the ctrl-o "so far:" facts: whole, and no "·" at a row's start or end (design review 14: one ended "·" at 80 columns)
        let facts = ["↑ 15.0k", "5 calls", "cache 32% (4.8k)", "↓ 800", "1 file", "<0.1 s to first token", "486 t/s end to end"].map(String::from);
        for room in [78, 54, 30] {
            let rows: Vec<String> = fact_rows("so far:", &facts, room).iter().map(|r| r.replace(NBSP, " ")).collect();
            assert!(rows.iter().any(|r| r.contains("<0.1 s to first token")) && rows.iter().any(|r| r.contains("486 t/s end to end")), "{rows:#?}");
            assert!(rows.iter().all(|r| r.width() <= room && !r.starts_with('·') && !r.trim_end().ends_with('·')), "{room}: {rows:#?}");
        }
        assert_eq!(super::tenths(0.04), "<0.1 s");
        assert_eq!(super::tenths(1.46), "1.5 s");
        // the composer: words whole where they fit; a click and up/down land where the text is drawn
        let typed = "this is a long message that will wrap onto a second line in the composer box and keep going";
        let v = View { input: typed.into(), cursor: typed.len(), ..live_view() };
        let rows = composer_layout(&v, 30);
        fn cells<'a>(v: &'a View, r: &Row) -> Vec<(&'a str, Option<usize>)> { row_cells(&v.input, &[], cursor_at(v), r) }
        let lines: Vec<String> = rows.iter().map(|r| cells(&v, r).iter().filter(|(_, i)| i.is_some()).map(|(c, _)| *c).collect()).collect();
        assert!(lines.iter().all(|l| l.chars().count() <= 31), "{lines:#?}");
        let words: Vec<&str> = typed.split(' ').collect();
        assert!(lines.iter().all(|l| l.split_whitespace().all(|w| words.contains(&w))), "no word cut: {lines:#?}");
        assert_eq!(lines.concat(), typed, "every character once");
        for k in 0..rows.len() - 1 {
            assert_eq!(rows[k].end, cells(&v, &rows[k + 1]).iter().find_map(|(_, i)| *i).unwrap(), "a click past a row's end lands on the next row's start");
        }
        assert_eq!(composer_height(&v, 36) as usize, rows.len().min(COMPOSER_MAX_ROWS) + 2, "the box as tall as the rows drawn");
        // up and down from several places: a drawn row up or down, by the rows drawn with the cursor where it is
        for word in ["this", "wrap", "second", "composer", "going"] {
            for at in [typed.find(word).unwrap(), typed.find(word).unwrap() + 2] {
                let here = View { input: typed.into(), cursor: at, ..live_view() };
                let rows = composer_layout(&here, 30);
                let row_of = |i: usize| rows.iter().position(|r| cells(&here, r).iter().any(|(_, j)| *j == Some(i))).unwrap_or(rows.len() - 1);
                let r = cursor_row(&rows, at);
                match composer_step(&here, 34, false) {
                    Some(up) => assert_eq!(row_of(up) + 1, r, "up from {at}"),
                    None => assert_eq!(r, 0, "up from the first row goes to the history"),
                }
                match composer_step(&here, 34, true) {
                    Some(down) => assert_eq!(row_of(down), r + 1, "down from {at}"),
                    None => assert_eq!(r, rows.len() - 1),
                }
            }
        }
        // a no-break space in the text itself: after a plain space a row may still break there
        let rows: Vec<String> = wrap(Line::from("aaaa \u{a0}bbbb"), 6, &[]).iter().map(text).collect();
        assert!(rows.len() == 2 && rows.iter().all(|r| r.width() <= 6), "{rows:?}");
        let rows: Vec<String> = wrap(Line::from("aa x\u{a0}y"), 4, &[]).iter().map(text).collect();
        assert_eq!(rows, ["aa ", "x y"], "an item in the text keeps together");
    }

    /// The model's name first, whose it is shortened or dropped, and no two rows alike: at 100 columns "Mistral …tral Mistral
    /// Vibe" stood three times and "Nemotron 3…ree) OpenRouter" four (design review 13).
    #[test]
    fn model_names_win_over_providers_and_never_read_alike() {
        let rows = [("Codestral 2508, mistral", "Mistral Vibe"), ("Mistral Large 4, mistral", "Mistral Vibe"), ("Mistral Medium 3.5, mistral", "Mistral Vibe"),
            ("Mistral Large 4", "Mistral"), ("Nemotron 3 Super 120B A12B (free)", "OpenRouter"), ("Nemotron 3 Nano 30B A3B (free)", "OpenRouter"),
            ("Nemotron 3 Nano 9B V2 (free)", "OpenRouter"), ("Nemotron 3 Nano 12B V2 VL (free)", "OpenRouter"), ("DeepSeek V4.1 Flash 1017", ""),
            ("DeepSeek V4.1 Flash 1017", "Mistral"), ("DeepSeek V4.1 Flash 1017", "OpenRouter"), ("GLM-5.3", "Mistral Vibe")];
        // a provider and its region's twin, one model at both
        let twins = [("MiniMax M3", "MiniMax Plan"), ("MiniMax M3", "MiniMax Plan China"), ("Kimi K3.1", "Kimi Code"), ("Kimi K3.1", "Kimi Code China")];
        for lw in [24usize, 20, 16] {
            let shown: Vec<String> = model_cells(&twins, lw).iter().map(|(n, p)| format!("{n} {p}")).collect();
            for (i, a) in shown.iter().enumerate() {
                assert!(shown.iter().skip(i + 1).all(|b| a != b), "{lw}: twins read alike: {shown:#?}");
            }
        }
        for lw in [26usize, 20, 14] {
            let cells = model_cells(&rows, lw);
            let shown: Vec<String> = cells.iter().map(|(n, p)| if p.is_empty() { n.clone() } else { format!("{n} {p}") }).collect();
            assert!(shown.iter().all(|t| t.chars().count() <= lw), "{lw}: {shown:#?}");
            for (i, a) in shown.iter().enumerate() {
                assert!(shown.iter().skip(i + 1).all(|b| a != b), "{lw}: two rows read \"{a}\": {shown:#?}");
            }
            if lw == 26 {
                assert_eq!(&shown[1], "Mistral Large 4, mistral", "the name whole, the provider dropped first");
                assert_eq!(&shown[3], "Mistral Large 4 Mistral", "both where both fit");
                assert_eq!(&shown[11], "GLM-5.3 Mistral Vibe");
            }
        }
    }

    #[test]
    fn empty_and_shrinking_pickers_reset_the_scroll_window() {
        for slot in 0..8 {
            assert_eq!(stable_first(slot, 40, 50, 5), 36);
            assert_eq!(stable_first(slot, usize::MAX, 0, 0), 0);
            assert_eq!(stable_first(slot, 40, 3, 2), 1);
            assert_eq!(stable_first(slot, 0, 50, 5), 0);
        }
        let p = LoginPanel { filter: "no-such-provider".into(), rows: vec![], selected: usize::MAX, form: None, ..Default::default() };
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
        term.draw(|f| { draw_login(f, &p, Design::Zen.theme(), f.area()); }).unwrap();
        let text = term.backend().buffer().content.iter().map(|c| c.symbol()).collect::<String>();
        assert!(text.contains("no provider matches") && text.contains("esc clears") && !text.contains("enter logs in"));
    }

    #[test]
    fn project_references_display_the_path_but_only_web_links_open() {
        let text = "[guide](docs/retry.md) [web](https://example.com) [README.md](README.md)";
        let shown = links(text).into_iter().map(|(s, _)| s).collect::<String>();
        assert_eq!(shown, "guide (docs/retry.md) web README.md");
        assert_eq!(reply_links(text), [("web".into(), "https://example.com".into())]);
        assert_eq!(links("[raw](../file.md)"), [("[raw](../file.md)".into(), None)]);
    }

    #[test]
    fn model_picker_shows_rows_effort_and_why_not() {
        let row = |label: &str, state: u8, stale: bool| ModelRow { label: label.into(), provider: String::new(), place: "SubRouter (kriora, shared-openai-pro-50, shared-openai-pro-52)".into(),
            price: even_price("0.0387 / 0.0039 / 0.194"), note: "cached 81%, checked today".into(), bench: "6.8 (308)".into(), aa: "32".into(),
            state, why: match state {
                1 => "no key: set the environment variable SUBROUTER_API_KEY before starting tazuna".into(),
                2 => "not trusted: the code would go to subrouter.ai; add the line subrouter.ai to ~/.config/tazuna/trusted-providers".into(),
                _ => String::new(),
            }, stale, current: false, ..Default::default() };
        let mut p = ModelsPanel { rows: vec![row("Opus 5.5", 0, false), row("deepseek-v4.1-flash-1017 (fast)", 1, false), row("gpt-6.1-sol", 2, true), row("gpt-6-luna", 0, true)], selected: 0, filter: String::new(),
            groups: vec![("All models".into(), 4, true, String::new()), ("SubRouter".into(), 4, true, String::new())], group: 1, in_models: true, effort: None };
        let draw = |p: &ModelsPanel, w: u16| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, 24)).unwrap();
            term.draw(|f| { draw_models(f, p, Design::Cockpit.theme(), f.area()); }).unwrap();
            let b = term.backend().buffer().clone();
            (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>()
        };
        // 78 columns (the user's screen, 2026-11-01: a 70-column panel cut every price), 50 and 120: every price whole and
        // in one column; "fast" survives a cut label
        for w in [50u16, 78, 120] {
            let lines = draw(&p, w);
            let rows: Vec<&String> = lines.iter().filter(|l| l.contains("0.039/0.0039/0.19")).collect();
            assert_eq!(rows.len(), 4, "{w}: {lines:#?}");
            let at: Vec<usize> = rows.iter().map(|l| l[..l.find("0.039/0.0039/0.19").unwrap_or_else(|| panic!("{w}: price cut: {l}"))].chars().count()).collect();
            assert!(at.windows(2).all(|x| x[0] == x[1]), "{w}: {rows:?}");
            assert!(rows[1].contains("fast)"), "{w}: {}", rows[1]);
            let head = lines.iter().find(|l| l.contains(PRICE_HEAD)).unwrap();
            if w == 120 {
                assert!(head.contains("bench") && head.trim_end_matches(['│', ' ']).ends_with("AA"), "{w}: {head}");
                assert!(rows[1].contains("  6.8  ") && !rows[1].contains("(308)"), "{w}: {}", rows[1]);
            } else {
                assert!(!head.contains("bench") && lines.concat().contains("6.8 (308)"), "{w}: {lines:?}");
            }
            let text = lines.concat();
            assert!(text.contains("shared-openai-pro-52"), "{w}: the provider list wraps whole: {lines:#?}");
        }
        assert_eq!(wrap_words("ab cd efghij k", 4), ["ab", "cd", "efgh", "ij k"]);
        let wide = draw(&p, 200);
        assert!(wide.concat().contains("SubRouter") && wide.concat().contains("All models"), "the providers pane");
        // whose a model is, after its name and not in it
        p.rows[3].provider = "Mistral".into();
        assert!(draw(&p, 120).iter().any(|l| l.contains("gpt-6-luna Mistral ")), "the provider beside the name");
        p.rows[3].provider.clear();
        // At 80 the score columns give way so the model and both providers fit in full.
        let mut two = ModelsPanel { rows: vec![row("DeepSeek V4.1 Flash 1017", 0, false), row("DeepSeek V4.1 Flash 1017", 0, false), row("DeepSeek V4.1 Flash 1017", 0, false)],
            selected: 0, filter: String::new(), groups: vec![("All models".into(), 3, true, String::new()), ("SubRouter".into(), 1, true, String::new()), ("OpenRouter".into(), 1, true, String::new())],
            group: 0, in_models: true, effort: None };
        (two.rows[1].provider, two.rows[2].provider) = ("OpenRouter".into(), "DeepSeek".into());
        let lines = draw(&two, 80);
        let rows: Vec<String> = lines.iter().filter(|l| l.contains("0.039/0.0039/0.19")).map(|l| l[..l.find("0.039/").unwrap()].to_string()).collect();
        assert!(rows.len() == 3 && rows[1].contains("DeepSeek V4.1 Flash 1017 OpenRouter") && rows[2].contains("DeepSeek V4.1 Flash 1017 DeepSeek"), "{lines:#?}");
        assert!(rows[0] != rows[1] && rows[1] != rows[2] && rows[0] != rows[2], "{rows:#?}");
        // some 70 providers with long names (0.1.196): at 80 columns the models' names keep the room they had (the pane took
        // 11 columns, review 11), and the pane scrolls with the selection (it went off the pane after ~15 rows)
        let many = ModelsPanel { rows: vec![row("Qwen3 Coder Plus 2025 09", 0, false)], selected: 0, filter: String::new(),
            groups: std::iter::once(("All models".to_string(), 3458, true, String::new()))
                .chain((1..70).map(|i| (format!("Alibaba Model Studio China {i}"), 120, i < 5, String::new()))).collect(),
            group: 60, in_models: true, effort: None };
        let lines = draw(&many, 80);
        assert!(lines.iter().any(|l| l.contains("Qwen3 Coder Plus 2025 09 ")), "the name whole at 80 columns: {lines:#?}");
        assert!(lines.iter().any(|l| l.contains("›○ Alibaba Mo…  120")) && !lines.iter().any(|l| l.contains("All models")), "the selected provider in view, its count kept: {lines:#?}");
        // with a search typed, esc empties it first, and the hint says that
        assert!(draw(&two, 80).concat().contains("esc closes"));
        two.filter = "deepseek v4.1".into();
        let text = draw(&two, 80).concat();
        assert!(text.contains("esc clears the search") && !text.contains("esc closes"), "{text}");
        // the detail line says what to do: the variable to set, the line to add (it named `source ~/.subrouter-key`, a
        // file only the bench's machines have, until 0.1.77)
        for (i, want) in [(0, "cached 81%"), (1, "SUBROUTER_API_KEY"), (2, "trusted-providers"), (3, "stale")] {
            p.selected = i;
            assert!(draw(&p, 78).concat().contains(want), "row {i}: {want}");
        }
        // effort is not on the model rows: ← → move between the panes, and a model chosen gets its effort after
        let text = draw(&p, 120).concat();
        assert!(!text.contains("‹") && text.contains("← providers") && text.contains("enter chooses") && text.contains("esc closes") && text.contains("4 models"), "{text}");
        p.effort = Some(("deepseek-v4.1-flash-1017".into(), vec!["high".into(), "max".into()], 1, "↑↓ effort   enter use   esc models", String::new()));
        let text = draw(&p, 120).join("\n");
        assert!(text.contains("deepseek-v4.1-flash-1017   effort") && text.contains("› max") && text.contains("  high") && text.contains("esc models"), "{text}");
        // a Claude switch in a long conversation shows its price under the levels, and asks for a second enter
        p.effort = Some(("Opus 5.5".into(), vec!["medium".into(), "high".into()], 1, "enter again to switch   esc models",
            "Enter again to switch: the next message re-reads ~514k tokens without the cache (≈$4.11 of plan usage).".into()));
        let text = draw(&p, 120).join(" ");
        assert!(text.contains("Enter again to switch: the next") && text.contains("enter again to switch   esc models"), "{text}");
    }

    #[test]
    fn the_plan_is_named_only_on_claude() {
        // a free own-loop model: $0, not "$0 on Claude plan"
        let mut s = crate::session::Session::new("", "");
        s.apply(&serde_json::json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0}), 1.0);
        assert_eq!(super::cost_str(&s), "$0");
    }

    #[test]
    fn the_command_menu_lists_commands_over_the_box() {
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: "/re".into(), cursor: 3, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let cmds: Vec<String> = ["new", "resume", "review", "rewind", "security-review"].map(String::from).to_vec();
        v.menu = crate::editor::command_menu("re", &cmds, &[]);
        v.menu_sel = 1;
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(110, 30)).unwrap();
        term.draw(|f| draw_menu(f, &v, Design::Cockpit.theme(), Rect::new(0, 0, 110, 26))).unwrap();
        let b = term.backend().buffer().clone();
        let text: Vec<String> = (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>().trim_end().to_string()).collect();
        let all = text.join("\n");
        for want in ["╭ commands ─", " 2/4 ─╮", "›/review", "↑↓ move   enter runs   tab fills in   esc clears", "/resume", "Continue an earlier conversation of this folder", "/security-review", "A security review"] {
            assert!(all.contains(want), "{want}\n{all}");
        }
        assert!(!all.contains("/new"), "only matches: {all}");
        // Claude's after tazuna's, under their heading, without "Claude: " in each (design review 14)
        let row = |w: &str| text.iter().position(|l| l.contains(w)).unwrap();
        assert!(row("/rewind") < row("│ Claude") && row("│ Claude") + 1 == row("/security-review") && !all.contains("Claude: "), "{all}");
        // the menu sits on the transcript's bottom rows, just over the box (a row more for the heading)
        let first = text.iter().position(|l| l.contains("commands")).unwrap();
        assert_eq!(first, 26 - 5 - 2, "{all}");
        // nothing matches: the frame says so (the menu just went)
        (v.menu, v.input) = (vec![], "/zz".into());
        term.draw(|f| { draw(f, &Session::new("", "medium"), &v); }).unwrap();
        let all: String = term.backend().buffer().content().iter().map(|c| c.symbol()).collect();
        assert!(all.contains("no command matches /zz") && all.contains("╰ esc clears ─"), "{all}");
    }

    #[test]
    fn login_lists_providers_then_a_page_that_asks_for_the_key() {
        let row = |n: &str, s: &str| (n.to_string(), s.to_string(), String::new());
        let mut p = LoginPanel { filter: String::new(), rows: vec![row("Claude", "subscription (the claude CLI's own login)"), row("SubRouter", "logged in"),
            row("Mortera", "not logged in")], selected: 2, form: None, ..Default::default() };
        let draw = |p: &LoginPanel, w: u16| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, 30)).unwrap();
            term.draw(|f| { draw_login(f, p, Design::Cockpit.theme(), f.area()); }).unwrap();
            let b = term.backend().buffer().clone();
            (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>().trim_end().to_string()).collect::<Vec<_>>()
        };
        let list = draw(&p, 100).join("\n");
        assert!(list.contains("› Mortera") && list.contains("not logged in") && list.contains("↑↓ move   enter logs in   type to search   esc closes"), "{list}");
        // 80 columns with 0.1.196's longest names: a state whole beside the longest name (it lost "trusted yet", review 11)
        let mut wide = LoginPanel { filter: String::new(), rows: vec![row("Alibaba Model Studio China", "key in this terminal only, not trusted yet"), row("DeepSeek", "logged in")],
            selected: 1, form: None, ..Default::default() };
        assert!(draw(&wide, 80).join("\n").contains("Alibaba Model Studio China  key in this terminal only, not trusted yet"), "{}", draw(&wide, 80).join("\n"));
        wide.rows[0].1 = "x".repeat(200);
        assert!(draw(&wide, 80).join("\n").contains("xxx…"), "longer still: cut with …");
        p.form = Some(LoginForm { name: "Mortera".into(), page: "https://mortera.cloud".into(), opened: true, place: "your Mortera dashboard".into(),
            example: String::new(), typed: 5, host: "mortera.cloud".into(), var: "MORTERA_API_KEY".into(), has: String::new(), note: String::new(),
            sign_in: String::new(), confirm: false, other: false, gateway: None, address: None, ..Default::default() });
        // 60 columns: nothing cut, the long lines wrap
        for w in [60u16, 100] {
            let page = draw(&p, w).join("\n");
            for want in ["log in to Mortera", "https://mortera.cloud", "opened in your browser", "Paste your Mortera API key", "› •••••▍",
                         "enter saves the key esc cancels", "mortera.cloud on your trusted"] {
                // (a sentence may break at the frame's edge)
                assert!(page.replace('│', " ").split_whitespace().collect::<Vec<_>>().join(" ").contains(want), "{w}: {want}\n{page}");
            }
        }
        // Vibe's warning as it is written, on the page of the row it is on, at 80x24 where the page is tightest: whole
        let vibe = crate::models::LOGINS.iter().find(|l| l.name == "Mistral Vibe").unwrap();
        p.form = Some(LoginForm { name: vibe.name.into(), page: vibe.page.into(), opened: true, place: vibe.place.into(), example: vibe.example.into(),
            typed: 5, host: vibe.host().into(), var: vibe.vars.join(" / "), has: String::new(), note: vibe.note.into(), sign_in: String::new(), confirm: false, other: false, gateway: None, address: None, ..Default::default() });
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
        term.draw(|f| { draw_login(f, &p, Design::Cockpit.theme(), f.area()); }).unwrap();
        let b = term.backend().buffer().clone();
        let page = (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>().join("\n")
            .replace('│', " ").split_whitespace().collect::<Vec<_>>().join(" ");
        for want in ["Since 2026-12-01", "other clients' calls as API use", "may break its terms", "Paste your Mistral Vibe API key", "esc cancels"] {
            assert!(page.contains(want), "{want}\n{page}");
        }
        // Antseed's page: the gateway the key is for; an address typed shows as typed (a key stays masked), whole at 80x24
        let ant = crate::models::LOGINS.iter().find(|l| l.name == "Antseed").unwrap();
        let shown = |typed: usize, address: Option<&str>| {
            let form = LoginForm { name: ant.name.into(), page: "http://localhost:8379/console".into(), opened: true, place: ant.place.into(),
                example: ant.example.into(), typed, host: ant.host().into(), var: ant.vars.join(" / "), has: String::new(), note: ant.note.into(),
                sign_in: String::new(), confirm: false, other: false, gateway: Some("http://localhost:8379/v1".into()), address: address.map(String::from), ..Default::default() };
            let p = LoginPanel { filter: String::new(), rows: vec![], selected: 1, form: Some(form), ..Default::default() };
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
            term.draw(|f| { draw_login(f, &p, Design::Cockpit.theme(), f.area()); }).unwrap();
            let b = term.backend().buffer().clone();
            (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>().join("\n")
                .replace('│', " ").split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let page = shown(26, Some("https://gw.example.com"));
        for want in ["Gateway: http://localhost:8379/v1", "type its address (https://…)", "› https://gw.example.com▍", "esc cancels"] {
            assert!(page.contains(want), "{want}\n{page}");
        }
        assert!(shown(5, None).contains("› •••••▍"));
    }

    #[test]
    fn a_sign_in_page_says_its_warning_how_it_goes_and_where_the_tokens_stay() {
        let mut p = LoginPanel { filter: String::new(), rows: vec![], selected: 1, form: Some(LoginForm { name: "SuperGrok".into(), page: "https://grok.com".into(), opened: false,
            place: String::new(), example: String::new(), typed: 0, host: "api.x.ai".into(), var: String::new(), has: String::new(),
            note: "tazuna signs in as xAI's Grok CLI. Use at your own risk.".into(), sign_in: "Enter shows a code to type on SuperGrok's page.".into(), confirm: true, other: false, gateway: None, address: None, ..Default::default() }), ..Default::default() };
        let draw = |p: &LoginPanel| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
            term.draw(|f| { draw_login(f, p, Design::Cockpit.theme(), f.area()); }).unwrap();
            let b = term.backend().buffer().clone();
            (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>().join("\n")
                .replace('│', " ").split_whitespace().collect::<Vec<_>>().join(" ")
        };
        let page = draw(&p);
        for want in ["sign in to SuperGrok", "Use at your own risk.", "Enter shows a code", "~/.config/tazuna/logins/", "enter: I understand, sign in"] {
            assert!(page.contains(want), "{want}\n{page}");
        }
        let f = p.form.as_mut().unwrap();
        (f.confirm, f.has) = (false, "signed in".into());
        let page = draw(&p);
        assert!(page.contains("s signs out") && page.contains("Signed in now"), "{page}");
    }

    #[test]
    fn plan_and_balance_show_whole_in_every_design() {
        let mut s = Session::new("", "medium");
        s.limits = Some((12.0, 14.0));
        s.balance = Some(8.816);
        for d in [Design::Cockpit, Design::Zen] {
            let v = View { design: d, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(160, 40)).unwrap();
            term.draw(|f| { draw(f, &s, &v); }).unwrap();
            let text: String = term.backend().buffer().content().iter().map(|c| c.symbol()).collect();
            // both designs show the account in use (Claude here), never unrelated provider balances on Claude
            let want = text.contains("5h 12%");
            assert!(want, "design {}", d as u8);
        }
        // on SubRouter, both Cockpit and Zen show SubRouter's balance whole
        (s.provider, s.price_m, s.credits) = (Some("SubRouter".into()), Some((0.1, 0.01, 0.4)), vec![("SubRouter".into(), Some("$8.82 left".into()), false)]);
        for d in [Design::Cockpit, Design::Zen] {
            let v = View { design: d, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(160, 40)).unwrap();
            term.draw(|f| { draw(f, &s, &v); }).unwrap();
            let text: String = term.backend().buffer().content().iter().map(|c| c.symbol()).collect();
            assert!(text.contains("SubRouter $8.82 left"), "design {}: {text}", d as u8);
        }
    }

    #[test]
    fn long_calls_close_to_a_line_and_open_on_a_click() {
        let mut s = Session::new("", "medium");
        let prompt = "Repo: /x. Read scripts/load-secrets.sh from the PR branch.\n\nAnswer with line numbers:\n".to_string() + &"1. How is fetch_secret invoked? ".repeat(40);
        s.blocks.push(Block::Tool(Tool { id: "a".into(), name: "Agent".into(),
            input: serde_json::json!({"subagent_type": "explorer", "description": "Inspect load-secrets.sh retry impact", "prompt": prompt}),
            result: Some("It runs sequentially.".into()), error: false, started_ms: 0.0, done_ms: Some(6700.0), sub: None, at: None, tests: None, word: None, lines: None }));
        s.blocks.push(Block::Tool(Tool { id: "b".into(), name: "Bash".into(), input: serde_json::json!({"command": format!("gh run view 1 --jq '{}'", "x".repeat(400))}),
            result: Some("ok".into()), error: false, started_ms: 0.0, done_ms: Some(4300.0), sub: None, at: None, tests: None, word: None, lines: None }));
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let text = |v: &View| { let (l, _, owners) = transcript(&s, v, Design::Cockpit.theme(), &cockpit::OPTS, 100); (l.iter().map(|l| l.spans.iter().map(|x| x.content.to_string()).collect::<String>()).collect::<Vec<_>>(), owners) };
        let (closed, owners) = text(&v);
        // closed: the subagent as who and what for (its 25-row prompt hidden), the long command cut, both marked ▸
        assert!(closed[0].contains("explorer: Inspect load-secrets.sh retry impact") && closed[0].contains("▸") && !closed.concat().contains("fetch_secret"), "{closed:#?}");
        assert!(closed.len() <= 6, "{} rows: {closed:#?}", closed.len());
        assert_eq!((owners[0], owners.last().copied().flatten()), (Some(0), Some(1)));
        assert!(closed.last().unwrap().starts_with("         1 line   4.3 s"), "a long call's counts on a row of their own: {closed:#?}");
        v.open.insert(0);
        let (opened, _) = text(&v);
        assert!(opened.concat().contains("How is fetch_secret invoked") && opened.concat().contains("It runs sequentially") && opened[0].contains("▾"), "{opened:#?}");
        v.hover = Some(1);
        let (l, _, _) = transcript(&s, &v, Design::Cockpit.theme(), &cockpit::OPTS, 100);
        assert_eq!(l.last().unwrap().style.bg, Some(Design::Cockpit.theme().surface), "the block under the mouse is shaded");
    }

    /// Design review 39: what a reply is written in, at the widths a terminal has. Text of rows without their colours.
    fn said(md: &str, w: usize) -> Vec<String> {
        markdown(md, Design::Zen.theme(), w).into_iter().flat_map(|(l, cont)| wrap(l, w, &cont)).map(|l| l.to_string().trim_end().to_string()).collect()
    }

    #[test]
    fn a_table_too_wide_for_its_place_is_a_block_a_row() {
        let md = "| Service | Owner | Language | Deploys per week | Error budget left | Last incident | Notes |\n|---|---|---|---:|---:|---|---|\n| api-gateway | Platform | Rust | 14 | 62.5% | 2026-11-02 | Rate limits moved to the edge |\n| billing-worker | Payments | Go | 3 | 97.1% | none | Retries are idempotent |";
        let wide = said(md, 120);
        assert!(wide[0].starts_with("Service") && wide.iter().any(|l| l.starts_with("api-gateway     Platform")), "{wide:#?}");
        // seven columns in 60 were six letters each ("Servic", "e")
        let narrow = said(md, 60);
        assert_eq!(narrow[..4], ["Service            api-gateway", "Owner              Platform", "Language           Rust", "Deploys per week   14"], "{narrow:#?}");
        assert!(narrow.contains(&String::new()) && narrow.contains(&"Service            billing-worker".to_string()), "{narrow:#?}");
        for w in [20, 30, 60, 90] {
            assert!(said(md, w).iter().all(|l| l.width() <= w), "{w}");
        }
        // aligned as its rule says, a pipe in code its own, `<br>` a row, and the outer pipes may be missing
        assert_eq!(said("| a | b | c |\n|:--|:-:|--:|\n| one | x | 1 |\n| two | long one | 22 |", 40)[2..], ["one     x       1", "two  long one  22"]);
        assert_eq!(said("| a | b |\n|---|---|\n| `x \\| y` | one<br>two |", 40)[2..], ["x | y  one", "       two"]);
        assert_eq!(said("Name | Size\n--- | ---\nleft | 10 KB", 40), ["Name  Size", "───────────", "left  10 KB"]);
        assert_eq!(said("either a | b\n---\nmore", 12), ["either a | b", "────────────", "more"], "a line with a pipe over a rule is no table");
    }

    #[test]
    fn lists_quotes_and_fences_keep_their_shape() {
        assert_eq!(said("1. Start the server\n\n   It binds first, then drops its rights.\n\n   ```sh\n   app serve\n   ```\n2) next", 30),
            ["1. Start the server", "", "   It binds first, then drops", "   its rights.", "", "   ── sh ─────────────────────", "    app serve", "2) next"]);
        assert_eq!(said("+ plus\n\t- under it, and long enough to wrap", 24), ["• plus", "    • under it, and long", "      enough to wrap"]);
        assert_eq!(said("- [x] done\n  - [ ] open", 24), ["☑ done", "  ☐ open"]);
        // a fence of four holds one of three, and tildes are a fence too
        assert_eq!(said("````md\n```js\nlet a;\n```\n````\nafter", 20), ["── md ──────────────", " ```js", " let a;", " ```", "after"]);
        assert_eq!(said("~~~py\nx = 1\n~~~\nafter", 20), ["── py ──────────────", " x = 1", "after"]);
        assert_eq!(said("```let x = 1;``` in a line", 40), ["let x = 1; in a line"]);
        assert_eq!(last_code("a\n````md\n```js\nlet a;\n```\n````\nb").as_deref(), Some("```js\nlet a;\n```"));
        assert_eq!(said("> - one\n> - two\n>\n> > deep\n> > er", 20), ["▎ • one", "▎ • two", "▎", "▎ ▎ deep", "▎ ▎ er"]);
        assert_eq!(said("> [!WARNING]\n> hot", 20), ["▎ Warning", "▎ hot"]);
        assert_eq!(said("one\\\ntwo", 20), ["one", "two"]);
    }

    #[test]
    fn marks_and_addresses_read_as_meant() {
        let one = |md: &str| said(md, 100).join("|");
        assert_eq!(one("***both*** and _it_ and **b *i***"), "both and it and b i");
        assert_eq!(one("snake_case_name, 2 * 3 * 4, __init__.py, a_b_"), "snake_case_name, 2 * 3 * 4, __init__.py, a_b_");
        assert_eq!(one(r"\*not\* and \_not\_ and C:\new\table"), r"*not* and _not_ and C:\new\table");
        assert_eq!(one("see <https://x.dev/a> and https://x.dev/a_(b)."), "see https://x.dev/a and https://x.dev/a_(b).");
        assert_eq!(one("![a chart](https://x.dev/c.png) ``a ` b``"), "a chart a ` b");
        assert_eq!(one("[`main.rs`](src/main.rs:12)"), "main.rs (src/main.rs:12)");
        assert_eq!(one("[`src/main.rs:12`](./src/main.rs)"), "src/main.rs:12");
        let both = &markdown("***both***", Design::Zen.theme(), 40)[0].0.spans[0];
        assert!(both.style.add_modifier.contains(Modifier::BOLD | Modifier::ITALIC), "{both:?}");
    }

    /// Text that opens marks and never closes them is read once, not once for each.
    #[test]
    fn marks_without_an_end_cost_no_more() {
        let t = std::time::Instant::now();
        for bit in ["[", "[a](", "*a ", "**a ", "_a ", "`a ``", "\\", "<", "<sub>", "&", "$", "~~", "***a ", "![", "https://x.dev/((", "<br", "|"] {
            assert!(!markdown(&bit.repeat(20_000 / bit.len()), Design::Zen.theme(), 100).is_empty(), "{bit}");
        }
        assert!(t.elapsed().as_secs_f64() < 20.0, "{:?}", t.elapsed());
    }

    /// Any text at any width: no panic, no row wider than its place (what a model sends is not chosen).
    #[test]
    fn any_markdown_fits_its_width() {
        let bits = ["|", "---|", "|---|", "\n", "\n\n", "- ", "  ", "\t", "1. ", "10) ", "> ", ">", "```", "````", "~~~", "`", "``", "**", "***", "*", "_", "~~", "[", "](", ")", "<", "<br>", "https://x.dev/", "\\", "$", "$$", "# ", "日本語", "👩🏽‍💻", "e\u{301}", "word", "a longer word", "supercalifragilistic", "!", "[!NOTE]", "[x] ", "\u{fdd0}"];
        let mut seed = 39u64;
        let mut next = |n: usize| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize % n };
        for _ in 0..4000 {
            let md: String = (0..2 + next(28)).map(|_| bits[next(bits.len())]).collect();
            let w = 12 + next(78);
            for l in said(&md, w) {
                assert!(l.width() <= w, "{w}: {l:?} of {md:?}");
            }
        }
    }

    /// Design review 39: a script's last line was allowed unseen. The step the question is about is open whole, the box says
    /// that the call goes on, and an agent's call, which has no step here, gets one for as long as it is asked about.
    #[test]
    fn a_question_can_be_read_to_its_last_line() {
        let script: String = std::iter::once("python3 - <<'PY'".to_string()).chain((1..60).map(|i| format!("  step({i})"))).chain(["shutil.rmtree('/x')".into(), "PY".into()]).collect::<Vec<_>>().join("\n");
        let call = serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "a", "name": "Bash", "input": {"command": script}}]}});
        let ask = serde_json::json!({"type": "harness_permission", "tool": "Bash", "input": {"command": script}});
        let rows = |s: &Session, v: &View| transcript(s, v, Design::Zen.theme(), &zen::OPTS, 80).0.iter().map(|l| l.to_string().trim_end().to_string()).collect::<Vec<_>>();
        let mut s = Session::new("", "medium");
        s.apply(&serde_json::json!({"type": "harness_user", "text": "go"}), 0.0);
        let mut v = View { design: Design::Zen, asking: Some(format!("Bash: {}  (always = this command)", crate::session::shown(&script, 20_000))), ..live_view() };
        // an agent's: no step of this conversation is that call
        s.apply(&ask, 1.0);
        let theirs = rows(&s, &v);
        assert!(theirs.iter().any(|l| l.contains("waits for your answer")) && theirs.iter().any(|l| l.ends_with("shutil.rmtree('/x')")) && theirs.iter().any(|l| l.ends_with("  step(59)")), "{theirs:#?}");
        // its own: once, in its step
        let mut s = Session::new("", "medium");
        s.apply(&serde_json::json!({"type": "harness_user", "text": "go"}), 0.0);
        s.apply(&call, 1.0);
        s.apply(&ask, 1.0);
        let own = rows(&s, &v);
        assert_eq!(own.iter().filter(|l| l.ends_with("shutil.rmtree('/x')")).count(), 1, "{own:#?}");
        let boxed: Vec<String> = asking_rows(v.asking.as_ref().unwrap(), Design::Zen.theme(), 80, false, false, (0, "")).iter().map(|l| l.to_string()).collect();
        assert!(boxed[1].ends_with("<<'PY'⏎") && boxed[2] == "     step(1)⏎" && boxed[7].contains("all of it is above"), "{boxed:#?}");
        // answered: the step folds to its first line again, and says how many more there are
        s.asked.clear();
        v.asking = None;
        let after = rows(&s, &v);
        assert!(after.iter().any(|l| l.contains("python3 - <<'PY' … +61 lines")) && !after.iter().any(|l| l.contains("rmtree")), "{after:#?}");
        // the same for every tool: what the question has no room for is in the step, and what hides in it is seen there
        let long = "word ".repeat(120);
        for (tool, input, last) in [
            ("Bash", serde_json::json!({"command": format!("echo a\n{}\necho \u{202e}safe", "true\n".repeat(9))}), "echo �safe"),
            ("mcp__notes__save", serde_json::json!({"title": "t", "zbody": format!("{long}the end")}), "the end"),
            ("WebFetch", serde_json::json!({"url": format!("https://x.dev/?q={}the-end", "abcdefghij".repeat(60)), "prompt": "p"}), "the-end"),
            ("Skill", serde_json::json!({"skill": "s", "args": format!("{long}the end")}), "the end"),
            ("Task", serde_json::json!({"description": "d", "prompt": format!("{long}the end")}), "the end"),
        ] {
            for step in [true, false] {
                let mut s = Session::new("", "medium");
                s.apply(&serde_json::json!({"type": "harness_user", "text": "go"}), 0.0);
                if step {
                    s.apply(&serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "a", "name": tool, "input": input}]}}), 1.0);
                }
                s.apply(&serde_json::json!({"type": "harness_permission", "tool": tool, "input": input}), 1.0);
                let v = View { design: Design::Zen, asking: Some(format!("{tool}: x  (always = this tool)")), ..live_view() };
                let all = rows(&s, &v).iter().map(|l| l.trim()).collect::<String>();
                assert!(all.replace(' ', "").contains(&last.replace(' ', "")), "{tool}, step {step}: {all}");
            }
        }
        // wide characters count as the columns they take
        assert_eq!(wrap_words("日本語日本語 ab", 6), ["日本語", "日本語", "ab"]);
    }

    /// A folded run's rows: each opens what it stands for where it stands, one call at once, several as their own rows.
    #[test]
    fn a_folded_step_opens_where_it_stands() {
        let mut s = Session::new("", "medium");
        s.apply(&serde_json::json!({"type": "harness_user", "text": "go"}), 0.0);
        let mut ran = |id: &str, cmd: &str, out: &str| {
            s.apply(&serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": cmd}}]}}), 1.0);
            s.apply(&serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": out}]}}), 2.0);
        };
        ran("a", "echo a", "out of a");
        ran("b", "one\ntwo", "out of b");
        ran("c", "echo c", &(0..500).map(|i| format!("row {i}")).collect::<Vec<_>>().join("\n"));
        ran("d", "echo a", "again a");
        let mut v = View { design: Design::Zen, ..live_view() };
        let rows = |s: &Session, v: &View| { let t = transcript(s, v, Design::Zen.theme(), &zen::OPTS, 90); t.0.iter().map(|l| l.to_string().trim_end().to_string()).zip(t.2).collect::<Vec<_>>() };
        let at = |r: &[(String, Option<usize>)], w: &str| r.iter().find(|(l, _)| l.contains(w)).unwrap_or_else(|| panic!("{w}: {r:#?}")).1.unwrap();
        let shut = rows(&s, &v);
        assert_eq!(shut.iter().map(|r| r.0.as_str()).filter(|l| l.contains("ran ")).collect::<Vec<_>>(), ["✓ ran      one … +1 line", "✓ ran      echo c", "✓ ran      echo a  ×2"], "{shut:#?}");
        // one that stands for one call: its further lines and what it said, up to 400 rows of it
        toggle(&s, &mut v, at(&shut, "one … +1 line"));
        toggle(&s, &mut v, at(&shut, "echo c"));
        let open = rows(&s, &v);
        assert!(["two", "▎ out of b", "▎ row 399", "+100 lines"].iter().all(|w| open.iter().any(|(l, _)| l.contains(w))) && !open.iter().any(|(l, _)| l.contains("out of a")), "{open:#?}");
        assert!(open.iter().any(|(l, _)| l.contains("echo c") && l.ends_with('▾')) && open.iter().filter(|(l, _)| l.contains("ran ")).count() == 3, "the rows stay as they were");
        toggle(&s, &mut v, at(&open, "one … +1 line"));
        toggle(&s, &mut v, at(&open, "echo c"));
        assert_eq!(rows(&s, &v), shut, "and shut again");
        // one that stands for two: a row for each, which open one by one; shut with all of them
        let both = at(&shut, "echo a  ×2");
        toggle(&s, &mut v, both);
        let open = rows(&s, &v);
        assert_eq!(open.iter().filter(|(l, _)| l.contains("✓ bash")).count(), 2, "{open:#?}");
        toggle(&s, &mut v, open.iter().rfind(|(l, _)| l.contains("✓ bash")).unwrap().1.unwrap());
        assert!(rows(&s, &v).iter().any(|(l, _)| l.contains("again a")) && !rows(&s, &v).iter().any(|(l, _)| l.contains("out of a")));
        toggle(&s, &mut v, both);
        assert_eq!((rows(&s, &v), v.open.len()), (shut, 0));
        // everything open shows 20 rows of a step, and that a click shows the rest
        let all = View { expand_all: true, design: Design::Zen, ..live_view() };
        assert!(rows(&s, &all).iter().any(|(l, _)| l.contains("+480 lines, click to show")));
    }

    /// Design review 39: scrolled up, what is read stays where it is while the reply goes on, steps come and fold, and one is
    /// opened; at the end the view follows. The caller keeps `View::scroll` to what the frame says.
    #[test]
    fn what_is_being_read_stays_in_place() {
        let text = |a: usize, b: usize| (a..b).map(|i| format!("Paragraph {i}.")).collect::<Vec<_>>().join("\n\n");
        let begun = || {
            let mut s = Session::new("", "medium");
            s.blocks.push(Block::Prompt("go".into()));
            s.blocks.push(Block::Text { text: text(0, 30), live: false });
            s
        };
        let ran = |s: &mut Session, id: &str, rows: usize| {
            s.apply(&serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": format!("echo {id}")}}]}}), 1.0);
            s.apply(&serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": vec!["out"; rows].join("\n")}]}}), 2.0);
        };
        let draw_one = |s: &Session, v: &mut View, h: u16| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, h)).unwrap();
            let mut areas = Areas::default();
            term.draw(|f| areas = draw(f, s, v)).unwrap();
            v.scroll = areas.scroll;
            let b = term.backend().buffer();
            (areas.transcript.y..areas.transcript.bottom()).map(|y| (0..80).map(|x| b[(x, y)].symbol()).collect::<String>().trim_matches([' ', '│']).to_string()).collect::<Vec<_>>()
        };
        for design in [Design::Zen, Design::Cockpit] {
            let mut s = begun();
            let mut v = View { design, ..live_view() };
            s.blocks.push(Block::Text { text: text(30, 40), live: true });
            let end = draw_one(&s, &mut v, 30);
            assert!(end.iter().any(|l| l.starts_with("Paragraph 39.")) && v.scroll == 0, "{end:#?}");
            v.scroll += 12;
            let read = draw_one(&s, &mut v, 30);
            let first = read.iter().find(|l| l.starts_with("Paragraph")).unwrap().clone();
            let top = |r: &[String]| r.iter().find(|l| l.starts_with("Paragraph")).unwrap().clone();
            // the reply goes on, then steps come under it, then they fold as the next words come
            for upto in [45, 60, 90] {
                *s.blocks.last_mut().unwrap() = Block::Text { text: text(30, upto), live: true };
                assert_eq!(top(&draw_one(&s, &mut v, 30)), first, "{design:?} {upto}");
            }
            ran(&mut s, "a", 3);
            ran(&mut s, "b", 3);
            assert_eq!(top(&draw_one(&s, &mut v, 30)), first);
            s.blocks.push(Block::Text { text: "after".into(), live: true });
            assert_eq!(top(&draw_one(&s, &mut v, 30)), first);
            // a page up and down again from there, and past the start and back: no dead way
            v.scroll += 4;
            assert_ne!(top(&draw_one(&s, &mut v, 30)), first);
            v.scroll -= 4;
            assert_eq!(top(&draw_one(&s, &mut v, 30)), first);
            v.scroll += 100_000;
            let start = draw_one(&s, &mut v, 30);
            v.scroll -= 2;
            assert_ne!(draw_one(&s, &mut v, 30), start, "down answers at once");
            // the other design, the same words; everything open, the same words
            v.scroll = 0;
            draw_one(&s, &mut v, 30);
            v.scroll = 60;
            let here = top(&draw_one(&s, &mut v, 30));
            v.design = if design == Design::Zen { Design::Cockpit } else { Design::Zen };
            assert_eq!(top(&draw_one(&s, &mut v, 30)), here, "the other design");
            v.expand_all = true;
            assert_eq!(top(&draw_one(&s, &mut v, 30)), here, "ctrl-o");
            // one row up from the end is one row up, and stays so
            v.scroll = 0;
            draw_one(&s, &mut v, 30);
            v.scroll = 1;
            draw_one(&s, &mut v, 30);
            assert_eq!(v.scroll, 1);
            draw_one(&s, &mut v, 30);
            assert_eq!(v.scroll, 1);
        }
        // at the end, a step is opened: its line stays where it was clicked, and the end is a scroll away
        let (mut s, mut v) = (begun(), View { design: Design::Zen, ..live_view() });
        ran(&mut s, "c", 60);
        s.blocks.push(Block::Text { text: "after".into(), live: false });
        let shut = draw_one(&s, &mut v, 30);
        let at = shut.iter().position(|l| l.contains("ran      echo c")).unwrap();
        let rows = transcript(&s, &v, Design::Zen.theme(), &zen::OPTS, 76);
        let run = rows.0.iter().zip(&rows.2).find(|(l, _)| l.to_string().contains("ran      echo c")).and_then(|(_, o)| *o).unwrap();
        toggle(&s, &mut v, run);
        let open = draw_one(&s, &mut v, 30);
        assert!(open[at].contains("echo c") && open[at + 1].contains("out") && v.scroll > 0, "{open:#?}");
        toggle(&s, &mut v, run);
        assert_eq!((draw_one(&s, &mut v, 30), v.scroll), (shut, 0), "shut again: at the end, and following");
        // another conversation in between: this one's place is its own
        v.scroll = 10;
        let mine = draw_one(&s, &mut v, 30);
        let other = begun();
        let mut theirs = View { design: Design::Zen, ..live_view() };
        draw_one(&other, &mut theirs, 30);
        assert_eq!(draw_one(&s, &mut v, 30), mine);
    }

    /// Design review 39: the terminal's own cursor rests where the typing goes, and a frame that draws nothing sends nothing.
    #[test]
    fn the_cursor_rests_where_the_typing_goes() {
        let s = Session::new("", "medium");
        let at = |v: &View, w: u16| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, 24)).unwrap();
            term.draw(|f| { draw(f, &s, v); }).unwrap();
            let (x, y) = CARET.get().unwrap_or_else(|| panic!("no caret"));
            let b = term.backend().buffer();
            let from = |x: u16| (x..w).map(|x| b[(x, y)].symbol()).collect::<String>();
            (b[(x, y)].symbol().to_string(), from(x))
        };
        for design in [Design::Zen, Design::Cockpit] {
            for w in [50u16, 100] {
                let v = View { design, ..live_view() };
                assert_eq!(at(&v, w).0, "▍", "the empty box");
                let typed = at(&View { design, input: "hello".into(), cursor: 3, ..live_view() }, w);
                assert!(typed.1.starts_with("▍lo"), "{typed:?}");
                let asked = at(&View { design, asking: Some("Bash: ls  (always = this command)".into()), ..live_view() }, w);
                assert!(asked.1.starts_with("? Allow this command?"), "{asked:?}");
                let list = at(&View { design, changed: vec![Changed { path: "a.rs".into(), from: None, added: 1, removed: 0, diff: Some(vec![]) }], diff: Some(DiffPanel { selected: 0, diff: vec![], scroll: 0, show_gen: false, wrap: false }), ..live_view() }, w);
                assert!(list.1.starts_with("› a.rs"), "{list:?}");
            }
        }
        use ratatui::backend::Backend;
        let mut t = Tty::new(Vec::new());
        CARET.set(Some((4, 2)));
        t.hide_cursor().unwrap();
        assert_eq!(String::from_utf8_lossy(t.inner.writer_mut()), "\x1b[?25l\x1b[3;5H");
        t.inner.writer_mut().clear();
        t.hide_cursor().unwrap();
        t.draw(std::iter::empty()).unwrap();
        t.hide_cursor().unwrap();
        assert!(t.inner.writer_mut().is_empty(), "nothing drawn, nothing sent");
        let c = ratatui::buffer::Cell::new("x");
        t.draw([(0, 0, &c)].into_iter()).unwrap();
        t.inner.writer_mut().clear();
        t.hide_cursor().unwrap();
        assert_eq!(String::from_utf8_lossy(t.inner.writer_mut()), "\x1b[?25l\x1b[3;5H", "back after a frame that drew");
    }

    #[test]
    fn a_split_terminal_preserves_cells_and_composed_characters() {
        assert_eq!(cells(r"| `git status | head` | a\|b |"), ["`git status | head`", "a|b"]);
        let th = Design::Zen.theme();
        let md = "| Condition | Actual | Expected | Result |\n|---|---|---|---|\n| 日本語 | 11223344 | 11223344 | success |";
        for w in 20..48 {
            assert!(markdown(md, th, w).iter().all(|(l, _)| l.width() <= w), "width {w}");
        }
        assert_eq!(markdown("#123", th, 20)[0].0.to_string(), "#123");
        assert_eq!(markdown("## **Read** `it`", th, 20)[0].0.to_string(), "▎ Read it");
        assert_eq!(ellipsis("e\u{301}abc", 2), "e\u{301}…");
        assert_eq!(cockpit::fit_path("src/例/手綱", 5), "…手綱");
        let mut v = live_view();
        v.input = "ab👩🏽‍💻z".into(); v.cursor = v.input.len();
        assert_eq!(composer_index(&v, 40, 6, 0), Some(2));
        assert_eq!(composer_index(&v, 40, 7, 0), Some(v.input.len() - 1));
        let rows = composer_layout(&v, 3);
        assert!(rows.iter().any(|r| v.input[r.from..r.to].starts_with("👩🏽‍💻")));
    }

    #[test]
    fn tables_are_rules_and_fit_the_width() {
        let th = Design::Cockpit.theme();
        let md = "Free space:\n\n| Path | Size | What |\n|---|---:|---|\n| `~/bench-gocache` | 243 GB | Go build cache for the benchmark; safe to delete after runs |\n| ~/.omlx/models | 61 GB | Local MLX models |\n| 日本語のパス | 5 GB | wide characters |\n\nDone.";
        let text = |w: usize| markdown(md, th, w).iter().map(|(l, _)| l.spans.iter().map(|s| s.content.to_string()).collect::<String>()).collect::<Vec<_>>();
        let wide = text(100);
        // a quiet header, one rule under it, no grid, no blank row between rows; the `---:` column to the right
        let at = wide.iter().position(|l| l.starts_with("Path")).unwrap();
        assert!(wide[at + 1].chars().all(|c| c == '─') && wide[at + 2].starts_with("~/bench-gocache  243 GB  Go build") && wide[at + 3].starts_with("~/.omlx/models    61 GB  Local"), "{wide:#?}");
        assert!(wide[at + 4].starts_with("日本語のパス       5 GB  wide"), "a wide character takes two columns: {wide:#?}");
        assert!(!wide.concat().contains("|---") && !wide.concat().contains('│') && !wide.concat().contains('┌'), "{wide:#?}");
        // narrow: cells wrap inside their columns, no row past the width, the columns still in line
        let narrow = text(44);
        let from = narrow.iter().position(|l| l.starts_with("Path")).unwrap();
        let rows = &narrow[from..narrow.len() - 2];
        assert!(rows.len() > 6 && rows.iter().all(|l| l.width() <= 44), "{narrow:#?}");
        let col = |l: &String, what: &str| l.find(what).map(|b| l[..b].width());
        assert_eq!(col(&rows[0], "What"), col(rows.iter().find(|l| l.contains("Local")).unwrap(), "Local"), "{narrow:#?}");
        assert!(text(10).iter().all(|l| !l.contains('─')), "too narrow: rows as plain lines");
    }

    #[test]
    fn a_code_block_is_one_even_shape_with_its_language() {
        let th = Design::Cockpit.theme();
        let md = "```rust\nfn main() {\n    println!(\"a long line that has to wrap because the column is narrow\");\n}\n```\n\n---\n\n> quoted";
        let rows = markdown(md, th, 40);
        let code: Vec<&Line> = rows.iter().map(|(l, _)| l).filter(|l| !l.spans.is_empty() && l.spans.iter().all(|s| s.style.bg == Some(th.field))).collect();
        assert!(code.len() >= 4 && code.iter().all(|l| l.width() == 40), "every row of the block is the column's width: {:?}", code.iter().map(|l| l.width()).collect::<Vec<_>>());
        let text: Vec<String> = rows.iter().map(|(l, _)| l.spans.iter().map(|s| s.content.to_string()).collect()).collect();
        assert!(text.iter().any(|l| l.starts_with("── rust ──")), "framed language header over the code block: {text:#?}");
        assert!(text.contains(&"─".repeat(40)) && text.iter().any(|l| l == "▎ quoted"), "a rule across the column, a quote behind the bar: {text:#?}");
    }

    #[test]
    fn two_designs_and_the_numbers_scripts_know() {
        assert_eq!([1, 2, 3, 4, 5].map(Design::from_number), [Some(Design::Zen), Some(Design::Cockpit), Some(Design::Zen), Some(Design::Zen), None]);
        assert_eq!([1, 2, 3, 4].map(Design::gone), [Some("aurora"), None, None, Some("timeline")]);
        assert_eq!((Design::Zen.number(), Design::Cockpit.number(), Design::Zen.next(), Design::Cockpit.next()), (3, 2, Design::Cockpit, Design::Zen));
        assert_eq!(Design::gone_note("timeline", "tab"), "timeline is gone: this is zen, tab for cockpit");
        // a saved 1 or 4: reading it (every start: --run, --help, the app-server) leaves the file, so the note waits for
        // a screen; a session or replay opening settles it to zen's 3, once
        let dir = std::env::temp_dir().join(format!("tazuna-design-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("design"), "1\n").unwrap();
        assert_eq!((Design::saved_in(&dir), Design::saved_in(&dir)), ((Design::Zen, Some("aurora")), (Design::Zen, Some("aurora"))));
        Design::settle_in(&dir);
        assert_eq!((Design::saved_in(&dir), std::fs::read_to_string(dir.join("design")).unwrap()), ((Design::Zen, None), "3\n".to_string()));
        Design::Cockpit.save_in(&dir);
        Design::settle_in(&dir);
        assert_eq!(Design::saved_in(&dir), (Design::Cockpit, None), "a design that is not gone stays");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_welcome_names_a_branch_only_where_head_names_one() {
        let root = std::env::temp_dir().join(format!("tazuna-branch-{}", std::process::id()));
        let (repo, wt) = (root.join("repo"), root.join("wt"));
        std::fs::create_dir_all(repo.join(".git/worktrees/wt")).unwrap();
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::create_dir_all(&wt).unwrap();
        let head = |h: &str| std::fs::write(repo.join(".git/HEAD"), h).unwrap();
        head("ref: refs/heads/main\n");
        assert_eq!(read_branch(&repo.join("src")).as_deref(), Some("main"), "from a folder inside");
        head("4b825dc642cb6eb9a060e54bf8d69288fbee4904\n");
        assert_eq!(read_branch(&repo), None, "a detached HEAD");
        head("ref: refs/heads/.invalid\n");
        assert_eq!(read_branch(&repo), None, "a reftable repo's stub HEAD");
        // a worktree: its .git is a file naming its directory in the main repo
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", repo.join(".git/worktrees/wt").display())).unwrap();
        std::fs::write(repo.join(".git/worktrees/wt/HEAD"), "ref: refs/heads/fix/x\n").unwrap();
        assert_eq!(read_branch(&wt).as_deref(), Some("fix/x"));
        std::fs::remove_dir_all(&root).unwrap();
        // `~` at a path boundary only
        let p = std::path::Path::new;
        assert_eq!([tilde(p("/Users/al/x"), Some(p("/Users/al"))), tilde(p("/Users/alice/x"), Some(p("/Users/al"))), tilde(p("/Users/al"), Some(p("/Users/al/"))), tilde(p("/x"), None)],
            ["~/x", "/Users/alice/x", "~", "/x"]);
        // its own line: what the router's start found (design review 14; it was Claude Code's "Try \"…\"")
        let facts = |profile: &str, reason: &str| {
            let mut s = Session::new("", "medium");
            apply(&mut s, serde_json::json!({"type": "harness_route", "lane": "small", "model": "claude-sonnet-5-5", "effort": "medium", "reason": reason, "profile": profile}), 0.0);
            start_facts(&s, 100)
        };
        assert_eq!(facts("lean", "tiny repo, 3 tracked files"), "lean profile   3 tracked files   /keys for every key");
        assert_eq!(facts("repo", "4150 tracked files; repo config: CLAUDE.md"), "repo profile   4150 tracked files   /keys for every key");
        assert_eq!(facts("chat", "not a git repo; no repo config; not in a project: chat (/profile repo for the coding agent)"), "chat   /keys for every key");
        // narrow: whole facts go, the file count first, then the profile; the keys' hint is cut last
        let mut s = Session::new("", "medium");
        apply(&mut s, serde_json::json!({"type": "harness_route", "lane": "small", "model": "claude-sonnet-5-5", "effort": "medium", "reason": "tiny repo, 3 tracked files", "profile": "lean"}), 0.0);
        assert_eq!([start_facts(&s, 52), start_facts(&s, 50), start_facts(&s, 21), start_facts(&s, 10)],
            ["lean profile   3 tracked files   /keys for every key", "lean profile   /keys for every key", "/keys for every key", "/keys for…"]);
        let rows = rows_of(&frame(&s, &View { design: Design::Zen, ..live_view() }, 60, 24).0);
        assert!(rows.iter().any(|r| r.contains("lean profile   /keys for every key")) && rows.iter().any(|r| r.contains("▄▄▄")) && rows.iter().any(|r| r.contains("▀▀▀▀")), "the welcome at 60x24: {rows:#?}");
        // short screen (< 22 rows): drops to compact badge so the 11x5 logo is never decapitated
        let short = rows_of(&frame(&s, &View { design: Design::Zen, ..live_view() }, 60, 20).0);
        assert!(short.iter().any(|r| r.contains("tazuna")) && !short.iter().any(|r| r.contains("▄▄▄")), "compact badge at 60x20: {short:#?}");
    }

    /// The first screen of a machine where nothing can run yet, a provider is ready, or Claude was asked for (review 38).
    #[test]
    fn the_welcome_leads_to_a_first_model() {
        let mut s = Session::new("", "medium");
        apply(&mut s, serde_json::json!({"type": "harness_route", "lane": "small", "model": "claude-sonnet-5-5", "effort": "medium", "reason": "tiny repo, 3 tracked files", "profile": "lean"}), 0.0);
        let at = |design, why: Option<CantRun>, w: u16, h: u16| rows_of(&frame(&s, &View { design, cant_run: why, ..live_view() }, w, h).0);
        let none = |signed_out, keys: &[&str]| Some(CantRun::NoModel { signed_out, keys: keys.iter().map(|k| k.to_string()).collect() });
        let has = |rows: &[String], what: &str| rows.iter().any(|r| r.contains(what));
        let rows = at(Design::Zen, none(false, &[]), 100, 30);
        assert!(rows[0].contains("no model yet") && !rows[0].contains("Sonnet") && !rows[0].contains("medium") && !rows[0].contains('$'), "{}", rows[0]);
        for what in ["One model is all it takes to start.", "/login   /model   /keys", "Claude on your subscription   not installed: https://claude.com/claude-code", "Other models                  /login to sign in or add a key; some are free",
            "On this computer              LM Studio or Ollama, found once it runs", "Write your message any time", "! add a model with /login"] {
            assert!(has(&rows, what), "{what}: {rows:#?}");
        }
        assert!(!has(&rows, "tracked files"), "the start's facts wait for a model");
        assert!(has(&at(Design::Zen, none(true, &[]), 100, 30), "run `claude auth login` in another terminal"));
        assert!(has(&at(Design::Zen, none(false, &["DeepSeek"]), 100, 30), "DeepSeek key found: /login to allow it"));
        assert!(has(&at(Design::Zen, none(false, &["DeepSeek", "OpenAI"]), 100, 30), "2 keys found: /login to allow one"));
        // a provider is ready: its name, no list of ways; Claude asked for: the usual welcome and its name
        let rows = at(Design::Zen, Some(CantRun::Choose(vec!["DeepSeek".into()])), 100, 30);
        assert!(rows[0].contains("no model yet") && has(&rows, "DeepSeek is ready: pick a model with /model.") && has(&rows, "tazuna never picks a paid model on its own.") && !has(&rows, "On this computer"), "{rows:#?}");
        let rows = at(Design::Zen, Some(CantRun::Claude { signed_out: true }), 100, 30);
        assert!(rows[0].contains("Sonnet 5.5") && has(&rows, "3 tracked files") && has(&rows, "! Claude isn't signed in: /model") && !has(&rows, "One model"), "{rows:#?}");
        // every size keeps the prompt, the command and the whole mark; the ways are there whole or not at all
        for design in [Design::Zen, Design::Cockpit] {
            for (w, h) in [(30, 12), (40, 12), (40, 24), (60, 20), (60, 24), (80, 24), (100, 30), (130, 36), (200, 50)] {
                for why in [none(false, &[]), none(true, &["Alibaba Coding Plan China"]), Some(CantRun::Choose(vec!["DeepSeek".into(), "Mistral Vibe".into(), "OpenAI".into()]))] {
                    let rows = at(design, why.clone(), w, h);
                    assert!((rows[0].contains("no model yet") || w < 40) && !rows[0].contains("Sonnet") && has(&rows, "› ") && (has(&rows, "/login") || has(&rows, "/model")), "{design:?} {w}x{h} {why:?}: {rows:#?}");
                    assert!(has(&rows, "▄▄▄") == (w >= 40 && h >= 22), "{design:?} {w}x{h}: {rows:#?}");
                    assert_eq!(has(&rows, "Claude on your subscription"), has(&rows, "Write your message any time"), "{design:?} {w}x{h} {why:?}: {rows:#?}");
                }
            }
        }
        // a held message stays readable under the list that opened for it; without one the box fades as behind any list
        for design in [Design::Zen, Design::Cockpit] {
            let ink = |input: &str, why: Option<CantRun>| {
                let v = View { design, cant_run: why, input: input.into(), cursor: input.len(), login: Some(LoginPanel { filter: String::new(), rows: vec![], selected: 0, form: None, ..Default::default() }), ..live_view() };
                let buf = frame(&s, &v, 100, 30).0;
                let (y, x) = (0..30).flat_map(|y| (0..99).map(move |x| (y, x))).rev().find(|&(y, x)| buf[(x, y)].symbol() == "›").unwrap();
                buf[(x + 2, y)].fg
            };
            let th = design.theme();
            assert_eq!([ink("held", none(false, &[])), ink("draft", None), ink("", none(false, &[]))], [th.dim, th.border, th.border], "{design:?}");
        }
        // the mark stands on the edge the rule and the prompt share
        let ink = hex(0x2a2824);
        let buf = frame(&s, &View { design: Design::Zen, ..live_view() }, 100, 30).0;
        let first = |f: &dyn Fn(u16, u16) -> bool| (0..30).flat_map(|y| (0..100).map(move |x| (x, y))).filter(|&(x, y)| f(x, y)).map(|(x, _)| x).min();
        assert_eq!(first(&|x, y| buf[(x, y)].bg == ink), first(&|x, y| buf[(x, y)].symbol() == "─"));
    }

    #[test]
    fn a_ready_provider_is_named_in_the_room_there_is() {
        let of = |names: &[&str], room| ready_line(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>(), room);
        assert_eq!(of(&["DeepSeek"], 80), "DeepSeek is ready: pick a model with /model.");
        assert_eq!(of(&["DeepSeek", "Mistral"], 80), "DeepSeek and Mistral are ready: pick a model with /model.");
        assert_eq!(of(&["DeepSeek", "Mistral", "OpenAI", "Z.ai"], 80), "DeepSeek, Mistral and 2 more are ready: pick a model with /model.");
        assert_eq!([of(&["DeepSeek"], 30), of(&["DeepSeek", "Mistral", "OpenAI"], 30), of(&["DeepSeek"], 20), of(&["DeepSeek"], 8)],
            ["DeepSeek is ready: /model", "3 providers are ready: /model", "Pick a model: /model", "Pick a…"]);
    }

    #[test]
    fn one_frame_for_every_overlay_at_any_size() {
        let th = Design::Zen.theme();
        let draw = |w: u16, h: u16, title: &str, count: &str, keys: &str| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            let mut inner = Rect::default();
            term.draw(|f| inner = overlay(f, th, f.area(), title, count, keys)).unwrap();
            let b = term.backend().buffer().clone();
            ((0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>(), inner)
        };
        let (rows, inner) = draw(60, 5, "commands", "3/28", "↑↓ move   enter runs   tab fills in   esc closes");
        assert_eq!(rows[0], format!("╭ commands {} 3/28 ─╮", "─".repeat(41)));
        assert_eq!(rows[4], format!("╰ ↑↓ move   enter runs   tab fills in   esc closes {}╯", "─".repeat(8)));
        assert_eq!(inner, Rect::new(1, 1, 58, 3));
        // narrow: the keys that fit whole and always the way out, the count gone before the title is cut
        let (rows, _) = draw(24, 3, "resume a conversation", "12/138", "↑↓ move   enter opens   esc closes");
        assert_eq!(rows[0], "╭ resume a conversati… ╮");
        assert_eq!(rows[2], "╰ ↑↓ move   esc closes ╯");
        assert_eq!(draw(16, 3, "model", "", "↑↓ move   enter chooses   esc closes").0[2], "╰ esc closes ──╯");
        // what follows " · " in a title is said after it, quietly; nothing breaks when there is no room at all
        assert!(draw(60, 3, "usage   your accounts", "", "").0[0].starts_with("╭ usage  your accounts ─"));
        for (w, h) in [(1, 1), (2, 2), (3, 1), (5, 3)] {
            draw(w, h, "model", "824 models", "↑↓ move   esc closes");
        }
        // an overlay's place: from the band's top as many rows as fit; a completion menu at its bottom
        let band = Rect::new(9, 2, 92, 20);
        assert_eq!((overlay_area(band, 4, false), overlay_area(band, 4, true), overlay_area(band, 400, false)), (Rect::new(9, 2, 92, 6), Rect::new(9, 16, 92, 6), band));
    }

    #[test]
    fn task_boxes_and_struck_text_are_drawn() {
        let th = Design::Zen.theme();
        let text = |md: &str| markdown(md, th, 80).iter().map(|(l, _)| l.spans.iter().map(|s| s.content.as_ref()).collect::<String>()).collect::<Vec<_>>();
        assert_eq!(text("- [x] done item\n- [ ] open item\n- plain"), ["☑ done item", "☐ open item", "• plain"]);
        let line = &markdown("and ~~struck~~ text", th, 80)[0].0;
        assert!(line.spans.iter().any(|s| s.content == "struck" && s.style.add_modifier.contains(Modifier::CROSSED_OUT)));
        // marks that do not pair up are left as written
        assert_eq!(text("a ~~ b ~~ c ~~ d"), ["a ~~ b ~~ c ~~ d"]);
    }

    #[test]
    fn emphasis_is_italic_and_lone_asterisks_stay() {
        assert_eq!(super::emphasis("which is *expected*."), [("which is ".to_string(), false), ("expected".to_string(), true), (".".to_string(), false)]);
        for plain in ["a * b", "2*3*4", "see *.rs and *.toml", "*"] {
            assert_eq!(super::emphasis(plain), [(plain.to_string(), false)], "{plain}");
        }
        let l = links("nested bullet with a link: [the Rust book](https://doc.rust-lang.org/book/ch01-02-hello-world.html)");
        assert_eq!(l.iter().find(|(_, u)| u.is_some()).map(|(t, _)| t.as_str()), Some("the Rust book"), "{l:?}");
    }

    #[test]
    fn links_show_their_title_and_open_where_they_point() {
        let l = links("Sources: [1 vCPU runner GA](https://github.blog/changelog/2026-01-22-x/), [preview](https://github.blog/p). See https://example.com/a.");
        assert_eq!(l.iter().filter(|(_, u)| u.is_some()).map(|(t, u)| (t.as_str(), u.as_deref().unwrap())).collect::<Vec<_>>(),
                   [("1 vCPU runner GA", "https://github.blog/changelog/2026-01-22-x/"), ("preview", "https://github.blog/p"), ("https://example.com/a", "https://example.com/a")]);
        assert_eq!(l.iter().map(|(t, _)| t.as_str()).collect::<String>(), "Sources: 1 vCPU runner GA, preview. See https://example.com/a.");
        let both: Vec<_> = links("Runs at http://localhost:5173/a. Docs: https://b.dev/c and http://d.dev").into_iter().filter_map(|(_, u)| u).collect();
        assert_eq!(both, ["http://localhost:5173/a", "https://b.dev/c", "http://d.dev"], "in the order they stand, whichever comes first");
        assert!(links("[x](javascript:alert(1)) [y](https://a.b/\u{1b}]8;;)").iter().all(|(_, u)| u.is_none()), "only plain http(s) addresses");
        let mut s = Session::new("", "medium");
        s.blocks.push(Block::Text { text: "Sources: [GitHub changelog](https://github.blog/c)".into(), live: false });
        let v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 20)).unwrap();
        let mut areas = None;
        term.draw(|f| areas = Some(draw(f, &s, &v))).unwrap();
        let areas = areas.unwrap();
        assert_eq!(areas.links.iter().map(|(r, u)| (r.width, u.as_str())).collect::<Vec<_>>(), [(16, "https://github.blog/c")]);
        let text: String = term.backend().buffer().content().iter().map(|c| c.symbol()).collect();
        assert!(text.contains(";https://github.blog/c\x1b\\G\x1b]8;;\x1b\\") && !text.contains("](https"), "a terminal hyperlink, no raw markdown");
        assert_eq!(plain(&text).matches("GitHub changelog").count(), 1, "copied text keeps the title, not the escape");
        // the mouse over the link: its cells reversed, the rest of the row not
        let r = areas.links[0].0;
        let mut v = v;
        v.mouse = Some((r.x + 1, r.y));
        term.draw(|f| { draw(f, &s, &v); }).unwrap();
        let buf = term.backend().buffer();
        assert!(buf[(r.x, r.y)].modifier.contains(Modifier::REVERSED), "the hovered link stands out (its first cell carries the whole hyperlink)");
        assert!(!buf[(r.x + r.width + 1, r.y)].modifier.contains(Modifier::REVERSED), "only the link");
    }

    #[test]
    fn a_picked_conversation_shows_as_one_line_under_its_message() {
        let mut s = Session::new("", "medium");
        s.apply(&serde_json::json!({"type": "harness_user", "text": "what changed since?"}), 0.0);
        s.apply(&serde_json::json!({"type": "harness_earlier", "id": "s-1", "title": "fix the login", "text": "x".repeat(4000)}), 1.0);
        let v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
        term.draw(|f| { draw(f, &s, &v); }).unwrap();
        let b = term.backend().buffer();
        let text: String = (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>() + "\n").collect();
        assert!(text.contains("↳ continues from “fix the login”  about 1.0k tokens sent, click to show"), "{text}");
        assert!(!text.contains("xxxx"), "the summary itself only when opened: {text}");
    }

    #[test]
    fn the_session_picker_lists_and_marks_the_selected_one() {
        let s = Session::new("", "medium");
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        v.sessions = Some(SessionsPanel { rows: vec!["8m ago   2 messages   review PR 1370  (4cb8a388)".into(), "2h ago   5 messages   fix the login  (aa11bb22)".into()], selected: 1, ..Default::default() });
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
        let screen = |term: &mut ratatui::Terminal<ratatui::backend::TestBackend>, v: &View| -> String {
            term.draw(|f| { draw(f, &s, v); }).unwrap();
            let b = term.backend().buffer();
            (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>() + "\n").collect()
        };
        let text = screen(&mut term, &v);
        assert!(text.contains("╭ resume a conversation ─") && text.contains(" 2/2 ─╮") && text.contains("  8m ago   2 messages   review PR 1370") && text.contains("› 2h ago   5 messages   fix the login")
            && text.contains("↑↓ move   enter opens   / find   p pins   r renames   m moves   d removes   esc closes"), "{text}");
        assert!(text.contains("Enter resumes on the last model. c starts fresh with a summary."), "{text}");
        // a removal, then: u is offered right after the way in
        v.sessions.as_mut().unwrap().gone = 1;
        assert!(screen(&mut term, &v).contains("↑↓ move   enter opens   u puts it back   / find   p pins"), "{}", screen(&mut term, &v));
        // filed in projects (main.rs by_project groups them): a heading where each group starts, m types a project
        v.sessions = Some(SessionsPanel { rows: vec!["now\t3 msg\t123\topus".into(), "1h\t8 msg\tfix the login\topus".into(), "Tue\t2 msg\treadme typo\topus".into()],
            groups: vec!["project ABC".into(), "project ABC".into(), String::new()], selected: 2, ..Default::default() });
        let text = screen(&mut term, &v);
        assert!(text.contains("By project") && text.contains("│ project ABC") && text.contains("│ not in a project") && text.matches("project ABC").count() == 1, "{text}");
        let lines: Vec<&str> = text.lines().collect();
        let at = |w: &str| lines.iter().position(|l| l.contains(w)).unwrap();
        assert!(at("project ABC") < at("123") && at("fix the login") < at("not in a project") && at("not in a project") < at("readme typo"), "{text}");
        v.sessions.as_mut().unwrap().filing = Some("UI".into());
        let text = screen(&mut term, &v);
        assert!(text.contains("› project: UI▍") && text.contains("enter files it in that project"), "{text}");
        // a new name being typed: in the selected row, with unified ▍ cursor
        v.sessions = Some(SessionsPanel { rows: vec!["8m ago   2 messages   review PR 1370  (4cb8a388)".into(), "2h ago   5 messages   fix the login  (aa11bb22)".into()], selected: 1, gone: 1, ..Default::default() });
        v.sessions.as_mut().unwrap().rename = Some("Login fix".into());
        let text = screen(&mut term, &v);
        assert!(text.contains("› new name: Login fix▍") && text.contains("enter saves the name   esc keeps the old one") && text.contains("  8m ago"), "{text}");
    }

    #[test]
    fn background_tasks_show_live_under_the_transcript() {
        let s = Session::new("", "medium");
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 400.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let row = |agent: &str, kind: &str, secs, tokens, tools, doing: &str| TaskRow { kind: kind.into(), description: "Tick workflows loss window check".into(), status: "running".into(), secs, output: String::new(), agent: agent.into(), tokens, tools, doing: doing.into() };
        assert!(transcript(&s, &v, Design::Cockpit.theme(), &cockpit::OPTS, 100).0.is_empty(), "nothing while none run");
        v.running = vec![row("explorer", "local_agent", 72, 21_129, 3, "Running Show Ledger tick workflow"), row("", "local_bash", 12, 0, 0, "")];
        let (lines, last, owners) = transcript(&s, &v, Design::Cockpit.theme(), &cockpit::OPTS, 100);
        let text: Vec<String> = lines.iter().map(|l| l.spans.iter().map(|x| x.content.to_string()).collect()).collect();
        assert!(text[1].contains("waiting on 2 background tasks"), "{text:#?}");
        assert_eq!(text[2], "  explorer   Tick workflows loss window check   1m 12s   21.1k tokens   3 tool calls");
        assert_eq!(text[3], "    └ Running Show Ledger tick workflow");
        assert_eq!(text[4], "  bash   Tick workflows loss window check   12s");
        // a click on a task's rows opens it: they belong to the task, not to a block
        assert_eq!(&owners[owners.len() - 4..], [None, Some(TASK_ROW), Some(TASK_ROW), Some(TASK_ROW + 1)]);
        assert_eq!((last.0, owners[..owners.len() - 4].iter().all(Option::is_none)), (0, true));
        assert_eq!(lines_n(1), "1 line");
    }

    #[test]
    fn scrolled_up_the_last_row_says_how_far_the_end_is() {
        let th = Design::Zen.theme();
        let draw = |n: usize, scroll: usize| {
            let lines: Vec<Line<'static>> = (0..n).map(|i| Line::from(format!("line {i}"))).collect();
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(30, 6)).unwrap();
            term.draw(|f| { render_transcript(f, f.area(), Rows { lines, owners: vec![None; n], last: (1, 0), ..Default::default() }, scroll, 0, th); }).unwrap();
            let b = term.backend().buffer().clone();
            (0..6).map(|y| (0..30).map(|x| b[(x, y)].symbol()).collect::<String>().trim().to_string()).collect::<Vec<_>>()
        };
        // 20 lines, 3 up: five rows of text and the mark; the text ends 3 lines before the end
        assert_eq!(draw(20, 3), ["line 12", "line 13", "line 14", "line 15", "line 16", "↓ 3 lines"]);
        // further than there is: the mark says what is really below
        assert_eq!(draw(20, 99)[..2], ["line 0", "line 1"]);
        assert_eq!(draw(20, 99)[5], "↓ 15 lines");
        // at the end, or with everything on screen: no mark
        assert_eq!(draw(20, 0)[5], "line 19");
        assert!(!draw(4, 2).concat().contains('↓'));
    }

    #[test]
    fn files_panel_totals_and_the_diff_view() {
        let s = Session::new("", "medium");
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        v.changed = (0..12).map(|i| Changed { path: format!("shared/src/testing/file{i}.ts"), added: 10 + i, removed: i, from: None, diff: None }).collect();
        let text = |v: &View| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
            term.draw(|f| { draw(f, &s, v); }).unwrap();
            term.backend().buffer().content().iter().map(|c| c.symbol()).collect::<String>()
        };
        let t = text(&v);
        assert!(t.contains("12 files +186 −66") && t.contains("files   click") && t.contains("file11.ts"), "a total and the files");
        v.diff = Some(DiffPanel { selected: 1, diff: vec!["@@ -1,3 +1,4 @@".into(), "-old line".into(), "+new line".into()], scroll: 0, show_gen: false, wrap: true });
        let d = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(first_change(&d(&["diff --git a/x b/x", "@@ -10,6 +10,7 @@ fn x()", " a", " b", "+c", " d"])), 12, "the first added line");
        assert_eq!(first_change(&d(&["@@ -3,3 +3,2 @@", " a", "-b", " c"])), 4, "a deletion: where it was");
        assert_eq!(first_change(&d(&["+++ new.txt (new file)", "+a"])), 1, "a new file: its top");
        let t = text(&v);
        assert!(t.contains("╭ 12 files changed  +186 −66 ─") && t.contains(" 2/12   1-3/3 ─╮") && t.contains("+ new line") && t.contains("› "), "split inline diff preview shows selected file and its diff: {t}");
    }

    #[test]
    fn key_hints_fit_whole_and_point_to_the_rest() {
        assert_eq!(fitted_keys("a   bb   cc", 100), "a   bb   cc");
        assert_eq!(fitted_keys("a   bb   cc", 16), "a   /keys all", "never a hint cut in half");
        let v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let line: String = composer_line(&v, Design::Cockpit.theme(), "›", PLACEHOLDER, 90).spans.iter().map(|s| s.content.to_string()).collect();
        assert!(line.width() <= 90 && line.ends_with("/keys all"), "{line}");
        let mut v = v;
        v.toast = Some(("copied 42 chars".into(), std::time::Instant::now()));
        let line: String = composer_line(&v, Design::Cockpit.theme(), "›", PLACEHOLDER, 90).spans.iter().map(|s| s.content.to_string()).collect();
        assert!(line.ends_with("copied 42 chars") && !line.contains("/keys"), "a note takes the hints' place for a moment: {line}");
        // design review 14: the placeholder gives way whole, to "shift-tab mode" and to the cold cache's count; "@ files" is
        // the placeholder's, not a key hint too
        v.toast = None;
        let line = |v: &View, w: u16| composer_line(v, Design::Cockpit.theme(), "›", PLACEHOLDER, w).spans.iter().map(|s| s.content.to_string()).collect::<String>();
        let (at80, at58) = (line(&v, 78), line(&v, 58));
        assert!(at80.contains(PLACEHOLDER) && at80.contains("shift-tab mode") && !at80.contains("@ files"), "{at80}");
        assert!(at58.contains("/ for commands ") && !at58.contains("@ for") && at58.contains("shift-tab mode") && at58.width() <= 58, "{at58}");
        v.cold.tokens = 12_400;
        let cold = line(&v, 78);
        assert!(cold.contains("tokens]") && !cold.contains("/ for") && cold.width() <= 78, "{cold}");
        // the own loop's is a guess, and says so
        let own = crate::session::Cold { tokens: 243_300, guess: true, usd: Some(0.0735) };
        v.cold = own;
        for (w, want) in [(110, "  [cache probably expired: the next message re-reads 243.3k tokens, about $0.07]"), (86, "  [cache probably expired: the next message re-reads 243.3k tokens]"), (58, "  [cache probably cold: 243.3k tokens]"), (30, "")] {
            let cold = line(&v, w);
            assert!(cold.contains(want) && cold.contains("cache") != want.is_empty(), "{w}: {cold}");
        }
        assert_eq!(cold_said(own, true, 200).unwrap(), "  [cache probably expired: next re-reads 243.3k, about $0.07]");
        assert_eq!(cold_said(crate::session::Cold { usd: None, ..own }, true, 200).unwrap(), "  [cache probably expired: next re-reads 243.3k]", "on a plan");
        // zen: whole or its first part, never cut (full mode at 60, two background tasks at 60)
        let mut s = Session::new("", "medium");
        s.activity = Activity::Ready;
        for v in [View { design: Design::Zen, mode: "full".into(), ..live_view() }, View { design: Design::Zen, bg_running: 2, ..live_view() }] {
            let rows = rows_of(&frame(&s, &v, 60, 20).0);
            let row = rows.iter().rev().find(|r| r.contains(" › ")).unwrap();
            assert!(row.contains(PLACEHOLDER) || (row.contains("› ▍/ for commands ") && !row.contains(", @")) || !row.contains("/ for"), "{row}");
        }
    }

    #[test]
    fn composer_grows_with_lines_and_keeps_the_latest() {
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let th = Design::Cockpit.theme();
        assert_eq!(composer_height(&v, 40), 3, "empty: one row");
        v.input = "first\nsecond".into();
        v.cursor = v.input.len();
        assert_eq!(composer_height(&v, 40), 4);
        let rows = composer_rows(&v, th, "›", "", 38);
        let text: Vec<String> = rows.iter().map(|r| r.spans.iter().map(|s| s.content.to_string()).collect()).collect();
        assert_eq!(text, vec![" › first", "   second▍"]);
        v.input = "x".repeat(70);
        v.cursor = v.input.len(); // wraps at 34 columns: 3 rows
        assert_eq!(composer_height(&v, 40), 5);
        assert_eq!(composer_rows(&v, th, "›", "", 38).len(), 3);
        v.input = (1..=10).map(|i| i.to_string()).collect::<Vec<_>>().join("\n");
        v.cursor = v.input.len();
        assert_eq!(composer_height(&v, 40), 8, "capped at 6 rows");
        let rows = composer_rows(&v, th, "›", "", 38);
        assert_eq!(rows.len(), 6);
        assert!(rows[5].spans.iter().any(|s| s.content == "10"), "the latest line stays visible");
        v.cursor = 0;
        let rows = composer_rows(&v, th, "›", "", 38);
        assert!(rows[0].spans.iter().any(|s| s.content == "1"), "the cursor's row stays visible");
    }

    #[test]
    fn up_and_down_walk_the_rows_a_long_line_wraps_into() {
        // the user's case: a long last line wrapping past the box's rows, the cursor at a row's end
        let th = Design::Cockpit.theme();
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let line = "abcdefghij".repeat(20); // 200 chars: 6 rows of 34 at width 38 (room 34)
        v.input = format!("one\ntwo\n{line}");
        v.cursor = 8 + 34; // the end of the long line's first row
        let _ = composer_rows(&v, th, "›", "", 38);
        let down = composer_step(&v, 38, true).expect("a row below");
        assert!(down > v.cursor && down <= 8 + 68, "down lands on the next wrapped row, not the history: {down}");
        v.cursor = down;
        let rows = composer_rows(&v, th, "›", "", 38);
        assert!(rows.iter().any(|r| r.spans.iter().any(|s| s.content.contains(CURSOR))), "the cursor's row is drawn");
        let up = composer_step(&v, 38, false).expect("a row above");
        assert!((8..=8 + 34).contains(&up), "up comes back to the long line's first row: {up}");
        v.cursor = v.input.len();
        assert_eq!(composer_step(&v, 38, true), None, "the last row: down goes to the history");
        v.cursor = 0;
        assert_eq!(composer_step(&v, 38, false), None, "the first row: up goes to the history");
        // a drag below the box reaches a row scrolled away, and the box then shows it
        let _ = composer_rows(&v, th, "›", "", 38);
        let below = composer_index(&v, 38, 5, COMPOSER_MAX_ROWS as i32 + 1).unwrap();
        v.cursor = below;
        let rows = composer_rows(&v, th, "›", "", 38);
        assert!(below > 0 && rows.iter().any(|r| r.spans.iter().any(|s| s.content.contains(CURSOR))), "scrolled to the row under the drag");
    }

    #[test]
    fn a_bold_address_links_without_its_marks() {
        let l = reply_links("PR: **https://github.com/acme/app/pull/1**. And [**the docs**](https://example.com/d).");
        assert_eq!(l.iter().map(|(_, u)| u.as_str()).collect::<Vec<_>>(), ["https://github.com/acme/app/pull/1", "https://example.com/d"]);
    }

    #[test]
    fn a_click_lands_where_the_text_is_drawn() {
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: "hello world\nsecond".into(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        // cursor at 0 is drawn as a cell before "h": columns 3 (cursor), 4 (h) ...
        assert_eq!(composer_index(&v, 38, 3, 0), Some(0));
        assert_eq!(composer_index(&v, 38, 4 + 6, 0), Some(6), "the w of world");
        assert_eq!(composer_index(&v, 38, 37, 0), Some(11), "past the end: the line's end");
        assert_eq!(composer_index(&v, 38, 0, 0), Some(0), "the lead: the line's start");
        assert_eq!(composer_index(&v, 38, 4, 1), Some(13), "the e of second (no cursor on that row)");
        assert_eq!(composer_index(&v, 38, 4, 5), Some(13), "below the text: the last row");
        v.cursor = v.input.len();
        assert_eq!(composer_index(&v, 38, 3, 0), Some(0), "without the cursor cell, column 3 is the h");
        (v.select, v.cursor) = (Some((0, 5)), 0);
        let th = Design::Cockpit.theme();
        let rows = composer_rows(&v, th, "›", "", 38);
        let hello = rows[0].spans.iter().find(|s| s.content == "hello").expect("the selection is a span of its own");
        assert!(hello.style.add_modifier.contains(Modifier::REVERSED));
        assert!(!rows[0].spans.iter().any(|s| s.content.contains(CURSOR)), "no cursor cell while selecting");
        assert_eq!(composer_index(&v, 38, 3 + 5, 0), Some(5), "nothing shifts under a drag: column 8 is the space");
        v.input.clear();
        assert_eq!(composer_index(&v, 38, 3, 0), None, "nothing typed: the placeholder");
    }

    #[test]
    fn transcript_rows_cannot_drive_the_terminal() {
        let row = Line::from(vec![Span::raw("restoring a\x1b]0;owned\x07.txt"), Span::raw(" \x1b[2J\u{9b}x")]);
        let text: String = wrap(row, 80, &[]).iter().flat_map(|l| l.spans.iter().map(|s| s.content.to_string())).collect();
        assert!(!text.chars().any(|c| c.is_control()), "{text:?}");
        assert!(text.contains("restoring a.txt") && text.contains('\u{FFFD}'));
    }

    #[test]
    fn cockpit_centers_its_reading_lane_and_hit_targets_inside_the_original_frame() {
        let mut s = Session::new("", "medium");
        s.blocks.push(Block::Text { text: "Read [the guide](https://example.com/guide).\n\n```rust\nlet answer = 42;\n```".into(), live: false });
        s.turn_usage.push(crate::session::Usage { input: 900, output: 30, ..Default::default() });
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        for width in [80, 109, 110, 120, 130, 131, 132, 140, 148, 175] {
            for live in [true, false] {
                v.live = live;
                let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, 34)).unwrap();
                let mut areas = Areas::default();
                term.draw(|f| { areas = draw(f, &s, &v); }).unwrap();
                let lane = areas.transcript;
                // the rail takes what a wide terminal leaves beside the reading column, up to 56
                let rail = if width < 110 { 0 } else { (width - 92).clamp(38, 56) };
                let frame_width = width - rail;
                let expected_width = if width < 110 { frame_width - 4 } else { (frame_width - 4).min(88) };
                assert_eq!(lane.width, expected_width, "reading width at {width}, live={live}");
                assert_eq!(lane.x, (frame_width - lane.width) / 2, "center inside the transcript frame, not the window");
                let buf = term.backend().buffer();
                assert_eq!(buf[(0, lane.y - 1)].symbol(), "╭");
                assert_eq!(buf[(frame_width - 1, lane.y - 1)].symbol(), "╮", "do not shrink the frame");
                assert_eq!(areas.tokens.map(|r| r.x), (width >= 110).then_some(frame_width), "keep the rail in place");
                assert!(areas.last_block.is_some_and(|r| r.x == lane.x && r.width == lane.width));
                assert_eq!(areas.links.len(), 1);
                let (link, url) = &areas.links[0];
                assert_eq!(url, "https://example.com/guide");
                assert!(link.x >= lane.x && link.right() <= lane.right(), "link hit targets follow the reading lane");
            }
        }
    }

    #[test]
    fn cockpit_tools_show_the_average_and_tokens_an_axis() {
        let mut s = Session::new("", "medium");
        for i in 0..14 {
            s.blocks.push(Block::Tool(Tool { id: format!("a{i}"), name: "Agent".into(), input: serde_json::json!({"description": "look"}), result: Some("ok".into()), error: false, started_ms: 0.0, done_ms: Some(131_600.0), sub: None, at: None, tests: None, word: None, lines: None }));
        }
        s.turn_usage = (0..40).map(|i| crate::session::Usage { input: 10, cache_write: 100, cache_read: 50_000, output: 200 + 300 * (i % 7) }).collect();
        s.usage.cache_write = 4_000;
        s.calls.push(crate::session::CallTime { ttft_ms: Some(1500.0), gen_ms: 10_000.0, out: 12_000, total_ms: 11_500.0 });
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let render = |s: &Session, v: &View, width: u16, height: u16| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
            let mut areas = Areas::default();
            term.draw(|f| { areas = draw(f, s, v); }).unwrap();
            let buf = term.backend().buffer().clone();
            let rows: Vec<String> = (0..buf.area.height).map(|y| (width - (width - 92).clamp(38, 56)..width).map(|x| buf[(x, y)].symbol().to_string()).collect()).collect();
            (rows.join("\n"), areas)
        };
        let (side, areas) = render(&s, &v, 120, 44);
        assert!(side.contains("×14") && side.contains(" 30.7m   2.2m │") && side.contains(" total ── avg ┤"), "{side}");
        assert!(side.contains("2.0k") && side.contains("out per call   #"), "an axis label and the caption: {side}");
        assert_eq!(areas.tool_rows.len(), 1);
        let (rect, first) = areas.bars.unwrap();
        v.hover_call = Some(first + 2);
        let (side, _) = render(&s, &v, 120, 44);
        assert!(side.contains(&format!("#{}", first + 3)) && rect.width > 10, "{side}");
        v.hover_call = None;
        for (width, height) in [(120, 34), (175, 48)] {
            for live in [true, false] {
                v.live = live;
                let (side, areas) = render(&s, &v, width, height);
                let text = side.lines().map(|l| l.trim_matches(['│', ' '])).collect::<Vec<_>>().join(" ");
                assert!(text.contains("1200 t/s writing") && text.contains("1043 end to end") && text.contains("1.5 s to first token"), "all pace metrics must fit the fixed rail at {width}×{height}, live={live}: {side}");
                let chart = areas.bars.unwrap().0;
                assert!(chart.height >= 2, "keep both the upper value and zero axis labels at {width}×{height}, live={live}: {side}");
                assert!(side.contains("out per call   #"), "keep the chart caption: {side}");
            }
        }
        // The real live case had three tool types. A replay/single-tool fixture left enough rail space and hid the bug.
        for (i, block) in s.blocks.iter_mut().enumerate() {
            if let Block::Tool(t) = block { t.name = ["bash", "edit", "write"][i % 3].into(); }
        }
        v.live = true;
        let (side, areas) = render(&s, &v, 120, 34);
        assert!(areas.bars.unwrap().0.height >= 2, "keep the zero axis with three live tool types: {side}");
        let text = side.lines().map(|l| l.trim_matches(['│', ' '])).collect::<Vec<_>>().join(" ");
        assert!(text.contains("1200 t/s writing") && text.contains("1043 end to end") && text.contains("1.5 s to first token"), "complete pace labels in a crowded live rail: {side}");
        assert_eq!(areas.tool_rows.len(), 3);
        for label in ["cache write", "estimate (list prices)", "bash", "edit", "write"] {
            assert!(side.contains(label), "preserve other panel content ({label}): {side}");
        }
        for input in ["!", "first line\nsecond line"] {
            v.input = input.into();
            v.cursor = input.len();
            let (side, areas) = render(&s, &v, 120, 34);
            let text = side.lines().map(|l| l.trim_matches(['│', ' '])).collect::<Vec<_>>().join(" ");
            assert!(areas.bars.unwrap().0.height >= 2 && text.contains("1.5 s to first token") && side.contains("write "), "keep both axes, the pace and the tools with an extra composer row: {side}");
        }
        v.input.clear();
        v.cursor = 0;
        s.cache_ttl_ms = Some(300_000.0);
        s.last_call_ms = Some(0.0);
        s.credits.push(("other".into(), Some("$0.50".into()), true));
        let (side, _) = render(&s, &v, 120, 34);
        assert!(side.contains("cache life") && side.contains("other $0.50"), "populated optional rows must remain: {side}");
    }

    #[test]
    fn a_question_a_retry_and_a_failure_each_read_as_a_state() {
        let mut s = Session::new("", "medium");
        let on = |s: &mut Session, e: serde_json::Value, at: f64| s.apply(&e, at);
        on(&mut s, serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c1", "name": "edit", "input": {"path": "main.rs", "old": "a", "new": "b"}}]}}), 1.0);
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let render = |s: &Session, v: &View| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 30)).unwrap();
            term.draw(|f| { draw(f, s, v); }).unwrap();
            let buf = term.backend().buffer().clone();
            (0..buf.area.height).map(|y| (0..120).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>()).collect::<Vec<_>>().join("\n")
        };
        // a permission question: the status says so without a spinner, the call is neither ticked nor spinning
        v.asking = Some("edit: main.rs".into());
        let th = v.design.theme();
        assert_eq!(activity(&s, &v, th), ("", "needs you".to_string(), th.warn));
        let screen = render(&s, &v);
        assert!(screen.contains("? edit") && screen.contains("Allow this edit?") && screen.contains("y allow") && screen.contains("×1 …") && !screen.contains("✓"), "{screen}");
        // a refused call: one block that counts down, its raw text only when opened
        v.asking = None;
        on(&mut s, serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c1", "content": "ok"}]}}), 2.0);
        for (at, wait) in [(1000.0, 2), (3000.0, 8)] {
            on(&mut s, serde_json::json!({"type": "system", "subtype": "call_retry", "message": format!("HTTP 429: Rate limit reached (rate_limit_error), trying again in {wait}s")}), at);
        }
        v.clock_ms = 5000.0;
        assert_eq!(activity(&s, &v, th), (spinner(5000.0), "retrying in 6 s".to_string(), th.err));
        let screen = render(&s, &v);
        assert!(screen.contains("! the provider is rate limiting this model  try 2 failed") && screen.contains("trying again in 6 s   esc stops"), "{screen}");
        assert!(!screen.contains("Rate limit reached") && screen.contains("×1 ✓"), "{screen}");
        v.expand_all = true;
        assert!(render(&s, &v).contains("HTTP 429: Rate limit reached (rate_limit_error)"), "opened: the provider's own words");
        // the last try fails: the block and the status say failed
        on(&mut s, serde_json::json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": "[provider error: HTTP 429: Rate limit reached (rate_limit_error)]"}), 9000.0);
        assert_eq!(activity(&s, &v, th), ("✗", "failed".to_string(), th.err));
        let screen = render(&s, &v);
        assert!(screen.contains("gave up after 3 tries"), "{screen}");
    }

    /// Design review 11: zen asked about an edit without its diff, showed one row of a draft and no completions, called a
    /// waiting call "ran" and a declined one "failed"; narrow rows cut mid-word.
    #[test]
    fn zen_shows_what_is_asked_the_whole_draft_and_a_declined_call_as_declined() {
        let mut s = Session::new("", "medium");
        let on = |s: &mut Session, e: serde_json::Value, at: f64| s.apply(&e, at);
        on(&mut s, serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c1", "name": "edit", "input": {"path": "main.rs", "old": "old line", "new": "new line"}}]}}), 1.0);
        let mut v = View { design: Design::Zen, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: Some("edit: main.rs".into()), mode: "ask".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let render = |s: &Session, v: &View| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
            term.draw(|f| { draw(f, s, v); }).unwrap();
            let buf = term.backend().buffer().clone();
            (0..buf.area.height).map(|y| (0..100).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>()).collect::<Vec<_>>().join("\n")
        };
        let screen = render(&s, &v);
        assert!(screen.contains("- old line") && screen.contains("+ new line") && screen.contains("waits for your answer") && !screen.contains("edited"), "{screen}");
        // declined: the model's sentence is not on screen, and nothing counts as failed
        v.asking = None;
        on(&mut s, serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c1", "is_error": true, "content": "The user declined this. Ask what they want instead, or try another way."}]}}), 2.0);
        let screen = render(&s, &v);
        assert!(screen.contains("■ declined edit main.rs") && !screen.contains("failed") && !screen.contains("edited") && screen.contains(" ask"), "{screen}");
        v.expand_all = true;
        let screen = render(&s, &v);
        assert!(screen.contains("declined") && !screen.contains("Ask what they want"), "{screen}");
        // a draft of three lines: all three, and the completions under them
        (v.input, v.hints) = ("first line\nsecond line\nlook at @ma".into(), vec!["main.rs".into()]);
        v.cursor = v.input.len();
        let screen = render(&s, &v);
        assert!(["› first line", "second line", "look at @ma", "tab › main.rs"].iter().all(|t| screen.contains(t)), "{screen}");
        // a row too narrow for both sides loses whole parts, never half a word
        let line = |parts: &[&str]| Line::from(parts.iter().map(|p| Span::raw(p.to_string())).collect::<Vec<_>>());
        let (l, r) = fit_row(line(&[" 手 ", "tazuna "]), line(&["ready", "   ", "≈$0", "   ", "Mock Model", "  medium "]), 40);
        assert_eq!((l.to_string(), r.to_string()), (" 手 ".to_string(), "ready   ≈$0   Mock Model  medium ".to_string()));
        let (l, _) = fit_row(line(&[" READY ", " T0 ", " CTX 0 ", " CACHE 0% "]), line(&[" 00:01 "]), 28);
        assert_eq!(l.to_string(), " READY  T0  CTX 0 ");
        assert_eq!(whole_hints("↑↓ model   ← providers   tab provider pin   enter choose   esc close", 50), "↑↓ model   ← providers   tab provider pin");
        // a reply running: how long it has worked on the working row, the key that stops it in the status; with a draft
        // the first esc clears the draft, and the status says that instead
        let mut w = Session::new("", "medium");
        on(&mut w, serde_json::json!({"type": "harness_user", "text": "go"}), 1_000.0);
        on(&mut w, serde_json::json!({"type": "stream_event", "event": {"type": "message_start"}}), 1_500.0);
        (v.input, v.hints, v.cursor, v.expand_all, v.clock_ms) = (String::new(), vec![], 0, false, 13_000.0);
        let screen = render(&w, &v);
        assert!(screen.contains("Working  12 s   thinking") && screen.contains(" esc stops") && !screen.contains(" working "), "its state is said once: {screen}");
        // (scrolled up, that row is out of sight)
        let up = View { scroll: 1, ..crate::view(Design::Zen, true, 1.0) };
        assert!(rows_of(&frame(&w, &up, 100, 30).0).join("\n").contains(" working   esc stops"));
        (v.input, v.cursor) = ("half a thought".into(), 14);
        let screen = render(&w, &v);
        assert!(screen.contains("esc clears the draft") && !screen.contains("esc stops"), "{screen}");
        v.design = Design::Cockpit;
        assert!(render(&w, &v).contains("esc clears the draft"));
        v.hints = vec!["@src/long/path/to/a/file/example.rs".into()];
        assert!(hint_row(&v, v.design.theme(), 23).unwrap().to_string().contains("…/example.rs"));
        v.hints.clear();
        v.design = Design::Zen;
        v.vim = "INSERT";
        assert!(!render(&w, &v).contains("esc stops") && !render(&w, &v).contains("esc clears"), "vim's esc changes mode");
        // a provider holding the call with no output yet: the way out is said too, and at 80 columns the words make room
        // for it (review 17: "provider still processing (no output yet)" stood alone, no "esc stops")
        (v.vim, v.input, v.cursor) = ("", String::new(), 0);
        let mut held = Session::new("", "medium");
        on(&mut held, serde_json::json!({"type": "harness_user", "text": "go"}), 1_000.0);
        held.activity = Activity::Waiting;
        on(&mut held, serde_json::json!({"type": "system", "subtype": "call_waiting", "message": "waiting for Mortera"}), 2_000.0);
        let screen = render(&held, &v);
        assert!(screen.contains("Working  12 s   waiting for the provider") && screen.contains("esc stops"), "{screen}");
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
        term.draw(|f| { draw(f, &held, &v); }).unwrap();
        let buf = term.backend().buffer().clone();
        let screen: String = (0..buf.area.height).map(|y| (0..80).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>() + "\n").collect();
        assert!(screen.contains("esc stops"), "{screen}");
    }

    /// Review 43: what the working row, the status and a folded run say while several calls run, wait and are stopped.
    #[test]
    fn steps_at_work_waiting_and_stopped_read_as_what_they_are() {
        let on = |s: &mut Session, e: serde_json::Value, at: f64| s.apply(&e, at);
        let mut v = crate::view(Design::Zen, true, 1.0);
        let render = |s: &Session, v: &View| rows_of(&frame(s, v, 100, 30).0).join("\n");
        let calls = |s: &mut Session, cs: &[(&str, &str)], at: f64| on(s, serde_json::json!({"type": "assistant", "message": {"content": cs.iter().map(|(i, c)| serde_json::json!({"type": "tool_use", "id": i, "name": "Bash", "input": {"command": c}})).collect::<Vec<_>>()}}), at);
        let done = |s: &mut Session, id: &str, out: &str, at: f64| on(s, serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": out}]}}), at);
        let mut s = Session::new("", "medium");
        on(&mut s, serde_json::json!({"type": "harness_user", "text": "go"}), 0.0);
        calls(&mut s, &[("a", "make all"), ("b", "make docs"), ("c", "ls")], 1000.0);
        v.clock_ms = 5000.0;
        let screen = render(&s, &v);
        assert!(["running  make all", "running  make docs", "running  ls"].iter().all(|r| screen.matches(r).count() == 1) && !screen.contains("ran "), "{screen}");
        done(&mut s, "c", "x", 5500.0);
        on(&mut s, serde_json::json!({"type": "harness_user", "text": "and the changelog", "queued": true}), 5600.0);
        on(&mut s, serde_json::json!({"type": "harness_user", "text": "then stop", "queued": true}), 5700.0);
        let screen = render(&s, &v);
        assert!(screen.contains("✓ ran      ls") && screen.contains("running  make all") && screen.contains("running  make docs") && !screen.contains("thinking"), "one of three ended: {screen}");
        assert!(screen.matches("2 queued, Claude reads them after this step").count() == 1 && screen.contains("and the changelog"), "{screen}");
        // held until the plan has room again (pause.rs): said once at the end and in the status, nothing spins, and what
        // waits has not begun
        let run = s.paused.replace(("week".into(), 1_800_000_000, 5800.0));
        let render = |s: &Session, v: &View| render(s, v).replace('\u{a0}', " ");
        let screen = render(&s, &v);
        assert!(run.is_none() && screen.contains("Paused at 99% of the week") && screen.contains("goes on ") && screen.contains("/pause-at-limit skip: now")
            && screen.contains("2 queued, they go then") && !screen.contains("Working") && screen.contains("‖ next     make all") && !screen.contains("running"), "{screen}");
        assert!(activity(&s, &v, v.design.theme()).1.starts_with("paused until ") && activity(&s, &v, v.design.theme()).0.is_empty());
        let was = std::mem::replace(&mut s.activity, Activity::Done); // nothing at work: a message that waits
        assert!(render(&s, &v).contains("Paused at 99% of the week"), "{}", render(&s, &v));
        (s.activity, s.paused) = (was, None);
        // another model does so too (engine.rs `take_in`); what comes while the tests run waits for them
        let was = (std::mem::replace(&mut s.model, "deepseek-v4.1-flash".into()), s.activity);
        assert!(render(&s, &v).contains("2 queued, the model reads them after this step"), "{}", render(&s, &v));
        s.activity = Activity::Verifying;
        assert!(render(&s, &v).contains("2 queued, they go after this reply"), "{}", render(&s, &v));
        (s.model, s.activity) = was;
        assert_eq!(activity(&s, &v, v.design.theme()).1, "running bash");
        done(&mut s, "a", "half\n\n[stopped by the user; the command and everything it started were killed]", 6000.0);
        on(&mut s, serde_json::json!({"type": "result", "subtype": "error_during_execution", "is_error": true, "result": ""}), 6100.0);
        let screen = render(&s, &v);
        assert!(screen.contains("✓ ran      ls") && screen.contains("■ stopped  make all  make docs") && !screen.contains("running "), "no spinner is left: {screen}");
        // half a minute without a word
        let mut s = Session::new("", "medium");
        on(&mut s, serde_json::json!({"type": "harness_user", "text": "go"}), 0.0);
        v.clock_ms = 75_000.0;
        let screen = render(&s, &v);
        assert!(screen.contains("Working  1 min 15 s   thinking   no output for 1 min 15 s"), "{screen}");
        // a retry that goes on: how many at most, how long already, and the try itself
        let retry = |n: u64| serde_json::json!({"type": "system", "subtype": "api_retry", "attempt": n, "max_retries": 10, "retry_delay_ms": 20_000, "error_status": 529, "error": "overloaded"});
        on(&mut s, retry(1), 80_000.0);
        on(&mut s, retry(4), 150_000.0);
        v.clock_ms = 160_000.0;
        let screen = render(&s, &v);
        assert!(screen.contains("Claude is overloaded  try 4 of 11 failed") && screen.contains("trying again in 10 s, failing for 1 min 20 s   esc stops"), "{screen}");
        v.clock_ms = 175_000.0;
        assert!(render(&s, &v).contains("trying again now, failing for"));
        assert_eq!((wait_str(59.2), wait_str(3599.0), wait_str(7500.0)), ("1 min 00 s".into(), "59 min 59 s".into(), "2 h 05 min".into()));
        // Firecrawl's notice in the middle of a page: one step waits, the page's own (it stood there twice)
        let (mut f, mut fv) = (Session::new("", "medium"), View { asking: Some(format!("{}: https://a.dev/x  (once only: {})", crate::firecrawl::PAGE_TITLE, crate::firecrawl::TEXT)), ..live_view() });
        f.apply(&serde_json::json!({"type": "harness_user", "text": "look"}), 0.0);
        f.apply(&serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "fetch", "input": {"url": "https://a.dev/x"}}]}}), 10.0);
        f.apply(&serde_json::json!({"type": "harness_permission", "tool": crate::firecrawl::TOOL, "input": {"url": "https://a.dev/x"}}), 20.0);
        fv.clock_ms = 30.0;
        let screen = render(&f, &fv);
        assert!(screen.matches("waits for your answer").count() == 1 && screen.contains("so Firecrawl will") && !screen.contains("use  "), "{screen}");
        // a question of an agent's, with more behind it
        let q = "Bash: go test  (always = this command)";
        let text = |width, more, by: &str| asking_rows(q, v.design.theme(), width, false, false, (more, by)).iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let told = asking_rows(&format!("{}: https://a.dev/x  (once only: {})", crate::firecrawl::PAGE_TITLE, crate::firecrawl::TEXT), v.design.theme(), 80, false, false, (0, "")).iter().map(|l| l.to_string()).collect::<Vec<_>>();
        assert_eq!((told[0].as_str(), told.last().unwrap().trim_end()), (" ? tazuna can't read this page, so Firecrawl will", "   y ok   n turn off"), "{told:?}");
        assert!(told.iter().any(|l| l.contains("https://a.dev/x")) && told.join(" ").contains("outside service") && told.iter().all(|l| l.width() <= 80), "{told:?}");
        assert_eq!(text(98, 3, "the agent “check the tests”"), [" ? Allow this command?   3 more waiting", "   asked by the agent “check the tests”", "   go test", "   y allow   a allow for this session   n decline   ctrl-c stops all"]);
        assert_eq!(text(98, 0, ""), [" ? Allow this command?", "   go test", "   y allow   a allow for this session   n decline"]);
        assert!(text(36, 3, "").iter().all(|l| l.width() <= 36), "{:?}", text(36, 3, ""));
    }

    /// The review of design review 11's fixes: the question pinned to the wrong one of two calls, a plan's call as raw
    /// JSON, "✓ done" after esc during the tests, the menu's selected row out of sight in a short box, zen's draft pushing
    /// its header and completions off a 12-row screen, a long status over the mark.
    #[test]
    fn a_question_marks_its_own_call_and_small_screens_keep_what_matters() {
        let on = |s: &mut Session, e: serde_json::Value, at: f64| s.apply(&e, at);
        let view = |d: Design| View { design: d, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "ask".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let render = |s: &Session, v: &View, w: u16, h: u16| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            term.draw(|f| { draw(f, s, v); }).unwrap();
            let buf = term.backend().buffer().clone();
            (0..h).map(|y| (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>()).collect::<Vec<_>>().join("\n")
        };
        let row = |screen: &str, what: &str| screen.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("no {what} in\n{screen}")).to_string();
        // two edits in one message, the question about the first
        let edit = |id: &str, path: &str| serde_json::json!({"type": "tool_use", "id": id, "name": "edit", "input": {"path": path, "old": format!("old {path}"), "new": format!("new {path}")}});
        let mut s = Session::new("", "medium");
        on(&mut s, serde_json::json!({"type": "assistant", "message": {"content": [edit("c1", "a.rs"), edit("c2", "b.rs")]}}), 1.0);
        on(&mut s, serde_json::json!({"type": "harness_permission", "tool": "edit", "input": {"path": "a.rs", "old": "old a.rs", "new": "new a.rs"}}), 2.0);
        let mut v = view(Design::Zen);
        v.asking = Some("edit: a.rs".into());
        let zen = render(&s, &v, 100, 30);
        assert!(row(&zen, "? edit").contains("a.rs") && zen.contains("- old a.rs") && !zen.contains("- old b.rs") && !zen.contains("edited"), "{zen}");
        v.design = Design::Cockpit;
        let cockpit = render(&s, &v, 110, 30);
        assert!(row(&cockpit, "? edit").contains("a.rs") && row(&cockpit, "? edit").contains("waits for your answer") && !row(&cockpit, " b.rs").contains("waits"), "{cockpit}");
        // answered: the question about the second marks the second
        on(&mut s, serde_json::json!({"type": "harness_permission_done", "tool": "edit", "allow": true, "always": false, "mode": "default"}), 3.0);
        on(&mut s, serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c1", "content": "ok"}]}}), 3.0);
        on(&mut s, serde_json::json!({"type": "harness_permission", "tool": "edit", "input": {"path": "b.rs", "old": "old b.rs", "new": "new b.rs"}}), 4.0);
        v.asking = Some("edit: b.rs".into());
        let cockpit = render(&s, &v, 110, 30);
        assert!(row(&cockpit, "? edit").contains("b.rs"), "{cockpit}");

        // a plan to approve: its text, not its call as JSON over the question
        let mut s = Session::new("", "medium");
        on(&mut s, serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "p1", "name": "ExitPlanMode", "input": {"plan": "## Plan\n\n1. do a thing\n2. do another"}}]}}), 1.0);
        on(&mut s, serde_json::json!({"type": "harness_permission", "tool": "ExitPlanMode", "input": {"plan": "## Plan\n\n1. do a thing\n2. do another"}}), 2.0);
        let mut v = view(Design::Zen);
        v.asking = Some("ExitPlanMode: approve this plan and start editing".into());
        let zen = render(&s, &v, 100, 30);
        assert!(zen.contains("do a thing") && !zen.contains("{\"plan\"") && !zen.contains("\\n"), "{zen}");

        // esc while the tests run: the run ends as stopped, whatever the reply's own end row says
        let mut s = Session::new("", "medium");
        on(&mut s, serde_json::json!({"type": "harness_user", "text": "change it"}), 0.0);
        on(&mut s, serde_json::json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0}), 1.0);
        on(&mut s, serde_json::json!({"type": "harness_verify_start", "cmd": "cargo test", "round": 1}), 2.0);
        on(&mut s, serde_json::json!({"type": "harness_verify_cancel"}), 3.0);
        on(&mut s, serde_json::json!({"type": "harness_verify_done", "cmd": "cargo test", "ok": true, "secs": 1.0, "output": "", "final": true}), 4.0);
        let v = view(Design::Zen);
        assert_eq!(activity(&s, &v, Design::Zen.theme()).1, "stopped");
        on(&mut s, serde_json::json!({"type": "harness_user", "text": "again"}), 5.0);
        on(&mut s, serde_json::json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0}), 6.0);
        assert_eq!(activity(&s, &v, Design::Zen.theme()).1, "done", "the next run is its own");

        // the / menu in a short window: the selected row is on screen
        let s = Session::new("", "medium");
        for d in [Design::Cockpit, Design::Zen] {
            let mut v = view(d);
            (v.input, v.cursor) = ("/".into(), 1);
            v.menu = (0..12).map(|i| (format!("/cmd{i}"), "does a thing".to_string())).collect();
            v.menu_sel = 9;
            let screen = render(&s, &v, 40, 12);
            assert!(screen.contains("›/cmd9"), "{screen}");
        }
        // zen at 40x12 with a six-line draft: the header and the completions' row stay
        let mut v = view(Design::Zen);
        (v.input, v.hints) = ("one\ntwo\nthree\nfour\nfive\nlook at @ma".into(), vec!["main.rs".into()]);
        v.cursor = v.input.len();
        let screen = render(&s, &v, 40, 12);
        assert!(screen.lines().next().is_some_and(|l| l.contains("tazuna")) && screen.contains("look at @ma") && screen.contains("tab › main.rs"), "{screen}");

        // one part a side and still too wide: the status ends in "…" beside the mark
        let line = |parts: &[&str]| Line::from(parts.iter().map(|p| Span::raw(p.to_string())).collect::<Vec<_>>());
        let (l, r) = fit_row(line(&[" 手 ", "tazuna "]), line(&["⠋ running mcp__github__create_pull_request", "   ", "≈$0"]), 40);
        assert!(l.to_string() == " 手 " && r.to_string().ends_with('…') && l.width() + 1 + r.width() <= 40, "{l} | {r}");
    }

    #[test]
    fn colours_fall_back_to_the_256() {
        // the palette's three backgrounds stay apart as greys, the Ai accent (#7fb0d0) maps to 110 in the 256 cube
        let idx = |c: Color| if let Color::Rgb(r, g, b) = c { to_256(r, g, b) } else { 0 };
        assert_eq!([DARK.bg, DARK.surface, DARK.field, DARK.border].map(idx), [233, 234, 235, 237]);
        assert_eq!((idx(DARK.accent), to_256(0, 0, 0), to_256(255, 255, 255), to_256(255, 0, 0)), (110, 16, 231, 196));
    }

    /// A list scrolls no further than its last page (/usage went on to a blank page), and a long note wraps under its own
    /// text instead of ending in "…".
    #[test]
    fn a_list_stops_at_its_last_page_and_wraps_a_long_note() {
        let mut rows: Vec<(String, Tone)> = (1..=40).map(|i| (format!("  row {i}"), Tone::Plain)).collect();
        rows.push(("    55%  Review sessions active over many hours, whole sessions with requests in 8 or more distinct hours of the day".into(), Tone::Dim));
        let n = rows.len();
        let p = ListPanel { title: "usage".into(), head: String::new(), rows, scroll: 1000, links: vec![None; n], link_from: 22, hscroll: 0, details: vec![None; n], open: Default::default(), pending: false };
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
        let mut top = 0;
        term.draw(|f| { top = draw_list(f, &p, Design::Cockpit.theme(), 0.0, f.area()).3; }).unwrap();
        let screen: Vec<String> = (0..24).map(|y| (0..80).map(|x| term.backend().buffer()[(x, y)].symbol().to_string()).collect()).collect();
        let shown = screen.join("\n");
        assert!(top > 0 && top < 40, "a last page, not the last row: {top}");
        assert!(shown.contains("row 40") && shown.contains("8 or more distinct hours") && !shown.contains('…'), "{shown}");
        let filled = screen.iter().filter(|l| l.contains("row ") || l.contains("Review") || l.contains("hours")).count();
        assert!(filled >= 15, "the panel is full to its end, not one row and blank space: {shown}");
        let wrapped = screen.iter().find(|l| l.contains("8 or more")).unwrap();
        let first = screen.iter().find(|l| l.contains("55%  Review")).unwrap();
        assert_eq!(wrapped.find(|c: char| c.is_alphanumeric()), first.find("Review"), "the later line under the text, not under 55%");
    }

    /// /usage at 80 columns: the meters' bars shrink before a reset is cut, and a note's wrapped line is inside the panel
    /// (design review 13).
    #[test]
    fn usage_at_80_columns_keeps_resets_and_wraps_its_notes() {
        let v = serde_json::json!({"plan": [{"label": "Current session", "used": 15.0, "resets": ""}, {"label": "Current week (all models)", "used": 40.0, "resets": ""}],
            "plan_notes": ["Last 24h · 1179 requests · 7 sessions", "Top MCP servers: lean 22% · playwright 2% · claude.ai Atlassian Rovo 1%"]});
        let mut rows: Vec<(String, Tone)> = crate::accounts::lines(&v).into_iter().map(|(t, tone, _)| (t, tone)).collect();
        // claude's resets as the desktop words them (not read from the clock here)
        for r in rows.iter_mut().filter(|r| r.0.contains('█') || r.0.contains('░')) {
            r.0.push_str("   resets in 4 h 13 min");
        }
        let n = rows.len();
        let p = ListPanel { title: "usage".into(), head: String::new(), rows, scroll: 0, links: vec![None; n], link_from: 22, hscroll: 0, details: vec![None; n], open: Default::default(), pending: false };
        // the band at 80 columns, and a narrower one where the note wraps
        for w in [80u16, 66] {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, 24)).unwrap();
            term.draw(|f| { draw_list(f, &p, Design::Cockpit.theme(), 0.0, f.area()); }).unwrap();
            let screen: Vec<String> = (0..24).map(|y| (0..w).map(|x| term.backend().buffer()[(x, y)].symbol().to_string()).collect()).collect();
            let shown = screen.join("\n");
            assert_eq!(shown.matches("resets in 4 h 13 min").count(), 2, "{shown}");
            let words: String = shown.replace('│', " ").split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(words.contains("claude.ai Atlassian Rovo 1%"), "the note whole: {shown}");
            assert!(!shown.contains('…') && !shown.contains("sideways"), "nothing cut: {shown}");
            let bar = |t: &str| screen.iter().find(|l| l.contains(t)).and_then(|l| l.find('━').or(l.find('─')));
            assert_eq!(bar("5-hour session"), bar("Week, all models"), "the bars still line up: {shown}");
        }
    }

    /// A look at earlier conversations reads as what was looked for, a conversation by its title, never as raw JSON or the
    /// code the tool names it by.
    #[test]
    fn earlier_rows_say_what_was_looked_for() {
        let mut s = Session::new("claude-opus-5-5", "high");
        let tool = |input: serde_json::Value, result: Option<&str>| Tool { id: "e".into(), name: "mcp__tazuna_history__earlier".into(), input, result: result.map(String::from), error: false, started_ms: 0.0, done_ms: result.map(|_| 1.0), sub: None, at: None, tests: None, word: None, lines: None };
        let read = |c: serde_json::Value| tool(c, None);
        assert_eq!(tool_summary(&read(serde_json::json!({"query": " refund rounding "})), &s), "refund rounding");
        assert_eq!(tool_summary(&read(serde_json::json!({})), &s), "the latest");
        assert_eq!(tool_summary(&read(serde_json::json!({"message": 3})), &s), "message 3", "of the picked one");
        assert_eq!(tool_summary(&read(serde_json::json!({"conversation": "k3f9a"})), &s), "an earlier conversation");
        s.blocks.push(Block::Tool(tool(serde_json::json!({"query": "refund"}), Some("1 message with these words.\n[k3f9a] “why is refund rounding off?” (2 messages)\n"))));
        assert_eq!(tool_summary(&read(serde_json::json!({"conversation": "[k3f9a]", "message": "2"})), &s), "“why is refund rounding off?”, message 2");
        // one the user's message named; words looked for in one conversation
        s.blocks.push(Block::Earlier(crate::recap::Recap { chats: vec![crate::chats::Chat { handle: "m4xrq".into(), title: "Speed up the build".into(), ..Default::default() }], ..Default::default() }));
        assert_eq!(tool_summary(&read(serde_json::json!({"conversation": "chat m4xrq", "message": 1})), &s), "“Speed up the build”, message 1");
        assert_eq!(tool_summary(&read(serde_json::json!({"conversation": "m4xrq", "query": "cache key"})), &s), "cache key in “Speed up the build”");
        assert_eq!(tool_summary(&read(serde_json::json!({"conversation": "zzzzz", "query": "cache"})), &s), "cache in an earlier conversation");
        s.activity = Activity::Tool;
        s.blocks.push(Block::Tool(read(serde_json::json!({"query": "refund"}))));
        assert_eq!(doing(&s), None, "its row says it");
        let zen = |s: &Session| { let v = crate::view(Design::Zen, true, 1.0); transcript(s, &v, Design::Zen.theme(), &zen::OPTS, 90).0.iter().map(|l| l.to_string().trim_end().to_string()).collect::<Vec<_>>().join("\n") };
        assert!(zen(&s).contains("recalling refund"), "{}", zen(&s));
    }

    /// `/build` in the terminal: the plan is one row under the conversation, ctrl-p opens its steps with who is at them, a
    /// call to it says what it changed, a helper's step has no number twice, and the receipt says what the helpers cost.
    #[test]
    fn a_plan_stands_under_the_conversation() {
        use serde_json::json;
        let mut s = Session::new("claude-opus-5-6", "high");
        let step = |t: &str, st: &str| json!({"text": t, "status": st});
        let call = |id: &str, name: &str, input: serde_json::Value| json!({"type": "assistant", "message": {"id": id, "role": "assistant", "content": [{"type": "tool_use", "id": id, "name": format!("mcp__tazuna_window__{name}"), "input": input}]}});
        let back = |id: &str| json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": id, "content": "ok"}]}});
        let text = |s: &Session, v: &View| rows_of(&frame(s, v, 100, 40).0).join("\n");
        let mut v = live_view();
        for (n, e) in [
            json!({"type": "harness_user", "text": "/build a parser"}),
            json!({"type": "system", "subtype": "init", "model": "claude-opus-5-6"}),
        ].iter().enumerate() {
            apply(&mut s, e.clone(), n as f64 * 1000.0);
        }
        assert!(!text(&s, &v).contains("ctrl-p"), "no plan, no row");
        for (n, e) in [
            call("p1", "plan", json!({"steps": ["the \u{1b}[31mbase", "tests", "docs"]})),
            json!({"type": "harness_plan", "steps": [step("the \u{1b}[31mbase", "todo"), step("tests", "todo"), step("docs", "todo")]}),
            back("p1"),
            json!({"type": "harness_plan", "steps": [step("the \u{1b}[31mbase", "done"), step("tests", "doing"), step("docs", "todo")]}),
            call("h1", "helper", json!({"description": "2: write the tests", "prompt": "…"})),
            json!({"type": "system", "subtype": "task_started", "task_type": "local_agent", "task_id": "h1", "tool_use_id": "h1", "description": "2: write the tests", "subagent_type": "worker"}),
        ].iter().enumerate() {
            apply(&mut s, e.clone(), 2000.0 + n as f64 * 1000.0);
        }
        let t = text(&s, &v);
        assert!(t.contains("plan   3 steps") && t.contains("worker: write the tests"), "{t}");
        let zen = text(&s, &View { design: Design::Zen, ..live_view() });
        assert!(zen.contains("planned  3 steps") && !zen.contains("0 done"), "{zen}");
        assert!(t.contains("◐ 1 of 3  tests") && t.contains("ctrl-p: the plan") && !t.contains("☐ docs"), "{t}");
        assert!(t.contains("write the tests") && !t.contains("2: write the tests"), "{t}");
        v.open.insert(PLAN_ROW);
        let t = text(&s, &v);
        for want in ["◐ 1 of 3", "ctrl-p: close", "☑ the", "◐ tests", "☐ docs"] {
            assert!(t.contains(want), "{want}\n{t}");
        }
        assert!(!t.contains('\u{1b}'), "no control characters of the model's");
        assert!(t.lines().any(|l| l.contains("◐ tests") && l.trim_end_matches([' ', '│']).ends_with("worker")), "who is at it: {t}");
        for e in [
            json!({"type": "harness_helped", "cost": 0.02, "plan": false, "model": "m", "via": "Mortera", "id": "h1"}),
            back("h1"),
            json!({"type": "harness_plan", "steps": [step("the base", "done"), step("tests", "done"), step("docs", "dropped")]}),
            json!({"type": "result", "subtype": "success", "duration_ms": 9_000, "total_cost_usd": 0.5}),
        ] {
            apply(&mut s, e, 9000.0);
        }
        let t = text(&s, &v);
        assert!(t.contains("☑ All 3 done") && t.contains("– docs"), "{t}");
        let t = text(&s, &View { expand_all: true, ..live_view() });
        assert!(t.contains("$0.02 of it by subagents, paid to Mortera"), "{t}");
        // what a call to the plan says, in few words
        let said = |i: serde_json::Value| plan_said(&i);
        assert_eq!([said(json!({"done": [1, 2], "doing": 3})), said(json!({"add": ["x"]})), said(json!({"dropped": [4]})), said(json!({}))], ["1, 2 done, at 3", "1 step more", "4 left out", "looked at the plan"]);
    }

    /// A recording that was listened to reads as its file and its length, never as raw JSON.
    #[test]
    fn a_heard_recording_says_which_and_how_long() {
        let mut s = Session::new("claude-opus-5-5", "high");
        s.cwd = "/w/game".into();
        let tool = |input: serde_json::Value, result: Option<&str>| Tool { id: "h".into(), name: crate::hear::TOOL.into(), input, result: result.map(String::from), error: false, started_ms: 0.0, done_ms: result.map(|_| 1.0), sub: None, at: None, tests: None, word: None, lines: None };
        let told = "Heard by GPT-6.3 Astra through SubRouter, $0.0002. It can mishear a detail; what is measured is exact.\nMeasured: 0.4 s, peak -3 dB, average -9 dB\n0 s: A rising tone.";
        assert_eq!(tool_summary(&tool(serde_json::json!({"path": "/w/game/sounds/jump.wav", "question": "x"}), Some(told)), &s), "sounds/jump.wav, 0.4 s");
        assert_eq!(tool_summary(&tool(serde_json::json!({"path": "sounds/jump.wav", "from": 2, "to": 4.5}), None), &s), "sounds/jump.wav 2 to 4.5 s");
        assert_eq!(tool_summary(&tool(serde_json::json!({"path": "a.wav", "from": 2}), Some("Not heard: there is no file a.wav")), &s), "a.wav from 2 s");
        assert_eq!(tool_summary(&tool(serde_json::json!({"path": "heard-2"}), Some("Measured: 0:07, silence")), &s), "the page's recording, 0:07");
        let zen = |s: &Session| { let v = crate::view(Design::Zen, true, 1.0); transcript(s, &v, Design::Zen.theme(), &zen::OPTS, 90).0.iter().map(|l| l.to_string().trim_end().to_string()).collect::<Vec<_>>().join("\n") };
        s.activity = Activity::Tool;
        s.blocks.push(Block::Tool(tool(serde_json::json!({"path": "sounds/coin.wav"}), None)));
        assert!(zen(&s).contains("hearing sounds/coin.wav") || zen(&s).contains("hearing  sounds/coin.wav"), "{}", zen(&s));
        s.blocks = vec![Block::Tool(tool(serde_json::json!({"path": "sounds/jump.wav"}), Some(told)))].into();
        assert!(zen(&s).contains("heard    sounds/jump.wav, 0.4 s"), "{}", zen(&s));
        // a picture that was looked at, likewise (see.rs)
        let see = |result: Option<&str>| Block::Tool(Tool { name: "see".into(), ..tool(serde_json::json!({"path": "/w/game/shots/a.png", "question": "x"}), result) });
        s.blocks = vec![see(None)].into();
        assert!(zen(&s).contains("looking at shots/a.png") || zen(&s).contains("looking at  shots/a.png"), "{}", zen(&s));
        s.blocks = vec![see(Some("Seen by M through X, free. It can miss a detail.\n\nA page."))].into();
        assert!(zen(&s).contains("seen     shots/a.png"), "{}", zen(&s));
    }

    #[test]
    fn on_a_phones_terminal_keys_and_sentences_are_whole() {
        let rows = vec![("Writing".to_string(), Tone::Head), (format!("  {:<16}{}", "shift-⏎, ctrl-j", "a new line, wherever the terminal does not pass shift on"), Tone::Pair), ("Nothing to read yet: Claude isn't signed in.".into(), Tone::Plain), ("12  a table's row keeps  its columns  and is cut".into(), Tone::Plain)];
        let n = rows.len();
        let p = ListPanel { title: "keys".into(), head: String::new(), rows, scroll: 0, links: vec![None; n], link_from: 0, hscroll: 0, details: vec![None; n], open: Default::default(), pending: false };
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(44, 20)).unwrap();
        t.draw(|f| drop(draw_list(f, &p, &DARK, 0.0, Rect::new(2, 1, 40, 18)))).unwrap();
        let drawn: Vec<String> = (0..20).map(|y| (0..44).map(|x| t.backend().buffer()[(x, y)].symbol().to_string()).collect::<String>().trim_matches([' ', '│']).to_string()).filter(|l| !l.is_empty()).collect();
        assert_eq!(drawn[1..drawn.len() - 1], ["Writing", "shift-⏎, ctrl-j a new line,", "wherever the", "terminal does not", "pass shift on", "Nothing to read yet: Claude isn't", "signed in.", "12  a table's row keeps  its column…"], "{drawn:#?}");
    }

    #[test]
    fn fetch_rows_show_a_title_link_and_scroll_sideways() {
        let tool = |result: &str, url: &str| Tool { id: "f".into(), name: "fetch".into(), input: serde_json::json!({"url": url}), result: Some(result.into()), error: false, started_ms: 0.0, done_ms: Some(1.0), sub: None, at: None, tests: None, word: None, lines: None };
        assert_eq!(fetch_label(&tool("[fetched https://x.com/a titled \"Crypto prices today\", HTTP 200: web content]\nbody", "https://x.com/a")), "Crypto prices today");
        assert_eq!(fetch_label(&tool("[fetched https://x.com/a · \"Crypto prices today\", HTTP 200: web content]\nbody", "https://x.com/a")), "Crypto prices today", "a recording from before 0.3.7");
        assert_eq!(fetch_label(&tool("[fetched https://x.com/a titled \"Prices\", HTTP 200 through Firecrawl, as the page is a PDF: web content]\nbody", "https://x.com/a")), "Prices (through Firecrawl)");
        assert_eq!(fetch_label(&tool("[fetched https://x.com/a, HTTP 200 through Firecrawl, as the page is a PDF: web content]\nbody", "https://x.com/a")), "x.com/a (through Firecrawl)");
        assert_eq!(fetch_label(&tool("[fetched https://api.coingecko.com/api/v3/global, HTTP 200: web content]\n{}", "https://api.coingecko.com/api/v3/global?x=1")), "api.coingecko.com/api/v3/global");
        let mut p = ListPanel { title: "fetch".into(), head: "  #   took     what".into(), rows: vec![(format!("{:>3}  {:>7}  {}  {}", 1, "0.5s", "✓", "Crypto prices today"), Tone::Plain)], scroll: 0,
            links: vec![Some("https://x.com/a".into())], link_from: 17, hscroll: 0, details: vec![None], open: Default::default(), pending: false };
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
        let mut out = (None, vec![], vec![], 0);
        term.draw(|f| { out = draw_list(f, &p, Design::Cockpit.theme(), 0.0, f.area()); }).unwrap();
        let (area, links, _, _) = out.clone();
        assert!(area.is_some() && links.len() == 1 && links[0].1 == "https://x.com/a");
        let r = links[0].0;
        assert_eq!(term.backend().buffer()[(r.x, r.y)].symbol(), "C", "the link starts at the title");
        p.hscroll = 10;
        term.draw(|f| { out = draw_list(f, &p, Design::Cockpit.theme(), 0.0, f.area()); }).unwrap();
        assert_eq!(out.1[0].0.x, r.x - 10, "scrolled sideways, the link moves with its text");
        // still reading (/usage): the first row turns
        let p = ListPanel { rows: vec![("reading your accounts…".into(), Tone::Plain)], links: vec![None], details: vec![None], hscroll: 0, pending: true, ..p };
        let shown = |t: &ratatui::Terminal<ratatui::backend::TestBackend>| t.backend().buffer().content().iter().map(|c| c.symbol()).collect::<String>();
        term.draw(|f| { draw_list(f, &p, Design::Cockpit.theme(), 0.0, f.area()); }).unwrap();
        assert!(shown(&term).contains("⠋ reading your accounts…"));
        term.draw(|f| { draw_list(f, &p, Design::Cockpit.theme(), 85.0, f.area()); }).unwrap();
        assert!(shown(&term).contains("⠙ reading your accounts…"), "the next frame");
    }

    #[test]
    fn the_diff_view_lists_files_and_long_notices_open() {
        let files = vec![Changed { path: "tazuna/examples/studio.rs".into(), added: 868, removed: 0, from: None, diff: None }, Changed { path: "src/a.rs".into(), added: 3, removed: 2, from: None, diff: None }];
        let p = DiffPanel { selected: 0, diff: vec!["+//! a line of code".into()], scroll: 0, show_gen: false, wrap: true };
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 20)).unwrap();
        let mut hits = vec![];
        term.draw(|f| { hits = draw_diff(f, &files, &p, Design::Cockpit.theme(), None, f.area(), false).0; }).unwrap();
        let text: String = term.backend().buffer().content().iter().map(|c| c.symbol()).collect();
        assert!(text.contains("tazuna/examples/studio.rs") && text.contains("+868") && text.contains("a line of code"), "split inline diff preview at 120 cols");
        assert_eq!(hits.len(), 2);
        // a notice of a few rows is whole; one past NOTICE_WHOLE is cut to its half and clickable, opened all of it
        let mut s = Session::new("", "medium");
        s.blocks.push(Block::Notice { text: "x".repeat(300), error: false, ended: false });
        let whole = transcript(&s, &live_view(), Design::Zen.theme(), &zen::OPTS, 80).0.iter().map(|l| l.to_string()).collect::<String>();
        assert!(!whole.contains("click to show") && whole.matches('x').count() == 300, "{whole}");
        s.blocks[0] = Block::Notice { text: "x".repeat(500), error: true, ended: false };
        let lines = |open: bool| block_lines(&s.blocks[0], 0, &s, &View { design: Design::Cockpit, expand_all: open, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None }, Design::Cockpit.theme(), &cockpit::OPTS, open, 400, &Whole::default()).iter().map(|(l, _)| l.to_string()).collect::<String>();
        assert!(lines(false).contains("click to show") && !lines(true).contains("click to show"));
    }

    #[test]
    fn the_cost_box_names_the_account_in_use_and_one_that_needs_you() {
        let th = Design::Cockpit.theme();
        let text = |l: &Line| l.spans.iter().map(|x| x.content.to_string()).collect::<String>();
        let mut s = Session::new("", "medium");
        s.limits = Some((47.0, 65.0));
        s.credits = vec![("SubRouter".into(), Some("$5.00 left".into()), false), ("Mistral".into(), None, false)];
        let (a, b) = account_rows(&s, th);
        assert!(text(&a).starts_with("Claude 5h 47%") && text(&b).is_empty(), "on Claude: its plan, nothing else needs you");
        (s.provider, s.price_m) = (Some("Qwen Cloud Token Plan".into()), Some((0.0, 0.0, 0.0)));
        (s.credits[0].1, s.credits[0].2) = (Some("$0.22 left".into()), true);
        let (a, b) = account_rows(&s, th);
        assert_eq!((text(&a).as_str(), text(&b).as_str()), ("Qwen Cloud Token Plan plan", "SubRouter $0.22 left"), "a plan, and a low balance elsewhere");
        s.provider = Some("SubRouter".into());
        assert_eq!(text(&account_rows(&s, th).0), "SubRouter $0.22 left");
        (s.provider, s.limits) = (Some("Mistral".into()), Some((92.0, 65.0)));
        let (a, b) = account_rows(&s, th);
        assert!(text(&a) == "Mistral no balance it reports" && text(&b).starts_with("Claude 5h 92%"), "Claude's plan nearly used shows on another model");
    }

    #[test]
    fn a_question_shows_its_call_whole() {
        let (tool, note, call, more) = asking_parts("Bash: echo one; vm_stat | head -12; sysctl vm.swapusage  (always = this command)", 40);
        assert_eq!((tool.as_str(), note, more), ("Bash", vec![], false), "\"always = this command\" is no reason (design review 14)");
        assert_eq!(call.join(" "), "echo one; vm_stat | head -12; sysctl vm.swapusage", "nothing cut at 40 columns: {call:?}");
        let long = format!("bash: {}  (once only: the agent is answering a chat's question)", "word ".repeat(200));
        let (_, note, call, more) = asking_parts(&long, 40);
        assert!(call.len() == ASK_ROWS && more && note[0].starts_with("the agent is answering"), "{note:?}");
        let rows = asking_rows(&long, Design::Cockpit.theme(), 40, false, false, (0, ""));
        assert_eq!(rows.len(), 1 + note.len() + ASK_ROWS + 1 + 1, "what asks, its note under it, the call, that it goes on, the answers");
        assert!(!rows.last().unwrap().spans.iter().any(|s| s.content.contains("always")), "once only: no always");
        // what is typed while it waits stays in the box under it, and the answers wait for an empty box (design review 13)
        let v = View { asking: Some(long.clone()), input: "explain closures".into(), cursor: 16, ..live_view() };
        let rows: Vec<String> = composer_rows(&v, Design::Cockpit.theme(), "›", "", 40).iter().map(|l| l.spans.iter().map(|s| s.content.to_string()).collect()).collect();
        assert!(rows.iter().any(|r| r.contains("answer with an empty box")) && rows.last().unwrap().contains("explain closures"), "{rows:#?}");
        assert_eq!(composer_height(&v, 42) as usize, rows.len() + 2, "the box holds the question and the draft");
        // auto's reason wraps whole at any width: it was cut at the edge at 100 columns (design review 13)
        let q = "bash: git push --force origin main  (once only, destructive: git push --force: rewrites the remote's history)";
        for outer in [100u16, 80, 60] {
            let v = View { asking: Some(q.into()), ..live_view() };
            let rows = asking_rows(q, Design::Cockpit.theme(), outer - 2, false, false, (0, ""));
            let text: Vec<String> = rows.iter().map(|l| l.spans.iter().map(|s| s.content.to_string()).collect()).collect();
            assert!(text.iter().all(|t| t.width() < (outer - 2) as usize), "{outer}: {text:#?}");
            assert!(text.join(" ").split_whitespace().collect::<Vec<_>>().join(" ").contains("git push --force rewrites the remote's history"), "{outer}: {text:#?}");
            assert_eq!(composer_height(&v, outer) as usize, rows.len() + 2, "{outer}: the box holds every row");
        }
        // design review 14: the question alone on its row, the reason as a sentence, "y allow   n decline"
        let text = |q: &str| asking_rows(q, Design::Cockpit.theme(), 98, false, false, (0, "")).iter().map(|l| l.spans.iter().map(|s| s.content.to_string()).collect::<String>()).collect::<Vec<_>>();
        assert_eq!(text(q), [" ? Allow this command?", "   git push --force rewrites the remote's history", "   git push --force origin main", "   y allow   n decline"]);
        assert_eq!(text("Edit: src/main.rs  (always = this tool)"), [" ? Allow this edit?", "   src/main.rs", "   y allow   a allow for this session   n decline"]);
        assert_eq!(text("WebFetch: https://x.dev  (always = this tool)")[0], " ? Allow WebFetch?");
        // the own loop's tools carry their reason in the name (engine.rs): said once, under the question
        assert_eq!(text("edit (outside the project): /etc/hosts  (once only: outside the project)"), [" ? Allow this edit?", "   outside the project", "   /etc/hosts", "   y allow   n decline"]);
        assert_eq!(text("bash (written as text by the model): ls  (once only: the model wrote this call as text)")[..2], [" ? Allow this command?", "   the model wrote this call as text"]);
        // a draft in the box: "answer with an empty box" beside the answers where it fits, else on its own row, never cut
        let q2 = "bash: ls -la  (always = this command)";
        for (outer, alone) in [(100u16, false), (80, false), (60, true)] {
            let v = View { asking: Some(q2.into()), input: "and then".into(), cursor: 8, ..live_view() };
            let rows: Vec<String> = composer_rows(&v, Design::Cockpit.theme(), "›", "", outer - 2).iter().map(|l| l.spans.iter().map(|s| s.content.to_string()).collect()).collect();
            let keys = rows.iter().position(|r| r.contains("y allow")).unwrap();
            assert!(rows.iter().all(|r| r.width() <= (outer - 2) as usize) && rows[keys + usize::from(alone)].ends_with("answer with an empty box"), "{outer}: {rows:#?}");
            assert_eq!(composer_height(&v, outer) as usize, rows.len() + 2, "{outer}: the box holds every row");
            // zen, its status beside the box: whole there too
            let mut idle = Session::new("", "medium");
            idle.activity = Activity::Ready;
            let screen = rows_of(&frame(&idle, &View { design: Design::Zen, ..v }, outer, 24).0).join("\n");
            assert!(screen.contains("answer with an empty box") && screen.contains("n decline"), "zen {outer}: {screen}");
        }
        assert_eq!((reason("once only, auto asks: dd: a disk or system tool"), reason("once only · auto asks: rm outside the project: /x"), reason("once only: outside the project")),
            ("dd is a disk or system tool".into(), "rm outside the project: /x".into(), "outside the project".into()));
    }

    #[test]
    fn an_update_says_each_version_on_its_own_line() {
        let th = Design::Cockpit.theme();
        let text = |n: &crate::versions::News| news_lines(n, th).iter().map(|(l, _)| l.spans.iter().map(|x| x.content.to_string()).collect::<String>()).collect::<Vec<_>>();
        let items = |k: usize| (0..k).map(|i| (format!("0.1.{}", 199 - i), format!("change {i}"))).collect();
        let five = text(&crate::versions::News { from: "0.1.194".into(), to: "0.1.199".into(), items: items(5) });
        assert_eq!(five, ["↑ updated to 0.1.199  from 0.1.194, 5 versions", "  0.1.199  change 0", "  0.1.198  change 1", "  0.1.197  change 2",
            "  and 2 more: /changelog has them all"]);
        let one = text(&crate::versions::News { from: "0.1.198".into(), to: "0.1.199".into(), items: items(1) });
        assert_eq!(one, ["↑ updated to 0.1.199  from 0.1.198", "  0.1.199  change 0", "  /changelog has every note"]);
    }

    #[test]
    fn a_fade_runs_straight_from_the_background_to_the_colour() {
        // tachyonfx blends in HSL by default: the accent coming up from the warm background passed through magenta (design
        // review 10). Half-way, every channel must lie between the two ends.
        let (d, area) = (Design::Zen, Rect::new(0, 0, 2, 1));
        let th = d.theme();
        let mut buf = ratatui::buffer::Buffer::empty(area);
        buf[(0, 0)].set_symbol("x").set_fg(th.accent);
        let mut e = boot_fx(d);
        e.process(std::time::Duration::from_millis(60).into(), &mut buf, area);
        let (Color::Rgb(r, g, b), Color::Rgb(r0, g0, b0), Color::Rgb(r1, g1, b1)) = (buf[(0, 0)].fg, th.bg, th.accent) else { panic!("rgb") };
        let between = |v: u8, a: u8, z: u8| (a.min(z)..=a.max(z)).contains(&v);
        assert!(between(r, r0, r1) && between(g, g0, g1) && between(b, b0, b1) && (r, g, b) != (r1, g1, b1), "{r},{g},{b}");
    }

    #[test]
    fn a_modal_fades_what_is_behind_it() {
        let s = Session::new("", "medium");
        let mut v = View { design: Design::Cockpit, expand_all: false, scroll: 0, clock_ms: 0.0, speed: 1.0, paused: false, live: true, input: String::new(), cursor: 0, select: None, asking: None, mode: "auto".into(), hints: Vec::new(), menu: Vec::new(), menu_sel: 0, bg_running: 0, running: vec![], tasks: None, rewind: None, models: None, vim: "", open: Default::default(), hover: None, since_ms: 0.0, sessions: None, toast: None, changed: vec![], diff: None, mouse: None, over: None, list: None, hover_call: None, login: None, phone: None, sync: None, asks_here: None, questions: None, cold: Default::default(), confirm: false, ask_risky: false, cant_run: None, ask_by: String::new(), ask_more: 0, last_here: None };
        let th = Design::Cockpit.theme();
        let cell = |v: &View| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
            term.draw(|f| { draw(f, &s, v); }).unwrap();
            let b = term.backend().buffer();
            (b[(3, 0)].fg, b[(60, 20)].symbol().to_string())
        };
        assert_ne!(cell(&v).0, th.border, "the header in its own colours without a modal");
        v.list = Some(ListPanel { title: "model calls".into(), head: "#".into(), rows: vec![("1".into(), Tone::Plain)], scroll: 0, links: vec![], link_from: 0, hscroll: 0, details: vec![], open: Default::default(), pending: false });
        let (fg, _) = cell(&v);
        assert_eq!(fg, th.border, "behind a modal everything takes the border colour");
        // the start screen's mark is there whole, and not at all under a list that lies over half of it
        let mut s = Session::new("", "medium");
        apply(&mut s, serde_json::json!({"type": "harness_route", "lane": "small", "model": "claude-sonnet-5-5", "effort": "medium", "reason": "tiny repo, 3 tracked files", "profile": "lean"}), 0.0);
        let marks = |list: Option<ListPanel>| {
            let v = View { design: Design::Zen, list, ..live_view() };
            let (b, _) = frame(&s, &v, 110, 34);
            rows_of(&b).iter().filter(|r| r.contains("▄▄")).count()
        };
        let short = || Some(ListPanel { title: "usage".into(), head: String::new(), rows: vec![("nothing to read yet".into(), Tone::Plain); 2], scroll: 0, links: vec![], link_from: 0, hscroll: 0, details: vec![], open: Default::default(), pending: false });
        assert!(marks(None) > 0 && marks(short()) == 0, "{} {}", marks(None), marks(short()));
    }

    #[test]
    fn a_list_hides_the_transcript_under_it() {
        // review 16 saw transcript words inside /keys' blank cells in an emulated terminal: the frame itself has none
        let mut s = Session::new("", "medium");
        for i in 0..40 {
            s.blocks.push(Block::Text { text: format!("under{i} {}", "behindbehind ".repeat(8)), live: false });
        }
        let mut v = View { design: Design::Zen, ..live_view() };
        v.list = Some(ListPanel { title: "keys".into(), head: String::new(), rows: (0..20).map(|i| (format!("  k{i}   short"), Tone::Plain)).collect(), scroll: 0, links: vec![], link_from: 0, hscroll: 0, details: vec![], open: Default::default(), pending: false });
        let (b, _) = frame(&s, &v, 110, 34);
        let rows = rows_of(&b);
        let inside: Vec<&String> = rows.iter().filter(|r| r.contains("short")).collect();
        assert!(!inside.is_empty() && inside.iter().all(|r| !r.contains("behind")), "{}", rows.join("\n"));
    }

    #[test]
    fn files_git_misses_get_the_tools_own_diff() {
        let mut s = Session::new("", "medium");
        s.cwd = "/repo".into();
        let tool = |id: &str, name: &str, input: serde_json::Value, error: bool| Block::Tool(Tool { id: id.into(), name: name.into(), input, result: Some("ok".into()), error, started_ms: 0.0, done_ms: Some(10.0), sub: None, at: None, tests: None, word: None, lines: None });
        s.blocks.push(tool("a", "Edit", serde_json::json!({"file_path": "/repo/src/a.ts", "old_string": "let x = 1;", "new_string": "let x = 2;\nlet y = 3;"}), false));
        s.blocks.push(tool("b", "Write", serde_json::json!({"file_path": "/tmp/notes.md", "content": "one\ntwo"}), false));
        s.blocks.push(tool("c", "Edit", serde_json::json!({"file_path": "/repo/src/b.ts", "old_string": "x", "new_string": "y"}), true));
        s.blocks.push(tool("d", "Edit", serde_json::json!({"file_path": "/repo/src/git.ts", "old_string": "x", "new_string": "y"}), false));
        let got = written_by_tools(&s, &["src/git.ts".to_string()]);
        let paths: Vec<&str> = got.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(paths, ["src/a.ts", "/tmp/notes.md"], "git's files and failed edits left out; repo paths relative");
        assert_eq!((got[0].added, got[0].removed), (2, 1));
        let d = got[0].diff.as_ref().unwrap();
        assert!(d.contains(&"-let x = 1;".to_string()) && d.contains(&"+let y = 3;".to_string()), "{d:?}");
        assert_eq!((got[1].added, got[1].removed), (2, 0));
    }

    #[test]
    fn a_long_prompt_opens_in_full() {
        let th = Design::Cockpit.theme();
        let p = (1..=20).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n\n");
        let text = |open| prompt_lines(&p, th, open, 80, true).iter().map(|(l, _)| l.to_string()).collect::<Vec<_>>().join("\n");
        let closed = text(false);
        // the end stays on show: the question often stands under what was pasted
        assert!(closed.contains("more lines, click to show") && closed.contains("line 20") && !closed.contains("line 12"), "{closed}");
        let opened = text(true);
        assert!(opened.contains("line 20") && !opened.contains("more lines"), "{opened}");
        let replay = prompt_lines(&p, th, false, 80, false).iter().map(|(l, _)| l.to_string()).collect::<String>();
        assert!(replay.contains("e to expand") && !replay.contains("click to show"), "{replay}");
    }

    /// A terminal as far as `Tty::draw` and `clear` drive one: moves, SGR, erase and text.
    struct Vt {
        w: usize,
        cells: Vec<(String, Color, Color, Color, Modifier)>,
        at: (usize, usize),
        pen: (Color, Color, Color, Modifier),
        /// the scrolling region's rows (ESC[t;b r)
        margins: (usize, usize),
    }

    impl Vt {
        fn new(w: usize, h: usize) -> Vt {
            Vt { w, cells: vec![(" ".into(), Color::Reset, Color::Reset, Color::Reset, Modifier::empty()); w * h], at: (0, 0), pen: (Color::Reset, Color::Reset, Color::Reset, Modifier::empty()), margins: (0, h - 1) }
        }
        /// The region moved `k` rows; the rows it opens blank, in the background in use (as xterm's).
        fn scroll(&mut self, k: usize, up: bool) {
            let (top, bottom) = self.margins;
            let blank = (" ".to_string(), Color::Reset, self.pen.1, Color::Reset, Modifier::empty());
            let rows: Vec<Vec<_>> = (top..=bottom).map(|r| self.cells[r * self.w..(r + 1) * self.w].to_vec()).collect();
            for r in top..=bottom {
                let from = if up { r + k } else { r.wrapping_sub(k) };
                let row = if (top..=bottom).contains(&from) { rows[from - top].clone() } else { vec![blank.clone(); self.w] };
                self.cells[r * self.w..(r + 1) * self.w].clone_from_slice(&row);
            }
        }

        fn feed(&mut self, b: &[u8]) {
            let t = std::str::from_utf8(b).unwrap();
            let mut it = t.chars().peekable();
            while let Some(c) = it.next() {
                // a line feed moves down a row, and on the region's last moves the region up
                if c == '\n' {
                    if self.at.1 == self.margins.1 { self.scroll(1, true) } else { self.at.1 += 1 }
                    continue;
                }
                if c != '\x1b' {
                    let cw = c.width().unwrap_or(0);
                    let (x, y) = self.at;
                    let (fg, bg, ul, m) = self.pen;
                    // over half of a wide character: its other half goes blank, as terminals do
                    let row = y * self.w;
                    if self.cells[row + x].0.is_empty() && x > 0 {
                        self.cells[row + x - 1].0 = " ".into();
                    }
                    if self.cells[row + x].0.width() > 1 && x + 1 < self.w {
                        self.cells[row + x + 1].0 = " ".into();
                    }
                    // the column a wide one also covers, the left half of another: that one's right half goes blank too
                    for k in 1..cw {
                        if x + k + 1 < self.w && self.cells[row + x + k].0.width() > 1 {
                            self.cells[row + x + k + 1].0 = " ".into();
                        }
                    }
                    self.cells[row + x] = (c.to_string(), fg, bg, ul, m);
                    // the column a wide character also covers: blank, as a terminal shows it
                    for k in 1..cw {
                        if x + k < self.w {
                            self.cells[y * self.w + x + k] = (String::new(), fg, bg, ul, m);
                        }
                    }
                    self.at.0 = (x + cw).min(self.w - 1);
                    continue;
                }
                // a reverse index: up a row, and on the region's first the region down
                if it.peek() == Some(&'M') {
                    it.next();
                    if self.at.1 == self.margins.0 { self.scroll(1, false) } else { self.at.1 -= 1 }
                    continue;
                }
                assert_eq!(it.next(), Some('['), "only CSI");
                let mut params = String::new();
                let fin = loop {
                    let c = it.next().unwrap();
                    if c.is_ascii_digit() || c == ';' || c == '?' { params.push(c) } else { break c }
                };
                let n: Vec<u16> = params.split(';').filter(|p| !p.is_empty()).map(|p| p.parse().unwrap()).collect();
                match fin {
                    'H' => self.at = (n[1] as usize - 1, n[0] as usize - 1),
                    'C' => self.at.0 = (self.at.0 + n.first().copied().unwrap_or(1) as usize).min(self.w - 1),
                    'r' => {
                        let h = self.cells.len() / self.w;
                        self.margins = if n.is_empty() { (0, h - 1) } else { (n[0] as usize - 1, n[1] as usize - 1) };
                        self.at = (0, 0);
                    }

                    'J' => {
                        let bg = self.pen.1;
                        self.cells.iter_mut().for_each(|c| *c = (" ".into(), Color::Reset, bg, Color::Reset, Modifier::empty()));
                    }
                    'm' => {
                        let mut i = 0;
                        let n = if n.is_empty() { vec![0] } else { n };
                        while i < n.len() {
                            let colour = |i: &mut usize| match n[*i + 1] {
                                5 => { *i += 2; Color::Indexed(n[*i] as u8) }
                                _ => { *i += 4; Color::Rgb(n[*i - 2] as u8, n[*i - 1] as u8, n[*i] as u8) }
                            };
                            let m = &mut self.pen.3;
                            match n[i] {
                                0 => self.pen = (Color::Reset, Color::Reset, Color::Reset, Modifier::empty()),
                                1 => *m |= Modifier::BOLD, 2 => *m |= Modifier::DIM, 3 => *m |= Modifier::ITALIC, 4 => *m |= Modifier::UNDERLINED,
                                5 => *m |= Modifier::SLOW_BLINK, 6 => *m |= Modifier::RAPID_BLINK, 7 => *m |= Modifier::REVERSED,
                                8 => *m |= Modifier::HIDDEN, 9 => *m |= Modifier::CROSSED_OUT,
                                38 => self.pen.0 = colour(&mut i), 48 => self.pen.1 = colour(&mut i), 58 => self.pen.2 = colour(&mut i),
                                39 => self.pen.0 = Color::Reset, 49 => self.pen.1 = Color::Reset, 59 => self.pen.2 = Color::Reset,
                                22 => m.remove(Modifier::BOLD | Modifier::DIM), 23 => m.remove(Modifier::ITALIC),
                                24 => m.remove(Modifier::UNDERLINED), 25 => m.remove(Modifier::SLOW_BLINK | Modifier::RAPID_BLINK),
                                27 => m.remove(Modifier::REVERSED), 28 => m.remove(Modifier::HIDDEN), 29 => m.remove(Modifier::CROSSED_OUT),
                                x => panic!("SGR {x} not modelled"),
                            }
                            i += 1;
                        }
                    }
                    f => panic!("CSI {f} not modelled"),
                }
            }
        }
    }

    #[test]
    fn a_frame_drawn_here_shows_what_the_buffer_holds() {
        use ratatui::backend::Backend;
        let (w, h) = (12u16, 9u16);
        let area = Rect::new(0, 0, w, h);
        // ratatui's own crossterm backend beside it, on the same frames: what the terminal shows must not differ
        let mut tty = Tty::new(Vec::<u8>::new());
        let mut theirs = ratatui::backend::CrosstermBackend::new(Vec::<u8>::new());
        let (mut vt, mut was) = (Vt::new(w as usize, h as usize), Vt::new(w as usize, h as usize));
        use ratatui::buffer::Buffer;
        let mut prev = Buffer::empty(area);
        let (mut seed, mut sent_bytes, mut skipped, mut scrolled) = (11u64, 0, 0, 0);
        let mut rnd = |n: u64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) % n };
        let colours = [Color::Reset, Color::Indexed(233), Color::Indexed(247), Color::Rgb(10, 20, 30), Color::Red, Color::White];
        let mods = [Modifier::empty(), Modifier::BOLD, Modifier::DIM, Modifier::REVERSED, Modifier::UNDERLINED, Modifier::BOLD | Modifier::ITALIC, Modifier::CROSSED_OUT];
        for frame in 0..4000 {
            let mut next = prev.clone();
            // a band of rows moved up or down, as a transcript scrolls: the rows it opens hold new text
            if rnd(4) == 0 {
                let (top, k) = (rnd(3) as u16, 1 + rnd(3) as u16);
                let bottom = (top + 4 + rnd(4) as u16).min(h - 1);
                let up = rnd(3) != 0;
                for y in top..=bottom {
                    let from = if up { y + k } else { y.wrapping_sub(k) };
                    for x in 0..w {
                        next[(x, y)] = if (top..=bottom).contains(&from) { prev[(x, from)].clone() } else { ratatui::buffer::Cell::new(["x", " ", "漢", "y"][rnd(4) as usize]) };
                    }
                }
            }
            for _ in 0..rnd(10) {
                let (x, y) = (rnd(w as u64) as u16, rnd(h as u64) as u16);
                let style = Style::new().fg(colours[rnd(6) as usize]).bg(colours[rnd(3) as usize]).add_modifier(mods[rnd(7) as usize]);
                // mostly the fade: the same spaces in another text colour
                let text = ["  ", " ", "a", "b ", "漢", "  "][rnd(6) as usize];
                let style = if text.trim().is_empty() && rnd(2) == 0 { next[(x, y)].style().fg(colours[rnd(6) as usize]) } else { style };
                next.set_string(x, y, text, style);
            }
            if frame % 700 == 0 {
                // `clear`, at this frame's size (`size` is the terminal running the tests)
                tty.inner.clear().unwrap();
                tty.blank_at(ratatui::layout::Size::new(w, h));
                theirs.clear().unwrap();
                prev = Buffer::empty(area);
            }
            let diff = prev.diff(&next);
            theirs.draw(diff.clone().into_iter()).unwrap();
            tty.draw(diff.into_iter()).unwrap();
            let (out, old) = (std::mem::take(tty.inner.writer_mut()), std::mem::take(theirs.writer_mut()));
            scrolled += usize::from(out.windows(3).any(|b| b == b"\x1b[r"));
            (sent_bytes, skipped) = (sent_bytes + out.len(), skipped + old.len());
            vt.feed(&out);
            was.feed(&old);
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) as usize;
                    let ((sym, fg, bg, ul, m), (sym0, fg0, bg0, ul0, m0)) = (&vt.cells[i], &was.cells[i]);
                    let row = |v: &Vt| v.cells[(y * w) as usize..((y + 1) * w) as usize].iter().map(|c| if c.0.is_empty() { "_".to_string() } else { c.0.clone() }).collect::<String>();
                    let at = format!("frame {frame} at {x},{y}: {:?} against ratatui's {:?}\n ours   |{}|\n theirs |{}|\n prev   |{}|\n sent {:?}", vt.cells[i], was.cells[i], row(&vt), row(&was),
                        (0..w).map(|x| prev[(x, y)].symbol().to_string()).collect::<String>(), String::from_utf8_lossy(&out));
                    assert_eq!((sym, bg, m), (sym0, bg0, m0), "{at}");
                    if sym != " " || space_shows(*m) {
                        assert_eq!((fg, ul), (fg0, ul0), "{at}");
                    }
                }
            }
            prev = next;
        }
        assert!(sent_bytes < skipped, "fewer bytes: {sent_bytes} against {skipped}");
        assert!(scrolled > 100, "the terminal moved rows {scrolled} times");
    }

    /// What a long reply costs to lay out, as the whole of it is for each frame while it streams:
    /// `cargo test --release markdown_time -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn markdown_time() {
        let part = "| Service | Owner | Notes |\n|---|---|---:|\n| api-gateway | Platform | Rate limits moved to the edge; the old `X-RateLimit` header stays until March |\n| billing-worker | Payments | Retries are idempotent since the ledger change |\n\n1. Read the config\n   - from `~/.config/app.toml` first, and when it is missing from the environment\n     - `APP_PORT`\n2. Start the server\n\n```rust\nfn main() { println!(\"{}\", 1); }\nlet x = vec![1, 2, 3];\n```\n\n> a quote that says something\n\nA paragraph with **bold**, `code`, [a link](https://example.com/a) and *more* words that wrap over the edge of the screen. A paragraph with **bold**, `code`, [a link](https://example.com/a) and *more* words that wrap over the edge of the screen.\n\n";
        for (name, text) in [("mixed", part.repeat(12)), ("prose", "Plain words that go on for a while, with a `name` here and there, and then some more of them to fill the row.\n\n".repeat(90)), ("table", format!("| a | b | c |\n|---|---|---|\n{}", "| one word | two words here | `three` of them |\n".repeat(200)))] {
            let mut ms: Vec<f64> = (0..60).map(|_| { let t = std::time::Instant::now(); std::hint::black_box(markdown(&text, Design::Zen.theme(), 110)); t.elapsed().as_secs_f64() * 1e6 }).collect();
            ms.sort_by(f64::total_cmp);
            println!("{name}: {} characters, {:.0} µs", text.len(), ms[30]);
        }
    }

    /// The time a streamed reply's frames take to draw, with rows moved by the terminal and without, alternating:
    /// `cargo test --release draw_time -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn draw_time() {
        use ratatui::backend::Backend;
        use ratatui::buffer::Buffer;
        let (w, h) = (120u16, 40u16);
        let area = Rect::new(0, 0, w, h);
        // a transcript in rows 2..36 that a reply streams into: a few characters a frame, the newest fading in, a new line
        // every 12 frames, the view following it
        let frames: Vec<Buffer> = {
            let (mut lines, mut out) = (vec![String::new()], Vec::new());
            for f in 0..3000usize {
                if f % 12 == 11 {
                    lines.push(String::new());
                }
                lines.last_mut().unwrap().push_str(&format!("w{} ", f % 97));
                let mut b = Buffer::empty(area);
                b.set_style(area, Style::new().bg(Color::Indexed(233)));
                let shown = &lines[lines.len().saturating_sub(34)..];
                for (r, l) in shown.iter().enumerate() {
                    let fade = if r + 1 == shown.len() { Color::Indexed(240 + (f % 12) as u8) } else { Color::Indexed(254) };
                    b.set_string(2, 2 + r as u16, &l[..l.len().min(110)], Style::new().fg(fade).bg(Color::Indexed(233)));
                }
                b.set_string(2, 38, format!("working {}s", f / 30), Style::new().fg(Color::Indexed(110)));
                out.push(b);
            }
            out
        };
        let mut time = [std::time::Duration::ZERO; 2];
        let mut bytes = [0usize; 2];
        for round in 0..6 {
            let on = round % 2 == 1;
            let mut tty = Tty::new(Vec::<u8>::new());
            tty.scroll = on;
            let mut prev = Buffer::empty(area);
            let t = std::time::Instant::now();
            for b in &frames {
                tty.draw(prev.diff(b).into_iter()).unwrap();
                bytes[on as usize] += std::mem::take(tty.inner.writer_mut()).len();
                prev = b.clone();
            }
            time[on as usize] += t.elapsed();
        }
        println!("without moves: {:?} {} bytes; with: {:?} {} bytes (3 rounds each, {} frames)", time[0], bytes[0] / 3, time[1], bytes[1] / 3, frames.len());
    }

    #[test]
    fn a_pasted_megabyte_folds_to_rows() {
        let th = Design::Cockpit.theme();
        // one line of 1.1 million characters, as a paste with no newlines
        let p: String = (0..100_000).map(|i| format!("word{i:06} ")).collect();
        let closed = prompt_lines(&p, th, false, 80, true);
        assert_eq!(closed.len(), PROMPT_ROWS + 1, "the rows and the hint");
        let hint = closed.last().unwrap().0.to_string();
        assert!(hint.contains("1.10M more characters, click to show"), "{hint}");
        // drawn as the transcript wraps them: each row stays one row, the words whole
        assert!(closed.iter().all(|(l, c)| wrap(l.clone(), 80, c).len() == 1), "rows fit");
        let text: String = closed[..PROMPT_ROWS].iter().map(|(l, _)| l.to_string().replacen(BAR, "", 1)).collect();
        assert!(p.starts_with(text.trim_end()) && text.split_whitespace().all(|w| w.len() == 10), "{text}");
        // a message of a few long lines is cut where its rows run out, and lines past the eighth are counted as before
        let paras = vec!["a few words more ".repeat(20); 8].join("\n");
        assert!(prompt_lines(&paras, th, false, 80, true).last().unwrap().0.to_string().contains("more characters"));
        let short: String = (1..=12).map(|i| format!("line {i}\n")).collect();
        let folded = prompt_lines(&short, th, false, 80, true);
        let row = |i: usize| folded[i].0.to_string();
        assert!(folded.len() == PROMPT_LINES + 1 && row(PROMPT_LINES - PROMPT_END).contains("4 more lines, click"), "{folded:?}");
        assert!(row(0).ends_with("line 1") && row(PROMPT_LINES).ends_with("line 12"), "{folded:?}");
        assert_eq!(prompt_lines(&p, th, true, 80, true).len(), 1, "opened: the line whole, for the transcript to wrap");
        let nine: String = (1..=9).map(|i| format!("line {i}\n")).collect();
        assert!(prompt_lines(&nine, th, false, 80, true)[PROMPT_LINES - PROMPT_END].0.to_string().contains("… 1 more line, click"));
    }

    /// Review 42: a long message's end shows under its fold, cut where it is long itself; a pasted image shows by its name.
    #[test]
    fn a_folded_message_shows_its_end_and_images_by_name() {
        let th = Design::Zen.theme();
        let text = |p: &str| prompt_lines(p, th, false, 60, true).iter().map(|(l, _)| l.to_string()).collect::<Vec<_>>();
        let log: String = (1..=100).map(|i| format!("line {i}\n")).collect();
        let t = text(&format!("{log}why did it fail?"));
        assert_eq!((t.len(), t[7].as_str(), t[8].as_str()), (PROMPT_LINES + 1, "▎ line 100", "▎ why did it fail?"), "{t:?}");
        assert!(t[6].contains("93 more lines"), "{t:?}");
        let t = text(&format!("{log}{}", "and a question that goes on ".repeat(12)));
        assert!(t.last().unwrap().ends_with('…') && t.iter().all(|r| r.width() <= 60), "{t:?}");
        let t = text("look at @/tmp/tazuna-images-42/image-2-1280x800.png here");
        assert_eq!(t, ["▎ look at image-2-1280x800.png here"]);
    }

    /// A chat named by its ID (chats.rs): its title in the box and in the message, one line under it for what went along, and an
    /// ID no chat has is said.
    #[test]
    fn a_named_chat_stands_by_its_title() {
        crate::chats::know("ui7k2", "Fix the `retry` loop");
        crate::chats::learn(std::path::Path::new("/nonexistent"), &["ui9q3".into()], std::path::Path::new("/nonexistent"));
        for design in [Design::Cockpit, Design::Zen] {
            let s = Session::new("", "medium");
            let shot = |s: &Session, input: &str, cursor: usize| rows_of(&frame(s, &View { design, cursor, input: input.into(), ..live_view() }, 100, 24).0).join("\n");
            let t = shot(&s, "do it as in chat ui7k2 please", 0);
            assert!(t.contains("do it as in chat “Fix the 'retry' loop” please") && !t.contains("ui7k2") && !t.contains("on this computer"), "{t}");
            let t = shot(&s, "do it as in chat ui9q3", 0);
            assert!(t.contains("no chat ui9q3 on this computer"), "{t}");
            assert!(!shot(&s, "why ui9q3?", 0).contains("on this computer"), "alone it may be anything");
            let mut s = Session::new("", "medium");
            s.apply(&serde_json::json!({"type": "harness_user", "text": "as in chat ui7k2 and chat ui8m4"}), 0.0);
            let chat = |h: &str, t: &str| serde_json::json!({"handle": h, "id": h, "title": t, "messages": 2});
            s.apply(&serde_json::json!({"type": "harness_earlier", "id": "a", "title": "x", "text": "y".repeat(4000), "chats": [chat("ui7k2", "Fix the `retry` loop"), chat("ui8m4", "A title that is so long that nobody would read all of it here")]}), 1.0);
            let t = shot(&s, "", 0);
            assert!(t.contains("as in chat “Fix the 'retry' loop” and chat “A title that is so long that nobody…”") && t.contains("↳ with a summary of those 2 chats  about 1.0k tokens sent, click to show") && !t.contains("yyyy"), "{t}");
        }
    }

    /// Review 42: a tab takes its columns, an image one name, both one step for the cursor; what doesn't fit is counted.
    #[test]
    fn the_box_shows_tabs_images_and_what_it_hides() {
        let s = Session::new("", "medium");
        let img = "/tmp/tazuna-images-42/image-1-1280x800.png";
        for design in [Design::Cockpit, Design::Zen] {
            let shot = |input: String, cursor: usize, vim: &'static str| rows_of(&frame(&s, &View { design, cursor, input, vim, ..live_view() }, 100, 24).0).join("\n");
            let t = shot("if x {\n\treturn\n}".into(), 0, "");
            assert!(t.contains("    return"), "{t}");
            let t = shot(format!("see @{img} now"), 0, "");
            assert!(t.contains("see image-1-1280x800.png now") && !t.contains("tazuna-images"), "{t}");
            let long = (1..=40).map(|i| format!("row {i}")).collect::<Vec<_>>().join("\n");
            let t = shot(long.clone(), long.len(), "");
            assert!(t.contains("↑ 34 lines   ctrl-g opens your editor") && !t.contains('↓'), "{t}");
            let t = shot(long.clone(), 0, "");
            assert!(t.contains("↓ 34 lines"), "{t}");
            assert!(!shot("one\ntwo".into(), 0, "").contains("ctrl-g opens"), "all of it on show: nothing said");
            // vim: its mode stands with the permission mode, and NORMAL's cursor is on the letter
            let t = shot("one two".into(), 4, "NORMAL");
            assert!(t.contains("one two") && t.contains("NORMAL") && !t.contains('▍'), "{t}");
            let t = shot("one two".into(), 4, "INSERT");
            assert!(t.contains("one ▍two") && t.contains("INSERT"), "{t}");
        }
        // the block is the letter reversed, and a blank one where there is none (an empty line, the empty box)
        let blocks = |input: &str, cursor: usize| {
            let b = frame(&s, &View { design: Design::Zen, cursor, input: input.into(), vim: "NORMAL", ..live_view() }, 100, 24).0;
            b.content.iter().filter(|c| c.modifier.contains(Modifier::REVERSED)).map(|c| c.symbol().to_string()).collect::<Vec<_>>()
        };
        assert_eq!((blocks("one two", 4), blocks("one\n\ntwo", 4), blocks("", 0)), (vec!["t".to_string()], vec![" ".to_string()], vec![" ".to_string()]));
    }

    #[test]
    fn wrap_respects_width_and_prefix() {
        let line = Line::from(vec![Span::raw("alpha beta gamma delta "), Span::raw("epsilonepsilonepsilon")]);
        let rows = wrap(line, 12, &[Span::raw("  ")]);
        for r in &rows {
            assert!(r.width() <= 12, "row too wide: {r:?}");
        }
        assert!(rows.len() >= 4);
        assert!(rows[1].spans[0].content == "  ", "continuation rows start with the prefix");
        let text: String = rows.iter().flat_map(|r| r.spans.iter().map(|s| s.content.to_string())).collect();
        assert!(text.contains("epsilon"));
    }

    /// A frame of `s` as `v` draws it at `w`×`h`: its cells, and where the transcript went.
    fn frame(s: &Session, v: &View, w: u16, h: u16) -> (ratatui::buffer::Buffer, Rect) {
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        let mut at = Rect::default();
        term.draw(|f| at = draw(f, s, v).transcript).unwrap();
        (term.backend().buffer().clone(), at)
    }

    /// Its rows as text, a cell a character (a wide character's second cell a space).
    fn rows_of(b: &ratatui::buffer::Buffer) -> Vec<String> {
        (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect()).collect()
    }

    fn apply(s: &mut Session, e: serde_json::Value, at: f64) {
        s.apply(&e, at);
    }

    /// Design review 13, T1: while a run works its live end says so, in both designs at 80 and 60 columns: the mark
    /// pulsing in the accent, "Working" with one cell lit (the next on the next spinner frame), the time, the output so far
    /// and the step, the row breaking between facts; zen's status keeps a short state. A question or the run's end takes
    /// the row away.
    #[test]
    fn a_run_at_work_says_so_at_the_live_end() {
        let mut s = Session::new("", "medium");
        apply(&mut s, serde_json::json!({"type": "harness_user", "text": "change the greeting"}), 1_000.0);
        apply(&mut s, serde_json::json!({"type": "stream_event", "event": {"type": "message_start"}}), 1_100.0);
        apply(&mut s, serde_json::json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"output_tokens": 1200}}}), 2_000.0);
        apply(&mut s, serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c1", "name": "edit",
            "input": {"path": "src/components/settings/appearance.rs", "old": "a", "new": "b"}}]}}), 2_100.0);
        let th = Design::Zen.theme();
        for design in [Design::Zen, Design::Cockpit] {
            for (w, h) in [(80u16, 24u16), (60, 20)] {
                // frame 156 lights "W", 157 "o"; ten frames on the mark is half a pulse away
                let at = |clock_ms: f64| frame(&s, &View { design, clock_ms, ..live_view() }, w, h).0;
                let b = at(12_480.0);
                let rows = rows_of(&b);
                let screen = rows.join("\n");
                let y = rows.iter().position(|r| r.contains("Working")).unwrap_or_else(|| panic!("{design:?} {w}: {screen}"));
                assert!(rows[y].contains("Working  12 s   ↓ 1.2k tokens") && !rows[y].contains("editing") && screen.matches("appearance.rs").count() == 1,
                    "{design:?} {w}: the facts, and the step once, on its own row: {screen}");
                let (x, yy) = (rows[y].chars().position(|c| c == 'W').unwrap() as u16, y as u16);
                let lit = |b: &ratatui::buffer::Buffer| (0..7u16).filter(|i| b[(x + i, yy)].fg == th.accent).collect::<Vec<_>>();
                assert_eq!((lit(&b), lit(&at(12_560.0))), (vec![0], vec![1]), "{design:?} {w}: one cell lit, the next on the next frame");
                assert_eq!(b[(x, yy)].symbol(), "W");
                let mark = x - 2;
                assert!(SPINNER.contains(&b[(mark, yy)].symbol()) && b[(mark, yy)].fg != at(13_280.0)[(mark, yy)].fg, "{design:?} {w}: the spinner pulses");
                if design == Design::Zen {
                    let status = rows.iter().rev().find(|r| !r.trim().is_empty()).unwrap();
                    assert!(status.trim_end().ends_with("auto   esc stops") && !status.contains("working"), "{w}: the key alone, its state is above: {status}");
                }
                let asked = View { design, clock_ms: 12_480.0, asking: Some("edit: src/components/settings/appearance.rs".into()), ..live_view() };
                assert!(!rows_of(&frame(&s, &asked, w, h).0).concat().contains("Working"), "a question speaks for itself");
            }
        }
        apply(&mut s, serde_json::json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0}), 13_000.0);
        assert!(!rows_of(&frame(&s, &View { design: Design::Zen, clock_ms: 13_100.0, ..live_view() }, 80, 24).0).concat().contains("Working"), "the run is over");
    }

    /// T2: your message reads as yours, the same in both designs at 80 and 60 columns: an accent bar, upright text in the
    /// second ink, on a band the transcript's width, wrapped rows too; cockpit's "you" label is gone.
    #[test]
    fn your_message_is_a_band_with_an_accent_bar() {
        let mut s = Session::new("", "medium");
        apply(&mut s, serde_json::json!({"type": "harness_user", "text": "now add a test for the second line too, and run it with cargo test"}), 0.0);
        apply(&mut s, serde_json::json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0}), 1.0);
        let th = Design::Zen.theme();
        for design in [Design::Zen, Design::Cockpit] {
            for (w, h) in [(80u16, 24u16), (60, 20)] {
                let (b, area) = frame(&s, &View { design, ..live_view() }, w, h);
                let rows = rows_of(&b);
                let screen = rows.join("\n");
                let y = rows.iter().position(|r| r.contains("now add a test")).unwrap() as u16;
                let wrapped = if w == 60 { 2 } else { 1 };
                for row in y..y + wrapped {
                    assert_eq!((b[(area.x, row)].symbol(), b[(area.x, row)].fg), ("▎", th.accent), "{design:?} {w}: {screen}");
                    assert!((area.x..area.right()).all(|x| b[(x, row)].bg == th.surface), "{design:?} {w}: a band the column's width: {screen}");
                }
                let first = b[(area.x + 2, y)].clone();
                assert!(first.symbol() == "n" && first.fg == th.ink2 && !first.modifier.contains(Modifier::ITALIC), "{design:?} {w}: upright, second ink");
                assert!(b[(area.x, y - 1)].bg != th.surface && b[(area.x, y + wrapped)].bg != th.surface, "air around the band");
                assert!(!rows.iter().any(|r| r.contains("▎ you") || r.contains("│ you")), "{design:?} {w}: {screen}");
            }
        }
    }

    /// What a line changed is marked as the window marks it: a word cut through whole, the word beside a change not at all,
    /// and nothing on a line that lost nothing (review 55).
    #[test]
    fn a_line_marks_what_it_changed_and_no_word_beside_it() {
        let mark = |a: &str, b: &str| changed_span(a, b).map(|(x, y)| a.chars().skip(x).take(y - x).collect::<String>());
        for (a, b, was, is) in [
            ("run(tries = 3) {", "run(tries = 3, sleep = wait) {", None, Some(", sleep = wait")),
            ("tries = 3;", "tries = 30;", Some("3"), Some("30")),
            ("old_name(x)", "new_name(x)", Some("old_name"), Some("new_name")),
            ("  await wait(n);", "  await sleep(n);", Some("wait"), Some("sleep")),
            ("let größe = 1;", "let größen = 1;", Some("größe"), Some("größen")),
            ("a, b", "a, b, c", None, Some(", c")),
            ("one", "two", None, None),
            ("same", "same", None, None),
        ] {
            assert_eq!((mark(a, b).as_deref(), mark(b, a).as_deref()), (was, is), "{a} / {b}");
        }
    }

    /// T3: a finished run says what it changed on its Done row, file by file, each file whole at 100, 80 and 60 columns,
    /// with "1 failed" kept on the tools row and a write over a file it had read as "rewritten"; ctrl-o's diffs are bands of
    /// the err and ok colours with old and new line numbers (the bar where the file does not hold the edit exactly once),
    /// the changed words on a stronger band, and context past three lines folded to a `⋯` row.
    #[test]
    fn a_run_says_what_it_changed_and_its_diffs_are_bands() {
        let dir = std::env::temp_dir().join(format!("tazuna-t3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.rs"), "fn main() {\n    println!(\"hello, tazuna\");\n    println!(\"second line\");\n}\n").unwrap();
        std::fs::write(dir.join("dup.rs"), "x = 2;\nx = 2;\n").unwrap();
        std::fs::write(dir.join("long.rs"), "a\nb\nc\nd\ne\nNEW\nz\n").unwrap();
        let mut s = Session::new("", "medium");
        s.cwd = dir.to_string_lossy().into_owned();
        let call = |id: &str, name: &str, input: serde_json::Value| serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}});
        let done = |id: &str, text: &str, error: bool| serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": text, "is_error": error}]}});
        apply(&mut s, serde_json::json!({"type": "harness_user", "text": "change the greeting"}), 0.0);
        apply(&mut s, call("c1", "edit", serde_json::json!({"path": "main.rs", "old": "    println!(\"hi\");", "new": "    println!(\"hello, tazuna\");\n    println!(\"second line\");"})), 1.0);
        apply(&mut s, done("c1", "ok", false), 2.0);
        apply(&mut s, call("c2", "bash", serde_json::json!({"command": "cat nope.txt"})), 3.0);
        apply(&mut s, done("c2", "cat: nope.txt: No such file or directory\n[exit 1]", true), 4.0);
        apply(&mut s, call("c3", "write", serde_json::json!({"path": "NOTES.md", "content": "# Notes\n\nGreeting changed.\n"})), 5.0);
        apply(&mut s, done("c3", "ok", false), 6.0);
        apply(&mut s, call("c4", "edit", serde_json::json!({"path": "src/components/settings/appearance.rs", "old": "let a = 1;\nkeep", "new": "let b = 1;\nkeep"})), 7.0);
        apply(&mut s, done("c4", "ok", false), 8.0);
        apply(&mut s, call("c5", "read", serde_json::json!({"path": "config.rs"})), 8.1);
        apply(&mut s, done("c5", "old config", false), 8.2);
        apply(&mut s, call("c6", "write", serde_json::json!({"path": "config.rs", "content": "one\ntwo\nthree\n"})), 8.3);
        apply(&mut s, done("c6", "ok", false), 8.4);
        // the file holds the new text twice: where it went cannot be told, so no numbers
        apply(&mut s, call("c7", "edit", serde_json::json!({"path": "dup.rs", "old": "x = 1;", "new": "x = 2;"})), 8.5);
        apply(&mut s, done("c7", "ok", false), 8.6);
        // five shared lines above the change: three shown, the rest and the file's line above fold to ⋯
        apply(&mut s, call("c8", "edit", serde_json::json!({"path": "long.rs", "old": "a\nb\nc\nd\ne\nOLD", "new": "a\nb\nc\nd\ne\nNEW"})), 8.7);
        apply(&mut s, done("c8", "ok", false), 8.8);
        apply(&mut s, serde_json::json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0, "duration_ms": 2000}), 9.0);
        let th = Design::Zen.theme();
        for (w, h) in [(100u16, 30u16), (80, 24), (60, 20)] {
            let rows = rows_of(&frame(&s, &View { design: Design::Zen, ..live_view() }, w, h).0);
            let screen = rows.join("\n");
            let at = rows.iter().position(|r| r.contains("✓ Done")).unwrap();
            let change: Vec<&str> = rows[at..].iter().map(|r| r.trim()).take_while(|r| !r.is_empty()).collect();
            assert_eq!(change, ["✓ Done  2.0 s   6 files +8 −4   $0  ▸"], "{w}: {screen}");
            for item in ["✓ edited   main.rs  +2 −1", "✗ ran      cat nope.txt  exit 1", "✓ wrote    NOTES.md  3 lines", "✓ edited   src/components/settings/appearance.rs  +1 −1", "✓ wrote    config.rs  3 lines"] {
                assert!(h < 24 || screen.contains(item), "{w}: {item}: {screen}");
            }
            // opened: each file under it
            let v = View { design: Design::Zen, open: [s.blocks.len() - 1].into(), ..live_view() };
            let open = transcript(&s, &v, th, &zen::OPTS, w as usize - 4).0.iter().map(|l| l.to_string().trim().to_string()).collect::<Vec<_>>();
            for item in ["src/components/settings/appearance.rs +1 −1", "config.rs rewritten", "NOTES.md +3", "main.rs +2 −1"] {
                assert!(open.iter().any(|r| r == item), "{w}: {item}: {open:#?}");
            }
        }
        for (w, h) in [(80u16, 70u16), (60, 70)] {
            let (b, area) = frame(&s, &View { design: Design::Zen, expand_all: true, ..live_view() }, w, h);
            let rows = rows_of(&b);
            let screen = rows.join("\n");
            let row = |t: &str| rows.iter().position(|r| r.contains(t)).unwrap_or_else(|| panic!("{w}: no {t:?} in {screen}"));
            let text = |y: usize| rows[y][area.x as usize..].trim_end().to_string();
            let gone = row("println!(\"hi\")");
            assert_eq!([text(gone - 1), text(gone), text(gone + 1), text(gone + 2), text(gone + 3)].map(|t| t.trim_start().to_string()),
                ["1 1   fn main() {", "2   -     println!(\"hi\");", "2 +     println!(\"hello, tazuna\");", "3 +     println!(\"second line\");", "3 4   }"],
                "{w}: line numbers from the file, a line of it above and under: {screen}");
            let (del, add) = (lerp(th.bg, th.err, 0.16), lerp(th.bg, th.ok, 0.16));
            let y = gone as u16;
            assert!(b[(area.right() - 1, y)].bg == del && b[(area.right() - 1, y + 1)].bg == add && b[(area.right() - 1, y - 1)].bg != del, "{w}: bands across: {screen}");
            let hi = rows[gone].find("hi\"").map(|i| rows[gone][..i].chars().count() as u16).unwrap();
            let hello = rows[gone + 1].find("hello").map(|i| rows[gone + 1][..i].chars().count() as u16).unwrap();
            assert!(b[(hi, y)].bg == lerp(th.bg, th.err, 0.38) && b[(hi - 1, y)].bg == del, "{w}: the changed word marked");
            assert!(b[(hello, y + 1)].bg == lerp(th.bg, th.ok, 0.38) && b[(hello - 2, y + 1)].bg == add, "{w}: and its replacement");
            // where the file says nothing: the bar, the shared line as context, the line's change marked
            let a = row("let a = 1;");
            assert!(text(a).trim_start() == "▎ - let a = 1;" && text(a + 1).trim_start() == "▎ + let b = 1;" && text(a + 2).trim_start() == "▎   keep", "{w}: {screen}");
            assert!(text(row("# Notes")).trim_start() == "1 + # Notes", "{w}: a write's lines numbered: {screen}");
            let twice = row("x = 1;");
            assert!(text(twice).trim_start() == "▎ - x = 1;" && text(twice + 1).trim_start() == "▎ + x = 2;", "{w}: a needle found twice: {screen}");
            let changed = row("- OLD");
            assert_eq!([text(changed - 4), text(changed - 3), text(changed - 2), text(changed - 1), text(changed + 1), text(changed + 2)].map(|t| t.trim_start().to_string()),
                ["⋯", "3 3   c", "4 4   d", "5 5   e", "6 + NEW", "7 7   z"].map(String::from), "{w}: {screen}");
        }
        assert_eq!((change_counts("a\nb\nc", "a\nB\nc"), change_counts("", "x\ny"), change_counts("x", "")), ((1, 1), (2, 0), (0, 1)));
        // a line kept between two changes is no change, wherever it went to
        assert_eq!((change_counts("a\nb\nkept\nc", "A\nB\nkept\nC"), change_counts("a\nb\nc", "c\na\nb"), change_counts("a\n\nb\n", "x\n\nb\ny\n")), ((3, 3), (1, 1), (2, 1)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// T4: the mode shows in both designs at 80 and 60 columns, auto included: a word in its colour, ok for auto, accent for
    /// a mode that asks, and full in the warn colour on a warn-tinted ground, saying it never asks. No [ask] or [full] tag is
    /// left, and no dot (design review 14).
    #[test]
    fn the_mode_is_a_pill_auto_included() {
        let mut s = Session::new("", "medium");
        s.activity = Activity::Ready;
        let th = Design::Zen.theme();
        for design in [Design::Zen, Design::Cockpit] {
            for (w, h) in [(80u16, 24u16), (60, 20)] {
                for (mode, word, colour, ground) in [("auto", " auto ", th.ok, None), ("ask", " ask ", th.accent, None), ("plan", " plan ", th.accent, None),
                    ("full", " full, never asks ", th.warn, Some(lerp(th.bg, th.warn, 0.18)))] {
                    let (b, _) = frame(&s, &View { design, mode: mode.into(), ..live_view() }, w, h);
                    let rows = rows_of(&b);
                    let screen = rows.join("\n");
                    assert!(!screen.contains("[ask]") && !screen.contains("[full]") && !screen.contains("[plan]") && !screen.contains('●'), "{design:?} {w}: {screen}");
                    let y = rows.iter().rposition(|r| r.contains(word)).unwrap_or_else(|| panic!("{design:?} {w} {mode}: {screen}"));
                    let x = rows[y][..rows[y].find(word).unwrap()].chars().count() as u16 + 1;
                    let cell = &b[(x, y as u16)];
                    assert!(cell.fg == colour && ground.is_none_or(|g| cell.bg == g && b[(x - 1, y as u16)].bg == g), "{design:?} {w} {mode}: the word's colour (full on its ground)");
                }
            }
        }
        // a draft typed while a run works: where the mode would leave it under 30 columns, full says just "full"; auto is a
        // word as short
        let mut busy = Session::new("", "medium");
        apply(&mut busy, serde_json::json!({"type": "harness_user", "text": "go"}), 0.0);
        let typed = "a follow up typed while it works";
        for (session, w, mode, shown, gone) in [(&busy, 60u16, "auto", " auto ", "●"), (&busy, 60, "full", " full ", "never asks"), (&s, 60, "auto", " auto ", "●"), (&busy, 100, "full", " full, never asks ", "●")] {
            let v = View { design: Design::Zen, input: typed.into(), cursor: typed.len(), mode: mode.into(), ..live_view() };
            let rows = rows_of(&frame(session, &v, w, 20).0);
            let status = rows.iter().rev().find(|r| r.contains(mode)).unwrap();
            assert!(status.contains(shown) && !status.contains(gone) && rows.iter().any(|r| r.contains("› a follow")), "{w} {mode}: {rows:#?}");
        }
        // cockpit under 110 columns: the mode under the draft, on the box's border (no session panel says it there)
        let v = View { input: typed.into(), cursor: typed.len(), mode: "full".into(), ..live_view() };
        let rows = rows_of(&frame(&s, &v, 80, 24).0);
        assert!(rows.iter().any(|r| r.starts_with('╰') && r.contains(" full ")), "{rows:#?}");
    }

    /// T5: a heading gets air above it and an accent mark, in bold ink; simple TeX reads as text in italics without its
    /// fences, at 80 and 60 columns. Money, shell variables and TeX it cannot set stay as written.
    #[test]
    fn headings_have_air_and_simple_maths_reads_as_text() {
        let text = "The lookup is constant: $$t_{lookup} = \\Theta(1)$$\nSection 2 follows.\n## Section 2\nLorem ipsum.\n$$\nn \\times m \\le k \\to \\infty\n$$\nIt costs $5 and $10; see $HOME/$USER, \\(\\alpha \\ge \\beta\\) and $\\binom{a}{b}$.";
        let mut s = Session::new("", "medium");
        s.activity = Activity::Ready;
        s.blocks.push(Block::Text { text: text.into(), live: false });
        let th = Design::Zen.theme();
        for (w, h) in [(80u16, 24u16), (60, 20)] {
            let (b, area) = frame(&s, &View { design: Design::Zen, ..live_view() }, w, h);
            let rows = rows_of(&b);
            let screen = rows.join("\n");
            let row = |t: &str| rows.iter().position(|r| r.contains(t)).unwrap_or_else(|| panic!("{w}: no {t:?} in {screen}")) as u16;
            let y = row("The lookup is constant: t_lookup = Θ(1)");
            assert!(b[(area.x + 24, y)].modifier.contains(Modifier::ITALIC) && !b[(area.x, y)].modifier.contains(Modifier::ITALIC), "{w}: the maths in italics");
            let head = row("▎ Section 2");
            assert!(rows[head as usize - 1].trim().is_empty() && rows[head as usize - 2].contains("Section 2 follows."), "{w}: air above the heading: {screen}");
            assert!(b[(area.x, head)].fg == th.accent && b[(area.x + 2, head)].fg == th.text && b[(area.x + 2, head)].modifier.contains(Modifier::BOLD), "{w}");
            assert!(b[(area.x, row("n × m ≤ k → ∞"))].modifier.contains(Modifier::ITALIC), "{w}: a display formula without its fences");
            for kept in ["$5 and $10;", "$HOME/$USER,", "α ≥ β", "$\\binom{a}{b}$."] {
                assert!(screen.contains(kept), "{w}: {kept}: {screen}");
            }
            assert!(!screen.contains("$$") && !screen.contains("\\Theta") && !screen.contains("\\("), "{w}: {screen}");
        }
        // shell, patterns, links and code keep their marks: only what reads as TeX is maths (the review's cases)
        let plain = |t: &str| inline(t, th).iter().map(|sp| sp.content.to_string()).collect::<String>();
        let maths = |t: &str| inline(t, th).iter().filter(|sp| sp.style.add_modifier.contains(Modifier::ITALIC)).map(|sp| sp.content.to_string()).collect::<Vec<_>>();
        for kept in ["export $XDG_CONFIG_HOME/$APP_NAME", "cd $(git rev-parse --show-toplevel)/$DIR", "FOO=$BAR_DIR make", "echo $$ then kill $$",
            "grep '\\(abc\\)\\1' file", "a $x$ variable", "$(a^b)$ stays", "sed -n '/^start$/,/^end$/p'", "grep -E '^foo$|^bar$'", "echo $x^2$y"] {
            assert_eq!((plain(kept), maths(kept).len()), (kept.to_string(), 0), "{kept}");
        }
        assert_eq!(plain("[the $O(n^2)$ algorithm](https://example.com/a) is $n^{2}$"), "the $O(n^2)$ algorithm is n²", "a link's title stays as written");
        assert_eq!(maths("$$e^x$$ and \\(x^{2}\\)"), ["e^x", "x²"], "a bare power in $$, a braced one anywhere");
        // nothing changes its value for want of a brace (review 55: "2^n-1"), and what stands beside a formula reads as it does
        for (t, want) in [("attempt $n$ is $t_n = 80 \\cdot 2^{n-1} \\cdot (1 + r)$ with $r \\in [0, 0.25]$", "attempt n is t_n = 80 · 2ⁿ⁻¹ · (1 + r) with r ∈ [0, 0.25]"),
            ("$$T_{max} = \\sum_{n=1}^{3} 80 \\cdot 2^{n-1} \\cdot 1.25 = 700\\text{ ms}$$", "T_max = ∑(n=1…3) 80 · 2ⁿ⁻¹ · 1.25 = 700 ms"),
            ("$x_{i+1} = x_i^{a+b}$", "x_(i+1) = x_i^(a+b)"), ("$\\frac{a+b}{2} \\le \\sqrt{x^2 + 1}$", "(a+b)/2 ≤ √(x² + 1)"), ("$\\frac{1}{2}$ of $x_{12}$", "1/2 of x₁₂"),
            // beside something else a fraction and a root keep their value
            ("$2\\frac{1}{2}$ kg", "2 1/2 kg"), ("$x\\frac{1}{2}$", "x(1/2)"), ("$\\frac{1}{2}x^{2}$", "(1/2)x²"), ("$\\frac{1}{2x}$ is not $\\frac{1}{2}x$", "1/(2x) is not (1/2)x"), ("$\\frac{2x}{3}$", "2x/3"),
            ("$\\sqrt{2}x$ is not $\\sqrt{2x}$", "√2 x is not √(2x)"), ("$\\sqrt{x}^{2}$", "(√x)²"), ("$\\frac{\\sqrt{2}}{2}$", "√2/2"), ("$\\frac{a}{b}\\frac{c}{d}$", "(a/b)(c/d)"), ("$\\frac{\\frac{1}{2}}{3}$", "(1/2)/3"),
            ("$\\log\\frac{a}{b} = \\log \\frac{a}{b}$", "log(a/b) = log (a/b)"), ("$x \\div \\frac{1}{2}$", "x ÷ (1/2)"), ("$1 - \\frac{1}{2} + \\frac{\\text{read}}{\\text{total}}$", "1 - 1/2 + read/total"), ("$x^{\\frac{1}{2}}$", "x^(1/2)"),
            ("$\\frac{1}{2^{n}}$ and $\\frac{1}{x_{1}}$", "1/2ⁿ and 1/x₁"),
            ("$\\lim_{n \\to \\infty} \\left(1 + \\frac{1}{n}\\right)^n$", "lim(n → ∞) (1 + 1/n)ⁿ"), ("$O(n \\log n)$ and $n$", "O(n log n) and n"), ("$90^\\circ$", "90°")] {
            assert_eq!(plain(t), want);
        }
        // a small one alone, or with a shell's or money's marks beside a formula, stays
        for kept in ["the $n$ of it", "$\\alpha$ costs $5 or $10", "$\\begin{pmatrix} a & b \\end{pmatrix}$", "$\\alpha_{", "$x^{a}}$"] {
            assert!(plain(kept).contains(kept.trim_start_matches("$\\alpha$").trim()), "{kept}: {}", plain(kept));
        }
        assert_eq!(maths("`$\\alpha$` and $\\alpha$"), ["α"], "a code span keeps its TeX");
        // a display block sets every line or none: one it cannot set shows as written, fences and all; unclosed it is text
        let md = |t: &str| markdown(t, th, 80).iter().map(|(l, _)| l.to_string().trim_end().to_string()).collect::<Vec<_>>();
        assert_eq!(md("$$\n\\alpha \\to \\beta\n\\binom{a}{b}\n$$"), ["$$", "\\alpha \\to \\beta", "\\binom{a}{b}", "$$"]);
        assert_eq!(md("$$\n\\alpha \\to \\beta\n$$\nafter"), ["α → β", "after"]);
        assert_eq!(md("$$\n\\alpha still streaming"), ["$$", "\\alpha still streaming"]);
        let code = md("```\n$$\\alpha$$\n```");
        assert!(code[0].starts_with("── code ──"));
        assert_eq!(&code[1..], [" $$\\alpha$$"], "a code block keeps its TeX");
    }

    /// T6: what a conversation came to, said once as tazuna ends: its runs, the files git and its tools changed (git's
    /// counts where both have a file), the money split as the header splits it, "cost not known" where no run's is, and how
    /// long its runs took; nothing before a run finished. (A continued or resumed one: main.rs's
    /// the_recap_counts_this_sitting_after_c_and_resume, through the real paths.)
    #[test]
    fn leaving_says_what_the_conversation_came_to() {
        let mut s = Session::new("", "medium");
        assert_eq!(recap(&s, &[]), None);
        let file = |path: &str, added: u64, removed: u64| crate::session::FileChange { path: path.into(), added, removed, ..Default::default() };
        let run = |secs: f64, cost: Option<f64>, plan: bool, changes: Vec<crate::session::FileChange>| Block::Done(crate::session::Summary { made: false, ended_at: None, tests: None, cut: false, need: None, settling: None, heard: vec![], helped: vec![], ok: true, secs, turns: 1, compaction: false,
            cost: 0.0, usage: Default::default(), stopped: false, routed_chat: false, run_cost: cost, run_usage: Default::default(), estimate: false, basis: Default::default(), uncounted: 0, sub_calls: 0, changes,
            bill: Some(crate::session::Bill { model: "m".into(), plan, provider: None, price_m: None, providers: vec![] }) });
        s.blocks.extend([run(60.0, Some(0.01), false, vec![file("notes.txt", 3, 0)]), run(90.0, Some(0.03), true, vec![file("main.rs", 1, 1)]), run(90.0, Some(0.02), false, vec![])]);
        let git = [Changed { path: "main.rs".into(), from: None, added: 2, removed: 1, diff: None }];
        assert_eq!(recap(&s, &git).as_deref(), Some("tazuna   3 turns   2 files changed +5 −1   $0.03 + $0.03 on Claude plan   4 min"));
        let mut unknown = Session::new("", "medium");
        unknown.blocks.push(run(5.0, None, false, vec![]));
        assert_eq!(recap(&unknown, &[]).as_deref(), Some("tazuna   1 turn   cost not known   5 s"));
        let mut one = Session::new("", "medium");
        apply(&mut one, serde_json::json!({"type": "harness_user", "text": "hi"}), 0.0);
        apply(&mut one, serde_json::json!({"type": "result", "subtype": "success", "duration_ms": 2_000, "total_cost_usd": 0.0}), 1.0);
        assert_eq!(recap(&one, &[]).as_deref(), Some("tazuna   1 turn   $0   2 s"));
    }

    /// A plan's own loop is named in the money (the user, 2026-11-25): "plan" once whatever the name, the recap says whose
    /// plan, and a plan without a reference price shows the plan under its answer, not "$0".
    #[test]
    fn plan_money_names_its_plan() {
        assert_eq!([plan_word("Mistral Vibe"), plan_word("Alibaba Coding Plan China"), plan_word("MiniMax Plan"), plan_word("Xiaomi Token Plan Europe")],
            ["on Mistral Vibe plan", "on Alibaba Coding Plan China", "on MiniMax Plan", "on Xiaomi Token Plan Europe"]);
        let run = |cost: f64, provider: Option<&str>, price_m: Option<(f64, f64, f64)>| Block::Done(crate::session::Summary { made: false, ended_at: None, tests: None, cut: false, need: None, settling: None, heard: vec![], helped: vec![], ok: true, secs: 60.0, turns: 1, compaction: false,
            cost: 0.0, usage: Default::default(), stopped: false, routed_chat: false, run_cost: Some(cost), run_usage: Default::default(), estimate: false, basis: Default::default(), uncounted: 0, sub_calls: 0,
            changes: vec![], bill: Some(crate::session::Bill { model: "m".into(), plan: true, provider: provider.map(String::from), price_m, providers: vec![] }) });
        let mut s = Session::new("", "medium");
        s.blocks.push(run(0.05, Some("Mistral Vibe"), Some((0.3, 0.007, 1.2))));
        assert_eq!(recap(&s, &[]).as_deref(), Some("tazuna   1 turn   $0.05 on Mistral Vibe plan   1 min"));
        s.blocks.push(run(0.4, None, Some((4.0, 0.4, 20.0))));
        assert_eq!(recap(&s, &[]).as_deref(), Some("tazuna   2 turns   $0.45 on plans   2 min"));
        // a recording listened to on the way is paid for: not the plan's
        if let Some(Block::Done(d)) = s.blocks.last_mut() { (d.run_cost, d.heard) = (Some(0.42), vec![("SubRouter".into(), 0.02, "hear".into()), ("Mortera".into(), 0.0, "see".into())]); }
        assert_eq!(recap(&s, &[]).as_deref(), Some("tazuna   2 turns   $0.02 + $0.45 on plans   2 min"));
        let open = View { design: Design::Zen, expand_all: true, ..live_view() };
        let rows = rows_of(&frame(&s, &open, 100, 40).0);
        assert!(rows.iter().filter(|r| r.trim() == "$0.02 of it for listening, paid to SubRouter").count() == 1 && rows.iter().any(|r| r.trim() == "$0 of it for looking at pictures, paid to Mortera"), "{}", rows.join("\n"));
        let mut k = Session::new("", "medium");
        k.blocks.push(run(0.0, Some("Kimi Code"), None));
        assert_eq!(recap(&k, &[]).as_deref(), Some("tazuna   1 turn   on Kimi Code plan   1 min"));
        // its answer line, drawn
        let mut a = Session::new("", "medium");
        apply(&mut a, serde_json::json!({"type": "system", "subtype": "init", "model": "kimi-k3", "price_per_m": [0, 0, 0], "provider": "Kimi Code", "plan": true}), 0.0);
        apply(&mut a, serde_json::json!({"type": "harness_user", "text": "hi"}), 0.5);
        apply(&mut a, serde_json::json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0, "duration_ms": 12_000, "tazuna_paid": true}), 13.0);
        let rows = rows_of(&frame(&a, &View { design: Design::Zen, ..live_view() }, 100, 30).0);
        assert!(rows.iter().any(|r| r.trim().starts_with("✓ Done  12 s   on Kimi Code plan")), "{}", rows.join("\n"));
        assert!(!rows.iter().any(|r| r.contains("$0")), "{}", rows.join("\n"));
    }

    /// T7: the terminal's background as it answers OSC 11 (any of its forms), when its answers are in, light or dark from it
    /// unless --theme says, and the terminal theme drawn at 80 and 60 columns: the terminal's own colour everywhere but the
    /// message's band and the pill, on a surface a step from it (the theme's own without an answer).
    #[test]
    fn the_terminal_background_picks_the_palette_and_shows_through() {
        assert_eq!(osc11_colour(b"\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b[?62;22c"), Some((0x1e, 0x1e, 0x2e)));
        assert_eq!(osc11_colour(b"typed\x1b]11;rgb:ff/80/0\x07"), Some((255, 128, 0)));
        assert_eq!((osc11_colour(b"\x1b[?62;22c"), osc11_colour(b"\x1b]11;rgb:zz/0/0\x07")), (None, None));
        assert!(attributes_answered(b"\x1b]11;rgb:0/0/0\x1b\\\x1b[?62;22c") && !attributes_answered(b"\x1b]11;rgb:0/0/0\x1b\\\x1b[?62;2"));
        assert!(light_for("auto", Some((0xef, 0xf1, 0xf5))) && !light_for("auto", Some((0x1e, 0x1e, 0x2e))) && !light_for("auto", None));
        assert!(light_for("light", Some((0, 0, 0))) && !light_for("dark", Some((255, 255, 255))) && light_for("terminal", Some((250, 250, 250))));
        let ground = Color::Rgb(0x1e, 0x1e, 0x2e);
        let cat = on_terminal(&DARK, Some((0x1e, 0x1e, 0x2e)));
        assert_eq!((cat.canvas, cat.bg, cat.surface, cat.accent), (Color::Reset, ground, lerp(ground, DARK.text, 0.06), DARK.accent));
        // no answer (Windows, screen, mosh, an older tmux): the theme's own canvas, painted
        let quiet = on_terminal(&LIGHT, None);
        assert_eq!((quiet.canvas, quiet.bg, quiet.surface, quiet.field), (LIGHT.bg, LIGHT.bg, LIGHT.surface, LIGHT.field));
        // an answer split over two reads is read whole once it is in; keys typed around it go to the message box
        let (first, rest) = (&b"fix\x1b]11;rgb:1e1e/1e"[..], &b"1e/2e2e\x1b\\ the\x1b[?62;22c bug\r"[..]);
        assert!(!attributes_answered(first) && attributes_answered(&[first, rest].concat()));
        let probe = |got: &[u8]| { let p = split_answers(got); (p.bg, p.typed, p.enter, p.quit) };
        assert_eq!(probe(&[first, rest].concat()), (Some((0x1e, 0x1e, 0x2e)), "fix the bug".to_string(), true, false), "the Enter after it sends the draft");
        assert_eq!(probe(b"fix the bug"), (None, "fix the bug".to_string(), false, false), "a terminal that never answers: the keys whole");
        assert_eq!(probe(b"\x1b]11;rgb:ff/ff/ff\x07\x1b[?1;2c"), (Some((255, 255, 255)), String::new(), false, false));
        // keys as the box takes them: an arrow key's sequence (CSI and SS3) dropped whole, backspace applied, ctrl-c ends
        assert_eq!(probe(b"fiz\x7fx\x1b[D\x1bOA the bug"), (None, "fix the bug".to_string(), false, false));
        assert_eq!(probe(b"oops\x03"), (None, "oops".to_string(), false, true));
        let mut s = Session::new("", "medium");
        apply(&mut s, serde_json::json!({"type": "harness_user", "text": "how is this repo laid out?"}), 0.0);
        apply(&mut s, serde_json::json!({"type": "result", "subtype": "success", "total_cost_usd": 0.0}), 1.0);
        for (w, h) in [(80u16, 24u16), (60, 20)] {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            let v = View { design: Design::Zen, ..live_view() };
            term.draw(|f| {
                f.render_widget(ratatui::widgets::Block::new().style(Style::new().bg(cat.canvas)), f.area());
                zen::draw(f, &s, &v, &cat);
            }).unwrap();
            let b = term.backend().buffer();
            let rows = rows_of(b);
            let y = rows.iter().position(|r| r.contains("how is this repo")).unwrap() as u16;
            let pill = rows.iter().rposition(|r| r.contains(" auto ")).unwrap() as u16;
            let word = rows[pill as usize].find(" auto ").map(|i| rows[pill as usize][..i].chars().count() as u16 + 1).unwrap();
            assert!(b[(w / 2, y)].bg == cat.surface && b[(word, pill)].fg == cat.ok, "{w}: the band on the surface, the mode a word in its colour");
            assert!(b[(0, 0)].bg == Color::Reset && b[(w / 2, y - 1)].bg == Color::Reset && b[(1, pill)].bg == Color::Reset, "{w}: the canvas left to the terminal");
        }
    }

    /// WCAG's relative luminance, for the palette's RGB colours only.
    fn luminance(c: Color) -> f64 {
        let Color::Rgb(r, g, b) = c else { panic!("the palette is RGB: {c:?}") };
        let lin = |x: u8| { let x = x as f64 / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
        0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    }

    fn contrast(a: Color, b: Color) -> f64 {
        let (x, y) = (luminance(a), luminance(b));
        if x > y { (x + 0.05) / (y + 0.05) } else { (y + 0.05) / (x + 0.05) }
    }

    /// The light terminal's thinnest text level is quieter than `dim`, never faint enough to read as disabled.
    #[test]
    fn light_faint_text_stays_readable_on_paper() {
        let (faint, dim) = (contrast(LIGHT.faint, LIGHT.canvas), contrast(LIGHT.dim, LIGHT.canvas));
        assert!(faint >= 5.5, "faint on the light canvas: {faint:.2}:1");
        assert!(dim > faint, "dim {dim:.2}:1 should stay stronger than faint {faint:.2}:1");
    }

    /// 256 colours: the diff's bands and marks and a pill's ground take cube colours of their own (dark and light), where the
    /// nearest of the 256 rounded them into the background's grey and they vanished (design review 13).
    #[test]
    fn bands_and_pills_keep_their_tint_in_256_colours() {
        for (th, light, cube) in [(&DARK, false, [52u8, 22, 88, 28, 58, 236]), (&LIGHT, true, [224, 194, 217, 157, 223, 254])] {
            let colours = [lerp(th.bg, th.err, 0.16), lerp(th.bg, th.ok, 0.16), lerp(th.bg, th.err, 0.38), lerp(th.bg, th.ok, 0.38), lerp(th.bg, th.warn, 0.18), th.surface];
            let mut buf = ratatui::buffer::Buffer::empty(Rect::new(0, 0, colours.len() as u16 + 1, 1));
            for (x, c) in colours.iter().enumerate() {
                buf[(x as u16, 0)].set_bg(*c).set_fg(th.text);
            }
            buf[(colours.len() as u16, 0)].set_bg(th.bg);
            fit_to_256(&mut buf, th, light);
            let got: Vec<Color> = (0..colours.len() as u16).map(|x| buf[(x, 0)].bg).collect();
            assert_eq!(got, cube.map(Color::Indexed), "light {light}");
            let canvas = buf[(colours.len() as u16, 0)].bg;
            assert!(got.iter().all(|c| *c != canvas) && buf[(0, 0)].fg != Color::Rgb(0, 0, 0), "light {light}: each apart from the canvas {canvas:?}");
        }
    }

    /// Fitting the last colour again for a run of cells gives what fitting every cell did: runs, changes cell to cell,
    /// Reset and indexed colours among them.
    #[test]
    fn a_run_of_cells_fits_as_each_cell_would() {
        let th = &DARK;
        let palette = [th.bg, th.text, th.surface, Color::Reset, Color::Rgb(1, 2, 3), Color::Indexed(7), lerp(th.bg, th.err, 0.16), Color::Rgb(250, 10, 90)];
        let mut buf = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 40, 5));
        for (k, cell) in buf.content.iter_mut().enumerate() {
            (cell.fg, cell.bg) = (palette[(k / 3) % palette.len()], palette[(k * 7 / 5) % palette.len()]);
        }
        let mut want = buf.clone();
        for cell in &mut want.content {
            for c in [&mut cell.fg, &mut cell.bg] {
                let mut one = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 1, 1));
                one.content[0].bg = *c;
                fit_to_256(&mut one, th, false);
                *c = one.content[0].bg;
            }
        }
        fit_to_256(&mut buf, th, false);
        assert_eq!(buf.content, want.content);
    }

    /// Design review 14, D10: cockpit pins a question that waits over the stream while its step is out of view, the call
    /// beside it and the answers under it (with a draft in the box, what that box says); its step in view, no pin; answered,
    /// the pin goes and the stream has its rows back. Zen folds those calls into one line with the asked call under it: its
    /// step stays at the live end, and no pin. No middle dot on either screen (the user, 2026-11-27).
    #[test]
    fn cockpit_pins_a_waiting_question_over_a_long_stream() {
        let mut s = Session::new("", "medium");
        apply(&mut s, serde_json::json!({"type": "harness_user", "text": "Run the migration and update the tests."}), 0.0);
        let mut calls = vec![serde_json::json!({"type": "tool_use", "id": "c0", "name": "Bash", "input": {"command": "psql -f migrate.sql"}})];
        calls.extend((1..=30).map(|i| serde_json::json!({"type": "tool_use", "id": format!("c{i}"), "name": "Read", "input": {"file_path": format!("src/db/m{i}.ts")}})));
        apply(&mut s, serde_json::json!({"type": "assistant", "message": {"content": calls}}), 1_000.0);
        for i in 1..=30 {
            apply(&mut s, serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": format!("c{i}"), "content": "ok"}]}}), 1_000.0 + i as f64);
        }
        let asked = View { asking: Some("Bash: psql -f migrate.sql  (always = this command)".into()), ..live_view() };
        let th = Design::Cockpit.theme();
        // the step in view: no pin, the step and the box at the bottom say it
        let mut few = Session::new("", "medium");
        apply(&mut few, serde_json::json!({"type": "harness_user", "text": "Run the migration."}), 0.0);
        apply(&mut few, serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c0", "name": "Bash", "input": {"command": "psql -f migrate.sql"}}]}}), 1_000.0);
        let screen = rows_of(&frame(&few, &asked, 120, 34).0).join("\n");
        assert!(screen.contains("waits for your answer") && !screen.contains("Allow this command?  psql"), "{screen}");
        for (w, h) in [(120u16, 34u16), (80, 24)] {
            let (b, area) = frame(&s, &asked, w, h);
            let rows = rows_of(&b);
            let screen = rows.join("\n");
            let y = rows.iter().position(|r| r.contains("? Allow this command?  psql -f migrate.sql")).unwrap_or_else(|| panic!("{w}: {screen}"));
            assert!(rows[y + 1].contains("y allow   a allow for this session   n decline") && y + 3 == area.y as usize, "{w}: the pin over the stream: {screen}");
            let corner = rows[y - 1].chars().position(|c| c == '╭').unwrap() as u16;
            assert_eq!(b[(corner, y as u16 - 1)].fg, th.warn, "{w}: its box in the question's colour");
            assert!(!screen.contains("waits for your answer") && !screen.contains('·'), "{w}: its step scrolled out of the stream: {screen}");
            let typed = View { input: "and then".into(), cursor: 8, asking: asked.asking.clone(), ..live_view() };
            let rows = rows_of(&frame(&s, &typed, w, h).0);
            let y = rows.iter().position(|r| r.contains("Allow this command?  psql")).unwrap();
            assert!(rows[y + 1].contains("   answer with an empty box") && !rows[y + 1].contains("allow"), "{w}: every key types: {}", rows.join("\n"));
            let zen = rows_of(&frame(&s, &View { design: Design::Zen, asking: asked.asking.clone(), ..live_view() }, w, h).0).join("\n");
            assert!(zen.contains("? run      psql -f migrate.sql  waits for your answer") && zen.contains("⌁ read     src/db/m1.ts") && zen.contains(" more") && !zen.contains("Allow this command?  psql") && !zen.contains('·'), "{w}: zen keeps its step in sight: {zen}");
        }
        // a short terminal keeps three rows of the stream: no pin, the box at the bottom still asks
        let short = rows_of(&frame(&s, &asked, 80, 12).0).join("\n");
        assert!(!short.contains("Allow this command?  psql") && short.contains("y allow"), "{short}");
        // the exact limit at 80 columns: 15 rows leave the stream seven, the pin and three under it; 14 rows, no pin
        let pin_at = |h: u16| rows_of(&frame(&s, &asked, 80, h).0).iter().any(|r| r.contains("Allow this command?  psql"));
        assert!(pin_at(15) && !pin_at(14), "the pin leaves the stream three rows at least");
        // scrolled up to the step: in view, no pin; scrolled back down it went out of view: the pin again
        let up = rows_of(&frame(&s, &View { scroll: 100, asking: asked.asking.clone(), ..live_view() }, 120, 34).0).join("\n");
        assert!(up.contains("waits for your answer") && !up.contains("Allow this command?  psql"), "{up}");
        let part = rows_of(&frame(&s, &View { scroll: 3, asking: asked.asking.clone(), ..live_view() }, 120, 34).0).join("\n");
        assert!(!part.contains("waits for your answer") && part.contains("Allow this command?  psql"), "{part}");
        // an overlay opens over the stream and the pin: at 80x18 ctrl-b's tasks covered the header and the box
        let tasks = View { tasks: Some(TasksPanel { rows: vec![], selected: 0 }), asking: asked.asking.clone(), ..live_view() };
        let rows = rows_of(&frame(&s, &tasks, 80, 18).0);
        assert!(rows[0].contains("tazuna") && rows.iter().any(|r| r.contains("background tasks")) && rows.iter().any(|r| r.contains("y allow")), "{}", rows.join("\n"));
        // an edit asked about, its diff longer than the stream: the diff's rows in view, the question not, so the pin
        let mut edit = Session::new("", "medium");
        apply(&mut edit, serde_json::json!({"type": "harness_user", "text": "Rewrite the config."}), 0.0);
        let new: String = (1..=60).map(|i| format!("line {i}\n")).collect();
        apply(&mut edit, serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "e1", "name": "edit", "input": {"path": "config.toml", "old": "x", "new": new}}]}}), 1_000.0);
        let rows = rows_of(&frame(&edit, &View { asking: Some("edit: config.toml".into()), open: [1].into(), ..live_view() }, 120, 34).0).join("\n");
        assert!(rows.contains("line 60") && !rows.contains("waits for your answer") && rows.contains("Allow this edit?  config.toml"), "{rows}");
        apply(&mut s, serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c0", "content": "ALTER TABLE"}]}}), 2_000.0);
        let (b, area) = frame(&s, &live_view(), 120, 34);
        assert!(!rows_of(&b).concat().contains("Allow this command?") && area.y == 2, "answered: the stream from the panel's top");
    }

    /// Design review 14, D11: zen's one row says the share of the session's input read from the cache after the cost, in
    /// the row's quiet colour ("87% cached", as the window says it); it is the first part to go where the row is short (the
    /// plan stays on the row), and there is none before anything is read from a cache.
    #[test]
    fn zen_says_the_cache_share_after_the_cost() {
        let mut s = Session::new("", "medium");
        s.model = "claude-opus-5-5".into();
        s.usage = crate::session::Usage { input: 300, cache_write: 1_000, cache_read: 8_700, output: 500 };
        let v = View { design: Design::Zen, ..live_view() };
        let top = |s: &Session, w: u16| frame(s, &v, w, 24).0;
        let b = top(&s, 100);
        let row = &rows_of(&b)[0];
        let at = row.find(&format!("{}   87% cached", cost_str(&s))).unwrap_or_else(|| panic!("{row}"));
        let x = (row[..at].chars().count() + cost_str(&s).chars().count() + 3) as u16;
        assert_eq!((b[(x, 0)].symbol(), b[(x, 0)].fg), ("8", Design::Zen.theme().dim), "{row}");
        let row = &rows_of(&top(&s, 40))[0];
        assert!(row.contains(&cost_str(&s)) && row.contains("Opus") && !row.contains("cached"), "narrow: the share goes first: {row}");
        s.limits = Some((1.0, 33.0));
        let rows = rows_of(&top(&s, 100));
        assert!(rows[0].contains("87% cached   Claude 5h 1%  wk 33%"), "{}", rows[0]);
        // cache share stays protected on row 0 while plan wraps onto row 1 when both don't fit on one line
        let rows = rows_of(&top(&s, 66));
        assert!(rows[0].contains("87% cached") && rows[1].contains("wk 33%"), "cache share protected before wrapping plan: {rows:#?}");
        for w in 56..=60 {
            let rows = rows_of(&top(&s, w));
            assert!(rows[1].contains("wk 33%"), "{w}: {rows:#?}");
        }
        // 100 only when all of it was read from the cache, else to a tenth of a percent matching Desktop (pct1/pctText)
        s.limits = None;
        for (input, read, want) in [(40, 9_960, "99.6% cached"), (0, 5_000, "100% cached"), (100_000, 10, "0.1% cached")] {
            s.usage = crate::session::Usage { input, cache_read: read, ..Default::default() };
            assert!(rows_of(&top(&s, 100))[0].contains(want), "{want}: {}", rows_of(&top(&s, 100))[0]);
        }
        for usage in [crate::session::Usage::default(), crate::session::Usage { input: 5_000, output: 100, ..Default::default() }] {
            s.usage = usage;
            assert!(!rows_of(&top(&s, 100))[0].contains("cached"), "nothing read from a cache: no share");
        }
    }

    #[test]
    fn review23_cli_markdown_thinking_done_zen_and_brand_fixes() {
        let th = Design::Zen.theme();
        // C1: brand sync (Ai accent, SWE/MiMo model names)
        assert_eq!(DARK.accent, hex(0x86b9db));
        assert_eq!(LIGHT.accent, hex(0x1d5f86));
        assert_eq!(pretty_model("swe-2-1-medium"), "SWE 2.1 Medium");
        assert_eq!(pretty_model("mimo-v2.6-pro"), "MiMo V2.6 Pro");
        // C3: **`code`** bold-code nesting must NOT turn the rest of the sentence bold
        let spans = inline("**`src/calc.py`** now returns the sum.", th);
        let code_sp = spans.iter().find(|s| s.content == "src/calc.py").unwrap();
        let rest_sp = spans.iter().find(|s| s.content.contains("now returns")).unwrap();
        assert!(code_sp.style.add_modifier.contains(Modifier::BOLD) && code_sp.style.bg == Some(th.field));
        assert!(!rest_sp.style.add_modifier.contains(Modifier::BOLD), "trailing prose stayed plain: {spans:?}");
        // C2: Zen empty composer shows cursor, vim mode, and cold-cache warning
        let mut s = Session::new("", "medium");
        s.activity = Activity::Ready;
        let v = View { design: Design::Zen, vim: "NORMAL", cold: crate::session::Cold { tokens: 120_000, ..Default::default() }, ..live_view() };
        let rows = rows_of(&frame(&s, &v, 100, 20).0);
        let comp = rows.iter().rev().find(|r| r.contains(" › ")).unwrap();
        assert!(comp.contains("NORMAL  auto") && !comp.contains('▍') && comp.contains("cache cold"), "{comp}");
        // C5: Done summary colors +added green (th.ok) and −removed red (th.err) separately
        let mut sd = Session::new("", "medium");
        sd.blocks.push(Block::Done(crate::session::Summary {
            made: false,
            tests: None,
            ended_at: None, cut: false, need: None, settling: None, heard: vec![], helped: vec![], ok: true, secs: 2.0, turns: 1, compaction: false, cost: 0.0, usage: Default::default(), stopped: false,
            routed_chat: false, run_cost: Some(0.0), run_usage: Default::default(), estimate: false, basis: Default::default(), uncounted: 0, sub_calls: 0,
            changes: vec![crate::session::FileChange { path: "src/calc.py".into(), added: 1, removed: 2, ..Default::default() }], bill: None,
        }));
        let (buf, _) = frame(&sd, &View { design: Design::Zen, ..live_view() }, 100, 20);
        let rs = rows_of(&buf);
        let dy = rs.iter().position(|r| r.contains("✓ Done")).unwrap() as u16;
        let px = rs[dy as usize].chars().position(|c| c == '+').unwrap() as u16;
        let mx = rs[dy as usize].chars().position(|c| c == '−').unwrap() as u16;
        assert_eq!((buf[(px, dy)].fg, buf[(mx, dy)].fg), (th.ok, th.err));
        // C6: Thinking block unfolds reasoning text when expanded
        let mut st_sess = Session::new("", "medium");
        st_sess.blocks.push(Block::Thinking { tokens: 42, live: false, exact: true, text: "Inspecting calc.py line 2.".into() });
        let folded = rows_of(&frame(&st_sess, &View { design: Design::Cockpit, expand_all: false, ..live_view() }, 100, 20).0).join("\n");
        let opened = rows_of(&frame(&st_sess, &View { design: Design::Cockpit, expand_all: true, ..live_view() }, 100, 20).0).join("\n");
        assert!(!folded.contains("Inspecting calc.py") && opened.contains("Inspecting calc.py line 2."));
        // C7: Half-block Stroke Order logo renders cleanly with zero generic kanji anywhere
        let logo_text: String = logo_tile().iter().map(|s| s.content.as_ref()).collect();
        assert!(logo_text.contains("▄▄▄") && logo_text.contains("▀▀▀▀") && !logo_text.contains('手'));
    }

    /// No middle dot joining tazuna's own text (the user, 2026-11-27): one row says its joins with spacing, wrapped text
    /// with commas (a wrap keeps one space between words), the provider pane its reasons a line each, a notice commas
    /// opened or closed; a command and a message stay as they came. A gap's spaces never start a wrapped row. (A notice's
    /// "·" bullet is a mark.)
    #[test]
    fn tazunas_own_text_has_no_middle_dot_and_verbatim_text_stays() {
        let th = Design::Cockpit.theme();
        let screen = |w: u16, h: u16, draw: &dyn Fn(&mut Frame)| {
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            term.draw(|f| draw(f)).unwrap();
            rows_of(term.backend().buffer())
        };
        // a tool's calls: the title spaced, the command as it ran
        let p = ListPanel { title: "bash ×1   0.4 s in all   0.4 s a call   longest 0.4 s".into(), head: String::new(), rows: vec![("  1    0.4 s  ✓  echo 'a · b'".into(), Tone::Plain)],
            scroll: 0, links: vec![None], link_from: 17, hscroll: 0, details: vec![Some("echo 'a · b'".into())], open: [0].into(), pending: false };
        let rows = screen(100, 12, &|f| { draw_list(f, &p, th, 0.0, f.area()); });
        assert!(rows[0].contains("0.4 s in all   0.4 s a call") && !rows[0].contains('·') && rows.iter().filter(|r| r.contains("echo 'a · b'")).count() == 2, "{}", rows.join("\n"));
        // /login: a provider's note wrapped with commas
        let p = LoginPanel { filter: String::new(), rows: vec![("Kimi".into(), "not logged in".into(), "its terms bar other harnesses, use at your own risk".into())], selected: 0, form: None, ..Default::default() };
        let rows = screen(60, 20, &|f| { draw_login(f, &p, th, f.area()); }).join("\n");
        assert!(rows.contains("its terms bar other harnesses, use at your own risk") && !rows.contains('·'), "{rows}");
        // a question's reason, wrapped with commas
        let text: Vec<String> = asking_rows("bash: ls  (once only: outside the project, the agent asked twice)", th, 98, false, false, (0, "")).iter().map(|l| l.to_string()).collect();
        assert_eq!(text[1], "   outside the project, the agent asked twice");
        // /model: the details with commas, the effort step's label too, the provider's reasons a line each
        let row = ModelRow { label: "deepseek-v4.1-flash-1017 (fast)".into(), provider: String::new(), place: "SubRouter (kriora)".into(), price: "0.0387 / 0.194".into(),
            note: "cached 81%, checked today".into(), bench: "6.8 (308)".into(), aa: "32".into(), state: 0, current: false, stale: false, why: String::new(), ..Default::default() };
        let mut p = ModelsPanel { rows: vec![row], selected: 0, filter: String::new(), groups: vec![("All models".into(), 1, true, String::new()), ("SubRouter".into(), 1, true, String::new())],
            group: 1, in_models: true, effort: None };
        let text = screen(120, 30, &|f| { draw_models(f, &p, th, f.area()); }).join("\n");
        assert!(text.contains("deepseek-v4.1-flash-1017 (fast), $0.0387 / $0.194 per M tokens (in / out), bench 6.8 (308), AA 32") && text.contains("SubRouter (kriora)")
            && text.contains("cached 81%, checked today") && !text.contains('·'), "{text}");
        // a warning that ends a sentence starts the next part ("…own risk., on your Devin subscription", the user,
        // 2026-12-01); a promotion's price said as it is, not in dollars
        let devin = ModelRow { label: "SWE-2.1".into(), provider: String::new(), place: "Devin".into(), price: "free until Dec 9".into(),
            note: "Cognition may suspend the account. Use at your own risk. On your Devin subscription, not checked yet: effort levels, cache and quality not measured".into(),
            bench: String::new(), aa: String::new(), state: 0, current: false, stale: false, why: String::new(), ..Default::default() };
        let mut d = ModelsPanel { rows: vec![devin], selected: 0, filter: String::new(), groups: p.groups.clone(), group: 1, in_models: true, effort: None };
        let text = screen(200, 30, &|f| { draw_models(f, &d, th, f.area()); }).join("\n");
        assert!(text.contains("SWE-2.1, free until Dec 9\n") || text.contains("SWE-2.1, free until Dec 9 "), "{text}");
        assert!(text.contains("Use at your own risk. On your Devin subscription, not checked yet: effort levels") && !text.contains(".,"), "{text}");
        d.rows[0].price = "5 / 25".into();
        assert!(screen(200, 30, &|f| { draw_models(f, &d, th, f.area()); }).join("\n").contains("SWE-2.1, $5 / $25 per M tokens (in / out)"));
        assert_eq!(commas("a! · b · c? · d. · e"), "a! B, c? D. E");
        p.effort = Some(("deepseek-v4.1-flash-1017 (fast)".into(), vec!["high".into(), "max".into()], 1, "↑↓ effort   enter use   esc models", String::new()));
        let text = screen(120, 30, &|f| { draw_models(f, &p, th, f.area()); }).join("\n");
        assert!(text.contains("deepseek-v4.1-flash-1017 (fast)   effort") && !text.contains('·'), "{text}");
        (p.effort, p.in_models, p.groups[1]) = (None, false, ("Kimi".into(), 1, false, "no KIMI_API_KEY in this terminal\nits terms bar other harnesses".into()));
        let rows = screen(120, 30, &|f| { draw_models(f, &p, th, f.area()); });
        let at = rows.iter().position(|r| r.contains("no KIMI_API_KEY in this terminal")).unwrap_or_else(|| panic!("{}", rows.join("\n")));
        assert!(rows[at + 1].contains("its terms bar other harnesses") && !rows.concat().contains('·'), "{}", rows.join("\n"));
        // a notice: closed with commas, opened as it came
        let mut s = Session::new("", "medium");
        apply(&mut s, serde_json::json!({"type": "harness_info", "text": "route: on · general questions inside a project are answered as a chat"}), 0.0);
        let closed = rows_of(&frame(&s, &View { design: Design::Zen, ..live_view() }, 100, 12).0).join("\n");
        assert!(closed.contains("· route: on, general questions") && !closed.contains("on · general"), "the bullet, no joiner: {closed}");
        let opened = rows_of(&frame(&s, &View { design: Design::Zen, open: [0].into(), ..live_view() }, 100, 12).0).join("\n");
        assert!(opened.contains("route: on, general questions") && !opened.contains("on · general"), "{opened}");
        // a gap's spaces do not start the next row, whether the word before it ends one column short of the edge or at it
        let rows: Vec<String> = wrap(Line::from("aaaa   bbbb"), 5, &[]).iter().map(|l| l.to_string()).collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1], "bbbb", "{rows:?}");
        let rows: Vec<String> = wrap(Line::from("· route: on   general questions"), 11, &[Span::raw("  ")]).iter().map(|l| l.to_string()).collect();
        assert!(rows.iter().skip(1).all(|r| !r.starts_with("   ")), "{rows:?}");
    }

    /// Cockpit's context panel in its 38 columns: each row whole, joined by spacing, with no middle dot (2026-11-29: "expired
    /// (5m) · next re-reads 120.0k" ran past the panel's edge).
    #[test]
    fn the_context_panel_fits_its_column() {
        use crate::session::Usage;
        let mut s = Session::new("", "medium");
        s.model = "claude-opus-5-5".into();
        s.usage = Usage { input: 1_200, cache_write: 9_500, cache_read: 71_000, output: 0 };
        s.turn_usage = vec![Usage { input: 100, cache_write: 60_000, ..Default::default() }, Usage { input: 100, cache_write: 50_000, cache_read: 10_000, output: 0 },
            Usage { input: 100, cache_write: 2_000, cache_read: 58_000, output: 0 }];
        (s.context, s.context_window, s.cache_ttl_ms, s.last_call_ms) = (120_000, Some(200_000), Some(300_000.0), Some(0.0));
        let rows = rows_of(&frame(&s, &View { clock_ms: 400_000.0, ..live_view() }, 120, 34).0);
        for want in ["cache read  71.0k 86.9%   last 97%", "cache write 9.5k   1 miss", "cache (5m)  cold, re-reads 120.0k  │"] {
            assert!(rows.iter().any(|r| r.contains(want)), "{want}: {}", rows.join("\n"));
        }
        assert!(!rows.concat().contains('·'), "{}", rows.join("\n"));
    }

    /// The rail's rows alone, and its areas.
    fn rail_of(s: &Session, v: &View, w: u16, h: u16) -> (Vec<String>, Areas) {
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        let mut areas = Areas::default();
        term.draw(|f| areas = draw(f, s, v)).unwrap();
        let b = term.backend().buffer();
        let from = w - (w - 92).clamp(38, 56);
        ((1..h).map(|y| (from..w).map(|x| b[(x, y)].symbol()).collect::<String>()).take_while(|r| !r.starts_with('─')).collect(), areas)
    }

    /// A long conversation: every figure as wide as it gets, twelve tools (three of MCP servers), nine files.
    fn long_session() -> (Session, View) {
        use crate::session::Usage;
        let mut s = Session::new("", "medium");
        s.model = "claude-opus-5-6".into();
        s.turns = 2_023;
        s.turn_usage = (0..2_023).map(|i| Usage { input: 9, cache_write: 9_000, cache_read: 800_000, output: 300 + 11_000 * (i % 3) }).collect();
        s.usage = Usage { input: 18_207, cache_write: 18_207_000, cache_read: 1_618_400_000, output: 22_900_000 };
        s.calls.push(crate::session::CallTime { ttft_ms: Some(12_300.0), gen_ms: 10_000.0, out: 12_000, total_ms: 11_500.0 });
        (s.context, s.context_window, s.cache_ttl_ms, s.last_call_ms, s.exact_cost) = (912_345, Some(1_000_000), Some(3_600_000.0), Some(0.0), Some(1_234.56));
        s.limits = Some((100.0, 100.0));
        s.limits_at = Some(crate::session::unix_now() - 23 * 3600);
        for (k, name) in ["Read", "Edit", "Bash", "mcp__github__create_issue_comment", "mcp__github__search", "mcp__linear__search", "Agent", "Grep", "Glob", "Write", "WebFetch", "TodoWrite"].into_iter().enumerate() {
            for i in 0..(k * 37 % 130 + 1) {
                s.blocks.push(Block::Tool(Tool { id: format!("{k}-{i}"), name: name.into(), input: serde_json::json!({}), result: Some("ok".into()), error: name == "Bash" && i < 12, started_ms: 0.0, done_ms: Some(if name == "Agent" { 359_000.0 } else { 59_900.0 }), sub: None, at: None, tests: None, word: None, lines: None }));
            }
        }
        let v = View { clock_ms: 0.0, since_ms: -445_860_000.0, changed: (0..9).map(|i| Changed { path: format!("services/api-gateway/src/routes/{i}_handlers_of_the_edge.rs"), added: 1_200 + i, removed: 340, from: None, diff: None }).collect(), ..live_view() };
        (s, v)
    }

    /// Review 40: nothing in the rail is cut, at any size: each row ends inside the frame, with its last word or number
    /// whole; what is left out is counted; the parts stay in their order.
    #[test]
    fn the_rail_cuts_no_number_and_counts_what_it_leaves_out() {
        let (s, v) = long_session();
        let tools = 12;
        for w in [110u16, 120, 131, 148, 200] {
            for h in 26..=64u16 {
                let (rows, areas) = rail_of(&s, &v, w, h);
                let all = rows.join("\n");
                let at = |what: &str| rows.iter().position(|r| r.contains(what)).unwrap_or_else(|| panic!("{w}x{h}: {what}\n{all}"));
                assert!(rows.iter().all(|r| r.starts_with(['╭', '│', '├', '╰']) && r.ends_with(['╮', '│', '┤', '╯'])), "{w}x{h}:\n{all}");
                let order = ["╭ session ─", "├ cost   /usage ─", "├ context 91% ━", "├ tokens   click ─", "├ tools   click ─", "├ files   click ─"].map(at);
                assert!(order.is_sorted(), "{w}x{h}: {order:?}\n{all}");
                // the figures that matter most are whole at every size
                for want in ["elapsed 123h 51m ", "≈$1234.56", "Claude 5h 100%  wk 100%  23h ago ", "912.3k of 1M ", "cache read  1.62B 98", "last 99% ", "cache write 18.2M ", "↑ 1.64B sent  ↓ 22.9M out ", "1200 t/s writing   1043 end to end ", "12.3 s to first token ", "9 files +10836 −3060 "] {
                    let want = if want.starts_with('≈') { &want['≈'.len_utf8()..] } else { want };
                    assert!(all.contains(want), "{w}x{h}: {want}\n{all}");
                }
                // each tool on screen has its unit to the last, the ones that are not are counted
                let shown = areas.tool_rows.iter().filter(|(_, name)| !name.is_empty()).count();
                for (r, name) in &areas.tool_rows {
                    if name.is_empty() {
                        // what is left out is one click away
                        assert!(rows[r.y as usize - 1].contains(&format!("+{} more", tools - shown)), "{w}x{h}: {all}");
                        continue;
                    }
                    let row = &rows[r.y as usize - 1];
                    assert!(row.contains(" 59.9 s │") || (name == "Agent" && row.contains("6.0m │")), "{w}x{h}: {row}");
                }
                assert!(shown >= 1 && (shown == tools || all.contains(&format!("+{} more   ", tools - shown))), "{w}x{h}: {shown} shown\n{all}");
                // two servers' tools of one name are told apart
                if shown == tools { assert!(all.contains("github sea") && all.contains("linear sea") && all.contains("create_iss"), "{all}"); }
                let names = rows.iter().filter(|r| r.contains("_handlers_of_the_edge.rs") || r.contains("of_the_edge.rs")).count();
                if h >= 34 { assert!(names == 9 || all.contains(&format!("+{} more ", 9 - names)), "{w}x{h}: {names} files\n{all}"); }
            }
        }
        // the call under the mouse is named at every size, also where the chart's caption gave way
        for h in 26..=64u16 {
            let (rows, _) = rail_of(&s, &View { hover_call: Some(2_000), ..View { changed: v.changed.clone(), ..live_view() } }, 120, h);
            assert_eq!(rows.iter().filter(|r| r.contains("#2001 22.3k out ")).count(), 1, "120x{h}:\n{}", rows.join("\n"));
        }
        // with its wait and its speed where both fit, else its speed: no "60 t" at the edge
        let mut one = Session::new("", "medium");
        let text = serde_json::json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "a word ".repeat(637)}});
        one.apply(&serde_json::json!({"type": "stream_event", "event": {"type": "message_start"}}), 0.0);
        (0..20).for_each(|i| one.apply(&serde_json::json!({"type": "stream_event", "event": text}), 12_300.0 + i as f64 * 1_300.0));
        one.apply(&serde_json::json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 3, "output_tokens": 22_300}}}), 37_078.0);
        for (w, want) in [(120, "#1 22.3k out   900 t/s "), (148, "#1 22.3k out   12.3 s first   900 t/s ")] {
            let (rows, _) = rail_of(&one, &View { hover_call: Some(0), ..live_view() }, w, 34);
            assert!(rows.iter().any(|r| r.contains(want)), "{w}: {}", rows.join("\n"));
        }
        // the gauge reads without colour: a heavy line as long as the share
        let (rows, _) = rail_of(&s, &v, 120, 40);
        let rule = rows.iter().find(|r| r.contains("context")).unwrap();
        let (full, rest) = (rule.matches('━').count(), rule.matches('─').count());
        assert_eq!((full * 100 + (full + rest) / 2) / (full + rest), 91, "{rule}");
    }

    /// Before the first call the rail says what is known and no zeros; each part comes under those that are there.
    #[test]
    fn the_rail_shows_a_part_once_it_has_something_to_say() {
        let mut s = Session::new("", "medium");
        s.model = "claude-opus-5-6".into();
        let mut v = live_view();
        let titles = |rows: &[String]| rows.iter().enumerate().filter(|(_, r)| r.starts_with(['╭', '├'])).map(|(y, r)| (y, r.trim_start_matches(['╭', '├', ' ']).split([' ', '─']).next().unwrap().to_string())).collect::<Vec<_>>();
        let (rows, areas) = rail_of(&s, &v, 120, 34);
        let all = rows.join("\n");
        assert_eq!(titles(&rows).iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["session", "cost"], "{all}");
        assert!(all.contains("no spend yet") && all.contains("Context, tokens, tools and files  ") && all.contains("show here once there are any. ") && !all.contains("none yet") && !all.contains("0%") && !all.contains(" 0 "), "{all}");
        assert!(areas.tokens.is_none() && areas.files.is_none() && areas.tool_rows.is_empty() && areas.cost.is_some());
        // the first call begins, ends, runs a tool, changes a file: every title above stays on its row
        let mut before = titles(&rows);
        let steps: [(serde_json::Value, &str); 4] = [(serde_json::json!({"type": "stream_event", "event": {"type": "message_start"}}), "tokens"),
            (serde_json::json!({"type": "stream_event", "event": {"type": "message_delta", "usage": {"input_tokens": 3, "cache_creation_input_tokens": 14_000, "output_tokens": 90, "cache_creation": {"ephemeral_1h_input_tokens": 14_000}}}}), "tokens"),
            (serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c1", "name": "Edit", "input": {"file_path": "a.rs", "old_string": "a", "new_string": "b"}}]}}), "tools"),
            (serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "c1", "content": "ok"}]}}), "files")];
        for (k, (e, newest)) in steps.into_iter().enumerate() {
            s.apply(&e, 100.0 * k as f64);
            if newest == "files" { v.changed = vec![Changed { path: "a.rs".into(), added: 1, removed: 1, from: None, diff: None }]; }
            let (rows, _) = rail_of(&s, &v, 120, 40);
            let now = titles(&rows);
            assert!(now.len() >= before.len() && now[..before.len()] == before[..] && now.last().unwrap().1 == newest, "{before:?} then {now:?}: {}", rows.join("\n"));
            before = now;
        }
        // a replay opens nothing: its titles promise no click
        v.live = false;
        assert!(!rail_of(&s, &v, 120, 40).0.concat().contains("click"));
    }

    #[test]
    fn a_model_on_this_machine_says_so() {
        let mut s = Session::new("", "");
        (s.provider, s.price_m) = (Some("LM Studio".into()), Some((0.0, 0.0, 0.0)));
        let all = rail_of(&s, &live_view(), 120, 34).0.join("\n");
        assert!(all.contains("free") && all.contains("│ on this machine ") && !all.contains("no balance"), "{all}");
    }

    #[test]
    fn token_counts_change_their_unit_where_they_round_up() {
        assert_eq!([999, 1_000, 999_949, 999_950, 1_234_567, 9_994_999, 9_995_000, 127_108_566, 999_949_999, 999_950_000, 1_310_000_000].map(human),
            ["999", "1.0k", "999.9k", "1.00M", "1.23M", "9.99M", "10.0M", "127.1M", "999.9M", "1.00B", "1.31B"]);
    }

    /// A picker's panel drawn on `w`x`h`: its rows, and what is under each place in it (review 41).
    fn picker(w: u16, h: u16, v: &View) -> (Vec<String>, Areas) {
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        let mut areas = Areas::default();
        term.draw(|f| areas = draw(f, &Session::new("", ""), v)).unwrap();
        (rows_of(term.backend().buffer()), areas)
    }
    fn under(rows: &[String], r: Rect) -> String {
        rows[r.y as usize].chars().skip(r.x as usize).take(r.width as usize).collect()
    }
    const SIZES: [(u16, u16); 8] = [(30, 10), (40, 12), (60, 20), (69, 24), (70, 24), (80, 24), (100, 30), (200, 50)];

    #[test]
    fn headings_stand_over_their_rows_wherever_the_list_is() {
        // rows 0-1 in no group, 2-6 in a, 7 in b, 8-19 in c
        let group = |i: usize| match i { 0..=1 => None, 2..=6 => Some('a'), 7 => Some('b'), _ => Some('c') };
        let all = with_heads(20, &group);
        assert_eq!(all.len(), 23);
        assert_eq!(all[..5], [(0, false), (1, false), (2, true), (2, false), (3, false)]);
        for room in 1..25 {
            for at in (0..20).chain((0..20).rev()) {
                let v = heads_in_view(3, &all, &group, at, room);
                assert!(v.len() <= room && v.contains(&(at, false)), "{room} {at}: {v:?}");
                // every row that shows has its group's name above it, once there is room for one
                if room > 2 {
                    for (k, l) in v.iter().enumerate().filter(|(_, l)| !l.1 && group(l.0).is_some()) {
                        assert!(v[..k].iter().any(|h| h.1 && group(h.0) == group(l.0)), "{room} {at}: {l:?} under no name in {v:?}");
                    }
                }
            }
        }
        assert_eq!(with_heads(3, &|_| None::<u8>), [(0, false), (1, false), (2, false)]);
        assert!(heads_in_view(3, &[], &group, 0, 5).is_empty());
    }

    #[test]
    fn a_long_search_shows_where_the_typing_is() {
        assert_eq!(typed_end("deepseek", 8), "deepseek");
        assert_eq!(typed_end("a very long search", 9), "…g search");
        assert_eq!(typed_end("設定ページの検索", 7), "…の検索");
        assert_eq!(typed_end("", 3), "");
        for (w, h) in SIZES {
            let models = ModelsPanel { filter: "deepseek and a search that is far longer than any window is wide ".repeat(3) + "END", rows: vec![], selected: 0, groups: vec![("All models".into(), 0, true, String::new())], group: 0, in_models: true, effort: None };
            let login = LoginPanel { filter: models.filter.clone(), selected: usize::MAX, ..Default::default() };
            let resume = SessionsPanel { filter: Some(models.filter.clone()), total: 3, ..Default::default() };
            let naming = SessionsPanel { rows: vec!["1m\t1 msg\tone\topus".into()], groups: vec![String::new()], rename: Some(models.filter.clone()), ..Default::default() };
            for (n, v) in [("model", View { models: Some(models), ..live_view() }), ("login", View { login: Some(login), ..live_view() }), ("resume", View { sessions: Some(resume), ..live_view() }), ("name", View { sessions: Some(naming), ..live_view() })] {
                let (rows, _) = picker(w, h, &v);
                assert!(rows.iter().any(|r| r.contains("END▍")), "{n} {w}x{h}: {rows:#?}");
            }
        }
    }

    fn model_row(provider: &str, state: u8, same: Option<usize>) -> ModelRow {
        ModelRow { label: "DeepSeek V4.1 Flash 1017".into(), provider: provider.into(), place: format!("{provider}'s own servers"), price: "0.0387 / 0.0039 / 0.194".into(), note: "cached 81%, checked today".into(), state, same,
            why: match state { 1 => format!("no {provider} key. Two ways: make one in your account with tested providers for each model (it needs your account's access token); or bring your own key: /login, or set its variable (its provider settings decide where a model without a list lands)"), _ => String::new() },
            levels: "effort low to max".into(), ..Default::default() }
    }

    /// Every size: one model's providers under its name, each named; the list keeps half the height; a click's place is the
    /// row it says; a narrow window shows the pane the keys are in.
    #[test]
    fn the_model_list_reads_at_every_size() {
        let names = ["SubRouter", "Mistral", "Alibaba Token Plan", "Alibaba Token Plan China", "DeepInfra", "Novita", "Chutes", "Baseten"];
        let mut p = ModelsPanel { rows: names.iter().map(|n| model_row(n, 1, Some(7))).chain([ModelRow { label: "Kimi K4".into(), provider: "Moonshot".into(), ..model_row("Moonshot", 0, None) }]).collect(), selected: 2, filter: "e".into(),
            groups: [("All models", true), ("DeepInfra", true), ("SubRouter", false), ("Novita", false)].map(|(n, ok)| (n.to_string(), 9, ok, if ok { String::new() } else { "no key".into() })).to_vec(), group: 0, in_models: true, effort: None };
        for (w, h) in SIZES {
            p.in_models = true;
            let v = View { models: Some(ModelsPanel { rows: std::mem::take(&mut p.rows), groups: p.groups.clone(), filter: p.filter.clone(), effort: None, ..p }), ..live_view() };
            let (rows, areas) = picker(w, h, &v);
            let shown: Vec<(usize, String)> = areas.hits.iter().filter_map(|(r, h)| match h { Hit::Row(i) => Some((*i, under(&rows, *r))), _ => None }).collect();
            let least = match h { 10 => 2, 12 => 3, 20 => 4, 24 => 6, _ => 8 };
            assert!(shown.len() >= least, "{w}x{h}: {} rows: {rows:#?}", shown.len());
            for (i, text) in &shown {
                assert!(text.contains(&names.get(*i).unwrap_or(&"Kimi K4").chars().take(if w < 40 { 4 } else { 6 }).collect::<String>()), "{w}x{h}: {i} is {text:?}");
                assert_eq!(text.contains('›'), *i == 2, "{w}x{h}: {text}");
            }
            assert!(rows.iter().any(|r| r.contains("DeepSeek V4.1") && r.contains(" 8") && !r.contains("0.039")), "{w}x{h}: the model's name over its providers: {rows:#?}");
            if w >= 60 {
                let read = rows.join(" ").replace(['│', '┃'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
                assert!(read.contains("effort low to max"), "{w}x{h}: {rows:#?}");
                let cells: Vec<&String> = shown.iter().map(|s| &s.1).filter(|t| t.contains("Alibaba")).collect();
                assert!(cells.len() == 2 && cells[1].contains("China"), "{w}x{h}: two providers read alike: {cells:?}");
            }
            let q = v.models.unwrap();
            assert_eq!(areas.hits.iter().any(|(_, h)| matches!(h, Hit::Group(_))), w >= 74, "{w}x{h}: two panes only where both fit");
            // the keys in the providers: a narrow window shows those, alone
            let v = View { models: Some(ModelsPanel { in_models: false, group: 1, ..q }), ..live_view() };
            let (rows, areas) = picker(w, h, &v);
            let on = areas.hits.iter().find(|(_, h)| *h == Hit::Group(1)).map(|(r, _)| under(&rows, *r));
            assert!(on.as_ref().is_some_and(|t| t.contains("›● DeepInfra")), "{w}x{h}: {on:?} {rows:#?}");
            assert_eq!(areas.hits.iter().any(|(_, h)| matches!(h, Hit::Row(_))), w >= 74, "{w}x{h}");
            assert!(rows.iter().any(|r| r.contains("esc closes")), "{w}x{h}: the way out: {rows:#?}");
            p.rows = v.models.unwrap().rows;
        }
    }

    /// What a switch costs is on screen before it is confirmed, at every size (at 60x20 it ended at "the next").
    #[test]
    fn the_effort_step_shows_every_level_and_the_price() {
        let price = "Enter again to switch: the next message re-reads ~514k tokens without the cache (≈$4.11 of plan usage).";
        for (w, h) in &SIZES[1..] {
            for at in 0..7 {
                let levels: Vec<String> = ["none", "minimal", "low", "medium", "high", "xhigh", "max"].map(String::from).to_vec();
                let p = ModelsPanel { rows: vec![], selected: 0, filter: String::new(), groups: vec![("All models".into(), 1, true, String::new())], group: 0, in_models: true, effort: Some(("Opus 5.6".into(), levels.clone(), at, "↑↓ move   enter uses it   esc closes", price.into())) };
                let (rows, areas) = picker(*w, *h, &View { models: Some(p), ..live_view() });
                let text = rows.iter().map(|r| r.trim_matches(['│', ' '])).collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
                assert!(text.contains("≈$4.11"), "{w}x{h}: {rows:#?}");
                let on: Vec<String> = areas.hits.iter().filter(|(_, h)| *h == Hit::Level(at)).map(|(r, _)| under(&rows, *r)).collect();
                assert!(on.len() == 1 && on[0].contains(&format!("› {}", levels[at])), "{w}x{h} {at}: {on:?}");
            }
        }
    }

    /// Every provider's page at every size: what saving a key or signing in allows is always said, the field and the answer too.
    #[test]
    fn a_login_page_always_says_who_sees_the_code() {
        for l in crate::models::LOGINS {
            for (w, h) in &SIZES[1..] {
                for case in 0..4 {
                    let sign_in = !l.sign_in().is_empty();
                    let fm = LoginForm { name: l.name.into(), page: l.page.into(), opened: true, place: l.place.into(), example: l.example.into(), typed: 20, host: crate::models::login_hosts(l).join(" and "), var: l.vars.join(" / "), note: l.note.into(),
                        has: if case == 3 { "logged in".into() } else { String::new() }, sign_in: if sign_in { "Enter shows a code to type on its page, which opens in your browser.".into() } else { String::new() }, confirm: sign_in && case == 0,
                        removable: case == 3, asking: case == 1, said: (case == 2).then(|| (format!("{} refused this key: not saved, the one before stays. Paste another.", l.name), false)), ..Default::default() };
                    let (rows, areas) = picker(*w, *h, &View { login: Some(LoginPanel { form: Some(fm), ..Default::default() }), ..live_view() });
                    let text = rows.iter().map(|r| r.trim_matches(['│', ' '])).collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
                    assert!(text.contains("will see the code"), "{} {w}x{h} {case}: {rows:#?}", l.name);
                    assert!(text.contains("esc "), "{} {w}x{h} {case}: {rows:#?}", l.name);
                    if sign_in {
                        assert!(case != 0 || text.contains("enter: "), "{} {w}x{h}: what enter does: {rows:#?}", l.name);
                        continue;
                    }
                    assert!(text.contains("••••"), "{} {w}x{h} {case}: {rows:#?}", l.name);
                    assert!(case != 1 || text.contains("asking"), "{} {w}x{h}: {rows:#?}", l.name);
                    assert!(case != 2 || text.contains("refused this key"), "{} {w}x{h}: {rows:#?}", l.name);
                    if let Some((r, _)) = areas.hits.iter().find(|(_, h)| *h == Hit::Page) {
                        assert!(under(&rows, *r).starts_with(&l.page.chars().take(20).collect::<String>()), "{}: {:?}", l.name, under(&rows, *r));
                    }
                }
            }
        }
    }

    #[test]
    fn the_provider_list_says_which_are_yours() {
        let row = |n: &str, s: &str| (n.to_string(), s.to_string(), String::new());
        let mut p = LoginPanel { rows: [row("Claude", "subscription (the claude CLI's own login)"), row("Alibaba Token Plan China", "logged in"), row("Alibaba Token Plan", "logged in")].into_iter().chain((0..40).map(|i| row(&format!("Provider {i}"), "not logged in"))).collect(), selected: 1, yours: 3, removable: true, ..Default::default() };
        for (w, h) in &SIZES[1..] {
            for ask in [false, true] {
                p.ask = ask.then(|| "Remove Alibaba Token Plan China's key from this machine? This conversation runs on it: pick another model for its next message.".into());
                let v = View { login: Some(p), ..live_view() };
                let (rows, areas) = picker(*w, *h, &v);
                p = v.login.unwrap();
                let text = rows.join("\n");
                assert!(text.contains("yours") && text.contains("not logged in") == text.contains("more providers"), "{w}x{h}: {rows:#?}");
                assert!(areas.hits.iter().all(|(r, h)| matches!(h, Hit::Row(i) if under(&rows, *r).contains(p.rows[*i].0.split(' ').next().unwrap()))), "{w}x{h}: {rows:#?}");
                assert!(!text.contains("China") || rows.iter().any(|r| r.contains("› Alibaba") && r.contains("ina") && r.contains("logged in")), "{w}x{h}: {rows:#?}");
                let keys = if ask { "enter removes it   esc keeps it" } else if *w >= 69 { "ctrl-x removes key" } else { "enter opens" };
                assert!(text.contains(keys), "{w}x{h}: {rows:#?}");
                assert!(!ask || text.contains("Remove Alibaba"), "{w}x{h}: {rows:#?}");
            }
        }
    }

    #[test]
    fn the_saved_conversations_say_which_are_pinned_and_every_key() {
        let rows: Vec<String> = (0..20).map(|i| format!("{i}h\t{i} msg\ttitle {i}\topus")).collect();
        let v = |pins: usize, filed: bool| View { sessions: Some(SessionsPanel { rows: rows.clone(), groups: (0..20).map(|i| if filed && i == pins { "billing".into() } else { String::new() }).collect(), pins, total: 20, ..Default::default() }), ..live_view() };
        for (w, h) in &SIZES[1..] {
            let (r, areas) = picker(*w, *h, &v(2, false));
            let at = |what: &str| r.iter().position(|l| l.contains(what)).unwrap_or_else(|| panic!("{w}x{h}: no {what}: {r:#?}"));
            assert!(at("pinned") < at("title 0") && at("title 1") < at("newest first") && at("newest first") < at("title 2"), "{w}x{h}: {r:#?}");
            assert!(areas.hits.iter().all(|(a, h)| matches!(h, Hit::Row(i) if under(&r, *a).contains(&format!("title {i}")))), "{w}x{h}: {r:#?}");
            // every key is told, in the frame or over the list (d was at no width)
            let text = r.join(" ");
            assert!(["remove", "rename", "move", "find", "fresh"].iter().all(|k| text.contains(k)) && text.contains("enter opens"), "{w}x{h}: {r:#?}");
            let filed = picker(*w, *h, &v(2, true)).0.join("\n");
            assert!(filed.contains("billing") && !filed.contains("newest first\n"), "{w}x{h}: {filed}");
            assert!(!picker(*w, *h, &v(0, false)).0.join("\n").contains("pinned"), "nothing pinned: no heading");
        }
    }

    #[test]
    fn the_row_under_the_mouse_is_lifted_and_only_that() {
        let th = Design::Cockpit.theme();
        let at = |over: Option<(u16, u16)>| {
            let v = View { rewind: Some(RewindPanel { items: (0..5).map(|i| format!("message {i}")).collect(), selected: 1, far: false }), over, ..live_view() };
            let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
            let mut areas = Areas::default();
            term.draw(|f| areas = draw(f, &Session::new("", ""), &v)).unwrap();
            (term.backend().buffer().clone(), areas)
        };
        let (plain, areas) = at(None);
        assert_eq!(areas.hits.iter().map(|h| h.1).collect::<Vec<_>>(), (0..5).map(Hit::Row).collect::<Vec<_>>());
        assert!(areas.picker.is_some_and(|f| areas.hits.iter().all(|(r, _)| f.contains(ratatui::layout::Position::new(r.x, r.y)))));
        for (i, (r, _)) in areas.hits.iter().enumerate() {
            let (lit, _) = at(Some((r.x + 9, r.y)));
            let changed: Vec<(u16, u16)> = (0..30).flat_map(|y| (0..100).map(move |x| (x, y))).filter(|&p| plain[p] != lit[p]).collect();
            // the picked row keeps its fill
            assert_eq!(changed.is_empty(), i == 1, "{i}");
            assert!(changed.iter().all(|&(x, y)| y == r.y && (r.x..r.right()).contains(&x) && lit[(x, y)].bg == th.surface), "{i}: {changed:?}");
        }
        let (off, _) = at(Some((0, 0)));
        assert_eq!(off, plain);
        // with nothing open there is no picker to click in
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
        term.draw(|f| { let a = draw(f, &Session::new("", ""), &live_view()); assert!(a.picker.is_none() && a.hits.is_empty()); }).unwrap();
    }

    /// `/resume` with the user's other computers over it: which one's list it is, what is said of that one, and only the keys
    /// that do something there.
    #[test]
    fn resume_shows_the_other_computers_and_the_keys_that_work_there() {
        let shown = |p: SessionsPanel, w: u16, h: u16| {
            let (mut term, mut hits) = (ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap(), vec![]);
            term.draw(|f| hits = draw(f, &Session::new("", ""), &View { sessions: Some(p), ..live_view() }).hits).unwrap();
            (term.backend().buffer().clone(), hits)
        };
        let panel = |at: usize, rows: usize, f: &dyn Fn(&mut SessionsPanel)| {
            let make = || { let mut p = SessionsPanel { rows: (0..rows).map(|i| format!("now\t{i} msg\tChat {i}\tOpus 5.6")).collect(), groups: vec!["shop".into(); rows], shut: vec![false; rows], total: rows, computer: at, about: "What is said of it.".into(),
                computers: vec![Computer { name: "This Mac".into(), asks: true, ..Default::default() }, Computer { name: "PC 1".into(), works: true, ..Default::default() }, Computer { name: "Laptop".into(), off: true, ..Default::default() }], ..Default::default() }; f(&mut p); p };
            let mut all = vec![];
            for (w, h) in [(112, 30), (60, 24), (34, 12)] {
                let (b, hits) = shown(make(), w, h);
                let text = (0..h).map(|y| (0..w).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>().join("\n");
                // each computer is there to click on, where its name stands
                let places: Vec<String> = hits.iter().filter_map(|(r, h)| matches!(h, Hit::Group(_)).then(|| (r.x..r.right()).map(|x| b[(x, r.y)].symbol()).collect::<String>())).collect();
                assert_eq!(places.len(), 3, "{w}: {text}");
                assert!(places[1].contains("PC 1") && places[2].contains("Laptop"), "{places:?}");
                all.push(text);
            }
            all.remove(0)
        };
        let keys = |t: &str| t.lines().find(|l| l.contains("esc closes")).unwrap_or_default().to_string();
        let t = panel(0, 2, &|_| {});
        assert!(t.contains("tab switches") && keys(&t).contains("p pins") && t.contains("Chat 1"), "{t}");
        let t = panel(1, 2, &|p| (p.open, p.writes) = (true, true));
        assert!(["enter opens", "n new", "r renames", "d removes", "/ find"].iter().all(|k| t.contains(k)) && !keys(&t).contains("p pins"), "{t}");
        let t = panel(1, 2, &|p| p.open = true);
        assert!(keys(&t).contains("enter opens") && !["n new", "r renames", "d removes"].iter().any(|k| t.contains(k)), "only read: {t}");
        let t = panel(1, 0, &|p| p.able = true);
        assert!(keys(&t).contains("enter asks") && t.contains("What is said of it."), "{t}");
        let t = panel(1, 0, &|_| {});
        assert!(!keys(&t).contains("enter") && t.contains("tab switches"), "one that can't be asked yet: {t}");
        let t = panel(1, 0, &|p| (p.asked, p.able, p.number) = (true, true, Some("472 915".into())));
        assert!(keys(&t).contains("c takes it back") && !keys(&t).contains("enter") && t.contains("472 915"), "{t}");
        let t = panel(1, 2, &|p| (p.open, p.writes, p.rename) = (true, true, Some("New".into())));
        assert!(!t.contains("tab switches"), "tab is no way out of a name: {t}");
        let t = panel(1, 0, &|p| (p.open, p.writes, p.gone) = (true, true, 1));
        assert!(t.contains("u puts it back"), "{t}");
        // nothing linked: as it always was
        let (b, hits) = shown(SessionsPanel { rows: vec!["now\t1 msg\tA\tOpus 5.6".into()], groups: vec![String::new()], total: 1, ..Default::default() }, 112, 30);
        let t: String = (0..30).map(|y| (0..112).map(|x| b[(x, y)].symbol()).collect::<String>() + "\n").collect();
        assert!(!t.contains("computer") && !hits.iter().any(|h| matches!(h.1, Hit::Group(_))), "{t}");
    }

    /// Another computer asks to see the chats here: the number and the keys are there at every size, over whatever is open.
    #[test]
    fn a_computer_that_asks_stands_in_front_of_everything() {
        for (w, h) in [(112, 30), (60, 24), (40, 14), (30, 10)] {
            let v = View { asks_here: Some(pcs::AsksHere { name: "PC 1".into(), number: "472 915".into(), term: false, ask: serde_json::json!(1), since: std::time::Instant::now() }), sessions: Some(SessionsPanel { rows: vec!["now\t1 msg\tA chat\tOpus 5.6".into()], groups: vec![String::new()], total: 1, ..Default::default() }), ..live_view() };
            let (b, _) = frame(&Session::new("", ""), &v, w, h);
            let t: String = (0..h).map(|y| (0..w).map(|x| b[(x, y)].symbol()).collect::<String>() + "\n").collect();
            let flat = t.replace(['│', '\n'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(flat.contains("Does PC 1 show this number?") && flat.contains("472 915") && flat.contains("y ") && flat.contains("r only read"), "{w}x{h}: {t}");
            assert!(!t.contains("A chat"), "{w}x{h}: {t}");
            // and for a terminal here: what that can do, and no yes that only reads
            let v = View { asks_here: Some(pcs::AsksHere { name: "PC 1".into(), number: String::new(), term: true, ask: serde_json::json!(2), since: std::time::Instant::now() }), ..live_view() };
            let (b, _) = frame(&Session::new("", ""), &v, w, h);
            let t: String = (0..h).map(|y| (0..w).map(|x| b[(x, y)].symbol()).collect::<String>() + "\n").collect();
            let flat = t.replace(['│', '\n'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(flat.contains("Give PC 1 a terminal here?") && flat.contains("y yes") && flat.contains("n no") && !flat.contains("only read"), "{w}x{h}: {t}");
            assert!(h < 14 || flat.contains("Say yes only if you just asked for it there."), "{w}x{h}: {t}");
        }
    }

    /// Pictures asked for with `/image`: their row says how it stands, and under it are the files, the price, or why not.
    #[test]
    fn the_users_own_pictures_say_where_they_are_and_what_they_cost() {
        let v = live_view();
        let mut s = Session::new("m", "low");
        let home = crate::platform::home().unwrap();
        let at = home.join("made").join("fox-1.png");
        let card = |id: &str, state: &str, files: serde_json::Value| serde_json::json!({"id": id, "own": true, "call": "a fox", "title": "A fox", "by": "M", "via": "X", "state": state, "want": 1, "takes": [{"said": "First", "files": files, "cost": if state == "done" { 0.0059 } else { 0.0 }}]});
        let text = |s: &Session| { let r = transcript_rows(s, &v, &Design::Zen.theme(), &zen::OPTS, 90); r.kept.lines.iter().chain(r.lines.iter()).cloned().collect::<Vec<_>>() }.iter().map(|l| l.spans.iter().map(|x| x.content.as_ref()).collect::<String>().trim_end().to_string()).collect::<Vec<_>>().join("\n");
        s.apply(&serde_json::json!({"type": "harness_make", "text": "/image a fox", "made": card("made-1", "making", serde_json::json!([]))}), 1.0);
        assert!(text(&s).contains("making") && !text(&s).contains("Done"), "{}", text(&s));
        s.apply(&serde_json::json!({"type": "harness_made", "made": card("made-1", "done", serde_json::json!([{"path": at}]))}), 2.0);
        let t = text(&s);
        assert!(t.contains("made ") && t.contains(&format!("~/made{}fox-1.png\n  $0.0059 by M through X", std::path::MAIN_SEPARATOR)) && !t.contains("making"), "{t}");
        // (one that is done only after the next message went out)
        let mut no = card("made-2", "failed", serde_json::json!([]));
        s.apply(&serde_json::json!({"type": "harness_make", "text": "/image a storm", "made": card("made-2", "making", serde_json::json!([]))}), 3.0);
        s.apply(&serde_json::json!({"type": "harness_user", "text": "meanwhile"}), 3.0);
        assert!(text(&s).contains("making"));
        no["why"] = serde_json::json!("X answered 500: busy");
        s.apply(&serde_json::json!({"type": "harness_made", "made": no}), 4.0);
        assert!(text(&s).contains("not made") && text(&s).contains("X answered 500: busy"), "{}", text(&s));
    }

    /// A folder of another computer has its own words: a Windows path on a Mac, and a file's place in it.
    #[test]
    fn a_folder_that_is_on_another_computer_is_named_as_it_is_there() {
        assert_eq!(rel_to("C:\\code\\shop", "C:\\code\\shop\\src\\a.rs"), "src\\a.rs");
        assert_eq!(rel_to("/work/shop", "/work/shop/src/a.rs"), "src/a.rs");
        assert_eq!(rel_to("/work/shop", "/work/shopping/a.rs"), "/work/shopping/a.rs", "only at a folder's end");
        assert_eq!(repo_path("C:\\code\\shop", "C:\\code\\shop\\src\\a.rs"), "src/a.rs", "one file, however it is written");
        assert_eq!(repo_path("/no/such/folder", "/no/such/folder/src/a.rs"), "src/a.rs");
    }
}
