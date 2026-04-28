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
    let speed = params.get("speed").cloned().unwrap_or_else(|| "1.0".to_string());
    let brightness = params.get("brightness").cloned().unwrap_or_else(|| "0.0".to_string());
    let contrast = params.get("contrast").cloned().unwrap_or_else(|| "1.0".to_string());
    let saturation = params.get("saturation").cloned().unwrap_or_else(|| "1.0".to_string());

    {
        let mut lock = state.lock().unwrap();
        if let Some(mut old_child) = lock.current_process.take() {
            let _ = old_child.kill().await;
        }
    }

    // Hardware Acceleration Detection (Simplified for Windows)
    // We try to detect if we can use h264_nvenc (NVIDIA) or h264_qsv (Intel)
    // For now, we'll use a robust default that works well with hardware fallback
    
    let mut vf_chain = format!("eq=brightness={}:contrast={}:saturation={}", brightness, contrast, saturation);
    if let Some(sub) = subtitle_track.as_ref() {
        let escaped_path = path.replace(":", "\\:").replace("'", "\\'");
        vf_chain = format!("{},subtitles='{}'", vf_chain, escaped_path);
    }
    let speed_f: f32 = speed.parse().unwrap_or(1.0);
    vf_chain = format!("{},setpts=1/{}*PTS", vf_chain, speed_f);
    let af_chain = format!("atempo={}", speed_f);

    let mut args = vec![
        "-hwaccel".to_string(), "auto".to_string(), // Native HW accel detection
        "-ss".to_string(), ss,
        "-i".to_string(), path.clone(),
        "-c:v".to_string(), "libx264".to_string(), // Default encoder
        "-preset".to_string(), "ultrafast".to_string(),
        "-tune".to_string(), "zerolatency".to_string(),
        "-map".to_string(), "0:v:0".to_string(),
        "-map".to_string(), audio_track,
        "-vf".to_string(), vf_chain,
        "-af".to_string(), af_chain,
        "-c:a".to_string(), "aac".to_string(),
        "-f".to_string(), "mp4".to_string(),
        "-movflags".to_string(), "frag_keyframe+empty_moov+default_base_moof".to_string(),
        "pipe:1".to_string(),
    ];

    let mut child = Command::new("ffmpeg")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("Failed to spawn ffmpeg");

    let stdout = child.stdout.take().unwrap();
    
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

pub async fn get_metadata(path: &str) -> Result<serde_json::Value, String> {
    let output = Command::new("ffprobe")
        .args(&["-v", "quiet", "-print_format", "json", "-show_streams", path])
        .output()
        .await
        .map_err(|e| e.to_string())?;

    Ok(serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?)
}

pub async fn take_snapshot(path: &str, time: f64, out_path: &str) -> Result<(), String> {
    Command::new("ffmpeg")
        .args(&[
            "-ss", &time.to_string(),
            "-i", path,
            "-frames:v", "1",
            "-q:v", "2",
            out_path,
            "-y"
        ])
        .output()
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}
