import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ShieldCheck,
  UserPlus,
  Trash2,
  Cpu,
  KeyRound,
  Download,
  CheckCircle2,
  Loader2,
  Globe,
  User,
  RefreshCw,
  ExternalLink,
  Sparkles,
  Gamepad2,
  Zap,
  Gauge,
  Check,
  ShieldAlert,
} from "lucide-react";
import { useLauncherStore } from "../stores/launcherStore";
import type { LauncherSettings, PlayerAccount } from "../types";

export function SettingsPage() {
  const accounts = useLauncherStore((s) => s.accounts);
  const settings = useLauncherStore((s) => s.settings);
  const hardwareProfile = useLauncherStore((s) => s.hardwareProfile);
  const loadHardwareProfile = useLauncherStore((s) => s.loadHardwareProfile);
  const togglePerformanceMode = useLauncherStore((s) => s.togglePerformanceMode);
  const javaStatuses = useLauncherStore((s) => s.javaStatuses);
  const signInWithMicrosoft = useLauncherStore((s) => s.signInWithMicrosoft);
  const isSigningInMicrosoft = useLauncherStore((s) => s.isSigningInMicrosoft);
  const createOfflinePlayer = useLauncherStore((s) => s.createOfflinePlayer);
  const switchAccount = useLauncherStore((s) => s.switchAccount);
  const deleteAccount = useLauncherStore((s) => s.deleteAccount);
  const reloadAccounts = useLauncherStore((s) => s.reloadAccounts);
  const updateSettings = useLauncherStore((s) => s.updateSettings);
  const installJava = useLauncherStore((s) => s.installJava);
  const installGraalvm = useLauncherStore((s) => s.installGraalvm);
  const showToast = useLauncherStore((s) => s.showToast);

  const launcherVersion = useLauncherStore((s) => s.launcherVersion);
  const launcherUpdate = useLauncherStore((s) => s.launcherUpdate);
  const checkingLauncherUpdate = useLauncherStore((s) => s.checkingLauncherUpdate);
  const installingLauncherUpdate = useLauncherStore((s) => s.installingLauncherUpdate);
  const checkLauncherUpdate = useLauncherStore((s) => s.checkLauncherUpdate);
  const installLauncherUpdate = useLauncherStore((s) => s.installLauncherUpdate);

  const [offlineName, setOfflineName] = useState("");
  const [draft, setDraft] = useState<LauncherSettings | null>(settings);
  const [installingJavaMajor, setInstallingJavaMajor] = useState<number | null>(null);
  const [installingGraalMajor, setInstallingGraalMajor] = useState<number | null>(null);

  // Optional external browser login fallback (Prism Launcher style)
  const [showBrowserFallback, setShowBrowserFallback] = useState(false);
  const [pastedRedirectUrl, setPastedRedirectUrl] = useState("");
  const [verifyingPaste, setVerifyingPaste] = useState(false);

  useEffect(() => {
    if (settings) setDraft(settings);
  }, [settings]);

  useEffect(() => {
    if (!hardwareProfile) {
      loadHardwareProfile();
    }
  }, [hardwareProfile, loadHardwareProfile]);

  const handleOpenExternalBrowserLogin = async () => {
    try {
      const url = await invoke<string>("get_microsoft_browser_login_url");
      await openUrl(url);
      setShowBrowserFallback(true);
    } catch (err) {
      showToast(String(err), "error");
    }
  };

  const handleCompleteBrowserLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!pastedRedirectUrl.trim()) return;
    setVerifyingPaste(true);
    try {
      const acc = await invoke<PlayerAccount>("complete_microsoft_browser_login", {
        redirectUrl: pastedRedirectUrl.trim(),
      });
      await reloadAccounts();
      setPastedRedirectUrl("");
      setShowBrowserFallback(false);
      showToast(`Signed in as "${acc.username}"!`, "success");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setVerifyingPaste(false);
    }
  };

  const releaseRepo = launcherUpdate?.repo || "TonnamStudio/GoLauncher";
  const releaseUrl =
    launcherUpdate?.htmlUrl || `https://github.com/${releaseRepo}/releases`;

  return (
    <div className="space-y-7 pb-8 max-w-5xl">
      {/* 0. About GoLauncher 1.0 & GitHub Releases Auto-Updater */}
      <section className="rounded-2xl border border-emerald-500/30 bg-gradient-to-br from-[#101826] via-[#101521] to-[#0d131d] p-6 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-4 min-w-0">
            <img
              src="/golauncher-icon.png"
              alt="GoLauncher 1.0"
              draggable={false}
              className="w-14 h-14 rounded-2xl object-contain shadow-xl shadow-emerald-500/20 shrink-0"
            />
            <div className="min-w-0">
              <div className="flex items-center gap-2.5 flex-wrap">
                <h2 className="text-lg font-extrabold text-white tracking-tight">
                  GoLauncher {launcherVersion}
                </h2>
                <span className="text-[11px] font-bold px-2 py-0.5 rounded-md bg-emerald-500/20 text-emerald-300 border border-emerald-500/35">
                  v{launcherVersion}
                </span>
                {launcherUpdate?.hasUpdate ? (
                  <span className="inline-flex items-center gap-1 text-[11px] font-bold px-2.5 py-0.5 rounded-md bg-cyan-500/20 text-cyan-300 border border-cyan-500/40">
                    <Sparkles className="w-3 h-3" />
                    Update v{launcherUpdate.latestVersion} Ready
                  </span>
                ) : (
                  <span className="inline-flex items-center gap-1 text-[11px] font-semibold px-2 py-0.5 rounded-md bg-slate-800/90 text-slate-300 border border-slate-700">
                    <CheckCircle2 className="w-3 h-3 text-emerald-400" />
                    Up to Date
                  </span>
                )}
              </div>
              <p className="text-xs text-slate-400 mt-1">
                Unified Minecraft Launcher by Tonnam Studio • Auto-updates powered by GitHub Releases (
                <span className="font-mono text-slate-300">{releaseRepo}</span>)
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            <button
              type="button"
              onClick={() => openUrl(releaseUrl)}
              className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700 text-xs font-semibold cursor-pointer transition"
            >
              <ExternalLink className="w-3.5 h-3.5 text-slate-400" />
              <span>GitHub Releases</span>
            </button>

            <button
              type="button"
              disabled={checkingLauncherUpdate}
              onClick={() => checkLauncherUpdate(false)}
              className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 disabled:opacity-50 text-emerald-300 border border-emerald-500/35 text-xs font-bold cursor-pointer transition"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${checkingLauncherUpdate ? "animate-spin" : ""}`}
              />
              <span>{checkingLauncherUpdate ? "Checking GitHub..." : "Check for Updates"}</span>
            </button>
          </div>
        </div>

        {launcherUpdate?.hasUpdate && (
          <div className="rounded-xl bg-slate-950/90 border border-emerald-500/40 p-4 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <div className="text-sm font-extrabold text-emerald-300">
                  {launcherUpdate.releaseTitle} (v{launcherUpdate.latestVersion})
                </div>
                {launcherUpdate.publishedAt && (
                  <div className="text-[11px] text-slate-400">
                    Published on {launcherUpdate.publishedAt}
                    {launcherUpdate.assetName ? ` • Installer: ${launcherUpdate.assetName}` : ""}
                  </div>
                )}
              </div>

              {launcherUpdate.downloadUrl ? (
                <button
                  type="button"
                  disabled={installingLauncherUpdate}
                  onClick={installLauncherUpdate}
                  className="flex items-center gap-2 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-60 text-slate-950 font-extrabold text-xs shadow-lg shadow-emerald-500/20 cursor-pointer transition"
                >
                  {installingLauncherUpdate ? (
                    <>
                      <Loader2 className="w-4 h-4 animate-spin" />
                      <span>Downloading & Launching Installer...</span>
                    </>
                  ) : (
                    <>
                      <Download className="w-4 h-4" />
                      <span>Update & Restart Now (v{launcherUpdate.latestVersion})</span>
                    </>
                  )}
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => openUrl(releaseUrl)}
                  className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 text-slate-950 font-extrabold text-xs cursor-pointer transition"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  <span>Download from GitHub</span>
                </button>
              )}
            </div>

            {launcherUpdate.releaseNotes && (
              <pre className="text-xs text-slate-300 whitespace-pre-wrap font-sans bg-slate-900/80 border border-slate-800 rounded-lg p-3 max-h-40 overflow-y-auto">
                {launcherUpdate.releaseNotes}
              </pre>
            )}
          </div>
        )}
      </section>

      {/* 0.5 Performance Mode (Ultra-FPS System & JVM Optimizer — Zero Mod Downloads) */}
      {draft && (
        <section
          className={`rounded-2xl border p-6 space-y-5 transition ${
            draft.performanceMode
              ? "border-amber-400/45 bg-gradient-to-br from-[#191611] via-[#111520] to-[#0d141d] shadow-xl shadow-amber-500/5"
              : "border-slate-800 bg-[#101521]/95"
          }`}
        >
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="flex items-start gap-3.5 min-w-0">
              <div
                className={`w-12 h-12 rounded-2xl flex items-center justify-center shrink-0 transition ${
                  draft.performanceMode
                    ? "bg-amber-400 text-slate-950 shadow-lg shadow-amber-400/25"
                    : "bg-slate-800/90 text-amber-400 border border-slate-700"
                }`}
              >
                <Zap className="w-6 h-6 fill-current" />
              </div>
              <div className="min-w-0">
                <div className="flex items-center gap-2.5 flex-wrap">
                  <h2 className="text-base font-extrabold text-white tracking-tight">
                    Performance Mode
                  </h2>
                  <span
                    className={`text-[10px] font-extrabold uppercase tracking-wider px-2 py-0.5 rounded-md border ${
                      draft.performanceMode
                        ? "bg-amber-400/20 text-amber-300 border-amber-400/40"
                        : "bg-slate-800 text-slate-400 border-slate-700"
                    }`}
                  >
                    {draft.performanceMode ? "ACTIVE" : "OFF"}
                  </span>
                  {hardwareProfile && (
                    <span
                      className={`text-[10px] font-bold px-2 py-0.5 rounded-md border ${
                        hardwareProfile.tier === "low_end"
                          ? "bg-amber-500/15 text-amber-200 border-amber-500/35"
                          : hardwareProfile.tier === "mid"
                          ? "bg-cyan-500/15 text-cyan-200 border-cyan-500/35"
                          : "bg-emerald-500/15 text-emerald-200 border-emerald-500/35"
                      }`}
                    >
                      {hardwareProfile.tier === "low_end"
                        ? "Low-End / Legacy PC Profile"
                        : hardwareProfile.tier === "mid"
                        ? "Mid-Range PC Profile"
                        : "High-End PC Profile"}
                    </span>
                  )}
                </div>
                <p className="text-xs text-slate-400 mt-1">
                  GoBoost Bytecode Agent + Oracle GraalVM Enterprise JIT + JDK 25 Compact Object Headers + Win32 Physical Core Isolation engineered for extreme FPS on both legacy laptops (1st-gen Intel Core i5) and modern multi-core gaming PCs with 0% visual change.
                </p>
              </div>
            </div>

            <button
              type="button"
              role="switch"
              aria-checked={draft.performanceMode}
              onClick={() => togglePerformanceMode(!draft.performanceMode)}
              className={`flex items-center gap-3 px-4 py-2.5 rounded-xl border font-extrabold text-xs transition cursor-pointer shrink-0 ${
                draft.performanceMode
                  ? "bg-amber-400 hover:bg-amber-300 text-slate-950 border-amber-300 shadow-lg shadow-amber-400/20"
                  : "bg-slate-800 hover:bg-slate-700 text-slate-100 border-slate-700"
              }`}
            >
              <span>{draft.performanceMode ? "Performance Mode ON" : "Enable Performance Mode"}</span>
              <div
                className={`w-9 h-5 rounded-full p-0.5 flex items-center transition-colors ${
                  draft.performanceMode
                    ? "bg-slate-950/30 justify-end"
                    : "bg-slate-950/80 justify-start"
                }`}
              >
                <div
                  className={`w-4 h-4 rounded-full ${
                    draft.performanceMode ? "bg-slate-950" : "bg-slate-400"
                  }`}
                />
              </div>
            </button>
          </div>

          {/* Explicit No-Mod & Zero-Visual-Change Guarantee */}
          <div className="rounded-xl bg-slate-950/75 border border-slate-800 px-3.5 py-2.5 flex items-center gap-2.5 text-xs text-slate-300">
            <ShieldAlert className="w-4 h-4 text-emerald-400 shrink-0" />
            <span>
              <strong className="text-emerald-300">Zero Visual Loss &amp; Zero Mod Downloads:</strong>{" "}
              Performance Mode <strong>never downloads mods and never touches your Minecraft settings, graphics, or resolution</strong>. All Windows power plan, timer, Game DVR, and background app changes are automatically restored when Minecraft exits.
            </span>
          </div>

          {/* Detected Hardware Strip */}
          {hardwareProfile && (
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
              <div className="rounded-xl bg-slate-900/80 border border-slate-800 p-3">
                <div className="text-[10px] font-bold uppercase tracking-wider text-slate-500 flex items-center gap-1.5">
                  <Cpu className="w-3 h-3 text-amber-400" /> Detected CPU
                </div>
                <div
                  className="text-xs font-bold text-slate-100 truncate mt-1"
                  title={hardwareProfile.cpuName}
                >
                  {hardwareProfile.cpuName}
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  {hardwareProfile.physicalCores} Cores / {hardwareProfile.logicalCores} Threads
                </div>
              </div>

              <div className="rounded-xl bg-slate-900/80 border border-slate-800 p-3">
                <div className="text-[10px] font-bold uppercase tracking-wider text-slate-500 flex items-center gap-1.5">
                  <Gauge className="w-3 h-3 text-cyan-400" /> System Memory
                </div>
                <div className="text-xs font-bold text-slate-100 mt-1">
                  {(hardwareProfile.totalRamMb / 1024).toFixed(1)} GB Total RAM
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  {(hardwareProfile.availableRamMb / 1024).toFixed(1)} GB Available Now
                </div>
              </div>

              <div className="rounded-xl bg-slate-900/80 border border-slate-800 p-3">
                <div className="text-[10px] font-bold uppercase tracking-wider text-slate-500 flex items-center gap-1.5">
                  <Zap className="w-3 h-3 text-emerald-400" /> Safe Max Heap
                </div>
                <div className="text-xs font-bold text-emerald-300 mt-1">
                  {(hardwareProfile.recommendedMemMb / 1024).toFixed(1)} GB ({hardwareProfile.recommendedMemMb} MB)
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  Prevents Windows pagefile stutter
                </div>
              </div>
            </div>
          )}

          {/* GC Engine Selector & Sub-options */}
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <div className="p-3.5 rounded-xl bg-slate-900/75 border border-slate-800 space-y-2">
              <div className="text-xs font-bold text-slate-100">JVM Garbage Collector Engine</div>
              <div className="grid grid-cols-2 gap-1.5">
                <button
                  type="button"
                  onClick={() => {
                    const next = { ...draft, perfGcProfile: "max_fps" };
                    setDraft(next);
                    updateSettings(next, true);
                  }}
                  className={`py-1.5 px-2 rounded-lg text-[11px] font-bold border transition cursor-pointer ${
                    (draft.perfGcProfile || "max_fps") === "max_fps"
                      ? "bg-amber-400/20 text-amber-300 border-amber-400/50"
                      : "bg-slate-950/70 text-slate-400 border-slate-800 hover:text-slate-200"
                  }`}
                >
                  Max Raw FPS
                </button>
                <button
                  type="button"
                  onClick={() => {
                    const next = { ...draft, perfGcProfile: "low_stutter" };
                    setDraft(next);
                    updateSettings(next, true);
                  }}
                  className={`py-1.5 px-2 rounded-lg text-[11px] font-bold border transition cursor-pointer ${
                    draft.perfGcProfile === "low_stutter"
                      ? "bg-cyan-400/20 text-cyan-300 border-cyan-400/50"
                      : "bg-slate-950/70 text-slate-400 border-slate-800 hover:text-slate-200"
                  }`}
                >
                  Low Stutter (ZGC)
                </button>
              </div>
              <div className="text-[10px] text-slate-400">
                {(draft.perfGcProfile || "max_fps") === "max_fps"
                  ? "Zero-barrier ParallelGC removes G1GC write-barrier CPU tax for highest raw FPS."
                  : "Generational ZGC (Java 21+) keeps GC pauses under 1 ms for smooth frame pacing."}
              </div>
            </div>

            <label className="flex items-start gap-3 p-3.5 rounded-xl bg-slate-900/75 border border-slate-800 hover:border-slate-700 cursor-pointer transition">
              <input
                type="checkbox"
                checked={draft.perfThrottleBackground}
                onChange={(e) => {
                  const next = { ...draft, perfThrottleBackground: e.target.checked };
                  setDraft(next);
                  updateSettings(next, true);
                }}
                className="accent-amber-400 w-4 h-4 mt-0.5 shrink-0"
              />
              <div>
                <div className="text-xs font-bold text-slate-100">
                  Throttle background apps &amp; reclaim RAM
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  Temporarily lowers Chrome, Edge, Discord, OneDrive &amp; WebView2 to IDLE priority and trims standby RAM during gameplay, then restores automatically on exit.
                </div>
              </div>
            </label>

            <label className="flex items-start gap-3 p-3.5 rounded-xl bg-slate-900/75 border border-slate-800 hover:border-slate-700 cursor-pointer transition">
              <input
                type="checkbox"
                checked={draft.perfMinimizeLauncher}
                onChange={(e) => {
                  const next = { ...draft, perfMinimizeLauncher: e.target.checked };
                  setDraft(next);
                  updateSettings(next, true);
                }}
                className="accent-amber-400 w-4 h-4 mt-0.5 shrink-0"
              />
              <div>
                <div className="text-xs font-bold text-slate-100">
                  Minimize GoLauncher while playing
                </div>
                <div className="text-[11px] text-slate-400 mt-0.5">
                  Drops launcher WebView2 GPU/CPU usage to ~0% on weak laptops and restores GoLauncher automatically when Minecraft closes.
                </div>
              </div>
            </label>
          </div>

          {/* Active Optimizations Checklist */}
          {hardwareProfile && hardwareProfile.activeOptimizations.length > 0 && (
            <div className="rounded-xl bg-slate-950/70 border border-slate-800/90 p-3.5 space-y-2">
              <div className="text-[11px] font-bold uppercase tracking-wider text-slate-400">
                Optimizations Applied on Launch
              </div>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-1.5">
                {hardwareProfile.activeOptimizations.map((opt, idx) => (
                  <div key={idx} className="flex items-start gap-2 text-[11px] text-slate-300">
                    <Check
                      className={`w-3.5 h-3.5 shrink-0 mt-0.5 ${
                        draft.performanceMode ? "text-amber-400" : "text-slate-600"
                      }`}
                    />
                    <span>{opt}</span>
                  </div>
                ))}
              </div>
            </div>
          )}
        </section>
      )}

      {/* 1. Account Management (1-Click CurseForge / Prism Style) */}
      <section className="rounded-2xl border border-slate-800 bg-[#101521]/95 p-6 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-base font-bold text-white flex items-center gap-2">
              <ShieldCheck className="w-5 h-5 text-emerald-400" />
              Player Accounts
            </h2>
            <p className="text-xs text-slate-400">
              One-click Microsoft sign-in via native popup window — no Client ID or setup required
            </p>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleOpenExternalBrowserLogin}
              className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 border border-slate-700 text-xs font-semibold cursor-pointer transition"
              title="Sign in using your default browser (Chrome / Edge) instead of the popup window"
            >
              <Globe className="w-3.5 h-3.5 text-cyan-400" />
              Sign in via Browser
            </button>

            <button
              type="button"
              disabled={isSigningInMicrosoft}
              onClick={signInWithMicrosoft}
              className="flex items-center gap-2 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-60 text-slate-950 font-extrabold text-xs shadow-lg shadow-emerald-500/20 cursor-pointer transition"
            >
              {isSigningInMicrosoft ? (
                <>
                  <Loader2 className="w-4 h-4 animate-spin" />
                  <span>Waiting for Microsoft Popup...</span>
                </>
              ) : (
                <>
                  <ShieldCheck className="w-4 h-4" />
                  <span>+ Sign in with Microsoft</span>
                </>
              )}
            </button>
          </div>
        </div>

        {/* Optional External Browser Redirect URL Paste Box */}
        {showBrowserFallback && (
          <form
            onSubmit={handleCompleteBrowserLogin}
            className="rounded-xl bg-slate-950/90 border border-cyan-500/35 p-3.5 space-y-2"
          >
            <div className="flex items-center justify-between text-xs">
              <span className="font-bold text-cyan-300">
                Complete External Browser Sign-In
              </span>
              <button
                type="button"
                onClick={() => setShowBrowserFallback(false)}
                className="text-slate-500 hover:text-slate-300 cursor-pointer"
              >
                Close
              </button>
            </div>
            <p className="text-[11px] text-slate-400">
              After signing into Microsoft in your browser, it will redirect to a blank{" "}
              <code className="text-slate-300">login.live.com/oauth20_desktop.srf?code=...</code>{" "}
              page. Copy that full URL from your browser's address bar and paste it below:
            </p>
            <div className="flex items-center gap-2">
              <input
                value={pastedRedirectUrl}
                onChange={(e) => setPastedRedirectUrl(e.target.value)}
                placeholder="https://login.live.com/oauth20_desktop.srf?code=M.C5..."
                className="flex-1 bg-slate-900 border border-slate-700 rounded-lg px-3 py-1.5 text-xs text-white focus:outline-none focus:border-cyan-500"
              />
              <button
                type="submit"
                disabled={verifyingPaste || !pastedRedirectUrl.trim()}
                className="px-4 py-1.5 rounded-lg bg-cyan-500 hover:bg-cyan-400 disabled:opacity-40 text-slate-950 font-bold text-xs cursor-pointer"
              >
                {verifyingPaste ? "Verifying..." : "Complete Sign-In"}
              </button>
            </div>
          </form>
        )}

        {/* Add Offline Account */}
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (!offlineName.trim()) return;
            await createOfflinePlayer(offlineName.trim());
            setOfflineName("");
          }}
          className="flex items-center gap-2"
        >
          <input
            value={offlineName}
            onChange={(e) => setOfflineName(e.target.value)}
            placeholder="Or add an Offline username (3-16 characters: A-Z, 0-9, _)"
            className="flex-1 bg-slate-950 border border-slate-800 rounded-xl px-3.5 py-2 text-xs text-white focus:outline-none focus:border-emerald-500"
          />
          <button
            type="submit"
            className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700 text-xs font-semibold cursor-pointer"
          >
            <UserPlus className="w-3.5 h-3.5 text-amber-400" />
            Add Offline Account
          </button>
        </form>

        {/* Accounts List */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-1">
          {accounts.map((acc) => (
            <div
              key={acc.id}
              onClick={() => switchAccount(acc.id)}
              className={`rounded-xl p-3.5 border flex items-center justify-between gap-3 cursor-pointer transition ${
                acc.isActive
                  ? "bg-emerald-950/30 border-emerald-500/60"
                  : "bg-slate-900/70 border-slate-800 hover:border-slate-700"
              }`}
            >
              <div className="flex items-center gap-3 min-w-0">
                {acc.accountType === "microsoft" ? (
                  <img
                    src={`https://mc-heads.net/avatar/${encodeURIComponent(acc.username)}/40`}
                    alt={acc.username}
                    className="w-10 h-10 rounded-xl bg-slate-900 border border-slate-700 shrink-0"
                  />
                ) : (
                  <div className="w-10 h-10 rounded-xl bg-slate-900 border border-slate-800 flex items-center justify-center shrink-0">
                    <User className="w-5 h-5 text-amber-400" />
                  </div>
                )}

                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-bold text-sm text-white truncate">{acc.username}</span>
                    <span
                      className={`text-[10px] font-bold px-2 py-0.5 rounded ${
                        acc.accountType === "microsoft"
                          ? "bg-emerald-500/20 text-emerald-300"
                          : "bg-amber-500/20 text-amber-300"
                      }`}
                    >
                      {acc.accountType === "microsoft" ? "Microsoft" : "Offline"}
                    </span>
                    {acc.isActive && (
                      <span className="text-[10px] font-bold text-emerald-400">• Active</span>
                    )}
                  </div>
                  <div className="text-[11px] font-mono text-slate-500 truncate mt-0.5">
                    UUID: {acc.uuid}
                  </div>
                </div>
              </div>

              {accounts.length > 1 && (
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    deleteAccount(acc.id);
                  }}
                  className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 cursor-pointer shrink-0"
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              )}
            </div>
          ))}
        </div>
      </section>

      {/* 2. Auto-Java & Oracle GraalVM Enterprise JIT Runtime Manager */}
      <section className="rounded-2xl border border-slate-800 bg-[#101521]/95 p-6 space-y-4">
        <div>
          <h2 className="text-base font-bold text-white flex items-center gap-2">
            <Cpu className="w-5 h-5 text-cyan-400" />
            Auto-Java &amp; Oracle GraalVM Enterprise JIT (Java 8 / 17 / 21 / 25)
          </h2>
          <p className="text-xs text-slate-400">
            GoLauncher automatically prioritizes <strong className="text-amber-300">Oracle GraalVM Enterprise JIT (libgraal)</strong> for Java 21 &amp; Java 25 to unlock Partial Escape Analysis, SIMD Loop Vectorization, and 64-bit Compact Object Headers for dramatically higher FPS.
          </p>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
          {([8, 17, 21, 25] as const).map((major) => {
            const st = javaStatuses.find((j) => j.major === major) ?? {
              major,
              installed: false,
              path: null,
              isGraalvm: false,
            };
            const desc =
              major === 8
                ? "Minecraft <= 1.16.5"
                : major === 17
                ? "Minecraft 1.17 - 1.20.4"
                : major === 21
                ? "Minecraft 1.20.5 - 1.21.11"
                : "Minecraft 26.x+ (Latest)";
            const supportsGraal = major === 21 || major === 25;
            const busy = installingJavaMajor === major;
            const busyGraal = installingGraalMajor === major;

            return (
              <div
                key={major}
                className={`rounded-xl border p-4 flex flex-col justify-between gap-3 ${
                  st.isGraalvm
                    ? "border-amber-400/40 bg-gradient-to-b from-amber-500/10 to-slate-900/80"
                    : "border-slate-800 bg-slate-900/70"
                }`}
              >
                <div>
                  <div className="flex items-center justify-between gap-1.5">
                    <span className="font-bold text-sm text-white">Java {major}</span>
                    {st.isGraalvm ? (
                      <span className="inline-flex items-center gap-1 text-[10px] font-extrabold px-2 py-0.5 rounded bg-amber-400/20 text-amber-300 border border-amber-400/35">
                        <Zap className="w-3 h-3" /> GraalVM JIT
                      </span>
                    ) : st.installed ? (
                      <span className="inline-flex items-center gap-1 text-[10px] font-bold px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300">
                        <CheckCircle2 className="w-3 h-3" /> Installed
                      </span>
                    ) : (
                      <span className="text-[10px] font-semibold px-2 py-0.5 rounded bg-slate-800 text-slate-400">
                        Not Installed
                      </span>
                    )}
                  </div>
                  <div className="text-xs text-slate-400 mt-1">{desc}</div>
                  {st.path && (
                    <div
                      className="text-[10px] font-mono text-slate-500 truncate mt-1.5"
                      title={st.path}
                    >
                      {st.path}
                    </div>
                  )}
                </div>

                {!st.installed && (
                  <button
                    disabled={busy || busyGraal}
                    onClick={async () => {
                      if (supportsGraal) {
                        setInstallingGraalMajor(major);
                        await installGraalvm(major);
                        setInstallingGraalMajor(null);
                      } else {
                        setInstallingJavaMajor(major);
                        await installJava(major);
                        setInstallingJavaMajor(null);
                      }
                    }}
                    className={`w-full py-2 rounded-lg text-xs font-semibold flex items-center justify-center gap-1.5 cursor-pointer border ${
                      supportsGraal
                        ? "bg-amber-400/20 hover:bg-amber-400/30 text-amber-300 border-amber-400/35"
                        : "bg-cyan-500/20 hover:bg-cyan-500/30 text-cyan-300 border-cyan-500/30"
                    }`}
                  >
                    {busy || busyGraal ? (
                      <>
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        Installing...
                      </>
                    ) : supportsGraal ? (
                      <>
                        <Zap className="w-3.5 h-3.5" />
                        Install GraalVM JIT
                      </>
                    ) : (
                      <>
                        <Download className="w-3.5 h-3.5" />
                        Auto-Install (Adoptium)
                      </>
                    )}
                  </button>
                )}

                {st.installed && supportsGraal && !st.isGraalvm && (
                  <button
                    disabled={busyGraal}
                    onClick={async () => {
                      setInstallingGraalMajor(major);
                      await installGraalvm(major);
                      setInstallingGraalMajor(null);
                    }}
                    className="w-full py-1.5 rounded-lg bg-amber-400/20 hover:bg-amber-400/30 text-amber-300 border border-amber-400/35 text-[11px] font-bold flex items-center justify-center gap-1.5 cursor-pointer"
                  >
                    {busyGraal ? (
                      <>
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        Upgrading to GraalVM...
                      </>
                    ) : (
                      <>
                        <Zap className="w-3.5 h-3.5" />
                        Upgrade to GraalVM JIT
                      </>
                    )}
                  </button>
                )}
              </div>
            );
          })}
        </div>
      </section>

      {/* 3. Discord Rich Presence & API Options */}
      {draft && (
        <section className="rounded-2xl border border-slate-800 bg-[#101521]/95 p-6 space-y-5">
          <div className="rounded-xl border border-indigo-500/30 bg-indigo-950/20 p-4 space-y-3">
            <div className="flex items-center justify-between gap-3 flex-wrap">
              <div>
                <h3 className="text-sm font-extrabold text-white flex items-center gap-2">
                  <Gamepad2 className="w-4 h-4 text-indigo-400" />
                  Discord Rich Presence
                </h3>
                <p className="text-xs text-slate-400 mt-0.5">
                  Automatically shows on Discord that you are using GoLauncher, which menu/mods you are
                  managing, and which Minecraft Installation, Singleplayer World, or Multiplayer Server you are playing.
                </p>
              </div>

              <label className="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg bg-slate-900/90 border border-slate-700 text-xs font-bold text-slate-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={draft.enableDiscordRpc}
                  onChange={(e) => {
                    const next = { ...draft, enableDiscordRpc: e.target.checked };
                    setDraft(next);
                    updateSettings(next);
                  }}
                  className="accent-emerald-500 w-4 h-4"
                />
                <span>{draft.enableDiscordRpc ? "Enabled" : "Disabled"}</span>
              </label>
            </div>

            <div>
              <div className="flex items-center justify-between gap-2 mb-1">
                <label className="block text-[11px] font-semibold text-slate-400">
                  Official Discord Application Client ID (Optional — create a free "GoLauncher" app for your own Game Page &amp; Icon)
                </label>
                <button
                  type="button"
                  onClick={() => openUrl("https://discord.com/developers/applications")}
                  className="inline-flex items-center gap-1 text-[11px] font-bold text-indigo-300 hover:text-indigo-200 cursor-pointer"
                >
                  <ExternalLink className="w-3 h-3" />
                  <span>Open Discord Developer Portal</span>
                </button>
              </div>
              <div className="flex items-center gap-2">
                <input
                  value={draft.discordClientId}
                  onChange={(e) => setDraft({ ...draft, discordClientId: e.target.value })}
                  placeholder="Optional: Paste your Discord Application ID (upload golauncher-icon.png as asset 'golauncher')"
                  className="flex-1 bg-slate-950 border border-slate-800 rounded-xl px-3.5 py-2 text-xs font-mono text-slate-200 focus:outline-none focus:border-indigo-400"
                />
                <button
                  type="button"
                  onClick={() => updateSettings(draft)}
                  className="px-3.5 py-2 rounded-xl bg-indigo-500/25 hover:bg-indigo-500/35 border border-indigo-400/35 text-indigo-200 font-bold text-xs cursor-pointer transition shrink-0"
                >
                  Apply ID
                </button>
              </div>
            </div>
          </div>

          <div>
            <h2 className="text-base font-bold text-white flex items-center gap-2">
              <KeyRound className="w-5 h-5 text-amber-400" />
              CurseForge API Key & Performance Options
            </h2>
            <p className="text-xs text-slate-400">
              Microsoft Sign-In, Modrinth, and GitHub work out of the box with zero keys • Add a
              CurseForge API Key to unlock CurseForge search & modpack downloads.
            </p>
          </div>

          <div>
            <label className="block text-xs font-semibold text-slate-300 mb-1">
              CurseForge Core API Key (`x-api-key`)
            </label>
            <input
              type="password"
              value={draft.curseforgeApiKey}
              onChange={(e) => setDraft({ ...draft, curseforgeApiKey: e.target.value })}
              placeholder="$2a$10$..."
              className="w-full bg-slate-950 border border-slate-800 rounded-xl px-3.5 py-2 text-xs text-white focus:outline-none focus:border-emerald-500"
            />
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div>
              <label className="block text-xs font-semibold text-slate-300 mb-1">
                Default Memory Allocation ({(draft.defaultMemoryMb / 1024).toFixed(1)} GB of{" "}
                {(draft.totalSystemMemoryMb / 1024).toFixed(0)} GB)
              </label>
              <input
                type="range"
                min={2048}
                max={draft.totalSystemMemoryMb}
                step={512}
                value={draft.defaultMemoryMb}
                onChange={(e) =>
                  setDraft({ ...draft, defaultMemoryMb: Number(e.target.value) })
                }
                className="w-full accent-emerald-500"
              />
            </div>

            <div>
              <label className="block text-xs font-semibold text-slate-300 mb-1">
                Parallel Download Connections ({draft.maxConcurrentDownloads} Threads)
              </label>
              <input
                type="range"
                min={16}
                max={96}
                step={8}
                value={draft.maxConcurrentDownloads}
                onChange={(e) =>
                  setDraft({ ...draft, maxConcurrentDownloads: Number(e.target.value) })
                }
                className="w-full accent-cyan-500"
              />
            </div>
          </div>

          <div>
            <label className="block text-xs font-semibold text-slate-300 mb-1">
              Default JVM Arguments
            </label>
            <input
              value={draft.customJvmArgs}
              onChange={(e) => setDraft({ ...draft, customJvmArgs: e.target.value })}
              className="w-full bg-slate-950 border border-slate-800 rounded-xl px-3.5 py-2 text-xs font-mono text-slate-300 focus:outline-none focus:border-emerald-500"
            />
          </div>

          <div className="flex items-center justify-between pt-2">
            <label className="flex items-center gap-2.5 text-xs text-slate-200 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.autoInstallDependencies}
                onChange={(e) =>
                  setDraft({ ...draft, autoInstallDependencies: e.target.checked })
                }
                className="accent-emerald-500 w-4 h-4"
              />
              <span>Automatically resolve and install required dependencies across sources</span>
            </label>

            <button
              onClick={() => updateSettings(draft)}
              className="px-6 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer transition"
            >
              Save Settings
            </button>
          </div>
        </section>
      )}
    </div>
  );
}
