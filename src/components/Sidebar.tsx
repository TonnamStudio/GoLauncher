import { useState } from "react";
import {
  Boxes,
  PackageSearch,
  Terminal,
  Settings,
  ShieldCheck,
  User,
  Loader2,
  Radio,
  Maximize2,
  ChevronUp,
  Check,
  Plus,
  RefreshCw,
  Download,
  Cloud,
  Zap,
  Shirt,
} from "lucide-react";
import { useLauncherStore, type NavSection } from "../stores/launcherStore";

const OPTIONS_MENU: {
  id: NavSection;
  label: string;
  sub: string;
  icon: typeof Boxes;
}[] = [
  {
    id: "installations",
    label: "Installations",
    sub: "Instances & Mods",
    icon: Boxes,
  },
  {
    id: "modpacks",
    label: "Browse Modpacks",
    sub: "Modrinth & CurseForge",
    icon: PackageSearch,
  },
  {
    id: "cloud-sync",
    label: "Cloud Sync",
    sub: "Google Drive Backup",
    icon: Cloud,
  },
  {
    id: "console",
    label: "Console & Logs",
    sub: "Live Logs & Crash Fixer",
    icon: Terminal,
  },
  {
    id: "settings",
    label: "Options & Accounts",
    sub: "Auth, Java, RAM & API",
    icon: Settings,
  },
];

export function Sidebar() {
  const activeSection = useLauncherStore((s) => s.activeSection);
  const setActiveSection = useLauncherStore((s) => s.setActiveSection);
  const closeInstallation = useLauncherStore((s) => s.closeInstallation);
  const profiles = useLauncherStore((s) => s.profiles);
  const accounts = useLauncherStore((s) => s.accounts);
  const switchAccount = useLauncherStore((s) => s.switchAccount);
  const signInWithMicrosoft = useLauncherStore((s) => s.signInWithMicrosoft);
  const isSigningInMicrosoft = useLauncherStore((s) => s.isSigningInMicrosoft);
  const activeDownload = useLauncherStore((s) => s.activeDownload);
  const restoreLoadingModal = useLauncherStore((s) => s.restoreLoadingModal);
  const runningProfileId = useLauncherStore((s) => s.runningProfileId);
  const stopRunningGame = useLauncherStore((s) => s.stopRunningGame);
  const lastCrash = useLauncherStore((s) => s.lastCrash);

  const launcherVersion = useLauncherStore((s) => s.launcherVersion);
  const launcherUpdate = useLauncherStore((s) => s.launcherUpdate);
  const checkingLauncherUpdate = useLauncherStore((s) => s.checkingLauncherUpdate);
  const checkLauncherUpdate = useLauncherStore((s) => s.checkLauncherUpdate);
  const openUpdateModal = useLauncherStore((s) => s.openUpdateModal);
  const settings = useLauncherStore((s) => s.settings);
  const togglePerformanceMode = useLauncherStore((s) => s.togglePerformanceMode);

  const [accountMenuOpen, setAccountMenuOpen] = useState(false);

  const activeAccount = accounts.find((a) => a.isActive);
  const runningProfile = profiles.find((p) => p.id === runningProfileId);
  const perfEnabled = settings?.performanceMode ?? false;

  return (
    <aside className="w-60 shrink-0 bg-[#0d1017] border-r border-slate-800/90 flex flex-col justify-between p-3 select-none relative">
      {/* Top Options Section */}
      <div className="space-y-4">
        <div className="px-2 pt-1">
          <div className="text-[10px] font-bold uppercase tracking-wider text-slate-500">
            Options
          </div>
        </div>

        <nav className="space-y-1">
          {OPTIONS_MENU.map((item) => {
            const Icon = item.icon;
            const isActive = activeSection === item.id;
            return (
              <button
                key={item.id}
                onClick={() => {
                  setAccountMenuOpen(false);
                  if (item.id === "installations" && activeSection === "installations") {
                    closeInstallation();
                  } else {
                    setActiveSection(item.id);
                  }
                }}
                className={`w-full flex items-center gap-3 px-3 py-2.5 rounded-xl text-left transition cursor-pointer ${
                  isActive
                    ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/35"
                    : "text-slate-400 hover:text-slate-100 hover:bg-slate-900 border border-transparent"
                }`}
              >
                <Icon className={`w-4 h-4 shrink-0 ${isActive ? "text-emerald-400" : ""}`} />
                <div className="min-w-0 flex-1">
                  <div className="text-xs font-bold truncate">{item.label}</div>
                  <div className="text-[10px] text-slate-500 truncate">{item.sub}</div>
                </div>
                {item.id === "installations" && profiles.length > 0 && (
                  <span className="text-[10px] font-bold px-1.5 py-0.5 rounded bg-slate-800 text-slate-300">
                    {profiles.length}
                  </span>
                )}
                {item.id === "console" && lastCrash && (
                  <span className="w-2 h-2 rounded-full bg-rose-500" />
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Bottom Status, Performance Mode Switch, 1-Click Updater & Quick Account Switcher */}
      <div className="space-y-2 relative">
        {/* 1-Click Performance Mode Switch */}
        <button
          type="button"
          role="switch"
          aria-checked={perfEnabled}
          onClick={() => togglePerformanceMode(!perfEnabled)}
          className={`w-full rounded-xl p-2.5 border flex items-center justify-between gap-2 text-left transition cursor-pointer ${
            perfEnabled
              ? "bg-gradient-to-r from-amber-500/20 via-emerald-500/15 to-cyan-500/10 border-amber-400/50 shadow-lg shadow-amber-500/10"
              : "bg-slate-900/75 hover:bg-slate-800/90 border-slate-800"
          }`}
          title="Pure OS, CPU, JVM C2 JIT, GPU & Background-App Optimizer for Max FPS (never downloads mods or edits game settings)"
        >
          <div className="flex items-center gap-2.5 min-w-0">
            <div
              className={`w-7 h-7 rounded-lg flex items-center justify-center shrink-0 transition ${
                perfEnabled
                  ? "bg-amber-400 text-slate-950 shadow-md shadow-amber-400/30"
                  : "bg-slate-800 text-slate-400"
              }`}
            >
              <Zap className="w-4 h-4 fill-current" />
            </div>
            <div className="min-w-0">
              <div
                className={`text-xs font-extrabold truncate ${
                  perfEnabled ? "text-amber-300" : "text-slate-200"
                }`}
              >
                Performance Mode
              </div>
              <div className="text-[10px] text-slate-400 truncate">
                {perfEnabled ? "OS + JIT + GPU Boost ON" : "Zero Visual Loss • Max FPS"}
              </div>
            </div>
          </div>

          <div
            className={`w-9 h-5 rounded-full p-0.5 transition-colors shrink-0 flex items-center ${
              perfEnabled ? "bg-amber-400 justify-end" : "bg-slate-700 justify-start"
            }`}
          >
            <div className="w-4 h-4 rounded-full bg-slate-950 shadow-sm" />
          </div>
        </button>

        {launcherUpdate?.hasUpdate ? (
          <div className="w-full rounded-xl bg-gradient-to-r from-emerald-500/20 to-cyan-500/15 border border-emerald-400/45 p-2.5 space-y-2">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] font-extrabold text-emerald-300 truncate">
                Update v{launcherUpdate.latestVersion} Ready
              </span>
              <span className="text-[10px] font-mono text-slate-400">
                v{launcherVersion}
              </span>
            </div>
            <button
              onClick={openUpdateModal}
              className="w-full py-1.5 px-3 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-extrabold text-xs flex items-center justify-center gap-1.5 shadow-md shadow-emerald-500/20 cursor-pointer transition"
            >
              <Download className="w-3.5 h-3.5" />
              <span>Update Now</span>
            </button>
          </div>
        ) : (
          <div className="w-full rounded-xl bg-slate-900/60 border border-slate-800/80 px-2.5 py-1.5 flex items-center justify-between gap-2">
            <span className="text-[11px] font-semibold text-slate-400 truncate">
              GoLauncher <span className="font-mono text-slate-300">v{launcherVersion}</span>
            </span>
            <button
              disabled={checkingLauncherUpdate}
              onClick={() => checkLauncherUpdate(false)}
              className="inline-flex items-center gap-1 text-[11px] font-bold text-emerald-400 hover:text-emerald-300 disabled:opacity-50 cursor-pointer transition"
              title="Check GitHub for GoLauncher updates"
            >
              <RefreshCw
                className={`w-3 h-3 ${checkingLauncherUpdate ? "animate-spin" : ""}`}
              />
              <span>{checkingLauncherUpdate ? "Checking..." : "Update"}</span>
            </button>
          </div>
        )}

        {runningProfile && (
          <div className="w-full rounded-xl bg-emerald-950/40 border border-emerald-500/30 p-2.5 flex items-center justify-between gap-2">
            <button
              onClick={() => setActiveSection("console")}
              className="min-w-0 flex-1 text-left cursor-pointer"
            >
              <div className="flex items-center gap-2 text-xs font-bold text-emerald-300">
                <Radio className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                <span className="truncate">{runningProfile.name}</span>
              </div>
              <div className="text-[10px] text-slate-400 mt-0.5">Click for Live Console</div>
            </button>

            <button
              onClick={() => stopRunningGame(runningProfile.id)}
              className="px-2.5 py-1 rounded-lg bg-rose-500/20 hover:bg-rose-500 text-rose-300 hover:text-white border border-rose-500/40 text-[11px] font-bold transition cursor-pointer shrink-0"
              title="Force Stop Minecraft"
            >
              Stop
            </button>
          </div>
        )}

        {/* Active Download Queue Progress */}
        {activeDownload && (
          <button
            onClick={restoreLoadingModal}
            className="w-full text-left rounded-xl bg-slate-900/95 hover:bg-slate-800 border border-slate-800 p-2.5 space-y-1.5 transition cursor-pointer"
            title="Click to expand Loading Screen"
          >
            <div className="flex items-center justify-between gap-2 text-[11px]">
              <span className="flex items-center gap-1.5 font-semibold text-emerald-300 truncate">
                {!activeDownload.finished && (
                  <Loader2 className="w-3 h-3 animate-spin shrink-0" />
                )}
                <span className="truncate">{activeDownload.title}</span>
              </span>
              <span className="flex items-center gap-1 font-mono text-slate-300 shrink-0">
                {Math.round(activeDownload.percent)}%
                <Maximize2 className="w-2.5 h-2.5 text-slate-500" />
              </span>
            </div>
            <div className="flex items-center justify-between text-[10px] text-slate-500">
              <span className="truncate">{activeDownload.stage}</span>
              {activeDownload.speedMbps > 0.05 && (
                <span className="font-mono text-cyan-400 shrink-0 ml-1">
                  {activeDownload.speedMbps.toFixed(1)} MB/s
                </span>
              )}
            </div>
            <div className="w-full h-1.5 bg-slate-800 rounded-full overflow-hidden">
              <div
                className="h-full bg-gradient-to-r from-emerald-400 to-cyan-400 transition-all duration-200"
                style={{ width: `${Math.min(100, Math.max(3, activeDownload.percent))}%` }}
              />
            </div>
          </button>
        )}

        {/* Quick Account Popover Menu (CurseForge / Prism style) */}
        {accountMenuOpen && (
          <div className="absolute bottom-14 left-0 right-0 z-50 rounded-2xl bg-[#131926] border border-slate-700/90 shadow-2xl p-2 space-y-1.5">
            <div className="px-2 py-1 text-[10px] font-bold uppercase tracking-wider text-slate-400">
              Switch Account
            </div>

            <div className="max-h-44 overflow-y-auto space-y-1">
              {accounts.map((acc) => (
                <button
                  key={acc.id}
                  onClick={async () => {
                    await switchAccount(acc.id);
                    setAccountMenuOpen(false);
                  }}
                  className={`w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-xl text-left text-xs transition cursor-pointer ${
                    acc.isActive
                      ? "bg-emerald-500/15 text-emerald-200 border border-emerald-500/30"
                      : "hover:bg-slate-800/80 text-slate-300"
                  }`}
                >
                  <div className="flex items-center gap-2 min-w-0">
                    {acc.accountType === "microsoft" ? (
                      <img
                        src={`https://mc-heads.net/avatar/${encodeURIComponent(acc.username)}/28`}
                        alt={acc.username}
                        className="w-6 h-6 rounded-md bg-slate-900 shrink-0"
                      />
                    ) : (
                      <div className="w-6 h-6 rounded-md bg-slate-800 flex items-center justify-center shrink-0">
                        <User className="w-3.5 h-3.5 text-amber-400" />
                      </div>
                    )}
                    <div className="min-w-0">
                      <div className="font-bold truncate">{acc.username}</div>
                      <div className="text-[10px] text-slate-400 capitalize">
                        {acc.accountType}
                      </div>
                    </div>
                  </div>
                  {acc.isActive && <Check className="w-3.5 h-3.5 text-emerald-400 shrink-0" />}
                </button>
              ))}
            </div>

            <div className="border-t border-slate-800 pt-1.5 space-y-1">
              <button
                disabled={isSigningInMicrosoft}
                onClick={async () => {
                  setAccountMenuOpen(false);
                  await signInWithMicrosoft();
                }}
                className="w-full flex items-center justify-center gap-1.5 py-2 px-3 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 font-bold text-xs cursor-pointer transition"
              >
                {isSigningInMicrosoft ? (
                  <>
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                    <span>Signing in...</span>
                  </>
                ) : (
                  <>
                    <Plus className="w-3.5 h-3.5 stroke-[2.5]" />
                    <span>Sign in with Microsoft</span>
                  </>
                )}
              </button>

              <button
                onClick={() => {
                  setAccountMenuOpen(false);
                  setActiveSection("skins");
                }}
                className={`w-full flex items-center justify-center gap-1.5 py-2 px-3 rounded-xl text-xs font-bold cursor-pointer transition border ${
                  activeSection === "skins"
                    ? "bg-cyan-500/20 text-cyan-200 border-cyan-500/40"
                    : "bg-slate-800/90 hover:bg-slate-700/90 text-slate-100 border-slate-700/80"
                }`}
              >
                <Shirt className="w-3.5 h-3.5 text-cyan-400" />
                <span>Skin &amp; Cape Changer</span>
              </button>

              <button
                onClick={() => {
                  setAccountMenuOpen(false);
                  setActiveSection("settings");
                }}
                className="w-full py-1.5 px-2.5 rounded-lg hover:bg-slate-800 text-[11px] font-semibold text-slate-400 hover:text-slate-200 text-center cursor-pointer"
              >
                Manage All Accounts...
              </button>
            </div>
          </div>
        )}

        {/* Active Account Button */}
        <button
          onClick={() => setAccountMenuOpen((o) => !o)}
          className="w-full rounded-xl bg-[#121722] hover:bg-slate-800/90 border border-slate-800 p-2.5 flex items-center justify-between gap-2 text-left transition cursor-pointer"
          title="Click to switch account or sign in with Microsoft"
        >
          <div className="flex items-center gap-2.5 min-w-0">
            {activeAccount?.accountType === "microsoft" ? (
              <img
                src={`https://mc-heads.net/avatar/${encodeURIComponent(activeAccount.username)}/32`}
                alt={activeAccount.username}
                className="w-8 h-8 rounded-lg bg-slate-900 border border-slate-700 shrink-0"
              />
            ) : (
              <div className="w-8 h-8 rounded-lg bg-slate-900 border border-slate-700 flex items-center justify-center shrink-0">
                {isSigningInMicrosoft ? (
                  <Loader2 className="w-4 h-4 animate-spin text-emerald-400" />
                ) : activeAccount ? (
                  <User className="w-4 h-4 text-amber-400" />
                ) : (
                  <ShieldCheck className="w-4 h-4 text-emerald-400" />
                )}
              </div>
            )}
            <div className="min-w-0">
              <div className="text-xs font-bold text-slate-100 truncate">
                {isSigningInMicrosoft
                  ? "Signing in..."
                  : activeAccount
                  ? activeAccount.username
                  : "Sign In"}
              </div>
              <div className="text-[10px] text-slate-400">
                {activeAccount?.accountType === "microsoft"
                  ? "Microsoft Account"
                  : "Offline Account"}
              </div>
            </div>
          </div>

          <ChevronUp
            className={`w-4 h-4 text-slate-500 transition-transform shrink-0 ${
              accountMenuOpen ? "rotate-180" : ""
            }`}
          />
        </button>
      </div>
    </aside>
  );
}
