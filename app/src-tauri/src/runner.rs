//! Running an app's commands (Build release, Build APK, Update this PC, Publish) and showing them as they go.
//!
//! Each run is a child process in the app's folder. Its output goes line by line to the page ("fuwadev-line",
//! with how far along it is from the manifest's steps) and to a log file; when it ends the page hears
//! "fuwadev-end", and the run joins the history (which also gives the "about 4 min left" from earlier runs).
//! One run at a time per app. Stop ends the run and everything it started.

use crate::projects::{self, Project};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Run {
    /// The app's folder.
    pub app: String,
    pub action: String,
    pub version: String,
    /// When it started (ms since 1970) and how long it took (seconds).
    pub start: u64,
    pub secs: u64,
    pub ok: bool,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn data_dir(app: &AppHandle) -> PathBuf {
    app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("fuwa-dev"))
}

/* ---------- history ---------- */

const KEEP: usize = 300;

pub fn history(app: &AppHandle) -> Vec<Run> {
    std::fs::read(data_dir(app).join("history.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn remember(app: &AppHandle, run: Run) {
    let mut all = history(app);
    all.push(run);
    if all.len() > KEEP {
        all.drain(..all.len() - KEEP);
    }
    let dir = data_dir(app);
    let _ = std::fs::create_dir_all(&dir);
    let tmp = dir.join("history.json.tmp");
    if std::fs::write(&tmp, serde_json::to_vec(&all).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join("history.json"));
    }
}

/// How long this action usually takes for this app (seconds; the average of the last few that worked), 0 if never.
pub fn usual_secs(all: &[Run], app: &str, action: &str) -> u64 {
    let done: Vec<u64> = all.iter().rev().filter(|r| r.app == app && r.action == action && r.ok).take(5).map(|r| r.secs).collect();
    if done.is_empty() { 0 } else { done.iter().sum::<u64>() / done.len() as u64 }
}

/* ---------- logs ---------- */

pub fn log_path(app: &AppHandle, p: &Project, action: &str) -> PathBuf {
    data_dir(app).join("logs").join(format!("{}-{action}.log", p.manifest.slug))
}

/// Output as plain text: colour codes and carriage returns taken out.
fn plain(line: &[u8]) -> String {
    let s = String::from_utf8_lossy(line);
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if c != '\r' && c != '\n' {
            out.push(c);
        }
    }
    out
}

/* ---------- running ---------- */

fn running() -> &'static Mutex<HashMap<String, (u32, String)>> {
    static R: OnceLock<Mutex<HashMap<String, (u32, String)>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// What's running for an app right now, if anything.
pub fn busy(id: &str) -> Option<String> {
    running().lock().unwrap().get(id).map(|(_, a)| a.clone())
}

/// The shell command line for a manifest action, run from the app's folder (or its `cwd`).
fn shell(p: &Project, action: &projects::Action) -> Command {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd.exe");
        c.arg("/d").arg("/c").raw_arg(&action.run);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("sh");
        c.arg("-c").arg(&action.run);
        c
    };
    cmd.current_dir(if action.cwd.is_empty() { p.dir.clone() } else { p.dir.join(&action.cwd) });
    cmd
}

/// Rust installs into the user profile, which a freshly started program may not have on its PATH yet.
fn with_tools(cmd: &mut Command) {
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let cargo = PathBuf::from(home).join(".cargo").join("bin");
        if cargo.is_dir() {
            let path = std::env::var_os("PATH").unwrap_or_default();
            let mut parts = vec![cargo];
            parts.extend(std::env::split_paths(&path));
            if let Ok(joined) = std::env::join_paths(parts) {
                cmd.env("PATH", joined);
            }
        }
    }
}

type After = Box<dyn FnOnce(&dyn Fn(&str)) -> Result<(), String> + Send>;

/// Start a run in the background. `after` runs once the command has finished well (installing, for Update this PC).
fn start(app: &AppHandle, p: &Project, action: &str, mut cmd: Command, steps: Vec<(String, String)>, after: Option<After>) -> Result<(), String> {
    let id = p.dir.to_string_lossy().into_owned();
    let mut r = running().lock().unwrap();
    if r.contains_key(&id) {
        return Err("Something is already running for this app.".into());
    }
    with_tools(&mut cmd);
    projects::hide_window(&mut cmd);
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = cmd.spawn().map_err(|e| match action {
        "publish" => "The GitHub CLI isn't installed. Install it with: winget install GitHub.cli".to_string(),
        _ => format!("Couldn't start: {e}"),
    })?;
    r.insert(id.clone(), (child.id(), action.to_string()));
    let (app, p, action) = (app.clone(), p.clone(), action.to_string());
    std::thread::spawn(move || follow(app, p, action, id, Some(child), steps, after));
    Ok(())
}

/// Start a run that's Fuwa Dev's own steps rather than a command (Get latest). It can't be stopped halfway.
fn start_job(app: &AppHandle, p: &Project, action: &str, steps: Vec<(String, String)>, job: After) -> Result<(), String> {
    let id = p.dir.to_string_lossy().into_owned();
    let mut r = running().lock().unwrap();
    if r.contains_key(&id) {
        return Err("Something is already running for this app.".into());
    }
    r.insert(id.clone(), (0, action.to_string()));
    let (app, p, action) = (app.clone(), p.clone(), action.to_string());
    std::thread::spawn(move || follow(app, p, action, id, None, steps, Some(job)));
    Ok(())
}

/// Hand each line a command prints to `say`, until the command ends.
///
/// The run is over when the command ends, not when its output closes: a build can leave a helper running in the
/// background (Gradle's daemon) that inherits the output and holds it open for hours. So lines are read on their own
/// threads, and once the command has ended, what's still on its way is taken and the rest is left.
fn read_until_exit(mut child: std::process::Child, say: &dyn Fn(&str)) -> std::io::Result<std::process::ExitStatus> {
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let pipes: Vec<Box<dyn Read + Send>> = [child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>)]
        .into_iter()
        .flatten()
        .collect();
    for pipe in pipes {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut r = BufReader::new(pipe);
            let mut buf = Vec::new();
            while r.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
                let _ = tx.send(std::mem::take(&mut buf));
            }
        });
    }
    drop(tx);
    let mut ended: Option<std::process::ExitStatus> = None;
    let mut quiet_since: Option<Instant> = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(raw) => {
                say(&plain(&raw));
                quiet_since = None;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if ended.is_none() {
            ended = child.try_wait()?;
        }
        if ended.is_some() && quiet_since.get_or_insert_with(Instant::now).elapsed() >= DRAIN {
            break;
        }
    }
    match ended {
        Some(s) => Ok(s),
        None => child.wait(),
    }
}

/// After the command itself has ended, how long to keep reading output that's still coming.
const DRAIN: Duration = Duration::from_millis(1500);

fn follow(app: AppHandle, p: Project, action: String, id: String, child: Option<std::process::Child>, steps: Vec<(String, String)>, after: Option<After>) {
    let started = Instant::now();
    let start_ms = now_ms();
    let version = projects::read_version(&p);
    let log = log_path(&app, &p, &action);
    if let Some(dir) = log.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let file = std::cell::RefCell::new(std::fs::File::create(&log).ok());
    let step = std::cell::Cell::new(0usize);
    let say = |line: &str| {
        step.set(projects::step_after(&steps, line, step.get()));
        if let Some(f) = file.borrow_mut().as_mut() {
            let _ = writeln!(f, "{line}");
        }
        let _ = app.emit("fuwadev-line", json!({"id": id, "line": line, "step": step.get()}));
    };
    let mut ok = true;
    if let Some(child) = child {
        ok = read_until_exit(child, &|l: &str| say(l)).map(|s| s.success()).unwrap_or(false);
    }
    let mut msg = if ok { String::new() } else { "It stopped with an error. The end of the log says why.".to_string() };
    if ok {
        if let Some(after) = after {
            if let Err(e) = after(&say) {
                say(&e);
                ok = false;
                msg = e;
            }
        }
    }
    running().lock().unwrap().remove(&id);
    let secs = started.elapsed().as_secs();
    remember(&app, Run { app: id.clone(), action: action.clone(), version, start: start_ms, secs, ok });
    let _ = app.emit("fuwadev-end", json!({"id": id, "action": action, "ok": ok, "secs": secs, "msg": msg}));
}

/// Stop a run and everything it started.
pub fn stop(id: &str) -> bool {
    let Some((pid, _)) = running().lock().unwrap().get(id).cloned() else { return false };
    if pid == 0 {
        return false; // Get latest: short, and safer to let it finish.
    }
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("taskkill");
        c.args(["/PID", &pid.to_string(), "/T", "/F"]);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("kill");
        c.arg(pid.to_string());
        c
    };
    projects::hide_window(&mut cmd);
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

/* ---------- the buttons ---------- */

/// Build release, Build APK: the manifest's command as it is.
pub fn run_action(app: &AppHandle, p: &Project, which: &str) -> Result<(), String> {
    if which == "pull" {
        let p2 = p.clone();
        let steps = vec![("Checking GitHub".into(), "Checking GitHub".into()), ("Getting the latest".into(), "Getting the latest".into())];
        return start_job(app, p, "pull", steps, Box::new(move |say: &dyn Fn(&str)| crate::git::get_latest(&p2, say)));
    }
    let a = p.manifest.action(which).ok_or("No such action.")?.clone();
    build(app, p, which, &a)
}

/// Build release, Build APK, Update this PC. Before the command:
/// - folders the app builds with (Fuwa Plan's fuwa-core) are brought up to GitHub, so a build never uses an old
///   one (if that fails, e.g. no internet, it says so and builds with what's there);
/// - for the Android builds, Gradle's helper from an earlier build is stopped (`gradlew --stop`): it keeps the
///   Android build folder open, and the next build then fails with "AccessDeniedException".
fn build(app: &AppHandle, p: &Project, which: &str, a: &projects::Action) -> Result<(), String> {
    let shared = crate::git::shared_dirs(p);
    let names: Vec<String> = shared.iter().filter_map(|d| d.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
    let mut steps = Vec::new();
    if !names.is_empty() {
        steps.push(("bringing it up to date first".to_string(), short_step(&names.join(", "))));
    }
    steps.extend(a.steps.iter().cloned());
    if which == "pc" {
        steps.push(("Installing".into(), "Installing".into()));
    }
    let id = p.dir.to_string_lossy().into_owned();
    let (p2, a2, which2) = (p.clone(), a.clone(), which.to_string());
    start_job(app, p, which, steps, Box::new(move |say: &dyn Fn(&str)| {
        if !shared.is_empty() {
            if let Err(e) = crate::git::catch_up_shared(&p2, say) {
                say(&format!("Couldn't update it ({e}) Building with the copy that's here."));
            }
        }
        let android = which2 != "pc";
        if android {
            gradle_stop(&p2, &id, say);
            clear_generated(&p2, say)?;
        }
        let started = SystemTime::now();
        let mut cmd = shell(&p2, &a2);
        with_tools(&mut cmd);
        projects::hide_window(&mut cmd);
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let child = cmd.spawn().map_err(|e| format!("Couldn't start: {e}"))?;
        if let Some(r) = running().lock().unwrap().get_mut(&id) {
            r.0 = child.id(); // Stop works from here on.
        }
        let locked = std::cell::Cell::new(false);
        let watch = |l: &str| {
            if looks_locked(l) {
                locked.set(true);
            }
            say(l);
        };
        let ok = read_until_exit(child, &watch).map(|s| s.success()).unwrap_or(false);
        if !ok {
            // build-apk.bat writes Gradle's output to apk\build-log.txt, so look there too.
            let apk_log = p2.dir.join("apk").join("build-log.txt");
            let fresh = std::fs::metadata(&apk_log).and_then(|m| m.modified()).map(|t| t >= started).unwrap_or(false);
            if fresh && std::fs::read_to_string(&apk_log).map(|t| t.lines().any(looks_locked)).unwrap_or(false) {
                locked.set(true);
            }
            if locked.get() && android {
                gradle_stop(&p2, &id, say);
                return Err(locked_message(&p2));
            }
            return Err("It stopped with an error. The end of the log says why.".into());
        }
        if which2 == "pc" {
            install(&p2, say)?;
        }
        Ok(())
    }))
}

/// Why Windows might refuse the Android build its own folder, in words a person can act on. Something else has a
/// file in it open: most often a program backing up or syncing Documents (it reads every new build file), an
/// editor with the folder open, or antivirus scanning it.
fn locked_message(p: &Project) -> String {
    let mut s = String::from("Windows wouldn't let the Android build change its own folder, because another program had it open. ");
    match syncer(p) {
        Some(name) => s.push_str(&format!(
            "{name} is backing up this folder, and that's the most likely one: pause it while you build \
             (or move the app folders somewhere it doesn't back up). "
        )),
        None => s.push_str("Often that's a backup or sync program, an editor with the folder open, or antivirus. "),
    }
    s.push_str("Then press Build again.");
    s
}

/// A backup or sync program that's watching the app's folder, from the traces it leaves.
pub fn syncer(p: &Project) -> Option<&'static str> {
    let path = p.dir.to_string_lossy().to_lowercase();
    if path.contains("onedrive") {
        return Some("OneDrive");
    }
    if path.contains("dropbox") {
        return Some("Dropbox");
    }
    // Google Drive for desktop leaves ".tmp.driveupload" folders in what it backs up.
    let mut at = Some(p.dir.as_path());
    for _ in 0..3 {
        let Some(d) = at else { break };
        if d.join(".tmp.driveupload").exists() || d.join(".tmp.drivedownload").exists() {
            return Some("Google Drive");
        }
        at = d.parent();
    }
    None
}

/// Before an Android build: take away the folders Gradle makes again from scratch (`build/generated`), which is
/// where it trips when something else has them open. Tries a few times, since a backup program lets go after a
/// moment. If they still can't go, stop here with the reason rather than fail halfway through the build.
fn clear_generated(p: &Project, say: &dyn Fn(&str)) -> Result<(), String> {
    let dir = p.dir.join("app").join("src-tauri").join("gen").join("android").join("app").join("build").join("generated");
    if !dir.exists() {
        return Ok(());
    }
    for attempt in 0..5 {
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => return Ok(()),
            Err(_) if !dir.exists() => return Ok(()),
            Err(_) if attempt < 4 => std::thread::sleep(Duration::from_secs(2)),
            Err(e) => {
                say(&format!("Couldn't clear {}: {e}", dir.display()));
                return Err(locked_message(p));
            }
        }
    }
    Ok(())
}

/// A line saying a file or folder was locked by another program (Gradle's daemon, usually).
fn looks_locked(line: &str) -> bool {
    line.contains("AccessDeniedException") || line.contains("being used by another process") || line.contains("Unable to delete directory")
}

/// Stop Gradle's background helpers (`gradlew --stop` in the app's Android folder), unless another app is building
/// right now: they share the helper, and stopping it would break that build. Never fails the run.
fn gradle_stop(p: &Project, id: &str, say: &dyn Fn(&str)) {
    let android = p.dir.join("app").join("src-tauri").join("gen").join("android");
    let wrapper = android.join(if cfg!(windows) { "gradlew.bat" } else { "gradlew" });
    if !wrapper.is_file() {
        return;
    }
    let others = running().lock().unwrap().iter().any(|(k, (_, a))| k != id && matches!(a.as_str(), "build" | "apk"));
    if others {
        say("Another app is building for Android, so Gradle's helper is left running.");
        return;
    }
    say("Stopping Gradle's leftover helper, so the Android build folder is free");
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd.exe");
        c.arg("/d").arg("/c").raw_arg("gradlew.bat --stop");
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("sh");
        c.arg(&wrapper).arg("--stop");
        c
    };
    cmd.current_dir(&android);
    // The same Java build-apk.bat uses, if none is set.
    if std::env::var_os("JAVA_HOME").is_none() {
        let jbr = PathBuf::from(r"C:\Program Files\Android\Android Studio\jbr");
        if jbr.is_dir() {
            cmd.env("JAVA_HOME", jbr);
        }
    }
    with_tools(&mut cmd);
    projects::hide_window(&mut cmd);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Ok(mut child) = cmd.spawn() {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(60) {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        let _ = child.kill();
    }
}

fn short_step(s: &str) -> String {
    s.chars().take(30).collect()
}

fn newest_setup(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with("-setup.exe")))
        .max_by_key(|p| projects::modified(p))
}

fn install(p: &Project, say: &dyn Fn(&str)) -> Result<(), String> {
    let setup = newest_setup(&p.dir.join(&p.manifest.installers)).ok_or("The build finished, but no installer was made.")?;
    say("Installing");
    let exe = format!("{}.exe", p.manifest.slug);
    let mut kill = Command::new("taskkill");
    kill.args(["/IM", &exe, "/F"]);
    projects::hide_window(&mut kill);
    let _ = kill.status();
    let mut run = Command::new(&setup);
    run.arg("/S");
    projects::hide_window(&mut run);
    let ok = run.status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        return Err("The installer didn't finish.".into());
    }
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).ok_or("Installed, but couldn't find where.")?;
    let dir = local.join(&p.manifest.install_dir);
    let found = [exe.clone(), format!("{}.exe", p.manifest.name)].into_iter().map(|n| dir.join(n)).find(|f| f.is_file());
    match found {
        Some(f) => {
            say(&format!("Installed. Opening {}.", p.manifest.name));
            let _ = Command::new(f).spawn();
        }
        None => say("Installed."),
    }
    Ok(())
}

/* ---------- publishing ---------- */

#[derive(Serialize)]
pub struct PublishPlan {
    pub version: String,
    pub repo: String,
    pub files: Vec<projects::ReleaseFile>,
    pub notes: String,
    /// Why it can't be published yet ('' when it can).
    pub problem: String,
    /// The GitHub CLI: '' ready, "missing" or "signin" (the sheet offers to fix those).
    pub gh: String,
}

/// What Publish would do, and anything in the way. Looks at GitHub first, so "the same as GitHub" is up to date.
pub fn publish_plan(p: &Project) -> PublishPlan {
    let gh = crate::git::gh();
    let _ = crate::git::look(&p.dir);
    let git = crate::git::state(&p.dir);
    let version = projects::read_version(p);
    let files = projects::release_files(p, &version);
    let changelog = std::fs::read_to_string(p.dir.join(&p.manifest.changelog)).unwrap_or_default();
    let section = projects::changelog_section(&changelog, &version);
    let names: Vec<String> = files.iter().map(|f| f.name.clone()).collect();
    let shared_problem = crate::git::shared(p)
        .into_iter()
        .find(|s| !s.git.linked || s.git.behind > 0 || s.git.changes > 0 || s.git.ahead > 0)
        .map(|s| format!("{0} isn't the same as GitHub, so this build may have used an old {0}. Get latest, then Build release again.", s.name))
        .unwrap_or_default();
    let built = !files.iter().any(|f| !f.ready);
    let rel = projects::release_dir(p, &version);
    let sig_problem = if built {
        crate::release_sig::verify_checksum_signature(&rel).err()
    } else {
        None
    };
    let artifact_names: Vec<String> = files
        .iter()
        .filter(|f| f.name != "SHA256SUMS.txt" && f.name != "SHA256SUMS.txt.minisig")
        .map(|f| f.name.clone())
        .collect();
    let sums_problem = if built && sig_problem.is_none() {
        crate::release_sig::verify_checksum_entries(&rel, &artifact_names).err()
    } else {
        None
    };
    let tag_check = if built && !p.manifest.repo.is_empty() && !version.is_empty() && gh == "" {
        Some(crate::git::release_tag_exists(&p.manifest.repo, &version))
    } else {
        None
    };
    let problem: String = if p.manifest.repo.is_empty() {
        "fuwa-app.json doesn't say which GitHub repo (\"repo\").".into()
    } else if version.is_empty() {
        "Couldn't read the version.".into()
    } else if section.is_none() {
        "The changelog has no section for this version yet.".into()
    } else if !built {
        "Some files aren't built yet: Build release first.".into()
    } else if projects::apk_uses_test_signing_key(p) {
        "The Android app was signed with the TEST key (signing\\ is missing). Build release again with a release keystore.".into()
    } else if let Some(e) = sig_problem {
        format!("The checksum signature isn't valid: {e} Build release again.")
    } else if let Some(e) = sums_problem {
        format!("{e} Build release again.")
    } else if matches!(tag_check, Some(Ok(true))) {
        "This version is already released on GitHub. Bump the version first.".into()
    } else if let Some(Err(e)) = tag_check {
        e
    } else if !git.linked {
        "This folder isn't linked to GitHub, so Fuwa Dev can't check the release matches GitHub's code. Use Get latest first.".into()
    } else if git.behind > 0 {
        "GitHub has newer code than this folder. Get latest, then Build release again, so the release matches GitHub.".into()
    } else if git.ahead > 0 || git.changes > 0 {
        "This folder has changes that aren't on GitHub, so the release wouldn't match GitHub's code. Put them on GitHub first.".into()
    } else if !shared_problem.is_empty() {
        shared_problem
    } else if gh == "missing" {
        "Publishing uses the GitHub CLI, which isn't installed yet.".into()
    } else if gh == "signin" {
        "The GitHub CLI isn't signed in yet. It's a one-time step.".into()
    } else {
        String::new()
    };
    PublishPlan {
        notes: section.map(|s| projects::release_notes(&s, &names)).unwrap_or_default(),
        version,
        repo: p.manifest.repo.clone(),
        files,
        problem,
        gh: gh.to_string(),
    }
}

/// Publish: a GitHub release `v<version>` on main with the built files and the changelog's notes (GitHub CLI).
pub fn publish(app: &AppHandle, p: &Project) -> Result<(), String> {
    let plan = publish_plan(p);
    if !plan.problem.is_empty() {
        return Err(plan.problem);
    }
    let notes = data_dir(app).join(format!("notes-{}.md", p.manifest.slug));
    std::fs::create_dir_all(data_dir(app)).map_err(|e| e.to_string())?;
    std::fs::write(&notes, &plan.notes).map_err(|e| e.to_string())?;
    let dir = projects::release_dir(p, &plan.version);
    let mut cmd = Command::new(crate::git::tool("gh"));
    cmd.args(["release", "create", &format!("v{}", plan.version), "--repo", &plan.repo, "--target", "main", "--title", &format!("{} {}", p.manifest.name, plan.version), "--notes-file"])
        .arg(&notes);
    for f in &plan.files {
        cmd.arg(dir.join(&f.name));
    }
    cmd.current_dir(&p.dir);
    start(app, p, "publish", cmd, vec![("github.com".into(), "Published".into())], None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_lines_come_out_plain() {
        assert_eq!(plain(b"\x1b[1m\x1b[32m   Compiling\x1b[0m serde v1\r\n"), "   Compiling serde v1");
        assert_eq!(plain("caf\u{e9}\n".as_bytes()), "caf\u{e9}");
    }

    #[cfg(unix)]
    #[test]
    fn a_run_ends_when_its_command_does_even_if_a_helper_keeps_the_output_open() {
        // Like Gradle's daemon: something started by the build lives on with the output pipe.
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg("echo one; (sleep 30; echo late) & echo two; exit 0");
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let lines = std::cell::RefCell::new(Vec::new());
        let t = Instant::now();
        let status = read_until_exit(cmd.spawn().unwrap(), &|l: &str| lines.borrow_mut().push(l.to_string())).unwrap();
        assert!(status.success());
        assert!(t.elapsed() < Duration::from_secs(10), "took {:?}", t.elapsed());
        assert_eq!(*lines.borrow(), vec!["one", "two"]);
        let mut bad = Command::new("sh");
        bad.arg("-c").arg("echo oops >&2; exit 3").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        assert!(!read_until_exit(bad.spawn().unwrap(), &|_| {}).unwrap().success());
    }

    #[test]
    fn a_backup_program_is_named() {
        let root = std::env::temp_dir().join(format!("fuwa-dev-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let d = root.join("fuwa-note");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("fuwa-app.json"), r#"{"slug":"fuwa-note"}"#).unwrap();
        let p = projects::load(&d).unwrap();
        assert_eq!(syncer(&p), None);
        assert!(locked_message(&p).contains("backup or sync program"));
        std::fs::create_dir_all(root.join(".tmp.driveupload")).unwrap();
        assert_eq!(syncer(&p), Some("Google Drive"));
        assert!(locked_message(&p).contains("Google Drive is backing up"));
        // Clearing the generated folders before a build.
        let made = d.join("app/src-tauri/gen/android/app/build/generated/source/buildConfig/universal/release/app/fuwanote");
        std::fs::create_dir_all(&made).unwrap();
        clear_generated(&p, &|_| {}).unwrap();
        assert!(!d.join("app/src-tauri/gen/android/app/build/generated").exists());
        assert!(d.join("app/src-tauri/gen/android/app/build").exists(), "only the generated part goes");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_locked_folder_is_recognised() {
        assert!(looks_locked("java.nio.file.AccessDeniedException: C:\\Users\\Owner\\Documents\\fuwa-focus\\app\\src-tauri\\gen\\android\\app\\build\\x"));
        assert!(looks_locked("The process cannot access the file because it is being used by another process."));
        assert!(!looks_locked("BUILD SUCCESSFUL in 2m"));
    }

    #[test]
    fn the_usual_time_is_from_recent_good_runs() {
        let r = |app: &str, action: &str, secs: u64, ok: bool| Run { app: app.into(), action: action.into(), version: "1.0.0".into(), start: 0, secs, ok };
        let all = vec![r("a", "build", 100, true), r("a", "build", 999, false), r("a", "build", 300, true), r("b", "build", 5, true), r("a", "apk", 60, true)];
        assert_eq!(usual_secs(&all, "a", "build"), 200);
        assert_eq!(usual_secs(&all, "a", "pc"), 0);
    }
}
