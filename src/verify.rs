//! "Verified, not claimed": when claude says it is done, run the tests for what the run changed. Failures go back to
//! claude as the next message (a few rounds at most); the run log records whether the work was verified.

use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Clone)]
pub enum Mode {
    Auto,
    Command(String),
    Off,
}

pub struct Outcome {
    pub cmd: String,
    pub ok: bool,
    /// The test runner found no tests (pytest and unittest exit 5): nothing was verified, nothing failed.
    pub no_tests: bool,
    /// The tests ran past the time limit and were killed (0.0.89): no result, so no fix round. Before, a whole Go
    /// package that took over 600 s under load came back as a failure and the model hunted bugs that were not there
    /// (three prometheus runs, 2026-10-26).
    pub timed_out: bool,
    /// The command itself could not run: the shell found no such program (exit 127 and its words name the command's own
    /// program, see `own_program_missing`). No result, so no fix round and no hand-over: a machine without `cargo` on its
    /// PATH read as "tests failed", and the task went to the stronger model (design review 11). Or the environment failed
    /// before any test ran (`environment_failed`: no build cache, a full disk).
    pub cannot_run: bool,
    pub code: Option<i32>,
    pub secs: f64,
    /// Trimmed to what claude needs to fix the failure.
    pub output: String,
    /// The tests that failed, from the untrimmed output: Go's top-level names ("(build)" for a package that did not build),
    /// cargo's paths ("module::test"), pytest's ids ("tests/test_a.py::test_x"). Other runners: none.
    pub failed: Vec<String>,
    /// Of those, the ones that fail on the last commit too: not the change's doing, so not sent back as its failure.
    pub preexisting: Vec<String>,
}

/// Extra rounds claude gets to fix failing tests before the run ends as `verify_failed`.
pub const MAX_ROUNDS: u32 = 2;
const TIMEOUT: Duration = Duration::from_secs(600);
const MAX_LINES: usize = 120;
const MAX_CHARS: usize = 8000;
const CARGO: &str = "cargo test --quiet";
const NPM: &str = "npm test --silent";
/// Where a project keeps its Python, and what tazuna adds to it.
const VENVS: [&str; 4] = [".venv/bin/python", "venv/bin/python", ".venv/Scripts/python.exe", "venv/Scripts/python.exe"];
const PYTEST_FIRST: &str = " -m pytest -q -x";

/// The shell command that tests what changed, or None when nothing testable changed.
pub fn command(mode: &Mode, cwd: &Path, changed: &[String]) -> Option<String> {
    command_with_config(mode, cwd, changed, crate::repo_config::read_trusted(cwd).as_ref())
}

fn command_with_config(mode: &Mode, cwd: &Path, changed: &[String], cfg: Option<&crate::repo_config::Config>) -> Option<String> {
    match mode {
        Mode::Off => None,
        Mode::Command(c) => Some(c.clone()),
        Mode::Auto => {
            if let Some(cmd) = cfg.and_then(|c| c.verify.as_ref()) {
                return (!changed.is_empty()).then(|| cmd.clone());
            }
            detect(cwd, changed)
        }
    }
}

/// What `command` and `typecheck_command` would run of the project's own after this change, by name, without starting anything
/// of it (`detect` asks the project's python for pytest). `changed` None: after any change.
pub fn would(mode: &Mode, cwd: &Path, changed: Option<&[String]>) -> Option<String> {
    if !matches!(mode, Mode::Auto) {
        return None;
    }
    let cfg = crate::repo_config::read_trusted(cwd);
    let has = |f: &str, ext: &str| changed.map_or_else(|| cwd.join(f).exists(), |c| c.iter().any(|c| c.ends_with(ext)));
    let mut all = vec![];
    if changed.is_none_or(|c| touches_typecheck_with_config(cfg.as_ref(), c)) {
        all.extend(typecheck_command_with_config(mode, cwd, cfg.as_ref()).map(|c| c.replace(" --silent", "")));
    }
    if let Some(cmd) = cfg.as_ref().and_then(|c| c.verify.as_ref()) {
        if changed.is_none_or(|c| !c.is_empty()) {
            all.push(cmd.clone());
        }
        return (!all.is_empty()).then(|| all.join(", "));
    }
    if has("go.mod", ".go") || changed.is_none() && cwd.join("go.work").exists() { all.push("go test".into()) }
    if has("Cargo.toml", ".rs") && cwd.join("Cargo.toml").exists() { all.push("cargo test".into()) }
    if changed.is_none_or(|c| c.iter().any(|f| f.ends_with(".py"))) && has_python_tests(cwd) { all.push("pytest".into()) }
    if changed.is_none_or(|c| c.iter().any(|f| JS.iter().any(|e| f.ends_with(e)))) && !js_workspace(cwd) && js_tests(cwd, 3) { all.push("npm test".into()) }
    (!all.is_empty()).then(|| all.join(", "))
}

fn detect(cwd: &Path, changed: &[String]) -> Option<String> {
    let has = |ext: &str| changed.iter().any(|f| f.ends_with(ext));
    if has(".go") {
        // the packages that contain changed Go files (tests of other packages are not this run's business), each with the
        // folder of its module where that is one below this one
        let mut pkgs: Vec<(String, String)> = changed
            .iter()
            // the command runs through `sh -c`: only plain path characters, so a file name can't inject shell syntax
            .filter(|f| f.ends_with(".go") && !f.starts_with("vendor/") && safe_path(f) && cwd.join(f).exists())
            .map(|f| Path::new(f).parent().unwrap_or(Path::new("")))
            .filter_map(|d| {
                let module = go_module(cwd, d)?;
                let d = d.strip_prefix(module).unwrap_or(d).to_string_lossy().replace('\\', "/");
                Some((module.to_string_lossy().replace('\\', "/"), if d.is_empty() { "./".to_string() } else { format!("./{d}/") }))
            })
            .collect();
        pkgs.sort();
        pkgs.dedup();
        let runs: Vec<String> = pkgs.chunk_by(|a, b| a.0 == b.0).map(|m| {
            let test = format!("go test {}", m.iter().map(|p| p.1.as_str()).collect::<Vec<_>>().join(" "));
            if m[0].0.is_empty() { test } else { format!("cd {} && {test}", m[0].0) }
        }).collect();
        return match &runs[..] {
            [] => None,
            [one] => Some(one.clone()),
            all => Some(all.iter().map(|r| format!("({r})")).collect::<Vec<_>>().join(" && ")),
        };
    }
    if has(".rs") && cwd.join("Cargo.toml").exists() {
        return Some(CARGO.into());
    }
    if has(".py") && has_python_tests(cwd) {
        let has_pytest = |python: &Path| Command::new(python).args(["-c", "import pytest"]).stdin(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        // the project's own environment first: the machine's python lacks its packages, and `uv run` builds the project anew,
        // which needs the network (black: four checks "failed" on a build tool it could not download, 2026-12-24)
        if let Some(python) = VENVS.iter().find(|p| cwd.join(p).exists() && has_pytest(&cwd.join(p))) {
            return Some(format!("{python}{PYTEST_FIRST}"));
        }
        let pytest = has_pytest(Path::new("python3"));
        let uv = cwd.join("pyproject.toml").exists() && Command::new("uv").arg("--version").stdout(Stdio::null()).status().is_ok_and(|s| s.success());
        return Some(
            if pytest { format!("python3{PYTEST_FIRST}") } else if uv { "uv run -q pytest -q -x".into() } else { "python3 -m unittest discover -q".into() },
        );
    }
    if JS.iter().any(|e| has(e)) {
        // a workspace root (a monorepo): its test script runs every package, and even one package's can hold integration
        // and network tests. Astro's sent a fonts test that needs the network back as the agent's failure, and the own
        // loop spent 44 of a run's 49 minutes on it after fixing the task in 4 (suite run, 2026-11-13). The model runs the
        // tests that cover its change; tazuna's check keeps the type check, which reports only new errors.
        if js_workspace(cwd) {
            return None;
        }
        if npm_script(cwd, "test").is_some_and(|s| !s.contains("no test specified")) {
            return Some(NPM.into());
        }
        // no root test script (a monorepo whose packages test themselves): the nearest package of each changed file
        let mut pkgs: Vec<String> = changed
            .iter()
            .filter(|f| JS.iter().any(|e| f.ends_with(e)) && safe_path(f))
            .filter_map(|f| Path::new(f).ancestors().skip(1).take_while(|d| !d.as_os_str().is_empty()).find(|d| {
                npm_script(&cwd.join(d), "test").is_some_and(|s| !s.contains("no test specified"))
            }).map(|d| d.to_string_lossy().into_owned()))
            .collect();
        pkgs.sort();
        pkgs.dedup();
        return (!pkgs.is_empty()).then(|| pkgs.iter().map(|d| format!("npm --prefix {d} test --silent")).collect::<Vec<_>>().join(" && "));
    }
    None
}

/// The folder of the Go module that `dir` belongs to, where that is a folder below `cwd` ("" for `cwd`'s own or one above it;
/// None without any, where go can test nothing). Its tests run from there: from the top, go says "cannot find main module" or that the package is not in it.
/// Until 2026-12-29 that went back to the agent as a failed check, and to make it pass DeepSeek moved the project's go.mod to
/// the top, in six runs of six. A go.work at the top makes the packages of its modules reachable from there.
fn go_module<'a>(cwd: &Path, dir: &'a Path) -> Option<&'a Path> {
    let top = Some(Path::new(""));
    if cwd.join("go.work").exists() {
        return top;
    }
    dir.ancestors().take_while(|d| !d.as_os_str().is_empty()).find(|d| cwd.join(d).join("go.mod").exists())
        .or_else(|| top.filter(|_| std::path::absolute(cwd).is_ok_and(|c| c.ancestors().any(|d| d.join("go.mod").exists() || d.join("go.work").exists()))))
}

/// The packages with tests that use the changed ones (`pkgs`, "./dir/" as `detect` writes them) in their own code or their
/// tests: the two that use the most of them, of equals the ones with the most test files. In a Go module those are the
/// packages that test the parts together (Hugo's hugolib, k6's internal/cmd/tests). On 8 saved patches that broke a test the
/// check had not run, the broken one was in these two each time (CHANGELOG 0.16.7); all of them, or the first 8 by
/// name (0.1.238), took too long.
fn go_users(cwd: &Path, pkgs: &[&str], checks: &Checks) -> Vec<String> {
    const MAX: usize = 2;
    let f = "{{.ImportPath}}|{{.Dir}}|{{len .TestGoFiles}} {{len .XTestGoFiles}}|{{join .Imports \",\"}},{{join .TestImports \",\"}},{{join .XTestImports \",\"}}";
    let (code, out, _) = run_limited(cwd, &format!("go list -e -f '{f}' ./..."), TIMEOUT, checks);
    if code != Some(0) {
        return vec![];
    }
    let root = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    let rel = |dir: &str| Path::new(dir).canonicalize().ok().and_then(|d| d.strip_prefix(&root).ok().map(|r| r.to_string_lossy().replace('\\', "/")))
        .map(|r| if r.is_empty() { "./".to_string() } else { format!("./{r}/") });
    // (import path, folder, test files, imports)
    let rows: Vec<(&str, String, usize, std::collections::HashSet<&str>)> = out.lines().filter_map(|l| {
        let mut p = l.splitn(4, '|');
        let (path, dir, tests, imports) = (p.next()?, p.next()?, p.next()?, p.next()?);
        Some((path, rel(dir)?, tests.split(' ').filter_map(|n| n.parse::<usize>().ok()).sum(), imports.split(',').collect()))
    }).collect();
    let changed: Vec<&str> = rows.iter().filter(|r| pkgs.contains(&r.1.as_str())).map(|r| r.0).collect();
    let mut found: Vec<(usize, usize, &str)> = rows.iter()
        .filter(|r| r.2 > 0 && !pkgs.contains(&r.1.as_str()) && !r.1.starts_with("./vendor/") && safe_path(&r.1))
        .map(|r| (changed.iter().filter(|c| r.3.contains(*c)).count(), r.2, r.1.as_str()))
        .filter(|r| r.0 > 0)
        .collect();
    found.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then(a.2.cmp(b.2)));
    found.truncate(MAX);
    found.into_iter().map(|r| r.2.to_string()).collect()
}

/// How long the check of the packages that use a changed one may take in all, with the second run of what failed and the look
/// at the last commit. Past it they say nothing. (A limit on the first run alone let one on Gitea take 325 s, 2026-12-25.)
const USERS_LIMIT: Duration = Duration::from_secs(120);

/// Whether the check goes on to the packages that use a changed one: after the own loop's changes. It broke a test there in 6
/// of 83 saved Go runs, claude in none of 99, for whom it would only take time (CHANGELOG 0.16.7).
pub fn checks_users(mode: &Mode, own_loop: bool) -> bool {
    matches!(mode, Mode::Auto) && own_loop
}

/// The changed Go packages' tests passed (`o`, by tazuna's own command `tests`): now those of the packages that use them
/// (`go_users`). A failure there counts only if it is the change's: it fails again when run again, and not on the last commit.
pub fn check_users(cwd: &Path, tests: Option<&str>, o: Outcome, checks: &Checks) -> Outcome {
    users_within(cwd, tests, o, USERS_LIMIT, checks)
}

fn users_within(cwd: &Path, tests: Option<&str>, o: Outcome, limit: Duration, checks: &Checks) -> Outcome {
    // a project whose tests outran the limit twice is not asked a third time by this tazuna: in a chat it would cost every
    // reply two minutes for nothing (Terraform's take that long). Twice: the first time may have been the build
    static SLOW: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());
    let slow = || SLOW.lock().unwrap_or_else(|e| e.into_inner());
    // (of a module below this folder the changed packages' own tests are enough)
    let Some(Runner::Go("", pkgs)) = tests.filter(|_| o.ok).and_then(|t| Runner::of(cwd, t)) else { return o };
    if slow().iter().filter(|p| *p == cwd).count() >= 2 || !checks.start_added() {
        return o;
    }
    let t0 = Instant::now();
    // inside the user's own GOTMPDIR, if there is one
    let tmp = std::env::var_os("GOTMPDIR").filter(|d| !d.is_empty()).map_or_else(std::env::temp_dir, Into::into)
        .join(format!("tazuna-go-{}-{}", std::process::id(), crate::platform::random::<4>().iter().map(|b| format!("{b:02x}")).collect::<String>()));
    if std::fs::create_dir_all(&tmp).is_err() {
        return o;
    }
    let checks = &checks.within(limit, &tmp);
    let out = users_of(cwd, pkgs, o, limit, checks);
    if checks.out_of_time() {
        slow().push(cwd.to_path_buf());
    }
    // what was ended may write for a moment longer
    for _ in 0..20 {
        if std::fs::remove_dir_all(&tmp).is_ok() || !tmp.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Outcome { secs: out.secs + t0.elapsed().as_secs_f64(), ..out }
}

fn users_of(cwd: &Path, pkgs: &str, o: Outcome, limit: Duration, checks: &Checks) -> Outcome {
    let users = go_users(cwd, &pkgs.split(' ').collect::<Vec<_>>(), checks).join(" ");
    if users.is_empty() {
        return o;
    }
    let cmd = format!("go test {users}");
    let (u, raw) = run_whole(cwd, &cmd, limit, checks);
    if u.code.is_none() || u.cannot_run {
        return o; // out of time, stopped, or no build cache: no result
    }
    let runner = Runner::Go("", &users);
    let named: Vec<String> = u.failed.iter().filter(|t| *t != "(build)" && runner.asks(t)).cloned().collect();
    // Caddy's and Prometheus' tests of the whole program fail now and then: 3 of 37 saved patches (2026-12-24)
    let mut failed: Vec<String> = if named.is_empty() { vec![] } else { runner.failing(cwd, cwd, &named, &raw, checks).into_iter().map(|(t, _)| t).collect() };
    let old = if failed.is_empty() { vec![] } else { failing_before(cwd, &cmd, &failed, &raw, checks).unwrap_or_default() };
    failed.retain(|t| !old.contains(t));
    // a package that does not build: the change's, unless it did not build before either (a C library missing here)
    let unbuilt = go_unbuilt(&raw);
    if !unbuilt.is_empty() {
        let before = without_change(cwd, checks, |at| go_unbuilt(&run_limited(at, &format!("go test -run '^$' {users}"), TIMEOUT, checks).1)).unwrap_or_default();
        if unbuilt.iter().any(|p| !before.contains(p)) {
            failed.push("(build)".into());
        }
    }
    if checks.stopped() {
        return o;
    }
    if failed.is_empty() {
        return Outcome { cmd: format!("{} + {cmd}", o.cmd), preexisting: [o.preexisting, old].concat(), ..o };
    }
    let own = own_lines(&raw, &failed.iter().map(String::as_str).collect::<Vec<_>>(), "").unwrap_or_else(|| trim(&raw));
    let others: Vec<&String> = named.iter().filter(|t| !failed.contains(t)).collect();
    let others = if others.is_empty() { String::new() } else { format!(" Not yours to fix, they fail without your change or only now and then: {}.", listed(&others)) };
    Outcome { cmd, ok: false, no_tests: false, timed_out: false, cannot_run: false, code: u.code, secs: o.secs,
        output: format!("These packages use the ones you changed.{others}\n\n{own}"), failed, preexisting: old }
}

/// The packages a `go test` output reports as not built.
fn go_unbuilt(out: &str) -> Vec<String> {
    out.lines().filter(|l| l.starts_with("FAIL") && (l.contains("[build failed]") || l.contains("[setup failed]")))
        .filter_map(|l| l.split_whitespace().nth(1)).map(String::from).collect()
}

/// A JavaScript workspace root: npm or yarn `workspaces`, pnpm-workspace.yaml, or lerna.json.
fn js_workspace(cwd: &Path) -> bool {
    cwd.join("pnpm-workspace.yaml").exists()
        || cwd.join("lerna.json").exists()
        || std::fs::read_to_string(cwd.join("package.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .is_some_and(|v| !v["workspaces"].is_null())
}

const JS: [&str; 6] = [".ts", ".tsx", ".js", ".jsx", ".mts", ".cts"];

fn npm_script(dir: &Path, name: &str) -> Option<String> {
    let pkg = std::fs::read_to_string(dir.join("package.json")).ok()?;
    serde_json::from_str::<serde_json::Value>(&pkg).ok()?["scripts"][name].as_str().map(String::from)
}

/// The repo's own type check (trusted `.tazuna.json` `typecheck`, or its `typecheck` npm script). Tests alone miss
/// type errors: runners like tsx strip types.
pub fn typecheck_command(mode: &Mode, cwd: &Path) -> Option<String> {
    typecheck_command_with_config(mode, cwd, crate::repo_config::read_trusted(cwd).as_ref())
}

fn typecheck_command_with_config(mode: &Mode, cwd: &Path, cfg: Option<&crate::repo_config::Config>) -> Option<String> {
    if !matches!(mode, Mode::Auto) {
        return None;
    }
    if let Some(cmd) = cfg.and_then(|c| c.typecheck.as_ref()) {
        return Some(cmd.clone());
    }
    ["typecheck", "type-check"].into_iter().find(|s| npm_script(cwd, s).is_some()).map(|s| format!("npm run {s} --silent"))
}

/// Whether a change can affect types (worth running the type check after it).
pub fn touches_types(changed: &[String]) -> bool {
    changed.iter().any(|f| JS.iter().any(|e| f.ends_with(e)) || f.ends_with("tsconfig.json") || f.ends_with("package.json"))
}

/// Whether a change should trigger the repo's type check: honours trusted `.tazuna.json` `typecheck_extensions`
/// (empty list means any changed file when `typecheck` is configured), otherwise falls back to `touches_types`.
pub fn touches_typecheck(cwd: &Path, changed: &[String]) -> bool {
    touches_typecheck_with_config(crate::repo_config::read_trusted(cwd).as_ref(), changed)
}

fn touches_typecheck_with_config(cfg: Option<&crate::repo_config::Config>, changed: &[String]) -> bool {
    if let Some(c) = cfg.filter(|c| c.typecheck.is_some()) {
        if c.typecheck_extensions.is_empty() {
            return !changed.is_empty();
        }
        return changed.iter().any(|f| c.typecheck_extensions.iter().any(|e| f.ends_with(e)));
    }
    touches_types(changed)
}

/// Normalizes a compiler or typechecker error line into `<path>: <error message>` without line/column numbers.
/// Supports TypeScript (`path(line,col): error TS...`), colon-delimited (`path:line[:col]: error[:|[| ]...`, e.g.
/// rustc `--message-format=short`, mypy, clang/gcc), and dash-delimited (`path:line[:col] - error[:| ]...`, e.g.
/// pyright, tsc --pretty).
fn diagnostic_key(l: &str) -> Option<String> {
    if let Some(i) = l.find("): error TS") {
        let path = &l[..l[..i].rfind('(')?];
        return Some(format!("{path}: {}", &l[i + 3..]));
    }
    for (sep, msg_off) in [(" - error", 3usize), (": error", 2usize)] {
        if let Some(i) = l.find(sep) {
            let after = l.get(i + sep.len()..).unwrap_or_default();
            if !(after.starts_with(':') || after.starts_with('[') || after.starts_with(' ')) {
                continue;
            }
            let loc = l[..i].trim();
            let (rest, tail) = loc.rsplit_once(':')?;
            if tail.is_empty() || !tail.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            // optional second trailing number is the column (path:line:col); otherwise path:line
            let path = match rest.rsplit_once(':') {
                Some((p, mid)) if !p.is_empty() && !mid.is_empty() && mid.bytes().all(|b| b.is_ascii_digit()) => p,
                _ => rest,
            };
            if !path.is_empty() && !path.contains(char::is_whitespace) {
                return Some(format!("{path}: {}", &l[i + msg_off..]));
            }
        }
    }
    None
}

/// Type errors in `after` that `before` did not have. Errors are compared without their line and column, so code that
/// only moved is not new; many repos carry known errors, so a failing type check alone means nothing.
pub fn new_type_errors(before: &str, after: &str) -> Vec<String> {
    let mut known: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for k in before.lines().filter_map(diagnostic_key) {
        *known.entry(k).or_default() += 1;
    }
    after
        .lines()
        .filter(|l| match diagnostic_key(l) {
            Some(k) => match known.get_mut(&k) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    false
                }
                _ => true,
            },
            None => false,
        })
        .map(String::from)
        .collect()
}

/// The checks of a conversation at work, and whether the user stopped them. Until review 44 a stop left them running, up to
/// ten minutes. The default: nobody can stop them (a headless run: ctrl-c reaches them with tazuna, so they stay in its
/// process group; here each has its own, as the terminal's keys are tazuna's).
#[derive(Clone, Default)]
pub struct Checks {
    work: Option<std::sync::Arc<std::sync::Mutex<AtWork>>>,
    /// When all of them together must have ended (`within`), and where Go builds meanwhile.
    until: Option<Instant>,
    go_tmp: Option<std::path::PathBuf>,
    /// What stood before the run's own commits (runlog.rs `Run::base`), where it made some.
    base: Option<String>,
}

#[derive(Default)]
struct AtWork {
    stopped: bool,
    trees: Vec<crate::platform::Tree>,
    /// A message waits for the check to end, and whether the added packages (`check_users`) are what runs.
    waiting: bool,
    added: bool,
}

impl AtWork {
    fn stop(&mut self) {
        self.stopped = true;
        self.trees.iter().for_each(|t| t.kill());
    }
}

impl Checks {
    pub fn stoppable() -> Self {
        Self { work: Some(Default::default()), ..Self::default() }
    }

    /// The same checks with one time limit for all that is started from here on; past it they count as stopped. Go builds in
    /// `go_tmp`: a `go test` that is ended leaves its build there, up to 3.6 GB of Telegraf's (2026-12-25).
    fn within(&self, limit: Duration, go_tmp: &Path) -> Self {
        Self { until: Some(Instant::now() + limit), go_tmp: Some(go_tmp.into()), ..self.clone() }
    }

    /// The same checks for a run that committed on top of `base`: what failed before its change is asked there.
    pub fn since(&self, base: Option<String>) -> Self {
        Self { base, ..self.clone() }
    }

    /// The commit without the run's change, for git and in words.
    fn before(&self) -> (&str, &'static str) {
        self.base.as_deref().map_or(("HEAD", "the last commit"), |b| (b, "the commit you started from"))
    }

    fn out_of_time(&self) -> bool {
        self.until.is_some_and(|u| Instant::now() >= u)
    }

    fn at_work(&self) -> Option<std::sync::MutexGuard<'_, AtWork>> {
        self.work.as_ref().map(|c| c.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn stopped(&self) -> bool {
        self.out_of_time() || self.at_work().is_some_and(|c| c.stopped)
    }

    /// Ends the checks at work and everything they started; none starts until `may_run`.
    pub fn stop(&self) {
        if let Some(mut c) = self.at_work() {
            c.stop();
        }
    }

    /// A message waits for the check: the added packages end, or do not start. What the changed ones' own tests said stays.
    pub fn give_way(&self) {
        if let Some(mut c) = self.at_work() {
            c.waiting = true;
            if c.added {
                c.stop();
            }
        }
    }

    /// The added packages' turn: not with a message waiting.
    fn start_added(&self) -> bool {
        self.at_work().is_none_or(|mut c| {
            c.added = !c.waiting && !c.stopped;
            c.added
        })
    }

    #[cfg(test)]
    pub fn gives_way(&self) -> bool {
        !self.start_added()
    }

    pub fn may_run(&self) {
        if let Some(mut c) = self.at_work() {
            (c.stopped, c.waiting, c.added) = (false, false, false);
        }
    }
}

/// Runs the tests and the type check side by side and folds them into one outcome. `types` is the type check command
/// and its output from before the run.
pub fn check(cwd: &Path, tests: Option<String>, types: Option<(String, String)>, checks: &Checks) -> Outcome {
    let tc = types.map(|(cmd, before)| {
        let (cwd, checks) = (cwd.to_path_buf(), checks.clone());
        std::thread::spawn(move || {
            let (code, after, secs) = run_limited(&cwd, &cmd, TIMEOUT, &checks);
            // the type checker is not on this machine: no result (its "command not found" holds no TS error, and read as a pass)
            let missing = code == Some(127) && own_program_missing(&cmd, &after);
            (cmd, new_type_errors(&before, &after), secs, missing)
        })
    });
    let mut o = tests.map(|c| {
        let run = |cmd: &str| {
            let (o, raw) = run_whole(cwd, cmd, TIMEOUT, checks);
            let o = preexisting(o, &raw, checks.before().1, |o| failing_before(cwd, &o.cmd, &o.failed, &raw, checks));
            (npm_before(o, &raw, cwd, checks), raw)
        };
        let (mut o, raw) = run(&c);
        if o.ok && o.preexisting.iter().any(|t| t == "(build)") && !raw.lines().any(|l| l.starts_with("ok  ")) {
            // nothing built, before the change as little as now: nothing was verified
            (o.ok, o.cannot_run) = (false, true);
        }
        // cargo stops at the first test program with a failure, `pytest -x` at the first failure: behind one that was there
        // before, the rest has not run yet
        if let Some(all) = whole(&c).filter(|_| o.ok && !o.preexisting.is_empty()) {
            let (raw, first) = (&mut String::new(), o.secs);
            (o, *raw) = run(&all);
            o.secs += first;
            if o.ok && !any_passed(raw) {
                // nothing but old failures (a package missing on this machine): nothing was verified
                (o.ok, o.cannot_run) = (false, true);
            }
        }
        o
    });
    let Some((cmd, errors, secs, missing)) = tc.and_then(|h| h.join().ok()) else {
        return o.unwrap_or_else(|| Outcome { cmd: String::new(), ok: true, no_tests: true, timed_out: false, cannot_run: false, code: None, secs: 0.0, output: String::new(), failed: vec![], preexisting: vec![] });
    };
    let base = o.take().unwrap_or(Outcome { cmd: String::new(), ok: true, no_tests: false, timed_out: false, cannot_run: false, code: Some(0), secs: 0.0, output: String::new(), failed: vec![], preexisting: vec![] });
    let cmd = if base.cmd.is_empty() { cmd } else { format!("{} + {cmd}", base.cmd) };
    if missing && base.ok {
        // the tests' failure stands by itself; their pass without the type check is not "verified"
        return Outcome { cmd, ok: false, no_tests: false, cannot_run: true, code: Some(127), secs: base.secs.max(secs), ..base };
    }
    if errors.is_empty() {
        return Outcome { cmd, no_tests: false, secs: base.secs.max(secs), ..base };
    }
    let shown: Vec<&str> = errors.iter().take(40).map(String::as_str).collect();
    let mut output = format!("{} new type error(s):\n{}", errors.len(), shown.join("\n"));
    if !base.ok {
        output = format!("{}\n\n{output}", base.output);
    }
    Outcome { cmd, ok: false, no_tests: false, timed_out: false, cannot_run: false, code: base.code.filter(|&c| c != 0).or(Some(1)), secs: base.secs.max(secs), output: trim(&output), ..base }
}

/// Whether verify can test this repo at all: a command given, or one it would find (a Go module, a Cargo crate, Python
/// tests, a package.json test script at the root or in a package up to three folders down). Test scope tells claude that
/// tazuna runs the tests at the end; without a test command that would not happen.
pub fn covers(mode: &Mode, cwd: &Path) -> bool {
    covers_with_config(mode, cwd, crate::repo_config::read_trusted(cwd).as_ref())
}

fn covers_with_config(mode: &Mode, cwd: &Path, cfg: Option<&crate::repo_config::Config>) -> bool {
    match mode {
        Mode::Off => false,
        Mode::Command(_) => true,
        Mode::Auto => cfg.is_some_and(|c| c.verify.is_some())
            || ["go.mod", "go.work", "Cargo.toml"].iter().any(|f| cwd.join(f).exists())
            || has_python_tests(cwd)
            || (!js_workspace(cwd) && js_tests(cwd, 3)),
    }
}

fn js_tests(dir: &Path, depth: u32) -> bool {
    if npm_script(dir, "test").is_some_and(|s| !s.contains("no test specified")) {
        return true;
    }
    depth > 0
        && std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            e.file_type().is_ok_and(|t| t.is_dir()) && !name.starts_with('.') && name != "node_modules" && js_tests(&e.path(), depth - 1)
        })
}

fn has_python_tests(cwd: &Path) -> bool {
    let named_test = |n: &str| n.ends_with(".py") && (n.starts_with("test_") || n.ends_with("_test.py"));
    ["pytest.ini", "conftest.py", "tests"].iter().any(|f| cwd.join(f).exists())
        || std::fs::read_dir(cwd).into_iter().flatten().flatten().any(|e| named_test(&e.file_name().to_string_lossy()))
}

pub(crate) fn safe_path(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('-') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._/-".contains(&b))
}

/// Runs the command (blocking; call from a thread) with a timeout.
pub fn run(cwd: &Path, cmd: &str) -> Outcome {
    run_for(cwd, cmd, TIMEOUT, &Checks::default())
}

fn run_for(cwd: &Path, cmd: &str, limit: Duration, checks: &Checks) -> Outcome {
    run_whole(cwd, cmd, limit, checks).0
}

/// The outcome and the whole output it was read from.
fn run_whole(cwd: &Path, cmd: &str, limit: Duration, checks: &Checks) -> (Outcome, String) {
    let (code, output, secs) = run_limited(cwd, cmd, limit, checks);
    let no_tests = code == Some(5) && (cmd.contains("pytest") || cmd.contains("unittest"));
    let timed_out = code.is_none() && secs >= limit.as_secs_f64();
    let failed = failures(&output);
    let cannot_run = code == Some(127) && own_program_missing(cmd, &output)
        || code.is_some_and(|c| c != 0) && failed.iter().all(|t| t == "(build)") && (environment_failed(&output) || could_not_prepare(cmd, &output));
    (Outcome { cmd: cmd.into(), ok: code == Some(0), no_tests, timed_out, cannot_run, code, secs, failed, preexisting: vec![], output: trim(&output) }, output)
}

/// Whether a failed run's output says the machine failed, not the code: Go could not set up its build or module cache or
/// find its GOROOT, or the disk is full. Two runs of round cf (2026-12-02) lost 190-470 s each when the end-of-run check
/// failed in 0.1 s with `failed to initialize build cache at /tmp/gocache-…`: sent back as a fix round, the model spent
/// ~30 calls probing mounts and processes. A run that names failing tests (`--- FAIL`) ran them: those are failures.
// ponytail: phrases, Go's and the OS's; other runners' setup failures stay fix rounds until one shows up
fn environment_failed(output: &str) -> bool {
    output.lines().map(str::to_lowercase).any(|l| {
        ["failed to initialize build cache", "gocache is not defined", "cannot find goroot", "module cache not found", "no space left on device"]
            .iter().any(|p| l.contains(p))
            || l.contains("permission denied") && ["go-build", "build cache", "gocache"].iter().any(|p| l.contains(p))
    })
}

/// Whether uv or cargo could not get what the tests need: no network, a proxy that refuses, or a project whose environment has
/// no pytest (Django runs its tests in its own way). Nothing the change can repair. Three runs on black (2026-12-24) were sent back for it, and each proved by hand that the tests pass without the
/// download. A package that does not exist is the change's ("no matching package named").
fn could_not_prepare(cmd: &str, output: &str) -> bool {
    let phrases: &[&str] = if cmd.starts_with("uv ") {
        &["failed to fetch: ", "error sending request for url", "network connectivity is disabled", "failed to spawn: pytest", "failed to spawn: `pytest`"]
    } else if cmd.starts_with("cargo ") {
        &["failed to download from `", "could not resolve host", "couldn't connect to server", "but --offline was specified"]
    } else {
        return false;
    };
    output.lines().map(str::to_lowercase).any(|l| phrases.iter().any(|p| l.contains(p)))
}

/// Whether a shell's exit 127 says that the command's own program is not on this machine: its output names the first word
/// of the command (or of a part after `&&`, `;`, `|`; `VAR=x` words before it skipped) as not found, in sh's and bash's
/// words ("cargo: command not found"), dash's ("cargo: not found") or zsh's ("command not found: cargo"). Any other 127
/// is a failure like every other: a test script that calls a binary the change renamed, or `npm test` whose script names
/// a tool that was never installed, also end in 127, and the model has to hear about those. Windows runs the command in
/// Git Bash, which says it as bash does; a tool missing inside an npm script exits 1 there (cmd.exe), a failure as here.
fn own_program_missing(cmd: &str, output: &str) -> bool {
    let parts = cmd.replace("&&", ";").replace("||", ";").replace('|', ";");
    let programs: Vec<&str> = parts.split(';').filter_map(|p| p.split_whitespace().find(|w| !(w.contains('=') && !w.starts_with('=')))).collect();
    // the name as a word of its own: "go: not found" is not in "./bin/go: not found"
    let names = |line: &str, what: &str| line.match_indices(what).any(|(i, _)| i == 0 || line[..i].ends_with([' ', '\t']));
    output.lines().any(|l| {
        programs.iter().any(|p| names(l, &format!("{p}: command not found")) || names(l, &format!("{p}: not found")) || l.trim_end().ends_with(&format!("not found: {p}")))
    })
}

/// The Go tests a `go test` output reports failing, by top-level name (a subtest counts as its test), once each; packages
/// that did not build or set up count as one "(build)".
fn go_failures(out: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for l in out.lines() {
        let name = if let Some(rest) = l.trim_start().strip_prefix("--- FAIL: ") {
            rest.split([' ', '/']).next().unwrap_or_default().to_string()
        } else if l.starts_with("FAIL") && (l.contains("[build failed]") || l.contains("[setup failed]")) {
            "(build)".to_string()
        } else {
            continue;
        };
        if !name.is_empty() && !v.contains(&name) {
            v.push(name);
        }
    }
    v
}

/// The failing tests a test output names, whichever of the three runners wrote it: their formats have nothing in common.
fn failures(out: &str) -> Vec<String> {
    let mut v = go_failures(out);
    for t in cargo_failures(out).into_iter().chain(pytest_failures(out)) {
        if !v.contains(&t) {
            v.push(t);
        }
    }
    v
}

/// The tests in the list that Rust's test harness prints before "test result: FAILED", one line each, indented by four. The
/// "failures:" before it opens the tests' own output, which may hold anything.
fn cargo_failures(out: &str) -> Vec<String> {
    let (mut v, mut list) = (vec![], None::<Vec<String>>);
    for l in out.lines() {
        if l == "failures:" {
            list = Some(vec![]);
        } else if l.starts_with("test result: FAILED") {
            v.extend(list.take().unwrap_or_default());
        } else if let Some(names) = &mut list {
            match l.strip_prefix("    ") {
                Some(n) if !n.starts_with(' ') => names.push(n.trim_end().to_string()),
                _ if l.is_empty() => {}
                _ => list = None,
            }
        }
    }
    v
}

/// The tests (and the files that could not be read) in pytest's "short test summary info", by their ids.
fn pytest_failures(out: &str) -> Vec<String> {
    out.lines().skip_while(|l| !(l.starts_with('=') && l.contains(" short test summary info "))).skip(1).take_while(|l| !l.starts_with('=') || l.contains(" short test summary info "))
        .filter_map(|l| l.strip_prefix("FAILED ").or_else(|| l.strip_prefix("ERROR ")))
        .map(|l| {
            // "id - reason"; a parameter in brackets may hold " - " too
            let mut depth = 0i32;
            let end = l.char_indices().find(|(i, c)| {
                depth += match c { '[' => 1, ']' => -1, _ => 0 };
                depth <= 0 && l[*i..].starts_with(" - ")
            });
            l[..end.map_or(l.len(), |(i, _)| i)].trim_end().to_string()
        }).filter(|t| t.split("::").next().is_some_and(|f| f.ends_with(".py"))).collect()
}

/// The command that runs all the tests where tazuna's own stops early.
fn whole(cmd: &str) -> Option<String> {
    if cmd == CARGO {
        return Some(format!("{CARGO} --no-fail-fast"));
    }
    cmd.strip_suffix(" -x").filter(|c| c.ends_with("pytest -q")).map(|c| format!("{c} --continue-on-collection-errors"))
}

/// Whether cargo's or pytest's totals count a test that passed ("589 passed").
fn any_passed(out: &str) -> bool {
    out.match_indices(" passed").any(|(i, _)| out[..i].rsplit(|c: char| !c.is_ascii_digit()).next().is_some_and(|n| n.parse::<u64>().is_ok_and(|n| n > 0)))
}

/// What a failed verification failed on, so a fix round that changed nothing is told from one that moved on: the failing
/// tests by name, sorted; else (a package that did not build, type errors, another runner) the output without its
/// timings (`timing`), which differ on every run.
pub fn failure_key(o: &Outcome) -> String {
    if o.output.starts_with(FAILED_BEFORE) {
        // told once which failures are its own to find: asked again, it has the same answer, and a test that fails now and then
        // would make every round look new
        return FAILED_BEFORE.into();
    }
    if !o.failed.is_empty() && !o.failed.iter().any(|t| t == "(build)") {
        let mut names = o.failed.clone();
        names.sort();
        return names.join(" ");
    }
    o.output.split_whitespace().filter(|w| !timing(w)).collect::<Vec<_>>().join(" ")
}

/// "0.12s", "(3ms)" or a time of day ("02:24:06").
fn timing(word: &str) -> bool {
    let w = word.trim_matches(|c| "()[],;".contains(c));
    w.strip_suffix('s').map(|n| n.strip_suffix('m').unwrap_or(n)).is_some_and(|n| n.parse::<f64>().is_ok())
        || w.split(':').count() == 3 && w.split(':').all(|n| n.len() == 2 && n.parse::<u8>().is_ok())
}

/// A failed verify whose failing tests also fail on the last commit is not the change's doing: those go back to the
/// agent as "not yours", and when all of them do, the run counts as verified. k6's TestStdLogOutputIsSet times out
/// behind the bench's proxy on untouched code too; tazuna sent it back twice in every run, the agent proved twice by hand
/// that it failed without its change, and one run cleared the proxy variables in the test to make it pass (2026-11-10).
fn preexisting(mut o: Outcome, raw: &str, commit: &str, before: impl FnOnce(&Outcome) -> Option<Vec<String>>) -> Outcome {
    if o.ok || o.timed_out || o.cannot_run || o.failed.is_empty() {
        return o;
    }
    let old = before(&o).unwrap_or_default();
    let new: Vec<&str> = o.failed.iter().filter(|t| !old.contains(t)).map(String::as_str).collect();
    if new.is_empty() {
        o.ok = true;
        o.output = format!("{} fail on {commit} too, without this change: left alone", listed(&old));
    } else {
        if let Some(own) = own_lines(raw, &new, &o.output) {
            o.output = own;
        }
        if !old.is_empty() {
            o.output = format!("{} also fail on {commit}, without your change: not yours to fix. Fix {}.\n\n{}", listed(&old), listed(&new), o.output);
        }
    }
    o.preexisting = old;
    o
}

pub fn listed(names: &[impl AsRef<str>]) -> String {
    const MAX: usize = 30;
    let more = names.len().saturating_sub(MAX);
    let word = |n| if n == "(build)" { "packages that do not build" } else { n };
    format!("{}{}", names[..names.len() - more].iter().map(|n| word(n.as_ref())).collect::<Vec<_>>().join(", "), if more > 0 { format!(" and {more} more") } else { String::new() })
}

/// The failures by name with their own lines, where `shown` (the output, cut) lost any of them. The head and tail of a long
/// output need not hold the failure: Gitea's integration tests print on for thousands of lines after it, so 16 of 17 fix
/// rounds asked for a fix and named no test. The agents ran the 7-minute suite again to find the name, or gave up ("the
/// output you pasted doesn't name the failing test"), 2026-12-23.
fn own_lines(raw: &str, names: &[&str], shown: &str) -> Option<String> {
    let blocks: Vec<Vec<&str>> = names.iter().map(|n| failure_lines(raw, n)).collect();
    if blocks.iter().flatten().all(|l| shown.contains(l)) {
        return None;
    }
    let per = MAX_CHARS / blocks.len().clamp(1, 10);
    let texts: Vec<String> = blocks.iter().take(10).map(|b| {
        let b = b.join("\n");
        crate::outcap::head_tail(&b, per, per * 2 / 3, |n| format!("[... {n} lines trimmed ...]")).unwrap_or(b)
    }).collect();
    Some(format!("Failing: {}\n\n{}", listed(names), texts.join("\n")))
}

/// What a test output says about one failing test. `go test`: its "--- FAIL" line, its log (indented) and, if it crashed, the
/// trace; for "(build)" the compile errors of the packages that did not build. cargo: its "---- name stdout ----" part;
/// pytest: the part under its name between underscores.
fn failure_lines<'a>(raw: &'a str, name: &str) -> Vec<&'a str> {
    let part = |starts: &dyn Fn(&str) -> bool, ends: &dyn Fn(&str) -> bool| -> Vec<&'a str> {
        let (mut on, mut v) = (false, vec![]);
        for l in raw.lines() {
            on = starts(l) || on && !ends(l);
            if on {
                v.push(l);
            }
        }
        while v.last().is_some_and(|l| l.is_empty()) {
            v.pop();
        }
        v
    };
    if let Some((file, test)) = name.split_once(".py").map(|(f, t)| (format!("{f}.py"), t.trim_start_matches("::").replace("::", "."))) {
        let titles = if test.is_empty() { vec![format!("ERROR collecting {file}")] } else { vec![test.clone(), format!("ERROR at setup of {test}"), format!("ERROR at teardown of {test}")] };
        // (a line of only underscores and spaces parts the frames of one traceback)
        let title = |l: &str| Some(l.trim_matches(['_', ' '])).filter(|t| l.starts_with('_') && l.ends_with('_') && !t.is_empty()).map(str::to_string);
        return part(&|l| title(l).is_some_and(|t| titles.iter().any(|x| x.trim_matches('_') == t)), &|l| title(l).is_some() || l.starts_with("==="));
    }
    let head = format!("---- {name} stdout ----");
    if raw.contains(&head) {
        return part(&|l| l == head, &|l| l == "failures:" || l.starts_with("---- ") && l.ends_with(" stdout ----"));
    }
    let (build, mut on, mut crash, mut v) = (name == "(build)", false, false, vec![]);
    for l in raw.lines() {
        let unbuilt = l.starts_with("FAIL") && (l.contains("[build failed]") || l.contains("[setup failed]"));
        if if build { l.starts_with("# ") || unbuilt } else { l.strip_prefix("--- FAIL: ").and_then(|r| r.split(' ').next()) == Some(name) } {
            (on, crash) = (!unbuilt, false);
            v.push(l);
            continue;
        }
        crash |= on && !build && (l.starts_with("panic: ") || l.starts_with("fatal error: "));
        on &= !["--- ", "=== ", "FAIL", "ok  ", "?   "].iter().any(|p| l.starts_with(p)) && (build || crash || l.is_empty() || l.starts_with([' ', '\t']));
        if on {
            v.push(l);
        }
    }
    v
}

/// What a test said, without its tree's folder and without digits, to compare two trees.
fn plain(said: &str, root: &Path) -> String {
    let real = root.canonicalize().unwrap_or_else(|_| root.into());
    said.replace(&*real.to_string_lossy(), "").replace(&*root.to_string_lossy(), "").chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// How one of tazuna's own test commands runs on another tree.
enum Runner<'a> {
    /// The module's folder ("": this one) and the packages.
    Go(&'a str, &'a str),
    Cargo,
    /// The command up to pytest's options, and those.
    Pytest(String, &'static str),
}

impl Runner<'_> {
    fn of<'a>(cwd: &Path, cmd: &'a str) -> Option<Runner<'a>> {
        let (module, test) = cmd.strip_prefix("cd ").and_then(|c| c.split_once(" && ")).filter(|(m, _)| safe_path(m)).unwrap_or(("", cmd));
        if let Some(pkgs) = test.strip_prefix("go test ").filter(|p| p.split(' ').all(|p| p.starts_with("./") && safe_path(p))) {
            return Some(Runner::Go(module, pkgs));
        }
        if cmd == CARGO || whole(CARGO).is_some_and(|c| c == cmd) {
            return Some(Runner::Cargo);
        }
        let (program, args) = [" -q -x", " -q --continue-on-collection-errors"].into_iter().find_map(|a| Some((cmd.strip_suffix(a)?, a)))?;
        let here = |p: &Path| quoted(&p.to_string_lossy());
        Some(Runner::Pytest(match program {
            "python3 -m pytest" => program.into(),
            // uv finds the project by the folder it runs in: this one, with its environment as it is
            "uv run -q pytest" => format!("uv run -q --no-sync --project {} pytest", here(cwd)),
            _ => format!("{} -m pytest", here(&cwd.join(VENVS.iter().find(|v| program == format!("{v} -m pytest"))?))),
        }, args))
    }

    /// Whether a failing test's name can be asked about there.
    fn asks(&self, test: &str) -> bool {
        let plain = |more: &[u8]| !test.is_empty() && test.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || more.contains(&b));
        match self {
            Runner::Go(..) => test == "(build)" || plain(b""),
            Runner::Cargo => plain(b":"), // not a doc test ("src/lib.rs - parse (line 12)"): its line moves with the change
            Runner::Pytest(..) => true,
        }
    }

    /// What made `test` fail, for the comparison of two trees: a test that fails on the last commit because a file git ignores
    /// is missing there (a compiled module, a generated version file) says nothing about why it fails here. The line of the
    /// panic (or the error a test returned) or of pytest's first error, without digits (line numbers, addresses, times). Go: all
    /// that was said about packages that do not build; a test's is not compared.
    fn reason(&self, out: &str, test: &str, root: &Path) -> Option<String> {
        let lines = failure_lines(out, test);
        let said = match self {
            Runner::Go(..) if test != "(build)" => return Some(String::new()),
            Runner::Go(..) => {
                let mut said = lines;
                said.sort_unstable();
                said.join("\n")
            }
            Runner::Cargo => match lines.iter().position(|l| l.contains("panicked at ")) {
                Some(i) => format!("{} {}", lines[i].split_once("panicked at ")?.1, lines.get(i + 1).unwrap_or(&"")),
                None => lines.iter().find(|l| l.starts_with("Error: "))?.to_string(),
            },
            Runner::Pytest(..) => match lines.iter().find_map(|l| l.strip_prefix("E  ")) {
                Some(e) => e.trim().to_string(),
                // a test library that writes its errors itself (bandit's testtools): a traceback, and its last line says what it was
                None => lines.iter().skip(1).take_while(|l| !l.starts_with("---")).filter(|l| !l.trim().is_empty()).last()?.to_string(),
            },
        };
        Some(plain(&said, root)).filter(|s| !s.trim().is_empty())
    }

    /// The tests of `ask` that fail in `at`, a worktree of the last commit (its folder for `cwd`), each with its reason.
    fn failing(&self, cwd: &Path, at: &Path, ask: &[String], raw: &str, checks: &Checks) -> Vec<(String, String)> {
        let found = |out: &str| -> Vec<(String, String)> {
            let failed = failures(out);
            ask.iter().filter(|t| failed.contains(t)).filter_map(|t| Some((t.clone(), self.reason(out, t, at)?))).collect()
        };
        match self {
            // a test that crashes ends its package's run: those after it gave no result, which is not "passes there". They run
            // again without it. Gitea's TestGitGeneral, which only fails in the agent's folder (no git-lfs there), panics in this
            // fresh one: it needs the `gitea` program built beside it, which git ignores. So TestGitLFSSSH came back as the
            // change's failure, and six fix rounds of 8 to 27 minutes had nothing to fix (2026-12-23).
            // ponytail: a test that needs such a file fails here for that reason alone, and a real error in it reads as "not
            // yours"; comparing the reasons, as for the others, would close that
            Runner::Go(module, pkgs) => {
                let at = &at.join(module);
                let (mut left, mut bad): (Vec<&String>, Vec<(String, String)>) = (ask.iter().collect(), vec![]);
                for _ in 0..5 {
                    let pattern = left.iter().map(|t| t.as_str()).filter(|t| *t != "(build)").collect::<Vec<_>>().join("|");
                    let (code, out, secs) = run_limited(at, &format!("go test -count=1 -run '^({pattern})$' {pkgs}"), TIMEOUT, checks);
                    // (shown where a test of this fails: Windows' runners said nothing about TestA twice, 2026-12-26)
                    if cfg!(test) {
                        eprintln!("go in {}: {code:?} after {secs} s\n{out}", at.display());
                    }
                    let fails = found(&out);
                    left.retain(|t| !fails.iter().any(|(f, _)| f == *t));
                    let crashed = out.lines().any(|l| l.starts_with("panic: ") || l.starts_with("fatal error: "));
                    let none = fails.is_empty();
                    bad.extend(fails);
                    if !crashed || none || left.is_empty() {
                        break;
                    }
                }
                bad
            }
            // only the test programs that failed, each as cargo says it ("to rerun pass `-p x --test y`"). A target folder of its
            // own, whatever the user set: two trees in one take each other's builds for their own.
            // ponytail: built from nothing, a minute or more for a large crate, and only after a failure
            Runner::Cargo => {
                // the versions in use, up to the repository's top: a library may leave them to git's ignore list
                for (from, to) in cwd.ancestors().zip(at.ancestors()) {
                    if !to.join("Cargo.lock").exists() {
                        let _ = std::fs::copy(from.join("Cargo.lock"), to.join("Cargo.lock"));
                    }
                    if to.join(".git").exists() {
                        break;
                    }
                }
                let mut programs: Vec<&str> = raw.lines().filter_map(|l| l.split_once("to rerun pass `")?.1.strip_suffix('`'))
                    .filter(|p| *p != "--doc" && !p.ends_with(" --doc") && p.bytes().all(|b| b.is_ascii_alphanumeric() || b" -_./@".contains(&b))).collect();
                programs.dedup();
                if programs.is_empty() {
                    programs.push("");
                }
                let names = ask.join(" ");
                let all: Vec<String> = programs.iter().take(10).map(|p| format!("{CARGO} {p} -- --exact {names}")).collect();
                let (_, out, _) = run_env(at, &format!("({})", all.join("; ")), &[("CARGO_TARGET_DIR", at.join("target").into())], TIMEOUT, checks);
                found(&out)
            }
            // the whole files (a test that is not there yet would end the run), with this tree's code before the environment's:
            // that one often points to the changed folder ("editable"). If a module came from there all the same, the run says
            // nothing about the last commit, unless git ignores the file (black's generated version, which a fresh tree lacks).
            Runner::Pytest(program, args) => {
                let there: Vec<&String> = ask.iter().filter(|t| t.split("::").next().is_some_and(|f| at.join(f).exists())).collect();
                let mut files: Vec<String> = there.iter().filter_map(|t| t.split("::").next()).map(quoted).collect();
                files.sort();
                files.dedup();
                if files.is_empty() {
                    return vec![];
                }
                let run = |args: &str| -> Option<Vec<(String, String)>> {
                    let guard = at.with_file_name(format!("{}-guard", at.file_name().unwrap_or_default().to_string_lossy()));
                    let seen = guard.join("seen");
                    std::fs::create_dir_all(&guard).and_then(|_| std::fs::write(guard.join("tazuna_guard.py"), PYTEST_GUARD)).ok()?;
                    let own = std::env::var_os("PYTHONPATH").unwrap_or_default();
                    let paths = [guard.clone(), at.join("src"), at.to_path_buf()].into_iter().chain(std::env::split_paths(&own).filter(|p| !p.as_os_str().is_empty()));
                    let plugins = std::env::var("PYTEST_PLUGINS").ok().filter(|p| !p.is_empty()).map_or("tazuna_guard".into(), |p| format!("{p},tazuna_guard"));
                    let env = [("PYTHONPATH", std::env::join_paths(paths).unwrap_or_default()), ("PYTEST_PLUGINS", plugins.into()), ("TAZUNA_CHANGED", cwd.into()), ("TAZUNA_SEEN", seen.clone().into())];
                    let (_, out, _) = run_env(at, &format!("{program}{args}"), &env, TIMEOUT, checks);
                    let loaded = std::fs::read_to_string(&seen);
                    let _ = std::fs::remove_dir_all(&guard);
                    let ignored = |files: &str| files.is_empty() || Command::new("git").args(["check-ignore", "--"]).args(files.lines()).current_dir(cwd).stderr(Stdio::null()).output()
                        .is_ok_and(|o| o.stdout.iter().filter(|b| **b == b'\n').count() == files.lines().count());
                    loaded.is_ok_and(|files| ignored(&files)).then(|| found(&out))
                };
                let alone = format!(" -q --continue-on-collection-errors {}", files.join(" "));
                let Some(mut bad) = run(&alone) else { return vec![] };
                // the others pass there by themselves. One that does so here too fails by the way the whole suite runs: it reads
                // pytest's own arguments (4 of bandit's), or another test left something behind. Whose doing that is, only the
                // same run there tells. Bandit's came back as the change's, and the agent changed the program for them (2026-12-26)
                let fine: Vec<&String> = there.into_iter().filter(|t| !bad.iter().any(|(b, _)| b == *t)).collect();
                if !fine.is_empty() {
                    let here = failures(&run_limited(cwd, &format!("{program}{alone}"), TIMEOUT, checks).1);
                    let whole_only: Vec<&String> = fine.into_iter().filter(|t| !here.contains(t)).collect();
                    if !whole_only.is_empty() {
                        bad.extend(run(args).unwrap_or_default().into_iter().filter(|(t, _)| whole_only.contains(&t)));
                    }
                }
                bad
            }
        }
    }
}

/// Writes down the modules that came from the changed folder (its environment's packages aside).
const PYTEST_GUARD: &str = r#"import os, sys


def pytest_sessionfinish():
    root = os.path.realpath(os.environ["TAZUNA_CHANGED"]) + os.sep
    files = {os.path.realpath(getattr(m, "__file__", None) or "") for m in list(sys.modules.values())}
    with open(os.environ["TAZUNA_SEEN"], "a") as f:
        f.writelines(p + "\n" for p in sorted(files) if p.startswith(root) and os.sep + "site-packages" + os.sep not in p)
"#;

fn quoted(s: &(impl AsRef<str> + ?Sized)) -> String {
    format!("'{}'", s.as_ref().replace('\'', "'\\''"))
}

/// `run` in a git worktree of the commit without the run's change, in its folder for `cwd`. None without git or a commit.
fn without_change<T>(cwd: &Path, checks: &Checks, run: impl FnOnce(&Path) -> T) -> Option<T> {
    let git = |args: &[&str]| Command::new("git").args(args).current_dir(cwd).stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|o| o.status.success());
    let folder = String::from_utf8(git(&["rev-parse", "--show-prefix"])?.stdout).ok()?;
    let folder = folder.trim_end_matches('\n').trim_end_matches('/');
    let dir = std::env::temp_dir().join(format!("tazuna-base-{}-{}", std::process::id(), crate::platform::random::<4>().iter().map(|b| format!("{b:02x}")).collect::<String>()));
    git(&["worktree", "add", "--detach", "-q", &dir.to_string_lossy(), checks.before().0])?;
    let r = run(&if folder.is_empty() { dir.clone() } else { dir.join(folder) });
    git(&["worktree", "remove", "--force", &dir.to_string_lossy()]);
    Some(r)
}

/// Of `tests` (failing now, with the output `raw`), those that fail without the run's change as well, for the same reason: run
/// in a git worktree of HEAD, or of the commit its own ones stand on (`Checks::since`). Only for tazuna's own commands (`Runner`); None where it cannot tell (no git, no worktree). What a
/// commit says about a test is remembered for the session: the next fix round does not ask again.
// ponytail: HEAD, not the tree as the session found it; changes the user had not committed count as the agent's
fn failing_before(cwd: &Path, cmd: &str, tests: &[String], raw: &str, checks: &Checks) -> Option<Vec<String>> {
    type Known = ((std::path::PathBuf, String, String), Option<String>); // (folder, commit, test), and why it fails there
    static KNOWN: std::sync::Mutex<Vec<Known>> = std::sync::Mutex::new(Vec::new());
    let runner = Runner::of(cwd, cmd)?;
    let git = |args: &[&str]| Command::new("git").args(args).current_dir(cwd).stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|o| o.status.success());
    // the folder in the repository ("" at its top), and the commit
    let at = String::from_utf8(git(&["rev-parse", "--show-prefix", checks.before().0])?.stdout).ok()?;
    let (_, head) = at.trim_end_matches('\n').split_once('\n')?;
    // (what does not build depends on the packages asked for)
    let key = |t: &str| (cwd.to_path_buf(), head.to_string(), if t == "(build)" { format!("{t} {cmd}") } else { t.to_string() });
    let ask: Vec<String> = {
        let known = KNOWN.lock().ok()?;
        tests.iter().filter(|t| runner.asks(t) && !known.iter().any(|(k, _)| *k == key(t))).cloned().collect()
    };
    if !ask.is_empty() {
        let bad = without_change(cwd, checks, |at| runner.failing(cwd, at, &ask, raw, checks))?;
        if checks.stopped() {
            return None; // cut off: no answer to remember
        }
        let mut known = KNOWN.lock().ok()?;
        known.extend(ask.iter().map(|t| (key(t), bad.iter().find(|(b, _)| b == t).map(|(_, why)| why.clone()))));
    }
    let known = KNOWN.lock().ok()?;
    let there = |t: &str| known.iter().find(|(k, _)| *k == key(t)).and_then(|(_, why)| why.clone());
    let mut old: Vec<String> = tests.iter().filter(|t| there(t).is_some_and(|why| runner.reason(raw, t, cwd) == Some(why))).cloned().collect();
    // a test file of the change's own that cannot be loaded here for what keeps old ones from loading too (a package that is not
    // installed): nothing of the change's. Seen on fastapi, where 435 others said the same (2026-12-26)
    if let Runner::Pytest(..) = runner {
        let file = |t: &str| !t.contains("::");
        let reasons: Vec<String> = old.iter().filter(|t| file(t)).filter_map(|t| there(t)).collect();
        let new = |t: &str| git(&["cat-file", "-e", &format!("{}:./{t}", checks.before().0)]).is_none();
        let same: Vec<String> = tests.iter().filter(|t| file(t) && !old.contains(t) && runner.reason(raw, t, cwd).is_some_and(|w| reasons.contains(&w)) && new(t)).cloned().collect();
        old.extend(same);
    }
    Some(old)
}

/// How the feedback begins where a failing `npm test` failed without the change too, and what each failure is remains open.
const FAILED_BEFORE: &str = "This command fails without your change too";

/// A failing `npm test` of tazuna's own, and how it does without the run's change. The programs behind it share no format, so
/// what the two outputs say about failures is compared line by line: nothing new, and the failures are not the change's. Where
/// that stays open the agent gets both. Without it every old failure was the change's: in 6 of 6 failed checks on three
/// projects the agent repaired tests nobody had asked about (one needs the internet) or looked for a fault of its own that was
/// not there (2026-12-26).
// ponytail: the whole suite again, once for a commit and a command; a runner that names one test would need its own words
fn npm_before(mut o: Outcome, raw: &str, cwd: &Path, checks: &Checks) -> Outcome {
    type Known = ((std::path::PathBuf, String, String), (Option<i32>, Vec<String>, String)); // (folder, commit, command): exit code, its failure lines, its end
    static KNOWN: std::sync::Mutex<Vec<Known>> = std::sync::Mutex::new(Vec::new());
    let known = || KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if o.ok || o.no_tests || o.timed_out || o.cannot_run || checks.stopped() {
        return o;
    }
    let Some(packages) = npm_packages(&o.cmd) else { return o };
    let (commit, words) = checks.before();
    let Some(head) = Command::new("git").args(["rev-parse", "--verify", "-q", commit]).current_dir(cwd).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()
        .filter(|o| o.status.success()).and_then(|o| String::from_utf8(o.stdout).ok()) else { return o };
    let key = (cwd.to_path_buf(), head, o.cmd.clone());
    let seen = known().iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
    let Some((code, before, end)) = seen.or_else(|| {
        let then = without_change(cwd, checks, |at| {
            let links = link_modules(cwd, at, &packages)?;
            let (code, out, _) = run_limited(at, &o.cmd, TIMEOUT, checks);
            // before git removes the tree: what they point to stays
            links.iter().for_each(|l| { let _ = std::fs::remove_file(l); });
            Some((code, failure_notes(&out, at).into_iter().map(|(n, _)| n).collect::<Vec<_>>(), {
                let out = trim(&out);
                crate::outcap::head_tail(&out, 2500, 0, |n| format!("[... {n} lines trimmed ...]")).unwrap_or(out)
            }))
        })??;
        if checks.stopped() {
            return None;
        }
        known().push((key, then.clone()));
        Some(then)
    }) else { return o };
    if code == Some(0) {
        o.output = format!("It passes on {words}, without your change.\n\n{}", o.output);
        return o;
    }
    if code.is_none() {
        return o; // ran out of time there
    }
    let now = failure_notes(raw, cwd);
    let mut left = before;
    let new = now.iter().any(|(n, _)| left.iter().position(|l| l == n).map(|i| left.swap_remove(i)).is_none());
    if !now.is_empty() && !new {
        let mut names: Vec<String> = now.into_iter().filter_map(|(_, name)| name).collect();
        names.dedup();
        o.ok = true;
        o.output = format!("{} fail on {words} too, without this change: left alone", listed(&names));
        o.preexisting = names;
    } else {
        o.output = format!("{FAILED_BEFORE}, on {words}, where its output ends:\n\n{end}\n\nWith your change:\n\n{}", o.output);
    }
    o
}

/// The packages tazuna's own `npm test` commands (`detect`) run in, "" for the folder itself; None for any other command.
fn npm_packages(cmd: &str) -> Option<Vec<&str>> {
    if cmd == NPM {
        return Some(vec![""]);
    }
    cmd.split(" && ").map(|c| c.strip_prefix("npm --prefix ")?.strip_suffix(" test --silent").filter(|d| safe_path(d))).collect()
}

/// Gives `at`, another tree of the project in `cwd`, the packages installed here: links to each `node_modules`, up to the
/// repository's top. None where they would bring the changed code along (a package of the repository, linked into it), and on
/// Windows, whose links to folders git may follow as it removes the tree.
fn link_modules(cwd: &Path, at: &Path, packages: &[&str]) -> Option<Vec<std::path::PathBuf>> {
    let mut dirs: Vec<(std::path::PathBuf, std::path::PathBuf)> = packages.iter().filter(|p| !p.is_empty()).map(|p| (cwd.join(p), at.join(p))).collect();
    for (from, to) in cwd.ancestors().zip(at.ancestors()) {
        dirs.push((from.into(), to.into()));
        if to.join(".git").exists() {
            break;
        }
    }
    let top = dirs.last()?.0.canonicalize().ok()?;
    let mut links = vec![];
    for (from, to) in dirs {
        let (from, to) = (from.join("node_modules"), to.join("node_modules"));
        if !from.is_dir() || std::fs::symlink_metadata(&to).is_ok() || !to.parent().is_some_and(Path::is_dir) {
            continue;
        }
        let entries = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
        let own = |p: &Path| p.is_symlink() && p.canonicalize().is_ok_and(|t| t.strip_prefix(&top).is_ok_and(|t| !t.components().any(|c| c.as_os_str() == "node_modules")));
        let scoped = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('@'));
        if entries(&from).iter().any(|p| own(p) || scoped(p) && entries(p).iter().any(|p| own(p))) || !link(&from, &to) {
            links.iter().for_each(|l| { let _ = std::fs::remove_file(l); });
            return None;
        }
        links.push(to);
    }
    Some(links)
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> bool {
    std::os::unix::fs::symlink(from, to).is_ok()
}

#[cfg(not(unix))]
fn link(_: &Path, _: &Path) -> bool {
    false
}

/// What a JavaScript test output says about failures, whichever program wrote it: the lines that mark a failed test and those
/// that speak of an error, each to compare (no colours, times, digits or folder) and, where it names a test, to show.
fn failure_notes(out: &str, root: &Path) -> Vec<(String, Option<String>)> {
    const MARKS: [&str; 8] = ["FAIL ", "● ", "✕ ", "✖ ", "✗ ", "× ", "✘ ", "not ok "];
    let mut v: Vec<(String, Option<String>)> = out.lines().filter_map(|l| {
        let l = crate::strip_ansi(l);
        let l = l.trim();
        // mocha's "1) the test"
        let numbered = l.split_once(") ").filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map(|(_, t)| t);
        let name = numbered.or_else(|| MARKS.iter().find_map(|m| l.strip_prefix(m)));
        let low = l.to_lowercase();
        // (a line of a stack trace names functions and files, from here or from the other tree)
        let frame = ["at ", "❯ "].iter().any(|f| l.starts_with(f));
        (name.is_some() || !frame && ["error", "expected", "received"].iter().any(|w| low.contains(w))).then(|| {
            let kept: Vec<&str> = l.split_whitespace().filter(|w| !timing(w)).collect();
            (plain(&kept.join(" "), root), name.map(|n| n.trim().to_string()))
        })
    }).collect();
    v.sort();
    // vitest and jest name a failure again under "FAIL", with its file
    if v.iter().any(|(n, _)| n.starts_with("FAIL ")) {
        v.iter_mut().filter(|(n, _)| !n.starts_with("FAIL ")).for_each(|(_, name)| *name = None);
    }
    v
}

/// Experiment (TAZUNA_BASELINE): the module's tests on the last commit, in a worktree of HEAD, started with the task. The
/// own loop spent 133 of its 284 test minutes over 12 hugo and k6 runs on whole-module runs, many of them to learn whether
/// a failure was there before (`git stash`, then the suite again), 2026-11-11. Go only; None when it could not run.
/// Returns the note for the agent: the packages and tests that fail without its change.
pub fn suite_baseline(cwd: &Path) -> Option<String> {
    if !cwd.join("go.mod").exists() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("tazuna-suite-{}-{}", std::process::id(), crate::platform::random::<4>().iter().map(|b| format!("{b:02x}")).collect::<String>()));
    let git = |args: &[&str]| Command::new("git").args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if !git(&["worktree", "add", "--detach", "-q", &dir.to_string_lossy(), "HEAD"]).is_ok_and(|s| s.success()) {
        return None;
    }
    let (code, out, secs) = run_limited(&dir, "go test ./...", Duration::from_secs(1200), &Checks::default());
    let _ = git(&["worktree", "remove", "--force", &dir.to_string_lossy()]);
    Some(baseline_note(code, &out, secs))
}

fn baseline_note(code: Option<i32>, out: &str, secs: f64) -> String {
    let pkgs: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("FAIL\t")).filter_map(|l| l.split('\t').next()).collect();
    let tests: Vec<String> = go_failures(out).into_iter().filter(|t| t != "(build)").collect();
    let list = |v: &[String]| if v.len() > 25 { format!("{} and {} more", v[..25].join(", "), v.len() - 25) } else { v.join(", ") };
    match code {
        Some(0) => format!("For reference: `go test ./...` passes on the last commit, without your change ({secs:.0} s); any failure now is yours."),
        None => format!("For reference: `go test ./...` on the last commit, without your change, did not finish in {secs:.0} s."),
        Some(_) => format!("For reference, `go test ./...` on the last commit, without your change, already fails ({secs:.0} s): \
            {} package(s): {}; tests: {}. Those failures are not yours: no need to check them again with git stash or another \
            run of the whole suite.", pkgs.len(), pkgs.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", "), if tests.is_empty() { "none named".to_string() } else { list(&tests) }),
    }
}

/// Exit code (None: did not start or timed out), full output, seconds.
pub fn run_raw(cwd: &Path, cmd: &str) -> (Option<i32>, String, f64) {
    run_limited(cwd, cmd, TIMEOUT, &Checks::default())
}

/// The type check's output before a run; None when it was stopped or ran out of time: its list of errors is not whole.
pub fn known_types(cwd: &Path, cmd: &str, checks: &Checks) -> Option<String> {
    let (code, out, _) = run_limited(cwd, cmd, TIMEOUT, checks);
    code.map(|_| out)
}

fn run_limited(cwd: &Path, cmd: &str, limit: Duration, checks: &Checks) -> (Option<i32>, String, f64) {
    run_env(cwd, cmd, &[], limit, checks)
}

fn run_env(cwd: &Path, cmd: &str, env: &[(&str, std::ffi::OsString)], limit: Duration, checks: &Checks) -> (Option<i32>, String, f64) {
    let t0 = Instant::now();
    let limit = checks.until.map_or(limit, |u| limit.min(u.saturating_duration_since(t0)));
    if limit.is_zero() {
        return (None, String::new(), 0.0);
    }
    let mut command = crate::platform::shell(&format!("{cmd} 2>&1"), &[]);
    if cmd.contains("pytest") {
        // the summary names the failures (`pytest_failures`), whatever the project asks of it: httpx's `-rxXs` left them out,
        // so what failed before was the change's. In the environment: a test may read pytest's own arguments
        let own = std::env::var("PYTEST_ADDOPTS").unwrap_or_default();
        command.env("PYTEST_ADDOPTS", format!("{own} -rfE").trim_start());
    }
    command.current_dir(cwd).envs(checks.go_tmp.iter().map(|d| ("GOTMPDIR", d))).envs(env.iter().map(|(k, v)| (k, v))).stdin(Stdio::null()).stdout(Stdio::piped());
    let child = match &checks.work {
        None => crate::platform::spawn_tree_here(&mut command),
        Some(c) => {
            // started and noted in one step: a stop finds it, or it does not start
            let mut c = c.lock().unwrap_or_else(|e| e.into_inner());
            if c.stopped {
                return (None, String::new(), 0.0);
            }
            crate::platform::spawn_tree(&mut command).inspect(|(_, t)| c.trees.push(t.clone()))
        }
    };
    let (mut child, tree) = match child {
        Ok(c) => c,
        Err(e) => return (None, format!("could not start: {e}"), 0.0),
    };
    let stdout = child.stdout.take().expect("piped");
    let reader = std::thread::spawn(move || {
        let kept = std::sync::Mutex::new(Some(crate::outcap::Kept::new(crate::outcap::HALF, 0, None)));
        crate::outcap::Kept::read(stdout, &kept);
        kept.into_inner().unwrap_or_else(|e| e.into_inner()).map(crate::outcap::Kept::text).unwrap_or_default()
    });
    let status = loop {
        if let Ok(Some(st)) = child.try_wait() {
            break Some(st);
        }
        if t0.elapsed() > limit {
            // with what it started: the shell alone left the tests running, and its output open until they ended
            tree.kill();
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if let Some(mut c) = checks.at_work() {
        c.trees.retain(|t| t.pid != child.id());
    }
    let mut output = reader.join().unwrap_or_default();
    if status.is_none() {
        output.push_str(&format!("\n[tazuna: killed after {}s]", limit.as_secs()));
    }
    (status.and_then(|s| s.code()), output, t0.elapsed().as_secs_f64())
}

/// Keeps failures readable and short: Go's per-test noise (=== RUN, --- PASS, ok lines) is dropped, then the head and
/// tail are kept within the line and character limits.
fn trim(out: &str) -> String {
    let lines: Vec<&str> = out
        .lines()
        .filter(|l| !crate::outcap::is_test_noise(l))
        .collect();
    let kept: Vec<&str> = if lines.len() > MAX_LINES {
        let (head, tail) = (20, MAX_LINES - 20);
        let mut v = lines[..head].to_vec();
        v.push("[... trimmed ...]");
        v.extend_from_slice(&lines[lines.len() - tail..]);
        v
    } else {
        lines
    };
    let s = kept.join("\n");
    if s.len() <= MAX_CHARS {
        return s;
    }
    // keep the end (where test summaries are), cut on a character boundary
    let cut = s.char_indices().map(|(i, _)| i).find(|&i| i >= s.len() - MAX_CHARS).unwrap_or(0);
    format!("[... trimmed ...]\n{}", &s[cut..])
}

/// The message that sends a failure back to claude: what failed and what to do. No round count: "round 2 of 2" pushed a
/// DeepSeek run at thinking off to give up mid-debug and leave its `DBG` prints in the diff (hugo, judged 1.5-2, 2026-11-28).
pub fn feedback(o: &Outcome) -> String {
    let ask = if o.output.starts_with(FAILED_BEFORE) {
        "Fix what fails because of your change, and nothing else: a failure that was there before stays as it is. If your change broke nothing, change nothing. Finish with a short summary."
    } else {
        "Fix the cause of these failures, run the tests again, and finish with a short summary."
    };
    format!(
        "Verification failed: `{}` exited with {}.\n\n```\n{}\n```\n\n{ask}{}",
        o.cmd,
        o.code.map_or("a timeout".into(), |c| format!("code {c}")),
        o.output,
        if std::env::var_os("TAZUNA_FIX_CODE").is_some() { FIX_CODE } else { "" }
    )
}

/// A test file by its path: `_test.`, `test_*`, `.test.`, `.spec.`, or under a `test/` or `tests/` folder.
pub fn test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.contains("_test.") || name.starts_with("test_") || name.contains(".test.") || name.contains(".spec.")
        || path.starts_with("tests/") || path.contains("/tests/") || path.starts_with("test/") || path.contains("/test/")
}

/// A scratch test file by its name (`zz_*`, `tmp_*`, `*dbg*`, `*debug*`, `*scratch*`, `*repro*`): a probe the model wrote,
/// not a test of its change. Asked of new files only (a tracked `debug_test.go` is a real test).
pub fn scratch_test(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    test_file(path) && (["zz_", "tmp_"].iter().any(|s| name.starts_with(s)) || ["dbg", "debug", "scratch", "repro"].iter().any(|s| name.contains(s)))
}

/// Debugging leftovers in what this run added (`changed`: its files), one line each: added lines of non-test code with a
/// `DBG` marker, a Go `fmt.Fprint*(os.Stderr` or builtin `println(`, JavaScript's `console.log(`, Python's `breakpoint()`
/// or `pdb.set_trace`, past as many as the file lost (a print that was there before and only changed is not new); and new
/// scratch test files (`scratch_test`). DeepSeek runs left both in their diffs
/// (`fmt.Fprintf(os.Stderr, "DBG ...")`, zz_dbg_test.go; 2026-11-28).
// ponytail: line patterns, not a parser; a pre-existing uncommitted print in a file the run changed counts as added
/// `base`: what the run's own commits stand on, where it made some.
pub fn leftovers(cwd: &Path, changed: &[String], base: Option<&str>) -> Vec<String> {
    let git = |args: &[&str]| {
        Command::new("git").arg("-C").arg(cwd).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()
            .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
    };
    let code = |p: &str| p.ends_with(".go") || p.ends_with(".py") || JS.iter().any(|e| p.ends_with(e));
    let mine = |p: &str| changed.iter().any(|c| c == p);
    // git asked about the changed code files only, from the root as `changed` names them: status and diff of the whole
    // tree held the screen at every turn's end, about 185 ms at 100,000 files, a turn that changed no code included
    // (2026-12-16)
    let only: Vec<String> = changed.iter().filter(|p| code(p)).map(|p| format!(":(top,literal){p}")).collect();
    if only.is_empty() {
        return vec![];
    }
    let git = |args: &[&str]| git(&[args, &["--"], &only.iter().map(String::as_str).collect::<Vec<_>>()[..]].concat());
    let (mut out, mut files) = (vec![], std::collections::BTreeMap::<String, (Vec<String>, Vec<String>)>::new());
    // new files (untracked, or added to the index); an untracked one is not in `git diff HEAD`: every line of it is added
    // (and those in its commits)
    let committed = base.map(|b| git(&["diff", b, "--name-only", "--no-relative", "--diff-filter=A"])).unwrap_or_default();
    let status = git(&["status", "--porcelain", "-uall"]);
    let status = status.lines().filter(|l| l.starts_with("??") || l.starts_with('A') && base.is_none());
    for l in status.map(String::from).chain(committed.lines().map(|p| format!("A  {p}"))) {
        let p = l.get(3..).unwrap_or_default().trim_matches('"');
        if !mine(p) || !code(p) {
            continue;
        }
        if test_file(p) {
            if scratch_test(p) {
                out.push(format!("{p}: a scratch test file"));
            }
        } else if l.starts_with("??") && std::fs::metadata(cwd.join(p)).is_ok_and(|m| m.len() < 1 << 20)
            && let Ok(t) = std::fs::read_to_string(cwd.join(p))
        {
            files.insert(p.to_string(), (t.lines().map(String::from).collect(), vec![]));
        }
    }
    let (mut at, mut header) = (None, false);
    for l in git(&["diff", base.unwrap_or("HEAD"), "--no-color", "--no-ext-diff", "-U0"]).lines() {
        if l.starts_with("diff --git") {
            (at, header) = (None, true);
        } else if header {
            if let Some(p) = l.strip_prefix("+++ b/") {
                at = Some(p.to_string()).filter(|p| mine(p) && code(p) && !test_file(p));
            }
            header = !l.starts_with("@@");
        } else if let Some(p) = &at {
            let (added, removed) = files.entry(p.clone()).or_default();
            if let Some(a) = l.strip_prefix('+') {
                added.push(a.to_string());
            } else if let Some(r) = l.strip_prefix('-') {
                removed.push(r.to_string());
            }
        }
    }
    for (p, (added, removed)) in &files {
        let mut was = removed.iter().filter(|l| debug_line(p, l)).count();
        for a in added.iter().filter(|l| debug_line(p, l)) {
            if was > 0 {
                was -= 1;
            } else {
                out.push(format!("{p}: {}", a.trim().chars().take(120).collect::<String>()));
            }
        }
    }
    out
}

fn debug_line(path: &str, l: &str) -> bool {
    // Go's builtin println, not fmt.Println or Fprintln
    let println = l.match_indices("println(").any(|(i, _)| !l[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.'));
    l.contains("DBG")
        || (path.ends_with(".go") && ((l.contains("fmt.Fprint") && l.contains("os.Stderr")) || println))
        || (JS.iter().any(|e| path.ends_with(e)) && l.contains("console.log("))
        || (path.ends_with(".py") && (l.contains("breakpoint()") || l.contains("pdb.set_trace")))
}

/// The note that lists `leftovers` once, before the tests run.
pub fn leftovers_note(found: &[String]) -> String {
    let more = found.len().saturating_sub(20);
    format!(
        "Your change still holds what look like debugging leftovers:\n{}{}\n\nRemove each one the task does not need (delete a scratch test file), then finish with a short summary.",
        found.iter().take(20).map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n"),
        if more > 0 { format!("\n- and {more} more") } else { String::new() }
    )
}

/// Experiment (TAZUNA_FIX_CODE): Opus at low broke hugo's `return add . 42` syntax in two runs and rewrote the existing
/// test that caught it, which the judge marked down as hiding a regression (2026-11-10).
const FIX_CODE: &str = " A test that existed before your change and fails now protects behavior your change broke: fix the code, not the test, unless the task itself changes that behavior.";

#[cfg(test)]
mod tests {
    /// The user's stop ends a check with what it started, and one that runs out of time goes the same way; none starts after a
    /// stop until one may again. On Windows the test runner ran on (until 0.11.0).
    #[test]
    fn what_a_project_would_run_is_told_without_running_it() {
        let dir = std::env::temp_dir().join(format!("tazuna-would-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        let c = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(would(&Mode::Auto, &dir, None).as_deref(), Some("pytest"));
        std::fs::write(dir.join("package.json"), r#"{"scripts":{"type-check":"tsc","test":"vitest"}}"#).unwrap();
        for f in ["go.mod", "Cargo.toml"] { std::fs::write(dir.join(f), "").unwrap(); }
        assert_eq!(would(&Mode::Auto, &dir, None).as_deref(), Some("npm run type-check, go test, cargo test, pytest, npm test"));
        for (changed, runs) in [(c(&["a.ts"]), Some("npm run type-check, npm test")), (c(&["a.go"]), Some("go test")), (c(&["src/a.rs"]), Some("cargo test")), (c(&["a.py"]), Some("pytest")), (c(&["README.md"]), None)] {
            assert_eq!(would(&Mode::Auto, &dir, Some(&changed)).as_deref(), runs, "{changed:?}");
        }
        assert!(would(&Mode::Off, &dir, None).is_none() && would(&Mode::Command("x".into()), &dir, None).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_stopped_check_ends_with_all_it_started() {
        let dir = std::env::temp_dir().join(format!("tazuna-check-stop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let checks = super::Checks::stoppable();
        let long = std::time::Duration::from_secs(60);
        let run = |limit| super::run_limited(&dir, "sleep 30 & echo $! > pid; wait", limit, &checks);
        let pid = || std::fs::read_to_string(dir.join("pid")).ok().filter(|p| p.ends_with('\n'));
        // (a killed process is still there until the system has cleared it away: a moment longer on a busy computer)
        let gone = || (0..250).any(|_| !crate::platform::pid_lives(&pid().unwrap()) || { std::thread::sleep(std::time::Duration::from_millis(20)); false });
        std::thread::scope(|s| {
            let running = s.spawn(|| run(long));
            while pid().is_none() && !running.is_finished() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(crate::platform::pid_lives(&pid().unwrap()), "the check runs");
            checks.stop();
            let (_, _, secs) = running.join().unwrap();
            assert!(secs < 25.0, "it waited for the sleep: {secs}");
        });
        assert!(gone(), "gone with the check");
        assert_eq!(run(long), (None, String::new(), 0.0), "stopped: none starts");
        checks.may_run();
        std::fs::remove_file(dir.join("pid")).unwrap();
        let (code, out, _) = run(std::time::Duration::from_secs(5));
        assert!(code.is_none() && out.contains("killed after 5s"), "{out}");
        assert!(gone(), "out of time: gone too");
        // a headless run's checks share its process group: until 2026-12-24 one that hung held the run until it ended by itself
        std::fs::remove_file(dir.join("pid")).unwrap();
        let (code, out, secs) = super::run_limited(&dir, "sleep 30 & echo $! > pid; wait", std::time::Duration::from_secs(2), &super::Checks::default());
        assert!(code.is_none() && out.contains("killed after 2s") && secs < 20.0, "{secs} {out}");
        assert!(gone(), "gone in a headless run too");
        std::fs::remove_dir_all(&dir).ok();
    }

    use super::*;

    #[test]
    fn the_last_commit_is_checked_in_a_worktree_of_its_own() {
        if Command::new("go").arg("version").stdout(Stdio::null()).status().is_err() {
            return; // no Go here (some CI runners)
        }
        let dir = std::env::temp_dir().join(format!("tazuna-before-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sh = |c: &str| assert!(crate::platform::shell(c, &[]).current_dir(&dir).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success(), "{c}");
        std::fs::write(dir.join("go.mod"), "module x\n\ngo 1.21\n").unwrap();
        std::fs::write(dir.join("a_test.go"), "package x\n\nimport \"testing\"\n\nfunc TestOld(t *testing.T) { t.Fatal(\"broken before\") }\n").unwrap();
        sh("git init -q && git add -A && git -c user.email=a@b -c user.name=a commit -qm base");
        std::fs::write(dir.join("b_test.go"), "package x\n\nimport \"testing\"\n\nfunc TestNew(t *testing.T) { t.Fatal(\"broken by the change\") }\n").unwrap();
        let o = check(&dir, Some("go test ./".into()), None, &Checks::default());
        assert!(!o.ok && o.preexisting == ["TestOld"] && o.output.starts_with("TestOld also fail on the last commit"), "{}", o.output);
        std::fs::remove_file(dir.join("b_test.go")).unwrap();
        let o = check(&dir, Some("go test ./".into()), None, &Checks::default());
        assert!(o.ok && o.preexisting == ["TestOld"], "only the old failure left: {}", o.output);
        let wt = String::from_utf8(Command::new("git").args(["worktree", "list"]).current_dir(&dir).output().unwrap().stdout).unwrap();
        assert_eq!(wt.lines().count(), 1, "the worktree is gone: {wt}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_failure_says_what_failed_and_what_to_do_without_a_round_count() {
        let o = Outcome { cmd: "go test ./a/".into(), ok: false, no_tests: false, timed_out: false, cannot_run: false, code: Some(1), secs: 1.0,
            output: "--- FAIL: TestA".into(), failed: vec![], preexisting: vec![] };
        let f = feedback(&o);
        assert!(f.starts_with("Verification failed: `go test ./a/` exited with code 1.") && f.contains("--- FAIL: TestA") && f.contains("Fix the cause"), "{f}");
        assert!(!f.contains("round") && !f.contains(&format!("of {MAX_ROUNDS}")), "no countdown: {f}");
    }

    #[test]
    fn debugging_leftovers_are_found_in_what_the_run_added() {
        let dir = std::env::temp_dir().join(format!("tazuna-leftovers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("web")).unwrap();
        let sh = |c: &str| assert!(crate::platform::shell(c, &[]).current_dir(&dir).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success(), "{c}");
        let w = |p: &str, t: &str| std::fs::write(dir.join(p), t).unwrap();
        w("a.go", "package a\n\nfunc A() {\n\tfmt.Fprintf(os.Stderr, \"usage\")\n}\n");
        w("b.go", "package a\n");
        w("a_test.go", "package a\n");
        w("untouched.go", "package a\n");
        sh("git init -q && git add -A && git -c user.email=a@b -c user.name=a commit -qm base");
        // a stderr print that was there and only changed is not new; the DBG line is
        w("a.go", "package a\n\nfunc A() {\n\tfmt.Fprintf(os.Stderr, \"usage: a\\n\")\n\tfmt.Fprintf(os.Stderr, \"DBG x=%v\\n\", 1)\n}\n");
        w("b.go", "package a\n\nfunc B() {\n\tprintln(\"here\")\n\tfmt.Println(\"ok\")\n\tfmt.Fprintln(w, \"ok\")\n}\n");
        w("a_test.go", "package a\n\nfunc init() { println(\"in a test: fine\") }\n");
        w("c.go", "package a\n\nfunc C() { fmt.Fprintln(os.Stderr, \"c\") }\n");
        w("zz_dbg_test.go", "package a\n");
        w("tmp_ret_test.go", "package a\n");
        w("real_test.go", "package a\n");
        w("web/x.ts", "export const x = 1;\nconsole.log(x);\n");
        w("untouched.go", "package a\n\nfunc U() { println(\"not this run's\") }\n");
        let changed: Vec<String> = ["a.go", "b.go", "a_test.go", "c.go", "zz_dbg_test.go", "tmp_ret_test.go", "real_test.go", "web/x.ts"].map(String::from).to_vec();
        let mut found = leftovers(&dir, &changed, None);
        found.sort();
        assert_eq!(found, [
            "a.go: fmt.Fprintf(os.Stderr, \"DBG x=%v\\n\", 1)",
            "b.go: println(\"here\")",
            "c.go: func C() { fmt.Fprintln(os.Stderr, \"c\") }",
            "tmp_ret_test.go: a scratch test file",
            "web/x.ts: console.log(x);",
            "zz_dbg_test.go: a scratch test file",
        ]);
        let others: Vec<String> = changed.iter().filter(|p| !p.starts_with('a') && !p.starts_with('b')).cloned().collect();
        assert!(leftovers(&dir, &others, None).iter().all(|f| !f.starts_with("a.go") && !f.starts_with("b.go")), "asked about its own files only");
        assert!(leftovers(&dir, &["README.md".to_string()], None).is_empty(), "no code changed: nothing to look at");
        let note = leftovers_note(&found);
        assert!(note.contains("- b.go: println(\"here\")") && note.contains("Remove each one the task does not need"), "{note}");
        // cleaned up: nothing left
        sh("git checkout -q -- a.go b.go && rm c.go zz_dbg_test.go tmp_ret_test.go web/x.ts");
        assert!(leftovers(&dir, &changed, None).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The run committed its change: HEAD holds it, so the checks look at what its commits stand on.
    #[test]
    fn a_committed_change_is_compared_with_what_it_stands_on() {
        if no_go() {
            return;
        }
        let test = |a: &str| format!("package x\n\nimport \"testing\"\n\nfunc TestOld(t *testing.T) {{ t.Fatal(\"no git-lfs\") }}\n\nfunc TestA(t *testing.T) {{ {a} }}\n");
        let dir = project("committed", &[("go.mod", "module x\n\ngo 1.21\n"), ("a.go", "package x\n"), ("a_test.go", &test(""))]);
        let sh = |c: &str| {
            let o = crate::platform::shell(c, &[]).current_dir(&dir).stderr(Stdio::null()).output().unwrap();
            assert!(o.status.success(), "{c}");
            String::from_utf8(o.stdout).unwrap().trim().to_string()
        };
        let base = sh("git rev-parse HEAD");
        std::fs::write(dir.join("a.go"), "package x\n\nfunc A() { println(\"DBG\") }\n").unwrap();
        std::fs::write(dir.join("a_test.go"), test("t.Fatal(\"broken\")")).unwrap();
        std::fs::write(dir.join("zz_dbg_test.go"), "package x\n").unwrap();
        let changed: Vec<String> = ["a.go", "a_test.go", "zz_dbg_test.go"].map(String::from).to_vec();
        let found = leftovers(&dir, &changed, None);
        assert_eq!(found.len(), 2, "{found:?}");
        sh("git add -A && git -c user.name=t -c user.email=t@t commit -qm work");
        assert!(leftovers(&dir, &changed, None).is_empty(), "nothing differs from HEAD");
        assert_eq!(leftovers(&dir, &changed, Some(&base)), found);
        let run = |checks: &Checks| check(&dir, Some("go test ./".into()), None, checks);
        let o = run(&Checks::default());
        assert!(o.ok && o.preexisting.len() == 2, "HEAD has the broken test too: {:?} {}", o.preexisting, o.output);
        let o = run(&Checks::default().since(Some(base.clone())));
        assert!(!o.ok && o.preexisting == ["TestOld"] && o.output.contains("TestOld also fail on the commit you started from, without your change") && o.output.contains("Fix TestA."), "{:?} {}", o.preexisting, o.output);
        // git's empty tree (a repository's first commit is the run's) has no commit to go back to: every failure counts
        let empty = sh("git hash-object -t tree --stdin < /dev/null");
        let o = run(&Checks::default().since(Some(empty)));
        assert!(!o.ok && o.preexisting.is_empty(), "{:?} {}", o.preexisting, o.output);
        assert_eq!(sh("git worktree list").lines().count(), 1, "no work tree left behind");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_test_after_a_crash_on_the_last_commit_is_asked_again() {
        if Command::new("go").arg("version").stdout(Stdio::null()).status().is_err() {
            return; // no Go here (some CI runners)
        }
        let dir = std::env::temp_dir().join(format!("tazuna-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sh = |c: &str| assert!(crate::platform::shell(c, &[]).current_dir(&dir).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success(), "{c}");
        std::fs::write(dir.join("go.mod"), "module x\n\ngo 1.21\n").unwrap();
        // (a panic as Gitea's, not a nil pointer: on Windows Go 1.26 sometimes dies handling that one, "exception dispatched below
        // goroutine stack bottom", and then names no test, 2026-12-28)
        std::fs::write(dir.join("a_test.go"), "package x\n\nimport \"testing\"\n\nfunc TestA(t *testing.T) { panic(\"no gitea\") }\n\nfunc TestB(t *testing.T) { t.Fatal(\"no git-lfs\") }\n\nfunc TestC(t *testing.T) {}\n").unwrap();
        sh("git init -q && git add -A && git -c user.name=t -c user.email=t@t commit -qm base");
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let old = failing_before(&dir, "go test ./", &names(&["TestA", "TestB", "TestC", "TestNew"]), "", &Checks::default()).unwrap();
        assert_eq!(old, ["TestA", "TestB"], "B fails there too, after A's crash; C passes, New is not there");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project in a folder of its own with one commit.
    fn project(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tazuna-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (f, text) in files {
            std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            std::fs::write(dir.join(f), text).unwrap();
        }
        let git = "git init -q && git add -A && git -c user.name=t -c user.email=t@t commit -qm base";
        assert!(crate::platform::shell(git, &[]).current_dir(&dir).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success());
        dir
    }

    fn no_go() -> bool {
        Command::new("go").arg("version").stdout(Stdio::null()).status().is_err() // some CI runners
    }

    const A: (&str, &str) = ("a/a.go", "package a\n\nfunc A() int { return 1 }\n");

    /// A Go test file of package `p` that imports `m/<import>` for each of `imports` and holds `body`.
    fn go_test(p: &str, imports: &[&str], body: &str) -> String {
        format!("package {p}\n\nimport (\n\t\"os\"\n\t\"testing\"\n\t\"time\"\n{})\n\nvar _ = os.Getpid\nvar _ = time.Now\n\n{body}\n", imports.iter().map(|i| format!("\t\"m/{i}\"\n")).collect::<String>())
    }

    #[test]
    fn go_users_are_the_two_packages_that_use_the_most_changed_ones() {
        if no_go() {
            return;
        }
        let t = |p: &str, imports: &[&str]| go_test(p, imports, &format!("func Test{}(t *testing.T) {{ _ = {} }}", p.to_uppercase(), imports.iter().map(|i| format!("{i}.{}()", i.to_uppercase())).collect::<Vec<_>>().join(" + ")));
        let dir = project("users", &[("go.mod", "module m\n\ngo 1.21\n"), A, ("b/b.go", "package b\n\nfunc B() int { return 2 }\n"),
            ("one/one_test.go", &t("one", &["a"])), ("two/two_test.go", &t("two", &["a"])), ("two/more_test.go", "package two\n"),
            ("both/both_test.go", &t("both", &["a", "b"])), ("other/other_test.go", "package other\n"),
            ("untested/u.go", "package untested\n\nimport \"m/a\"\n\nvar U = a.A()\n")]);
        let users = |pkgs: &[&str]| go_users(&dir, pkgs, &Checks::default());
        assert_eq!(users(&["./a/", "./b/"]), ["./both/", "./two/"], "the most changed ones first, then the most test files");
        assert_eq!(users(&["./b/"]), ["./both/"]);
        assert_eq!(users(&["./a/", "./both/"]), ["./two/", "./one/"], "a changed one is tested already");
        assert!(users(&["./other/"]).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A Go module in a folder below: its tests run from its own folder, and a test that failed before the change is not the
    /// change's there either. From the top go can't find the module, and the agent moved the project's go.mod (2026-12-29).
    #[test]
    fn go_tests_run_from_their_modules_folder() {
        let c = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let test = |body: &str| go_test("booking", &[], body);
        let dir = project("below", &[("rooms/go.mod", "module example.com/rooms\n\ngo 1.21\n"), ("rooms/booking/b.go", "package booking\n\nfunc B() int { return 1 }\n"), ("rooms/main.go", "package main\n\nfunc main() {}\n"),
            ("rooms/booking/b_test.go", &test("func TestB(t *testing.T) { if B() != 1 { t.Fatal(B()) } }\n\nfunc TestOld(t *testing.T) { t.Fatal(\"broken before\") }")),
            ("tools/gen/go.mod", "module example.com/gen\n\ngo 1.21\n"), ("tools/gen/g.go", "package gen\n"), ("loose/l.go", "package loose\n")]);
        let cmd = |l: &[&str]| detect(&dir, &c(l));
        assert_eq!(cmd(&["rooms/booking/b.go", "rooms/booking/b_test.go"]).as_deref(), Some("cd rooms && go test ./booking/"));
        assert_eq!(cmd(&["rooms/booking/b.go", "rooms/main.go"]).as_deref(), Some("cd rooms && go test ./ ./booking/"));
        assert_eq!(cmd(&["tools/gen/g.go", "rooms/main.go"]).as_deref(), Some("(cd rooms && go test ./) && (cd tools/gen && go test ./)"), "two modules");
        assert_eq!(cmd(&["loose/l.go"]), None, "in no module: go can test nothing there");
        assert_eq!(cmd(&["loose/l.go", "rooms/main.go"]).as_deref(), Some("cd rooms && go test ./"));
        assert_eq!(detect(&dir.join("rooms/booking"), &c(&["b.go"])).as_deref(), Some("go test ./"), "the folder is inside a module");
        assert!(matches!(Runner::of(&dir, "cd rooms && go test ./booking/"), Some(Runner::Go("rooms", "./booking/"))) && Runner::of(&dir, "cd a;b && go test ./x/").is_none());
        if !no_go() {
            let run = || { let t = cmd(&["rooms/booking/b.go"]); users_within(&dir, t.as_deref(), check(&dir, t.clone(), None, &Checks::default()), Duration::from_secs(60), &Checks::default()) };
            let o = run();
            assert!(o.ok && o.preexisting == ["TestOld"], "it failed before the change too: {} {:?} {}", o.cmd, o.failed, o.output);
            std::fs::write(dir.join("rooms/booking/b.go"), "package booking\n\nfunc B() int { return 2 }\n").unwrap();
            let o = run();
            assert!(!o.ok && o.failed.contains(&"TestB".to_string()) && o.preexisting == ["TestOld"], "{} {:?} {}", o.cmd, o.failed, o.output);
            // a module inside a module: the top one's `go test` does not reach it either
            std::fs::write(dir.join("go.mod"), "module example.com/all\n\ngo 1.21\n").unwrap();
            assert_eq!(cmd(&["rooms/main.go", "loose/l.go"]).as_deref(), Some("(go test ./loose/) && (cd rooms && go test ./)"));
        }
        std::fs::write(dir.join("go.work"), "go 1.21\n\nuse ./rooms\n").unwrap();
        assert_eq!(cmd(&["rooms/main.go"]).as_deref(), Some("go test ./rooms/"), "a workspace reaches its modules from the top");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_user_of_a_changed_package_that_breaks_is_the_changes_failure() {
        if no_go() {
            return;
        }
        // once: fails the first time it runs in a folder, as an unstable test does; old: failed before the change too
        let body = "func TestSum(t *testing.T) { if a.A() != 1 { t.Fatal(\"A is\", a.A()) } }\n\n\
            func TestOnce(t *testing.T) { if _, err := os.Stat(\"ran\"); err != nil { os.WriteFile(\"ran\", nil, 0o644); t.Fatal(\"unstable\") } }\n\n\
            func TestOld(t *testing.T) { t.Fatal(\"broken before\") }";
        let dir = project("breaks", &[("go.mod", "module m\n\ngo 1.21\n"), A, ("a/a_test.go", &go_test("a", &[], "func TestA(t *testing.T) {}")), ("u/u_test.go", &go_test("u", &["a"], body))]);
        let tests = Some("go test ./a/");
        let run = |limit: u64| users_within(&dir, tests, check(&dir, tests.map(String::from), None, &Checks::default()), Duration::from_secs(limit), &Checks::default());
        let o = run(100);
        assert!(o.ok && o.preexisting == ["TestOld"] && o.cmd == "go test ./a/ + go test ./u/", "nothing is the change's: {} {:?} {}", o.cmd, o.failed, o.output);

        std::fs::write(dir.join("a/a.go"), "package a\n\nfunc A() int { return 3 }\n").unwrap();
        std::fs::remove_file(dir.join("u/ran")).unwrap();
        let o = run(100);
        assert!(!o.ok && o.failed == ["TestSum"] && o.preexisting == ["TestOld"] && o.cmd == "go test ./u/", "{} {:?} {}", o.cmd, o.failed, o.output);
        assert!(o.output.contains("A is 3") && !o.output.contains("broken before") && o.output.contains("now and then: TestOnce, TestOld."), "{}", o.output);

        std::fs::write(dir.join("a/a.go"), "package a\n\nfunc A(n int) int { return n }\n").unwrap();
        let o = run(100);
        assert!(!o.ok && o.failed == ["(build)"] && o.output.contains("not enough arguments"), "the user no longer builds: {:?} {}", o.failed, o.output);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn users_that_say_nothing_change_nothing() {
        if no_go() {
            return;
        }
        let slow = go_test("u", &["a"], "func TestSlow(t *testing.T) { time.Sleep(time.Minute); _ = a.A() }");
        let dir = project("quiet", &[("go.mod", "module m\n\ngo 1.21\n"), A, ("a/a_test.go", &go_test("a", &[], "func TestA(t *testing.T) {}")),
            ("u/u_test.go", &slow), ("w/w.go", "package w\n\nvar W int = missing\n"), ("w/w_test.go", "package w\n\nimport _ \"m/b\"\n"), ("b/b.go", "package b\n")]);
        let after = |tests: &str, limit: u64| users_within(&dir, Some(tests), check(&dir, Some(tests.into()), None, &Checks::default()), Duration::from_secs(limit), &Checks::default());
        let o = after("go test ./a/", 3);
        assert!(o.ok && o.cmd == "go test ./a/" && !o.timed_out, "out of time: {} {}", o.cmd, o.output);
        let o = after("go test ./b/", 100);
        assert!(o.ok && o.failed.is_empty(), "it did not build before either: {:?} {}", o.failed, o.output);
        let o = after("go test ./w/", 100);
        assert!(!o.ok && o.cmd == "go test ./w/", "a failure of the changed package's own stays what it was: {}", o.cmd);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The second run of what failed and the look at the last commit count too, and a project that is too slow twice is left alone.
    #[test]
    fn the_added_packages_have_one_time_limit_for_everything() {
        if no_go() {
            return;
        }
        let body = "func TestSlowFail(t *testing.T) { f, _ := os.OpenFile(\"runs\", os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o644); f.WriteString(\"x\"); f.Close(); time.Sleep(6 * time.Second); t.Fatal(\"A is\", a.A()) }";
        let dir = project("one-limit", &[("go.mod", "module m\n\ngo 1.21\n"), A, ("a/a_test.go", &go_test("a", &[], "func TestA(t *testing.T) {}")), ("u/u_test.go", &go_test("u", &["a"], body))]);
        // built before, so that the limit meets the tests and not the compiler
        assert_eq!(run_limited(&dir, "go test -run '^$' ./...", TIMEOUT, &Checks::default()).0, Some(0));
        let tests = Some("go test ./a/");
        let runs = || std::fs::read_to_string(dir.join("u/runs")).map_or(0, |s| s.len());
        for round in 1..=3 {
            let before = runs();
            let (o, t) = (check(&dir, tests.map(String::from), None, &Checks::default()), Instant::now());
            let o = users_within(&dir, tests, o, Duration::from_secs(9), &Checks::default());
            assert!(o.ok && o.cmd == "go test ./a/", "cut off in the second run: no result: {} {:?} {}", o.cmd, o.failed, o.output);
            assert!(t.elapsed() < Duration::from_secs(14), "round {round}: {:?}", t.elapsed());
            assert_eq!(runs() > before, round < 3, "round {round}: the third is not started");
        }
        // what a cut-off build leaves goes too (those of the tests beside this one as they end)
        let left = || std::fs::read_dir(std::env::temp_dir()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&format!("tazuna-go-{}-", std::process::id()))).count();
        let t = Instant::now();
        while left() > 0 && t.elapsed() < Duration::from_secs(90) {
            std::thread::sleep(Duration::from_millis(200));
        }
        assert_eq!(left(), 0, "a build left behind");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// In a chat the next message waits for the check: the added packages must not make it wait longer.
    #[test]
    fn the_added_packages_give_way_to_a_message() {
        if no_go() {
            return;
        }
        let slow = go_test("u", &["a"], "func TestSlow(t *testing.T) { os.WriteFile(\"started\", nil, 0o644); time.Sleep(time.Minute); _ = a.A() }");
        let dir = project("gives-way", &[("go.mod", "module m\n\ngo 1.21\n"), A, ("a/a_test.go", &go_test("a", &[], "func TestA(t *testing.T) {}")), ("u/u_test.go", &slow)]);
        let tests = Some("go test ./a/");
        let first = |checks: &Checks| check(&dir, tests.map(String::from), None, checks);

        let checks = Checks::stoppable();
        let (o, c, started) = (first(&checks), checks.clone(), dir.join("u/started"));
        let message = std::thread::spawn(move || {
            let t = Instant::now();
            while !started.exists() && t.elapsed() < Duration::from_secs(50) {
                std::thread::sleep(Duration::from_millis(20));
            }
            c.give_way();
        });
        let t = Instant::now();
        let o = check_users(&dir, tests, o, &checks);
        message.join().unwrap();
        assert!(o.ok && o.cmd == "go test ./a/" && t.elapsed() < Duration::from_secs(55), "what the changed package said stays: {} {:?} {:?}", o.cmd, o.failed, t.elapsed());

        // sent while the changed packages' own tests run: those go on, the added ones do not start
        checks.may_run();
        std::fs::remove_file(dir.join("u/started")).unwrap();
        checks.give_way();
        let o = first(&checks);
        assert!(o.ok && !checks.stopped(), "{}", o.output);
        let o = check_users(&dir, tests, o, &checks);
        assert!(o.ok && o.cmd == "go test ./a/" && !dir.join("u/started").exists());
        // the next check runs them again
        checks.may_run();
        assert!(checks.start_added());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn only_the_own_loop_gets_the_added_packages() {
        assert!(checks_users(&Mode::Auto, true) && !checks_users(&Mode::Auto, false));
        assert!(!checks_users(&Mode::Off, true) && !checks_users(&Mode::Command("go test ./x/".into()), true), "the user's own command is the whole check");
    }

    /// `just` (2026-12-24): two of its tests need a runtime folder the machine does not have. Both runs were sent back for it,
    /// and both rewrote a test that has nothing to do with their task.
    #[test]
    fn a_rust_test_that_failed_before_is_not_the_changes() {
        if Command::new("cargo").arg("--version").stdout(Stdio::null()).status().is_err() {
            return;
        }
        let lib = |f: &str, why: &str| format!("pub fn f() -> i32 {{ {f} }}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn fine() {{}}\n    #[test]\n    fn old() {{ panic!(\"{why}\") }}\n}}\n");
        let dir = project("cargo", &[("Cargo.toml", "[package]\nname = \"tzcheck\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"), (".gitignore", "target\nCargo.lock\n"),
            ("src/lib.rs", &lib("1", "no runtime folder")), ("tests/later.rs", "#[test]\nfn later() { assert_eq!(tzcheck::f(), 1) }\n")]);
        let check = |f: &str, why: &str| {
            std::fs::write(dir.join("src/lib.rs"), lib(f, why)).unwrap();
            super::check(&dir, command(&Mode::Auto, &dir, &["src/lib.rs".into()]), None, &Checks::default())
        };
        let o = check("2 - 1", "no runtime folder");
        assert!(o.ok && o.preexisting == ["tests::old"] && o.cmd.ends_with("--no-fail-fast"), "{} {:?} {}", o.cmd, o.failed, o.output);
        // the test program behind the old failure runs too
        let o = check("2", "no runtime folder");
        assert!(!o.ok && o.preexisting == ["tests::old"] && o.output.contains("Fix later.") && o.output.contains("left: 2"), "{}", o.output);
        // the same test, broken in another way, is the change's
        let o = check("1", "index out of range");
        assert!(!o.ok && o.preexisting.is_empty() && o.output.contains("index out of range"), "{}", o.output);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_python_test_that_failed_before_is_not_the_changes() {
        if !Command::new("python3").args(["-c", "import pytest"]).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
            return;
        }
        let old = "import pytest\nfrom pkg import f\n\n@pytest.mark.parametrize('w', ['a - b'])\ndef test_old(w):\n    raise OSError('no network')\n";
        let id = "tests/test_a.py::test_old[a - b]";
        // the changed folder is on the path for good, as an editable install puts it there: behind the last commit's code, or
        // before it; the version file is a build's, not in git
        for (way, told_apart) in [("append(", true), ("insert(0, ", false)] {
            let name = format!("pytest-{told_apart}");
            let src = std::env::temp_dir().join(format!("tazuna-{name}-{}", std::process::id())).join("src");
            let dir = project(&name, &[("src/pkg/__init__.py", "from pkg_version import v\ndef f(): return 1\n"), (".gitignore", "pkg_version.py\n__pycache__\n"),
                ("conftest.py", &format!("import sys\nsys.path.{way}{:?})\n", src.to_string_lossy())),
                ("tests/test_a.py", old), ("tests/test_b.py", "from pkg import f\n\ndef test_later():\n    assert f() == 1\n")]);
            std::fs::write(dir.join("src/pkg_version.py"), "v = 1\n").unwrap();
            let check = |f: &str| {
                std::fs::write(dir.join("src/pkg/__init__.py"), format!("from pkg_version import v\ndef f(): return {f}\n")).unwrap();
                super::check(&dir, command(&Mode::Auto, &dir, &["src/pkg/__init__.py".into()]), None, &Checks::default())
            };
            let o = check("2 - 1");
            if !told_apart {
                assert!(!o.ok && o.preexisting.is_empty(), "the changed code ran there too: nothing learned: {}", o.output);
            } else {
                assert!(o.ok && o.preexisting == [id] && !o.cmd.contains(" -x"), "{} {:?} {}", o.cmd, o.failed, o.output);
                let o = check("2");
                assert!(!o.ok && o.preexisting == [id] && o.output.contains("Fix tests/test_b.py::test_later.") && o.output.contains("assert 2 == 1"), "{}", o.output);
                // the same test, failing on something else
                std::fs::write(dir.join("tests/test_a.py"), old.replace("raise OSError('no network')", "assert f() == 3")).unwrap();
                let o = check("1 * 1 * 1"); // (another length: Python takes a file of the same size and second for the one it compiled)
                assert!(!o.ok && o.preexisting.is_empty() && o.output.contains("assert 1 == 3"), "{}", o.output);
            }
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    #[test]
    fn a_python_failure_is_compared_however_the_project_runs_its_tests() {
        if !Command::new("python3").args(["-c", "import pytest"]).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
            return;
        }
        // httpx: a summary without the failures. Bandit: a test that reads pytest's own arguments, so it fails only when the
        // whole suite runs. The third depends on the change in the same way
        let dir = project("pytest-ways", &[("pytest.ini", "[pytest]\naddopts = -rxXs\n"), ("mod.py", "def f(): return 1\n"), (".gitignore", "__pycache__\n.pytest_cache\n"),
            ("tests/test_a.py", "def test_net():\n    raise OSError('no network')\n"),
            ("tests/test_b.py", "import sys\n\ndef test_args():\n    assert any('test_b.py' in a for a in sys.argv), 'no target'\n"),
            ("tests/test_c.py", "import sys\nfrom mod import f\n\ndef test_both():\n    assert f() == 1 or any('test_c.py' in a for a in sys.argv)\n")]);
        let check = |f: &str| {
            std::fs::write(dir.join("mod.py"), format!("def f(): return {f}\n")).unwrap();
            super::check(&dir, command(&Mode::Auto, &dir, &["mod.py".into()]), None, &Checks::default())
        };
        let o = check("2 - 1");
        assert!(o.ok || o.cannot_run, "{:?} {}", o.failed, o.output);
        assert_eq!(o.preexisting, ["tests/test_a.py::test_net", "tests/test_b.py::test_args"]);
        let o = check("22");
        assert!(!o.ok && o.preexisting.len() == 2 && o.output.contains("Fix tests/test_c.py::test_both."), "{:?} {}", o.preexisting, o.output);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_new_test_file_that_fails_to_load_like_the_old_ones_is_not_the_changes() {
        if !Command::new("python3").args(["-c", "import pytest"]).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
            return;
        }
        // fastapi: a package of the tests is not installed, so none of the files that need it loads
        let needs = "import not_installed_here\n\ndef test_x(): pass\n";
        let dir = project("pytest-new-file", &[("mod.py", "def f(): return 1\n"), (".gitignore", "__pycache__\n.pytest_cache\n"),
            ("tests/test_a.py", "from mod import f\n\ndef test_f(): assert f() == 1\n"), ("tests/test_b.py", needs), ("tests/test_c.py", "def test_c(): pass\n")]);
        let check = || super::check(&dir, command(&Mode::Auto, &dir, &["mod.py".into()]), None, &Checks::default());
        std::fs::write(dir.join("tests/test_new.py"), needs).unwrap();
        let o = check();
        assert!(o.ok && o.preexisting == ["tests/test_b.py", "tests/test_new.py"], "{:?} {}", o.preexisting, o.output);
        // one that cannot be loaded for a reason of its own
        std::fs::write(dir.join("tests/test_new.py"), "from mod import nope\n\ndef test_x(): pass\n").unwrap();
        let o = check();
        assert!(!o.ok && o.preexisting == ["tests/test_b.py"] && o.output.contains("Fix tests/test_new.py."), "{:?} {}", o.preexisting, o.output);
        // an old file that did load, and no longer does
        std::fs::write(dir.join("tests/test_new.py"), needs).unwrap();
        std::fs::write(dir.join("tests/test_c.py"), needs).unwrap();
        let o = check();
        assert!(!o.ok && o.preexisting == ["tests/test_b.py", "tests/test_new.py"] && o.output.contains("Fix tests/test_c.py."), "{:?} {}", o.preexisting, o.output);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_package_that_did_not_build_before_is_not_the_changes() {
        if no_go() {
            return;
        }
        // arcane: a frontend that is built into the program, and is not there in a fresh checkout
        let dir = project("go-unbuilt", &[("go.mod", "module x\n\ngo 1.21\n"), ("web/web.go", "package web\n\nimport \"embed\"\n\n//go:embed all:dist\nvar FS embed.FS\n"),
            ("a/a.go", "package a\n\nimport \"x/web\"\n\nvar FS = web.FS\n"), ("a/a_test.go", "package a\n\nimport \"testing\"\n\nfunc TestA(t *testing.T) {}\n"),
            ("b/b.go", "package b\n\nfunc F() int { return 1 }\n"), ("b/b_test.go", "package b\n\nimport \"testing\"\n\nfunc TestB(t *testing.T) { if F() != 1 { t.Fatal(F()) } }\n")]);
        let check = |cmd: &str| super::check(&dir, Some(cmd.into()), None, &Checks::default());
        let o = check("go test ./a/ ./b/");
        assert!(o.ok && o.preexisting == ["(build)"] && o.output.starts_with("packages that do not build fail on the last commit too"), "{:?} {}", o.preexisting, o.output);
        let o = check("go test ./a/");
        assert!(!o.ok && o.cannot_run, "nothing was tested: {}", o.output);
        std::fs::write(dir.join("b/b.go"), "package b\n\nfunc F() int { return 2 }\n").unwrap();
        let o = check("go test ./a/ ./b/");
        assert!(!o.ok && o.preexisting == ["(build)"] && o.output.contains("Fix TestB."), "{:?} {}", o.preexisting, o.output);
        // another reason
        std::fs::write(dir.join("b/b.go"), "package b\n\nfunc F() int { return nope }\n").unwrap();
        let o = check("go test ./a/ ./b/");
        assert!(!o.ok && o.preexisting.is_empty() && o.output.contains("undefined: nope"), "{:?} {}", o.preexisting, o.output);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn npm_tests_are_compared_with_how_they_did_before() {
        if !Command::new("npm").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
            return;
        }
        // the runner is an installed package, and knows the project by its folder
        let runner = "cat out.txt; echo \"   Start at  $(date +%H:%M:%S)\"; ! grep -q FAIL out.txt\n";
        let old = " \u{1b}[31m×\u{1b}[39m default options 12ms\n FAIL  test/a.test.ts > default options\nFetchError: no internet\n ❯ failureErrorWithLog here/main.js:3\n";
        let make = |name: &str, out: &str| project(name, &[("package.json", "{\"scripts\": {\"test\": \"sh node_modules/run/run.sh\"}}"), (".gitignore", "node_modules\n"), ("out.txt", out)]);
        let install = |dir: &Path| {
            std::fs::create_dir_all(dir.join("node_modules/run")).unwrap();
            std::fs::write(dir.join("node_modules/run/run.sh"), runner).unwrap();
        };
        let check = |dir: &Path, out: &str| {
            std::fs::write(dir.join("out.txt"), out).unwrap();
            super::check(dir, Some(NPM.into()), None, &Checks::default())
        };
        let dir = make("npm-old", old);
        install(&dir);
        let o = check(&dir, &old.replace("12ms", "340ms").replace("here/", "../there/"));
        assert!(o.ok && o.preexisting == ["test/a.test.ts > default options"] && o.output.contains("fail on the last commit too"), "{:?} {}", o.preexisting, o.output);
        assert!(dir.join("node_modules/run/run.sh").exists(), "what is installed stays");
        let o = check(&dir, &format!("{old} FAIL  test/b.test.ts > new\nAssertionError: expected 1 to be 2\n"));
        assert!(!o.ok && o.preexisting.is_empty() && o.output.starts_with("This command fails without your change too, on the last commit, where its output ends:") && o.output.contains("test/b.test.ts > new"), "{}", o.output);
        let said = feedback(&o);
        assert!(said.contains("a failure that was there before stays as it is") && !said.contains("Fix the cause of these failures"), "{said}");
        assert_eq!(failure_key(&o), failure_key(&check(&dir, &format!("{old} FAIL  test/c.test.ts > other\nError: x\n"))), "one round for it");
        // the same test for another reason
        let o = check(&dir, &old.replace("no internet", "no such option"));
        assert!(!o.ok && o.output.starts_with("This command fails without your change too"), "{}", o.output);
        std::fs::remove_dir_all(&dir).ok();

        // the repository's own package, linked into node_modules: the changed code would run there too, so nothing is compared
        let dir = make("npm-own", old);
        install(&dir);
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::create_dir_all(dir.join("node_modules/@own")).unwrap();
        std::os::unix::fs::symlink(dir.join("lib"), dir.join("node_modules/@own/lib")).unwrap();
        let o = check(&dir, old);
        assert!(!o.ok && o.preexisting.is_empty() && o.output.contains("no internet") && !o.output.contains("last commit"), "{}", o.output);
        std::fs::remove_dir_all(&dir).ok();

        let dir = make("npm-new", "fine\n");
        install(&dir);
        let o = check(&dir, old);
        assert!(!o.ok && o.output.starts_with("It passes on the last commit, without your change.") && feedback(&o).contains("Fix the cause of these failures"), "{}", o.output);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn failures_and_their_reasons_are_read_as_cargo_and_pytest_write_them() {
        let cargo = "\nrunning 3 tests\n.F.\nfailures:\n\n---- signals::dir stdout ----\n\nthread 'signals::dir' (77) panicked at tests/signals.rs:12:5:\ncannot open /tmp/x/run/1000\nnote: run with `RUST_BACKTRACE=1`\n\n\
            ---- other stdout ----\nfailures:\nError: Os { code: 2 }\n\n\nfailures:\n    other\n    signals::dir\n\ntest result: FAILED. 1 passed; 2 failed; 0 ignored\n\nerror: test failed, to rerun pass `-p just --test integration`\n";
        assert_eq!(failures(cargo), ["other", "signals::dir"]);
        let root = Path::new("/tmp/x");
        assert_eq!(Runner::Cargo.reason(cargo, "signals::dir", root).as_deref(), Some("tests/signals.rs::: cannot open /run/"));
        assert_eq!(failures("running 1 test\n.\ntest result: ok. 1 passed; 0 failed\n"), Vec::<String>::new());
        let pytest = "..F\n=== FAILURES ===\n___ TestC.test_x[a - 1] ___\n[gw0] linux\n\n    def test_x(self):\n>       assert f() == 1\nE       assert 2 == 1\nE        +  where 2 = f()\n\ntests/test_a.py:9: AssertionError\n\
            ___ ERROR collecting tests/test_b.py ___\nImportError while importing\nE   ModuleNotFoundError: No module named 'aiohttp'\n=== short test summary info ===\nFAILED tests/test_a.py::TestC::test_x[a - 1] - assert 2 == 1\nERROR tests/test_b.py\n\
            !!!! Interrupted: 1 error during collection !!!!\n=== 1 failed, 2 passed, 1 error in 0.10s ===\n";
        assert_eq!(failures(pytest), ["tests/test_a.py::TestC::test_x[a - 1]", "tests/test_b.py"]);
        let why = |t: &str| Runner::Pytest(String::new(), "").reason(pytest, t, root);
        assert_eq!([why("tests/test_a.py::TestC::test_x[a - 1]").as_deref(), why("tests/test_b.py").as_deref(), why("tests/test_c.py::test_y").as_deref()],
            [Some("assert  == "), Some("ModuleNotFoundError: No module named 'aiohttp'"), None]);
        // testtools writes its errors itself
        let own = "=== FAILURES ===\n___ Tool.test_no_repo ___\nNOTE: Incompatible Exception Representation, displaying natively:\n\ntesttools.testresult.real._StringException: Traceback (most recent call last):\n  File \"/tmp/x/tests/test_t.py\", line 205, in test_no_repo\n    self.error(str(err))\nSystemExit: 2\n\n--- Captured stderr call ---\nusage: bandit\n=== short test summary info ===\nFAILED tests/test_t.py::Tool::test_no_repo\n";
        assert_eq!(Runner::Pytest(String::new(), "").reason(own, "tests/test_t.py::Tool::test_no_repo", root).as_deref(), Some("SystemExit: "));
        assert!(any_passed(pytest) && any_passed(cargo) && !any_passed("test result: FAILED. 0 passed; 2 failed") && !any_passed("=== 3 errors in 0.2s ==="));
    }

    #[test]
    fn a_download_that_failed_is_no_result() {
        // black in the bench's jail, 2026-12-24
        let uv = "  × Failed to build `black @ file:///w`\n  ├─▶ Failed to resolve requirements from `build-system.requires`\n  ├─▶ Failed to fetch: `https://pypi.org/simple/hatch-vcs/`\n  ╰─▶ client error (Connect)\n";
        assert!(could_not_prepare("uv run -q pytest -q -x", uv) && !could_not_prepare("python3 -m pytest -q -x", uv));
        assert!(could_not_prepare("uv run -q pytest -q -x", "error: Failed to spawn: pytest\n  cause: No such file or directory (os error 2)\n"));
        let cargo = "error: failed to get `rand` as a dependency of package `x v0.1.0`\n\nCaused by:\n  failed to download from `https://index.crates.io/ra/nd/rand`\n";
        assert!(could_not_prepare(CARGO, cargo));
        assert!(!could_not_prepare(CARGO, "error: no matching package named `serd` found\nlocation searched: crates.io index\n"), "the change's own mistake");
    }

    #[test]
    fn the_baseline_names_what_already_fails() {
        let out = "--- FAIL: TestVimeo (0.10s)\nFAIL\nFAIL\tgithub.com/x/hugo/tpl/tplimpl\t1.2s\nok  \tgithub.com/x/hugo/common\t0.3s\n--- FAIL: TestNet (0.01s)\nFAIL\tgithub.com/x/hugo/deps\t0.4s\n";
        let n = super::baseline_note(Some(1), out, 95.0);
        assert!(n.contains("2 package(s): github.com/x/hugo/tpl/tplimpl, github.com/x/hugo/deps") && n.contains("tests: TestVimeo, TestNet") && n.contains("(95 s)"), "{n}");
        assert!(super::baseline_note(Some(0), "ok\n", 3.0).contains("passes"));
    }

    #[test]
    fn failures_that_predate_the_change_are_not_sent_back_as_its() {
        let out = "=== RUN   TestA\n--- FAIL: TestA (60.01s)\n=== RUN   TestB\n    --- FAIL: TestB/sub (0.00s)\n--- FAIL: TestB (0.00s)\nFAIL\tgo.k6.io/k6/v2/internal/cmd\t62.3s\n";
        assert_eq!(go_failures(out), ["TestA", "TestB"]);
        assert_eq!(go_failures("FAIL\tx/y [build failed]\n"), ["(build)"]);
        let failed = |names: &[&str]| Outcome { cmd: "go test ./a/".into(), ok: false, no_tests: false, timed_out: false, cannot_run: false, code: Some(1), secs: 1.0,
            output: "the failure".into(), failed: names.iter().map(|s| s.to_string()).collect(), preexisting: vec![] };
        let old = |names: &[&str]| { let v: Vec<String> = names.iter().map(|s| s.to_string()).collect(); move |_: &Outcome| Some(v) };
        let o = preexisting(failed(&["TestA"]), "", "the last commit", old(&["TestA"]));
        assert!(o.ok && o.preexisting == ["TestA"] && o.output.contains("left alone"), "{}", o.output);
        let o = preexisting(failed(&["TestA", "TestB"]), "", "the last commit", old(&["TestA"]));
        assert!(!o.ok && o.output.starts_with("TestA also fail on the last commit") && o.output.contains("Fix TestB.") && o.output.ends_with("the failure"), "{}", o.output);
        let o = preexisting(failed(&["TestB"]), "", "the last commit", old(&[]));
        assert!(!o.ok && o.preexisting.is_empty() && o.output == "the failure", "new failures stay as they were");
        let o = preexisting(failed(&["(build)", "TestA"]), "", "the last commit", |_| None);
        assert!(!o.ok);
    }

    #[test]
    fn a_failure_the_cut_output_lost_is_still_named_and_shown() {
        let noise = "=== TestOther (tests/integration/x_test.go:1)\n".repeat(3000);
        let run = |out: &str| { let (failed, output) = (go_failures(out), trim(out));
            Outcome { cmd: "go test ./a/".into(), ok: false, no_tests: false, timed_out: false, cannot_run: false, code: Some(1), secs: 1.0, output, failed, preexisting: vec![] } };
        let out = format!("{noise}--- FAIL: TestOld (0.10s)\n    old_test.go:3: git lfs is not here\n--- FAIL: TestNew (0.20s)\n    new_test.go:9:\n        \tError:  not equal\n    --- FAIL: TestNew/sub (0.10s)\n        new_test.go:12: want 1\n{noise}FAIL\nFAIL\tx/tests\t462.4s\n");
        assert!(!trim(&out).contains("TestNew"), "the cut loses it");
        let o = preexisting(run(&out), &out, "the last commit", |_| Some(vec!["TestOld".into()]));
        assert!(!o.ok && o.output.contains("Fix TestNew.") && o.output.contains("Failing: TestNew") && o.output.contains("\tError:  not equal") && o.output.contains("new_test.go:12: want 1"), "{}", o.output);
        assert!(!o.output.contains("git lfs is not here") && !o.output.contains("TestOther") && o.output.len() < 700, "nothing else: {}", o.output);
        // a crash with its trace, and a package that did not build
        let out = format!("{noise}--- FAIL: TestCrash (0.00s)\npanic: boom [recovered]\n\ngoroutine 7 [running]:\nx.F()\n\t/x/f.go:3 +0x1\nFAIL\tx/a\t0.1s\n{noise}");
        let o = preexisting(run(&out), &out, "the last commit", |_| None);
        assert!(o.output.contains("Failing: TestCrash") && o.output.contains("panic: boom") && o.output.contains("/x/f.go:3"), "{}", o.output);
        let out = format!("{noise}# x/a\na/a.go:3:1: undefined: Foo\nFAIL\tx/a [build failed]\n{noise}");
        let o = preexisting(run(&out), &out, "the last commit", |_| None);
        assert!(o.output.contains("a/a.go:3:1: undefined: Foo") && o.output.contains("[build failed]") && !o.output.contains("TestOther"), "{}", o.output);
        // many failures: every name, and no more text than before
        let many: String = (0..40).map(|i| format!("--- FAIL: TestM{i} (0.00s)\n{}", "    m_test.go:1: a long line of a log\n".repeat(100))).collect();
        let o = preexisting(run(&many), &many, "the last commit", |_| None);
        assert!(o.output.contains("TestM29 and 10 more") && o.output.len() < MAX_CHARS + 1500, "{}", o.output.len());
        // a short output stays as it is
        let out = "--- FAIL: TestB (0.00s)\n    b_test.go:9: want 1\nFAIL\nFAIL\tx/b\t0.1s\n";
        assert_eq!(preexisting(run(out), out, "the last commit", |_| None).output, trim(out));
    }

    #[test]
    fn a_failure_is_known_by_its_test_names_or_else_its_text_without_timings() {
        let o = |names: &[&str], output: &str| Outcome { cmd: "go test ./a/".into(), ok: false, no_tests: false, timed_out: false, cannot_run: false, code: Some(1),
            secs: 1.0, output: output.into(), failed: names.iter().map(|s| s.to_string()).collect(), preexisting: vec![] };
        assert_eq!(failure_key(&o(&["TestB", "TestA"], "x")), failure_key(&o(&["TestA", "TestB"], "y")), "the same tests, any order or output");
        assert_ne!(failure_key(&o(&["TestA"], "x")), failure_key(&o(&["TestA", "TestB"], "x")));
        // a build failure by its errors: a different compile error is another failure
        let build = |e: &str| o(&["(build)"], &format!("a/a.go:3:1: {e}\nFAIL\tx/a [build failed]"));
        assert_eq!(failure_key(&build("undefined: Foo")), failure_key(&build("undefined: Foo")));
        assert_ne!(failure_key(&build("undefined: Foo")), failure_key(&build("undefined: Bar")));
        // no names (pytest, cargo, a type check): the text, its timings left out
        let a = o(&[], "FAILED test_x.py::test_y - assert 1 == 2\n1 failed in 0.12s (3ms)");
        assert_eq!(failure_key(&a), failure_key(&o(&[], "FAILED test_x.py::test_y - assert 1 == 2\n1 failed in 0.31s (12ms)")));
        assert_ne!(failure_key(&a), failure_key(&o(&[], "FAILED test_x.py::test_y - assert 1 == 3\n1 failed in 0.12s (3ms)")));
    }

    #[test]
    fn covers_only_repos_it_can_test() {
        let dir = std::env::temp_dir().join(format!("tazuna-covers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("packages/web/node_modules/x")).unwrap();
        assert!(!covers(&Mode::Auto, &dir), "nothing to test");
        assert!(covers(&Mode::Command("make check".into()), &dir) && !covers(&Mode::Off, &dir));
        std::fs::write(dir.join("packages/web/node_modules/x/package.json"), r#"{"scripts":{"test":"jest"}}"#).unwrap();
        assert!(!covers(&Mode::Auto, &dir), "node_modules does not count");
        std::fs::write(dir.join("package.json"), r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1"}}"#).unwrap();
        assert!(!covers(&Mode::Auto, &dir), "npm's placeholder is no test");
        std::fs::write(dir.join("packages/web/package.json"), r#"{"scripts":{"test":"vitest run"}}"#).unwrap();
        assert!(covers(&Mode::Auto, &dir), "a package's own tests");
        std::fs::write(dir.join("packages/web/a.ts"), "").unwrap();
        assert_eq!(detect(&dir, &["packages/web/a.ts".into()]).as_deref(), Some("npm --prefix packages/web test --silent"));
        // a workspace root: no test run of tazuna's (the whole monorepo, or a package's integration suites)
        std::fs::write(dir.join("package.json"), r#"{"workspaces":["packages/*"],"scripts":{"test":"turbo run test"}}"#).unwrap();
        assert_eq!(detect(&dir, &["packages/web/a.ts".into()]), None, "npm workspaces");
        assert!(!covers(&Mode::Auto, &dir));
        std::fs::write(dir.join("package.json"), r#"{"scripts":{"test":"turbo run test"}}"#).unwrap();
        std::fs::write(dir.join("pnpm-workspace.yaml"), "packages: ['packages/*']").unwrap();
        assert_eq!(detect(&dir, &["packages/web/a.ts".into()]), None, "pnpm workspace");
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("go.mod"), "module x").unwrap();
        assert!(covers(&Mode::Auto, &dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn detects_go_packages_of_changed_files() {
        let dir = std::env::temp_dir().join("tazuna-verify-test");
        std::fs::create_dir_all(dir.join("pkg/a")).unwrap();
        for f in ["pkg/a/x.go", "pkg/a/x_test.go", "main.go"] {
            std::fs::write(dir.join(f), "package x").unwrap();
        }
        std::fs::write(dir.join("go.mod"), "module x").unwrap();
        let changed = vec!["pkg/a/x.go".into(), "pkg/a/x_test.go".into(), "main.go".into(), "README.md".into(), "gone.go".into()];
        assert_eq!(detect(&dir, &changed).unwrap(), "go test ./ ./pkg/a/");
        assert_eq!(detect(&dir, &["README.md".into()]), None);
        std::fs::create_dir_all(dir.join("x;rm -rf ~")).unwrap();
        std::fs::write(dir.join("x;rm -rf ~/a.go"), "package x").unwrap();
        assert_eq!(detect(&dir, &["x;rm -rf ~/a.go".into()]), None, "unsafe path characters are never put in the shell command");
        assert_eq!(command(&Mode::Off, &dir, &changed), None);
        assert_eq!(command(&Mode::Command("make test".into()), &dir, &[]).unwrap(), "make test");
    }

    #[test]
    fn only_new_type_errors_count() {
        let before = "src/a.ts(3,5): error TS2322: Type 'x' is not assignable.\n  Type 'undefined' is not assignable.\nsrc/b.ts(9,1): error TS2304: Cannot find name 'y'.";
        // a.ts's known error moved lines, b.ts's error is fixed, one new error in a.ts, one duplicate of a known message
        let after = "src/a.ts(7,5): error TS2322: Type 'x' is not assignable.\nsrc/a.ts(12,2): error TS2304: Cannot find name 'z'.\nsrc/a.ts(20,5): error TS2322: Type 'x' is not assignable.";
        assert_eq!(new_type_errors(before, after), vec!["src/a.ts(12,2): error TS2304: Cannot find name 'z'.", "src/a.ts(20,5): error TS2322: Type 'x' is not assignable."]);
        assert_eq!(new_type_errors(after, before), vec!["src/b.ts(9,1): error TS2304: Cannot find name 'y'."], "continuation lines are ignored");
        assert!(new_type_errors(before, before).is_empty());
    }

    #[test]
    fn checks_types_beside_tests() {
        let dir = std::env::temp_dir().join(format!("tazuna-verify-types-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let before = "a.ts(1,1): error TS1: old".to_string();
        let tc = |out: &str| Some((format!("printf '{out}\\n'; exit 2"), before.clone()));
        let o = check(&dir, Some("true".into()), tc("a.ts(5,1): error TS1: old"), &Checks::default());
        assert!(o.ok, "a known error is not a failure even though the type check exits non-zero");
        assert_eq!(o.cmd, format!("true + printf 'a.ts(5,1): error TS1: old\\n'; exit 2"));
        let o = check(&dir, Some("true".into()), tc("a.ts(5,1): error TS2: new"), &Checks::default());
        assert!(!o.ok);
        assert!(o.output.starts_with("1 new type error(s):\na.ts(5,1): error TS2: new"), "{}", o.output);
        let o = check(&dir, None, tc(""), &Checks::default());
        assert!(o.ok && !o.no_tests, "the type check alone verifies");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tests_packages_when_the_root_has_no_test_script() {
        let dir = std::env::temp_dir().join(format!("tazuna-verify-npm-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("api/src")).unwrap();
        std::fs::create_dir_all(dir.join("web/src")).unwrap();
        std::fs::write(dir.join("package.json"), r#"{"scripts": {"typecheck": "tsc"}}"#).unwrap();
        std::fs::write(dir.join("api/package.json"), r#"{"scripts": {"test": "node --test"}}"#).unwrap();
        std::fs::write(dir.join("web/package.json"), r#"{"scripts": {"test": "echo \"Error: no test specified\" && exit 1"}}"#).unwrap();
        let changed = vec!["api/src/x.ts".into(), "api/src/y.ts".into(), "web/src/z.ts".into()];
        assert_eq!(detect(&dir, &changed).unwrap(), "npm --prefix api test --silent");
        assert_eq!(typecheck_command(&Mode::Auto, &dir).unwrap(), "npm run typecheck --silent");
        assert_eq!(typecheck_command(&Mode::Off, &dir), None);
        assert!(touches_types(&changed) && !touches_types(&["README.md".into()]));
        std::fs::write(dir.join("package.json"), r#"{"scripts": {"test": "vitest run"}}"#).unwrap();
        assert_eq!(detect(&dir, &changed).unwrap(), "npm test --silent", "a root test script covers the whole repo");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn trims_go_noise_and_runs_commands() {
        let o = run(Path::new("."), "printf '=== RUN   TestA\\n--- PASS: TestA\\n--- FAIL: TestB\\n    b_test.go:9: want 1\\nFAIL\\n'; exit 1");
        assert!(!o.ok);
        assert_eq!(o.code, Some(1));
        assert_eq!(o.output, "--- FAIL: TestB\n    b_test.go:9: want 1\nFAIL");
        assert!(run(Path::new("."), "true").ok);
    }

    #[test]
    fn a_run_past_the_limit_is_no_result_not_a_failure() {
        let o = run_for(Path::new("."), "sleep 5", Duration::from_millis(300), &Checks::default());
        assert!(o.timed_out && !o.ok && o.code.is_none(), "killed at the limit");
        assert!(!run_for(Path::new("."), "exit 1", Duration::from_secs(5), &Checks::default()).timed_out, "a failure is a failure");
    }

    #[test]
    fn a_command_that_is_not_there_is_no_result_not_a_failure() {
        let o = run_for(Path::new("."), "tazuna-no-such-test-runner test", Duration::from_secs(5), &Checks::default());
        assert!(o.cannot_run && !o.ok && o.code == Some(127), "the shell found no such program: {:?} {}", o.code, o.output);
        assert!(!run_for(Path::new("."), "exit 1", Duration::from_secs(5), &Checks::default()).cannot_run, "a failure is a failure");
        assert!(run_for(Path::new("."), "cd . && X=1 tazuna-no-such-test-runner test", Duration::from_secs(5), &Checks::default()).cannot_run, "after cd and a variable too");
        // a 127 from inside the command is a failure the model has to hear about: a script that calls a binary the change
        // renamed, a package script whose tool was never installed
        let inside = run_for(Path::new("."), "sh -c 'tazuna-no-such-tool --selftest'", Duration::from_secs(5), &Checks::default());
        assert!(inside.code == Some(127) && !inside.cannot_run, "a tool missing inside a script: {}", inside.output);
        assert!(!run_for(Path::new("."), "exit 127", Duration::from_secs(5), &Checks::default()).cannot_run, "a bare 127");
        // each shell's words for it
        assert!(own_program_missing("cargo test --quiet", "sh: cargo: command not found\n"));
        assert!(own_program_missing("cargo test", "bash: line 1: cargo: command not found\n"));
        assert!(own_program_missing("go test ./a/", "sh: 1: go: not found\n"));
        assert!(own_program_missing("npm test", "zsh:1: command not found: npm\n"));
        assert!(!own_program_missing("npm test", "\n> test\n> vitest run\n\nsh: vitest: command not found\n"));
        assert!(!own_program_missing("go test ./a/", "scripts/gen.sh: line 3: ./bin/go: not found\n"));
        assert!(!own_program_missing("./scripts/test.sh", "./scripts/test.sh: line 3: ./target/debug/oldname: No such file or directory\n"));
    }

    #[test]
    fn a_broken_environment_is_no_result_not_a_failure() {
        let broken = [
            "go: failed to initialize build cache at /tmp/gocache-ab12: mkdir /tmp/gocache-ab12: read-only file system\n",
            "build cache is required, but could not be located: GOCACHE is not defined and neither $XDG_CACHE_HOME nor $HOME are defined\n",
            "go: cannot find GOROOT directory: /usr/local/go\n",
            "go: module cache not found: neither GOMODCACHE nor GOPATH is set\n",
            "# example.com/a\nmkdir /tmp/go-build123/b001: no space left on device\nFAIL\texample.com/a [build failed]\n",
            "open /root/.cache/go-build/ab/ab12-d: permission denied\nFAIL\texample.com/a [setup failed]\n",
            "error: failed to write target/debug/deps/x.d: No space left on device (os error 28)\n",
        ];
        for out in broken {
            assert!(environment_failed(out), "{out}");
            let o = run_for(Path::new("."), &format!("printf '%s' '{out}'; exit 1"), Duration::from_secs(5), &Checks::default());
            assert!(o.cannot_run && !o.ok, "no fix round: {out}");
        }
        // the code's failures stay failures
        let real = [
            "--- FAIL: TestParse (0.00s)\n    parse_test.go:12: got 1, want 2\nFAIL\nFAIL\texample.com/a\t0.01s\n",
            "# example.com/a\n./a.go:3:2: undefined: Foo\nFAIL\texample.com/a [build failed]\n",
            "--- FAIL: TestWrite (0.00s)\n    w_test.go:9: write: no space left on device\nFAIL\n",
            "--- FAIL: TestOpen (0.00s)\n    open /etc/shadow: permission denied\nFAIL\n",
        ];
        for out in real {
            let o = run_for(Path::new("."), &format!("printf '%s' '{out}'; exit 1"), Duration::from_secs(5), &Checks::default());
            assert!(!o.cannot_run && !o.ok, "a failure to fix: {out}");
        }
        assert!(!run_for(Path::new("."), "echo 'no space left on device'", Duration::from_secs(5), &Checks::default()).cannot_run, "a pass is a pass");
    }

    #[test]
    fn a_type_check_that_is_not_installed_is_no_pass() {
        let dir = std::env::temp_dir();
        // no tests, the type checker missing: no result (it read as "verified": its output holds no TS error)
        let o = check(&dir, None, Some(("tazuna-no-such-tsc --noEmit".into(), String::new())), &Checks::default());
        assert!(o.cannot_run && !o.ok, "types alone: {:?}", o.code);
        // the tests pass, the type checker is missing: not verified
        let o = check(&dir, Some("true".into()), Some(("tazuna-no-such-tsc --noEmit".into(), String::new())), &Checks::default());
        assert!(o.cannot_run && !o.ok && o.cmd == "true + tazuna-no-such-tsc --noEmit", "{}", o.cmd);
        // the tests fail: their failure stands
        let o = check(&dir, Some("exit 1".into()), Some(("tazuna-no-such-tsc --noEmit".into(), String::new())), &Checks::default());
        assert!(!o.cannot_run && !o.ok && o.code == Some(1));
    }

    #[test]
    fn repo_config_overrides_auto_verify_and_typecheck() {
        let dir = std::env::temp_dir().join(format!("tazuna-verify-rc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = crate::repo_config::Config {
            verify: Some("just test".into()),
            typecheck: Some("mypy src".into()),
            typecheck_extensions: vec![".py".into(), "pyproject.toml".into()],
            worktree: Default::default(),
        };
        assert!(covers_with_config(&Mode::Auto, &dir, Some(&cfg)));
        assert!(!covers_with_config(&Mode::Off, &dir, Some(&cfg)));
        assert_eq!(command_with_config(&Mode::Auto, &dir, &["app.py".into()], Some(&cfg)).as_deref(), Some("just test"));
        assert_eq!(command_with_config(&Mode::Auto, &dir, &[], Some(&cfg)), None, "no changed files: nothing to run");
        assert_eq!(command_with_config(&Mode::Command("cli test".into()), &dir, &[], Some(&cfg)).as_deref(), Some("cli test"), "CLI --verify wins");
        assert_eq!(command_with_config(&Mode::Off, &dir, &["app.py".into()], Some(&cfg)), None, "CLI --no-verify wins");
        assert_eq!(typecheck_command_with_config(&Mode::Auto, &dir, Some(&cfg)).as_deref(), Some("mypy src"));
        assert_eq!(typecheck_command_with_config(&Mode::Off, &dir, Some(&cfg)), None);
        assert!(touches_typecheck_with_config(Some(&cfg), &["app.py".into()]));
        assert!(touches_typecheck_with_config(Some(&cfg), &["pyproject.toml".into()]));
        assert!(!touches_typecheck_with_config(Some(&cfg), &["README.md".into()]));
        let any_ext = crate::repo_config::Config { typecheck: Some("make check".into()), ..Default::default() };
        assert!(touches_typecheck_with_config(Some(&any_ext), &["README.md".into()]));
        assert!(!touches_typecheck_with_config(Some(&any_ext), &[]));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn diffs_diagnostics_across_rustc_mypy_and_pyright() {
        let before = "\
src/lib.rs:10:5: error[E0308]: mismatched types
app/a.py:3: error: Incompatible return value type
app/b.py:8:2 - error: Type \"str\" is not assignable to \"int\"
warning: unused variable
";
        let after = "\
src/lib.rs:25:5: error[E0308]: mismatched types
src/lib.rs:30:9: error[E0425]: cannot find value `x`
app/a.py:12: error: Incompatible return value type
app/b.py:9:2 - error: Type \"str\" is not assignable to \"int\"
app/c.py:4:1 - error: Cannot access attribute \"foo\"
";
        assert_eq!(
            new_type_errors(before, after),
            vec![
                "src/lib.rs:30:9: error[E0425]: cannot find value `x`",
                "app/c.py:4:1 - error: Cannot access attribute \"foo\"",
            ]
        );
    }
}
