import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  FileCode2,
  Search,
  Save,
  RotateCcw,
  FolderOpen,
  Loader2,
  Sparkles,
  Check,
  RefreshCw,
} from "lucide-react";
import type { ConfigFileEntry } from "../types";
import { useLauncherStore } from "../stores/launcherStore";

export function ConfigEditorPanel({ profileId }: { profileId: string }) {
  const openFolder = useLauncherStore((s) => s.openFolder);
  const showToast = useLauncherStore((s) => s.showToast);

  const [files, setFiles] = useState<ConfigFileEntry[]>([]);
  const [loadingList, setLoadingList] = useState(true);
  const [search, setSearch] = useState("");
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  const [content, setContent] = useState("");
  const [originalContent, setOriginalContent] = useState("");
  const [loadingFile, setLoadingFile] = useState(false);
  const [saving, setSaving] = useState(false);

  const loadList = async () => {
    setLoadingList(true);
    try {
      const list = await invoke<ConfigFileEntry[]>("list_profile_configs", { profileId });
      setFiles(list);
      if (list.length > 0 && !selectedPath) {
        await openConfigFile(list[0].relPath);
      }
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setLoadingList(false);
    }
  };

  const openConfigFile = async (relPath: string) => {
    setSelectedPath(relPath);
    setLoadingFile(true);
    try {
      const text = await invoke<string>("read_profile_config", {
        profileId,
        relPath,
      });
      setContent(text);
      setOriginalContent(text);
    } catch (err) {
      showToast(`Failed to read ${relPath}: ${String(err)}`, "error");
    } finally {
      setLoadingFile(false);
    }
  };

  useEffect(() => {
    setSelectedPath(null);
    setContent("");
    setOriginalContent("");
    loadList();
  }, [profileId]);

  const isDirty = content !== originalContent;
  const selectedEntry = files.find((f) => f.relPath === selectedPath) ?? null;

  const handleSave = async () => {
    if (!selectedPath) return;
    if (selectedEntry?.extension === "json") {
      try {
        JSON.parse(content);
      } catch (e) {
        showToast(`Invalid JSON syntax: ${String(e)}`, "error");
        return;
      }
    }
    setSaving(true);
    try {
      await invoke("save_profile_config", {
        profileId,
        relPath: selectedPath,
        content,
      });
      setOriginalContent(content);
      setFiles((prev) =>
        prev.map((f) => (f.relPath === selectedPath ? { ...f, hasBackup: true } : f))
      );
      showToast(`Saved ${selectedPath}`, "success");
    } catch (err) {
      showToast(`Save failed: ${String(err)}`, "error");
    } finally {
      setSaving(false);
    }
  };

  const handleResetBackup = async () => {
    if (!selectedPath) return;
    try {
      const restored = await invoke<string>("reset_profile_config", {
        profileId,
        relPath: selectedPath,
      });
      setContent(restored);
      setOriginalContent(restored);
      showToast(`Restored original backup of ${selectedPath}`, "success");
    } catch (err) {
      showToast(String(err), "error");
    }
  };

  const handleFormatJson = () => {
    try {
      const formatted = JSON.stringify(JSON.parse(content), null, 2);
      setContent(formatted);
    } catch (err) {
      showToast(`Cannot format invalid JSON: ${String(err)}`, "error");
    }
  };

  const filteredFiles = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return files;
    return files.filter(
      (f) => f.relPath.toLowerCase().includes(q) || f.fileName.toLowerCase().includes(q)
    );
  }, [files, search]);

  const extBadge = (ext: string) => {
    switch (ext) {
      case "toml":
        return "bg-amber-500/15 text-amber-300 border-amber-500/30";
      case "json":
      case "json5":
        return "bg-cyan-500/15 text-cyan-300 border-cyan-500/30";
      case "properties":
      case "cfg":
      case "conf":
        return "bg-violet-500/15 text-violet-300 border-violet-500/30";
      default:
        return "bg-slate-800 text-slate-300 border-slate-700";
    }
  };

  return (
    <div className="space-y-3 h-full flex flex-col">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-sm font-extrabold text-white flex items-center gap-2">
            <FileCode2 className="w-4 h-4 text-emerald-400" />
            In-App Mod Config Editor ({files.length} files)
          </h2>
          <p className="text-xs text-slate-400">
            Edit mod <code className="text-slate-300">.toml</code>,{" "}
            <code className="text-slate-300">.json</code>,{" "}
            <code className="text-slate-300">.cfg</code>, and{" "}
            <code className="text-slate-300">.properties</code> files directly — automatic original
            backup on first save
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={loadList}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-200 cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loadingList ? "animate-spin" : ""}`} />
            Refresh
          </button>

          <button
            type="button"
            onClick={() => openFolder(profileId, "config")}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-200 cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5 text-cyan-400" />
            Open config/
          </button>
        </div>
      </div>

      {loadingList ? (
        <div className="py-16 flex flex-col items-center justify-center gap-2 text-slate-400">
          <Loader2 className="w-6 h-6 animate-spin text-emerald-400" />
          <span className="text-xs">Scanning config files...</span>
        </div>
      ) : files.length === 0 ? (
        <div className="rounded-2xl border border-dashed border-slate-800 bg-[#0d121c] p-12 text-center space-y-2">
          <FileCode2 className="w-8 h-8 text-slate-600 mx-auto" />
          <div className="text-sm font-bold text-slate-300">No Config Files Yet</div>
          <p className="text-xs text-slate-500">
            Launch this installation at least once so mods generate their config files inside{" "}
            <code>config/</code>.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-3 min-h-[460px]">
          {/* File Explorer Sidebar */}
          <div className="lg:col-span-4 rounded-xl border border-slate-800 bg-[#0d121c] flex flex-col overflow-hidden max-h-[540px]">
            <div className="p-2.5 border-b border-slate-800">
              <div className="relative">
                <Search className="w-3.5 h-3.5 text-slate-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="Filter config files..."
                  className="w-full pl-8 pr-2.5 py-1.5 rounded-lg bg-slate-950 border border-slate-800 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
                />
              </div>
            </div>

            <div className="flex-1 overflow-y-auto p-1.5 space-y-1">
              {filteredFiles.map((f) => {
                const active = f.relPath === selectedPath;
                return (
                  <button
                    key={f.relPath}
                    type="button"
                    onClick={() => openConfigFile(f.relPath)}
                    className={`w-full text-left px-2.5 py-2 rounded-lg border transition cursor-pointer flex items-center justify-between gap-2 ${
                      active
                        ? "bg-emerald-500/15 border-emerald-500/40 text-white"
                        : "bg-transparent border-transparent hover:bg-slate-800/60 text-slate-300"
                    }`}
                  >
                    <div className="min-w-0">
                      <div className="text-xs font-semibold truncate">{f.fileName}</div>
                      <div className="text-[10px] text-slate-500 truncate">{f.relPath}</div>
                    </div>
                    <span
                      className={`text-[9px] uppercase font-bold px-1.5 py-0.5 rounded border shrink-0 ${extBadge(
                        f.extension
                      )}`}
                    >
                      .{f.extension}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Code Editor Pane */}
          <div className="lg:col-span-8 rounded-xl border border-slate-800 bg-[#090d15] flex flex-col overflow-hidden max-h-[540px]">
            <div className="px-3.5 py-2.5 border-b border-slate-800 bg-[#0f141f] flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2 min-w-0">
                <span className="text-xs font-mono font-bold text-slate-200 truncate">
                  {selectedPath || "Select a config file"}
                </span>
                {isDirty ? (
                  <span className="text-[10px] font-bold px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-300">
                    Unsaved
                  </span>
                ) : selectedPath ? (
                  <span className="text-[10px] font-semibold text-emerald-400 inline-flex items-center gap-1">
                    <Check className="w-3 h-3" />
                    Saved
                  </span>
                ) : null}
              </div>

              <div className="flex items-center gap-1.5">
                {selectedEntry?.extension === "json" && (
                  <button
                    type="button"
                    onClick={handleFormatJson}
                    className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-cyan-300 text-[11px] font-semibold cursor-pointer"
                    title="Pretty-print JSON"
                  >
                    <Sparkles className="w-3 h-3" />
                    Format JSON
                  </button>
                )}

                {selectedEntry?.hasBackup && (
                  <button
                    type="button"
                    onClick={handleResetBackup}
                    className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-amber-300 text-[11px] font-semibold cursor-pointer"
                    title="Restore original file before GoLauncher edits"
                  >
                    <RotateCcw className="w-3 h-3" />
                    Restore Backup
                  </button>
                )}

                <button
                  type="button"
                  disabled={!selectedPath || !isDirty || saving}
                  onClick={handleSave}
                  className="flex items-center gap-1.5 px-3 py-1 rounded-lg bg-emerald-500 hover:bg-emerald-400 disabled:opacity-40 text-slate-950 font-extrabold text-[11px] cursor-pointer"
                >
                  {saving ? (
                    <Loader2 className="w-3 h-3 animate-spin" />
                  ) : (
                    <Save className="w-3 h-3" />
                  )}
                  Save
                </button>
              </div>
            </div>

            {loadingFile ? (
              <div className="flex-1 flex items-center justify-center text-slate-400 gap-2 text-xs">
                <Loader2 className="w-4 h-4 animate-spin text-emerald-400" />
                Loading file...
              </div>
            ) : (
              <textarea
                value={content}
                onChange={(e) => setContent(e.target.value)}
                onKeyDown={(e) => {
                  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
                    e.preventDefault();
                    if (isDirty) handleSave();
                  }
                }}
                spellCheck={false}
                className="flex-1 w-full bg-[#070a11] text-slate-200 font-mono text-xs leading-relaxed p-4 focus:outline-none resize-none"
                placeholder="Select a file on the left to inspect or edit..."
              />
            )}
          </div>
        </div>
      )}
    </div>
  );
}
