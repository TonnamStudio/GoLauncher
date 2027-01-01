import { useState } from "react";
import {
  Play,
  Pause,
  SkipBack,
  SkipForward,
  Shuffle,
  Repeat,
  Repeat1,
  Volume2,
  VolumeX,
  Loader2,
  Music2,
  X,
  ChevronUp,
  ChevronDown,
} from "lucide-react";
import { formatMusicTime, useMusicStore } from "../stores/musicStore";
import { MusicPage } from "../pages/MusicPage";

export function MusicMiniPlayer() {
  const currentTrack = useMusicStore((s) => s.currentTrack);
  const isPlaying = useMusicStore((s) => s.isPlaying);
  const isLoadingTrack = useMusicStore((s) => s.isLoadingTrack);
  const currentTime = useMusicStore((s) => s.currentTime);
  const duration = useMusicStore((s) => s.duration);
  const volume = useMusicStore((s) => s.volume);
  const muted = useMusicStore((s) => s.muted);
  const shuffle = useMusicStore((s) => s.shuffle);
  const repeatMode = useMusicStore((s) => s.repeatMode);

  const togglePlayPause = useMusicStore((s) => s.togglePlayPause);
  const playNext = useMusicStore((s) => s.playNext);
  const playPrev = useMusicStore((s) => s.playPrev);
  const seekTo = useMusicStore((s) => s.seekTo);
  const setVolume = useMusicStore((s) => s.setVolume);
  const toggleMute = useMusicStore((s) => s.toggleMute);
  const toggleShuffle = useMusicStore((s) => s.toggleShuffle);
  const cycleRepeatMode = useMusicStore((s) => s.cycleRepeatMode);
  const stopPlayback = useMusicStore((s) => s.stopPlayback);

  const [drawerOpen, setDrawerOpen] = useState(false);

  const effectiveDuration = Math.max(duration || currentTrack?.durationSeconds || 0, 1);

  return (
    <>
      {/* Pop-up Music Player Drawer (Slides up when user clicks the bottom bar) */}
      {drawerOpen && (
        <div
          className="fixed inset-0 z-50 bg-black/65 backdrop-blur-sm flex items-end justify-center pt-10"
          onClick={() => setDrawerOpen(false)}
        >
          <div
            className="w-full max-w-6xl h-[85vh] bg-[#0a0d14] border-t border-x border-slate-700/90 rounded-t-2xl shadow-2xl flex flex-col overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            {/* Pop-up Top Handle Bar */}
            <div className="shrink-0 h-11 px-4 bg-[#0d111a] border-b border-slate-800/90 flex items-center justify-between select-none">
              <div className="flex items-center gap-2 text-xs font-extrabold text-white">
                <Music2 className="w-4 h-4 text-emerald-400" />
                <span>Music Player</span>
                <span className="text-[10px] font-semibold text-slate-400">
                  • YouTube Music &amp; Spotify
                </span>
              </div>
              <button
                type="button"
                onClick={() => setDrawerOpen(false)}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 text-xs font-semibold cursor-pointer transition"
                title="Minimize to bottom bar"
              >
                <ChevronDown className="w-3.5 h-3.5" />
                <span>Minimize</span>
              </button>
            </div>

            <div className="flex-1 min-h-0 overflow-hidden">
              <MusicPage />
            </div>
          </div>
        </div>
      )}

      {/* Persistent Bottom Dock Bar */}
      {!currentTrack ? (
        <button
          type="button"
          onClick={() => setDrawerOpen(true)}
          className="shrink-0 h-10 w-full bg-[#0b0f18] hover:bg-[#101625] border-t border-slate-800/95 px-4 flex items-center justify-between gap-3 select-none z-30 cursor-pointer transition group"
          title="Click to open Music Player"
        >
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="w-6 h-6 rounded-md bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center shrink-0">
              <Music2 className="w-3.5 h-3.5 text-emerald-400" />
            </div>
            <span className="text-xs font-bold text-slate-200 group-hover:text-emerald-300 transition">
              Music Player
            </span>
            <span className="text-[11px] text-slate-500 truncate">
              YouTube Music &amp; Spotify — Click to open playlists &amp; play music
            </span>
          </div>
          <div className="inline-flex items-center gap-1.5 text-[11px] font-bold text-emerald-400 shrink-0">
            <span>Open</span>
            <ChevronUp className="w-4 h-4 group-hover:-translate-y-0.5 transition-transform" />
          </div>
        </button>
      ) : (
        <div className="shrink-0 h-16 bg-[#0b0f18] border-t border-slate-800/95 px-4 flex items-center justify-between gap-4 select-none z-30">
          {/* Left: Cover Art + Title (Click to pop up full Music Player) */}
          <button
            type="button"
            onClick={() => setDrawerOpen((o) => !o)}
            className="flex items-center gap-3 min-w-0 w-64 text-left group cursor-pointer"
            title="Click to expand Music Player"
          >
            {currentTrack.thumbnailUrl ? (
              <img
                src={currentTrack.thumbnailUrl}
                alt={currentTrack.title}
                className="w-11 h-11 rounded-lg object-cover border border-slate-700/80 shrink-0"
              />
            ) : (
              <div className="w-11 h-11 rounded-lg bg-slate-900 border border-slate-800 flex items-center justify-center shrink-0">
                <Music2 className="w-5 h-5 text-emerald-400" />
              </div>
            )}
            <div className="min-w-0">
              <div className="text-xs font-bold text-white truncate group-hover:text-emerald-300 transition">
                {currentTrack.title}
              </div>
              <div className="text-[11px] text-slate-400 truncate flex items-center gap-1.5">
                <span
                  className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                    currentTrack.source === "spotify" ? "bg-emerald-400" : "bg-rose-400"
                  }`}
                />
                <span className="truncate">{currentTrack.artist}</span>
              </div>
            </div>
          </button>

          {/* Center: Playback Controls + Seek Bar */}
          <div className="flex-1 max-w-xl flex flex-col items-center gap-1">
            <div className="flex items-center gap-3">
              <button
                type="button"
                onClick={toggleShuffle}
                className={`p-1 rounded-lg transition cursor-pointer ${
                  shuffle ? "text-emerald-400" : "text-slate-500 hover:text-slate-300"
                }`}
                title="Shuffle"
              >
                <Shuffle className="w-3.5 h-3.5" />
              </button>

              <button
                type="button"
                onClick={() => playPrev()}
                className="p-1 text-slate-300 hover:text-white transition cursor-pointer"
                title="Previous"
              >
                <SkipBack className="w-4 h-4 fill-current" />
              </button>

              <button
                type="button"
                onClick={togglePlayPause}
                className="w-8 h-8 rounded-full bg-emerald-500 hover:bg-emerald-400 text-slate-950 flex items-center justify-center shadow-md shadow-emerald-500/20 cursor-pointer transition"
                title={isPlaying ? "Pause" : "Play"}
              >
                {isLoadingTrack ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : isPlaying ? (
                  <Pause className="w-4 h-4 fill-current" />
                ) : (
                  <Play className="w-4 h-4 fill-current ml-0.5" />
                )}
              </button>

              <button
                type="button"
                onClick={() => playNext(false)}
                className="p-1 text-slate-300 hover:text-white transition cursor-pointer"
                title="Next"
              >
                <SkipForward className="w-4 h-4 fill-current" />
              </button>

              <button
                type="button"
                onClick={cycleRepeatMode}
                className={`p-1 rounded-lg transition cursor-pointer ${
                  repeatMode !== "off" ? "text-emerald-400" : "text-slate-500 hover:text-slate-300"
                }`}
                title={`Repeat: ${repeatMode}`}
              >
                {repeatMode === "one" ? (
                  <Repeat1 className="w-3.5 h-3.5" />
                ) : (
                  <Repeat className="w-3.5 h-3.5" />
                )}
              </button>
            </div>

            <div className="w-full flex items-center gap-2">
              <span className="text-[10px] font-mono text-slate-400 w-9 text-right">
                {formatMusicTime(currentTime)}
              </span>
              <input
                type="range"
                min={0}
                max={effectiveDuration}
                step={1}
                value={Math.min(currentTime, effectiveDuration)}
                onChange={(e) => seekTo(Number(e.target.value))}
                className="flex-1 h-1 accent-emerald-500 cursor-pointer bg-slate-800 rounded-lg"
              />
              <span className="text-[10px] font-mono text-slate-400 w-9">
                {formatMusicTime(duration || currentTrack.durationSeconds)}
              </span>
            </div>
          </div>

          {/* Right: Volume + Expand Popup + Stop */}
          <div className="flex items-center gap-2 w-56 justify-end">
            <button
              type="button"
              onClick={toggleMute}
              className="p-1.5 text-slate-400 hover:text-white cursor-pointer"
              title={muted ? "Unmute" : "Mute"}
            >
              {muted || volume === 0 ? (
                <VolumeX className="w-4 h-4 text-rose-400" />
              ) : (
                <Volume2 className="w-4 h-4" />
              )}
            </button>

            <input
              type="range"
              min={0}
              max={1}
              step={0.02}
              value={muted ? 0 : volume}
              onChange={(e) => setVolume(Number(e.target.value))}
              className="w-20 h-1 accent-emerald-500 cursor-pointer"
              title={`Volume ${Math.round((muted ? 0 : volume) * 100)}%`}
            />

            <button
              type="button"
              onClick={() => setDrawerOpen((o) => !o)}
              className="p-1.5 rounded-lg text-emerald-400 hover:text-emerald-300 hover:bg-slate-800/80 cursor-pointer transition"
              title={drawerOpen ? "Minimize Music Player" : "Expand Music Player"}
            >
              {drawerOpen ? (
                <ChevronDown className="w-4 h-4" />
              ) : (
                <ChevronUp className="w-4 h-4" />
              )}
            </button>

            <button
              type="button"
              onClick={stopPlayback}
              className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 hover:bg-slate-800/80 cursor-pointer"
              title="Stop Playback"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>
      )}
    </>
  );
}
