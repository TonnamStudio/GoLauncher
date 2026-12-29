import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Shirt,
  Upload,
  RefreshCw,
  Trash2,
  CheckCircle2,
  ShieldCheck,
  UserSearch,
  Sparkles,
  Loader2,
  Eye,
  XCircle,
  AlertTriangle,
} from "lucide-react";
import { Skin3DViewer } from "../components/Skin3DViewer";
import { useLauncherStore } from "../stores/launcherStore";
import type { LocalSkinEntry, MinecraftSkinProfile } from "../types";

/** Renders a crisp pixel-art face thumbnail cropped from a 64x64 / 64x32 skin PNG. */
function SkinFaceThumb({ dataUrl, name }: { dataUrl: string; name: string }) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  useEffect(() => {
    const c = canvasRef.current;
    if (!c) return;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    const img = new Image();
    img.onload = () => {
      ctx.clearRect(0, 0, c.width, c.height);
      ctx.imageSmoothingEnabled = false;
      // Base face (8,8,8,8) + Hat outer layer (40,8,8,8)
      ctx.drawImage(img, 8, 8, 8, 8, 0, 0, c.width, c.height);
      ctx.drawImage(img, 40, 8, 8, 8, 0, 0, c.width, c.height);
    };
    img.src = dataUrl;
  }, [dataUrl]);

  return (
    <canvas
      ref={canvasRef}
      width={44}
      height={44}
      aria-label={name}
      className="w-11 h-11 rounded-lg bg-slate-950 border border-slate-700 shrink-0"
    />
  );
}

/** Renders a crisp pixel-art front Cape thumbnail cropped from a 64x32 Mojang cape PNG. */
function CapeFrontThumb({ dataUrl, alias }: { dataUrl?: string | null; alias: string }) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  useEffect(() => {
    if (!dataUrl) return;
    const c = canvasRef.current;
    if (!c) return;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    const img = new Image();
    img.onload = () => {
      ctx.clearRect(0, 0, c.width, c.height);
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(img, 1, 1, 10, 16, 0, 0, c.width, c.height);
    };
    img.src = dataUrl;
  }, [dataUrl]);

  if (!dataUrl) {
    return (
      <div className="w-7 h-11 rounded bg-slate-950 border border-slate-700 flex items-center justify-center shrink-0">
        <Sparkles className="w-3.5 h-3.5 text-amber-400" />
      </div>
    );
  }
  return (
    <canvas
      ref={canvasRef}
      width={28}
      height={44}
      aria-label={alias}
      className="w-7 h-11 rounded bg-slate-950 border border-slate-700 shrink-0"
    />
  );
}

export function SkinsPage() {
  const accounts = useLauncherStore((s) => s.accounts);
  const signInWithMicrosoft = useLauncherStore((s) => s.signInWithMicrosoft);
  const showToast = useLauncherStore((s) => s.showToast);

  const activeAccount = accounts.find((a) => a.isActive);
  const [profile, setProfile] = useState<MinecraftSkinProfile | null>(null);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [cooldownSecs, setCooldownSecs] = useState(0);

  const [selectedVariant, setSelectedVariant] = useState<"classic" | "slim">("classic");
  const [previewSkinUrl, setPreviewSkinUrl] = useState<string | null>(null);
  const [previewCapeUrl, setPreviewCapeUrl] = useState<string | null>(null);
  const [previewVariant, setPreviewVariant] = useState<"classic" | "slim">("classic");

  const [importUsername, setImportUsername] = useState("");
  const [importingUser, setImportingUser] = useState(false);

  useEffect(() => {
    if (cooldownSecs <= 0) return;
    const t = setTimeout(() => setCooldownSecs((s) => Math.max(0, s - 1)), 1000);
    return () => clearTimeout(t);
  }, [cooldownSecs]);

  const applyProfileState = (data: MinecraftSkinProfile, preservePreview = false) => {
    setProfile(data);
    const v = data.activeVariant === "slim" ? "slim" : "classic";
    setSelectedVariant(v);
    if (!preservePreview) {
      setPreviewVariant(v);
      setPreviewSkinUrl(data.activeSkinDataUrl ?? data.localSkins[0]?.dataUrl ?? null);
    }
    setPreviewCapeUrl(data.activeCapeDataUrl ?? null);
  };

  const loadSkinProfile = async (forceRefresh = false) => {
    setLoading(true);
    try {
      const data = await invoke<MinecraftSkinProfile>("get_skin_profile", {
        forceRefresh,
      });
      applyProfileState(data);
    } catch (err) {
      showToast(`Failed to load skin profile: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadSkinProfile(false);
  }, [activeAccount?.id]);

  const handleUploadPng = async () => {
    const picked = await open({
      multiple: false,
      filters: [{ name: "Minecraft Skin PNG (64x64 or 64x32)", extensions: ["png"] }],
    });
    if (!picked || Array.isArray(picked)) return;
    setBusy(true);
    try {
      const updated = await invoke<MinecraftSkinProfile>("upload_skin_file", {
        filePath: picked,
        variant: selectedVariant,
        saveToWardrobe: true,
        skinName: null,
      });
      applyProfileState(updated);
      setCooldownSecs(4);
      showToast(
        updated.accountType === "microsoft"
          ? "Skin uploaded & applied to your Minecraft account!"
          : "Skin saved to your local wardrobe!",
        "success"
      );
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setBusy(false);
    }
  };

  const handleImportByUsername = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!importUsername.trim()) return;
    setImportingUser(true);
    try {
      const entry = await invoke<LocalSkinEntry>("import_skin_by_username", {
        targetUsername: importUsername.trim(),
      });
      setImportUsername("");
      setPreviewSkinUrl(entry.dataUrl);
      const v = entry.variant === "slim" ? "slim" : "classic";
      setPreviewVariant(v);
      setSelectedVariant(v);
      // Update local wardrobe directly in state — ZERO Mojang /minecraft/profile call!
      setProfile((prev) =>
        prev
          ? {
              ...prev,
              localSkins: [entry, ...prev.localSkins.filter((s) => s.id !== entry.id)],
            }
          : prev
      );
      showToast(`Imported "${entry.name}"'s skin into your wardrobe!`, "success");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setImportingUser(false);
    }
  };

  const handleApplyWardrobe = async (entry: LocalSkinEntry) => {
    if (busy || cooldownSecs > 0) return;
    setBusy(true);
    try {
      const updated = await invoke<MinecraftSkinProfile>("apply_wardrobe_skin", {
        skinId: entry.id,
        variantOverride: selectedVariant,
      });
      applyProfileState(updated);
      setCooldownSecs(4);
      showToast(`Applied "${entry.name}" to your Minecraft account!`, "success");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteWardrobe = async (skinId: string) => {
    try {
      // Returns updated local skins directly — ZERO Mojang API call!
      const nextLocal = await invoke<LocalSkinEntry[]>("delete_wardrobe_skin", { skinId });
      setProfile((prev) => (prev ? { ...prev, localSkins: nextLocal } : prev));
      showToast("Removed skin from wardrobe", "info");
    } catch (err) {
      showToast(String(err), "error");
    }
  };

  const handleSelectCape = async (capeId: string | null) => {
    if (busy || cooldownSecs > 0) return;
    setBusy(true);
    try {
      const updated = await invoke<MinecraftSkinProfile>("set_active_cape", { capeId });
      applyProfileState(updated, true);
      setCooldownSecs(4);
      showToast(capeId ? "Cape equipped!" : "Cape hidden", "success");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setBusy(false);
    }
  };

  const isMicrosoft = profile?.accountType === "microsoft";

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="max-w-6xl mx-auto space-y-6 pb-8">
        {/* Top Header */}
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-xl font-extrabold text-white flex items-center gap-2.5">
              <Shirt className="w-6 h-6 text-emerald-400" />
              3D Skin &amp; Cape Manager
            </h1>
            <p className="text-xs text-slate-400 mt-0.5">
              Preview your character in 3D, upload custom 64×64 PNG skins, switch Classic/Slim models, import skins by username, and equip official Capes directly via Mojang API.
            </p>
          </div>

          <div className="flex items-center gap-2">
            {cooldownSecs > 0 && (
              <span className="text-[11px] font-mono px-2.5 py-1.5 rounded-xl bg-amber-500/15 border border-amber-500/35 text-amber-300">
                Mojang cooldown: {cooldownSecs}s
              </span>
            )}
            <button
              type="button"
              disabled={loading}
              onClick={() => loadSkinProfile(true)}
              className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-bold text-slate-200 cursor-pointer transition"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
              <span>Refresh Profile</span>
            </button>
          </div>
        </div>

        {/* Non-blocking Mojang Rate-Limit / Cache Notice */}
        {profile?.notice && (
          <div className="rounded-2xl border border-amber-500/40 bg-amber-950/25 px-4 py-3 flex items-center gap-3 text-xs text-amber-200">
            <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />
            <span>{profile.notice}</span>
          </div>
        )}

        {/* Offline Account Notice */}
        {profile && !isMicrosoft && (
          <div className="rounded-2xl border border-amber-500/35 bg-amber-950/20 p-4 flex flex-wrap items-center justify-between gap-3">
            <div className="text-xs text-amber-200">
              <strong>Offline Account Active ({profile.username}):</strong> You can preview and organize skins in your local wardrobe. Sign in with a Microsoft account to apply skins &amp; capes to Mojang servers.
            </div>
            <button
              type="button"
              onClick={signInWithMicrosoft}
              className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-extrabold text-xs cursor-pointer"
            >
              <ShieldCheck className="w-3.5 h-3.5" />
              <span>Sign in with Microsoft</span>
            </button>
          </div>
        )}

        <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
          {/* Left Column: 3D Preview + Model Selector + Upload */}
          <div className="lg:col-span-5 space-y-4">
            <Skin3DViewer
              skinDataUrl={previewSkinUrl}
              capeDataUrl={previewCapeUrl}
              variant={previewVariant}
            />

            <div className="rounded-2xl border border-slate-800 bg-[#101521] p-4 space-y-3.5">
              <div className="flex items-center justify-between">
                <span className="text-xs font-bold text-slate-300">Character Arm Model</span>
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => {
                      setSelectedVariant("classic");
                      setPreviewVariant("classic");
                    }}
                    className={`px-3 py-1 rounded-lg text-xs font-bold border cursor-pointer transition ${
                      selectedVariant === "classic"
                        ? "bg-emerald-500/20 text-emerald-300 border-emerald-500/45"
                        : "bg-slate-900 text-slate-400 border-slate-800 hover:text-slate-200"
                    }`}
                  >
                    Classic (4px)
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setSelectedVariant("slim");
                      setPreviewVariant("slim");
                    }}
                    className={`px-3 py-1 rounded-lg text-xs font-bold border cursor-pointer transition ${
                      selectedVariant === "slim"
                        ? "bg-cyan-500/20 text-cyan-300 border-cyan-500/45"
                        : "bg-slate-900 text-slate-400 border-slate-800 hover:text-slate-200"
                    }`}
                  >
                    Slim (3px)
                  </button>
                </div>
              </div>

              <button
                type="button"
                disabled={busy || cooldownSecs > 0}
                onClick={handleUploadPng}
                className="w-full py-2.5 px-4 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 font-extrabold text-xs flex items-center justify-center gap-2 shadow-lg shadow-emerald-500/20 cursor-pointer transition"
              >
                {busy ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : (
                  <Upload className="w-4 h-4" />
                )}
                <span>
                  {cooldownSecs > 0
                    ? `Please wait (${cooldownSecs}s)...`
                    : isMicrosoft
                    ? "Upload & Apply Skin (.png)"
                    : "Add Skin to Wardrobe (.png)"}
                </span>
              </button>

              <form onSubmit={handleImportByUsername} className="flex items-center gap-2 pt-1">
                <input
                  value={importUsername}
                  onChange={(e) => setImportUsername(e.target.value)}
                  placeholder="Import any player skin by username..."
                  className="flex-1 bg-slate-950 border border-slate-800 rounded-xl px-3 py-2 text-xs text-white focus:outline-none focus:border-cyan-500"
                />
                <button
                  type="submit"
                  disabled={importingUser || !importUsername.trim()}
                  className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 disabled:opacity-40 border border-slate-700 text-xs font-bold text-cyan-300 cursor-pointer shrink-0"
                >
                  {importingUser ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <UserSearch className="w-3.5 h-3.5" />
                  )}
                  <span>Import</span>
                </button>
              </form>
            </div>
          </div>

          {/* Right Column: Official Capes + Local Skin Wardrobe */}
          <div className="lg:col-span-7 space-y-5">
            {/* Official Capes Section */}
            <section className="rounded-2xl border border-slate-800 bg-[#101521] p-5 space-y-3.5">
              <div className="flex items-center justify-between gap-2">
                <div>
                  <h2 className="text-sm font-extrabold text-white flex items-center gap-2">
                    <Sparkles className="w-4 h-4 text-amber-400" />
                    Official Minecraft Capes ({profile?.capes.length ?? 0})
                  </h2>
                  <p className="text-[11px] text-slate-400">
                    Click a cape to equip it on Mojang servers (click Flip in the 3D viewer to see it on your back).
                  </p>
                </div>

                {isMicrosoft && profile?.capes.some((c) => c.state === "ACTIVE") && (
                  <button
                    type="button"
                    disabled={busy || cooldownSecs > 0}
                    onClick={() => handleSelectCape(null)}
                    className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 disabled:opacity-40 text-slate-300 text-[11px] font-semibold cursor-pointer"
                  >
                    <XCircle className="w-3.5 h-3.5 text-rose-400" />
                    <span>Hide Cape</span>
                  </button>
                )}
              </div>

              {!isMicrosoft ? (
                <div className="rounded-xl border border-dashed border-slate-800 bg-slate-950/50 p-5 text-center text-xs text-slate-400">
                  Sign in with a Microsoft account to view and equip your official Capes.
                </div>
              ) : profile && profile.capes.length === 0 ? (
                <div className="rounded-xl border border-dashed border-slate-800 bg-slate-950/50 p-5 text-center text-xs text-slate-400">
                  No official capes found on this Microsoft account yet.
                </div>
              ) : (
                <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
                  {(profile?.capes ?? []).map((cape) => {
                    const active = cape.state === "ACTIVE";
                    return (
                      <button
                        key={cape.id}
                        type="button"
                        disabled={busy || cooldownSecs > 0}
                        onMouseEnter={() => {
                          if (cape.dataUrl) setPreviewCapeUrl(cape.dataUrl);
                        }}
                        onMouseLeave={() => {
                          setPreviewCapeUrl(profile?.activeCapeDataUrl ?? null);
                        }}
                        onClick={() => handleSelectCape(active ? null : cape.id)}
                        className={`rounded-xl p-2.5 border text-left transition cursor-pointer disabled:opacity-50 flex items-center justify-between gap-2.5 ${
                          active
                            ? "bg-emerald-500/15 border-emerald-500/50 text-emerald-200"
                            : "bg-slate-900/80 border-slate-800 hover:border-slate-700 text-slate-200"
                        }`}
                      >
                        <div className="flex items-center gap-2.5 min-w-0">
                          <CapeFrontThumb dataUrl={cape.dataUrl} alias={cape.alias} />
                          <div className="min-w-0">
                            <div className="text-xs font-bold truncate">{cape.alias}</div>
                            <div className="text-[10px] text-slate-400 mt-0.5">
                              {active ? "Equipped" : "Click to equip"}
                            </div>
                          </div>
                        </div>
                        {active && (
                          <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                        )}
                      </button>
                    );
                  })}
                </div>
              )}
            </section>

            {/* Local Skin Wardrobe */}
            <section className="rounded-2xl border border-slate-800 bg-[#101521] p-5 space-y-3.5">
              <div>
                <h2 className="text-sm font-extrabold text-white">
                  Skin Wardrobe ({profile?.localSkins.length ?? 0})
                </h2>
                <p className="text-[11px] text-slate-400">
                  Saved locally for instant 3D preview &amp; 1-click switching (never triggers Mojang rate limits when browsing!).
                </p>
              </div>

              {!profile || profile.localSkins.length === 0 ? (
                <div className="rounded-xl border border-dashed border-slate-800 bg-slate-950/50 p-6 text-center text-xs text-slate-400">
                  Your wardrobe is empty. Upload a <code className="text-slate-300">.png</code> skin or import a player's skin by username on the left.
                </div>
              ) : (
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                  {profile.localSkins.map((entry) => (
                    <div
                      key={entry.id}
                      className="rounded-xl border border-slate-800 bg-slate-900/80 p-3 flex items-center justify-between gap-3"
                    >
                      <div className="flex items-center gap-3 min-w-0">
                        <SkinFaceThumb dataUrl={entry.dataUrl} name={entry.name} />
                        <div className="min-w-0">
                          <div className="text-xs font-bold text-white truncate">{entry.name}</div>
                          <div className="text-[10px] text-slate-400 capitalize mt-0.5">
                            {entry.variant} • {entry.createdAt}
                          </div>
                        </div>
                      </div>

                      <div className="flex items-center gap-1 shrink-0">
                        <button
                          type="button"
                          onClick={() => {
                            setPreviewSkinUrl(entry.dataUrl);
                            const v = entry.variant === "slim" ? "slim" : "classic";
                            setPreviewVariant(v);
                            setSelectedVariant(v);
                          }}
                          className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-cyan-300 cursor-pointer"
                          title="Preview in 3D"
                        >
                          <Eye className="w-3.5 h-3.5" />
                        </button>

                        {isMicrosoft && (
                          <button
                            type="button"
                            disabled={busy || cooldownSecs > 0}
                            onClick={() => handleApplyWardrobe(entry)}
                            className="px-2.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 disabled:opacity-40 text-slate-950 font-extrabold text-[11px] cursor-pointer"
                          >
                            Apply
                          </button>
                        )}

                        <button
                          type="button"
                          onClick={() => handleDeleteWardrobe(entry.id)}
                          className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 cursor-pointer"
                          title="Remove from wardrobe"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </div>
        </div>
      </div>
    </div>
  );
}
