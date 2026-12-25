//! How a command went, by what it printed: the tests its runner counted, the last word of a build whose exit code a pipe
//! hides, and what a reply can say of its tests once it is over.

use super::{Block, Tool, own_name};
use crate::ui::{run_key, tool_arg};

/// A command that only shows what is there: its output is a file's, a log's or the history's, not its own doing.
pub fn reads_only(cmd: &str) -> bool {
    let cmd = cmd.rsplit_once("&&").map_or(cmd, |x| x.1).trim_start();
    matches!(cmd.split(|c: char| c.is_whitespace()).next().unwrap_or_default(),
        "cat" | "head" | "tail" | "sed" | "awk" | "grep" | "egrep" | "rg" | "less" | "nl" | "bat" | "ls" | "find" | "echo" | "printf" | "git" | "gh" | "curl" | "jq" | "wc" | "diff")
}

/// The number right before `w`: "… 4 passed".
fn before(l: &str, w: &str) -> Option<u64> {
    l.match_indices(w).find_map(|(i, _)| l[..i].rsplit(|c: char| !c.is_ascii_digit()).next()?.parse().ok())
}

/// The number after `w`: "Failures: 1".
fn after(l: &str, w: &str) -> Option<u64> {
    l.split_once(w)?.1.trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// The line is one count and nothing else: "4 pass", "4 passing (12ms)", "1 failed".
fn alone(l: &str, w: &str) -> Option<u64> {
    let (n, rest) = l.split_once(' ')?;
    let rest = rest.strip_prefix(w)?;
    (rest.is_empty() || rest.starts_with(" (")).then(|| n.parse().ok())?
}

/// What a line that sums up a whole run says: how many passed and how many failed, what was skipped left out.
fn summed(l: &str) -> Option<(u64, u64)> {
    let b = |w: &[&str]| w.iter().filter_map(|w| before(l, w)).sum::<u64>();
    let a = |w: &[&str]| w.iter().filter_map(|w| after(l, w)).sum::<u64>();
    let number = l.starts_with(|c: char| c.is_ascii_digit());
    // cargo: "test result: ok. 4 passed; 0 failed; 1 ignored; …"
    if l.starts_with("test result: ") {
        return Some((b(&[" passed"]), b(&[" failed"])));
    }
    // Jest and Vitest: "Tests:       1 failed, 14 passed, 15 total", "Tests  2 failed | 3 passed (5)"
    if l.starts_with("Tests") && !l.starts_with("Tests run") && (before(l, " passed").is_some() || before(l, " failed").is_some()) {
        return Some((b(&[" passed"]), b(&[" failed"])));
    }
    // pytest: "1 failed, 4 passed, 1 error in 0.12s"
    if number && [" passed", " failed", " error"].iter().any(|w| l.contains(w))
        && l.rsplit_once(" in ").is_some_and(|(_, t)| t.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').starts_with('s') && t.starts_with(|c: char| c.is_ascii_digit())) {
        return Some((b(&[" passed"]), b(&[" failed", " error"])));
    }
    // nextest: "Summary [   0.015s] 4 tests run: 3 passed, 1 failed, 0 skipped"
    if l.contains(" tests run: ") || l.contains(" test run: ") {
        return Some((b(&[" passed"]), b(&[" failed", " timed out"])));
    }
    // Deno: "ok | 6 passed | 0 failed (45ms)"
    if (l.starts_with("ok | ") || l.starts_with("FAILED | ")) && l.contains(" passed") {
        return Some((b(&[" passed"]), b(&[" failed"])));
    }
    // RSpec, ExUnit, bats and minitest: "10 examples, 1 failure, 2 pending", "5 runs, 9 assertions, 0 failures, 0 errors, 1 skips"
    if number && l.contains(" failure") {
        let all = b(&[" examples, ", " example, ", " tests, ", " test, ", " doctests, ", " doctest, ", " properties, ", " property, ", " runs, "]);
        let bad = b(&[" failure", " errors, "]);
        return (all > 0).then(|| (all.saturating_sub(bad + b(&[" skip", " pending", " excluded", " omission"])), bad));
    }
    // PHPUnit: "OK (4 tests, 9 assertions)", "Tests: 4, Assertions: 9, Failures: 1, Skipped: 1."
    if let Some(n) = l.strip_prefix("OK (").and_then(|r| before(r, " test")) {
        return Some((n, 0));
    }
    if l.starts_with("Tests: ") && l.contains("Assertions: ") {
        let bad = a(&["Failures: ", "Errors: "]);
        return after(l, "Tests: ").map(|n| (n.saturating_sub(bad + a(&["Skipped: ", "Incomplete: "])), bad));
    }
    // .NET, a line for each project: "Passed!  - Failed:     0, Passed:    42, Skipped:     0, Total:    42"
    if l.contains("Total: ") && let (Some(f), Some(p)) = (after(l, "Failed: "), after(l, "Passed: ")) {
        return Some((p, f));
    }
    None
}

/// Whether a line names its own time, and one that two runs do not share by chance ("finished in 12.31s", not "in 0.00s").
fn timed(l: &str) -> bool {
    l.rsplit_once(" in ").or_else(|| l.split_once('[')).or_else(|| l.rsplit_once('(')).map(|x| x.1.trim_start())
        .is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit()) && !t.starts_with("0.0") && t.contains('s'))
}

/// Whether a command runs one thing over and over ("for i in 1 2 3; do npm test; done"), not one thing after another ("for
/// p in web api; do …").
fn over_and_over(cmd: &str) -> bool {
    let w: Vec<&str> = cmd.split(|c: char| c.is_whitespace() || c == ';').filter(|w| !w.is_empty()).collect();
    let number = |w: &str| w.trim_start_matches(['{', '$', '(', '`']).starts_with(|c: char| c.is_ascii_digit());
    w.iter().enumerate().any(|(i, x)| {
        let next = |k: usize| w.get(i + k).copied().unwrap_or_default();
        match *x {
            "while" | "until" => next(1) != "read" && next(2) != "read",
            "repeat" => number(next(1)),
            "for" if next(2) == "in" => number(next(3)) || next(3).contains("seq"),
            "for" => next(1).starts_with("(("),
            _ => false,
        }
    })
}

/// How many tests a command's output says passed and failed, by the line its runner ends on: cargo's (one for each test
/// binary), pytest's, Jest's and Vitest's, node's ("# pass 4", "ℹ fail 0"), Mocha's ("4 passing"), Bun's ("4 pass"), Deno's,
/// Playwright's, nextest's, RSpec's, ExUnit's, minitest's, PHPUnit's, unittest's, Maven's, .NET's and Swift's. Several runs in
/// one command add up, whoever ran them. None where none of them stands: `go test` names no number.
pub fn tests_said(cmd: &str, out: &str) -> Option<(u64, u64)> {
    let over = over_and_over(cmd);
    let mut each: Vec<(u64, u64)> = vec![];
    // the runners that say passed and failed on a line each: whose the last one was, and whether the passed are still to come
    let mut open: Option<(char, bool)> = None;
    // unittest names its number a line before its verdict; Maven sums up each class before all of them, Swift each suite
    let (mut ran, mut classes, mut total, mut swift) = (None, vec![], false, None);
    // the same line twice, its time and all, is one run shown twice ("| tee out.txt | tail; grep result out.txt")
    let mut seen = std::collections::HashSet::new();
    let mut again = |l: &str| !over && timed(l) && !seen.insert(l.to_string());
    for l in out.lines().filter(|l| l.len() <= 400) {
        let bare;
        let l = if l.contains('\u{1b}') { bare = crate::ui::plain(l); bare.trim() } else { l.trim() };
        let l = l.trim_start_matches(['=', '#', 'ℹ', '✔', '✘', '│', ' ']);
        let own = |w: &str| l.strip_prefix(w).and_then(|n| n.parse::<u64>().ok());
        let half = own("pass ").map(|n| ('n', true, n)).or_else(|| own("fail ").map(|n| ('n', false, n)))
            .or_else(|| [("passing", 'm', true), ("failing", 'm', false), ("passed", 'p', true), ("failed", 'p', false), ("pass", 'b', true), ("fail", 'b', false)]
                .into_iter().find_map(|(w, who, good)| alone(l, w).map(|n| (who, good, n))));
        if let Some((who, good, n)) = half {
            if again(l) {
                continue;
            }
            match each.last_mut().filter(|_| open == Some((who, good))) {
                Some(x) if good => x.0 = n,
                Some(x) => x.1 = n,
                None => each.push(if good { (n, 0) } else { (0, n) }),
            }
            open = if open == Some((who, good)) { None } else { Some((who, !good)) };
        } else if let (Some(n), Some(x)) = (own("cancelled "), each.last_mut()) {
            // node: a test its suite took down with it
            x.1 += n;
        } else if let Some(n) = summed(l) {
            if !again(l) {
                each.push(n);
            }
        } else if l.contains("Tests run: ") && l.contains("Failures: ") {
            let bad = after(l, "Failures: ").unwrap_or(0) + after(l, "Errors: ").unwrap_or(0);
            let n = after(l, "Tests run: ").map_or(0, |n| n.saturating_sub(bad + after(l, "Skipped: ").unwrap_or(0)));
            if l.contains("Time elapsed") {
                classes.push((n, bad));
            } else {
                each.push((n, bad));
                total = true;
            }
        } else if let Some(n) = l.strip_prefix("Executed ").and_then(|r| before(r, " test")) {
            let (bad, off) = (before(l, " failure").unwrap_or(0), before(l, " tests skipped").or_else(|| before(l, " test skipped")).unwrap_or(0));
            swift = Some((n.saturating_sub(bad + off), bad));
        } else if let Some(n) = l.strip_prefix("Ran ").filter(|r| r.contains(" in ")).and_then(|r| before(r, " test")) {
            ran = Some(n).filter(|_| !again(l));
        } else if let Some(n) = ran.filter(|_| l == "OK" || l.starts_with("OK (") || l.starts_with("FAILED (")) {
            let bad = if l.starts_with("OK") { 0 } else { ["(failures=", "errors=", "unexpected successes="].iter().filter_map(|w| after(l, w)).sum() };
            each.push((n.saturating_sub(bad + after(l, "skipped=").unwrap_or(0)), bad));
            ran = None;
        }
    }
    if !total {
        each.append(&mut classes);
    }
    each.extend(swift);
    each.retain(|n| *n != (0, 0));
    let sum = |x: &[(u64, u64)]| x.iter().fold((0, 0), |a, n| (a.0 + n.0, a.1 + n.1));
    // the same tests over and over: the worst of those runs, not so many times as many tests
    let all = |n: &(u64, u64)| n.0 + n.1;
    let one = (1..each.len()).find(|k| over && each.len() % k == 0 && (*k..each.len()).all(|i| all(&each[i]) == all(&each[i - k])));
    one.map_or(Some(sum(&each)), |k| each.chunks(k).map(sum).max_by_key(|n| n.1)).filter(|n| all(n) > 0)
}

/// What a build says of itself in its last lines, false for a failure: where a pipe or a command after it hides the exit code
/// ("| tail -20"), nothing else tells. Read from 17,922 commands of real conversations (2026-12-25): 195 had failed under a
/// green tick, and none of the 104 builds that went well by their own exit code says one of these.
pub fn last_word(cmd: &str, out: &str) -> Option<bool> {
    const BAD: [&str; 19] = ["error: could not compile", "error: test failed", "error: aborting due to", "error[E", "npm ERR!", "npm error", "ELIFECYCLE", "error Command failed with exit code", "--- FAIL: ", "FAIL\t",
        "BUILD FAILED", "** BUILD FAILED **", "** TEST FAILED **", "[INFO] BUILD FAILURE", "Build FAILED.", "Failed to compile", "error during build:", "✗ Build failed", "ERROR: failed to "];
    const GOOD: [&str; 8] = ["Finished `", "✓ built in ", "✓ Compiled successfully", "Compiled successfully", "BUILD SUCCESSFUL", "** BUILD SUCCEEDED **", "** TEST SUCCEEDED **", "Build succeeded."];
    if reads_only(cmd) || !cmd.contains(['|', ';', '\n']) {
        return None;
    }
    let mut last = out.lines().rev().map(|l| if l.contains('\u{1b}') { crate::ui::plain(l) } else { l.to_string() }).filter(|l| !l.trim().is_empty()).take(12).peekable();
    if last.peek().is_some_and(|l| GOOD.iter().any(|g| l.trim().starts_with(g))) {
        return Some(true);
    }
    let number = |l: &str| l.starts_with(|c: char| c.is_ascii_digit() && c != '0');
    last.any(|l| {
        let l = l.trim();
        BAD.iter().any(|b| l.starts_with(b)) || l == "FAIL" || l.starts_with("make") && l.contains(": *** ")
            || [": error TS", " - error TS"].iter().any(|w| l.split_once(w).is_some_and(|(_, n)| number(n)))
            // tsc, mypy and ruff; eslint
            || l.strip_prefix("Found ").is_some_and(|r| number(r) && r.contains(" error")) || l.starts_with('✖') && l.contains(" problem") && !l.contains("(0 errors")
    }).then_some(false)
}

/// Whether a pipe hides how a command ended: the shell hands on the exit code of the last one in it ("npm run build | tail
/// -5"), unless the line asks for the first one's.
pub fn piped(cmd: &str) -> bool {
    let cmd = cmd.trim_end().trim_end_matches(';');
    let (mut quote, mut pipe, mut c) = (None, false, cmd.chars().peekable());
    while let Some(x) = c.next() {
        match (quote, x) {
            (Some(q), _) if x == q => quote = None,
            (None | Some('"'), '\\') => _ = c.next(),
            (None, '\'' | '"') => quote = Some(x),
            // "||" and "&&" begin another command, as ";" and a new line do
            (None, '|' | '&') if c.peek() == Some(&x) => { c.next(); pipe = false; }
            (None, '|') => pipe = true,
            (None, ';' | '\n') => pipe = false,
            _ => {}
        }
    }
    pipe && !cmd.contains("pipefail") && !cmd.contains("PIPESTATUS")
}

/// What the run that ends here can say of its tests: what they came to the last time they ran, if nothing after it takes that
/// back: a change to the project, a step that failed, the same tests again without a count.
pub fn at_the_end(blocks: &[Block], cwd: &str) -> Option<(u64, u64)> {
    let mut since: Vec<String> = vec![];
    for b in blocks.iter().rev().take_while(|b| !matches!(b, Block::Prompt(_) | Block::Done(_))) {
        let Block::Tool(t) = b else { continue };
        if let Some(n) = t.tests {
            // some passed, then it broke off: a binary that crashed, one that did not build
            return Some(n).filter(|n| (n.1 > 0 || !t.failed()) && !since.contains(&run_key(t, cwd)));
        }
        if t.declined() {
            continue;
        }
        if t.is_command() {
            let cmd = tool_arg(t, "command");
            if t.failed() && !reads_only(cmd) || changes_files(cmd, cwd) {
                return None;
            }
            since.push(run_key(t, cwd));
        } else if t.replaced().is_some() && !t.error || may_change_files(t) {
            return None;
        }
    }
    None
}

/// An agent of the model's own that may edit: not one that only looks.
fn may_change_files(t: &Tool) -> bool {
    matches!(own_name(&t.name), "Agent" | "Task") && !["explore", "explorer", "plan"].contains(&t.input["subagent_type"].as_str().unwrap_or_default().to_lowercase().as_str())
}

/// Whether a command changes files of the project, as far as its line says (risky.rs reads it): what only git or another
/// machine keeps is none of them.
fn changes_files(cmd: &str, cwd: &str) -> bool {
    let project = std::path::Path::new(cwd);
    let Some(why) = crate::risky::alone("read", cmd, project, &[], Some(project)).0 else { return false };
    let what = why.split(':').next().unwrap_or_default();
    match what.strip_prefix("git ") {
        Some(verb) => !matches!(verb, "add" | "commit" | "push" | "tag" | "branch" | "fetch" | "worktree" | "config" | "remote" | "notes" | "update-ref"),
        None => !matches!(what, "gh" | "glab" | "kill" | "pkill" | "killall" | "curl" | "wget" | "http" | "xh" | "ssh" | "open" | "docker" | "podman" | "kubectl" | "launchctl" | "systemctl" | "mkdir" | "touch" | "chmod" | "claude" | "tazuna"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use serde_json::{Value, json};

    /// The last lines of real runs, one of each runner.
    #[test]
    fn a_commands_tests_are_counted_from_its_runners_last_words() {
        let is = |out: &str, want: Option<(u64, u64)>| assert_eq!(tests_said("npm test", out), want, "{out}");
        is("running 2 tests\n..\ntest result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n\n   Doc-tests x\n\ntest result: ok. 1 passed; 0 failed; 0 ignored", Some((3, 0)));
        is("test result: FAILED. 9 passed; 2 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.31s", Some((9, 2)));
        is("Summary [   0.015s] 4 tests run: 3 passed, 1 failed, 0 skipped", Some((3, 1)));
        is("....F\n=========================== short test summary info ===\nFAILED t.py::a - assert\n========================= 1 failed, 4 passed in 0.12s =========================", Some((4, 1)));
        is("5 passed, 2 warnings in 0.05s", Some((5, 0)));
        is("==== 1 failed, 4 passed, 2 errors in 61.20s (0:01:01) ====", Some((4, 3)));
        is("\u{1b}[32m\u{1b}[1m94 passed\u{1b}[0m\u{1b}[32m in 1.05s\u{1b}[0m", Some((94, 0)));
        is("collected 0 items\n\n=== no tests ran in 0.01s ===", None);
        is("# tests 4\n# suites 0\n# pass 4\n# fail 0\n# cancelled 0", Some((4, 0)));
        is("ℹ tests 4\nℹ pass 3\nℹ fail 1", Some((3, 1)));
        is("ℹ tests 4\nℹ pass 2\nℹ fail 1\nℹ cancelled 1", Some((2, 2)));
        is("Test Suites: 1 failed, 2 passed, 3 total\nTests:       1 failed, 14 passed, 15 total\nSnapshots:   0 total\nTime:        1.2 s", Some((14, 1)));
        is(" Test Files  1 passed (1)\n      Tests  48 passed (48)\n   Duration  312ms", Some((48, 0)));
        is(" Test Files  1 failed (1)\n      Tests  2 failed | 3 passed (5)", Some((3, 2)));
        is("  4 passing (12ms)\n  1 failing\n", Some((4, 1)));
        is(" 12 pass\n 0 fail\n 24 expect() calls\nRan 12 tests across 2 files. [15.00ms]", Some((12, 0)));
        is("ok | 6 passed | 0 failed (45ms)", Some((6, 0)));
        is("  1 failed\n    a.spec.ts:3:1 › x\n  4 passed (3.2s)", Some((4, 1)));
        is("Finished in 0.01 seconds\n10 examples, 1 failure", Some((9, 1)));
        is("5 runs, 10 assertions, 1 failures, 1 errors, 1 skips", Some((2, 2)));
        is("OK (4 tests, 9 assertions)", Some((4, 0)));
        is("FAILURES!\nTests: 4, Assertions: 9, Failures: 1.", Some((3, 1)));
        is("....\n----------------------------------------------------------------------\nRan 4 tests in 0.001s\n\nOK", Some((4, 0)));
        is("Ran 4 tests in 0.001s\n\nFAILED (failures=1, errors=1)", Some((2, 2)));
        is("Passed!  - Failed:     0, Passed:    42, Skipped:     0, Total:    42, Duration: 1 s", Some((42, 0)));
        is("4 tests, 0 failures", Some((4, 0)));
        // no runner's line: nothing is counted
        is("ok  \texample.com/x\t0.31s", None);
        is("I passed 3 trees and failed 1 exam in 2 days", None);
        is("5 files changed, 1 error in 3 runs", None);
        is("src/a.rs:4: assert!(out.contains(\"test result: ok. 3 passed\"))", None);
        is("Compiling 4 passed values", None);
    }

    /// What was skipped neither passed nor failed ("Ran 94 tests, OK (skipped=5)" read "94 pass", review 55).
    #[test]
    fn skipped_tests_did_not_pass() {
        for (out, want) in [("Ran 94 tests in 1.204s\n\nOK (skipped=5)", (89, 0)), ("Ran 9 tests in 1.204s\n\nFAILED (failures=1, skipped=2, expected failures=1)", (6, 1)), ("10 examples, 1 failure, 2 pending", (7, 1)),
            ("2 doctests, 4 tests, 0 failures, 1 skipped", (5, 0)), ("OK, but some tests were skipped!\nTests: 4, Assertions: 9, Skipped: 1.", (3, 0)), ("[INFO] Tests run: 7, Failures: 0, Errors: 0, Skipped: 2", (5, 0)),
            ("Executed 5 tests, with 2 tests skipped and 1 failure (0 unexpected) in 0.1 (0.1) seconds", (2, 1)), ("Tests:       2 skipped, 4 passed, 6 total", (4, 0))] {
            assert_eq!(tests_said("make check", out), Some(want), "{out}");
        }
    }

    /// Only the last summary counted, so that a second suite's hid the first one's failures (review 55).
    #[test]
    fn every_run_in_a_command_counts() {
        let is = |cmd: &str, out: &str, want: (u64, u64)| assert_eq!(tests_said(cmd, out), Some(want), "{cmd}: {out}");
        let jest = |f: u64, p: u64| format!("Tests:       {}{p} passed, {} total\n", if f > 0 { format!("{f} failed, ") } else { String::new() }, f + p);
        is("npm test -w a; npm test -w b", &(jest(2, 4) + &jest(0, 3)), (7, 2));
        is("pytest a; pytest b", "1 failed, 2 passed in 0.12s\n3 passed in 0.10s", (5, 1));
        is("cargo test; npm test", &("test result: ok. 9 passed; 0 failed; 0 ignored; finished in 0.31s\n".to_string() + &jest(1, 2)), (11, 1));
        is("dotnet test", "Failed!  - Failed:     1, Passed:     2, Skipped:     0, Total:     3\nPassed!  - Failed:     0, Passed:     5, Skipped:     0, Total:     5", (7, 1));
        // Maven's total is the sum of its classes, a project's of several modules the sum of theirs
        is("mvn test", "[INFO] Tests run: 3, Failures: 0, Errors: 0, Skipped: 0, Time elapsed: 0.1 s - in a.A\n[INFO] Tests run: 4, Failures: 1, Errors: 0, Skipped: 0, Time elapsed: 0.1 s - in a.B\n[INFO] Tests run: 7, Failures: 1, Errors: 0, Skipped: 0\n[INFO] Tests run: 2, Failures: 0, Errors: 0, Skipped: 0", (8, 1));
        is("mvn test | grep elapsed", "[INFO] Tests run: 3, Failures: 0, Errors: 0, Skipped: 0, Time elapsed: 0.1 s\n[INFO] Tests run: 4, Failures: 1, Errors: 0, Skipped: 0, Time elapsed: 0.1 s", (6, 1));
        // Swift sums up each suite, then all of them
        is("swift test", "Executed 3 tests, with 1 failure (0 unexpected) in 0.002 (0.004) seconds\nExecuted 3 tests, with 1 failure (0 unexpected) in 0.002 (0.005) seconds", (2, 1));
        is("npm test --workspaces", "# pass 4\n# fail 0\n# pass 7\n# fail 1", (11, 1));
        // three binaries of one test each are three tests
        is("cargo test", &"test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n".repeat(3), (3, 0));
    }

    /// One suite run five times is not five suites, and one line shown twice is one run (603 tests read 1206, review 55).
    #[test]
    fn a_run_again_or_shown_again_does_not_add_up() {
        let is = |cmd: &str, out: &str, want: (u64, u64)| assert_eq!(tests_said(cmd, out), Some(want), "{cmd}: {out}");
        let line = |p: u64, f: u64, t: &str| format!("test result: ok. {p} passed; {f} failed; 0 ignored; 0 measured; 0 filtered out; finished in {t}s\n");
        is("for i in 1 2 3 4 5; do npm test; done", &"# pass 4\n# fail 0\n".repeat(5), (4, 0));
        is("for i in $(seq 3); do cargo test 2>&1 | grep result; done", &(line(752, 0, "9.10") + &line(751, 1, "9.10") + &line(752, 0, "9.20")), (751, 1));
        is("for i in {1..2}; do cargo test; done", &(line(9, 0, "0.10") + &line(3, 1, "0.00") + &line(9, 0, "0.10") + &line(4, 0, "0.00")), (12, 1));
        is("while npm test; do :; done", "# pass 4\n# fail 0\n# pass 3\n# fail 1", (3, 1));
        is("for p in web api admin; do npm test -w $p; done", &"# pass 4\n# fail 0\n".repeat(3), (12, 0));
        is("cargo test 2>&1 | tee out.txt | tail -3; grep 'test result' out.txt", &(line(603, 0, "12.31") + &line(603, 0, "12.31") + &line(2, 0, "0.40")), (605, 0));
        is("python -m unittest 2>&1 | tee o; tail -3 o", "Ran 94 tests in 1.204s\n\nOK\nRan 94 tests in 1.204s\n\nOK", (94, 0));
        assert!(over_and_over("for ((i=0;i<3;i++)); do x; done") && !over_and_over("while IFS= read -r l; do npm test $l; done") && !over_and_over("npm test -- repeat"));
    }

    /// A build that failed behind `| tail` was ticked green, and its row left the pipe out (review 55).
    #[test]
    fn a_builds_last_word_tells_where_its_exit_code_is_hidden() {
        let cargo = "error[E0425]: cannot find value `x`\nerror: could not compile `a` (lib) due to 1 previous error\n";
        for out in [cargo, "npm ERR! code ELIFECYCLE\nnpm ERR! errno 1", "FAIL\texample.com/x [build failed]\nFAIL", "make: *** [Makefile:3: all] Error 2", "src/a.ts(3,5): error TS2322: Type", "Found 3 errors in 2 files.",
            "✖ 3 problems (2 errors, 1 warning)", "\u{1b}[31merror during build:\u{1b}[39m\nx is not exported", "BUILD FAILED in 3s\n2 actionable tasks: 2 executed"] {
            assert_eq!(last_word("npm run build 2>&1 | tail -5", out), Some(false), "{out}");
            assert_eq!(last_word("npm run build", out), None, "its exit code says it");
            assert_eq!(last_word("cat build.log | tail -5", out), None, "another run's");
        }
        assert_eq!(last_word("cargo build | tail -3; sed -i s/x/y/ a; cargo build | tail -3", &format!("{cargo}    Finished `dev` profile [unoptimized] target(s) in 2.10s")), Some(true), "the last one says it");
        for out in ["dist/index.js  12 kB\n✓ built in 1.20s", "    Finished `release` profile [optimized] target(s) in 2m 48s"] {
            assert_eq!(last_word("npm run build | tail -3", out), Some(true), "{out}");
        }
        // what a program printed after its build is not the build's word
        for out in ["    Finished `dev` profile [unoptimized] target(s) in 2.10s\n     Running `target/debug/a`\nthread 'main' panicked", "✖ 2 problems (0 errors, 2 warnings)", "Found 0 errors. Watching for file changes.", "done", ""] {
            assert_eq!(last_word("cargo run 2>&1 | tail -5", out), None, "{out}");
        }
    }

    #[test]
    fn a_pipe_hides_the_exit_code_of_what_feeds_it() {
        for c in ["npm run build 2>&1 | tail -5", "cd a && make | tee out", "ls; make | head -3;", "x=$(a | b)"] {
            assert!(piped(c), "{c}");
        }
        for c in ["npm test", "npm test || true", "make | tail -3; echo done", "make | tail -3 && echo ok", "echo 'a | b'", "grep \"x|y\" a", "grep x\\|y a", "set -o pipefail; make | tail -3", "make | tail; exit ${PIPESTATUS[0]}", "python3 - <<'E'\nprint(1 | 2)\nE", ""] {
            assert!(!piped(c), "{c}");
        }
    }

    /// A reply with these calls (a command's text, or a tool's name and its input), each with its result ("!" before one that
    /// failed), and what its end says of its tests.
    fn end(calls: &[(&str, Value, &str)]) -> Option<(u64, u64)> {
        let mut s = Session::new("claude-opus-5-6", "low");
        s.cwd = "/p".into();
        run(&mut s, "go", calls)
    }
    fn run(s: &mut Session, asked: &str, calls: &[(&str, Value, &str)]) -> Option<(u64, u64)> {
        if !asked.is_empty() {
            s.apply(&json!({"type": "harness_user", "text": asked}), 0.0);
        }
        for (i, (name, input, out)) in calls.iter().enumerate() {
            let id = format!("c{}-{i}", s.blocks.len());
            let (name, input) = if input.is_null() { ("Bash", json!({"command": name})) } else { (*name, input.clone()) };
            s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}}), 1.0);
            s.apply(&json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "is_error": out.starts_with('!'), "content": out.trim_start_matches('!')}]}}), 2.0);
        }
        s.apply(&json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Done."}]}}), 3.0);
        s.apply(&json!({"type": "result", "subtype": "success", "duration_ms": 1000, "total_cost_usd": 0.1}), 4.0);
        match s.blocks.last() { Some(Block::Done(d)) => d.tests, _ => panic!("no end") }
    }

    /// "✓ Done, 12 tests pass" stood under a reply whose last test run did not even build (review 55).
    #[test]
    fn the_end_claims_only_the_tests_that_still_hold() {
        const PASS: &str = "test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s";
        let c = |cmd: &'static str, out: &'static str| (cmd, Value::Null, out);
        let after = |then: Vec<(&'static str, Value, &'static str)>| end(&[vec![c("cargo test", PASS)], then].concat());
        assert_eq!(after(vec![]), Some((12, 0)));
        // what only looks, or only git and others keep, leaves it standing
        assert_eq!(after(vec![c("grep -rn todo src", "!Exit code 1"), c("git add -A && git commit -qm x", ""), c("git push", ""), c("gh pr create --fill", ""), c("cargo build --release | tail -3", "Finished `release`"), ("Read", json!({"file_path": "/p/a"}), "x"),
            ("Agent", json!({"subagent_type": "Explore", "prompt": "look"}), "ok")]), Some((12, 0)));
        assert_eq!(after(vec![("Edit", json!({"file_path": "/p/a", "old_string": "x", "new_string": "y"}), "!not found"), c("npm publish", "!The user declined this. Ask what they want instead, or try another way.")]), Some((12, 0)), "neither happened");
        for then in [c("cargo test 2>&1 | tail -4", "error: could not compile `a` (lib) due to 1 previous error"), c("cargo test", "!Exit code 101\nerror: could not compile"), c("cargo test", "still compiling"), c("go test ./...", "!Exit code 1\nFAIL\tx"),
            c("sed -i s/x/y/ a.rs", ""), c("git checkout main", ""), c("cargo fmt", ""), c("python3 - <<'E'\nopen('a.rs','w').write('x')\nE", ""), ("Edit", json!({"file_path": "/p/a", "old_string": "x", "new_string": "y"}), "ok"),
            ("Agent", json!({"subagent_type": "general-purpose", "prompt": "fix it"}), "ok")] {
            assert_eq!(after(vec![then.clone()]), None, "{then:?}");
        }
        // twelve pass, and the next binary aborts
        assert_eq!(end(&[c("cargo test", "!Exit code 101\ntest result: ok. 12 passed; 0 failed; 0 ignored; finished in 0.31s\nerror: test failed, to rerun pass `--test b`")]), None);
        assert_eq!(end(&[c("npm test | tail -5", "Tests:       1 failed, 3 passed, 4 total")]), Some((3, 1)), "what failed is said, pipe or not");
        // a run of its own (a background command that ended woke it): the reply before it had the tests
        let mut s = Session::new("claude-opus-5-6", "low");
        s.cwd = "/p".into();
        assert_eq!(run(&mut s, "go", &[c("cargo test", PASS)]), Some((12, 0)));
        assert_eq!(run(&mut s, "", &[]), None);
        assert_eq!(run(&mut s, "and now?", &[]), None);
    }
}
