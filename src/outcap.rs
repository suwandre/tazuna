//! Shrinking long command output before the model sees it: every byte of a tool result is re-sent on each later turn.

/// Go's per-test chatter that says nothing about failures.
pub fn is_test_noise(line: &str) -> bool {
    let t = line.trim_start();
    ["=== RUN", "=== PAUSE", "=== CONT", "--- PASS", "ok "].iter().any(|p| t.starts_with(p))
}

/// Keeps whole lines from the start (up to `head` chars) and the end (the rest of `budget`). None if it already fits.
/// Returns the kept text with `marker(omitted_lines)` in the middle.
pub fn head_tail(s: &str, budget: usize, head: usize, marker: impl Fn(usize) -> String) -> Option<String> {
    if s.chars().count() <= budget {
        return None;
    }
    let head = head.min(budget / 2); // (a small LEAN_BASH_CAP)
    let lines: Vec<&str> = s.lines().collect();
    let width = |l: &&str| l.chars().count() + 1;
    let mut used = 0;
    let first: Vec<&str> = lines.iter().take_while(|l| { used += width(l); used <= head }).copied().collect();
    let mut used = 0;
    let mut last: Vec<&str> = lines[first.len()..].iter().rev().take_while(|l| { used += width(l); used <= budget - head }).copied().collect();
    last.reverse();
    let omitted = lines.len() - first.len() - last.len();
    if omitted == 0 {
        return None;
    }
    let mut out = first.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(&marker(omitted));
    if !last.is_empty() {
        out.push('\n');
        out.push_str(&last.join("\n"));
    }
    Some(out)
}

/// What a command prints, within bounds, however much it is: its first and its last `half` bytes. An endless printer
/// (`yes`, a loop that logs) filled the memory until its time was up. Once anything falls out between the two, all of it goes
/// to a file (`spill`) up to `ON_DISK`.
pub struct Kept {
    half: usize,
    head: Vec<u8>,
    tail: std::collections::VecDeque<u8>,
    /// Bytes and lines that are in neither.
    pub left_out: (u64, usize),
    spill: Option<Spill>,
    file: Option<std::fs::File>,
    room: u64,
}

/// Makes the file for what does not fit in memory.
pub type Spill = Box<dyn FnOnce() -> Option<std::fs::File> + Send>;

/// Twice this is more than a build or a test run prints, so that nearly always the whole text is there to be shrunk.
pub const HALF: usize = 8 << 20;
/// Of one stream of one command.
pub const ON_DISK: u64 = 256 << 20;

impl Kept {
    pub fn new(half: usize, on_disk: u64, spill: Option<Spill>) -> Self {
        Kept { half, head: vec![], tail: Default::default(), left_out: (0, 0), spill, file: None, room: on_disk }
    }

    pub fn push(&mut self, piece: &[u8]) {
        let (first, rest) = piece.split_at(piece.len().min(self.half - self.head.len()));
        self.head.extend_from_slice(first);
        if self.tail.len() + rest.len() > self.half {
            if let Some(make) = self.spill.take() {
                self.file = make();
                let (a, b) = self.tail.as_slices();
                for part in [&self.head[..], a, b] {
                    write(&mut self.file, &mut self.room, part);
                }
            }
        }
        write(&mut self.file, &mut self.room, rest);
        self.tail.extend(rest);
        let over = self.tail.len().saturating_sub(self.half);
        self.left_out.0 += over as u64;
        self.left_out.1 += self.tail.drain(..over).filter(|b| *b == b'\n').count();
    }

    /// Reads `from` to its end, or until `into` is taken away (None): then on without keeping anything, as what still writes
    /// there would end at a closed pipe.
    pub fn read(mut from: impl std::io::Read, into: &std::sync::Mutex<Option<Kept>>) {
        let mut piece = [0u8; 8192];
        while let Ok(n) = from.read(&mut piece) {
            if n == 0 {
                break;
            }
            if let Some(k) = into.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                k.push(&piece[..n]);
            }
        }
    }

    /// Whether the file holds only the beginning.
    pub fn cut_on_disk(&self) -> bool {
        self.room == 0
    }

    pub fn text(mut self) -> String {
        if self.left_out.0 > 0 {
            self.head.extend_from_slice(format!("\n[tazuna: {} lines, {} MB left out here]\n", self.left_out.1, self.left_out.0.div_ceil(1 << 20)).as_bytes());
        }
        self.head.extend(self.tail);
        String::from_utf8(self.head).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
    }
}

/// As much of `part` as there is room for; a disk that is full ends the file, not the command.
fn write(file: &mut Option<std::fs::File>, room: &mut u64, part: &[u8]) {
    use std::io::Write;
    let Some(f) = file else { return };
    let part = &part[..part.len().min(usize::try_from(*room).unwrap_or(usize::MAX))];
    *room = if f.write_all(part).is_ok() { *room - part.len() as u64 } else { 0 };
    if *room == 0 {
        *file = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_head_and_tail_lines() {
        let s: String = (1..=100).map(|i| format!("line {i}\n")).collect();
        let out = head_tail(&s, 60, 20, |n| format!("[{n} omitted]")).unwrap();
        assert!(out.starts_with("line 1\nline 2\n"), "{out}");
        assert!(out.ends_with("line 100"), "{out}");
        assert!(out.contains(" omitted]"));
        assert!(out.chars().count() < 60 + 20, "stays near the budget: {out}");
        assert_eq!(head_tail("short", 60, 20, |_| String::new()), None);
    }

    #[test]
    fn what_a_command_prints_stays_within_bounds() {
        let f = std::env::temp_dir().join(format!("tazuna-kept-{}", std::process::id()));
        let kept = |half: usize, disk: u64, pieces: &[&str]| {
            let _ = std::fs::remove_file(&f);
            let at = f.clone();
            let mut k = Kept::new(half, disk, Some(Box::new(move || std::fs::File::create(at).ok())));
            pieces.iter().for_each(|p| k.push(p.as_bytes()));
            (k.left_out, k.cut_on_disk(), k.text(), std::fs::read_to_string(&f).ok())
        };
        // all of it fits: whole, and no file
        assert_eq!(kept(4, 99, &["ab", "cd", "ef", "gh"]), ((0, 0), false, "abcdefgh".into(), None));
        // it does not: the first and the last, all of it in the file, in pieces of any size
        for pieces in [&["ab\n", "cd\n", "ef\n", "gh\n"][..], &["ab\ncd\nef\ngh\n"], &["a", "b\ncd\nef\ng", "h", "\n"]] {
            assert_eq!(kept(4, 99, pieces), ((4, 1), false, "ab\nc\n[tazuna: 1 lines, 1 MB left out here]\n\ngh\n".into(), Some("ab\ncd\nef\ngh\n".into())), "{pieces:?}");
        }
        // and the file has its own end
        assert_eq!(kept(2, 6, &["abcdefgh", "ij"]), ((6, 0), true, "ab\n[tazuna: 0 lines, 1 MB left out here]\nij".into(), Some("abcdef".into())));
        std::fs::remove_file(&f).unwrap();
        // no file wanted; a character cut in two is not the end of the text
        let mut k = Kept::new(3, 0, None);
        k.push("aäöüb".as_bytes());
        assert!(k.text().ends_with('b'));
    }

    #[test]
    fn recognises_go_noise() {
        assert!(is_test_noise("=== RUN   TestX") && is_test_noise("    --- PASS: TestX/sub (0.00s)") && is_test_noise("ok  \tpkg\t0.1s"));
        assert!(!is_test_noise("--- FAIL: TestY") && !is_test_noise("FAIL\tpkg"));
    }
}
