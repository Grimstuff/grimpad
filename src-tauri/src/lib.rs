// Grimpad Tauri backend — file I/O + plugins
use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager};

/// Soft cap so a multi‑GB open can't freeze the UI / exhaust RAM.
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024; // 32 MiB

fn assert_file_size_ok(path: &str) -> Result<(), String> {
    let meta = fs::metadata(path).map_err(|e| format!("Failed to stat {path}: {e}"))?;
    let len = meta.len();
    if len > MAX_FILE_BYTES {
        let mb = MAX_FILE_BYTES / (1024 * 1024);
        return Err(format!(
            "File is too large to open in Grimpad ({:.1} MB). Limit is {mb} MB.",
            len as f64 / (1024.0 * 1024.0)
        ));
    }
    Ok(())
}

#[tauri::command]
fn read_file_content(path: String) -> Result<String, String> {
    assert_file_size_ok(&path)?;
    fs::read_to_string(&path).map_err(|e| format!("Failed to read {path}: {e}"))
}

#[tauri::command]
fn write_file_content(path: String, content: String) -> Result<(), String> {
    let bytes = content.len() as u64;
    if bytes > MAX_FILE_BYTES {
        let mb = MAX_FILE_BYTES / (1024 * 1024);
        return Err(format!(
            "Content is too large to save in Grimpad ({:.1} MB). Limit is {mb} MB.",
            bytes as f64 / (1024.0 * 1024.0)
        ));
    }
    if let Some(parent) = PathBuf::from(&path).parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
        }
    }
    write_file_best_effort(&path, &content)
}

fn is_access_denied(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::PermissionDenied || err.raw_os_error() == Some(5)
}

fn write_file_best_effort(path: &str, content: &str) -> Result<(), String> {
    match fs::write(path, content) {
        Ok(()) => Ok(()),
        Err(e) if is_access_denied(&e) => {
            #[cfg(windows)]
            {
                write_via_shell_elevation(path, content).map_err(|elev| {
                    if elev == "cancelled" {
                        "Save cancelled (Windows asked for administrator permission).".into()
                    } else {
                        format!("Failed to write {path}: {e}. {elev}")
                    }
                })
            }
            #[cfg(not(windows))]
            {
                Err(format!("Failed to write {path}: {e}"))
            }
        }
        Err(e) => Err(format!("Failed to write {path}: {e}")),
    }
}

/// On access denied, copy via IFileOperation so Windows can show UAC for this save only.
/// Grimpad itself stays non-admin.
#[cfg(windows)]
fn write_via_shell_elevation(dest: &str, content: &str) -> Result<(), String> {
    use std::sync::mpsc;
    use std::time::{SystemTime, UNIX_EPOCH};

    let dest = dest.to_string();
    let content = content.to_string();
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("grimpad-elev-write".into())
        .spawn(move || {
            let r = (|| {
                let tmp = std::env::temp_dir().join(format!(
                    "grimpad-save-{}-{}.tmp",
                    std::process::id(),
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .unwrap_or(0)
                ));
                fs::write(&tmp, &content)
                    .map_err(|e| format!("Could not write a temp copy: {e}"))?;
                let result = ifile_operation_copy(&tmp, &dest);
                let _ = fs::remove_file(&tmp);
                result
            })();
            let _ = tx.send(r);
        })
        .map_err(|e| format!("elevate thread: {e}"))?;
    rx.recv().map_err(|e| format!("elevate: {e}"))?
}

#[cfg(windows)]
fn ifile_operation_copy(src: &std::path::Path, dest: &str) -> Result<(), String> {
    use std::path::Path;
    use windows::core::HSTRING;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOperation, IFileOperation, IShellItem, SHCreateItemFromParsingName,
        FOF_NOCONFIRMATION, FOF_NOCONFIRMMKDIR, FOFX_SHOWELEVATIONPROMPT,
    };

    let dest_path = Path::new(dest);
    let parent = dest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "Invalid destination path".to_string())?;
    let name = dest_path
        .file_name()
        .ok_or_else(|| "Invalid destination file name".to_string())?;

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)
                .map_err(|e| format!("Shell file operation: {e}"))?;
            op.SetOperationFlags(windows::Win32::UI::Shell::FILEOPERATION_FLAGS(
                FOF_NOCONFIRMATION.0 | FOF_NOCONFIRMMKDIR.0 | FOFX_SHOWELEVATIONPROMPT.0,
            ))
            .map_err(|e| format!("SetOperationFlags: {e}"))?;

            let src_item: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(src.as_os_str()), None)
                    .map_err(|e| format!("temp item: {e}"))?;
            let folder: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(parent.as_os_str()), None)
                    .map_err(|e| format!("destination folder: {e}"))?;
            let new_name = HSTRING::from(name);
            op.CopyItem(&src_item, &folder, &new_name, None)
                .map_err(|e| format!("CopyItem: {e}"))?;
            op.PerformOperations().map_err(|e| {
                let code = e.code().0 as u32;
                // ERROR_CANCELLED / HRESULT_FROM_WIN32(1223)
                if code == 0x800704C7 || code == 1223 {
                    "cancelled".to_string()
                } else {
                    format!("Windows could not save with administrator permission: {e}")
                }
            })?;
            Ok(())
        })();
        CoUninitialize();
        result
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileMeta {
    /// Unix epoch milliseconds; null if unavailable
    mtime_ms: Option<u64>,
    size: u64,
}

/// Metadata for external-change detection. `None` if the path does not exist.
#[tauri::command]
fn get_file_meta(path: String) -> Result<Option<FileMeta>, String> {
    use std::time::UNIX_EPOCH;

    match fs::metadata(&path) {
        Ok(meta) => {
            let mtime_ms = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64);
            Ok(Some(FileMeta {
                mtime_ms,
                size: meta.len(),
            }))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("stat {path}: {e}")),
    }
}

fn session_file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("app data dir: {e}"))?;
    Ok(dir.join("session.json"))
}

/// Persist open tabs between launches (Notepad-style session).
/// Writes via a temp file then renames so a crash mid-write can't truncate session.json.
#[tauri::command]
fn save_session(app: AppHandle, data: String) -> Result<(), String> {
    let path = session_file(&app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create app data: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, data).map_err(|e| format!("write session temp: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("commit session: {e}"))
}

#[tauri::command]
fn load_session(app: AppHandle) -> Result<Option<String>, String> {
    let path = session_file(&app)?;
    if !path.exists() {
        return Ok(None);
    }
    let data = fs::read_to_string(&path).map_err(|e| format!("read session: {e}"))?;
    Ok(Some(data))
}

/// Paths passed on the command line (drop file onto .exe, Open with, file association).
/// Skips flags and non-files. Canonicalizes so open/session path matching is consistent.
#[tauri::command]
fn get_launch_paths() -> Vec<String> {
    std::env::args()
        .skip(1)
        .filter_map(|arg| {
            if arg.starts_with('-') || arg.contains("://") {
                return None;
            }
            let path = PathBuf::from(&arg);
            if !path.is_file() {
                return None;
            }
            Some(normalize_path_display(&path))
        })
        .collect()
}

/// `canonicalize` on Windows returns `\\?\C:\...` or `\\?\UNC\server\share\...`.
/// Monaco treats a path that still starts with `\\` as a URI and refuses to open it.
fn normalize_path_display(path: &std::path::Path) -> String {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    grimdeck_core::paths::normalize_path_display(&resolved).replace('/', "\\")
}

const RELEASES_URL: &str = "https://github.com/Grimstuff/grimpad/releases/latest";

/// Portable copies get a link to the download page instead of an install.
#[tauri::command]
fn open_releases_page() -> Result<(), String> {
    std::process::Command::new("explorer")
        .arg(RELEASES_URL)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            use tauri::{Emitter, Manager};
            let paths: Vec<String> = argv
                .into_iter()
                .skip(1)
                .filter_map(|arg| {
                    if arg.starts_with('-') || arg.contains("://") {
                        return None;
                    }
                    let path = PathBuf::from(&arg);
                    if !path.is_file() {
                        return None;
                    }
                    Some(normalize_path_display(&path))
                })
                .collect();
            let _ = app.emit("second-instance", paths);
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        // Restore size/position while hidden; frontend shows after first paint
        // so the default-size flash never appears.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED
                        | tauri_plugin_window_state::StateFlags::FULLSCREEN
                        | tauri_plugin_window_state::StateFlags::DECORATIONS,
                )
                .build(),
        )
        .setup(|app| {
            #[cfg(desktop)]
            {
                use tauri::Manager;
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
                use tauri::window::Color;
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.set_background_color(Some(Color(0x1e, 0x1e, 0x1e, 0xff)));
                }
                grimdeck_core::agent::start_agent_server(
                    app.handle().clone(),
                    grimdeck_core::agent::AgentConfig::new(
                        "grimpad",
                        "Grimpad",
                        env!("CARGO_PKG_VERSION"),
                    ),
                );
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            read_file_content,
            write_file_content,
            get_file_meta,
            get_launch_paths,
            grimdeck_core::theme::get_system_accent,
            grimdeck_core::input::get_wheel_scroll,
            save_session,
            load_session,
            grimdeck_core::install::is_installed_copy,
            grimdeck_core::agent::agent_reply,
            grimdeck_core::agent::agent_heartbeat,
            open_releases_page
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_app, event| {
            if let tauri::RunEvent::Exit = event {
                grimdeck_core::agent::clear_agent_file();
            }
        });
}
