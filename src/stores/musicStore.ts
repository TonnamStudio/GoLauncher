import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type {
  MusicAccountsStatus,
  MusicPlaylist,
  MusicStreamResult,
  MusicTrack,
  RemoteLibraryPlaylist,
} from "../types";

export type RepeatMode = "off" | "all" | "one";
export type PlaybackEngine = "audio" | "embed";

interface MusicStore {
  initialized: boolean;
  playlists: MusicPlaylist[];
  activePlaylistId: string | null;
  queue: MusicTrack[];
  queueIndex: number;
  currentTrack: MusicTrack | null;
  currentPlaylistId: string | null;
  activeEngine: PlaybackEngine;
  isPlaying: boolean;
  isLoadingTrack: boolean;
  currentTime: number;
  duration: number;
  volume: number;
  muted: boolean;
  shuffle: boolean;
  repeatMode: RepeatMode;
  searchQuery: string;
  searchResults: MusicTrack[];
  searching: boolean;
  importing: boolean;
  error: string | null;

  accounts: MusicAccountsStatus;
  signingInProvider: "youtube" | "spotify" | null;
  libraryProvider: "youtube" | "spotify";
  libraryPlaylists: RemoteLibraryPlaylist[];
  loadingLibrary: boolean;
  importingLibraryId: string | null;

  initMusic: () => Promise<void>;
  refreshAccounts: () => Promise<void>;
  signInYouTubeMusic: () => Promise<boolean>;
  signOutYouTubeMusic: () => Promise<void>;
  signInSpotify: () => Promise<boolean>;
  signOutSpotify: () => Promise<void>;
  loadLibrary: (provider: "youtube" | "spotify") => Promise<void>;
  importLibraryPlaylist: (
    item: RemoteLibraryPlaylist,
    autoPlay?: boolean
  ) => Promise<MusicPlaylist | null>;
  setActivePlaylistId: (id: string | null) => void;
  setSearchQuery: (q: string) => void;
  searchTracks: (overrideQuery?: string) => Promise<void>;
  importUrl: (url: string) => Promise<MusicPlaylist | null>;
  refreshPlaylist: (playlistId: string) => Promise<void>;
  createPlaylist: (name: string) => Promise<void>;
  deletePlaylist: (playlistId: string) => Promise<void>;
  addTrackToPlaylist: (playlistId: string, track: MusicTrack) => Promise<void>;
  removeTrackFromPlaylist: (playlistId: string, trackId: string) => Promise<void>;
  playTrack: (track: MusicTrack, queue?: MusicTrack[], playlistId?: string | null) => Promise<void>;
  playPlaylist: (playlist: MusicPlaylist, startIndex?: number, shuffled?: boolean) => Promise<void>;
  enqueueTrack: (track: MusicTrack) => void;
  togglePlayPause: () => void;
  playNext: (autoAdvance?: boolean) => Promise<void>;
  playPrev: () => Promise<void>;
  seekTo: (seconds: number) => void;
  setVolume: (vol: number) => void;
  toggleMute: () => void;
  toggleShuffle: () => void;
  cycleRepeatMode: () => void;
  stopPlayback: () => void;
  clearError: () => void;
}

const STORAGE_VOL_KEY = "golauncher_music_volume";

function readInitialVolume(): number {
  try {
    const raw = localStorage.getItem(STORAGE_VOL_KEY);
    if (raw != null) {
      const n = parseFloat(raw);
      if (!Number.isNaN(n) && n >= 0 && n <= 1) return n;
    }
  } catch {
    // ignore
  }
  return 0.7;
}

// =========================================================================
// Dual Playback Engine:
// 1. Primary: HTML5 <audio> via GoLauncher's ad-free Rust ANDROID_VR proxy
// 2. Seamless Fallback: Official hidden YouTube IFrame Player API (zero 1MB cutoff,
//    plays LOGIN_REQUIRED / bot-checked songs full-length!)
// =========================================================================
let audioEl: HTMLAudioElement | null = null;
let playRequestSeq = 0;

interface YtPlayerLike {
  loadVideoById: (id: string) => void;
  playVideo: () => void;
  pauseVideo: () => void;
  stopVideo: () => void;
  seekTo: (sec: number, allowSeekAhead: boolean) => void;
  setVolume: (vol0to100: number) => void;
  mute: () => void;
  unMute: () => void;
  getCurrentTime: () => number;
  getDuration: () => number;
}

let ytPlayer: YtPlayerLike | null = null;
let ytApiReadyPromise: Promise<void> | null = null;
let ytPlayerReadyPromise: Promise<YtPlayerLike> | null = null;
let ytPollTimer: ReturnType<typeof setInterval> | null = null;

function ensureYouTubeIframeApi(): Promise<void> {
  if (ytApiReadyPromise) return ytApiReadyPromise;
  ytApiReadyPromise = new Promise<void>((resolve) => {
    const w = window as unknown as Record<string, unknown>;
    if (w.YT && (w.YT as Record<string, unknown>).Player) {
      resolve();
      return;
    }
    const prev = w.onYouTubeIframeAPIReady as (() => void) | undefined;
    w.onYouTubeIframeAPIReady = () => {
      if (prev) prev();
      resolve();
    };
    const tag = document.createElement("script");
    tag.src = "https://www.youtube.com/iframe_api";
    tag.async = true;
    document.head.appendChild(tag);
  });
  return ytApiReadyPromise;
}

function startYtTimePoller() {
  if (ytPollTimer) return;
  ytPollTimer = setInterval(() => {
    const st = useMusicStore.getState();
    if (st.activeEngine !== "embed" || !ytPlayer) return;
    try {
      const ct = ytPlayer.getCurrentTime();
      const dur = ytPlayer.getDuration();
      if (Number.isFinite(ct)) {
        useMusicStore.setState({
          currentTime: ct,
          duration: Number.isFinite(dur) && dur > 0 ? dur : st.duration,
        });
      }
    } catch {
      // ignore while initializing
    }
  }, 500);
}

async function ensureYtPlayer(): Promise<YtPlayerLike> {
  if (ytPlayer) return ytPlayer;
  if (ytPlayerReadyPromise) return ytPlayerReadyPromise;

  ytPlayerReadyPromise = (async () => {
    await ensureYouTubeIframeApi();
    let host = document.getElementById("golauncher-yt-embed-host");
    if (!host) {
      host = document.createElement("div");
      host.id = "golauncher-yt-embed-host";
      host.style.position = "fixed";
      host.style.bottom = "0px";
      host.style.right = "0px";
      host.style.width = "200px";
      host.style.height = "112px";
      host.style.opacity = "0.001";
      host.style.pointerEvents = "none";
      host.style.zIndex = "-1";
      const inner = document.createElement("div");
      inner.id = "golauncher-yt-embed-player";
      host.appendChild(inner);
      document.body.appendChild(host);
    }

    const YT = (window as unknown as { YT: { Player: new (id: string, opts: unknown) => YtPlayerLike } }).YT;
    return await new Promise<YtPlayerLike>((resolve) => {
      const player = new YT.Player("golauncher-yt-embed-player", {
        width: "200",
        height: "112",
        playerVars: {
          autoplay: 1,
          controls: 0,
          disablekb: 1,
          fs: 0,
          modestbranding: 1,
          rel: 0,
          playsinline: 1,
        },
        events: {
          onReady: () => {
            ytPlayer = player;
            const st = useMusicStore.getState();
            player.setVolume(Math.round(st.volume * 100));
            if (st.muted) player.mute();
            else player.unMute();
            startYtTimePoller();
            resolve(player);
          },
          onStateChange: (ev: { data: number }) => {
            const st = useMusicStore.getState();
            if (st.activeEngine !== "embed") return;
            // YT.PlayerState: 0=ENDED, 1=PLAYING, 2=PAUSED, 3=BUFFERING
            if (ev.data === 1) {
              useMusicStore.setState({ isPlaying: true, isLoadingTrack: false, error: null });
            } else if (ev.data === 2) {
              useMusicStore.setState({ isPlaying: false });
            } else if (ev.data === 3) {
              useMusicStore.setState({ isLoadingTrack: true });
            } else if (ev.data === 0) {
              useMusicStore.getState().playNext(true);
            }
          },
          onError: (ev: { data: number }) => {
            const st = useMusicStore.getState();
            if (st.activeEngine !== "embed") return;
            // 101 / 150 = uploader blocked external embed -> auto-skip to next song in queue!
            const msg =
              ev.data === 101 || ev.data === 150
                ? `"${st.currentTrack?.title ?? "Track"}" disabled external playback on YouTube — skipping...`
                : `YouTube playback error (${ev.data}) for "${st.currentTrack?.title ?? "Track"}"`;
            useMusicStore.setState({
              isPlaying: false,
              isLoadingTrack: false,
              error: msg,
            });
            if ((ev.data === 101 || ev.data === 150) && st.queue.length > 1) {
              setTimeout(() => {
                if (useMusicStore.getState().currentTrack?.id === st.currentTrack?.id) {
                  useMusicStore.getState().playNext(true);
                }
              }, 1200);
            }
          },
        },
      });
    });
  })();

  return ytPlayerReadyPromise;
}

function pauseYtPlayer() {
  try {
    ytPlayer?.pauseVideo();
  } catch {
    // ignore
  }
}

function stopYtPlayer() {
  try {
    ytPlayer?.stopVideo();
  } catch {
    // ignore
  }
}

async function playViaYouTubeEmbed(videoId: string, seq: number) {
  if (audioEl) {
    audioEl.pause();
    audioEl.removeAttribute("src");
  }
  useMusicStore.setState({ activeEngine: "embed", isLoadingTrack: true, error: null });
  const player = await ensureYtPlayer();
  if (seq !== playRequestSeq) return;
  const st = useMusicStore.getState();
  player.setVolume(Math.round(st.volume * 100));
  if (st.muted) player.mute();
  else player.unMute();
  player.loadVideoById(videoId);
}

function getAudioElement(): HTMLAudioElement {
  if (!audioEl) {
    audioEl = new Audio();
    audioEl.preload = "auto";
    audioEl.volume = readInitialVolume();

    audioEl.addEventListener("timeupdate", () => {
      if (!audioEl || useMusicStore.getState().activeEngine !== "audio") return;
      useMusicStore.setState({
        currentTime: audioEl.currentTime || 0,
        duration:
          Number.isFinite(audioEl.duration) && audioEl.duration > 0
            ? audioEl.duration
            : useMusicStore.getState().duration,
      });
    });

    audioEl.addEventListener("loadedmetadata", () => {
      if (!audioEl || useMusicStore.getState().activeEngine !== "audio") return;
      if (Number.isFinite(audioEl.duration) && audioEl.duration > 0) {
        useMusicStore.setState({ duration: audioEl.duration });
      }
    });

    audioEl.addEventListener("play", () => {
      if (useMusicStore.getState().activeEngine !== "audio") return;
      useMusicStore.setState({ isPlaying: true, isLoadingTrack: false, error: null });
    });

    audioEl.addEventListener("pause", () => {
      if (useMusicStore.getState().activeEngine !== "audio") return;
      useMusicStore.setState({ isPlaying: false });
    });

    audioEl.addEventListener("ended", () => {
      if (useMusicStore.getState().activeEngine !== "audio") return;
      useMusicStore.getState().playNext(true);
    });

    audioEl.addEventListener("error", () => {
      if (!audioEl || !audioEl.getAttribute("src")) return;
      const st = useMusicStore.getState();
      if (st.activeEngine !== "audio") return;
      const code = audioEl.error?.code;
      if (code === 1) return; // MEDIA_ERR_ABORTED (normal track switch)

      // Seamless automatic failover from direct audio proxy -> Official YouTube IFrame Player!
      if (st.currentTrack?.youtubeId) {
        const curSeq = playRequestSeq;
        playViaYouTubeEmbed(st.currentTrack.youtubeId, curSeq).catch(() => {
          useMusicStore.setState({
            isPlaying: false,
            isLoadingTrack: false,
            error: `Playback interrupted for "${st.currentTrack?.title ?? "Track"}". Click play or skip to retry.`,
          });
        });
        return;
      }

      if (st.currentTrack && !st.isLoadingTrack) {
        useMusicStore.setState({
          isPlaying: false,
          isLoadingTrack: false,
          error: `Playback interrupted for "${st.currentTrack.title}" (code ${code ?? "unknown"}). Click play or skip to retry.`,
        });
      }
    });
  }
  return audioEl;
}

export const useMusicStore = create<MusicStore>((set, get) => ({
  initialized: false,
  playlists: [],
  activePlaylistId: null,
  queue: [],
  queueIndex: -1,
  currentTrack: null,
  currentPlaylistId: null,
  activeEngine: "audio",
  isPlaying: false,
  isLoadingTrack: false,
  currentTime: 0,
  duration: 0,
  volume: readInitialVolume(),
  muted: false,
  shuffle: false,
  repeatMode: "all",
  searchQuery: "",
  searchResults: [],
  searching: false,
  importing: false,
  error: null,

  accounts: {
    youtubeMusic: { connected: false },
    spotify: { connected: false },
  },
  signingInProvider: null,
  libraryProvider: "youtube",
  libraryPlaylists: [],
  loadingLibrary: false,
  importingLibraryId: null,

  initMusic: async () => {
    if (get().initialized) return;
    try {
      const [playlists, accounts] = await Promise.all([
        invoke<MusicPlaylist[]>("list_music_playlists"),
        invoke<MusicAccountsStatus>("get_music_accounts_status"),
      ]);
      set({
        initialized: true,
        playlists,
        accounts,
        activePlaylistId: playlists[0]?.id ?? null,
      });
    } catch {
      set({ initialized: true });
    }
  },

  refreshAccounts: async () => {
    try {
      const accounts = await invoke<MusicAccountsStatus>("get_music_accounts_status");
      set({ accounts });
    } catch {
      // ignore
    }
  },

  signInYouTubeMusic: async () => {
    set({ signingInProvider: "youtube", error: null });
    try {
      const accounts = await invoke<MusicAccountsStatus>("sign_in_youtube_music");
      set({ accounts, signingInProvider: null, libraryProvider: "youtube" });
      await get().loadLibrary("youtube");
      return true;
    } catch (err) {
      set({ signingInProvider: null, error: String(err) });
      return false;
    }
  },

  signOutYouTubeMusic: async () => {
    try {
      const accounts = await invoke<MusicAccountsStatus>("sign_out_youtube_music");
      set((s) => ({
        accounts,
        libraryPlaylists: s.libraryProvider === "youtube" ? [] : s.libraryPlaylists,
      }));
    } catch (err) {
      set({ error: String(err) });
    }
  },

  signInSpotify: async () => {
    set({ signingInProvider: "spotify", error: null });
    try {
      const accounts = await invoke<MusicAccountsStatus>("sign_in_spotify");
      set({ accounts, signingInProvider: null, libraryProvider: "spotify" });
      await get().loadLibrary("spotify");
      return true;
    } catch (err) {
      set({ signingInProvider: null, error: String(err) });
      return false;
    }
  },

  signOutSpotify: async () => {
    try {
      const accounts = await invoke<MusicAccountsStatus>("sign_out_spotify");
      set((s) => ({
        accounts,
        libraryPlaylists: s.libraryProvider === "spotify" ? [] : s.libraryPlaylists,
      }));
    } catch (err) {
      set({ error: String(err) });
    }
  },

  loadLibrary: async (provider) => {
    set({ libraryProvider: provider, loadingLibrary: true, error: null });
    try {
      const libraryPlaylists = await invoke<RemoteLibraryPlaylist[]>("list_music_library", {
        provider,
      });
      set({ libraryPlaylists, loadingLibrary: false });
    } catch (err) {
      set({ loadingLibrary: false, libraryPlaylists: [], error: String(err) });
    }
  },

  importLibraryPlaylist: async (item, autoPlay = false) => {
    set({ importingLibraryId: item.id, error: null });
    try {
      const imported = await invoke<MusicPlaylist>("import_music_library_playlist", {
        provider: item.source,
        playlistId: item.id,
        nameHint: item.name,
        coverHint: item.coverUrl ?? null,
      });
      const playlists = await invoke<MusicPlaylist[]>("list_music_playlists");
      set({
        importingLibraryId: null,
        playlists,
        activePlaylistId: imported.id,
      });
      if (autoPlay && imported.tracks.length > 0) {
        await get().playPlaylist(imported, 0, false);
      }
      return imported;
    } catch (err) {
      set({ importingLibraryId: null, error: String(err) });
      return null;
    }
  },

  setActivePlaylistId: (id) => set({ activePlaylistId: id }),

  setSearchQuery: (q) => set({ searchQuery: q }),

  searchTracks: async (overrideQuery) => {
    const q = (overrideQuery ?? get().searchQuery).trim();
    if (!q) return;
    set({ searching: true, error: null, searchQuery: q });
    try {
      const results = await invoke<MusicTrack[]>("search_music_tracks", { query: q });
      set({ searchResults: results, searching: false });
    } catch (err) {
      set({ searching: false, error: String(err) });
    }
  },

  importUrl: async (url) => {
    const clean = url.trim();
    if (!clean) return null;
    set({ importing: true, error: null });
    try {
      const imported = await invoke<MusicPlaylist>("import_music_url", { url: clean });
      const playlists = await invoke<MusicPlaylist[]>("list_music_playlists");
      set({
        importing: false,
        playlists,
        activePlaylistId: imported.id,
      });
      return imported;
    } catch (err) {
      set({ importing: false, error: String(err) });
      return null;
    }
  },

  refreshPlaylist: async (playlistId) => {
    const target = get().playlists.find((p) => p.id === playlistId);
    if (!target?.sourceUrl) return;
    await get().importUrl(target.sourceUrl);
  },

  createPlaylist: async (name) => {
    try {
      const playlists = await invoke<MusicPlaylist[]>("create_custom_music_playlist", { name });
      set({ playlists, activePlaylistId: playlists[0]?.id ?? null });
    } catch (err) {
      set({ error: String(err) });
    }
  },

  deletePlaylist: async (playlistId) => {
    try {
      const playlists = await invoke<MusicPlaylist[]>("delete_music_playlist", { playlistId });
      const curActive = get().activePlaylistId;
      set({
        playlists,
        activePlaylistId: curActive === playlistId ? playlists[0]?.id ?? null : curActive,
      });
    } catch (err) {
      set({ error: String(err) });
    }
  },

  addTrackToPlaylist: async (playlistId, track) => {
    try {
      const playlists = await invoke<MusicPlaylist[]>("add_track_to_music_playlist", {
        playlistId,
        track,
      });
      set({ playlists });
    } catch (err) {
      set({ error: String(err) });
    }
  },

  removeTrackFromPlaylist: async (playlistId, trackId) => {
    try {
      const playlists = await invoke<MusicPlaylist[]>("remove_track_from_music_playlist", {
        playlistId,
        trackId,
      });
      set({ playlists });
    } catch (err) {
      set({ error: String(err) });
    }
  },

  playTrack: async (track, nextQueue, playlistId) => {
    const seq = ++playRequestSeq;
    const queue = nextQueue && nextQueue.length > 0 ? nextQueue : [track];
    const idx = Math.max(
      0,
      queue.findIndex((t) => t.id === track.id)
    );

    const audio = getAudioElement();
    audio.pause();
    pauseYtPlayer();

    set({
      queue,
      queueIndex: idx,
      currentTrack: track,
      currentPlaylistId: playlistId ?? get().currentPlaylistId,
      isLoadingTrack: true,
      isPlaying: false,
      currentTime: 0,
      duration: track.durationSeconds || 0,
      error: null,
    });

    try {
      const res = await invoke<MusicStreamResult>("resolve_music_stream", {
        track,
        playlistId: playlistId ?? null,
      });
      if (seq !== playRequestSeq) return;

      const hydratedTrack: MusicTrack = {
        ...track,
        youtubeId: res.youtubeId,
        durationSeconds: res.durationSeconds || track.durationSeconds,
        thumbnailUrl: track.thumbnailUrl || res.thumbnailUrl,
      };

      const updatedQueue = get().queue.map((t) => (t.id === track.id ? hydratedTrack : t));
      set({
        currentTrack: hydratedTrack,
        queue: updatedQueue,
        duration: hydratedTrack.durationSeconds || 0,
      });

      if (res.playbackMode === "embed" || !res.streamUrl) {
        await playViaYouTubeEmbed(res.youtubeId, seq);
      } else {
        set({ activeEngine: "audio" });
        audio.src = res.streamUrl;
        audio.volume = get().muted ? 0 : get().volume;
        try {
          await audio.play();
          set({ isPlaying: true, isLoadingTrack: false });
        } catch {
          if (seq === playRequestSeq) {
            await playViaYouTubeEmbed(res.youtubeId, seq);
          }
        }
      }
    } catch (err) {
      if (seq !== playRequestSeq) return;
      set({
        isLoadingTrack: false,
        isPlaying: false,
        error: String(err),
      });
    }
  },

  playPlaylist: async (playlist, startIndex = 0, shuffled = false) => {
    if (!playlist.tracks.length) return;
    const tracks = [...playlist.tracks];
    if (shuffled) {
      for (let i = tracks.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [tracks[i], tracks[j]] = [tracks[j], tracks[i]];
      }
      set({ shuffle: true });
    }
    const target = tracks[Math.min(startIndex, tracks.length - 1)];
    await get().playTrack(target, tracks, playlist.id);
  },

  enqueueTrack: (track) => {
    const st = get();
    if (!st.currentTrack) {
      get().playTrack(track, [track], null);
      return;
    }
    if (st.queue.some((t) => t.id === track.id)) return;
    set({ queue: [...st.queue, track] });
  },

  togglePlayPause: () => {
    const st = get();
    if (!st.currentTrack) return;
    if (st.activeEngine === "embed") {
      if (st.isPlaying) {
        pauseYtPlayer();
        set({ isPlaying: false });
      } else {
        ytPlayer?.playVideo();
        set({ isPlaying: true });
      }
      return;
    }
    const audio = getAudioElement();
    if (st.isPlaying) {
      audio.pause();
    } else if (audio.src) {
      audio.play().catch(() => {
        if (st.currentTrack?.youtubeId) {
          playViaYouTubeEmbed(st.currentTrack.youtubeId, playRequestSeq).catch(() => {});
        }
      });
    } else {
      get().playTrack(st.currentTrack, st.queue, st.currentPlaylistId);
    }
  },

  playNext: async (autoAdvance = false) => {
    const st = get();
    if (st.queue.length === 0) return;

    if (autoAdvance && st.repeatMode === "one" && st.currentTrack) {
      if (st.activeEngine === "embed") {
        ytPlayer?.seekTo(0, true);
        ytPlayer?.playVideo();
      } else {
        const audio = getAudioElement();
        audio.currentTime = 0;
        audio.play().catch(() => {});
      }
      return;
    }

    let nextIdx: number;
    if (st.shuffle && st.queue.length > 1) {
      do {
        nextIdx = Math.floor(Math.random() * st.queue.length);
      } while (nextIdx === st.queueIndex);
    } else {
      nextIdx = st.queueIndex + 1;
      if (nextIdx >= st.queue.length) {
        if (st.repeatMode === "all" || !autoAdvance) {
          nextIdx = 0;
        } else {
          set({ isPlaying: false });
          return;
        }
      }
    }

    const nextTrack = st.queue[nextIdx];
    if (nextTrack) {
      await get().playTrack(nextTrack, st.queue, st.currentPlaylistId);
    }
  },

  playPrev: async () => {
    const st = get();
    if (st.queue.length === 0) return;
    if (st.currentTime > 4) {
      get().seekTo(0);
      return;
    }
    const prevIdx = st.queueIndex <= 0 ? st.queue.length - 1 : st.queueIndex - 1;
    const prevTrack = st.queue[prevIdx];
    if (prevTrack) {
      await get().playTrack(prevTrack, st.queue, st.currentPlaylistId);
    }
  },

  seekTo: (seconds) => {
    if (!Number.isFinite(seconds)) return;
    const clamped = Math.max(0, seconds);
    if (get().activeEngine === "embed") {
      try {
        ytPlayer?.seekTo(clamped, true);
        set({ currentTime: clamped });
      } catch {
        // ignore
      }
      return;
    }
    const audio = getAudioElement();
    try {
      audio.currentTime = clamped;
      set({ currentTime: clamped });
    } catch {
      // ignore
    }
  },

  setVolume: (vol) => {
    const clamped = Math.max(0, Math.min(1, vol));
    const audio = getAudioElement();
    audio.volume = clamped;
    try {
      ytPlayer?.setVolume(Math.round(clamped * 100));
      if (clamped === 0) ytPlayer?.mute();
      else ytPlayer?.unMute();
    } catch {
      // ignore
    }
    try {
      localStorage.setItem(STORAGE_VOL_KEY, String(clamped));
    } catch {
      // ignore
    }
    set({ volume: clamped, muted: clamped === 0 });
  },

  toggleMute: () => {
    const st = get();
    const audio = getAudioElement();
    const nextMuted = !st.muted;
    audio.volume = nextMuted ? 0 : st.volume;
    try {
      if (nextMuted) ytPlayer?.mute();
      else ytPlayer?.unMute();
    } catch {
      // ignore
    }
    set({ muted: nextMuted });
  },

  toggleShuffle: () => set((s) => ({ shuffle: !s.shuffle })),

  cycleRepeatMode: () =>
    set((s) => ({
      repeatMode: s.repeatMode === "off" ? "all" : s.repeatMode === "all" ? "one" : "off",
    })),

  stopPlayback: () => {
    playRequestSeq++;
    const audio = getAudioElement();
    audio.pause();
    audio.removeAttribute("src");
    audio.load();
    stopYtPlayer();
    set({
      currentTrack: null,
      isPlaying: false,
      isLoadingTrack: false,
      currentTime: 0,
      duration: 0,
    });
  },

  clearError: () => set({ error: null }),
}));

export function formatMusicTime(secs: number): string {
  if (!secs || !Number.isFinite(secs) || secs < 0) return "0:00";
  const s = Math.floor(secs);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const rem = s % 60;
  if (h > 0) {
    return `${h}:${String(m).padStart(2, "0")}:${String(rem).padStart(2, "0")}`;
  }
  return `${m}:${String(rem).padStart(2, "0")}`;
}
