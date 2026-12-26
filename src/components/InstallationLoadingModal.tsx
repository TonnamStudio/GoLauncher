import {
  CheckCircle2,
  Circle,
  Loader2,
  Minimize2,
  Gauge,
  Rocket,
  DownloadCloud,
} from "lucide-react";
import { useLauncherStore } from "../stores/launcherStore";
import { ProfileIcon } from "./ProfileIcon";

function resolvePipelineStep(taskId: string, stage: string): number {
  const lowId = taskId.toLowerCase();
  const lowStage = stage.toLowerCase();
  if (lowId.includes("java") || lowStage.includes("java")) return 0;
  if (lowId.includes("manifest") || lowId.includes("client") || lowStage.includes("client.jar"))
    return 1;
  if (lowId === "mc-libs" || (lowStage.includes("libraries") && !lowStage.includes("modloader")))
    return 2;
  if (lowId.includes("assets") || lowStage.includes("assets")) return 3;
  return 4;
}

const PIPELINE_STEPS = [
  "Java Runtime",
  "Minecraft Client",
  "Core Libraries",
  "Game Assets",
  "Modloader & JVM",
];

export function InstallationLoadingModal() {
  const loadingModal = useLauncherStore((s) => s.loadingModal);
  const minimizeLoadingModal = useLauncherStore((s) => s.minimizeLoadingModal);
  const activeDownload = useLauncherStore((s) => s.activeDownload);
  const profiles = useLauncherStore((s) => s.profiles);

  if (!loadingModal || loadingModal.minimized) {
    return null;
  }

  const targetProfile = profiles.find((p) => p.id === loadingModal.profileId);
  const progress = activeDownload;
  const percent = progress ? Math.min(100, Math.max(3, progress.percent)) : 8;
  const title =
    progress?.title ||
    (loadingModal.mode === "launch"
      ? `Launching ${targetProfile?.name ?? "Installation"}`
      : `Installing ${targetProfile?.name ?? "Installation"}`);
  const stage =
    progress?.stage ||
    (loadingModal.mode === "launch"
      ? "Verifying game files and starting Minecraft..."
      : "Preparing installation files...");
  const speed = progress?.speedMbps ?? 0;
  const currentStep = progress
    ? resolvePipelineStep(progress.taskId, progress.stage)
    : 0;

  return (
    <div className="fixed inset-0 z-50 bg-black/80 backdrop-blur-md flex items-center justify-center p-4 select-none">
      <div className="w-full max-w-lg rounded-2xl bg-[#0e131f] border border-emerald-500/35 shadow-2xl shadow-emerald-950/50 p-6 space-y-5 relative overflow-hidden">
        {/* Top Ambient Glow */}
        <div className="absolute -top-24 -right-24 w-56 h-56 rounded-full bg-emerald-500/10 blur-3xl pointer-events-none" />

        {/* Header */}
        <div className="flex items-start justify-between gap-3 relative">
          <div className="flex items-center gap-3.5 min-w-0">
            <div className="relative shrink-0">
              <ProfileIcon
                icon={targetProfile?.icon || "builtin:modpack"}
                className="w-13 h-13"
                textClassName="text-2xl"
              />
              <span className="absolute -bottom-1 -right-1 w-5 h-5 rounded-full bg-emerald-500 text-slate-950 flex items-center justify-center">
                {loadingModal.mode === "launch" ? (
                  <Rocket className="w-3 h-3" />
                ) : (
                  <DownloadCloud className="w-3 h-3" />
                )}
              </span>
            </div>

            <div className="min-w-0">
              <div className="text-[10px] font-bold uppercase tracking-wider text-emerald-400">
                {loadingModal.mode === "launch"
                  ? "Launching Installation"
                  : "Downloading Installation"}
              </div>
              <h3 className="text-base font-extrabold text-white truncate">{title}</h3>
              {targetProfile && (
                <div className="text-xs text-slate-400 mt-0.5">
                  Minecraft{" "}
                  <span className="text-slate-200 font-semibold">
                    {targetProfile.gameVersion}
                  </span>{" "}
                  •{" "}
                  <span className="uppercase text-emerald-300 font-bold">
                    {targetProfile.loader}
                  </span>
                </div>
              )}
            </div>
          </div>

          <button
            onClick={minimizeLoadingModal}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-xs text-slate-400 hover:text-slate-200 transition cursor-pointer shrink-0"
            title="Minimize to sidebar"
          >
            <Minimize2 className="w-3.5 h-3.5" />
            <span>Hide</span>
          </button>
        </div>

        {/* 5-Stage Pipeline Steps */}
        <div className="grid grid-cols-5 gap-1.5 pt-1">
          {PIPELINE_STEPS.map((label, idx) => {
            const isDone = idx < currentStep;
            const isCurrent = idx === currentStep;
            return (
              <div
                key={label}
                className={`rounded-xl p-2 border text-center space-y-1 transition ${
                  isCurrent
                    ? "bg-emerald-500/15 border-emerald-500/50 text-emerald-200"
                    : isDone
                    ? "bg-slate-900/80 border-emerald-500/25 text-emerald-400"
                    : "bg-slate-950/60 border-slate-800/80 text-slate-500"
                }`}
              >
                <div className="flex justify-center">
                  {isDone ? (
                    <CheckCircle2 className="w-4 h-4 text-emerald-400" />
                  ) : isCurrent ? (
                    <Loader2 className="w-4 h-4 animate-spin text-emerald-400" />
                  ) : (
                    <Circle className="w-4 h-4 text-slate-700" />
                  )}
                </div>
                <div className="text-[10px] font-bold leading-tight truncate">{label}</div>
              </div>
            );
          })}
        </div>

        {/* Progress Bar & Speed Readout */}
        <div className="rounded-xl bg-slate-950/90 border border-slate-800 p-4 space-y-2.5">
          <div className="flex items-center justify-between gap-2 text-xs">
            <span className="text-slate-200 font-medium truncate">{stage}</span>
            <span className="font-mono font-bold text-emerald-400 shrink-0">
              {Math.round(percent)}%
            </span>
          </div>

          <div className="w-full h-2.5 bg-slate-900 rounded-full overflow-hidden border border-slate-800">
            <div
              className="h-full bg-gradient-to-r from-emerald-500 via-teal-400 to-cyan-400 transition-all duration-200"
              style={{ width: `${percent}%` }}
            />
          </div>

          <div className="flex items-center justify-between text-[11px] text-slate-400">
            <span>
              {progress && progress.total > 1
                ? `Files: ${progress.completed.toLocaleString()} / ${progress.total.toLocaleString()}`
                : "High-speed 64-thread downloader active"}
            </span>

            {speed > 0.05 && (
              <span className="inline-flex items-center gap-1 font-mono text-cyan-300 font-semibold">
                <Gauge className="w-3.5 h-3.5" />
                {speed.toFixed(1)} MB/s
              </span>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
