//! Starts the speech engine on this computer (`server/stt_server.py`: Moonshine, or Parakeet Ultra when it is chosen, up to
//! about 750 MB) and stops it again.
//!
//! While commands are read by it (no key, privacy mode, or the cloud refuses) it stays: starting it takes 2.7 to 5 s, and
//! every command after a quiet minute paid for that (docs/changes/306). When it only helped out for a cloud engine it is
//! stopped after 60 s without a request.

use std::io::BufRead;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static STT_CHILD: Mutex<Option<Child>> = Mutex::new(None);
static STT_RUNNING: AtomicBool = AtomicBool::new(false);
/// Guard against concurrent ensure_stt_running calls â€” set to true atomically
/// before spawning, so a second caller sees it and returns immediately.
static STT_STARTING: AtomicBool = AtomicBool::new(false);
static LAST_REQUEST: Mutex<Option<Instant>> = Mutex::new(None);
/// The model that the running engine was started with.
static STARTED_WITH: Mutex<String> = Mutex::new(String::new());

/// Only for an engine that commands do not use.
const STT_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const STT_PORT: u16 = 39217;

/// Get the STT server script path.
pub(crate) fn stt_script_path() -> Option<std::path::PathBuf> {
    // Try several locations relative to the executable and project root
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    // Each candidate is built independently: an app installed in a shallow folder (for example
    // C:\NEXUS-Dev) has no great-grandparent directory, and the old `?` chain returned None for
    // the whole function before the production location was ever tried.
    let up = |n: usize| -> Option<std::path::PathBuf> {
        let mut p = exe_dir.as_path();
        for _ in 0..n {
            p = p.parent()?;
        }
        Some(p.to_path_buf())
    };
    let candidates: Vec<std::path::PathBuf> = [
        // Development: src-tauri/target/release/../../../server/stt_server.py (project root)
        up(3).map(|p| p.join("server").join("stt_server.py")),
        // Fallback: the project root is src-tauri itself
        up(2).map(|p| p.join("server").join("stt_server.py")),
        // Production: <app_dir>/resources/server/stt_server.py
        Some(exe_dir.join("resources").join("server").join("stt_server.py")),
    ]
    .into_iter()
    .flatten()
    .collect();

    candidates.into_iter().find(|path| path.exists())
}

/// Check if the STT server is already running (external or our child).
/// Uses a raw TCP connection to avoid tokio runtime dependency Î“Ã‡Ã¶ this
/// function is called from non-tokio threads (wake-word thread, hotkey handler).
pub(crate) fn is_stt_responsive() -> bool {
    // Use a simple TCP connection + HTTP GET instead of reqwest, which
    // requires a tokio runtime that may not be available on the calling thread.
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let addr = format!("127.0.0.1:{STT_PORT}");
    let timeout = Duration::from_millis(500);

    let stream_result = TcpStream::connect_timeout(
        &addr.parse().unwrap_or_else(|_| "127.0.0.1:39217".parse().unwrap()),
        timeout,
    );

    match stream_result {
        Ok(mut stream) => {
            stream.set_read_timeout(Some(timeout)).ok();
            stream.set_write_timeout(Some(timeout)).ok();
            let request = "GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
            if stream.write_all(request.as_bytes()).is_err() {
                return false;
            }
            let mut response = Vec::new();
            if stream.read_to_end(&mut response).is_err() {
                return false;
            }
            let response_str = String::from_utf8_lossy(&response);
            // Check for HTTP 200
            response_str.contains("200 OK") || response_str.contains("\"ok\":true")
        }
        Err(_) => false,
    }
}

/// Environment for the local STT child process. Moonshine language is locked
/// here rather than inherited from the operator shell: English-only operation
/// must not depend on ambient process configuration.
pub(crate) fn stt_child_env() -> Vec<(String, String)> {
    let folder = crate::stt_model::speech_models_dir().map(|d| ("NEXUS_SPEECH_MODELS".to_string(), d.to_string_lossy().to_string()));
    let mut env = vec![
        ("MOONSHINE_MODEL".to_string(), read_moonshine_model()),
        ("MOONSHINE_LANG".to_string(), "en".to_string()),
        // The engine starts one thread per core by default, and they slow each other down: a short command took 1.9 s on
        // 16 cores and 0.4 s on one, with the same words (docs/changes/286).
        ("MOONSHINE_ORT_SINGLE_THREAD".to_string(), "1".to_string()),
    ];
    env.extend(folder);
    env
}

/// The model to start now: the chosen one, or Moonshine as long as Parakeet Ultra is not on the disk. Then the 390 MB never
/// stand between the owner and a command.
fn model_to_start() -> String {
    let chosen = read_moonshine_model();
    if chosen == ULTRA_MODEL && !crate::stt_model::can_start(ULTRA_MODEL) {
        return DEFAULT_MOONSHINE_MODEL.to_string();
    }
    chosen
}

/// Where a build made in a checkout looks for its Python, in order: the path it was built with, then the `.venv` of the
/// checkout that the speech server is started from. A contributor copy only ever uses the first. Pure.
fn managed_pythons(baked: Option<&str>, script: Option<&std::path::Path>, contributor: bool) -> Vec<std::path::PathBuf> {
    let mut places: Vec<std::path::PathBuf> = baked.map(std::path::PathBuf::from).into_iter().collect();
    if !contributor {
        // <checkout>/server/stt_server.py
        if let Some(root) = script.and_then(|s| s.parent()).and_then(|server| server.parent()) {
            let venv = root.join(".venv");
            let exe = if cfg!(windows) { venv.join("Scripts").join("python.exe") } else { venv.join("bin").join("python") };
            if !places.contains(&exe) {
                places.push(exe);
            }
        }
    }
    places
}

fn is_python_312(path: &std::path::Path) -> bool {
    path.is_file()
        && crate::no_window::command(path)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim().starts_with("Python 3.12."))
}

/// Can the local speech engine be started on this computer? `Err` says what is missing. Starts nothing.
pub(crate) fn local_engine_check() -> Result<(), String> {
    if stt_script_path().is_none() {
        return Err("its program file stt_server.py is missing".to_string());
    }
    find_python().map(|_| ()).ok_or_else(|| "no usable Python was found for it".to_string())
}

/// Find a working Python interpreter.
///
/// Search order:
/// 1. `python`, `python3`, `py` on PATH (fast, works if PATH is updated)
/// 2. Windows registry: HKCU/HKLM PythonCore\3.13, 3.12, 3.11, 3.10
/// 3. Common per-user and system install locations
///
/// A build made in a checkout remembers that checkout's `.venv` as a fixed path. That folder can be moved or deleted (the
/// build folder was, on 2026-12-24: NEXUS then heard nothing for two days), so the path is only the first place to look.
pub fn find_python() -> Option<String> {
    let baked = option_env!("NEXUS_MANAGED_PYTHON");
    if cfg!(feature = "contributor") || baked.is_some() {
        let places = managed_pythons(baked, stt_script_path().as_deref(), cfg!(feature = "contributor"));
        if let Some(found) = places.iter().find(|p| is_python_312(p)) {
            if Some(found.as_path()) != baked.map(std::path::Path::new) {
                tracing::warn!("lazy_stt: the Python this build was made with is gone ({}), using {}", baked.unwrap_or("none"), found.display());
            }
            return Some(found.to_string_lossy().to_string());
        }
        // Contributor binaries must never silently adopt a personal/system interpreter.
        if cfg!(feature = "contributor") {
            return None;
        }
        tracing::warn!("lazy_stt: no project Python found (looked at {places:?}), trying the installed ones");
    }
    // 1. Try PATH-based commands â€” verify each actually works
    for cmd in &["python", "python3", "py"] {
        if let Ok(output) = crate::no_window::command(cmd).arg("--version").output() {
            if output.status.success() {
                return Some(cmd.to_string());
            }
        }
    }

    // 2. Check Windows registry for Python install paths
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;
        let hives = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE];
        for &hive in &hives {
            for ver in &["3.13", "3.12", "3.11", "3.10"] {
                let key_path = format!("SOFTWARE\\Python\\PythonCore\\{}\\InstallPath", ver);
                if let Ok(key) = RegKey::predef(hive).open_subkey(&key_path) {
                    if let Ok(install_dir) = key.get_value::<String, _>("") {
                        let exe = std::path::Path::new(&install_dir).join("python.exe");
                        if exe.exists() {
                            tracing::info!("lazy_stt: found Python {} via registry: {}", ver, exe.display());
                            return Some(exe.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }
    }

    // 3. Check common per-user and system install locations
    #[cfg(windows)]
    {
        let mut candidates = Vec::new();
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            for ver in &["Python313", "Python312", "Python311", "Python310"] {
                candidates.push(std::path::Path::new(&local_appdata).join("Programs").join("Python").join(ver).join("python.exe"));
            }
        }
        if let Ok(prog_files) = std::env::var("ProgramFiles") {
            for ver in &["Python313", "Python312", "Python311", "Python310"] {
                candidates.push(std::path::Path::new(&prog_files).join("Python").join(ver).join("python.exe"));
            }
        }
        for ver in &["Python313", "Python312", "Python311", "Python310"] {
            candidates.push(std::path::PathBuf::from(format!(r"C:\{}\python.exe", ver)));
        }

        for path in candidates {
            if path.exists() {
                if let Ok(output) = crate::no_window::command(&path).arg("--version").output() {
                    if output.status.success() {
                        tracing::info!("lazy_stt: found Python at {}", path.display());
                        return Some(path.to_string_lossy().to_string());
                    }
                }
            }
        }
    }

    None
}

/// Start the STT server if it's not already running.
/// Called when the wake word fires or when a transcription is needed.
pub fn ensure_stt_running() {
    let _ = start_stt(); // logged there; a caller that needs the engine uses `start_stt` itself
}

/// The engine stopped by itself (a crash, a missing package): forget it, so the next start is a real one. Before this it
/// counted as "running" for the rest of the session and every command waited for a program that was not there.
fn forget_dead_child() {
    let mut child = STT_CHILD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(Ok(Some(status))) = child.as_mut().map(|c| c.try_wait()) {
        tracing::error!("lazy_stt: the local speech engine stopped by itself ({status})");
        *child = None;
        STT_RUNNING.store(false, Ordering::Relaxed);
    }
}

/// Neither running nor being started: waiting for it is pointless.
pub(crate) fn engine_is_down() -> bool {
    forget_dead_child();
    !STT_RUNNING.load(Ordering::Relaxed) && !STT_STARTING.load(Ordering::SeqCst)
}

/// An engine that NEXUS did not start itself no longer answers: the next command starts its own.
pub(crate) fn forget_silent_external() {
    if STT_CHILD.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        STT_RUNNING.store(false, Ordering::Relaxed);
    }
}

/// Start the local engine if it is not running. `Err` = it cannot start, and why. `Ok` = it runs or is on its way.
/// Uses STT_STARTING as a compare-and-swap guard to prevent two concurrent
/// callers from both spawning a child process.
pub(crate) fn start_stt() -> Result<(), String> {
    forget_dead_child();
    // Already running?
    if STT_RUNNING.load(Ordering::Relaxed) {
        return Ok(());
    }

    // Atomically claim the "starting" slot â€” prevents concurrent spawns
    if STT_STARTING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        tracing::debug!("lazy_stt: another thread is already starting STT, skipping");
        return Ok(());
    }

    // Check if an external STT server is already running (e.g. started by run.ps1)
    if is_stt_responsive() {
        STT_RUNNING.store(true, Ordering::Relaxed);
        STT_STARTING.store(false, Ordering::SeqCst);
        tracing::info!("lazy_stt: external STT server already running on port {STT_PORT}");
        return Ok(());
    }

    // Find the script
    let script = match stt_script_path() {
        Some(p) => p,
        None => {
            STT_STARTING.store(false, Ordering::SeqCst);
            tracing::warn!("lazy_stt: stt_server.py not found â€” skipping (external server may be used)");
            return Err("its program file stt_server.py is missing".to_string());
        }
    };

    tracing::info!("lazy_stt: starting STT server ({})", script.display());

    let python_cmd = match find_python() {
        Some(cmd) => cmd,
        None => {
            STT_STARTING.store(false, Ordering::SeqCst);
            tracing::error!(
                "lazy_stt: no Python interpreter found. Install Python 3.12+ and run: \
                 pip install moonshine-voice fastapi uvicorn python-multipart"
            );
            return Err("no usable Python was found for it".to_string());
        }
    };

    let model = model_to_start();
    let child = crate::no_window::command(&python_cmd)
        .arg(&script)
        .envs(stt_child_env())
        .env("MOONSHINE_MODEL", &model)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn();

    match child {
        Ok(mut c) => {
            let pid = c.id();
            // Drain the child's stderr on a dedicated thread: the pipe is
            // otherwise never read (Moonshine/uvicorn tracebacks lost) and
            // a filled 64KB pipe can block the child mid-transcription with
            // zero log evidence. Lines surface as [STT-PY] in the unified
            // console; traceback/error lines escalate to warn.
            if let Some(stderr) = c.stderr.take() {
                std::thread::Builder::new()
                    .name("stt-stderr-drain".into())
                    .spawn(move || {
                        for line in std::io::BufReader::new(stderr).lines().map_while(Result::ok) {
                            let msg = format!("[STT-PY] {line}");
                            let low = line.to_lowercase();
                            if low.contains("traceback")
                                || low.contains("error")
                                || low.contains("exception")
                                || low.contains("warn")
                            {
                                tracing::warn!("{msg}");
                            } else {
                                tracing::info!("{msg}");
                            }
                        }
                    })
                    .ok();
            }
            *STT_CHILD.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
            *STARTED_WITH.lock().unwrap_or_else(|e| e.into_inner()) = model;
            STT_RUNNING.store(true, Ordering::Relaxed);
            STT_STARTING.store(false, Ordering::SeqCst);
            *LAST_REQUEST.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            tracing::info!("lazy_stt: STT server started (PID {pid})");

            // Wait for it to be ready (up to 15 seconds)
            std::thread::spawn(move || {
                for _ in 0..30 {
                    std::thread::sleep(Duration::from_millis(500));
                    if is_stt_responsive() {
                        tracing::info!("lazy_stt: STT server is ready");
                        return;
                    }
                }
                tracing::warn!("lazy_stt: STT server did not become ready in 15s");
            });
            Ok(())
        }
        Err(e) => {
            STT_STARTING.store(false, Ordering::SeqCst);
            tracing::error!("lazy_stt: failed to start STT server: {e}");
            Err(format!("it could not be started ({e})"))
        }
    }
}

/// Mark that a transcription request was just made (resets the idle timer).
pub fn mark_stt_request() {
    *LAST_REQUEST.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}

/// Stop it now? Never while commands are read by it: the next one would wait 2.7 to 5 s for the model. Nor during a Ghost
/// session, whose pauses are long, nor while Groq refuses the wake check: every "Nexus" then runs on this engine, and
/// each paid a cold start of about 4.5 s and timed out (2026-12-17 00:46-00:51). Pure.
fn idle_kill_due(idle: Duration, for_commands: bool, ghost_session_active: bool, cloud_limited: bool) -> bool {
    !for_commands && !ghost_session_active && !cloud_limited && idle > STT_IDLE_TIMEOUT
}

/// Another model was chosen, or the chosen one is downloaded now: the running engine is the wrong one. Only between commands.
fn restart_due(idle: Duration, started_with: &str, wanted: &str) -> bool {
    idle > Duration::from_secs(8) && started_with != wanted
}

fn stop_child() -> bool {
    let child = STT_CHILD.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some(mut child) = child else { return false };
    let _ = child.kill();
    let _ = child.wait();
    STT_RUNNING.store(false, Ordering::Relaxed);
    true
}

/// Stop an engine that is no longer needed, or start the one that was chosen instead. Called every 10 s from a thread of its
/// own.
fn check_stt_idle<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if !STT_RUNNING.load(Ordering::Relaxed) {
        return;
    }
    let Some(idle) = LAST_REQUEST.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed()) else { return };
    let started_with = STARTED_WITH.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if !started_with.is_empty() && !crate::ghost::session_active() && restart_due(idle, &started_with, &model_to_start()) {
        if stop_child() && crate::stt::reads_locally(app) {
            tracing::info!("lazy_stt: another speech model was chosen, starting it");
            ensure_stt_running();
        }
        return;
    }
    // the settings are only read once it has been quiet long enough
    if idle <= STT_IDLE_TIMEOUT
        || !idle_kill_due(idle, crate::stt::reads_locally(app), crate::ghost::session_active(), crate::stt::cloud_stt_limited())
    {
        return;
    }
    tracing::info!("lazy_stt: commands use another engine and this one was idle for {} s, stopping it", idle.as_secs());
    stop_child();
    STT_RUNNING.store(false, Ordering::Relaxed);
    *LAST_REQUEST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The thread that calls [`check_stt_idle`].
pub fn start_idle_monitor<R: tauri::Runtime>(app: tauri::AppHandle<R>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(10));
        check_stt_idle(&app);
    });
}

/// Pre-warm the local STT server shortly after boot so the first voice
/// command has zero cold-start delay (cold model load is 10-15s).
///
/// Only spawns when cloud STT won't be used (no Groq key or localSttOnly),
/// mirroring the wake-word path's decision in wakeword_oww.rs â€” Groq users
/// pay no RAM. Runs on a background thread; never blocks startup or paint.
/// `on_unusable` is called when the local engine is the one commands need and it cannot start.
pub fn spawn_prewarm(app_data_dir: std::path::PathBuf, on_unusable: impl FnOnce(String) + Send + 'static) {
    std::thread::Builder::new()
        .name("stt-prewarm".into())
        .spawn(move || {
            // Let boot settle (wake engine + first paint win the race).
            std::thread::sleep(Duration::from_secs(20));
            let groq_vault = crate::auth_vault::get_api_key("groq").unwrap_or_default();
            let settings_path = app_data_dir.join("settings.json");
            let (groq_key, local_only) = match std::fs::read_to_string(&settings_path) {
                Ok(content) => {
                    let json: serde_json::Value =
                        serde_json::from_str(&content).unwrap_or_default();
                    let key = if !groq_vault.is_empty() {
                        groq_vault
                    } else {
                        json.get("groqApiKey")
                            .or_else(|| json.get("groq_api_key"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string()
                    };
                    let local = crate::commands::local_stt_only_from_json(&json);
                    (key, local)
                }
                Err(_) => (groq_vault, crate::commands::DEFAULT_LOCAL_STT_ONLY),
            };
            // while Groq refuses, the local engine is what the first command will use
            let refused = [crate::stt_groq::GROQ_COMMAND_MODEL, crate::stt_groq::GROQ_MODEL_TURBO]
                .iter()
                .any(|m| crate::cloud_refusals::refused(crate::cloud_refusals::GROQ, m));
            if groq_key.is_empty() || local_only || refused {
                tracing::info!(
                    "lazy_stt: pre-warming local STT server for zero-delay first command"
                );
                if let Err(why) = start_stt() {
                    // This is the only engine the owner has right now: say so at once, not at the first lost command.
                    on_unusable(why);
                }
            } else {
                tracing::info!(
                    "lazy_stt: Groq cloud STT configured, skipping pre-warm (saves RAM)"
                );
            }
        })
        .ok();
}

/// Default local STT model: medium, about 720 MB in memory (measured 2026-12-23 on Linux; small: about 430 MB). It is what
/// every installation has always run: until 2026-12-23 the server ignored the size in the setting and loaded medium.
pub const DEFAULT_MOONSHINE_MODEL: &str = "medium_streaming";

/// Parakeet Ultra: hears clearly better than Moonshine for the same memory (docs/changes/306). Chosen in the Command Hub.
pub(crate) const ULTRA_MODEL: &str = "parakeet_ultra";

/// The model that a setting means. The old default "small_streaming" is in most settings files although nobody chose it,
/// and medium ran under that name; it stays medium, or an update would change the engine and download another model
/// unasked. Small is chosen with the new value "small". Pure.
fn moonshine_arch(setting: &str) -> &'static str {
    match setting.trim() {
        "small" => "small_streaming",
        "tiny_streaming" => "tiny_streaming",
        ULTRA_MODEL => ULTRA_MODEL,
        _ => DEFAULT_MOONSHINE_MODEL,
    }
}

/// The Moonshine model to load, from settings.json (see [`moonshine_arch`]).
pub(crate) fn read_moonshine_model() -> String {
    // Try <NEXUS data dir>/settings.json
    let path = crate::app_dirs::nexus_data_dir().map(|d| d.join("settings.json"));

    let Some(path) = path else {
        return DEFAULT_MOONSHINE_MODEL.to_string();
    };
    let Ok(content) = std::fs::read_to_string(&path) else {
        return DEFAULT_MOONSHINE_MODEL.to_string();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) else {
        return DEFAULT_MOONSHINE_MODEL.to_string();
    };

    json.get("moonshineModel")
        .or_else(|| json.get("moonshine_model"))
        .and_then(|v| v.as_str())
        .map_or(DEFAULT_MOONSHINE_MODEL, moonshine_arch)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn the_engine_that_reads_the_commands_is_never_stopped_for_being_quiet() {
        let (long, hours) = (STT_IDLE_TIMEOUT + Duration::from_secs(1), Duration::from_secs(5 * 3600));
        assert!(!idle_kill_due(long, true, false, false) && !idle_kill_due(hours, true, false, false), "306: each command after a quiet minute waited for the model");
        assert!(idle_kill_due(long, false, false, false), "a cloud engine reads the commands: its memory is given back");
        assert!(!idle_kill_due(long, false, true, false), "not during a Ghost session");
        assert!(!idle_kill_due(hours, false, false, true), "every wake check needs it while Groq refuses");
        assert!(!idle_kill_due(STT_IDLE_TIMEOUT, false, false, false), "strictly longer than the limit");
    }

    #[test]
    fn the_model_that_always_ran_stays_and_small_is_a_new_choice() {
        assert_eq!(moonshine_arch(&crate::commands::NexusSettings::default().moonshine_model), "medium_streaming");
        assert_eq!(moonshine_arch("small_streaming"), "medium_streaming", "the old default, never a choice that worked");
        assert_eq!(moonshine_arch("small"), "small_streaming");
        assert_eq!(moonshine_arch("tiny_streaming"), "tiny_streaming");
        assert_eq!(moonshine_arch("nonsense"), "medium_streaming");
        assert_eq!(moonshine_arch("parakeet_ultra"), "parakeet_ultra");
    }

    #[test]
    fn another_model_is_started_between_two_commands_and_only_then() {
        let quiet = Duration::from_secs(10);
        assert!(restart_due(quiet, DEFAULT_MOONSHINE_MODEL, ULTRA_MODEL), "Ultra was chosen, or its download is ready");
        assert!(!restart_due(quiet, ULTRA_MODEL, ULTRA_MODEL));
        assert!(!restart_due(Duration::from_secs(3), DEFAULT_MOONSHINE_MODEL, ULTRA_MODEL), "a command may still be going on");
    }

    /// 2026-12-24: the build folder moved, its Python path was the only one tried, and NEXUS heard nothing for two days.
    #[test]
    fn a_moved_build_folder_does_not_take_the_speech_engine_with_it() {
        let root = std::env::temp_dir().join("nexus-moved-checkout");
        let script = root.join("server").join("stt_server.py");
        let gone = "Z:/moved/.venv/Scripts/python.exe";
        let places = managed_pythons(Some(gone), Some(&script), false);
        assert_eq!(places[0], std::path::PathBuf::from(gone), "the build's own Python comes first");
        assert!(places[1].starts_with(root.join(".venv")), "then the Python beside the server that is started: {places:?}");
        assert!(!is_python_312(&places[0]), "a path that is gone is never taken");
        assert_eq!(managed_pythons(Some(gone), Some(&script), true).len(), 1, "a contributor copy never borrows another Python");
        assert_eq!(managed_pythons(None, None, false).len(), 0);
    }

    /// 2026-12-27: with a thread on each of 16 cores "power off the laptop" took 2 to 5 s to be heard.
    #[test]
    fn the_local_engine_runs_on_one_thread() {
        let env: HashMap<String, String> = stt_child_env().into_iter().collect();
        assert_eq!(env.get("MOONSHINE_ORT_SINGLE_THREAD").map(String::as_str), Some("1"));
        for copy in [include_str!("../../server/stt_server.py"), include_str!("../resources/server/stt_server.py")] {
            let set = copy.find("os.environ.setdefault(\"MOONSHINE_ORT_SINGLE_THREAD\", \"1\")").expect("set in both copies of the server");
            assert!(set < copy.find("from moonshine_voice import").unwrap(), "before the engine is loaded");
            // stt.rs keeps an idle connection for 90 s; a server that closes it earlier costs every command 300 ms
            assert!(copy.contains("timeout_keep_alive=120"));
        }
    }

    #[test]
    fn test_local_child_locks_english_model() {
        let env: HashMap<String, String> = stt_child_env().into_iter().collect();
        assert_eq!(env.get("MOONSHINE_LANG"), Some(&"en".to_string()));
        assert!(!env
            .get("MOONSHINE_MODEL")
            .map(|model| model.is_empty())
            .unwrap_or(true));
    }
}
