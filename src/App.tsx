import { useState, useRef, useEffect } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { listen, emit } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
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
  const [history, setHistory] = useState<string[]>([]);
  
  // Settings
  const [selectedAudio, setSelectedAudio] = useState<number>(0);
  const [selectedSub, setSelectedSub] = useState<number | null>(null);
  const [speed, setSpeed] = useState(1.0);
  const [brightness, setBrightness] = useState(0.0);
  const [contrast, setContrast] = useState(1.0);
  const [saturation, setSaturation] = useState(1.0);

  const playerRef = useRef<Player | null>(null);

  useEffect(() => {
    const savedHistory = localStorage.getItem("media-history");
    if (savedHistory) setHistory(JSON.parse(savedHistory));
    
    const params = new URLSearchParams(window.location.search);
    if (params.get("mode") === "pip") {
      setIsPip(true);
      const url = params.get("url");
      if (url) setVideoUrl(decodeURIComponent(url));
    }
  }, []);

  useEffect(() => {
    const unlisten = getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === 'drop') {
        const path = event.payload.paths[0];
        if (path) handlePlayPath(path);
      }
    });
    return () => { unlisten.then(u => u()); };
  }, []);

  const handleFileOpen = async () => {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Video', extensions: ['mp4', 'mkv', 'avi', 'mov', 'webm'] }]
    });
    if (selected) {
      const filePath = typeof selected === 'string' ? selected : selected.path;
      handlePlayPath(filePath);
    }
  };

  const handlePlayPath = async (path: string) => {
    setVideoPath(path);
    
    // Save to history
    const newHistory = [path, ...history.filter(p => p !== path)].slice(0, 10);
    setHistory(newHistory);
    localStorage.setItem("media-history", JSON.stringify(newHistory));

    const meta = await invoke<Metadata>("get_video_metadata", { path });
    setMetadata(meta);
    const firstAudio = meta.streams.find(s => s.codec_type === "audio")?.index || 0;
    setSelectedAudio(firstAudio);
    updateUrl(path, 0, firstAudio, null, 1.0, 0, 1.0, 1.0);
  };

  const updateUrl = (path: string, ss: number, audio: number, sub: number | null, spd: number, br: number, ct: number, st: number) => {
    let url = `http://127.0.0.1:14444/video?path=${encodeURIComponent(path)}&ss=${ss}&audio=0:${audio}&speed=${spd}&brightness=${br}&contrast=${ct}&saturation=${st}`;
    if (sub !== null) url += `&subtitle=0:${sub}`;
    setVideoUrl(url);
  };

  const takeSnapshot = async () => {
    if (videoPath && playerRef.current) {
      const time = playerRef.current.currentTime();
      try {
        const savedPath = await invoke("take_screenshot", { path: videoPath, time });
        alert(`Snapshot saved to: ${savedPath}`);
      } catch (e) {
        alert(`Failed to save snapshot: ${e}`);
      }
    }
  };

  if (isPip) {
    return (
      <div className="pip-player-wrapper" data-tauri-drag-region>
        <VideoPlayer options={{autoplay: true, controls: true, sources: [{src: videoUrl, type: 'video/mp4'}]}} onReady={(p) => playerRef.current = p} />
      </div>
    );
  }

  return (
    <main className="container">
      {!videoUrl ? (
        <div className="welcome-screen">
          <h1>Modern Media Player</h1>
          <div className="history-section">
            <h3>Recent Files</h3>
            {history.map(path => (
              <button key={path} className="history-item" onClick={() => handlePlayPath(path)}>
                {path.split('\\').pop()}
              </button>
            ))}
          </div>
          <button className="open-button" onClick={handleFileOpen}>Open Video File</button>
        </div>
      ) : (
        <div className="player-layout">
          <div className="player-main">
            <div className="player-header">
               <button onClick={() => setVideoUrl(null)}>Back</button>
               <div className="header-actions">
                 <button onClick={takeSnapshot}>Snapshot</button>
                 <button className="pip-trigger" onClick={() => {
                    const time = playerRef.current?.currentTime() || 0;
                    setVideoUrl(null);
                    invoke("create_pip_window", { url: `index.html?mode=pip&url=${encodeURIComponent(videoUrl!)}&time=${time}` });
                 }}>PiP Mode</button>
               </div>
            </div>
            <VideoPlayer options={{autoplay: true, controls: true, responsive: true, fluid: true, sources: [{src: videoUrl, type: 'video/mp4'}]}} onReady={(p) => playerRef.current = p} />
          </div>
          
          <div className="sidebar">
            <div className="sidebar-header">
               <h3>Extended Controls</h3>
               <button className="apply-btn" onClick={() => {
                 if (videoPath && playerRef.current) {
                   updateUrl(videoPath, playerRef.current.currentTime(), selectedAudio, selectedSub, speed, brightness, contrast, saturation);
                 }
               }}>Apply</button>
            </div>
            {/* Same controls as before... */}
            <div className="control-group">
              <label>Playback Speed ({speed}x)</label>
              <input type="range" min="0.5" max="2.0" step="0.25" value={speed} onChange={(e) => setSpeed(parseFloat(e.target.value))} />
            </div>
            <div className="control-group">
              <label>Brightness ({brightness})</label>
              <input type="range" min="-1.0" max="1.0" step="0.1" value={brightness} onChange={(e) => setBrightness(parseFloat(e.target.value))} />
            </div>
            <hr />
            <div className="track-section">
              <h4>Audio Track</h4>
              {metadata?.streams.filter(s => s.codec_type === "audio").map(s => (
                <button key={s.index} className={selectedAudio === s.index ? "active" : ""} onClick={() => {
                  setSelectedAudio(s.index);
                  updateUrl(videoPath!, playerRef.current?.currentTime() || 0, s.index, selectedSub, speed, brightness, contrast, saturation);
                }}>
                  {s.tags?.language || `Track ${s.index}`}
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
