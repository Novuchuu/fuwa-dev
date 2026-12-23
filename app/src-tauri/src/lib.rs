//! Fuwa Dev: one place to build, update and release every Fuwa app on this PC.
//!
//! projects.rs finds the apps (any folder with a fuwa-app.json) and reads their version, changelog and release
//! files; runner.rs runs their builds and shows the output as it comes. This file is what the page can call.
//! Which folders are looked in: Documents (where Fuwa Focus and Fuwa Note live) plus any added with "Add an app",
//! kept in folders.json in Fuwa Dev's own data folder.

use serde::Serialize;
use std::path::PathBuf;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;

mod git;
mod projects;
mod release_sig;
mod runner;

use projects::Project;

fn data_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("fuwa-dev"))
}

/// The folders added with "Add an app" (each an app folder, or a folder of apps).
fn added(app: &tauri::AppHandle) -> Vec<PathBuf> {
    std::fs::read(data_dir(app).join("folders.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<PathBuf>>(&b).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.is_absolute())
        .take(50)
        .collect()
}

fn roots(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let mut r = Vec::new();
    if let Ok(docs) = app.path().document_dir() {
        r.push(docs);
    }
    r.extend(added(app));
    r
}

fn find(app: &tauri::AppHandle, id: &str) -> Result<Project, String> {
    projects::scan(&roots(app)).into_iter().find(|p| p.dir.to_string_lossy() == id).ok_or_else(|| "That app isn't here any more.".to_string())
}

#[derive(Serialize)]
struct AppInfo {
    id: String,
    name: String,
    slug: String,
    color: String,
    tint: String,
    icon: Option<String>,
    version: String,
    repo: String,
    git: git::GitState,
    /// Folders next to it that it builds with (fuwa-core), and how each compares with GitHub.
    shared: Vec<git::Shared>,
    files: Vec<projects::ReleaseFile>,
    /// When this version's release files were last built (seconds since 1970), 0 if not yet.
    built: u64,
    /// What's running now ('' when nothing).
    running: String,
    /// How long each action usually takes here (seconds), for "about 4 min left".
    usual: std::collections::HashMap<String, u64>,
    /// The step names of each action, for the progress line.
    steps: std::collections::HashMap<String, Vec<String>>,
    recent: Vec<runner::Run>,
}

fn info(app: &tauri::AppHandle, p: &Project, all: &[runner::Run]) -> AppInfo {
    let id = p.dir.to_string_lossy().into_owned();
    let version = projects::read_version(p);
    let files = projects::release_files(p, &version);
    let built = files.iter().map(|f| f.built).max().unwrap_or(0);
    let actions = ["build", "apk", "pc", "publish", "pull"];
    let usual = actions.iter().map(|a| (a.to_string(), runner::usual_secs(all, &id, a))).collect();
    let mut steps: std::collections::HashMap<String, Vec<String>> =
        ["build", "apk", "pc"].iter().map(|a| (a.to_string(), p.manifest.action(a).map(|x| x.steps.iter().map(|s| s.1.clone()).collect()).unwrap_or_default())).collect();
    if let Some(pc) = steps.get_mut("pc") {
        pc.push("Installing".into());
    }
    let shared = git::shared(p);
    if !shared.is_empty() {
        // Builds bring fuwa-core up to date first (runner::build_with_shared): that's their first step.
        let names = shared.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ");
        for a in ["build", "apk", "pc"] {
            if let Some(list) = steps.get_mut(a) {
                list.insert(0, names.chars().take(30).collect());
            }
        }
    }
    steps.insert("publish".into(), vec!["Published".into()]);
    steps.insert("pull".into(), vec!["Checking GitHub".into(), "Getting the latest".into()]);
    let recent = all.iter().rev().filter(|r| r.app == id).take(6).cloned().collect();
    let _ = app;
    AppInfo {
        name: p.manifest.name.clone(),
        slug: p.manifest.slug.clone(),
        color: p.manifest.color.clone(),
        tint: p.manifest.tint.clone(),
        icon: projects::icon_data_url(p),
        repo: p.manifest.repo.clone(),
        git: {
            git::look_soon(&p.dir, false);
            git::state(&p.dir)
        },
        running: runner::busy(&id).unwrap_or_default(),
        shared,
        version,
        files,
        built,
        usual,
        steps,
        recent,
        id,
    }
}

/// Every Fuwa app on this PC, with where each stands.
#[tauri::command(async)]
fn apps(app: tauri::AppHandle) -> Vec<AppInfo> {
    let all = runner::history(&app);
    projects::scan(&roots(&app)).iter().map(|p| info(&app, p, &all)).collect()
}

/// Build release ("build"), Build APK ("apk"), Update this PC ("pc") or Get latest ("pull").
#[tauri::command(async)]
fn run(app: tauri::AppHandle, id: String, action: String) -> Result<(), String> {
    let p = find(&app, &id)?;
    runner::run_action(&app, &p, &action)
}

#[tauri::command]
fn stop(id: String) -> bool {
    runner::stop(&id)
}

/// Set the version everywhere it's written. Returns the files changed.
#[tauri::command(async)]
fn set_version(app: tauri::AppHandle, id: String, version: String) -> Result<Vec<String>, String> {
    let p = find(&app, &id)?;
    if runner::busy(&id).is_some() {
        return Err("Wait for the build to finish first.".into());
    }
    projects::set_version(&p, version.trim())
}

#[tauri::command(async)]
fn publish_plan(app: tauri::AppHandle, id: String) -> Result<runner::PublishPlan, String> {
    Ok(runner::publish_plan(&find(&app, &id)?))
}

#[tauri::command(async)]
fn publish(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let p = find(&app, &id)?;
    runner::publish(&app, &p)
}

/// The output of the last run of an action, for "Last log".
#[tauri::command(async)]
fn last_log(app: tauri::AppHandle, id: String, action: String) -> Result<String, String> {
    let p = find(&app, &id)?;
    if !["build", "apk", "pc", "publish", "pull"].contains(&action.as_str()) {
        return Err("No such log.".into());
    }
    let text = std::fs::read(runner::log_path(&app, &p, &action)).map_err(|_| "No log yet.".to_string())?;
    let text = String::from_utf8_lossy(&text);
    /* The end is what matters, and the page doesn't need megabytes. */
    let start = text.len().saturating_sub(200_000);
    let start = (start..text.len()).find(|i| text.is_char_boundary(*i)).unwrap_or(0);
    Ok(text[start..].to_string())
}

/// Open the app's folder, its changelog, this version's release folder, or a log, in Windows' own way.
#[tauri::command(async)]
fn open(app: tauri::AppHandle, id: String, what: String) -> Result<(), String> {
    let p = find(&app, &id)?;
    let target = match what.as_str() {
        "folder" => p.dir.clone(),
        "changelog" => p.dir.join(&p.manifest.changelog),
        "release" => {
            let d = projects::release_dir(&p, &projects::read_version(&p));
            if d.is_dir() { d } else { p.dir.clone() }
        }
        a @ ("build" | "apk" | "pc" | "publish" | "pull") => runner::log_path(&app, &p, a),
        _ => return Err("Nothing to open.".into()),
    };
    if !target.exists() {
        return Err("It isn't there yet.".into());
    }
    #[cfg(windows)]
    let mut cmd = std::process::Command::new("explorer.exe");
    #[cfg(not(windows))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(&target);
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// "Add an app": pick its folder (or a folder of apps). A folder in the usual Fuwa shape with no fuwa-app.json gets
/// one, made from what its files say. Returns the app's name, or "" when nothing new was found.
#[tauri::command(async)]
fn add_app(app: tauri::AppHandle) -> Result<String, String> {
    let Some(picked) = app.dialog().file().set_title("The app's folder").blocking_pick_folder() else {
        return Ok(String::new());
    };
    let dir = picked.into_path().map_err(|e| e.to_string())?;
    if !dir.join(projects::MANIFEST).is_file() {
        if let Some(m) = projects::guess_manifest(&dir) {
            let text = serde_json::to_string_pretty(&serde_json::json!({ "name": m.name, "slug": m.slug, "repo": "", "color": "#4c7d67", "tint": "#dcebe3" }))
                .map_err(|e| e.to_string())?;
            std::fs::write(dir.join(projects::MANIFEST), text + "\n").map_err(|e| e.to_string())?;
        }
    }
    let found = projects::scan(&[dir.clone()]);
    if found.is_empty() {
        return Err("No Fuwa app there: it needs an app folder with package.json, or a fuwa-app.json.".into());
    }
    let mut list = added(&app);
    if !list.contains(&dir) {
        list.push(dir);
        let d = data_dir(&app);
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        std::fs::write(d.join("folders.json"), serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    Ok(found[0].manifest.name.clone())
}

/// Look at GitHub now for every app (the page's "Check GitHub").
#[tauri::command(async)]
fn look_now(app: tauri::AppHandle) {
    for p in projects::scan(&roots(&app)) {
        git::look_soon(&p.dir, true);
    }
}

/// Open a window that installs the GitHub CLI ("install") or signs it in ("signin").
#[tauri::command(async)]
fn gh_setup(what: String) -> Result<(), String> {
    git::gh_setup(&what)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run_app() {
    tauri::Builder::default()
        // One copy at a time: a second start brings the open window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![apps, run, stop, set_version, publish_plan, publish, last_log, open, add_app, look_now, gh_setup])
        .run(tauri::generate_context!())
        .expect("error while running Fuwa Dev");
}
