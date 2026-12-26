import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { ImagePlus } from "lucide-react";

export const BUILTIN_BLOCK_ICONS: { id: string; label: string }[] = [
  { id: "builtin:golauncher", label: "GoLauncher" },
  { id: "builtin:grass", label: "Grass Block" },
  { id: "builtin:crafting", label: "Crafting Table" },
  { id: "builtin:command", label: "Command Block" },
  { id: "builtin:diamond", label: "Diamond" },
  { id: "builtin:furnace", label: "Furnace" },
  { id: "builtin:modpack", label: "Modpack Crate" },
];

export const EMOJI_ICON_CHOICES = [
  "🎮",
  "⚡",
  "🧱",
  "🔥",
  "⚔️",
  "🌍",
  "🧪",
  "💎",
  "🌲",
  "🏰",
];

function renderBuiltinSvg(id: string) {
  switch (id) {
    case "builtin:golauncher":
      return (
        <img
          src="/golauncher-icon.png"
          alt="GoLauncher"
          draggable={false}
          className="w-full h-full object-contain rounded-md"
        />
      );
    case "builtin:crafting":
      return (
        <svg viewBox="0 0 32 32" className="w-full h-full">
          <rect width="32" height="32" rx="6" fill="#5c3a21" />
          <rect x="2" y="2" width="28" height="9" rx="2" fill="#9c6334" />
          <rect x="5" y="4" width="6" height="5" fill="#c88c55" />
          <rect x="13" y="4" width="6" height="5" fill="#7a4b26" />
          <rect x="21" y="4" width="6" height="5" fill="#c88c55" />
          <rect x="5" y="14" width="9" height="14" fill="#82502b" />
          <rect x="18" y="14" width="9" height="14" fill="#82502b" />
        </svg>
      );
    case "builtin:command":
      return (
        <svg viewBox="0 0 32 32" className="w-full h-full">
          <rect width="32" height="32" rx="6" fill="#8d5b3e" />
          <rect x="4" y="4" width="24" height="24" rx="3" fill="#c77d53" />
          <rect x="9" y="9" width="14" height="14" rx="2" fill="#3a2821" />
          <rect x="12" y="12" width="3" height="3" fill="#4ade80" />
          <rect x="17" y="12" width="3" height="3" fill="#f59e0b" />
          <rect x="12" y="17" width="8" height="3" fill="#38bdf8" />
        </svg>
      );
    case "builtin:diamond":
      return (
        <svg viewBox="0 0 32 32" className="w-full h-full">
          <rect width="32" height="32" rx="6" fill="#0f293a" />
          <polygon points="16,5 26,13 16,27 6,13" fill="#22d3ee" />
          <polygon points="16,5 21,13 16,27 11,13" fill="#67e8f9" />
        </svg>
      );
    case "builtin:furnace":
      return (
        <svg viewBox="0 0 32 32" className="w-full h-full">
          <rect width="32" height="32" rx="6" fill="#3f4652" />
          <rect x="4" y="4" width="24" height="9" rx="2" fill="#646e7d" />
          <rect x="7" y="16" width="18" height="12" rx="2" fill="#1e2229" />
          <rect x="10" y="20" width="12" height="6" rx="1" fill="#f97316" />
          <rect x="12" y="22" width="8" height="4" fill="#fde047" />
        </svg>
      );
    case "builtin:modpack":
      return (
        <svg viewBox="0 0 32 32" className="w-full h-full">
          <rect width="32" height="32" rx="6" fill="#1e293b" />
          <path d="M16 5L27 11V21L16 27L5 21V11L16 5Z" fill="#10b981" />
          <path d="M16 5L27 11L16 17L5 11L16 5Z" fill="#34d399" />
          <path d="M16 17V27L27 21V11L16 17Z" fill="#059669" />
        </svg>
      );
    case "builtin:grass":
    default:
      return (
        <svg viewBox="0 0 32 32" className="w-full h-full">
          <rect width="32" height="32" rx="6" fill="#6b4423" />
          <path
            d="M0 6C0 2.686 2.686 0 6 0H26C29.314 0 32 2.686 32 6V11H27V14H22V11H16V15H11V11H5V13H0V6Z"
            fill="#4ade80"
          />
          <rect x="6" y="18" width="4" height="4" fill="#54341a" />
          <rect x="20" y="21" width="5" height="4" fill="#54341a" />
        </svg>
      );
  }
}

export function ProfileIcon({
  icon,
  className = "w-12 h-12",
  textClassName = "text-2xl",
}: {
  icon?: string | null;
  className?: string;
  textClassName?: string;
}) {
  const val = icon?.trim() || "builtin:grass";
  const isImage =
    val.startsWith("data:image/") ||
    val.startsWith("http://") ||
    val.startsWith("https://");

  if (isImage) {
    return (
      <img
        src={val}
        alt="Installation Icon"
        className={`${className} rounded-xl object-cover bg-slate-900 border border-slate-800 shrink-0`}
      />
    );
  }

  if (val.startsWith("builtin:")) {
    return (
      <div
        className={`${className} rounded-xl overflow-hidden bg-slate-900 border border-slate-800 p-1.5 flex items-center justify-center shrink-0`}
      >
        {renderBuiltinSvg(val)}
      </div>
    );
  }

  return (
    <div
      className={`${className} rounded-xl bg-slate-900 border border-slate-800 flex items-center justify-center ${textClassName} shrink-0`}
    >
      {val}
    </div>
  );
}

export function IconPicker({
  value,
  onChange,
  onError,
}: {
  value: string;
  onChange: (next: string) => void;
  onError?: (msg: string) => void;
}) {
  const handlePickExternalImage = async () => {
    const picked = await open({
      multiple: false,
      filters: [
        {
          name: "Images (.png, .jpg, .webp, .gif, .ico, .svg)",
          extensions: ["png", "jpg", "jpeg", "webp", "gif", "ico", "svg"],
        },
      ],
    });
    if (typeof picked === "string" && picked) {
      try {
        const dataUrl = await invoke<string>("encode_image_icon", {
          filePath: picked,
        });
        onChange(dataUrl);
      } catch (err) {
        onError?.(String(err));
      }
    }
  };

  return (
    <div className="space-y-2">
      <div className="flex items-center gap-3">
        <ProfileIcon icon={value} className="w-12 h-12" textClassName="text-xl" />

        <div className="flex-1 space-y-1.5">
          {/* Row 1: Built-in Block Icons + External File Button */}
          <div className="flex items-center gap-1.5 flex-wrap">
            {BUILTIN_BLOCK_ICONS.map((b) => (
              <button
                key={b.id}
                type="button"
                onClick={() => onChange(b.id)}
                title={b.label}
                className={`w-8 h-8 rounded-lg p-1 border transition cursor-pointer ${
                  value === b.id
                    ? "bg-emerald-500/20 border-emerald-400"
                    : "bg-slate-900 border-slate-800 hover:border-slate-700"
                }`}
              >
                {renderBuiltinSvg(b.id)}
              </button>
            ))}

            <button
              type="button"
              onClick={handlePickExternalImage}
              className="flex items-center gap-1.5 px-2.5 h-8 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-emerald-300 transition cursor-pointer"
              title="Choose a custom image (.png, .jpg, .webp, .gif, .ico) from your computer"
            >
              <ImagePlus className="w-3.5 h-3.5" />
              <span>Custom Image...</span>
            </button>
          </div>

          {/* Row 2: Emoji Choices */}
          <div className="flex items-center gap-1.5 flex-wrap">
            {EMOJI_ICON_CHOICES.map((em) => (
              <button
                key={em}
                type="button"
                onClick={() => onChange(em)}
                className={`w-7 h-7 rounded-lg text-sm flex items-center justify-center border transition cursor-pointer ${
                  value === em
                    ? "bg-emerald-500/20 border-emerald-400"
                    : "bg-slate-900 border-slate-800 hover:border-slate-700"
                }`}
              >
                {em}
              </button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
