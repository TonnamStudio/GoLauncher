import { useEffect, useState } from "react";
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
} from "lucide-react";
import { Skin3DViewer } from "../components/Skin3DViewer";
import { useLauncherStore } from "../stores/launcherStore";
import type { LocalSkinEntry, MinecraftSkinProfile } from "../types";

export function SkinsPage() {
  const accounts = useLauncherStore((s) => s.accounts);
  const signInWithMicrosoft = useLauncherStore((s) => s.signInWithMicrosoft);
  const showToast = useLauncherStore((s) => s.showToast);

  const activeAccount = accounts.find((a) => a.isActive);
  const [profile, setProfile] = useState<MinecraftSkinProfile | null>(null);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [selectedVariant, setSelectedVariant] = useState<"classic" | "slim">("classic");
  const [previewSkinUrl, setPreviewSkinUrl] = useState<string | null>(null);
  const [previewVariant, setPreviewVariant] = useState<"classic" | "slim">("classic");
  const [importUsername, setImportUsername] = useState("");
  const [importingUser, setImportingUser] = useState(false);

  const loadSkinProfile = async () => {
    setLoading(true);
    try {
      const data = await invoke<MinecraftSkinProfile>("get_skin_profile");
      setProfile(data);
      const v = data.activeVariant === "slim" ? "slim" : "classic";
      setSelectedVariant(v);
      setPreviewVariant(v);
      setPreviewSkinUrl(data.activeSkinDataUrl ?? null);
    } catch (err) {
      showToast(`Failed to load skin profile: ${String(err)}`, "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadSkinProfile();
  }, [activeAccount?.id]);

  const handleUploadPng = async () => {
    const picked = await open({
      multiple: false,
      filters: [{ name: "Minecraft Skin PNG (64x64)", extensions: ["png"] }],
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
      setProfile(updated);
      setPreviewSkinUrl(updated.activeSkinDataUrl ?? updated.localSkins[0]?.dataUrl ?? null);
      setPreviewVariant(selectedVariant);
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
      setPreviewVariant(entry.variant === "slim" ? "slim" : "classic");
      await loadSkinProfile();
      setPreviewSkinUrl(entry.dataUrl);
      setPreviewVariant(entry.variant === "slim" ? "slim" : "classic");
      showToast(`Imported "${entry.name}"'s skin into your wardrobe!`, "success");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setImportingUser(false);
    }
  };

  const handleApplyWardrobe = async (entry: LocalSkinEntry) => {
    setBusy(true);
    try {
      const updated = await invoke<MinecraftSkinProfile>("apply_wardrobe_skin", {
        skinId: entry.id,
        variantOverride: selectedVariant,
      });
      setProfile(updated);
      setPreviewSkinUrl(updated.activeSkinDataUrl ?? entry.dataUrl);
      setPreviewVariant(selectedVariant);
      showToast(`Applied "${entry.name}" to your Minecraft account!`, "success");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteWardrobe = async (skinId: string) => {
    try {
      await invoke("delete_wardrobe_skin", { skinId });
      await loadSkinProfile();
      showToast("Removed skin from wardrobe", "info");
    } catch (err) {
      showToast(String(err), "error");
    }
  };

  const handleSelectCape = async (capeId: string | null) => {
    setBusy(true);
    try {
      const updated = await invoke<MinecraftSkinProfile>("set_active_cape", { capeId });
      setProfile(updated);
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

          <button
            type="button"
            disabled={loading}
            onClick={loadSkinProfile}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-bold text-slate-200 cursor-pointer transition"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            <span>Refresh Profile</span>
          </button>
        </div>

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
              capeDataUrl={profile?.activeCapeDataUrl}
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
                disabled={busy}
                onClick={handleUploadPng}
                className="w-full py-2.5 px-4 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 font-extrabold text-xs flex items-center justify-center gap-2 shadow-lg shadow-emerald-500/20 cursor-pointer transition"
              >
                {busy ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : (
                  <Upload className="w-4 h-4" />
                )}
                <span>
                  {isMicrosoft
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
                    Equip any cape unlocked on your Microsoft account — click Flip in the 3D viewer to see it on your back!
                  </p>
                </div>

                {isMicrosoft && profile?.capes.some((c) => c.state === "ACTIVE") && (
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => handleSelectCape(null)}
                    className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-300 text-[11px] font-semibold cursor-pointer"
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
                        disabled={busy}
                        onClick={() => handleSelectCape(active ? null : cape.id)}
                        className={`rounded-xl p-3 border text-left transition cursor-pointer flex items-center justify-between gap-2 ${
                          active
                            ? "bg-emerald-500/15 border-emerald-500/50 text-emerald-200"
                            : "bg-slate-900/80 border-slate-800 hover:border-slate-700 text-slate-200"
                        }`}
                      >
                        <div className="min-w-0">
                          <div className="text-xs font-bold truncate">{cape.alias}</div>
                          <div className="text-[10px] text-slate-400 mt-0.5">
                            {active ? "Equipped" : "Click to equip"}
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
                  Skins you upload or import are saved locally so you can swap between them in one click anytime.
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
                        <img
                          src={entry.dataUrl}
                          alt={entry.name}
                          style={{ imageRendering: "pixelated" }}
                          className="w-11 h-11 rounded-lg bg-slate-950 border border-slate-700 object-contain shrink-0"
                        />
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
                            setPreviewVariant(entry.variant === "slim" ? "slim" : "classic");
                          }}
                          className="p-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-cyan-300 cursor-pointer"
                          title="Preview in 3D"
                        >
                          <Eye className="w-3.5 h-3.5" />
                        </button>

                        {isMicrosoft && (
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() => handleApplyWardrobe(entry)}
                            className="px-2.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-extrabold text-[11px] cursor-pointer"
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
