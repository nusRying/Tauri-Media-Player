use axum::{
    body::Body,
    extract::Query,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use std::collections::HashMap;
use tokio::process::{Command, Child};
use std::process::Stdio;
use tokio_util::io::ReaderStream;
use serde::{Serialize, Deserialize};
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

pub struct StreamState {
    pub current_process: Option<Child>,
}

pub type GlobalState = Arc<Mutex<StreamState>>;

pub async fn start_server(port: u16, state: GlobalState) {
    let app = Router::new()
        .route("/video", get(move |query| video_handler(query, state.clone())));

    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{}", port))
        .await
        .unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn video_handler(
    Query(params): Query<HashMap<String, String>>,
    state: GlobalState,
) -> impl IntoResponse {
    let path = match params.get("path") {
        Some(p) => p,
        None => return (StatusCode::BAD_REQUEST, "Missing path").into_response(),
    };

    let ss = params.get("ss").cloned().unwrap_or_else(|| "0".to_string());
    let audio_track = params.get("audio").cloned().unwrap_or_else(|| "0:a:0".to_string());
    let subtitle_track = params.get("subtitle").cloned();

    // Kill previous process if it exists to free up hardware/file handles
    {
        let mut lock = state.lock().unwrap();
        if let Some(mut old_child) = lock.current_process.take() {
            let _ = old_child.kill().await;
        }
    }

    let mut args = vec![
        "-ss".to_string(), ss, // Fast seek before input
        "-i".to_string(), path.clone(),
        "-c:v".to_string(), "libx264".to_string(),
        "-preset".to_string(), "ultrafast".to_string(),
        "-tune".to_string(), "zerolatency".to_string(),
        "-map".to_string(), "0:v:0".to_string(),
        "-map".to_string(), audio_track,
    ];

    if let Some(sub) = subtitle_track {
        args.push("-map".to_string());
        args.push(sub);
        args.push("-vf".to_string());
        // Escape path for ffmpeg filter
        let escaped_path = path.replace(":", "\\:").replace("'", "\\'");
        args.push(format!("subtitles='{}'", escaped_path));
    }

    args.extend(vec![
        "-c:a".to_string(), "aac".to_string(),
        "-f".to_string(), "mp4".to_string(),
        "-movflags".to_string(), "frag_keyframe+empty_moov+default_base_moof".to_string(),
        "pipe:1".to_string(),
    ]);

    let mut child = Command::new("ffmpeg")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("Failed to spawn ffmpeg");

    let stdout = child.stdout.take().unwrap();
    
    // Store the new process handle
    {
        let mut lock = state.lock().unwrap();
        lock.current_process = Some(child);
    }

    let stream = ReaderStream::new(stdout);
    let body = Body::from_stream(stream);

    Response::builder()
        .header(header::CONTENT_TYPE, "video/mp4")
        .body(body)
        .unwrap()
}

// Re-add metadata function (simplified for brevity)
pub async fn get_metadata(path: &str) -> Result<serde_json::Value, String> {
    let output = Command::new("ffprobe")
        .args(&["-v", "quiet", "-print_format", "json", "-show_streams", path])
        .output()
        .await
        .map_err(|e| e.to_string())?;

    Ok(serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?)
}
