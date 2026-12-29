import { useEffect, useRef, useState } from "react";
import { RotateCcw, Play, Pause, FlipHorizontal2 } from "lucide-react";

interface Skin3DViewerProps {
  skinDataUrl?: string | null;
  capeDataUrl?: string | null;
  variant: "classic" | "slim" | string;
}

type Vec3 = [number, number, number];
type RectUV = [number, number, number, number]; // [u, v, w, h] in texture pixels

interface BoxDef {
  size: Vec3; // [w, h, d] in Minecraft units (1px = 1 unit)
  pivot: Vec3; // center offset in parent space
  origin: Vec3; // local center offset relative to pivot
  rotX?: number;
  rotY?: number;
  rotZ?: number;
  uv: {
    front: RectUV;
    back: RectUV;
    left: RectUV;
    right: RectUV;
    top: RectUV;
    bottom: RectUV;
  };
  source: "skin" | "cape";
  inflate?: number;
}

interface ProjectedQuad {
  pts: [number, number][];
  depth: number;
  uv: RectUV;
  shade: number;
  source: "skin" | "cape";
}

function rotatePoint(p: Vec3, rx: number, ry: number, rz: number): Vec3 {
  let [x, y, z] = p;
  if (rz !== 0) {
    const cz = Math.cos(rz);
    const sz = Math.sin(rz);
    const nx = x * cz - y * sz;
    const ny = x * sz + y * cz;
    x = nx;
    y = ny;
  }
  if (rx !== 0) {
    const cx = Math.cos(rx);
    const sx = Math.sin(rx);
    const ny = y * cx - z * sx;
    const nz = y * sx + z * cx;
    y = ny;
    z = nz;
  }
  if (ry !== 0) {
    const cy = Math.cos(ry);
    const sy = Math.sin(ry);
    const nx = x * cy + z * sy;
    const nz = -x * sy + z * cy;
    x = nx;
    z = nz;
  }
  return [x, y, z];
}

function createDefaultSteveCanvas(): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = 64;
  c.height = 64;
  const ctx = c.getContext("2d")!;
  // Head skin
  ctx.fillStyle = "#c99778";
  ctx.fillRect(0, 0, 32, 16);
  // Hair
  ctx.fillStyle = "#3b2416";
  ctx.fillRect(8, 0, 8, 8);
  ctx.fillRect(8, 8, 8, 2);
  ctx.fillRect(0, 8, 8, 3);
  ctx.fillRect(16, 8, 8, 3);
  ctx.fillRect(24, 8, 8, 6);
  // Eyes & mouth
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(9, 11, 2, 1);
  ctx.fillRect(13, 11, 2, 1);
  ctx.fillStyle = "#3c4fc9";
  ctx.fillRect(10, 11, 1, 1);
  ctx.fillRect(13, 11, 1, 1);
  ctx.fillStyle = "#8a5a42";
  ctx.fillRect(11, 13, 2, 1);
  // Cyan shirt (torso + sleeves)
  ctx.fillStyle = "#0ea5a5";
  ctx.fillRect(16, 16, 24, 16);
  ctx.fillRect(40, 16, 16, 16);
  ctx.fillRect(32, 48, 16, 16);
  // Arms skin lower
  ctx.fillStyle = "#c99778";
  ctx.fillRect(40, 24, 16, 8);
  ctx.fillRect(32, 56, 16, 8);
  // Indigo pants (legs)
  ctx.fillStyle = "#3b3f96";
  ctx.fillRect(0, 16, 16, 16);
  ctx.fillRect(16, 48, 16, 16);
  // Shoes
  ctx.fillStyle = "#4b5563";
  ctx.fillRect(0, 29, 16, 3);
  ctx.fillRect(16, 61, 16, 3);
  return c;
}

/**
 * Draws a textured triangle using exact affine matrix mapping onto 2D Canvas.
 */
function drawTexturedTriangle(
  ctx: CanvasRenderingContext2D,
  img: CanvasImageSource,
  p0: [number, number],
  p1: [number, number],
  p2: [number, number],
  u0: number,
  v0: number,
  u1: number,
  v1: number,
  u2: number,
  v2: number
) {
  const denom = u0 * (v1 - v2) + u1 * (v2 - v0) + u2 * (v0 - v1);
  if (Math.abs(denom) < 1e-6) return;

  const a = (p0[0] * (v1 - v2) + p1[0] * (v2 - v0) + p2[0] * (v0 - v1)) / denom;
  const b = (p0[1] * (v1 - v2) + p1[1] * (v2 - v0) + p2[1] * (v0 - v1)) / denom;
  const c = (p0[0] * (u2 - u1) + p1[0] * (u0 - u2) + p2[0] * (u1 - u0)) / denom;
  const d = (p0[1] * (u2 - u1) + p1[1] * (u0 - u2) + p2[1] * (u1 - u0)) / denom;
  const e =
    (p0[0] * (u1 * v2 - u2 * v1) +
      p1[0] * (u2 * v0 - u0 * v2) +
      p2[0] * (u0 * v1 - u1 * v0)) /
    denom;
  const f =
    (p0[1] * (u1 * v2 - u2 * v1) +
      p1[1] * (u2 * v0 - u0 * v2) +
      p2[1] * (u0 * v1 - u1 * v0)) /
    denom;

  ctx.save();
  ctx.beginPath();
  ctx.moveTo(p0[0], p0[1]);
  ctx.lineTo(p1[0], p1[1]);
  ctx.lineTo(p2[0], p2[1]);
  ctx.closePath();
  ctx.clip();
  ctx.transform(a, b, c, d, e, f);
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(img, 0, 0);
  ctx.restore();
}

export function Skin3DViewer({ skinDataUrl, capeDataUrl, variant }: Skin3DViewerProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const skinImgRef = useRef<HTMLCanvasElement | HTMLImageElement | null>(null);
  const capeImgRef = useRef<HTMLImageElement | null>(null);
  const isLegacy64x32Ref = useRef<boolean>(false);

  const yawRef = useRef<number>(0.42);
  const pitchRef = useRef<number>(0.14);
  const draggingRef = useRef<boolean>(false);
  const lastMouseRef = useRef<{ x: number; y: number }>({ x: 0, y: 0 });

  const [autoRotate, setAutoRotate] = useState(true);
  const [animateWalk, setAnimateWalk] = useState(true);
  const autoRotateRef = useRef(autoRotate);
  const animateWalkRef = useRef(animateWalk);
  const variantRef = useRef(variant);

  useEffect(() => {
    autoRotateRef.current = autoRotate;
  }, [autoRotate]);

  useEffect(() => {
    animateWalkRef.current = animateWalk;
  }, [animateWalk]);

  useEffect(() => {
    variantRef.current = variant;
  }, [variant]);

  useEffect(() => {
    if (!skinDataUrl) {
      skinImgRef.current = createDefaultSteveCanvas();
      isLegacy64x32Ref.current = false;
      return;
    }
    const img = new Image();
    img.onload = () => {
      skinImgRef.current = img;
      isLegacy64x32Ref.current = img.height === 32;
    };
    img.onerror = () => {
      skinImgRef.current = createDefaultSteveCanvas();
      isLegacy64x32Ref.current = false;
    };
    img.src = skinDataUrl;
  }, [skinDataUrl]);

  useEffect(() => {
    if (!capeDataUrl) {
      capeImgRef.current = null;
      return;
    }
    const img = new Image();
    img.onload = () => {
      capeImgRef.current = img;
    };
    img.onerror = () => {
      capeImgRef.current = null;
    };
    img.src = capeDataUrl;
  }, [capeDataUrl]);

  useEffect(() => {
    let rafId = 0;
    let t = 0;

    const render = () => {
      const canvas = canvasRef.current;
      if (canvas) {
        const ctx = canvas.getContext("2d");
        if (ctx) {
          const W = canvas.width;
          const H = canvas.height;
          ctx.clearRect(0, 0, W, H);

          // Soft ambient floor glow
          const grad = ctx.createRadialGradient(W / 2, H * 0.84, 8, W / 2, H * 0.84, W * 0.38);
          grad.addColorStop(0, "rgba(16, 185, 129, 0.22)");
          grad.addColorStop(1, "rgba(16, 185, 129, 0.0)");
          ctx.fillStyle = grad;
          ctx.fillRect(0, H * 0.65, W, H * 0.35);

          if (autoRotateRef.current && !draggingRef.current) {
            yawRef.current += 0.008;
          }
          if (animateWalkRef.current) {
            t += 0.055;
          }

          const swing = animateWalkRef.current ? Math.sin(t) * 0.45 : 0;
          const armW = variantRef.current === "slim" ? 3 : 4;
          const armOffsetX = 4 + armW / 2;
          const legacy = isLegacy64x32Ref.current;

          const boxes: BoxDef[] = [
            // Head
            {
              size: [8, 8, 8],
              pivot: [0, 12, 0],
              origin: [0, 4, 0],
              rotY: animateWalkRef.current ? Math.sin(t * 0.5) * 0.08 : 0,
              uv: {
                front: [8, 8, 8, 8],
                back: [24, 8, 8, 8],
                right: [0, 8, 8, 8],
                left: [16, 8, 8, 8],
                top: [8, 0, 8, 8],
                bottom: [16, 0, 8, 8],
              },
              source: "skin",
            },
            // Head Outer Layer (Hat)
            {
              size: [8, 8, 8],
              inflate: 0.55,
              pivot: [0, 12, 0],
              origin: [0, 4, 0],
              rotY: animateWalkRef.current ? Math.sin(t * 0.5) * 0.08 : 0,
              uv: {
                front: [40, 8, 8, 8],
                back: [56, 8, 8, 8],
                right: [32, 8, 8, 8],
                left: [48, 8, 8, 8],
                top: [40, 0, 8, 8],
                bottom: [48, 0, 8, 8],
              },
              source: "skin",
            },
            // Torso
            {
              size: [8, 12, 4],
              pivot: [0, 6, 0],
              origin: [0, 0, 0],
              uv: {
                front: [20, 20, 8, 12],
                back: [32, 20, 8, 12],
                right: [16, 20, 4, 12],
                left: [28, 20, 4, 12],
                top: [20, 16, 8, 4],
                bottom: [28, 16, 8, 4],
              },
              source: "skin",
            },
            // Right Arm
            {
              size: [armW, 12, 4],
              pivot: [-armOffsetX, 11, 0],
              origin: [0, -5, 0],
              rotX: swing,
              uv: {
                front: [44, 20, armW, 12],
                back: [48 + armW, 20, armW, 12],
                right: [40, 20, 4, 12],
                left: [44 + armW, 20, 4, 12],
                top: [44, 16, armW, 4],
                bottom: [44 + armW, 16, armW, 4],
              },
              source: "skin",
            },
            // Left Arm
            {
              size: [armW, 12, 4],
              pivot: [armOffsetX, 11, 0],
              origin: [0, -5, 0],
              rotX: -swing,
              uv: legacy
                ? {
                    front: [44, 20, armW, 12],
                    back: [48 + armW, 20, armW, 12],
                    right: [40, 20, 4, 12],
                    left: [44 + armW, 20, 4, 12],
                    top: [44, 16, armW, 4],
                    bottom: [44 + armW, 16, armW, 4],
                  }
                : {
                    front: [36, 52, armW, 12],
                    back: [40 + armW, 52, armW, 12],
                    right: [32, 52, 4, 12],
                    left: [36 + armW, 52, 4, 12],
                    top: [36, 48, armW, 4],
                    bottom: [36 + armW, 48, armW, 4],
                  },
              source: "skin",
            },
            // Right Leg
            {
              size: [4, 12, 4],
              pivot: [-2, 0, 0],
              origin: [0, -6, 0],
              rotX: -swing,
              uv: {
                front: [4, 20, 4, 12],
                back: [12, 20, 4, 12],
                right: [0, 20, 4, 12],
                left: [8, 20, 4, 12],
                top: [4, 16, 4, 4],
                bottom: [8, 16, 4, 4],
              },
              source: "skin",
            },
            // Left Leg
            {
              size: [4, 12, 4],
              pivot: [2, 0, 0],
              origin: [0, -6, 0],
              rotX: swing,
              uv: legacy
                ? {
                    front: [4, 20, 4, 12],
                    back: [12, 20, 4, 12],
                    right: [0, 20, 4, 12],
                    left: [8, 20, 4, 12],
                    top: [4, 16, 4, 4],
                    bottom: [8, 16, 4, 4],
                  }
                : {
                    front: [20, 52, 4, 12],
                    back: [28, 52, 4, 12],
                    right: [16, 52, 4, 12],
                    left: [24, 52, 4, 12],
                    top: [20, 48, 4, 4],
                    bottom: [24, 48, 4, 4],
                  },
              source: "skin",
            },
          ];

          // Jacket outer layer for modern 64x64 skins
          if (!legacy) {
            boxes.push({
              size: [8, 12, 4],
              inflate: 0.35,
              pivot: [0, 6, 0],
              origin: [0, 0, 0],
              uv: {
                front: [20, 36, 8, 12],
                back: [32, 36, 8, 12],
                right: [16, 36, 4, 12],
                left: [28, 36, 4, 12],
                top: [20, 32, 8, 4],
                bottom: [28, 32, 8, 4],
              },
              source: "skin",
            });
          }

          // Cape on the back when active!
          if (capeImgRef.current) {
            boxes.push({
              size: [10, 16, 1],
              pivot: [0, 11.5, -2.5],
              origin: [0, -8, -0.5],
              rotX: 0.18 + Math.abs(swing) * 0.28,
              uv: {
                back: [1, 1, 10, 16],
                front: [12, 1, 10, 16],
                right: [0, 1, 1, 16],
                left: [11, 1, 1, 16],
                top: [1, 0, 10, 1],
                bottom: [11, 0, 10, 1],
              },
              source: "cape",
            });
          }

          const yaw = yawRef.current;
          const pitch = pitchRef.current;
          const camDist = 72;
          const fovScale = Math.min(W, H) * 1.48;
          const cx = W / 2;
          const cy = H * 0.56;

          const quads: ProjectedQuad[] = [];

          for (const box of boxes) {
            const inf = box.inflate ?? 0;
            const hx = box.size[0] / 2 + inf;
            const hy = box.size[1] / 2 + inf;
            const hz = box.size[2] / 2 + inf;

            const localVerts: Vec3[] = [
              [-hx, -hy, hz], // 0
              [hx, -hy, hz], // 1
              [hx, hy, hz], // 2
              [-hx, hy, hz], // 3
              [-hx, -hy, -hz], // 4
              [hx, -hy, -hz], // 5
              [hx, hy, -hz], // 6
              [-hx, hy, -hz], // 7
            ];

            const worldVerts: Vec3[] = localVerts.map((v) => {
              const p1: Vec3 = [
                v[0] + box.origin[0],
                v[1] + box.origin[1],
                v[2] + box.origin[2],
              ];
              const p2 = rotatePoint(p1, box.rotX ?? 0, box.rotY ?? 0, box.rotZ ?? 0);
              const p3: Vec3 = [
                p2[0] + box.pivot[0],
                p2[1] + box.pivot[1],
                p2[2] + box.pivot[2],
              ];
              return rotatePoint(p3, pitch, yaw, 0);
            });

            const faces: {
              idx: [number, number, number, number];
              uv: RectUV;
              shade: number;
            }[] = [
              { idx: [3, 2, 1, 0], uv: box.uv.front, shade: 1.0 },
              { idx: [6, 7, 4, 5], uv: box.uv.back, shade: 0.92 },
              { idx: [7, 3, 0, 4], uv: box.uv.right, shade: 0.85 },
              { idx: [2, 6, 5, 1], uv: box.uv.left, shade: 0.88 },
              { idx: [7, 6, 2, 3], uv: box.uv.top, shade: 1.0 },
              { idx: [0, 1, 5, 4], uv: box.uv.bottom, shade: 0.72 },
            ];

            for (const f of faces) {
              const a = worldVerts[f.idx[0]];
              const b = worldVerts[f.idx[1]];
              const c = worldVerts[f.idx[2]];
              const d = worldVerts[f.idx[3]];

              // Backface culling in view space
              const ux = b[0] - a[0];
              const uy = b[1] - a[1];
              const vx = c[0] - a[0];
              const vy = c[1] - a[1];
              const crossZ = ux * vy - uy * vx;
              if (crossZ > 0 && inf === 0) continue;

              const proj = (p: Vec3): [number, number] => {
                const z = camDist - p[2];
                const s = fovScale / Math.max(10, z);
                return [cx + p[0] * s, cy - p[1] * s];
              };

              const depth = (a[2] + b[2] + c[2] + d[2]) / 4;
              quads.push({
                pts: [proj(a), proj(b), proj(c), proj(d)],
                depth,
                uv: f.uv,
                shade: f.shade,
                source: box.source,
              });
            }
          }

          // Painter's algorithm (back-to-front)
          quads.sort((a, b) => a.depth - b.depth);

          for (const q of quads) {
            const img = q.source === "cape" ? capeImgRef.current : skinImgRef.current;
            if (!img) continue;
            const [u, v, uw, vh] = q.uv;
            const [p0, p1, p2, p3] = q.pts;

            drawTexturedTriangle(ctx, img, p0, p1, p2, u, v, u + uw, v, u + uw, v + vh);
            drawTexturedTriangle(ctx, img, p0, p2, p3, u, v, u + uw, v + vh, u, v + vh);

            if (q.shade < 0.98) {
              ctx.save();
              ctx.beginPath();
              ctx.moveTo(p0[0], p0[1]);
              ctx.lineTo(p1[0], p1[1]);
              ctx.lineTo(p2[0], p2[1]);
              ctx.lineTo(p3[0], p3[1]);
              ctx.closePath();
              ctx.fillStyle = `rgba(0,0,0,${(1 - q.shade) * 0.45})`;
              ctx.fill();
              ctx.restore();
            }
          }
        }
      }

      rafId = requestAnimationFrame(render);
    };

    rafId = requestAnimationFrame(render);
    return () => cancelAnimationFrame(rafId);
  }, []);

  return (
    <div className="relative rounded-2xl border border-slate-800 bg-gradient-to-b from-[#0f1726] via-[#0c121e] to-[#090d16] overflow-hidden flex flex-col items-center justify-center select-none">
      <canvas
        ref={canvasRef}
        width={340}
        height={400}
        onMouseDown={(e) => {
          draggingRef.current = true;
          lastMouseRef.current = { x: e.clientX, y: e.clientY };
        }}
        onMouseMove={(e) => {
          if (!draggingRef.current) return;
          const dx = e.clientX - lastMouseRef.current.x;
          const dy = e.clientY - lastMouseRef.current.y;
          lastMouseRef.current = { x: e.clientX, y: e.clientY };
          yawRef.current += dx * 0.014;
          pitchRef.current = Math.max(-0.7, Math.min(0.7, pitchRef.current + dy * 0.01));
        }}
        onMouseUp={() => {
          draggingRef.current = false;
        }}
        onMouseLeave={() => {
          draggingRef.current = false;
        }}
        className="w-full max-w-[340px] h-[380px] cursor-grab active:cursor-grabbing"
      />

      <div className="absolute top-3 left-3 text-[10px] font-semibold px-2.5 py-1 rounded-full bg-slate-950/75 border border-slate-800 text-slate-400">
        Drag to rotate 360°
      </div>

      <div className="absolute bottom-3 left-3 right-3 flex items-center justify-center gap-1.5">
        <button
          type="button"
          onClick={() => setAnimateWalk((v) => !v)}
          className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-slate-900/90 hover:bg-slate-800 border border-slate-700/80 text-[11px] font-semibold text-slate-200 cursor-pointer"
          title="Toggle walk animation"
        >
          {animateWalk ? <Pause className="w-3 h-3 text-emerald-400" /> : <Play className="w-3 h-3 text-emerald-400" />}
          <span>{animateWalk ? "Walk" : "Idle"}</span>
        </button>

        <button
          type="button"
          onClick={() => setAutoRotate((v) => !v)}
          className={`flex items-center gap-1 px-2.5 py-1 rounded-lg border text-[11px] font-semibold cursor-pointer ${
            autoRotate
              ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-300"
              : "bg-slate-900/90 border-slate-700/80 text-slate-300 hover:bg-slate-800"
          }`}
          title="Toggle auto rotation"
        >
          <RotateCcw className="w-3 h-3" />
          <span>Spin</span>
        </button>

        <button
          type="button"
          onClick={() => {
            setAutoRotate(false);
            yawRef.current = Math.abs(yawRef.current % (Math.PI * 2)) < 1.5 ? Math.PI : 0.35;
          }}
          className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-slate-900/90 hover:bg-slate-800 border border-slate-700/80 text-[11px] font-semibold text-slate-200 cursor-pointer"
          title="Flip Front / Back (inspect Cape)"
        >
          <FlipHorizontal2 className="w-3 h-3 text-cyan-400" />
          <span>Flip</span>
        </button>
      </div>
    </div>
  );
}
