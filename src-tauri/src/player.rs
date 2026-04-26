use libmpv2::{Mpv, FileState};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Window, Runtime, Manager};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub struct Player {
    pub mpv: Mpv,
}

impl Player {
    pub fn new() -> Self {
        let mpv = Mpv::new().expect("Failed to create MPV instance");
        
        // Basic configuration
        mpv.set_property("vo", "gpu").unwrap();
        mpv.set_property("hwdec", "auto").unwrap();
        
        Self { mpv }
    }

    pub fn set_window_handle<R: Runtime>(&self, window: &Window<R>) {
        let handle = window.window_handle().expect("Failed to get window handle");
        let raw_handle = handle.as_raw();
        
        match raw_handle {
            #[cfg(target_os = "windows")]
            RawWindowHandle::Win32(handle) => {
                let hwnd = handle.hwnd.get();
                self.mpv.set_property("wid", hwnd as i64).expect("Failed to set MPV wid");
            }
            _ => {
                // Handle other platforms if necessary
                eprintln!("Unsupported platform for native rendering");
            }
        }
    }
}

pub struct PlayerState(pub Arc<Mutex<Option<Player>>>);
