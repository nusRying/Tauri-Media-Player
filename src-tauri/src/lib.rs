mod player;

use player::{Player, PlayerState};
use std::sync::{Arc, Mutex};
use tauri::{Manager, Runtime, Window};

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
async fn init_player<R: Runtime>(
    window: Window<R>,
    state: tauri::State<'_, PlayerState>,
) -> Result<(), String> {
    let mut player_lock = state.0.lock().unwrap();
    if player_lock.is_none() {
        let player = Player::new();
        player.set_window_handle(&window);
        *player_lock = Some(player);
    }
    Ok(())
}

#[tauri::command]
async fn play_file(
    path: String,
    state: tauri::State<'_, PlayerState>,
) -> Result<(), String> {
    let player_lock = state.0.lock().unwrap();
    if let Some(player) = player_lock.as_ref() {
        player.mpv.playlist_load_files(&[(&path, libmpv2::FileState::Replace, None)]).map_err(|e| e.to_string())?;
    } else {
        return Err("Player not initialized".to_string());
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(PlayerState(Arc::new(Mutex::new(None))))
        .invoke_handler(tauri::generate_handler![greet, init_player, play_file])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
