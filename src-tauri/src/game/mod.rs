//! Oyun surecini baslatir, canli log'u toplar ve kapanis durumunu bildirir.
//!
//! `crust_core` baslatma plani (java, argumanlar, calisma klasoru) burada kendi
//! surecimizle calistirilir; boylece stdout/stderr yakalanip arayuze aktarilir.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Instant;

use crust_core::launcher::LaunchPlan;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::error::AppError;
use crate::state::AppState;

pub const LOG_EVENT: &str = "game://log";
pub const EXIT_EVENT: &str = "game://exit";

/// Bellekte tutulan satir sayisi (log dosyasi tam kaydi tutar).
const RING_LIMIT: usize = 4000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub instance_id: String,
    /// stdout | stderr
    pub stream: String,
    /// info | warn | error
    pub level: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExitInfo {
    pub instance_id: String,
    pub code: Option<i32>,
    pub crashed: bool,
    pub duration_secs: u64,
    pub log_path: String,
    pub crash_report: Option<String>,
    pub crash_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningGame {
    pub instance_id: String,
    pub pid: u32,
    pub started_at: String,
}

struct Session {
    child: Child,
    started: Instant,
    log_path: PathBuf,
    pid: u32,
    /// Kullanici oyunu durdurduysa true. Cikis kodu 0'dan farkli olsa da cokme sayilmaz.
    stopping: bool,
}

#[derive(Default)]
pub struct GameManager {
    sessions: Mutex<HashMap<String, Session>>,
    buffers: Mutex<HashMap<String, VecDeque<LogLine>>>,
    exits: Mutex<HashMap<String, ExitInfo>>,
}

impl GameManager {
    pub fn is_running(&self, instance_id: &str) -> bool {
        self.sessions
            .lock()
            .map(|sessions| sessions.contains_key(instance_id))
            .unwrap_or(false)
    }

    pub fn running(&self, instance_id: &str) -> Option<RunningGame> {
        let sessions = self.sessions.lock().ok()?;
        let session = sessions.get(instance_id)?;
        Some(RunningGame {
            instance_id: instance_id.to_string(),
            pid: session.pid,
            started_at: format_secs(session.started.elapsed().as_secs()),
        })
    }

    pub fn buffer(&self, instance_id: &str) -> Vec<LogLine> {
        self.buffers
            .lock()
            .ok()
            .and_then(|buffers| buffers.get(instance_id).map(|lines| lines.iter().cloned().collect()))
            .unwrap_or_default()
    }

    pub fn running_list(&self) -> Vec<RunningGame> {
        let Ok(sessions) = self.sessions.lock() else {
            return Vec::new();
        };
        sessions
            .iter()
            .map(|(id, session)| RunningGame {
                instance_id: id.clone(),
                pid: session.pid,
                started_at: format_secs(session.started.elapsed().as_secs()),
            })
            .collect()
    }

    pub fn last_exit(&self, instance_id: &str) -> Option<ExitInfo> {
        self.exits
            .lock()
            .ok()
            .and_then(|exits| exits.get(instance_id).cloned())
    }

    pub fn log_path(&self, instance_id: &str) -> Option<PathBuf> {
        self.sessions
            .lock()
            .ok()
            .and_then(|sessions| sessions.get(instance_id).map(|s| s.log_path.clone()))
    }

    pub fn stop(&self, instance_id: &str) -> Result<bool, AppError> {
        let mut sessions = self.sessions.lock().map_err(|_| AppError::lock("oyun"))?;
        let Some(session) = sessions.get_mut(instance_id) else {
            return Ok(false);
        };
        session.stopping = true;
        session
            .child
            .kill()
            .map_err(|err| AppError::Other(format!("Oyun durdurulamadi: {err}")))?;
        Ok(true)
    }

    fn insert(&self, instance_id: String, session: Session) {
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions.insert(instance_id, session);
        }
    }

    fn remove(&self, instance_id: &str) -> Option<Session> {
        self.sessions
            .lock()
            .ok()
            .and_then(|mut sessions| sessions.remove(instance_id))
    }

    fn push_line(&self, line: LogLine) {
        if let Ok(mut buffers) = self.buffers.lock() {
            let entry = buffers
                .entry(line.instance_id.clone())
                .or_insert_with(VecDeque::new);
            entry.push_back(line);
            // Sabit boyutlu tampon: en eski satir onden atilir (O(1)).
            while entry.len() > RING_LIMIT {
                entry.pop_front();
            }
        }
    }

    fn set_exit(&self, info: ExitInfo) {
        if let Ok(mut exits) = self.exits.lock() {
            exits.insert(info.instance_id.clone(), info);
        }
    }
}

fn format_secs(seconds: u64) -> String {
    format!("{seconds} sn")
}

fn level_for(line: &str, stream: &str) -> String {
    let upper = line.to_ascii_uppercase();
    if upper.contains("/ERROR")
        || upper.contains("[ERROR]")
        || upper.contains("SEVERE")
        || upper.contains("FATAL")
        || upper.contains("EXCEPTION IN THREAD")
    {
        "error".to_string()
    } else if upper.contains("/WARN")
        || upper.contains("[WARN]")
        || upper.contains("WARNING")
        || stream == "stderr"
    {
        "warn".to_string()
    } else {
        "info".to_string()
    }
}

/// Plan dosyasindaki komutu baslatir. Cikti dinleyicileri arka plan is parcaciklarinda calisir.
pub fn spawn(
    app: &AppHandle,
    instance_id: &str,
    plan: &LaunchPlan,
    log_path: PathBuf,
) -> Result<u32, AppError> {
    let state = app.state::<AppState>();
    if state.game.is_running(instance_id) {
        return Err(AppError::Other(
            "Bu profil icin oyun zaten calisiyor".to_string(),
        ));
    }

    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut command = Command::new(&plan.java);
    command
        .args(&plan.args)
        .current_dir(&plan.working_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: konsol penceresi acilmasin.
        command.creation_flags(0x0800_0000);
    }

    let mut child = command
        .spawn()
        .map_err(|err| AppError::Other(format!("Oyun baslatilamadi: {err}")))?;

    let pid = child.id();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    // Log dosyasi: her satir hem dosyaya hem arayuze gider.
    if let Some(stdout) = stdout {
        let thread_app = app.clone();
        let thread_instance = instance_id.to_string();
        let thread_file = log_path.clone();
        std::thread::spawn(move || {
            read_stream(thread_app, thread_instance, "stdout", stdout, thread_file);
        });
    }
    if let Some(stderr) = stderr {
        let thread_app = app.clone();
        let thread_instance = instance_id.to_string();
        let thread_file = log_path.clone();
        std::thread::spawn(move || {
            read_stream(thread_app, thread_instance, "stderr", stderr, thread_file);
        });
    }

    state.game.insert(
        instance_id.to_string(),
        Session {
            child,
            started: Instant::now(),
            log_path: log_path.clone(),
            pid,
            stopping: false,
        },
    );

    // Kapanis bekleyicisi.
    let wait_app = app.clone();
    let wait_instance = instance_id.to_string();
    let wait_log = log_path.clone();
    std::thread::spawn(move || {
        let state = wait_app.state::<AppState>();

        // Cocuk sureci beklemek icin oturumdan cikarilir, boylece kilidi tutmayiz.
        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let (code, stopping) = {
                let Ok(mut sessions) = state.game.sessions.lock() else {
                    return;
                };
                let Some(session) = sessions.get_mut(&wait_instance) else {
                    return;
                };
                match session.child.try_wait() {
                    Ok(Some(status)) => (status.code(), session.stopping),
                    Ok(None) => continue,
                    Err(_) => (None, session.stopping),
                }
            };

            let duration = state
                .game
                .sessions
                .lock()
                .ok()
                .and_then(|sessions| sessions.get(&wait_instance).map(|s| s.started.elapsed().as_secs()))
                .unwrap_or(0);

            state.game.remove(&wait_instance);

            let crash = find_latest_crash(&wait_app, &wait_instance);
            let crash_summary = crash
                .as_ref()
                .and_then(summarize_crash)
                .or_else(|| {
                    std::fs::read_to_string(&wait_log).ok().and_then(|text| {
                        text.lines()
                            .rev()
                            .find(|line| {
                                let upper = line.to_ascii_uppercase();
                                upper.contains("ERROR") || upper.contains("EXCEPTION")
                            })
                            .map(|line| line.trim().chars().take(240).collect())
                    })
                });
            let info = ExitInfo {
                instance_id: wait_instance.clone(),
                code,
                // Kullanici durdurduysa hata degildir.
                crashed: code.unwrap_or(1) != 0 && !stopping,
                duration_secs: duration,
                log_path: wait_log.display().to_string(),
                crash_report: crash.map(|path| path.display().to_string()),
                crash_summary,
            };

            state.game.set_exit(info.clone());
            let _ = wait_app.emit(EXIT_EVENT, info);
            tracing::info!(
                instance_id = %wait_instance,
                code = ?code,
                "oyun kapandi"
            );

            // Son oyun kapandiginda launcher arka plandan geri cikarilir.
            let still_running = state.game.running_list();
            if still_running.is_empty() {
                let behavior = crate::settings::load(&state.db, &state.paths.downloads_display())
                    .map(|value| value.launch_behavior)
                    .unwrap_or_else(|_| "minimize".to_string());
                if behavior == "minimize" {
                    if let Some(window) = wait_app.get_webview_window("main") {
                        let _ = window.unminimize();
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
            }
            return;
        }
    });

    Ok(pid)
}

fn read_stream<R: std::io::Read + Send + 'static>(
    app: AppHandle,
    instance_id: String,
    stream: &'static str,
    reader: R,
    log_path: PathBuf,
) {
    use std::io::Write;

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .ok();

    let lines = BufReader::new(reader).lines();
    for line in lines.map_while(Result::ok) {
        let payload = LogLine {
            instance_id: instance_id.clone(),
            stream: stream.to_string(),
            level: level_for(&line, stream),
            line: line.clone(),
        };

        if let Some(file) = file.as_mut() {
            let _ = writeln!(file, "{line}");
        }

        app.state::<AppState>().game.push_line(payload.clone());
        let _ = app.emit(LOG_EVENT, payload);
    }
}

/// Crash raporundan kisa bir ozet cikarir (ilk aciklama satiri).
fn summarize_crash(path: &std::path::PathBuf) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Description:") {
            let value = rest.trim();
            if !value.is_empty() {
                return Some(value.chars().take(240).collect());
            }
        }
    }
    // Description yoksa ilk bos olmayan satiri kullan.
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(|line| line.chars().take(240).collect())
}

/// Oyun klasorundeki en yeni crash raporunu bulur.
fn find_latest_crash(app: &AppHandle, instance_id: &str) -> Option<PathBuf> {
    let state = app.state::<AppState>();
    let instance = state
        .db
        .with_conn(|conn| crate::db::instances::find(conn, instance_id))
        .ok()??;
    let dir = Path::new(&instance.game_directory).join("crash-reports");
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;

    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        if newest.as_ref().map(|(time, _)| modified > *time).unwrap_or(true) {
            newest = Some((modified, path));
        }
    }

    newest.map(|(_, path)| path)
}
