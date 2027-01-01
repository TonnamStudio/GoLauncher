import { useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Music2,
  Search,
  Link2,
  Play,
  Pause,
  Shuffle,
  Plus,
  Trash2,
  RefreshCw,
  Loader2,
  ListMusic,
  ExternalLink,
  ListPlus,
  AlertCircle,
  Disc3,
  LogIn,
  LogOut,
  Library,
  Heart,
  Download,
} from "lucide-react";
import { useMusicStore } from "../stores/musicStore";
import { useLauncherStore } from "../stores/launcherStore";
import type { MusicTrack } from "../types";

export function MusicPage() {
  const playlists = useMusicStore((s) => s.playlists);
  const activePlaylistId = useMusicStore((s) => s.activePlaylistId);
  const currentTrack = useMusicStore((s) => s.currentTrack);
  const isPlaying = useMusicStore((s) => s.isPlaying);
  const isLoadingTrack = useMusicStore((s) => s.isLoadingTrack);
  const searchQuery = useMusicStore((s) => s.searchQuery);
  const searchResults = useMusicStore((s) => s.searchResults);
  const searching = useMusicStore((s) => s.searching);
  const importing = useMusicStore((s) => s.importing);
  const error = useMusicStore((s) => s.error);
  const accounts = useMusicStore((s) => s.accounts);
  const signingInProvider = useMusicStore((s) => s.signingInProvider);
  const libraryProvider = useMusicStore((s) => s.libraryProvider);
  const libraryPlaylists = useMusicStore((s) => s.libraryPlaylists);
  const loadingLibrary = useMusicStore((s) => s.loadingLibrary);
  const importingLibraryId = useMusicStore((s) => s.importingLibraryId);

  const initMusic = useMusicStore((s) => s.initMusic);
  const signInYouTubeMusic = useMusicStore((s) => s.signInYouTubeMusic);
  const signOutYouTubeMusic = useMusicStore((s) => s.signOutYouTubeMusic);
  const signInSpotify = useMusicStore((s) => s.signInSpotify);
  const signOutSpotify = useMusicStore((s) => s.signOutSpotify);
  const loadLibrary = useMusicStore((s) => s.loadLibrary);
  const importLibraryPlaylist = useMusicStore((s) => s.importLibraryPlaylist);
  const setActivePlaylistId = useMusicStore((s) => s.setActivePlaylistId);
  const setSearchQuery = useMusicStore((s) => s.setSearchQuery);
  const searchTracks = useMusicStore((s) => s.searchTracks);
  const importUrl = useMusicStore((s) => s.importUrl);
  const refreshPlaylist = useMusicStore((s) => s.refreshPlaylist);
  const createPlaylist = useMusicStore((s) => s.createPlaylist);
  const deletePlaylist = useMusicStore((s) => s.deletePlaylist);
  const addTrackToPlaylist = useMusicStore((s) => s.addTrackToPlaylist);
  const removeTrackFromPlaylist = useMusicStore((s) => s.removeTrackFromPlaylist);
  const playTrack = useMusicStore((s) => s.playTrack);
  const playPlaylist = useMusicStore((s) => s.playPlaylist);
  const enqueueTrack = useMusicStore((s) => s.enqueueTrack);
  const togglePlayPause = useMusicStore((s) => s.togglePlayPause);
  const clearError = useMusicStore((s) => s.clearError);

  const showToast = useLauncherStore((s) => s.showToast);

  const [mode, setMode] = useState<"playlists" | "library" | "search">("playlists");
  const [urlInput, setUrlInput] = useState("");
  const [newPlaylistName, setNewPlaylistName] = useState("");
  const [showNewPlaylist, setShowNewPlaylist] = useState(false);
  const [addMenuTrackId, setAddMenuTrackId] = useState<string | null>(null);

  useEffect(() => {
    initMusic();
  }, []);

  const activePlaylist = playlists.find((p) => p.id === activePlaylistId) ?? playlists[0] ?? null;

  const handleImportSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!urlInput.trim()) return;
    const imported = await importUrl(urlInput.trim());
    if (imported) {
      setUrlInput("");
      setMode("playlists");
      showToast(
        `Imported "${imported.name}" (${imported.tracks.length} track${imported.tracks.length === 1 ? "" : "s"})`,
        "success"
      );
    }
  };

  const handleSearchSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!searchQuery.trim()) return;
    setMode("search");
    await searchTracks(searchQuery);
  };

  const handleCreateCustomPlaylist = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newPlaylistName.trim()) return;
    await createPlaylist(newPlaylistName.trim());
    setNewPlaylistName("");
    setShowNewPlaylist(false);
    setMode("playlists");
    showToast("Custom playlist created", "success");
  };

  const handlePlayOrToggle = (track: MusicTrack, list: MusicTrack[], plId: string | null) => {
    if (currentTrack?.id === track.id) {
      togglePlayPause();
    } else {
      playTrack(track, list, plId);
    }
  };

  const sourceBadge = (source: string) => {
    if (source === "spotify") {
      return (
        <span className="text-[10px] font-bold px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 border border-emerald-500/35">
          Spotify
        </span>
      );
    }
    if (source === "youtube") {
      return (
        <span className="text-[10px] font-bold px-2 py-0.5 rounded-full bg-rose-500/15 text-rose-300 border border-rose-500/35">
          YouTube Music
        </span>
      );
    }
    return (
      <span className="text-[10px] font-bold px-2 py-0.5 rounded-full bg-violet-500/15 text-violet-300 border border-violet-500/35">
        Custom
      </span>
    );
  };

  return (
    <div className="h-full flex flex-col">
      {/* Header + Import URL & Search Bar */}
      <div className="shrink-0 border-b border-slate-800/90 bg-[#0d1119] px-6 py-4 space-y-3.5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-xl font-extrabold text-white tracking-tight flex items-center gap-2">
              <Music2 className="w-5 h-5 text-emerald-400" />
              Music Player
            </h1>
            <p className="text-xs text-slate-400">
              Sign in to YouTube Music or Spotify to sync your private playlists &amp; Liked Songs, or paste any playlist URL
            </p>
          </div>

          <div className="flex items-center bg-slate-950 border border-slate-800 rounded-xl p-1">
            <button
              type="button"
              onClick={() => setMode("playlists")}
              className={`px-3 py-1.5 rounded-lg text-xs font-bold cursor-pointer transition ${
                mode === "playlists"
                  ? "bg-emerald-500 text-slate-950"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              My Playlists ({playlists.length})
            </button>
            <button
              type="button"
              onClick={() => {
                setMode("library");
                if (accounts.youtubeMusic.connected && libraryProvider === "youtube") {
                  loadLibrary("youtube");
                } else if (accounts.spotify.connected) {
                  loadLibrary("spotify");
                } else if (accounts.youtubeMusic.connected) {
                  loadLibrary("youtube");
                }
              }}
              className={`px-3 py-1.5 rounded-lg text-xs font-bold cursor-pointer transition flex items-center gap-1.5 ${
                mode === "library"
                  ? "bg-emerald-500 text-slate-950"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Library className="w-3.5 h-3.5" />
              Account Library
            </button>
            <button
              type="button"
              onClick={() => setMode("search")}
              className={`px-3 py-1.5 rounded-lg text-xs font-bold cursor-pointer transition ${
                mode === "search"
                  ? "bg-emerald-500 text-slate-950"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              Search Songs
            </button>
          </div>
        </div>

        {/* Connected Music Accounts Strip (YouTube Music & Spotify 1-Click Login) */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
          {/* YouTube Music Account Card */}
          <div className="rounded-xl border border-slate-800 bg-[#101521] px-3.5 py-2.5 flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5 min-w-0">
              {accounts.youtubeMusic.connected && accounts.youtubeMusic.avatarUrl ? (
                <img
                  src={accounts.youtubeMusic.avatarUrl}
                  alt="YouTube Music"
                  className="w-8 h-8 rounded-full object-cover border border-rose-500/40 shrink-0"
                />
              ) : (
                <div className="w-8 h-8 rounded-full bg-rose-500/15 border border-rose-500/35 flex items-center justify-center shrink-0">
                  <Music2 className="w-4 h-4 text-rose-400" />
                </div>
              )}
              <div className="min-w-0">
                <div className="text-xs font-extrabold text-white flex items-center gap-1.5">
                  <span className="truncate">
                    {accounts.youtubeMusic.connected
                      ? accounts.youtubeMusic.displayName || "YouTube Music"
                      : "YouTube Music"}
                  </span>
                  {accounts.youtubeMusic.connected && (
                    <span className="text-[9px] font-bold px-1.5 py-0.5 rounded bg-rose-500/20 text-rose-300">
                      Connected
                    </span>
                  )}
                </div>
                <div className="text-[11px] text-slate-400 truncate">
                  {accounts.youtubeMusic.connected
                    ? accounts.youtubeMusic.handle || "Liked Music & Private Playlists unlocked"
                    : "Sign in to access Liked Music & private playlists"}
                </div>
              </div>
            </div>

            <div className="flex items-center gap-1.5 shrink-0">
              {accounts.youtubeMusic.connected ? (
                <>
                  <button
                    type="button"
                    onClick={() => {
                      setMode("library");
                      loadLibrary("youtube");
                    }}
                    className="px-2.5 py-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/40 text-rose-200 text-[11px] font-bold cursor-pointer transition"
                  >
                    My Library
                  </button>
                  <button
                    type="button"
                    onClick={async () => {
                      await signOutYouTubeMusic();
                      showToast("Signed out of YouTube Music", "info");
                    }}
                    className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-400 hover:text-rose-300 cursor-pointer"
                    title="Sign out of YouTube Music"
                  >
                    <LogOut className="w-3.5 h-3.5" />
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  disabled={signingInProvider !== null}
                  onClick={async () => {
                    const ok = await signInYouTubeMusic();
                    if (ok) {
                      setMode("library");
                      showToast("Signed in to YouTube Music!", "success");
                    }
                  }}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-rose-500 hover:bg-rose-400 disabled:opacity-50 text-white text-[11px] font-extrabold cursor-pointer transition"
                >
                  {signingInProvider === "youtube" ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <LogIn className="w-3.5 h-3.5" />
                  )}
                  <span>{signingInProvider === "youtube" ? "Signing in..." : "Sign in"}</span>
                </button>
              )}
            </div>
          </div>

          {/* Spotify Account Card */}
          <div className="rounded-xl border border-slate-800 bg-[#101521] px-3.5 py-2.5 flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5 min-w-0">
              {accounts.spotify.connected && accounts.spotify.avatarUrl ? (
                <img
                  src={accounts.spotify.avatarUrl}
                  alt="Spotify"
                  className="w-8 h-8 rounded-full object-cover border border-emerald-500/40 shrink-0"
                />
              ) : (
                <div className="w-8 h-8 rounded-full bg-emerald-500/15 border border-emerald-500/35 flex items-center justify-center shrink-0">
                  <Disc3 className="w-4 h-4 text-emerald-400" />
                </div>
              )}
              <div className="min-w-0">
                <div className="text-xs font-extrabold text-white flex items-center gap-1.5">
                  <span className="truncate">
                    {accounts.spotify.connected
                      ? accounts.spotify.displayName || "Spotify"
                      : "Spotify"}
                  </span>
                  {accounts.spotify.connected && (
                    <span className="text-[9px] font-bold px-1.5 py-0.5 rounded bg-emerald-500/20 text-emerald-300">
                      Connected
                    </span>
                  )}
                </div>
                <div className="text-[11px] text-slate-400 truncate">
                  {accounts.spotify.connected
                    ? "Liked Songs & Private Playlists unlocked"
                    : "Sign in to sync your Spotify library & Liked Songs"}
                </div>
              </div>
            </div>

            <div className="flex items-center gap-1.5 shrink-0">
              {accounts.spotify.connected ? (
                <>
                  <button
                    type="button"
                    onClick={() => {
                      setMode("library");
                      loadLibrary("spotify");
                    }}
                    className="px-2.5 py-1.5 rounded-lg bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/40 text-emerald-200 text-[11px] font-bold cursor-pointer transition"
                  >
                    My Library
                  </button>
                  <button
                    type="button"
                    disabled={signingInProvider !== null}
                    onClick={async () => {
                      const ok = await signInSpotify();
                      if (ok) {
                        setMode("library");
                        showToast("Spotify session refreshed!", "success");
                      }
                    }}
                    className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-300 hover:text-emerald-300 cursor-pointer"
                    title="Reconnect / Refresh Spotify Session"
                  >
                    <RefreshCw
                      className={`w-3.5 h-3.5 ${
                        signingInProvider === "spotify" ? "animate-spin" : ""
                      }`}
                    />
                  </button>
                  <button
                    type="button"
                    onClick={async () => {
                      await signOutSpotify();
                      showToast("Signed out of Spotify", "info");
                    }}
                    className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-400 hover:text-rose-300 cursor-pointer"
                    title="Sign out of Spotify"
                  >
                    <LogOut className="w-3.5 h-3.5" />
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  disabled={signingInProvider !== null}
                  onClick={async () => {
                    const ok = await signInSpotify();
                    if (ok) {
                      setMode("library");
                      showToast("Signed in to Spotify!", "success");
                    }
                  }}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 text-[11px] font-extrabold cursor-pointer transition"
                >
                  {signingInProvider === "spotify" ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <LogIn className="w-3.5 h-3.5" />
                  )}
                  <span>{signingInProvider === "spotify" ? "Signing in..." : "Sign in"}</span>
                </button>
              )}
            </div>
          </div>
        </div>

        {/* Dual Action Bar: Import Playlist URL + Search YouTube Music */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-2.5">
          <form onSubmit={handleImportSubmit} className="flex items-center gap-2">
            <div className="relative flex-1">
              <Link2 className="w-4 h-4 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={urlInput}
                onChange={(e) => setUrlInput(e.target.value)}
                placeholder="Paste YouTube Music / YouTube / Spotify playlist or song URL..."
                className="w-full pl-9 pr-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-emerald-500"
              />
            </div>
            <button
              type="submit"
              disabled={importing || !urlInput.trim()}
              className="shrink-0 flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-45 text-slate-950 font-extrabold text-xs cursor-pointer transition"
            >
              {importing ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <Plus className="w-3.5 h-3.5 stroke-[2.5]" />
              )}
              <span>{importing ? "Importing..." : "Import URL"}</span>
            </button>
          </form>

          <form onSubmit={handleSearchSubmit} className="flex items-center gap-2">
            <div className="relative flex-1">
              <Search className="w-4 h-4 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Search songs on YouTube Music (e.g. C418 Sweden, Lo-fi beats)..."
                className="w-full pl-9 pr-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:border-cyan-500"
              />
            </div>
            <button
              type="submit"
              disabled={searching || !searchQuery.trim()}
              className="shrink-0 flex items-center gap-1.5 px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 disabled:opacity-45 text-slate-100 font-bold text-xs cursor-pointer transition"
            >
              {searching ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin text-cyan-400" />
              ) : (
                <Search className="w-3.5 h-3.5 text-cyan-400" />
              )}
              <span>Search</span>
            </button>
          </form>
        </div>

        {error && (
          <div className="rounded-xl bg-rose-950/50 border border-rose-500/40 px-3.5 py-2 flex items-center justify-between gap-2 text-xs text-rose-200">
            <div className="flex items-center gap-2 min-w-0">
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
              <span className="truncate">{error}</span>
            </div>
            <button
              type="button"
              onClick={clearError}
              className="text-rose-300 hover:text-white font-semibold shrink-0 cursor-pointer"
            >
              Dismiss
            </button>
          </div>
        )}
      </div>

      {/* Main Content */}
      <div className="flex-1 min-h-0 flex overflow-hidden">
        {/* Left Sidebar: Saved Playlists */}
        <aside className="w-64 shrink-0 border-r border-slate-800/80 bg-[#0c1018] p-3 flex flex-col gap-2.5 overflow-y-auto">
          <div className="flex items-center justify-between px-1">
            <span className="text-[11px] font-bold uppercase tracking-wider text-slate-500">
              Playlists
            </span>
            <button
              type="button"
              onClick={() => setShowNewPlaylist((v) => !v)}
              className="text-[11px] font-bold text-emerald-400 hover:text-emerald-300 flex items-center gap-1 cursor-pointer"
            >
              <Plus className="w-3 h-3" />
              New
            </button>
          </div>

          {showNewPlaylist && (
            <form onSubmit={handleCreateCustomPlaylist} className="flex gap-1.5">
              <input
                type="text"
                autoFocus
                value={newPlaylistName}
                onChange={(e) => setNewPlaylistName(e.target.value)}
                placeholder="Playlist name..."
                className="flex-1 min-w-0 px-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white focus:outline-none focus:border-emerald-500"
              />
              <button
                type="submit"
                className="px-2.5 py-1.5 rounded-lg bg-emerald-500 text-slate-950 text-xs font-bold cursor-pointer"
              >
                Add
              </button>
            </form>
          )}

          {playlists.length === 0 ? (
            <div className="rounded-xl border border-dashed border-slate-800 p-4 text-center space-y-1.5 mt-2">
              <ListMusic className="w-6 h-6 text-slate-600 mx-auto" />
              <div className="text-xs font-bold text-slate-300">No playlists yet</div>
              <p className="text-[11px] text-slate-500">
                Paste a Spotify or YouTube Music playlist link above, or create a custom playlist.
              </p>
            </div>
          ) : (
            <div className="space-y-1.5">
              {playlists.map((pl) => {
                const selected = mode === "playlists" && activePlaylist?.id === pl.id;
                return (
                  <button
                    key={pl.id}
                    type="button"
                    onClick={() => {
                      setActivePlaylistId(pl.id);
                      setMode("playlists");
                    }}
                    className={`w-full rounded-xl p-2 flex items-center gap-2.5 text-left transition cursor-pointer border ${
                      selected
                        ? "bg-emerald-500/15 border-emerald-500/40 text-white"
                        : "bg-slate-900/50 border-transparent hover:bg-slate-900 text-slate-300"
                    }`}
                  >
                    {pl.coverUrl ? (
                      <img
                        src={pl.coverUrl}
                        alt={pl.name}
                        className="w-10 h-10 rounded-lg object-cover shrink-0 border border-slate-800"
                      />
                    ) : (
                      <div className="w-10 h-10 rounded-lg bg-slate-800 flex items-center justify-center shrink-0">
                        <Disc3 className="w-5 h-5 text-slate-400" />
                      </div>
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="text-xs font-bold truncate">{pl.name}</div>
                      <div className="text-[10px] text-slate-400 flex items-center gap-1.5 mt-0.5">
                        <span
                          className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                            pl.source === "spotify"
                              ? "bg-emerald-400"
                              : pl.source === "youtube"
                              ? "bg-rose-400"
                              : "bg-violet-400"
                          }`}
                        />
                        <span>{pl.tracks.length} tracks</span>
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </aside>

        {/* Right Panel: Active Playlist, Account Library, or Search Results */}
        <div className="flex-1 overflow-y-auto p-6">
          {mode === "library" ? (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h2 className="text-sm font-extrabold text-white flex items-center gap-2">
                    <Library className="w-4 h-4 text-emerald-400" />
                    Your Connected Account Library
                  </h2>
                  <p className="text-xs text-slate-400">
                    Import your personal playlists (including Private Playlists &amp; Liked Songs) straight into GoLauncher
                  </p>
                </div>

                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => loadLibrary("youtube")}
                    disabled={!accounts.youtubeMusic.connected}
                    className={`px-3 py-1.5 rounded-xl text-xs font-bold border transition cursor-pointer disabled:opacity-35 ${
                      libraryProvider === "youtube"
                        ? "bg-rose-500/20 border-rose-500/50 text-rose-200"
                        : "bg-slate-900 border-slate-800 text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    YouTube Music
                  </button>
                  <button
                    type="button"
                    onClick={() => loadLibrary("spotify")}
                    disabled={!accounts.spotify.connected}
                    className={`px-3 py-1.5 rounded-xl text-xs font-bold border transition cursor-pointer disabled:opacity-35 ${
                      libraryProvider === "spotify"
                        ? "bg-emerald-500/20 border-emerald-500/50 text-emerald-200"
                        : "bg-slate-900 border-slate-800 text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Spotify
                  </button>
                  <button
                    type="button"
                    disabled={
                      loadingLibrary ||
                      (libraryProvider === "youtube"
                        ? !accounts.youtubeMusic.connected
                        : !accounts.spotify.connected)
                    }
                    onClick={() => loadLibrary(libraryProvider)}
                    className="p-2 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-300 disabled:opacity-40 cursor-pointer"
                    title="Refresh library"
                  >
                    <RefreshCw className={`w-3.5 h-3.5 ${loadingLibrary ? "animate-spin" : ""}`} />
                  </button>
                </div>
              </div>

              {!accounts.youtubeMusic.connected && !accounts.spotify.connected ? (
                <div className="rounded-2xl border border-dashed border-slate-800 bg-[#0d121c] p-12 text-center space-y-3">
                  <Library className="w-8 h-8 text-slate-600 mx-auto" />
                  <div className="text-sm font-bold text-slate-200">
                    Sign in to YouTube Music or Spotify above
                  </div>
                  <p className="text-xs text-slate-500 max-w-md mx-auto">
                    Once signed in, all of your Liked Songs and personal playlists (including private
                    ones) will appear here for one-click import and playback.
                  </p>
                </div>
              ) : loadingLibrary ? (
                <div className="py-16 flex flex-col items-center justify-center gap-2 text-slate-400">
                  <Loader2 className="w-6 h-6 animate-spin text-emerald-400" />
                  <span className="text-xs">
                    Loading your {libraryProvider === "spotify" ? "Spotify" : "YouTube Music"}{" "}
                    library...
                  </span>
                </div>
              ) : libraryPlaylists.length === 0 ? (
                <div className="rounded-2xl border border-dashed border-slate-800 bg-[#0d121c] p-10 text-center space-y-2">
                  <div className="text-sm font-bold text-slate-300">No playlists loaded</div>
                  <p className="text-xs text-slate-500">
                    Click Refresh or sign in to {libraryProvider === "spotify" ? "Spotify" : "YouTube Music"} to sync your library.
                  </p>
                </div>
              ) : (
                <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3">
                  {libraryPlaylists.map((item) => {
                    const busy = importingLibraryId === item.id;
                    return (
                      <div
                        key={`${item.source}_${item.id}`}
                        className="rounded-xl border border-slate-800 bg-[#101521] p-3.5 flex flex-col justify-between gap-3"
                      >
                        <div className="flex items-center gap-3 min-w-0">
                          {item.coverUrl ? (
                            <img
                              src={item.coverUrl}
                              alt={item.name}
                              className="w-12 h-12 rounded-lg object-cover border border-slate-700 shrink-0"
                            />
                          ) : (
                            <div className="w-12 h-12 rounded-lg bg-slate-800 flex items-center justify-center shrink-0">
                              {item.isLiked ? (
                                <Heart className="w-5 h-5 text-rose-400 fill-current" />
                              ) : (
                                <ListMusic className="w-5 h-5 text-emerald-400" />
                              )}
                            </div>
                          )}
                          <div className="min-w-0">
                            <div className="text-xs font-extrabold text-white truncate">
                              {item.name}
                            </div>
                            <div className="text-[11px] text-slate-400 flex items-center gap-1.5 mt-1">
                              {sourceBadge(item.source)}
                              {item.trackCount != null && (
                                <span>{item.trackCount} tracks</span>
                              )}
                            </div>
                          </div>
                        </div>

                        <div className="flex items-center justify-end gap-1.5 pt-2 border-t border-slate-800/80">
                          <button
                            type="button"
                            disabled={busy}
                            onClick={async () => {
                              const pl = await importLibraryPlaylist(item, false);
                              if (pl) {
                                setMode("playlists");
                                showToast(
                                  `Imported "${pl.name}" (${pl.tracks.length} tracks)`,
                                  "success"
                                );
                              }
                            }}
                            className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 text-[11px] font-bold cursor-pointer disabled:opacity-40"
                          >
                            {busy ? (
                              <Loader2 className="w-3 h-3 animate-spin" />
                            ) : (
                              <Download className="w-3 h-3 text-cyan-400" />
                            )}
                            Import
                          </button>

                          <button
                            type="button"
                            disabled={busy}
                            onClick={async () => {
                              const pl = await importLibraryPlaylist(item, true);
                              if (pl) {
                                setMode("playlists");
                                showToast(`Playing "${pl.name}"!`, "success");
                              }
                            }}
                            className="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-[11px] font-extrabold cursor-pointer disabled:opacity-40"
                          >
                            {busy ? (
                              <Loader2 className="w-3 h-3 animate-spin" />
                            ) : (
                              <Play className="w-3 h-3 fill-current" />
                            )}
                            Import &amp; Play
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          ) : mode === "search" ? (
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <div>
                  <h2 className="text-sm font-extrabold text-white">
                    YouTube Music Search Results
                  </h2>
                  <p className="text-xs text-slate-400">
                    Click any song to stream ad-free audio in the background or save it to a playlist
                  </p>
                </div>
                {searchResults.length > 0 && (
                  <span className="text-xs text-slate-400">{searchResults.length} results</span>
                )}
              </div>

              {searching ? (
                <div className="py-16 flex flex-col items-center justify-center gap-2 text-slate-400">
                  <Loader2 className="w-6 h-6 animate-spin text-emerald-400" />
                  <span className="text-xs">Searching YouTube Music...</span>
                </div>
              ) : searchResults.length === 0 ? (
                <div className="rounded-2xl border border-dashed border-slate-800 bg-[#0d121c] p-12 text-center space-y-2">
                  <Search className="w-8 h-8 text-slate-600 mx-auto" />
                  <div className="text-sm font-bold text-slate-300">
                    Search any song, artist, or soundtrack
                  </div>
                  <div className="flex flex-wrap justify-center gap-2 pt-2">
                    {[
                      "C418 Minecraft Soundtrack",
                      "Lofi Hip Hop Beats",
                      "Lena Raine Pigstep",
                      "Synthwave Gaming Mix",
                    ].map((preset) => (
                      <button
                        key={preset}
                        type="button"
                        onClick={() => searchTracks(preset)}
                        className="px-3 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs text-slate-200 cursor-pointer transition"
                      >
                        {preset}
                      </button>
                    ))}
                  </div>
                </div>
              ) : (
                <div className="space-y-2">
                  {searchResults.map((track) => {
                    const isCurrent = currentTrack?.id === track.id;
                    return (
                      <div
                        key={track.id}
                        className={`rounded-xl border p-2.5 flex items-center justify-between gap-3 transition ${
                          isCurrent
                            ? "bg-emerald-950/30 border-emerald-500/50"
                            : "bg-[#101521] border-slate-800/90 hover:border-slate-700"
                        }`}
                      >
                        <div
                          onClick={() => handlePlayOrToggle(track, searchResults, null)}
                          className="flex items-center gap-3 min-w-0 flex-1 cursor-pointer"
                        >
                          <div className="relative w-11 h-11 rounded-lg overflow-hidden shrink-0 bg-slate-900">
                            {track.thumbnailUrl ? (
                              <img
                                src={track.thumbnailUrl}
                                alt={track.title}
                                className="w-full h-full object-cover"
                              />
                            ) : (
                              <Music2 className="w-5 h-5 text-slate-500 m-3" />
                            )}
                            <div className="absolute inset-0 bg-black/45 flex items-center justify-center opacity-0 hover:opacity-100 transition">
                              {isCurrent && isPlaying ? (
                                <Pause className="w-4 h-4 text-white fill-current" />
                              ) : (
                                <Play className="w-4 h-4 text-white fill-current" />
                              )}
                            </div>
                          </div>

                          <div className="min-w-0">
                            <div
                              className={`text-xs font-bold truncate ${
                                isCurrent ? "text-emerald-300" : "text-white"
                              }`}
                            >
                              {track.title}
                            </div>
                            <div className="text-[11px] text-slate-400 truncate mt-0.5">
                              {track.artist}
                            </div>
                          </div>
                        </div>

                        <div className="flex items-center gap-2 shrink-0 relative">
                          <span className="text-[11px] font-mono text-slate-500 mr-1">
                            {track.durationText}
                          </span>

                          <button
                            type="button"
                            onClick={() => {
                              enqueueTrack(track);
                              showToast(`Added "${track.title}" to queue`, "info");
                            }}
                            className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-300 cursor-pointer"
                            title="Add to Queue"
                          >
                            <ListPlus className="w-3.5 h-3.5" />
                          </button>

                          {playlists.length > 0 && (
                            <div className="relative">
                              <button
                                type="button"
                                onClick={() =>
                                  setAddMenuTrackId(addMenuTrackId === track.id ? null : track.id)
                                }
                                className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-emerald-300 cursor-pointer"
                                title="Save to Playlist"
                              >
                                <Plus className="w-3.5 h-3.5" />
                              </button>
                              {addMenuTrackId === track.id && (
                                <div className="absolute right-0 top-9 z-40 w-48 rounded-xl bg-[#131926] border border-slate-700 shadow-2xl p-1.5 space-y-1">
                                  <div className="px-2 py-1 text-[10px] font-bold uppercase text-slate-500">
                                    Save to Playlist
                                  </div>
                                  {playlists.map((pl) => (
                                    <button
                                      key={pl.id}
                                      type="button"
                                      onClick={async () => {
                                        await addTrackToPlaylist(pl.id, track);
                                        setAddMenuTrackId(null);
                                        showToast(`Saved to "${pl.name}"`, "success");
                                      }}
                                      className="w-full text-left px-2.5 py-1.5 rounded-lg hover:bg-slate-800 text-xs text-slate-200 truncate cursor-pointer"
                                    >
                                      {pl.name}
                                    </button>
                                  ))}
                                </div>
                              )}
                            </div>
                          )}

                          <button
                            type="button"
                            onClick={() => handlePlayOrToggle(track, searchResults, null)}
                            className="px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs flex items-center gap-1 cursor-pointer"
                          >
                            {isCurrent && isLoadingTrack ? (
                              <Loader2 className="w-3.5 h-3.5 animate-spin" />
                            ) : isCurrent && isPlaying ? (
                              <Pause className="w-3.5 h-3.5 fill-current" />
                            ) : (
                              <Play className="w-3.5 h-3.5 fill-current" />
                            )}
                            <span>{isCurrent && isPlaying ? "Pause" : "Play"}</span>
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          ) : !activePlaylist ? (
            <div className="h-full flex flex-col items-center justify-center text-center max-w-lg mx-auto space-y-4">
              <div className="w-16 h-16 rounded-2xl bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center">
                <Music2 className="w-8 h-8 text-emerald-400" />
              </div>
              <div className="space-y-1.5">
                <h2 className="text-lg font-extrabold text-white">
                  Import YouTube Music or Spotify Playlists
                </h2>
                <p className="text-xs text-slate-400 leading-relaxed">
                  Paste any public <span className="text-emerald-300 font-semibold">Spotify</span>{" "}
                  playlist/album/track link or{" "}
                  <span className="text-rose-300 font-semibold">YouTube Music / YouTube</span>{" "}
                  playlist link above. Spotify tracks are automatically matched to full-length audio
                  streams so you can listen seamlessly while playing Minecraft.
                </p>
              </div>
              <button
                type="button"
                onClick={() => {
                  setMode("search");
                  searchTracks("C418 Minecraft Soundtrack");
                }}
                className="px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer transition"
              >
                Try Searching "C418 Minecraft Soundtrack"
              </button>
            </div>
          ) : (
            <div className="space-y-5">
              {/* Playlist Banner */}
              <div className="rounded-2xl bg-gradient-to-r from-[#121826] via-[#101623] to-[#0e141f] border border-slate-800 p-5 flex flex-wrap items-center justify-between gap-4">
                <div className="flex items-center gap-4 min-w-0">
                  {activePlaylist.coverUrl ? (
                    <img
                      src={activePlaylist.coverUrl}
                      alt={activePlaylist.name}
                      className="w-20 h-20 rounded-xl object-cover border border-slate-700 shadow-lg shrink-0"
                    />
                  ) : (
                    <div className="w-20 h-20 rounded-xl bg-slate-800 border border-slate-700 flex items-center justify-center shrink-0">
                      <ListMusic className="w-8 h-8 text-emerald-400" />
                    </div>
                  )}
                  <div className="min-w-0 space-y-1">
                    <div className="flex items-center gap-2 flex-wrap">
                      {sourceBadge(activePlaylist.source)}
                      <span className="text-[11px] text-slate-400">
                        {activePlaylist.tracks.length} track
                        {activePlaylist.tracks.length === 1 ? "" : "s"}
                      </span>
                    </div>
                    <h2 className="text-xl font-extrabold text-white truncate">
                      {activePlaylist.name}
                    </h2>
                    {activePlaylist.author && (
                      <div className="text-xs text-slate-400 truncate">
                        {activePlaylist.author}
                      </div>
                    )}
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    disabled={activePlaylist.tracks.length === 0}
                    onClick={() => playPlaylist(activePlaylist, 0, false)}
                    className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-40 text-slate-950 font-extrabold text-xs cursor-pointer transition"
                  >
                    <Play className="w-3.5 h-3.5 fill-current" />
                    Play All
                  </button>

                  <button
                    type="button"
                    disabled={activePlaylist.tracks.length < 2}
                    onClick={() => playPlaylist(activePlaylist, 0, true)}
                    className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 disabled:opacity-40 text-slate-200 font-bold text-xs cursor-pointer transition"
                  >
                    <Shuffle className="w-3.5 h-3.5 text-cyan-400" />
                    Shuffle
                  </button>

                  {activePlaylist.sourceUrl && (
                    <>
                      <button
                        type="button"
                        disabled={importing}
                        onClick={async () => {
                          await refreshPlaylist(activePlaylist.id);
                          showToast("Playlist synced with latest tracks", "success");
                        }}
                        className="p-2 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-300 cursor-pointer"
                        title="Sync / Refresh Playlist"
                      >
                        <RefreshCw className={`w-4 h-4 ${importing ? "animate-spin" : ""}`} />
                      </button>

                      <button
                        type="button"
                        onClick={() => openUrl(activePlaylist.sourceUrl!)}
                        className="p-2 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-300 cursor-pointer"
                        title="Open Original Playlist"
                      >
                        <ExternalLink className="w-4 h-4" />
                      </button>
                    </>
                  )}

                  <button
                    type="button"
                    onClick={async () => {
                      await deletePlaylist(activePlaylist.id);
                      showToast("Playlist removed", "info");
                    }}
                    className="p-2 rounded-xl bg-slate-800 hover:bg-rose-500/20 border border-slate-700 hover:border-rose-500/40 text-slate-400 hover:text-rose-300 cursor-pointer"
                    title="Delete Playlist"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
              </div>

              {/* Track List */}
              {activePlaylist.tracks.length === 0 ? (
                <div className="rounded-xl border border-dashed border-slate-800 p-10 text-center text-xs text-slate-400">
                  This playlist has no tracks yet. Switch to "Search Songs" to add music!
                </div>
              ) : (
                <div className="space-y-1.5">
                  {activePlaylist.tracks.map((track, idx) => {
                    const isCurrent = currentTrack?.id === track.id;
                    return (
                      <div
                        key={track.id}
                        className={`group rounded-xl px-3 py-2.5 border flex items-center justify-between gap-3 transition ${
                          isCurrent
                            ? "bg-emerald-950/35 border-emerald-500/50"
                            : "bg-[#101521]/80 border-slate-800/70 hover:border-slate-700 hover:bg-[#131a29]"
                        }`}
                      >
                        <div
                          onClick={() =>
                            handlePlayOrToggle(track, activePlaylist.tracks, activePlaylist.id)
                          }
                          className="flex items-center gap-3 min-w-0 flex-1 cursor-pointer"
                        >
                          <div className="w-6 text-center text-[11px] font-mono text-slate-500 shrink-0">
                            {isCurrent && isLoadingTrack ? (
                              <Loader2 className="w-3.5 h-3.5 animate-spin text-emerald-400 mx-auto" />
                            ) : isCurrent && isPlaying ? (
                              <Pause className="w-3.5 h-3.5 text-emerald-400 fill-current mx-auto" />
                            ) : (
                              <span>{idx + 1}</span>
                            )}
                          </div>

                          {track.thumbnailUrl ? (
                            <img
                              src={track.thumbnailUrl}
                              alt={track.title}
                              className="w-10 h-10 rounded-lg object-cover shrink-0 border border-slate-800"
                            />
                          ) : (
                            <div className="w-10 h-10 rounded-lg bg-slate-900 flex items-center justify-center shrink-0">
                              <Music2 className="w-4 h-4 text-slate-500" />
                            </div>
                          )}

                          <div className="min-w-0">
                            <div
                              className={`text-xs font-bold truncate ${
                                isCurrent ? "text-emerald-300" : "text-white"
                              }`}
                            >
                              {track.title}
                            </div>
                            <div className="text-[11px] text-slate-400 truncate mt-0.5">
                              {track.artist}
                            </div>
                          </div>
                        </div>

                        <div className="flex items-center gap-2 shrink-0">
                          <span className="text-[11px] font-mono text-slate-500">
                            {track.durationText}
                          </span>

                          <button
                            type="button"
                            onClick={() =>
                              removeTrackFromPlaylist(activePlaylist.id, track.id)
                            }
                            className="p-1.5 rounded-lg text-slate-600 hover:text-rose-400 opacity-0 group-hover:opacity-100 transition cursor-pointer"
                            title="Remove from playlist"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
