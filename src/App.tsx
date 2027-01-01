import { useEffect } from "react";
import { Loader2 } from "lucide-react";
import { Titlebar } from "./components/Titlebar";
import { Sidebar } from "./components/Sidebar";
import { InstallationLoadingModal } from "./components/InstallationLoadingModal";
import { LauncherUpdateModal } from "./components/LauncherUpdateModal";
import { ModConflictModal } from "./components/ModConflictModal";
import { MusicMiniPlayer } from "./components/MusicMiniPlayer";
import { InstallationsPage } from "./pages/InstallationsPage";
import { InstallationDetailPage } from "./pages/InstallationDetailPage";
import { BrowseModpacksPage } from "./pages/BrowseModpacksPage";
import { SkinsPage } from "./pages/SkinsPage";
import { MusicPage } from "./pages/MusicPage";
import { CloudSyncPage } from "./pages/CloudSyncPage";
import { ConsolePage } from "./pages/ConsolePage";
import { SettingsPage } from "./pages/SettingsPage";
import { useLauncherStore } from "./stores/launcherStore";

export default function App() {
  const isBooting = useLauncherStore((s) => s.isBooting);
  const bootStage = useLauncherStore((s) => s.bootStage);
  const activeSection = useLauncherStore((s) => s.activeSection);
  const openInstallationId = useLauncherStore((s) => s.openInstallationId);
  const initApp = useLauncherStore((s) => s.initApp);
  const toast = useLauncherStore((s) => s.toast);

  useEffect(() => {
    initApp();
  }, []);

  return (
    <div className="h-screen w-screen bg-[#090b10] text-slate-100 flex flex-col overflow-hidden select-none">
      <Titlebar />

      {isBooting ? (
        /* Startup Loading Screen */
        <div className="flex-1 flex flex-col items-center justify-center bg-[#0a0d14] gap-4">
          <img
            src="/golauncher-icon.png"
            alt="GoLauncher 1.3.0"
            draggable={false}
            className="w-20 h-20 rounded-2xl object-contain shadow-2xl shadow-emerald-500/25"
          />
          <div className="text-center space-y-1.5">
            <h1 className="text-lg font-extrabold tracking-tight text-white">GoLauncher 1.3.0</h1>
            <div className="flex items-center justify-center gap-2 text-xs text-emerald-300">
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
              <span>{bootStage}</span>
            </div>
          </div>
        </div>
      ) : (
        /* Strict Two-Pane Layout + Persistent Bottom Music Mini-Player */
        <div className="flex-1 flex flex-col min-h-0">
          <div className="flex-1 flex min-h-0">
            <Sidebar />

            <main className="flex-1 min-w-0 h-full overflow-hidden bg-[#0a0d14] relative">
              {activeSection === "installations" &&
                (openInstallationId ? <InstallationDetailPage /> : <InstallationsPage />)}

              {activeSection === "modpacks" && <BrowseModpacksPage />}

              {activeSection === "skins" && <SkinsPage />}

              {activeSection === "music" && <MusicPage />}

              {activeSection === "cloud-sync" && <CloudSyncPage />}

              {activeSection === "console" && <ConsolePage />}

              {activeSection === "settings" && (
                <div className="h-full overflow-y-auto p-6">
                  <SettingsPage />
                </div>
              )}
            </main>
          </div>
          <MusicMiniPlayer />
        </div>
      )}

      {/* Full Installation Download / Launch Loading Screen Modal */}
      <InstallationLoadingModal />

      {/* Pre-Launch Mod Conflict & Missing Dependency Checker Modal */}
      <ModConflictModal />

      {/* 1-Click In-App Self-Update Modal */}
      <LauncherUpdateModal />

      {/* Toast Feedback */}
      {toast && (
        <div
          className={`fixed bottom-5 right-6 z-50 px-4 py-2.5 rounded-xl border text-xs font-semibold shadow-2xl backdrop-blur-md transition ${
            toast.type === "error"
              ? "bg-rose-950/90 border-rose-500/50 text-rose-200"
              : toast.type === "success"
              ? "bg-emerald-950/90 border-emerald-500/50 text-emerald-200"
              : "bg-slate-900/95 border-slate-700 text-slate-200"
          }`}
        >
          {toast.message}
        </div>
      )}
    </div>
  );
}
