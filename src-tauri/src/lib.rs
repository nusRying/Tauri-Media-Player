mod server;

use std::sync::{Arc, Mutex};
use tauri::{Manager, path::BaseDirectory};

#[tauri::command]
async fn create_pip_window(app: tauri::AppHandle, url: String) -> Result<(), String> {
    let _window = tauri::WebviewWindowBuilder::new(
        &app,
        "pip",
        tauri::WebviewUrl::App(url.into())
    )
    .title("PiP Mode")
    .inner_size(480.0, 270.0)
    .always_on_top(true)
    .decorations(false)
    .transparent(true)
    .shadow(true)
    .build()
    .map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
async fn get_video_metadata(path: String) -> Result<serde_json::Value, String> {
    server::get_metadata(&path).await
}

#[tauri::command]
async fn take_screenshot(app: tauri::AppHandle, path: String, time: f64) -> Result<String, String> {
    let pictures_dir = app.path().resolve_directory(BaseDirectory::Picture, "").map_err(|e| e.to_string())?;
    let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let out_path = pictures_dir.join(format!("snapshot_{}.jpg", timestamp));
    let out_str = out_path.to_str().ok_or("Invalid path")?;
    
    server::take_snapshot(&path, time, out_str).await?;
    Ok(out_str.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let stream_state = Arc::new(Mutex::new(server::StreamState {
        current_process: None,
    }));

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(move |_app| {
            let server_state = stream_state.clone();
            tauri::async_runtime::spawn(async move {
                server::start_server(14444, server_state).await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![create_pip_window, get_video_metadata, take_screenshot])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
