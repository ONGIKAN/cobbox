#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::path::PathBuf;
use tauri::Manager;

/// 所有工程都保存在应用数据目录下的 projects/ 文件夹里，一个工程一个 .gproj 文件
fn projects_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let base = app.path().app_data_dir().map_err(|error| error.to_string())?;
    let dir = base.join("projects");
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Ok(dir)
}

fn project_path(app: &tauri::AppHandle, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.contains(['/', '\\', ':', '.']) {
        return Err("invalid project id".to_string());
    }
    Ok(projects_dir(app)?.join(format!("{id}.gproj")))
}

#[tauri::command]
fn list_projects(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let dir = projects_dir(&app)?;
    let mut ids = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|error| error.to_string())?;
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("gproj") {
            if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                ids.push(stem.to_string());
            }
        }
    }
    ids.sort();
    Ok(ids)
}

#[tauri::command]
fn read_project(app: tauri::AppHandle, id: String) -> Result<String, String> {
    let path = project_path(&app, &id)?;
    fs::read_to_string(&path).map_err(|error| error.to_string())
}

#[tauri::command]
fn write_project(app: tauri::AppHandle, id: String, contents: String) -> Result<(), String> {
    let path = project_path(&app, &id)?;
    fs::write(&path, contents).map_err(|error| error.to_string())
}

#[tauri::command]
fn delete_project(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let path = project_path(&app, &id)?;
    if path.exists() {
        fs::remove_file(&path).map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn projects_location(app: tauri::AppHandle) -> Result<String, String> {
    Ok(projects_dir(&app)?.display().to_string())
}

fn safe_file_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|ch| if ch.is_alphanumeric() || ch == ' ' || ch == '-' || ch == '_' { ch } else { '_' })
        .collect();
    // Windows 会忽略文件名尾部的空格与点，裁掉尾字符避免非法路径
    let trimmed = cleaned.trim_matches(|c: char| c == ' ' || c == '.').trim();
    let name = if trimmed.is_empty() { "CobBox" } else { trimmed };
    // 规避 Windows 保留设备名（CON/PRN/AUX/NUL/COM1-9/LPT1-9），命中时加前缀
    let reserved = matches!(
        name.to_uppercase().as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7"
            | "COM8" | "COM9" | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    );
    if reserved { format!("cobbox-{name}") } else { name.to_string() }
}

/// 独立游戏播放器模板：构建时直接嵌入主程序，便携版也能导出 EXE
static PLAYER_TEMPLATE: &[u8] = include_bytes!("../resources/cobbox-game-player.exe");

#[tauri::command]
fn export_game_exe(app: tauri::AppHandle, title: String, payload: String) -> Result<String, String> {
    let mut bytes = PLAYER_TEMPLATE.to_vec();
    bytes.extend_from_slice(b"
--COBBLE-PAYLOAD--
");
    bytes.extend_from_slice(payload.as_bytes());
    let dir = app.path().download_dir().map_err(|error| error.to_string())?;
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let file = dir.join(format!("{}.exe", safe_file_name(&title)));
    fs::write(&file, bytes).map_err(|error| error.to_string())?;
    Ok(file.display().to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            list_projects,
            read_project,
            write_project,
            delete_project,
            projects_location,
            export_game_exe
        ])
        .run(tauri::generate_context!())
        .expect("error while running CobBox");
}
