//! Keeping an app's folder the same as GitHub, and checking the GitHub CLI before publishing.
//!
//! Fuwa Dev builds from the folder on this PC, so a folder that's behind GitHub builds old code. Here:
//! - `state`: how the folder compares with GitHub: changed files, commits GitHub doesn't have ("ahead"), and
//!   commits GitHub has that the folder doesn't ("behind", as of the last look at GitHub).
//! - `look_soon`: looks at GitHub (`git fetch`) in the background, at most every few minutes per app. Fetching only
//!   downloads what's new; it never changes the files in the folder.
//! - `get_latest`: brings the folder up to GitHub's main. Files a build changes by itself (Cargo.lock and friends)
//!   are put back first; anything else that was changed is kept aside in git's stash, so nothing is lost.
//!   A folder that isn't a git checkout yet is linked to the app's repo first.
//! - `gh`: is the GitHub CLI installed and signed in (Publish needs both).
//!
//! Every git command runs with GIT_OPTIONAL_LOCKS=0 (looking doesn't lock the folder against the person's own git)
//! and with password prompts off (a prompt nobody can see would hang forever).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::projects::{hide_window, Project};
use serde::Serialize;

/* ---------- finding git and gh ---------- */

/// A program by name, or where its Windows installer puts it. A program installed after Fuwa Dev started isn't on
/// Fuwa Dev's PATH yet (Windows hands a program its PATH when it starts), so the usual folders are looked in too.
pub fn tool(name: &str) -> PathBuf {
    #[cfg(windows)]
    {
        let on_path = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).map(|d| d.join(format!("{name}.exe"))).any(|f| f.is_file()))
            .unwrap_or(false);
        if !on_path {
            let mut spots: Vec<PathBuf> = Vec::new();
            for var in ["ProgramFiles", "ProgramW6432", "LOCALAPPDATA"] {
                if let Some(base) = std::env::var_os(var).map(PathBuf::from) {
                    match name {
                        "git" => {
                            spots.push(base.join("Git").join("cmd").join("git.exe"));
                            spots.push(base.join("Programs").join("Git").join("cmd").join("git.exe"));
                        }
                        "gh" => {
                            spots.push(base.join("GitHub CLI").join("gh.exe"));
                            spots.push(base.join("Programs").join("GitHub CLI").join("gh.exe"));
                        }
                        _ => {}
                    }
                }
            }
            if let Some(f) = spots.into_iter().find(|f| f.is_file()) {
                return f;
            }
        }
    }
    PathBuf::from(name)
}

fn git_cmd(dir: &Path) -> Command {
    let mut c = Command::new(tool("git"));
    c.arg("-C").arg(dir);
    c.env("GIT_OPTIONAL_LOCKS", "0").env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never");
    c.stdin(Stdio::null());
    hide_window(&mut c);
    c
}

/// Run git and give back what it printed (`Ok`) or what it said went wrong (`Err`). Gives up after `limit`.
fn git_out(dir: &Path, args: &[&str], limit: Duration) -> Result<String, String> {
    let mut c = git_cmd(dir);
    c.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = c.spawn().map_err(|_| "Git isn't installed. Install it from git-scm.com, then reopen Fuwa Dev.".to_string())?;
    wait_output(child, limit)
}

/// Wait for a program, at most `limit`, and collect its output. (Output is read on other threads so a chatty
/// program can't fill the pipe and stall.)
fn wait_output(mut child: std::process::Child, limit: Duration) -> Result<String, String> {
    use std::io::Read;
    let mut out = child.stdout.take();
    let mut err = child.stderr.take();
    let o = std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(p) = out.as_mut() {
            let _ = p.read_to_end(&mut s);
        }
        s
    });
    let e = std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(p) = err.as_mut() {
            let _ = p.read_to_end(&mut s);
        }
        s
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("It took too long (no internet, or GitHub didn't answer).".into());
            }
        }
    };
    let stdout = String::from_utf8_lossy(&o.join().unwrap_or_default()).into_owned();
    let stderr = String::from_utf8_lossy(&e.join().unwrap_or_default()).trim().to_string();
    if status.success() { Ok(stdout) } else { Err(if stderr.is_empty() { stdout.trim().to_string() } else { stderr }) }
}

const QUICK: Duration = Duration::from_secs(20);
const NET: Duration = Duration::from_secs(90);

/* ---------- how the folder compares with GitHub ---------- */

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Changed {
    pub path: String,
    /// A file builds change by themselves (a lock file, the Gradle wrapper): no need to worry about it.
    pub build: bool,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct GitState {
    /// The folder is a git checkout.
    pub linked: bool,
    /// Files changed here by hand (not counting the ones builds change).
    pub changes: usize,
    /// Every changed file, the build ones marked.
    pub files: Vec<Changed>,
    /// Commits here that GitHub doesn't have yet.
    pub ahead: usize,
    /// Commits on GitHub that this folder doesn't have yet (as of `looked`).
    pub behind: usize,
    /// The branch the folder is on ('' if unknown).
    pub branch: String,
    /// When Fuwa Dev last looked at GitHub (seconds since 1970, 0 = not yet), and why it couldn't if it couldn't.
    pub looked: u64,
    pub look_error: String,
}

/// Files that builds rewrite on their own: Cargo.lock (cargo writes the app's own version into it), package-lock.json
/// (npm install), and what `tauri android build` regenerates.
pub fn made_by_build(path: &str) -> bool {
    let p = path.replace('\\', "/");
    let name = p.rsplit('/').next().unwrap_or("");
    matches!(name, "Cargo.lock" | "package-lock.json" | "gradlew" | "gradlew.bat")
        || p.contains("/gen/schemas/")
        || p.ends_with("gen/android/app/tauri.properties")
}

/// `git status --porcelain` lines into changed files. Paths with spaces come quoted; renames as "old -> new".
pub fn parse_status(out: &str) -> Vec<Changed> {
    out.lines()
        .filter(|l| l.len() > 3)
        .map(|l| {
            let raw = &l[3..];
            let path = raw.rsplit(" -> ").next().unwrap_or(raw).trim_matches('"').to_string();
            Changed { build: made_by_build(&path), path }
        })
        .collect()
}

fn looks() -> &'static Mutex<HashMap<PathBuf, (u64, String, bool)>> {
    static L: OnceLock<Mutex<HashMap<PathBuf, (u64, String, bool)>>> = OnceLock::new();
    L.get_or_init(Default::default)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn is_linked(dir: &Path) -> bool {
    dir.join(".git").exists()
}

pub fn state(dir: &Path) -> GitState {
    if !is_linked(dir) {
        return GitState::default();
    }
    let git = |args: &[&str]| git_out(dir, args, QUICK).ok();
    let files = git(&["status", "--porcelain", "--untracked-files=no"]).map(|s| parse_status(&s)).unwrap_or_default();
    let count = |range: &str| git(&["rev-list", "--count", range]).and_then(|s| s.trim().parse::<usize>().ok());
    let ahead = count("@{upstream}..HEAD").or_else(|| count("origin/main..HEAD")).unwrap_or(0);
    let behind = count("HEAD..@{upstream}").or_else(|| count("HEAD..origin/main")).unwrap_or(0);
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_default();
    let (looked, look_error) = looks().lock().unwrap().get(dir).map(|(t, e, _)| (*t, e.clone())).unwrap_or_default();
    GitState { linked: true, changes: files.iter().filter(|f| !f.build).count(), files, ahead, behind, branch, looked, look_error }
}

/// Look at GitHub for what's new (`git fetch`). Changes nothing in the folder.
pub fn look(dir: &Path) -> Result<(), String> {
    git_out(dir, &["fetch", "--quiet", "origin"], NET).map(|_| ())
}

/// Look at GitHub in the background if it's been a while (every 5 minutes at most; `force` for now).
pub fn look_soon(dir: &Path, force: bool) {
    if !is_linked(dir) {
        return;
    }
    {
        let mut l = looks().lock().unwrap();
        let entry = l.entry(dir.to_path_buf()).or_insert((0, String::new(), false));
        if entry.2 || (!force && now().saturating_sub(entry.0) < 300) {
            return;
        }
        entry.2 = true;
    }
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        let err = look(&dir).err().map(|e| plain_error(&e)).unwrap_or_default();
        looks().lock().unwrap().insert(dir, (now(), err, false));
    });
}

/// Git's error in words a person can act on.
fn plain_error(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("could not resolve host") || l.contains("unable to access") || l.contains("too long") {
        "Couldn't reach GitHub. Check the internet and try again.".into()
    } else if l.contains("authentication") || l.contains("could not read username") || l.contains("repository not found") {
        "GitHub didn't let git in. Sign in with: gh auth login (then gh auth setup-git).".into()
    } else if l.contains("isn't installed") {
        e.to_string()
    } else {
        format!("Git said: {}", e.lines().last().unwrap_or(e).trim())
    }
}

/* ---------- Get latest ---------- */

/* ---------- shared folders (fuwa-core) ---------- */

/// A folder next to an app that the app builds with (fuwa-core): its name, folder and how it compares with GitHub.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Shared {
    pub name: String,
    #[serde(skip)]
    pub dir: PathBuf,
    pub git: GitState,
}

/// The folders next to this app that it builds from: any `../` path in its Cargo.toml or svelte.config.js that
/// leads out of the app's folder into a sibling folder (Fuwa Plan's `../../../fuwa-core/rust` → `fuwa-core`).
pub fn shared_dirs(p: &Project) -> Vec<PathBuf> {
    let Some(parent) = p.dir.parent() else { return Vec::new() };
    let mut out: Vec<PathBuf> = Vec::new();
    for rel in ["app/src-tauri/Cargo.toml", "app/svelte.config.js"] {
        let file = p.dir.join(rel);
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let base = file.parent().unwrap_or(&p.dir);
        for quoted in text.split('"').skip(1).step_by(2) {
            if !quoted.starts_with("../") || quoted.len() > 200 {
                continue;
            }
            // Walk the path by hand (no need for it to exist yet), then see which sibling folder it lands in.
            let mut at = base.to_path_buf();
            for part in quoted.split('/') {
                match part {
                    "" | "." => {}
                    ".." => {
                        at.pop();
                    }
                    x => at.push(x),
                }
            }
            if at.starts_with(&p.dir) {
                continue;
            }
            if let Ok(rest) = at.strip_prefix(parent) {
                if let Some(first) = rest.components().next() {
                    let sib = parent.join(first);
                    if sib != p.dir && !out.contains(&sib) {
                        out.push(sib);
                    }
                }
            }
        }
    }
    out.truncate(4);
    out
}

pub fn shared(p: &Project) -> Vec<Shared> {
    shared_dirs(p)
        .into_iter()
        .map(|dir| {
            look_soon(&dir, false);
            Shared { name: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), git: if dir.is_dir() { state(&dir) } else { GitState::default() }, dir }
        })
        .collect()
}

/// The GitHub repo for a shared folder: from its own git if it has one, otherwise the app's owner and the
/// folder's name (Novuchuu/fuwa-plan → Novuchuu/fuwa-core).
fn shared_repo(p: &Project, dir: &Path) -> String {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let owner = p.manifest.repo.split('/').next().unwrap_or("");
    if owner.is_empty() || name.is_empty() { String::new() } else { format!("{owner}/{name}") }
}

/// Get latest: the shared folders (fuwa-core) first, then the app.
pub fn get_latest(p: &Project, say: &dyn Fn(&str)) -> Result<(), String> {
    catch_up_shared(p, say)?;
    catch_up(&p.dir, &p.manifest.repo, &p.manifest.name, &p.manifest.version, say)
}

/// Bring each shared folder up to GitHub (a missing one is downloaded). Before a build, a problem here is only a
/// warning: the build goes on with what's there.
pub fn catch_up_shared(p: &Project, say: &dyn Fn(&str)) -> Result<(), String> {
    for dir in shared_dirs(p) {
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let repo = shared_repo(p, &dir);
        say(&format!("{} uses {name}: bringing it up to date first", p.manifest.name));
        if !dir.exists() {
            std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make the {name} folder: {e}"))?;
        }
        catch_up(&dir, &repo, &name, "package.json", say).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

/// Bring one folder up to GitHub's main, telling `say` each step. See the top of this file. `version_file` is where
/// its version is read, for the last line.
fn catch_up(dir: &Path, repo: &str, name: &str, version_file: &str, say: &dyn Fn(&str)) -> Result<(), String> {
    let run = |args: &[&str], limit: Duration| git_out(dir, args, limit).map_err(|e| plain_error(&e));
    if !is_linked(dir) {
        if repo.is_empty() {
            return Err("fuwa-app.json doesn't say which GitHub repo (\"repo\"), so there's nothing to link to.".into());
        }
        say(&format!("Linking {name} to github.com/{repo}"));
        run(&["init", "--quiet"], QUICK)?;
        run(&["symbolic-ref", "HEAD", "refs/heads/main"], QUICK)?;
        run(&["remote", "add", "origin", &format!("https://github.com/{repo}.git")], QUICK)?;
    }
    say("Checking GitHub");
    run(&["fetch", "origin"], NET)?;
    if run(&["rev-parse", "--verify", "--quiet", "HEAD"], QUICK).is_err() {
        // Just linked: point git at GitHub's main without touching any file, so the files here show up as changes
        // (and get kept aside below) instead of being overwritten.
        run(&["reset", "--quiet", "origin/main"], QUICK)?;
        run(&["branch", "--quiet", "--set-upstream-to=origin/main"], QUICK)?;
    }
    let branch = run(&["rev-parse", "--abbrev-ref", "HEAD"], QUICK)?.trim().to_string();
    if branch != "main" {
        return Err(format!("This folder is on the branch \"{branch}\", not main. Switch it back to main first (git switch main)."));
    }
    let own = run(&["rev-list", "--count", "origin/main..HEAD"], QUICK)?.trim().parse::<usize>().unwrap_or(0);
    if own > 0 {
        return Err(format!(
            "This folder has {own} commit{} of its own that GitHub doesn't have, so it can't simply catch up. Nothing was \
             changed. Ask Claude to help put them on GitHub first.",
            if own == 1 { "" } else { "s" }
        ));
    }
    let files = parse_status(&run(&["status", "--porcelain", "--untracked-files=no"], QUICK)?);
    let build: Vec<&str> = files.iter().filter(|f| f.build).map(|f| f.path.as_str()).collect();
    if !build.is_empty() {
        say(&format!("Putting back {} (builds change it by themselves; the next build makes it again)", build.join(", ")));
        let mut args = vec!["checkout", "--"];
        args.extend(build.iter());
        run(&args, QUICK)?;
    }
    let mine = files.iter().filter(|f| !f.build).count();
    if mine > 0 {
        let label = format!("Fuwa Dev kept these before Get latest ({})", today());
        say(&format!("Keeping your {mine} changed file{} aside in git's stash: \"{label}\"", if mine == 1 { "" } else { "s" }));
        // A stash is saved like a commit, so git wants a name and email. Many PCs never set one (git then stops
        // with "Please tell me who you are"); Fuwa Dev lends its own for this one command, and leaves git's settings alone.
        let mut args: Vec<&str> = Vec::new();
        if run(&["config", "user.email"], QUICK).map(|e| e.trim().is_empty()).unwrap_or(true) {
            args.extend(["-c", "user.name=Fuwa Dev", "-c", "user.email=fuwa-dev@localhost"]);
        }
        args.extend(["stash", "push", "--quiet", "-m", &label]);
        run(&args, QUICK)?;
    }
    say("Getting the latest");
    let before = run(&["rev-parse", "HEAD"], QUICK)?;
    run(&["merge", "--ff-only", "--quiet", "origin/main"], QUICK)?;
    let after = run(&["rev-parse", "HEAD"], QUICK)?;
    let _ = run(&["branch", "--quiet", "--set-upstream-to=origin/main"], QUICK);
    looks().lock().unwrap().insert(dir.to_path_buf(), (now(), String::new(), false));
    let version = std::fs::read_to_string(dir.join(version_file))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("version").and_then(|x| x.as_str()).map(str::to_string))
        .map(|v| format!(" {v}"))
        .unwrap_or_default();
    if before == after {
        say(&format!("Already the latest: {name}{version}."));
    } else {
        say(&format!("Done: {name}{version}, the same as GitHub."));
    }
    if mine > 0 {
        say("Your earlier files are in git's stash if you ever need them (git stash list).");
    }
    Ok(())
}

fn today() -> String {
    // Days since 1970 into a date, without pulling in a date library.
    let days = (now() / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}-{d:02}")
}

/* ---------- the GitHub CLI ---------- */

/// '' when the GitHub CLI is installed and signed in, "missing" or "signin" when not.
pub fn gh() -> &'static str {
    let mut v = Command::new(tool("gh"));
    v.arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    hide_window(&mut v);
    if !v.status().map(|s| s.success()).unwrap_or(false) {
        return "missing";
    }
    let mut a = Command::new(tool("gh"));
    a.args(["auth", "status", "--hostname", "github.com"]).env("GH_PROMPT_DISABLED", "1").stdout(Stdio::piped()).stderr(Stdio::piped());
    hide_window(&mut a);
    match a.spawn().map(|c| wait_output(c, QUICK)) {
        Ok(Ok(_)) => "",
        _ => "signin",
    }
}

/// Open a console window that installs the GitHub CLI ("install") or signs it in ("signin"). The person sees and
/// answers it; Fuwa Dev only starts it.
/// `true` when GitHub already has a release for this tag (same check as make-release.bat).
pub fn release_tag_exists(repo: &str, version: &str) -> Result<bool, String> {
    if gh() != "" {
        return Ok(false);
    }
    let tag = format!("v{version}");
    let mut c = Command::new(tool("gh"));
    c.args(["release", "view", &tag, "--repo", repo])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hide_window(&mut c);
    match c.spawn() {
        Ok(child) => match wait_output(child, QUICK) {
            Ok(_) => Ok(true),
            Err(e) if e.contains("took too long") => Err(e),
            Err(_) => Ok(false),
        },
        Err(e) => Err(e.to_string()),
    }
}

pub fn gh_setup(what: &str) -> Result<(), String> {
    let line = match what {
        "install" => "winget install --id GitHub.cli --exact".to_string(),
        "signin" => format!("\"{}\" auth login --hostname github.com --git-protocol https --web", tool("gh").display()),
        _ => return Err("Nothing to set up.".into()),
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd.exe");
        c.raw_arg(format!("/d /c start \"GitHub\" cmd.exe /k {line}"));
        hide_window(&mut c);
        c.spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    Err(format!("Run this in a terminal: {line}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_files_are_told_apart() {
        let s = " M app/src-tauri/Cargo.lock\n M CHANGELOG.md\n D app/src/lib/TaskSheet.svelte\n M app/src-tauri/gen/android/gradlew\nR  a.txt -> \"b c.txt\"\n";
        let f = parse_status(s);
        assert_eq!(f.iter().map(|c| (c.path.as_str(), c.build)).collect::<Vec<_>>(), vec![
            ("app/src-tauri/Cargo.lock", true),
            ("CHANGELOG.md", false),
            ("app/src/lib/TaskSheet.svelte", false),
            ("app/src-tauri/gen/android/gradlew", true),
            ("b c.txt", false),
        ]);
        assert!(made_by_build("app/package-lock.json") && !made_by_build("app/package.json"));
    }

    #[test]
    fn plan_builds_with_the_fuwa_core_next_to_it() {
        let root = std::env::temp_dir().join(format!("fuwa-dev-shared-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let plan = root.join("fuwa-plan");
        std::fs::create_dir_all(plan.join("app/src-tauri")).unwrap();
        std::fs::write(plan.join("fuwa-app.json"), r#"{"name":"Fuwa Plan","slug":"fuwa-plan","repo":"Novuchuu/fuwa-plan"}"#).unwrap();
        std::fs::write(plan.join("app/src-tauri/Cargo.toml"), "[dependencies]\nfuwa-core = { path = \"../../../fuwa-core/rust\" }\nx = { path = \"../local\" }\n").unwrap();
        std::fs::write(plan.join("app/svelte.config.js"), "alias: { \"@fuwa/core\": \"../../fuwa-core/src\" },").unwrap();
        let p = crate::projects::load(&plan).unwrap();
        assert_eq!(shared_dirs(&p), vec![root.join("fuwa-core")]);
        assert_eq!(shared_repo(&p, &root.join("fuwa-core")), "Novuchuu/fuwa-core");
        let note = root.join("fuwa-note");
        std::fs::create_dir_all(note.join("app/src-tauri")).unwrap();
        std::fs::write(note.join("fuwa-app.json"), r#"{"slug":"fuwa-note"}"#).unwrap();
        std::fs::write(note.join("app/src-tauri/Cargo.toml"), "[dependencies]\ntauri = \"2\"\n").unwrap();
        assert!(shared_dirs(&crate::projects::load(&note).unwrap()).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn today_is_a_date() {
        let t = today();
        assert_eq!(t.len(), 10);
        assert!(t.starts_with("20"));
    }

    /// The whole Get latest on real git folders: a "GitHub" repo, and a PC folder that's behind, with a build-changed
    /// lock file and one hand edit; then a folder that isn't a git checkout at all.
    #[test]
    fn get_latest_catches_up_and_keeps_edits() {
        let sh = |dir: &Path, args: &[&str]| {
            let ok = Command::new("git").arg("-C").arg(dir).args(args).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").output().unwrap();
            assert!(ok.status.success(), "{args:?}: {}", String::from_utf8_lossy(&ok.stderr));
        };
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        // Like a fresh Windows PC: no name or email set up for git, and no system settings.
        let empty = std::env::temp_dir().join(format!("fuwa-dev-gitconfig-{}", std::process::id()));
        std::fs::write(&empty, "").unwrap();
        // SAFETY: the only test that runs git; nothing else reads these.
        unsafe {
            std::env::set_var("GIT_CONFIG_GLOBAL", &empty);
            std::env::set_var("GIT_CONFIG_NOSYSTEM", "1");
        }
        let root = std::env::temp_dir().join(format!("fuwa-dev-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let hub = root.join("hub.git");
        let work = root.join("work");
        std::fs::create_dir_all(&work).unwrap();
        sh(&root, &["init", "--quiet", "--bare", "-b", "main", hub.to_str().unwrap()]);
        sh(&root, &["init", "--quiet", "-b", "main", work.to_str().unwrap()]);
        let write = |rel: &str, text: &str| {
            let f = work.join(rel);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, text).unwrap();
        };
        write("app/package.json", r#"{"version":"0.2.0"}"#);
        write("app/src-tauri/Cargo.lock", "v0.2.0");
        write("CHANGELOG.md", "old");
        write("fuwa-app.json", r#"{"name":"Fuwa Test","slug":"fuwa-test"}"#);
        sh(&work, &["add", "."]);
        sh(&work, &["commit", "--quiet", "-m", "0.2.0"]);
        sh(&work, &["remote", "add", "origin", hub.to_str().unwrap()]);
        sh(&work, &["push", "--quiet", "-u", "origin", "main"]);
        // "Someone" pushes 0.3.0 to GitHub from another copy.
        let other = root.join("other");
        sh(&root, &["clone", "--quiet", hub.to_str().unwrap(), other.to_str().unwrap()]);
        std::fs::write(other.join("app/package.json"), r#"{"version":"0.3.0"}"#).unwrap();
        sh(&other, &["commit", "--quiet", "-am", "0.3.0"]);
        sh(&other, &["push", "--quiet"]);
        // The PC folder: a build touched Cargo.lock, and CHANGELOG.md was edited by hand.
        write("app/src-tauri/Cargo.lock", "v0.3.0-from-build");
        write("CHANGELOG.md", "mine");
        let p = crate::projects::load(&work).unwrap();
        look(&work).unwrap();
        let s = state(&work);
        assert_eq!((s.linked, s.behind, s.ahead, s.changes, s.files.len()), (true, 1, 0, 1, 2));
        let said = std::cell::RefCell::new(Vec::<String>::new());
        get_latest(&p, &|l: &str| said.borrow_mut().push(l.to_string())).unwrap();
        assert_eq!(crate::projects::read_version(&p), "0.3.0");
        let s = state(&work);
        assert_eq!((s.behind, s.changes, s.files.len()), (0, 0, 0));
        assert!(said.borrow().iter().any(|l| l.contains("stash")));
        let stash = git_out(&work, &["stash", "list"], QUICK).unwrap();
        assert!(stash.contains("Fuwa Dev kept these"));

        // A folder that isn't a git checkout: linked, its own files kept aside, then GitHub's.
        let plain = root.join("plain");
        std::fs::create_dir_all(plain.join("app")).unwrap();
        std::fs::write(plain.join("app/package.json"), r#"{"version":"0.1.0"}"#).unwrap();
        std::fs::write(plain.join("fuwa-app.json"), r#"{"name":"Fuwa Test","slug":"fuwa-test"}"#).unwrap();
        std::fs::write(plain.join("only-here.txt"), "stays").unwrap();
        let mut p2 = crate::projects::load(&plain).unwrap();
        p2.manifest.repo = "x/y".into();
        // Point "GitHub" at the local bare repo for the test: link by hand the same way, then Get latest.
        sh(&plain, &["init", "--quiet"]);
        sh(&plain, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        sh(&plain, &["remote", "add", "origin", hub.to_str().unwrap()]);
        get_latest(&p2, &|_| {}).unwrap();
        assert_eq!(crate::projects::read_version(&p2), "0.3.0");
        assert!(plain.join("only-here.txt").is_file(), "files GitHub doesn't have stay");
        let _ = std::fs::remove_dir_all(&root);
    }
}
