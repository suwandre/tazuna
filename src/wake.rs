//! The system starts tazuna when an automation is due and tazuna is closed (automations.rs), where the user switched that
//! on: launchd on a Mac, a systemd user timer on Linux, the Task Scheduler on Windows. It gets the next due moments (`MOST`
//! at most, a year of them) and `tazuna automations due` to start at each; each start looks whether more are needed.
//! Nothing runs in between. Asleep at the time, the system starts it when the computer wakes; off, at the next login.

use crate::{automations, platform};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::process::Command;

/// Windows takes 48 triggers a task.
const MOST: usize = 40;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const LABEL: &str = "dev.tazuna.automations";
#[cfg_attr(target_os = "macos", allow(dead_code))]
const NAME: &str = "tazuna-automations";

/// Whether the system here can do it: why not, as the window says it.
pub fn can() -> Result<()> {
    if cfg!(all(unix, not(target_os = "macos"))) && !Command::new("systemctl").args(["--user", "show-environment"]).output().is_ok_and(|o| o.status.success()) {
        bail!("this system has no systemd user timers, so tazuna has to be open");
    }
    Ok(())
}

/// The system's entry made to fit the list. `all`: after a change of the user's; else only when the next day is not covered,
/// or nothing is left that would start it again.
pub fn sync(base: &Path, all: bool) -> Result<()> {
    let v = automations::load(base);
    let has: Vec<i64> = v["woken"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
    let now = automations::now();
    let days = |n: i64| if v["closed"] == true { automations::moments(&v, now, now + n * 86_400, MOST) } else { vec![] };
    let want = days(366);
    if want.is_empty() {
        if !has.is_empty() {
            remove()?;
            keep(base, &[], &Value::Null)?;
        }
        return Ok(());
    }
    // (the app moved or gone: the entry follows)
    let by = program(&v)?;
    let ahead = || has.iter().copied().filter(|t| *t > now);
    let fits = if all { ahead().eq(want.iter().copied()) } else { ahead().next().is_some() && days(1).iter().all(|t| has.contains(t)) };
    if fits && v["by"] == json!(by) {
        return Ok(());
    }
    install(&by, &want)?;
    keep(base, &want, &json!(by))
}

fn keep(base: &Path, times: &[i64], by: &Value) -> Result<()> {
    automations::update(base, |v| {
        (v["woken"], v["by"]) = (json!(times), by.clone());
        Ok(())
    })
}

/// What the system starts: the desktop app where it is there (it hands on to its core), since on a Mac the leave to read
/// Desktop or Documents is the app's, and on Windows a console program would flash its window. Else this program.
fn program(v: &Value) -> Result<Vec<String>> {
    if let Some(app) = std::env::var("TAZUNA_APP").ok().filter(|p| Path::new(p).is_file()) {
        return Ok(vec![app, "--automations-due".into()]);
    }
    let before: Vec<String> = v["by"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    if before.first().is_some_and(|p| Path::new(p).is_file()) {
        return Ok(before);
    }
    let me = std::env::current_exe().context("locating the tazuna binary")?;
    Ok(vec![me.to_string_lossy().into_owned(), "automations".into(), "due".into()])
}

/// The phone host (phone/host.rs) started at login, and again when it broke or an update takes its place: "Reachable while
/// tazuna is closed". The desktop app where it is there, as above. Gives the file that is started ("": none any more).
pub fn at_login(on: bool) -> Result<String> {
    if !on {
        return forget_login(PHONE).map(|()| String::new());
    }
    let by = match std::env::var("TAZUNA_APP").ok().filter(|p| Path::new(p).is_file()) {
        Some(app) => vec![app, "--phone-host".into()],
        None => vec![std::env::current_exe().context("locating the tazuna binary")?.to_string_lossy().into_owned(), "phone".into(), "host".into(), "--stay".into()],
    };
    login(PHONE, &by).map(|()| by[0].clone())
}

/// (in the form each system names such things)
const PHONE: &str = if cfg!(target_os = "macos") { "dev.tazuna.phone" } else { "tazuna-phone" };

fn run(program: &str, args: &[&str]) -> Result<()> {
    let o = Command::new(program).args(args).output().with_context(|| format!("running {program}"))?;
    if !o.status.success() {
        let said = [o.stderr, o.stdout].map(|b| String::from_utf8_lossy(&b).trim().to_string()).into_iter().find(|s| !s.is_empty()).unwrap_or_default();
        bail!("{program}: {said}");
    }
    Ok(())
}

#[cfg_attr(all(unix, not(target_os = "macos")), allow(dead_code))]
fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// (year, month, day, hour, minute) here.
fn clock(t: i64) -> (i64, i64, i64, i64, i64) {
    let l = t + platform::utc_offset(t);
    let (y, m, d) = crate::accounts::civil(l.div_euclid(86_400));
    (y, m, d, l.rem_euclid(86_400) / 3600, l.rem_euclid(3600) / 60)
}

// ---- macOS ----

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn plist(label: &str, by: &[String], times: &[i64]) -> String {
    let args: String = by.iter().map(|a| format!("\n    <string>{}</string>", xml(a))).collect();
    let at: String = times.iter().map(|t| {
        let (_, m, d, h, min) = clock(*t);
        format!("\n    <dict><key>Month</key><integer>{m}</integer><key>Day</key><integer>{d}</integer><key>Hour</key><integer>{h}</integer><key>Minute</key><integer>{min}</integer></dict>")
    }).collect();
    // RunAtLoad: at the next login, for what was due while the computer was off
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>{label}</string>
  <key>ProgramArguments</key><array>{args}
  </array>
  <key>RunAtLoad</key><true/>
  <key>StartCalendarInterval</key><array>{at}
  </array>
</dict></plist>
"#)
}

#[cfg(target_os = "macos")]
fn agent(label: &str) -> Result<PathBuf> {
    Ok(platform::home().context("no home folder")?.join("Library/LaunchAgents").join(format!("{label}.plist")))
}

#[cfg(target_os = "macos")]
fn install(by: &[String], times: &[i64]) -> Result<()> {
    install_as(LABEL, by, times)
}

#[cfg(target_os = "macos")]
fn install_as(label: &str, by: &[String], times: &[i64]) -> Result<()> {
    bootstrap(label, plist(label, by, times))
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn login_plist(label: &str, by: &[String]) -> String {
    // SuccessfulExit false: started again only when it did not end by itself
    let timed = plist(label, by, &[]);
    let (head, _) = timed.split_once("  <key>StartCalendarInterval</key>").expect("in there");
    format!("{head}  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>\n</dict></plist>\n")
}

#[cfg(target_os = "macos")]
fn login(label: &str, by: &[String]) -> Result<()> {
    bootstrap(label, login_plist(label, by))
}

#[cfg(target_os = "macos")]
fn forget_login(label: &str) -> Result<()> {
    remove_as(label)
}

#[cfg(target_os = "macos")]
fn bootstrap(label: &str, plist: String) -> Result<()> {
    let path = agent(label)?;
    std::fs::create_dir_all(path.parent().context("no folder")?)?;
    std::fs::write(&path, plist)?;
    // SAFETY: only asks
    let me = format!("gui/{}", unsafe { libc::getuid() });
    let _ = run("launchctl", &["bootout", &format!("{me}/{label}")]);
    // launchd still takes the old one away for a moment
    let mut last = Ok(());
    for _ in 0..20 {
        last = run("launchctl", &["bootstrap", &me, &path.to_string_lossy()]);
        if last.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    last
}

#[cfg(target_os = "macos")]
fn remove() -> Result<()> {
    remove_as(LABEL)
}

#[cfg(target_os = "macos")]
fn remove_as(label: &str) -> Result<()> {
    let path = agent(label)?;
    // (the file first: what launchd ends may be this process)
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    // SAFETY: only asks
    let _ = run("launchctl", &["bootout", &format!("gui/{}/{label}", unsafe { libc::getuid() })]);
    Ok(())
}

// ---- Linux ----

/// systemd's service and timer.
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
fn units(by: &[String], times: &[i64]) -> (String, String) {
    // its own quoting: `%` and `$` are its own signs, a backslash and a quote as in C
    let args: Vec<String> = by.iter().map(|a| format!("\"{}\"", a.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%").replace('$', "$$"))).collect();
    let at: String = times.iter().map(|t| { let (y, m, d, h, min) = clock(*t); format!("OnCalendar={y}-{m:02}-{d:02} {h:02}:{min:02}:00\n") }).collect();
    (format!("[Unit]\nDescription=tazuna: automations that are due\n\n[Service]\nType=oneshot\nExecStart={}\n", args.join(" ")),
        // Persistent: at the next login, for what was due while the computer was off
        format!("[Unit]\nDescription=tazuna: automations\n\n[Timer]\n{at}Persistent=true\nAccuracySec=1s\n\n[Install]\nWantedBy=timers.target\n"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn unit_dir() -> Result<PathBuf> {
    let conf = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    Ok(conf.or_else(|| platform::home().map(|h| h.join(".config"))).context("no home folder")?.join("systemd/user"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn install(by: &[String], times: &[i64]) -> Result<()> {
    let dir = unit_dir()?;
    std::fs::create_dir_all(&dir)?;
    let (service, timer) = units(by, times);
    std::fs::write(dir.join(format!("{NAME}.service")), service)?;
    std::fs::write(dir.join(format!("{NAME}.timer")), timer)?;
    let timer = format!("{NAME}.timer");
    run("systemctl", &["--user", "daemon-reload"])?;
    run("systemctl", &["--user", "enable", &timer])?;
    run("systemctl", &["--user", "restart", &timer])
}

#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
fn login_unit(by: &[String]) -> String {
    let (timed, _) = units(by, &[]);
    let start = timed.lines().find(|l| l.starts_with("ExecStart=")).unwrap_or_default();
    format!("[Unit]\nDescription=tazuna: your phone reaches this computer\n\n[Service]\n{start}\nRestart=on-failure\nRestartSec=2\n\n[Install]\nWantedBy=default.target\n")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn login(name: &str, by: &[String]) -> Result<()> {
    can()?;
    let dir = unit_dir()?;
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{name}.service")), login_unit(by))?;
    run("systemctl", &["--user", "daemon-reload"])?;
    run("systemctl", &["--user", "enable", "--now", &format!("{name}.service")])
}

#[cfg(all(unix, not(target_os = "macos")))]
fn forget_login(name: &str) -> Result<()> {
    let _ = std::fs::remove_file(unit_dir()?.join(format!("{name}.service")));
    let _ = std::fs::remove_file(unit_dir()?.join(format!("default.target.wants/{name}.service")));
    let _ = run("systemctl", &["--user", "daemon-reload"]);
    // (last: it may be this very process)
    let _ = run("systemctl", &["--user", "stop", &format!("{name}.service")]);
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn remove() -> Result<()> {
    let dir = unit_dir()?;
    let _ = run("systemctl", &["--user", "disable", "--now", &format!("{NAME}.timer")]);
    for f in ["service", "timer"] {
        let _ = std::fs::remove_file(dir.join(format!("{NAME}.{f}")));
    }
    let _ = run("systemctl", &["--user", "daemon-reload"]);
    Ok(())
}

// ---- Windows ----

#[cfg_attr(not(windows), allow(dead_code))]
fn task(by: &[String], times: &[i64]) -> String {
    let at: String = times.iter().map(|t| { let (y, m, d, h, min) = clock(*t); format!("\n    <TimeTrigger><StartBoundary>{y}-{m:02}-{d:02}T{h:02}:{min:02}:00</StartBoundary><Enabled>true</Enabled></TimeTrigger>") }).collect();
    let args = by.iter().skip(1).map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect::<Vec<_>>().join(" ");
    // StartWhenAvailable: missed while asleep or off, as soon as it can. On battery too, and for as long as it takes
    format!(r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>tazuna: automations that are due</Description></RegistrationInfo>
  <Triggers>{at}
  </Triggers>
  <Principals><Principal id="Author"><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author"><Exec><Command>{}</Command><Arguments>{}</Arguments></Exec></Actions>
</Task>
"#, xml(by.first().map_or("", String::as_str)), xml(&args))
}

#[cfg(windows)]
fn install(by: &[String], times: &[i64]) -> Result<()> {
    install_as(NAME, by, times)
}

/// Windows' own list of what starts at login: the Task Scheduler takes such an entry from an administrator alone.
#[cfg(windows)]
const RUN: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";

#[cfg(windows)]
fn login(name: &str, by: &[String]) -> Result<()> {
    let line = unseen(by).iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect::<Vec<_>>().join(" ");
    run("reg", &["add", RUN, "/v", name, "/t", "REG_SZ", "/d", &line, "/f"])
}

#[cfg(windows)]
fn forget_login(name: &str) -> Result<()> {
    if run("reg", &["query", RUN, "/v", name]).is_ok() {
        run("reg", &["delete", RUN, "/v", name, "/f"])?;
    }
    Ok(())
}

/// The terminal's own program would open a console window at each start: conhost keeps it unseen.
#[cfg(windows)]
fn unseen(by: &[String]) -> Vec<String> {
    if by.len() > 2 { [vec!["conhost.exe".to_string(), "--headless".into()], by.to_vec()].concat() } else { by.to_vec() }
}

#[cfg(windows)]
fn install_as(name: &str, by: &[String], times: &[i64]) -> Result<()> {
    install_xml(name, task(&unseen(by), times))
}

#[cfg(windows)]
fn install_xml(name: &str, xml: String) -> Result<()> {
    let file = std::env::temp_dir().join(format!("{name}-{}.xml", std::process::id()));
    let text: Vec<u8> = std::iter::once(0xFEFFu16).chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    std::fs::write(&file, text)?;
    let r = run("schtasks", &["/Create", "/F", "/TN", name, "/XML", &file.to_string_lossy()]);
    let _ = std::fs::remove_file(&file);
    r
}

#[cfg(windows)]
fn remove() -> Result<()> {
    remove_as(NAME)
}

#[cfg(windows)]
fn remove_as(name: &str) -> Result<()> {
    if run("schtasks", &["/Query", "/TN", name]).is_ok() {
        run("schtasks", &["/Delete", "/F", "/TN", name])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by() -> Vec<String> {
        vec!["/Applications/A & B/tazuna 100%".into(), "automations".into(), "due".into()]
    }

    #[test]
    fn the_phone_host_starts_at_login_and_again_when_it_broke() {
        let p = login_plist("x.y", &by());
        assert!(p.contains("<key>RunAtLoad</key><true/>") && p.contains("<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>") && !p.contains("Calendar") && p.trim_end().ends_with("</dict></plist>"), "{p}");
        let u = login_unit(&by());
        assert!(u.contains("ExecStart=\"/Applications/A & B/tazuna 100%%\" \"automations\" \"due\"\nRestart=on-failure\n") && u.contains("WantedBy=default.target"), "{u}");
    }

    #[test]
    fn each_system_gets_every_moment_in_its_own_words() {
        // (a time as the clock here has it, whatever the zone of the machine)
        let t = 1_798_102_800;
        let (y, m, d, h, min) = clock(t);
        let p = plist("x.y", &by(), &[t, t + 86_400]);
        assert_eq!(p.matches("<key>Hour</key>").count(), 2);
        assert!(p.contains(&format!("<key>Month</key><integer>{m}</integer><key>Day</key><integer>{d}</integer><key>Hour</key><integer>{h}</integer><key>Minute</key><integer>{min}</integer>")), "{p}");
        assert!(p.contains("<string>/Applications/A &amp; B/tazuna 100%</string>\n    <string>automations</string>\n    <string>due</string>"), "{p}");
        let (service, timer) = units(&by(), &[t]);
        assert!(service.contains("ExecStart=\"/Applications/A & B/tazuna 100%%\" \"automations\" \"due\"\n"), "{service}");
        assert!(timer.contains(&format!("OnCalendar={y}-{m:02}-{d:02} {h:02}:{min:02}:00\n")) && timer.contains("Persistent=true"), "{timer}");
        let w = task(&["C:\\a b\\t.exe".into(), "--headless".into(), "C:\\c d\\x.exe".into()], &[t]);
        assert!(w.contains(&format!("<StartBoundary>{y}-{m:02}-{d:02}T{h:02}:{min:02}:00</StartBoundary>")), "{w}");
        assert!(w.contains("<Command>C:\\a b\\t.exe</Command><Arguments>--headless &quot;C:\\c d\\x.exe&quot;</Arguments>"), "{w}");
    }

    /// The real scheduler takes the entry, starts it and gives it back. macOS and Windows; by hand on a Mac (it touches the
    /// user's own launchd): `cargo test --release wake -- --ignored`.
    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    #[cfg_attr(target_os = "macos", ignore)]
    fn the_system_takes_the_entry() {
        let name = format!("tazuna-test-{}", std::process::id());
        let (y, soon) = (vec![std::env::current_exe().unwrap().to_string_lossy().into_owned(), "--list".to_string()], automations::now() + 3 * 86_400);
        install_as(&name, &y, &[soon, soon + 3600]).unwrap();
        install_as(&name, &y, &[soon]).unwrap(); // over the one there
        remove_as(&name).unwrap();
        remove_as(&name).unwrap(); // gone already: nothing to say
        // and one at login, which a Mac starts at once and again when it breaks (`false` ends with 1)
        login(&name, &["/usr/bin/false".into()]).unwrap();
        #[cfg(target_os = "macos")]
        {
            std::thread::sleep(std::time::Duration::from_millis(700));
            let o = Command::new("launchctl").args(["print", &format!("gui/{}/{name}", unsafe { libc::getuid() })]).output().unwrap();
            let said = String::from_utf8_lossy(&o.stdout).into_owned();
            assert!(said.contains("last exit code = 1") && said.contains("spawn scheduled"), "{said}");
        }
        forget_login(&name).unwrap();
        forget_login(&name).unwrap();
    }
}
