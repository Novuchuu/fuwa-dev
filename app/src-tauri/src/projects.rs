//! The Fuwa apps Fuwa Dev looks after: any folder with a `fuwa-app.json` in it.
//!
//! Every Fuwa app has the same shape (an `app` folder with the SvelteKit page and `src-tauri`, `build-all.bat`,
//! `build-apk.bat`, `CHANGELOG.md`, `release\<version>\`), so a manifest only needs a few lines:
//!
//! ```json
//! { "name": "Fuwa Focus", "slug": "fuwa-focus", "repo": "Novuchuu/fuwa-focus", "color": "#4c7d67", "tint": "#dcebe3" }
//! ```
//!
//! Anything left out falls back to that standard shape (`with_defaults`). A new app shows up in Fuwa Dev as soon
//! as its folder has a manifest; "Add an app" writes one for a folder that has none.
//!
//! The commands in a manifest are run as written, like the scripts in a package.json: a manifest is part of the
//! project, kept in the person's own folder. Everything else read from it is checked (`clean`): paths stay inside
//! the project folder, names are short plain text, colors are #rrggbb.

use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const MANIFEST: &str = "fuwa-app.json";

/// One button's command and how to tell how far along it is: each step is a bit of text the command prints when
/// it reaches that step (several separated by `|`), and the step's name.
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Action {
    /// The command, run in the project folder (or `cwd` under it) by the system shell.
    pub run: String,
    pub cwd: String,
    pub steps: Vec<(String, String)>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Manifest {
    pub name: String,
    /// Lowercase name used in file names and as the program's name ("fuwa-focus").
    pub slug: String,
    /// GitHub "owner/repo", for publishing. Empty: no Publish button.
    pub repo: String,
    pub color: String,
    pub tint: String,
    /// A PNG of the app's icon, shown on its card.
    pub icon: String,
    /// The JSON file whose "version" is the app's version.
    pub version: String,
    /// Every file the version is written in (Set version changes them all).
    pub version_files: Vec<String>,
    pub changelog: String,
    /// Where a build puts a version's files, and which files a release needs. `{version}` and `{slug}` are filled in.
    pub release_dir: String,
    pub release_files: Vec<String>,
    /// Build release (Windows + Android), Build APK, and Update this PC.
    pub build: Action,
    pub apk: Action,
    pub pc: Action,
    /// Update this PC: where the Windows installer ends up after `pc`, and the folder it installs into
    /// (under %LOCALAPPDATA%; it's the app's productName).
    pub installers: String,
    pub install_dir: String,
}

fn steps(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

/// A path from a manifest, only if it stays inside the project folder.
pub fn safe_rel(p: &str) -> bool {
    let path = Path::new(p);
    !p.is_empty()
        && p.len() <= 200
        && !p.contains(':')
        && path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn short(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
}

fn color(s: &str, fallback: &str) -> String {
    let ok = s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if ok { s.to_ascii_lowercase() } else { fallback.to_string() }
}

fn slug_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Manifest {
    /// Fill in everything left out with the standard Fuwa layout, and drop anything that isn't safe to use.
    pub fn with_defaults(mut self, folder_name: &str) -> Self {
        if !slug_ok(&self.slug) {
            let from_folder: String = folder_name.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
            self.slug = if slug_ok(&from_folder) { from_folder } else { "app".into() };
        }
        self.name = short(&self.name, 40);
        if self.name.is_empty() {
            self.name = self.slug.split('-').map(|w| {
                let mut c = w.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }).collect::<Vec<_>>().join(" ");
        }
        let repo_ok = self.repo.len() <= 100
            && self.repo.split('/').count() == 2
            && self.repo.split('/').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)));
        if !repo_ok {
            self.repo.clear();
        }
        self.color = color(&self.color, "#4c7d67");
        self.tint = color(&self.tint, "#dcebe3");
        let path = |v: &mut String, d: &str| {
            if !safe_rel(v) {
                *v = d.to_string();
            }
        };
        path(&mut self.icon, "app/src-tauri/icons/128x128.png");
        path(&mut self.version, "app/package.json");
        path(&mut self.changelog, "CHANGELOG.md");
        path(&mut self.release_dir, "release/{version}");
        path(&mut self.installers, "app/src-tauri/target/release/bundle/nsis");
        self.version_files.retain(|f| safe_rel(f));
        if self.version_files.is_empty() {
            self.version_files = ["app/package.json", "app/package-lock.json", "app/src-tauri/tauri.conf.json", "app/src-tauri/Cargo.toml", "app/src-tauri/Cargo.lock"]
                .map(String::from)
                .to_vec();
        }
        self.release_files.retain(|f| !f.is_empty() && !f.contains(['/', '\\', ':']) && f.len() <= 100);
        if self.release_files.is_empty() {
            self.release_files = vec![
                "{slug}-{version}-setup.exe".into(),
                "{slug}-{version}.apk".into(),
                "SHA256SUMS.txt".into(),
                "SHA256SUMS.txt.minisig".into(),
            ];
        }
        self.install_dir = short(&self.install_dir, 60).replace(['/', '\\', ':'], "");
        if self.install_dir.is_empty() || self.install_dir.starts_with('.') {
            self.install_dir = self.name.clone();
        }
        if self.build.run.is_empty() {
            self.build = Action {
                run: "build-all.bat nopause".into(),
                cwd: String::new(),
                steps: steps(&[("[1/3]", "Packages"), ("[2/3]", "Windows app"), ("[3/3]", "Android app"), ("Done. In release", "Release folder")]),
            };
        }
        if self.apk.run.is_empty() {
            self.apk = Action { run: "build-apk.bat".into(), cwd: String::new(), steps: steps(&[("Installing packages", "Packages"), ("Building", "Android app"), ("Done:", "Signed")]) };
        }
        if self.pc.run.is_empty() {
            self.pc = Action {
                run: "npm install --no-audit --no-fund && npm run tauri build -- --bundles nsis".into(),
                cwd: "app".into(),
                steps: steps(&[("vite", "Interface"), ("Compiling", "Windows app"), ("makensis|bundle\\nsis|Finished 1 bundle", "Installer")]),
            };
        }
        for a in [&mut self.build, &mut self.apk, &mut self.pc] {
            if !a.cwd.is_empty() && !safe_rel(&a.cwd) {
                a.cwd.clear();
            }
            a.steps.truncate(8);
            for (m, l) in a.steps.iter_mut() {
                *m = short(m, 80);
                *l = short(l, 30);
            }
        }
        self
    }

    /// A release file's real name for a version.
    pub fn fill(&self, s: &str, version: &str) -> String {
        s.replace("{slug}", &self.slug).replace("{version}", version)
    }

    pub fn action(&self, which: &str) -> Option<&Action> {
        match which {
            "build" => Some(&self.build),
            "apk" => Some(&self.apk),
            "pc" => Some(&self.pc),
            _ => None,
        }
    }
}

/// A Fuwa app on this computer.
#[derive(Serialize, Clone, Debug)]
pub struct Project {
    /// Its folder (also its id).
    pub dir: PathBuf,
    pub manifest: Manifest,
}

pub fn load(dir: &Path) -> Result<Project, String> {
    let text = std::fs::read_to_string(dir.join(MANIFEST)).map_err(|e| e.to_string())?;
    if text.len() > 64_000 {
        return Err("fuwa-app.json is far too big".into());
    }
    let m: Manifest = serde_json::from_str(&text).map_err(|e| format!("fuwa-app.json isn't right: {e}"))?;
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or("app");
    Ok(Project { dir: dir.to_path_buf(), manifest: m.with_defaults(folder) })
}

/// Every Fuwa app in these folders: the folder itself if it has a manifest, and each folder directly inside it.
/// Each app once, sorted by name.
pub fn scan(roots: &[PathBuf]) -> Vec<Project> {
    let mut out: Vec<Project> = Vec::new();
    let mut add = |dir: &Path| {
        if dir.join(MANIFEST).is_file() {
            if let Ok(p) = load(dir) {
                let key = std::fs::canonicalize(&p.dir).unwrap_or_else(|_| p.dir.clone());
                if !out.iter().any(|q| std::fs::canonicalize(&q.dir).unwrap_or_else(|_| q.dir.clone()) == key) {
                    out.push(p);
                }
            }
        }
    };
    for root in roots {
        add(root);
        if let Ok(entries) = std::fs::read_dir(root) {
            for e in entries.flatten() {
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    add(&e.path());
                }
            }
        }
    }
    out.sort_by(|a, b| a.manifest.name.to_lowercase().cmp(&b.manifest.name.to_lowercase()));
    out
}

/* ---------- the version ---------- */

pub fn valid_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.len() <= 4 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// The value of the first `"version": "…"` in a JSON file.
fn json_version(text: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    v.get("version")?.as_str().map(str::to_string)
}

pub fn read_version(p: &Project) -> String {
    std::fs::read_to_string(p.dir.join(&p.manifest.version)).ok().and_then(|t| json_version(&t)).unwrap_or_default()
}

/// Put `new` in place of the first `count` values of `"version": "…"`, leaving everything else as it was.
fn replace_json_versions(text: &str, new: &str, count: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut done = 0;
    while done < count {
        let Some(i) = rest.find("\"version\"") else { break };
        let after = &rest[i + 9..];
        let Some(colon) = after.find(':') else { break };
        if !after[..colon].trim().is_empty() {
            out.push_str(&rest[..i + 9]);
            rest = after;
            continue;
        }
        let value = &after[colon + 1..];
        let Some(q1) = value.find('"') else { break };
        if !value[..q1].trim().is_empty() {
            out.push_str(&rest[..i + 9]);
            rest = after;
            continue;
        }
        let Some(q2) = value[q1 + 1..].find('"') else { break };
        let start = i + 9 + colon + 1 + q1 + 1;
        out.push_str(&rest[..start]);
        out.push_str(new);
        rest = &rest[start + q2..];
        done += 1;
    }
    out.push_str(rest);
    out
}

/// Cargo.toml: the `version = "…"` of [package]. Cargo.lock: the version of the package named `slug`.
fn replace_cargo_version(text: &str, new: &str, lock_slug: Option<&str>) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out = String::with_capacity(text.len());
    let mut in_target = lock_slug.is_none();
    let mut seen_section = false;
    let mut done = false;
    for line in lines {
        let t = line.trim();
        if let Some(slug) = lock_slug {
            if t == "[[package]]" {
                in_target = false;
            } else if t == format!("name = \"{slug}\"") {
                in_target = true;
            }
        } else if t.starts_with('[') {
            in_target = t == "[package]";
            seen_section = true;
        }
        if !done && in_target && (lock_slug.is_some() || seen_section) && t.starts_with("version") && t.contains('"') {
            let start = line.find('"').unwrap();
            let end = line[start + 1..].find('"').map(|e| start + 1 + e);
            if let Some(end) = end {
                out.push_str(&line[..start + 1]);
                out.push_str(new);
                out.push_str(&line[end..]);
                done = true;
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

/// Set the version in every file that holds it. Line endings and everything else in the files stay as they were.
pub fn set_version(p: &Project, new: &str) -> Result<Vec<String>, String> {
    if !valid_version(new) {
        return Err("A version looks like 1.2.3.".into());
    }
    let mut changed = Vec::new();
    for rel in &p.manifest.version_files {
        let path = p.dir.join(rel);
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let next = match name {
            "package-lock.json" => replace_json_versions(&text, new, 2),
            "Cargo.toml" => replace_cargo_version(&text, new, None),
            "Cargo.lock" => replace_cargo_version(&text, new, Some(&p.manifest.slug)),
            n if n.ends_with(".json") => replace_json_versions(&text, new, 1),
            _ => continue,
        };
        if next != text {
            std::fs::write(&path, next).map_err(|e| format!("{rel}: {e}"))?;
            changed.push(rel.clone());
        }
    }
    Ok(changed)
}

/* ---------- the changelog and the release ---------- */

/// The part of the changelog for one version: under a heading like `## [0.5.0] - 2026-11-26` or
/// `## 0.2.0 (26 November 2026)`, up to the next `## ` heading.
pub fn changelog_section(text: &str, version: &str) -> Option<String> {
    let mut lines = text.lines();
    let mut found = false;
    for line in lines.by_ref() {
        if let Some(h) = line.strip_prefix("## ") {
            let h = h.trim_start().trim_start_matches('[');
            if let Some(rest) = h.strip_prefix(version) {
                if rest.chars().next().is_none_or(|c| !(c.is_ascii_digit() || c == '.')) {
                    found = true;
                    break;
                }
            }
        }
    }
    if !found {
        return None;
    }
    let mut body = Vec::new();
    for line in lines {
        if line.starts_with("## ") || (line.starts_with('[') && line.contains("]: http")) {
            break;
        }
        body.push(line);
    }
    let s = body.join("\n").trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// The release's notes: the changelog section, and the files.
pub fn release_notes(section: &str, files: &[String]) -> String {
    let mut s = section.trim().to_string();
    s.push_str("\n\n### Downloads\n");
    for f in files {
        s.push_str(&format!("- `{f}`\n"));
    }
    s
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ReleaseFile {
    pub name: String,
    pub ready: bool,
    /// When it was built (seconds since 1970), 0 when it isn't there.
    pub built: u64,
}

pub fn modified(path: &Path) -> u64 {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn release_dir(p: &Project, version: &str) -> PathBuf {
    p.dir.join(p.manifest.fill(&p.manifest.release_dir, version))
}

const APK_TEST_KEY_MARKER: &str = "test-key-signing";
const APK_TEST_KEY_LOG: &[u8] = b"No release key found";

/// `build-apk.bat` sets a marker or logs this when the APK is signed with the test key.
pub fn apk_uses_test_signing_key(p: &Project) -> bool {
    let apk = p.dir.join("apk");
    if apk.join(APK_TEST_KEY_MARKER).is_file() {
        return true;
    }
    let log = apk.join("build-log.txt");
    if !log.is_file() {
        return false;
    }
    match std::fs::read(&log) {
        Ok(bytes) => bytes.windows(APK_TEST_KEY_LOG.len()).any(|w| w == APK_TEST_KEY_LOG),
        Err(_) => true,
    }
}

pub fn release_files(p: &Project, version: &str) -> Vec<ReleaseFile> {
    let dir = release_dir(p, version);
    p.manifest
        .release_files
        .iter()
        .map(|f| {
            let name = p.manifest.fill(f, version);
            let built = modified(&dir.join(&name));
            ReleaseFile { name, ready: built > 0, built }
        })
        .collect()
}

/* ---------- progress ---------- */

/// Which step a command has reached, from a line it printed. Never goes back.
pub fn step_after(steps: &[(String, String)], line: &str, current: usize) -> usize {
    let mut at = current;
    for (i, (markers, _)) in steps.iter().enumerate() {
        if i + 1 > at && markers.split('|').any(|m| !m.is_empty() && line.contains(m)) {
            at = i + 1;
        }
    }
    at
}

/* ---------- the icon ---------- */

/// The app's icon as a data: URL for the page (PNG only, at most 1 MB).
pub fn icon_data_url(p: &Project) -> Option<String> {
    let path = p.dir.join(&p.manifest.icon);
    let bytes = std::fs::read(&path).ok()?;
    if bytes.len() > 1 << 20 || !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return None;
    }
    Some(format!("data:image/png;base64,{}", base64(&bytes)))
}

pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

/* ---------- a manifest for a folder that has none ("Add an app") ---------- */

/// A manifest for an app folder in the usual Fuwa shape, from what its files already say.
pub fn guess_manifest(dir: &Path) -> Option<Manifest> {
    let pkg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("app/package.json")).ok()?).ok()?;
    let conf: serde_json::Value = std::fs::read_to_string(dir.join("app/src-tauri/tauri.conf.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let slug = pkg.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let name = conf.get("productName").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or("app");
    let m = Manifest { name, slug, ..Default::default() }.with_defaults(folder);
    Some(Manifest { name: m.name, slug: m.slug, ..Default::default() })
}

/// No console window flashes up for a command started from the app (Windows).
pub fn hide_window(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fuwa-dev-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn app(root: &Path, folder: &str, manifest: &str) -> PathBuf {
        let d = root.join(folder);
        std::fs::create_dir_all(d.join("app/src-tauri")).unwrap();
        std::fs::write(d.join(MANIFEST), manifest).unwrap();
        d
    }

    #[test]
    fn a_short_manifest_gets_the_standard_layout() {
        let m: Manifest = serde_json::from_str(r##"{"name":"Fuwa Focus","slug":"fuwa-focus","repo":"Novuchuu/fuwa-focus","color":"#4C7D67"}"##).unwrap();
        let m = m.with_defaults("fuwa-focus");
        assert_eq!(m.color, "#4c7d67");
        assert_eq!(m.tint, "#dcebe3");
        assert_eq!(m.build.run, "build-all.bat nopause");
        assert_eq!(m.build.steps.len(), 4);
        assert_eq!(m.install_dir, "Fuwa Focus");
        assert_eq!(m.fill(&m.release_files[0], "0.5.0"), "fuwa-focus-0.5.0-setup.exe");
        assert_eq!(m.release_files[3], "SHA256SUMS.txt.minisig");
        assert_eq!(m.fill(&m.release_dir, "0.5.0"), "release/0.5.0");
    }

    #[test]
    fn nothing_from_a_manifest_points_outside_its_folder() {
        let m: Manifest = serde_json::from_str(
            r##"{"slug":"../evil","repo":"a/b/c","color":"red","icon":"../../x.png","versionFiles":["C:/Windows/x.json","app/package.json","../y.json"],"releaseFiles":["../x","ok.apk"],"installDir":"..\\..\\Windows","pc":{"run":"x","cwd":"../.."}}"##,
        )
        .unwrap();
        let m = m.with_defaults("My App");
        assert_eq!(m.slug, "my-app");
        assert_eq!(m.name, "My App");
        assert_eq!(m.repo, "");
        assert_eq!(m.color, "#4c7d67");
        assert_eq!(m.icon, "app/src-tauri/icons/128x128.png");
        assert_eq!(m.version_files, vec!["app/package.json"]);
        assert_eq!(m.release_files, vec!["ok.apk"]);
        assert!(!m.install_dir.contains(['\\', '/']));
        assert_eq!(m.pc.cwd, "");
        assert!(!safe_rel("..") && !safe_rel("/etc") && !safe_rel("a/../../b") && safe_rel("app/src-tauri/Cargo.toml"));
    }

    #[test]
    fn scanning_finds_each_app_once() {
        let root = tmp("scan");
        app(&root, "fuwa-note", r#"{"name":"Fuwa Note","slug":"fuwa-note"}"#);
        app(&root, "fuwa-focus", r#"{"name":"Fuwa Focus","slug":"fuwa-focus"}"#);
        app(&root, "broken", "{ not json");
        std::fs::create_dir_all(root.join("other")).unwrap();
        let found = scan(&[root.clone(), root.join("fuwa-note")]);
        let names: Vec<_> = found.iter().map(|p| p.manifest.name.as_str()).collect();
        assert_eq!(names, vec!["Fuwa Focus", "Fuwa Note"]);
    }

    #[test]
    fn set_version_changes_every_file_and_nothing_else() {
        let root = tmp("ver");
        let d = app(&root, "fuwa-note", r#"{"name":"Fuwa Note","slug":"fuwa-note"}"#);
        let pkg = "{\r\n  \"name\": \"fuwa-note\",\r\n  \"version\": \"0.2.0\",\r\n  \"dependencies\": { \"x\": { \"version\": \"9.9.9\" } }\r\n}\r\n";
        std::fs::write(d.join("app/package.json"), pkg).unwrap();
        std::fs::write(d.join("app/package-lock.json"), "{\n  \"name\": \"fuwa-note\",\n  \"version\": \"0.2.0\",\n  \"packages\": {\n    \"\": {\n      \"name\": \"fuwa-note\",\n      \"version\": \"0.2.0\"\n    },\n    \"node_modules/x\": {\n      \"version\": \"1.0.0\"\n    }\n  }\n}\n").unwrap();
        std::fs::write(d.join("app/src-tauri/tauri.conf.json"), "{\n  \"productName\": \"Fuwa Note\",\n  \"version\": \"0.2.0\"\n}\n").unwrap();
        std::fs::write(d.join("app/src-tauri/Cargo.toml"), "[package]\nname = \"fuwa-note\"\nversion = \"0.2.0\"\n\n[dependencies]\ntauri = { version = \"2\" }\n").unwrap();
        std::fs::write(d.join("app/src-tauri/Cargo.lock"), "[[package]]\nname = \"foo\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"fuwa-note\"\nversion = \"0.2.0\"\ndependencies = []\n").unwrap();
        let p = load(&d).unwrap();
        assert_eq!(read_version(&p), "0.2.0");
        assert!(set_version(&p, "0.3.0; rm").is_err());
        let changed = set_version(&p, "0.3.0").unwrap();
        assert_eq!(changed.len(), 5);
        assert_eq!(read_version(&p), "0.3.0");
        let pkg2 = std::fs::read_to_string(d.join("app/package.json")).unwrap();
        assert_eq!(pkg2, pkg.replace("\"version\": \"0.2.0\"", "\"version\": \"0.3.0\""), "line endings and the dependency's version stay");
        let lock = std::fs::read_to_string(d.join("app/package-lock.json")).unwrap();
        assert_eq!(lock.matches("0.3.0").count(), 2);
        assert!(lock.contains("\"version\": \"1.0.0\""));
        let toml = std::fs::read_to_string(d.join("app/src-tauri/Cargo.toml")).unwrap();
        assert!(toml.contains("version = \"0.3.0\"") && toml.contains("tauri = { version = \"2\" }"));
        let cl = std::fs::read_to_string(d.join("app/src-tauri/Cargo.lock")).unwrap();
        assert!(cl.contains("name = \"foo\"\nversion = \"1.0.0\"") && cl.contains("name = \"fuwa-note\"\nversion = \"0.3.0\""));
        assert!(set_version(&p, "0.3.0").unwrap().is_empty(), "nothing to change the second time");
    }

    #[test]
    fn the_changelog_section_for_a_version() {
        let focus = "# Changelog\n\n## [Unreleased]\n\n## [0.5.0] - 2026-11-26\n\n### Fixed\n- Cursor.\n\n## [0.4.2] - 2026-11-24\n- Old.\n\n[0.5.0]: https://x\n";
        assert_eq!(changelog_section(focus, "0.5.0").unwrap(), "### Fixed\n- Cursor.");
        assert_eq!(changelog_section(focus, "0.4.2").unwrap(), "- Old.");
        assert!(changelog_section(focus, "0.5").is_none());
        let note = "# Changelog\n\n## 0.2.0 (26 November 2026)\n\n- Select all.\n\n## 0.1.0 (25 November 2026)\n\n- First.\n";
        assert_eq!(changelog_section(note, "0.2.0").unwrap(), "- Select all.");
        assert!(changelog_section(note, "0.2.1").is_none());
        assert!(changelog_section("## 0.20.0\n- x", "0.2.0").is_none());
        let notes = release_notes("- Select all.", &["a.apk".into(), "SHA256SUMS.txt".into()]);
        assert_eq!(notes, "- Select all.\n\n### Downloads\n- `a.apk`\n- `SHA256SUMS.txt`\n");
    }

    #[test]
    fn apk_test_key_is_detected_from_the_build_log() {
        let root = tmp("apkkey");
        let d = app(&root, "fuwa-note", r#"{"slug":"fuwa-note"}"#);
        std::fs::create_dir_all(d.join("apk")).unwrap();
        std::fs::write(d.join("apk/build-log.txt"), "No release key found, signing with the test key.\n").unwrap();
        let p = load(&d).unwrap();
        assert!(apk_uses_test_signing_key(&p));
        std::fs::write(d.join("apk/build-log.txt"), "Done.\n").unwrap();
        assert!(!apk_uses_test_signing_key(&p));
        std::fs::write(d.join("apk/test-key-signing"), "test\n").unwrap();
        assert!(apk_uses_test_signing_key(&p));
        let bad = b"before\xffNo release key found suffix";
        std::fs::write(d.join("apk/build-log.txt"), bad).unwrap();
        let _ = std::fs::remove_file(d.join("apk/test-key-signing"));
        assert!(apk_uses_test_signing_key(&p));
    }

    #[test]
    fn release_files_and_progress() {
        let root = tmp("rel");
        let d = app(&root, "fuwa-note", r#"{"slug":"fuwa-note"}"#);
        std::fs::create_dir_all(d.join("release/0.2.0")).unwrap();
        std::fs::write(d.join("release/0.2.0/fuwa-note-0.2.0.apk"), "x").unwrap();
        let p = load(&d).unwrap();
        let files = release_files(&p, "0.2.0");
        assert_eq!(
            files.iter().map(|f| (f.name.as_str(), f.ready)).collect::<Vec<_>>(),
            vec![
                ("fuwa-note-0.2.0-setup.exe", false),
                ("fuwa-note-0.2.0.apk", true),
                ("SHA256SUMS.txt", false),
                ("SHA256SUMS.txt.minisig", false),
            ]
        );
        let s = &p.manifest.build.steps;
        assert_eq!(step_after(s, "  [1/3] Packages", 0), 1);
        assert_eq!(step_after(s, "   Compiling serde", 1), 1);
        assert_eq!(step_after(s, "  [3/3] Android APK", 1), 3);
        assert_eq!(step_after(s, "  [1/3] Packages", 3), 3, "never goes back");
        assert_eq!(step_after(&p.manifest.pc.steps, "Running makensis.exe", 2), 3);
    }

    #[test]
    fn icons_and_guessed_manifests() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        let root = tmp("guess");
        let d = root.join("fuwa-zen");
        std::fs::create_dir_all(d.join("app/src-tauri/icons")).unwrap();
        std::fs::write(d.join("app/package.json"), r#"{"name":"fuwa-zen","version":"0.1.0"}"#).unwrap();
        std::fs::write(d.join("app/src-tauri/tauri.conf.json"), r#"{"productName":"Fuwa Focus Zen"}"#).unwrap();
        let m = guess_manifest(&d).unwrap();
        assert_eq!((m.name.as_str(), m.slug.as_str()), ("Fuwa Focus Zen", "fuwa-zen"));
        std::fs::write(d.join(MANIFEST), serde_json::to_string(&m).unwrap()).unwrap();
        let p = load(&d).unwrap();
        assert_eq!(p.manifest.install_dir, "Fuwa Focus Zen");
        assert!(icon_data_url(&p).is_none(), "no icon file yet");
        std::fs::write(d.join("app/src-tauri/icons/128x128.png"), [0x89, b'P', b'N', b'G', 1, 2]).unwrap();
        assert!(icon_data_url(&p).unwrap().starts_with("data:image/png;base64,iVBORw"));
        assert!(guess_manifest(&root.join("nothing")).is_none());
    }
}
