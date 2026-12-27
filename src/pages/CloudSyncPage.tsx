import { useEffect, useState } from "react";
import {
  Cloud,
  CloudUpload,
  CloudDownload,
  RefreshCw,
  Trash2,
  LogOut,
  CheckCircle2,
  Loader2,
  HardDrive,
  Laptop,
  Smartphone,
  Globe,
  FolderSync,
} from "lucide-react";
import { useLauncherStore } from "../stores/launcherStore";
import { ProfileIcon } from "../components/ProfileIcon";

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 KB";
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatDate(iso: string): string {
  if (!iso) return "";
  try {
    return new Date(iso).toLocaleString();
  } catch {
    return iso;
  }
}

export function CloudSyncPage() {
  const profiles = useLauncherStore((s) => s.profiles);
  const googleDriveStatus = useLauncherStore((s) => s.googleDriveStatus);
  const cloudInstallations = useLauncherStore((s) => s.cloudInstallations);
  const cloudLoading = useLauncherStore((s) => s.cloudLoading);
  const cloudSigningIn = useLauncherStore((s) => s.cloudSigningIn);
  const cloudBusyId = useLauncherStore((s) => s.cloudBusyId);
  const cloudError = useLauncherStore((s) => s.cloudError);

  const loadGoogleDriveStatus = useLauncherStore((s) => s.loadGoogleDriveStatus);
  const signInGoogleDrive = useLauncherStore((s) => s.signInGoogleDrive);
  const signOutGoogleDrive = useLauncherStore((s) => s.signOutGoogleDrive);
  const refreshCloudInstallations = useLauncherStore((s) => s.refreshCloudInstallations);
  const uploadInstallationToDrive = useLauncherStore((s) => s.uploadInstallationToDrive);
  const downloadInstallationFromDrive = useLauncherStore((s) => s.downloadInstallationFromDrive);
  const deleteCloudInstallation = useLauncherStore((s) => s.deleteCloudInstallation);

  const [includeWorlds, setIncludeWorlds] = useState(false);

  useEffect(() => {
    loadGoogleDriveStatus();
  }, []);

  const isConnected = !!googleDriveStatus?.connected;

  return (
    <div className="h-full overflow-y-auto p-6 space-y-6">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-extrabold text-white tracking-tight flex items-center gap-2.5">
            <Cloud className="w-6 h-6 text-emerald-400" />
            <span>Cloud Sync — Google Drive</span>
          </h1>
          <p className="text-xs text-slate-400 mt-1">
            Upload your installations to Google Drive and download them on another PC or Mobile device with 1 click.
          </p>
        </div>

        {isConnected && (
          <button
            type="button"
            disabled={cloudLoading}
            onClick={() => refreshCloudInstallations(false)}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 disabled:opacity-50 text-emerald-300 border border-emerald-500/35 text-xs font-bold cursor-pointer transition"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${cloudLoading ? "animate-spin" : ""}`} />
            <span>Refresh Drive</span>
          </button>
        )}
      </div>

      {/* Simple 1-Click Google Sign-In Card */}
      {cloudError && (
        <div className="rounded-xl border border-rose-500/40 bg-rose-950/50 px-4 py-3 text-xs text-rose-200 space-y-1">
          <div className="font-bold text-rose-300">Google Drive Error</div>
          <div className="break-words">{cloudError}</div>
        </div>
      )}

      <section className="rounded-2xl border border-slate-800 bg-gradient-to-br from-[#101826] via-[#101521] to-[#0d131d] p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3.5 min-w-0">
            {isConnected && googleDriveStatus?.avatarUrl ? (
              <img
                src={googleDriveStatus.avatarUrl}
                alt="Google Account"
                className="w-11 h-11 rounded-full border border-emerald-500/40 object-cover"
              />
            ) : (
              <div className="w-11 h-11 rounded-xl bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center">
                <HardDrive className="w-5 h-5 text-emerald-400" />
              </div>
            )}
            <div className="min-w-0">
              {isConnected ? (
                <>
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-sm font-extrabold text-white truncate">
                      {googleDriveStatus?.name || "Google Account"}
                    </span>
                    <span className="inline-flex items-center gap-1 text-[10px] font-bold px-2 py-0.5 rounded-md bg-emerald-500/20 text-emerald-300 border border-emerald-500/35">
                      <CheckCircle2 className="w-3 h-3" />
                      Connected
                    </span>
                  </div>
                  <div className="text-xs text-slate-400 truncate">
                    {googleDriveStatus?.email} • Folder:{" "}
                    <span className="font-mono text-slate-300">My Drive / GoLauncher Sync</span>
                  </div>
                </>
              ) : (
                <>
                  <div className="text-sm font-extrabold text-white">
                    Sign in with Google Drive
                  </div>
                  <div className="text-xs text-slate-400">
                    Click the button to sign in with your Google account and sync your installations across devices.
                  </div>
                </>
              )}
            </div>
          </div>

          <div>
            {isConnected ? (
              <button
                type="button"
                onClick={signOutGoogleDrive}
                className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 border border-rose-500/35 text-xs font-bold cursor-pointer transition"
              >
                <LogOut className="w-3.5 h-3.5" />
                <span>Sign Out</span>
              </button>
            ) : (
              <button
                type="button"
                disabled={cloudSigningIn}
                onClick={signInGoogleDrive}
                className="flex items-center gap-2.5 px-5 py-2.5 rounded-xl bg-white hover:bg-slate-100 disabled:opacity-60 text-slate-900 font-extrabold text-xs shadow-lg shadow-black/30 cursor-pointer transition"
              >
                {cloudSigningIn ? (
                  <>
                    <Loader2 className="w-4 h-4 animate-spin text-emerald-600" />
                    <span>Waiting for Google Sign-In...</span>
                  </>
                ) : (
                  <>
                    <svg className="w-4 h-4 shrink-0" viewBox="0 0 24 24">
                      <path
                        fill="#4285F4"
                        d="M23.745 12.27c0-.79-.07-1.54-.19-2.27h-11.3v4.51h6.47c-.29 1.48-1.14 2.73-2.4 3.58v3h3.86c2.26-2.09 3.56-5.17 3.56-8.82z"
                      />
                      <path
                        fill="#34A853"
                        d="M12.255 24c3.24 0 5.95-1.08 7.93-2.91l-3.86-3c-1.08.72-2.45 1.16-4.07 1.16-3.13 0-5.78-2.11-6.73-4.96h-3.98v3.09C3.515 21.3 7.565 24 12.255 24z"
                      />
                      <path
                        fill="#FBBC05"
                        d="M5.525 14.29c-.25-.72-.38-1.49-.38-2.29s.14-1.57.38-2.29V6.62h-3.98a11.86 11.86 0 0 0 0 10.76l3.98-3.09z"
                      />
                      <path
                        fill="#EA4335"
                        d="M12.255 4.75c1.77 0 3.35.61 4.6 1.8l3.42-3.42C18.205 1.19 15.495 0 12.255 0c-4.69 0-8.74 2.7-10.71 6.62l3.98 3.09c.95-2.85 3.6-4.96 6.73-4.96z"
                      />
                    </svg>
                    <span>Sign in with Google</span>
                  </>
                )}
              </button>
            )}
          </div>
        </div>
      </section>

      {/* Two-Column Sync Workspace */}
      <div className="grid grid-cols-1 xl:grid-cols-2 gap-6">
        {/* Left: Local Installations -> Upload */}
        <section className="rounded-2xl border border-slate-800 bg-[#101521]/95 p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 className="text-sm font-extrabold text-white flex items-center gap-2">
                <CloudUpload className="w-4 h-4 text-emerald-400" />
                <span>Upload Local Installations</span>
              </h2>
              <p className="text-[11px] text-slate-400">
                Smart Sync backs up game settings, mod configs, mod data (maps, waypoints, schematics), servers & custom mods
              </p>
            </div>

            <label className="flex items-center gap-2 text-xs text-slate-300 bg-slate-900 border border-slate-700/80 px-3 py-1.5 rounded-xl cursor-pointer select-none">
              <input
                type="checkbox"
                checked={includeWorlds}
                onChange={(e) => setIncludeWorlds(e.target.checked)}
                className="accent-emerald-500 rounded"
              />
              <Globe className="w-3.5 h-3.5 text-cyan-400" />
              <span className="font-semibold">Include Worlds</span>
            </label>
          </div>

          {profiles.length === 0 ? (
            <div className="rounded-xl border border-dashed border-slate-800 p-8 text-center text-xs text-slate-500">
              No local installations yet. Create an installation or download one from Google Drive!
            </div>
          ) : (
            <div className="space-y-2.5">
              {profiles.map((p) => {
                const syncId = p.syncUuid || p.id;
                const alreadyInCloud = cloudInstallations.find((c) => c.syncUuid === syncId);
                const isUploading = cloudBusyId === p.id;
                return (
                  <div
                    key={p.id}
                    className="flex items-center justify-between gap-3 p-3 rounded-xl bg-slate-900/75 border border-slate-800 hover:border-slate-700 transition"
                  >
                    <div className="flex items-center gap-3 min-w-0">
                      <ProfileIcon icon={p.icon} className="w-9 h-9 rounded-lg shrink-0" />
                      <div className="min-w-0">
                        <div className="flex items-center gap-2">
                          <span className="text-xs font-bold text-white truncate">{p.name}</span>
                          {alreadyInCloud && (
                            <span className="text-[10px] font-bold px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
                              Synced
                            </span>
                          )}
                        </div>
                        <div className="text-[11px] text-slate-400">
                          MC {p.gameVersion} • {p.loader.toUpperCase()} • {p.modCount} mods
                        </div>
                      </div>
                    </div>

                    <button
                      type="button"
                      disabled={!isConnected || cloudBusyId !== null}
                      onClick={() => uploadInstallationToDrive(p.id, includeWorlds)}
                      className="shrink-0 flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500/15 hover:bg-emerald-500/25 disabled:opacity-40 text-emerald-300 border border-emerald-500/35 text-xs font-bold cursor-pointer transition"
                    >
                      {isUploading ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : (
                        <CloudUpload className="w-3.5 h-3.5" />
                      )}
                      <span>{alreadyInCloud ? "Update Cloud" : "Upload"}</span>
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {/* Right: Cloud Installations -> Download */}
        <section className="rounded-2xl border border-slate-800 bg-[#101521]/95 p-5 space-y-4">
          <div className="flex items-center justify-between gap-3">
            <div>
              <h2 className="text-sm font-extrabold text-white flex items-center gap-2">
                <FolderSync className="w-4 h-4 text-cyan-400" />
                <span>Installations on Google Drive</span>
              </h2>
              <p className="text-[11px] text-slate-400">
                Download any synced installation to this PC (or Mobile) with 1 click
              </p>
            </div>
            <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-slate-800 text-slate-300">
              {cloudInstallations.length} cloud
            </span>
          </div>

          {!isConnected ? (
            <div className="rounded-xl border border-dashed border-slate-800 p-8 text-center text-xs text-slate-500">
              Sign in with Google above to view and download your cloud installations.
            </div>
          ) : cloudLoading && cloudInstallations.length === 0 ? (
            <div className="rounded-xl border border-slate-800 p-8 flex items-center justify-center gap-2 text-xs text-slate-400">
              <Loader2 className="w-4 h-4 animate-spin text-emerald-400" />
              <span>Loading GoLauncher Sync folder...</span>
            </div>
          ) : cloudInstallations.length === 0 ? (
            <div className="rounded-xl border border-dashed border-slate-800 p-8 text-center text-xs text-slate-500">
              Your <span className="font-mono text-slate-300">GoLauncher Sync</span> folder is empty. Click <span className="text-emerald-300 font-semibold">Upload</span> on any local installation to back it up!
            </div>
          ) : (
            <div className="space-y-2.5">
              {cloudInstallations.map((item) => {
                const isLocalMatch = profiles.some(
                  (p) => (p.syncUuid || p.id) === item.syncUuid
                );
                const isBusy = cloudBusyId === item.fileId;
                const isMobileOrigin = item.originPlatform.toLowerCase().includes("android");

                return (
                  <div
                    key={item.fileId}
                    className="p-3 rounded-xl bg-slate-900/75 border border-slate-800 hover:border-slate-700 space-y-2 transition"
                  >
                    <div className="flex items-start justify-between gap-3">
                      <div className="min-w-0">
                        <div className="flex items-center gap-2 flex-wrap">
                          <span className="text-xs font-extrabold text-white truncate">
                            {item.profileName}
                          </span>
                          <span className="inline-flex items-center gap-1 text-[10px] font-bold px-1.5 py-0.5 rounded bg-slate-800 text-slate-300 border border-slate-700">
                            {isMobileOrigin ? (
                              <Smartphone className="w-2.5 h-2.5 text-cyan-400" />
                            ) : (
                              <Laptop className="w-2.5 h-2.5 text-emerald-400" />
                            )}
                            {item.originDevice}
                          </span>
                          {item.hasWorlds && (
                            <span className="inline-flex items-center gap-1 text-[10px] font-bold px-1.5 py-0.5 rounded bg-cyan-500/15 text-cyan-300 border border-cyan-500/30">
                              <Globe className="w-2.5 h-2.5" />
                              Worlds
                            </span>
                          )}
                        </div>
                        <div className="text-[11px] text-slate-400 mt-0.5">
                          MC {item.gameVersion} • {item.loader.toUpperCase()} • {item.modCount} mods • {formatBytes(item.sizeBytes)}
                        </div>
                        {item.updatedAt && (
                          <div className="text-[10px] text-slate-500 mt-0.5">
                            Updated {formatDate(item.updatedAt)}
                          </div>
                        )}
                      </div>

                      <div className="flex items-center gap-1.5 shrink-0">
                        <button
                          type="button"
                          disabled={cloudBusyId !== null}
                          onClick={() => downloadInstallationFromDrive(item.fileId)}
                          className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-cyan-500/15 hover:bg-cyan-500/25 disabled:opacity-40 text-cyan-300 border border-cyan-500/35 text-xs font-bold cursor-pointer transition"
                        >
                          {isBusy ? (
                            <Loader2 className="w-3.5 h-3.5 animate-spin" />
                          ) : (
                            <CloudDownload className="w-3.5 h-3.5" />
                          )}
                          <span>{isLocalMatch ? "Sync Down" : "Download"}</span>
                        </button>

                        <button
                          type="button"
                          disabled={cloudBusyId !== null}
                          onClick={() => deleteCloudInstallation(item.fileId)}
                          className="p-1.5 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 disabled:opacity-40 text-rose-400 border border-rose-500/25 cursor-pointer transition"
                          title="Delete from Google Drive"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
