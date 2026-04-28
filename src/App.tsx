import { useState, useRef, useEffect } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { listen, emit } from "@tauri-apps/api/event";
import VideoPlayer from "./components/VideoPlayer";
import Player from 'video.js/dist/types/player';
import "./App.css";

interface Metadata {
  streams: Array<{
    index: number;
    codec_type: string;
    codec_name: string;
    tags?: Record<string, string>;
  }>;
}

function App() {
  const [videoPath, setVideoPath] = useState<string | null>(null);
  const [videoUrl, setVideoUrl] = useState<string | null>(null);
  const [metadata, setMetadata] = useState<Metadata | null>(null);
  const [isPip, setIsPip] = useState(false);
  const [selectedAudio, setSelectedAudio] = useState<number>(0);
  const [selectedSub, setSelectedSub] = useState<number | null>(null);
  const playerRef = useRef<Player | null>(null);

  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    if (params.get("mode") === "pip") {
      setIsPip(true);
      const url = params.get("url");
      if (url) setVideoUrl(decodeURIComponent(url));
    }
  }, []);

  // Keyboard Shortcuts (VLC Style)
  useEffect(() => {
    const handleKey = (e: KeyboardEvent) => {
      const p = playerRef.current;
      if (!p) return;

      switch(e.code) {
        case "Space": p.paused() ? p.play() : p.pause(); break;
        case "KeyF": p.isFullscreen() ? p.exitFullscreen() : p.requestFullscreen(); break;
        case "KeyM": p.muted(!p.muted()); break;
        case "ArrowRight": p.currentTime(p.currentTime() + 5); break;
        case "ArrowLeft": p.currentTime(p.currentTime() - 5); break;
      }
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, []);

  const handleFileOpen = async () => {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Video', extensions: ['mp4', 'mkv', 'avi', 'mov', 'webm'] }]
    });

    if (selected) {
      const filePath = typeof selected === 'string' ? selected : selected.path;
      setVideoPath(filePath);
      const meta = await invoke<Metadata>("get_video_metadata", { path: filePath });
      setMetadata(meta);
      const firstAudio = meta.streams.find(s => s.codec_type === "audio")?.index || 0;
      setSelectedAudio(firstAudio);
      updateUrl(filePath, 0, firstAudio, null);
    }
  };

  const updateUrl = (path: string, ss: number, audio: number, sub: number | null) => {
    let url = `http://127.0.0.1:14444/video?path=${encodeURIComponent(path)}&ss=${ss}&audio=0:${audio}`;
    if (sub !== null) url += `&subtitle=0:${sub}`;
    setVideoUrl(url);
  };

  const enterPip = async () => {
    if (!videoUrl || !playerRef.current) return;
    const time = playerRef.current.currentTime();
    setVideoUrl(null); // Stop current ffmpeg
    const pipUrl = `index.html?mode=pip&url=${encodeURIComponent(videoUrl)}&time=${time}`;
    await invoke("create_pip_window", { url: pipUrl });
  };

  const onPlayerReady = (player: Player) => {
    playerRef.current = player;
    
    // Fast Seeking Logic: Instead of native seek, we restart the stream
    // to keep it responsive in the transcoded world.
    player.on("seeking", () => {
       // Optional: We can implement custom fast seeking here if native is too slow
    });
  };

  if (isPip) {
    return (
      <div className="pip-player-wrapper" data-tauri-drag-region>
        <VideoPlayer options={{autoplay: true, controls: true, sources: [{src: videoUrl, type: 'video/mp4'}]}} onReady={onPlayerReady} />
      </div>
    );
  }

  return (
    <main className="container">
      {!videoUrl ? (
        <div className="welcome-screen">
          <h1>Modern Media Player</h1>
          <button className="open-button" onClick={handleFileOpen}>Open Video File</button>
        </div>
      ) : (
        <div className="player-layout">
          <div className="player-main">
            <div className="player-header">
               <button onClick={() => setVideoUrl(null)}>Back</button>
               <button className="pip-trigger" onClick={enterPip}>PiP Mode</button>
            </div>
            <VideoPlayer options={{autoplay: true, controls: true, responsive: true, fluid: true, sources: [{src: videoUrl, type: 'video/mp4'}]}} onReady={onPlayerReady} />
          </div>
          <div className="sidebar">
            <h3>Media Tracks</h3>
            <div className="track-section">
              <h4>Audio</h4>
              {metadata?.streams.filter(s => s.codec_type === "audio").map(s => (
                <button key={s.index} className={selectedAudio === s.index ? "active" : ""} onClick={() => {
                  setSelectedAudio(s.index);
                  updateUrl(videoPath!, playerRef.current?.currentTime() || 0, s.index, selectedSub);
                }}>
                  {s.tags?.language || `Track ${s.index}`} ({s.codec_name})
                </button>
              ))}
            </div>
            <div className="track-section">
              <h4>Subtitles</h4>
              <button className={selectedSub === null ? "active" : ""} onClick={() => {
                setSelectedSub(null);
                updateUrl(videoPath!, playerRef.current?.currentTime() || 0, selectedAudio, null);
              }}>Off</button>
              {metadata?.streams.filter(s => s.codec_type === "subtitle").map(s => (
                <button key={s.index} className={selectedSub === s.index ? "active" : ""} onClick={() => {
                  setSelectedSub(s.index);
                  updateUrl(videoPath!, playerRef.current?.currentTime() || 0, selectedAudio, s.index);
                }}>
                  {s.tags?.language || `Track ${s.index}`} ({s.codec_name})
                </button>
              ))}
            </div>
          </div>
        </div>
      )}
    </main>
  );
}

export default App;
