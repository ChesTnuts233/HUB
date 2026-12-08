#!/usr/bin/env node
/**
 * Generates crisp multi-resolution HUB Release & Debug (yellow-masked) icons
 * featuring a Unity-inspired 3D isometric interlocking prism & central cube core:
 * - crates/hub-app/icons/icon.svg & icon-debug.svg
 * - crates/hub-app/icons/icon.png (512x512) & icon-debug.png (512x512)
 * - crates/hub-app/icons/32x32.png, 128x128.png, 128x128@2x.png
 * - crates/hub-app/icons/icon.ico & icon-debug.ico (16, 24, 32, 48, 64, 128, 256 px)
 * - crates/hub-app/icons/icon.icns & icon-debug.icns (128, 256, 512, 1024 px)
 * - web/hub/public/favicon.svg
 */
import { Buffer } from "node:buffer";
import console from "node:console";
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "..");
const ICONS_DIR = path.join(ROOT, "crates", "hub-app", "icons");
const WEB_PUBLIC_DIR = path.join(ROOT, "web", "hub", "public");

function clamp(v, lo = 0, hi = 1) {
  return v < lo ? lo : v > hi ? hi : v;
}

function mix(a, b, t) {
  return a + (b - a) * t;
}

function smoothstep(edge0, edge1, x) {
  const t = clamp((x - edge0) / (edge1 - edge0));
  return t * t * (3 - 2 * t);
}

// Signed distance to a rounded box centered at (cx, cy) with half-extents (hx, hy) and radius r
function sdRoundedBox(px, py, cx, cy, hx, hy, r) {
  const qx = Math.abs(px - cx) - (hx - r);
  const qy = Math.abs(py - cy) - (hy - r);
  const ox = Math.max(qx, 0);
  const oy = Math.max(qy, 0);
  return Math.hypot(ox, oy) + Math.min(Math.max(qx, qy), 0) - r;
}

// Exact signed distance to a 2D polygon (Inigo Quilez algorithm)
function sdPolygon(px, py, verts) {
  let d = Infinity;
  let s = 1;
  const n = verts.length;
  for (let i = 0, j = n - 1; i < n; j = i++) {
    const xi = verts[i][0];
    const yi = verts[i][1];
    const xj = verts[j][0];
    const yj = verts[j][1];
    const ex = xj - xi;
    const ey = yj - yi;
    const wx = px - xi;
    const wy = py - yi;
    const denom = ex * ex + ey * ey || 1e-12;
    const h = clamp((wx * ex + wy * ey) / denom);
    const bx = wx - ex * h;
    const by = wy - ey * h;
    d = Math.min(d, bx * bx + by * by);
    const c1 = py >= yi;
    const c2 = py < yj;
    const c3 = ex * wy > ey * wx;
    if ((c1 && c2 && c3) || (!c1 && !c2 && !c3)) {
      s = -s;
    }
  }
  return s * Math.sqrt(d);
}

// Maps skew isometric face coordinates (a, b) in [0, 1]^2 for face k in {0, 1, 2}
// onto normalized [0, 1]^2 canvas space centered at (cx, cy) with circumradius R.
function isoPoint(cx, cy, R, k, a, b) {
  const baseAngle = -Math.PI / 2 + k * ((2 * Math.PI) / 3);
  const ux = Math.cos(baseAngle);
  const uy = Math.sin(baseAngle);
  const angL = baseAngle + (4 * Math.PI) / 3;
  const angR = baseAngle + (2 * Math.PI) / 3;
  const vx = cx + R * ux;
  const vy = cy + R * uy;
  return [
    vx + a * R * Math.cos(angL) + b * R * Math.cos(angR),
    vy + a * R * Math.sin(angL) + b * R * Math.sin(angR),
  ];
}

/**
 * Builds the 3D isometric facet list:
 * - 3 interlocking outer chevron brackets (6 primary mitered top facets + 6 extruded inner depth walls)
 * - 3 laser-parallel 120-degree negative-space waveguides converging on the center
 * - 1 floating central 3D isometric cube core (3 shaded rhombus facets)
 */
function buildFacets(cx = 0.5, cy = 0.5, R = 0.342, includeDepthWalls = true) {
  const g = 0.098;
  const w = 0.268;
  const d = 0.072;
  const L = 1.0 - g;
  const facets = [];

  if (includeDepthWalls) {
    const wallColors = [
      [
        [0.34, 0.57, 0.9],
        [0.45, 0.67, 0.95],
      ],
      [
        [0.25, 0.45, 0.79],
        [0.21, 0.39, 0.73],
      ],
      [
        [0.28, 0.49, 0.83],
        [0.41, 0.63, 0.93],
      ],
    ];
    for (let k = 0; k < 3; k++) {
      const p = (a, b) => isoPoint(cx, cy, R, k, a, b);
      facets.push({
        verts: [p(w, w), p(L, w), p(L, w + d), p(w + d, w + d)],
        color: wallColors[k][0],
        role: "wall",
      });
      facets.push({
        verts: [p(w, w), p(w + d, w + d), p(w + d, L), p(w, L)],
        color: wallColors[k][1],
        role: "wall",
      });
    }
  }

  const topColors = [
    [
      [1.0, 1.0, 1.0],
      [0.87, 0.94, 1.0],
    ],
    [
      [0.81, 0.9, 1.0],
      [0.56, 0.75, 0.97],
    ],
    [
      [0.65, 0.82, 0.98],
      [0.94, 0.98, 1.0],
    ],
  ];
  for (let k = 0; k < 3; k++) {
    const p = (a, b) => isoPoint(cx, cy, R, k, a, b);
    facets.push({
      verts: [p(0, 0), p(L, 0), p(L, w), p(w, w)],
      color: topColors[k][0],
      role: "top",
    });
    facets.push({
      verts: [p(0, 0), p(w, w), p(w, L), p(0, L)],
      color: topColors[k][1],
      role: "top",
    });
  }

  const r = 0.312;
  const coreColors = [
    [1.0, 1.0, 1.0],
    [0.44, 0.68, 0.96],
    [0.77, 0.89, 1.0],
  ];
  for (let k = 0; k < 3; k++) {
    const p = (a, b) => isoPoint(cx, cy, R, k, a, b);
    facets.push({
      verts: [p(1 - r, 1 - r), p(1, 1 - r), p(1, 1), p(1 - r, 1)],
      color: coreColors[k],
      role: "core",
    });
  }

  return facets;
}

function blendOver(dst, r, g, b, a) {
  const alpha = clamp(a);
  if (alpha <= 0) return dst;
  const inv = 1 - alpha;
  return [
    dst[0] * inv + r * alpha,
    dst[1] * inv + g * alpha,
    dst[2] * inv + b * alpha,
    dst[3] * inv + alpha,
  ];
}

// Applies the optical Golden-Yellow Mask (黄色蒙版) while preserving 3D facet depth
function applyYellowDebugMask(rgb, topGlow = 0) {
  const lum = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
  let mR, mG, mB;
  if (lum < 0.38) {
    const t = clamp(lum / 0.38);
    mR = mix(0.42, 0.95, t);
    mG = mix(0.24, 0.69, t);
    mB = mix(0.01, 0.04, t);
  } else {
    const t = clamp((lum - 0.38) / 0.62);
    mR = mix(0.95, 1.0, Math.pow(t, 0.64));
    mG = mix(0.69, 0.98, Math.pow(t, 0.72));
    mB = mix(0.04, 0.86, Math.pow(t, 1.15));
  }
  return [
    clamp(mix(rgb[0], mR, 0.91) + topGlow * 0.04),
    clamp(mix(rgb[1], mG, 0.91) + topGlow * 0.03),
    clamp(mix(rgb[2], mB, 0.93)),
  ];
}

function sampleIcon(u, v, pxSize, facets, isDebug) {
  const aa = pxSize * 0.76;
  const pad = pxSize >= 1 / 24 ? 0.03 : 0.0625;
  const half = 0.5 - pad;
  const radius = half * 0.445;
  const dBody = sdRoundedBox(u, v, 0.5, 0.5, half, half, radius);

  let acc = [0, 0, 0, 0];
  if (pxSize < 1 / 24) {
    const dShadow = sdRoundedBox(u, v, 0.5, 0.518, half, half, radius);
    const shAlpha = (1 - smoothstep(-0.005, 0.038, dShadow)) * 0.3;
    if (shAlpha > 0) {
      acc = blendOver(acc, 0.02, 0.04, 0.09, shAlpha);
    }
  }

  const bodyCov = 1 - smoothstep(-aa, aa, dBody);
  if (bodyCov <= 0) {
    return acc;
  }

  const gy = clamp((v - pad) / (1 - 2 * pad));
  const coreGlow = Math.pow(
    1 - clamp(Math.hypot(u - 0.5, v - 0.49) / 0.58),
    1.55,
  );
  const topGlow = 1 - clamp(Math.hypot(u - 0.42, v - 0.14) / 0.85);

  // Architectural dark obsidian-indigo base with subtle sapphire ambient core glow
  let bgR = mix(0.112, 0.045, gy) + coreGlow * 0.052 + topGlow * 0.042;
  let bgG = mix(0.162, 0.068, gy) + coreGlow * 0.13 + topGlow * 0.068;
  let bgB = mix(0.285, 0.132, gy) + coreGlow * 0.295 + topGlow * 0.125;

  // Top inner specular rim
  const rimWidth = Math.max(0.012, pxSize * 1.1);
  const inRimBand =
    smoothstep(-rimWidth * 1.6, -rimWidth * 0.15, dBody) *
    (1 - smoothstep(-aa, aa, dBody));
  const rimLight = clamp(1 - gy * 1.65) * 0.3;
  bgR = clamp(bgR + inRimBand * rimLight);
  bgG = clamp(bgG + inRimBand * rimLight * 1.06);
  bgB = clamp(bgB + inRimBand * rimLight * 1.22);

  let surf = [bgR, bgG, bgB, 1];

  // Soft elevation shadow beneath the 3D prism
  let dMin = Infinity;
  for (const f of facets) {
    const d = sdPolygon(u, v - 0.015, f.verts);
    if (d < dMin) dMin = d;
  }
  const fgShadowAlpha = (1 - smoothstep(-0.004, 0.028, dMin)) * 0.45;
  surf = blendOver(surf, 0.01, 0.02, 0.06, fgShadowAlpha);

  // Facets
  for (const f of facets) {
    const d = sdPolygon(u, v, f.verts) - 0.0009;
    const cov = 1 - smoothstep(-aa, aa, d);
    if (cov > 0) {
      const shade = mix(1.02, 0.94, clamp((v - 0.18) / 0.64));
      surf = blendOver(
        surf,
        clamp(f.color[0] * shade),
        clamp(f.color[1] * shade),
        clamp(f.color[2] * shade),
        cov,
      );
    }
  }

  // Debug Mode Yellow Mask (黄色蒙版)
  if (isDebug) {
    const [yr, yg, yb] = applyYellowDebugMask(surf, topGlow);
    surf[0] = yr;
    surf[1] = yg;
    surf[2] = yb;

    const frameThickness = Math.max(0.016, pxSize * 1.25);
    const dFrame =
      Math.abs(dBody + frameThickness * 0.5) - frameThickness * 0.5;
    const frameCov = (1 - smoothstep(-aa, aa, dFrame)) * 0.8;
    surf = blendOver(surf, 1.0, 0.9, 0.28, frameCov);
  }

  return [
    surf[0] * bodyCov + acc[0] * (1 - bodyCov),
    surf[1] * bodyCov + acc[1] * (1 - bodyCov),
    surf[2] * bodyCov + acc[2] * (1 - bodyCov),
    bodyCov + acc[3] * (1 - bodyCov),
  ];
}

function renderRgba(size, isDebug) {
  const buf = Buffer.alloc(size * size * 4);
  const pxSize = 1 / size;
  const facets = buildFacets(
    0.5,
    0.5,
    pxSize >= 1 / 24 ? 0.36 : 0.342,
    size >= 24,
  );
  // Use 2x2 rotated grid at 1024px for speed, 4x RGSS at <= 512px
  const offsets =
    size >= 1024
      ? [
          [0.25, 0.25],
          [0.75, 0.75],
        ]
      : [
          [0.125, 0.375],
          [0.625, 0.125],
          [0.375, 0.875],
          [0.875, 0.625],
        ];
  const invSamples = 1 / offsets.length;

  let idx = 0;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      let pr = 0;
      let pg = 0;
      let pb = 0;
      let pa = 0;
      for (let s = 0; s < offsets.length; s++) {
        const u = (x + offsets[s][0]) / size;
        const v = (y + offsets[s][1]) / size;
        const [r, g, b, a] = sampleIcon(u, v, pxSize, facets, isDebug);
        pr += r;
        pg += g;
        pb += b;
        pa += a;
      }
      pr *= invSamples;
      pg *= invSamples;
      pb *= invSamples;
      pa *= invSamples;

      if (pa <= 1e-5) {
        buf[idx] = 0;
        buf[idx + 1] = 0;
        buf[idx + 2] = 0;
        buf[idx + 3] = 0;
      } else {
        buf[idx] = Math.round(clamp(pr / pa) * 255);
        buf[idx + 1] = Math.round(clamp(pg / pa) * 255);
        buf[idx + 2] = Math.round(clamp(pb / pa) * 255);
        buf[idx + 3] = Math.round(clamp(pa) * 255);
      }
      idx += 4;
    }
  }
  return buf;
}

const CRC_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) {
      c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
    t[n] = c >>> 0;
  }
  return t;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const typeBuf = Buffer.from(type, "ascii");
  const lenBuf = Buffer.alloc(4);
  lenBuf.writeUInt32BE(data.length, 0);
  const crcInput = Buffer.concat([typeBuf, data]);
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(crcInput), 0);
  return Buffer.concat([lenBuf, typeBuf, data, crcBuf]);
}

function encodePng(width, height, rgba) {
  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const compressed = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    signature,
    pngChunk("IHDR", ihdr),
    pngChunk("IDAT", compressed),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

function encodeIco(frames) {
  const count = frames.length;
  const header = Buffer.alloc(6 + count * 16);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(count, 4);

  let offset = header.length;
  const payloads = [];
  frames.forEach(({ size, png }, i) => {
    const base = 6 + i * 16;
    header[base] = size >= 256 ? 0 : size;
    header[base + 1] = size >= 256 ? 0 : size;
    header[base + 2] = 0;
    header[base + 3] = 0;
    header.writeUInt16LE(1, base + 4);
    header.writeUInt16LE(32, base + 6);
    header.writeUInt32LE(png.length, base + 8);
    header.writeUInt32LE(offset, base + 12);
    offset += png.length;
    payloads.push(png);
  });

  return Buffer.concat([header, ...payloads]);
}

function encodeIcns(entriesList) {
  const chunks = entriesList.map(([type, png]) => {
    const header = Buffer.alloc(8);
    header.write(type, 0, 4, "ascii");
    header.writeUInt32BE(png.length + 8, 4);
    return Buffer.concat([header, png]);
  });
  const totalLen = 8 + chunks.reduce((sum, item) => sum + item.length, 0);
  const rootHeader = Buffer.alloc(8);
  rootHeader.write("icns", 0, 4, "ascii");
  rootHeader.writeUInt32BE(totalLen, 4);
  return Buffer.concat([rootHeader, ...chunks]);
}

function rgbToHex([r, g, b]) {
  const h = (v) =>
    Math.round(clamp(v) * 255)
      .toString(16)
      .padStart(2, "0")
      .toUpperCase();
  return `#${h(r)}${h(g)}${h(b)}`;
}

function generateSvg(isDebug) {
  const facets = buildFacets(0.5, 0.5, 0.342, true);
  const polyLines = facets
    .map((f) => {
      const pts = f.verts
        .map(([u, v]) => `${(u * 512).toFixed(1)},${(v * 512).toFixed(1)}`)
        .join(" ");
      const col = isDebug ? applyYellowDebugMask(f.color, 0.25) : f.color;
      return `    <polygon points="${pts}" fill="${rgbToHex(col)}" />`;
    })
    .join("\n");

  if (!isDebug) {
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" fill="none">
  <defs>
    <linearGradient id="hub-bg" x1="256" y1="32" x2="256" y2="480" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#223357" />
      <stop offset="52%" stop-color="#142240" />
      <stop offset="100%" stop-color="#0B1121" />
    </linearGradient>
    <radialGradient id="hub-glow" cx="256" cy="250" r="190" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#2563EB" stop-opacity="0.34" />
      <stop offset="100%" stop-color="#0B1121" stop-opacity="0" />
    </radialGradient>
    <linearGradient id="hub-rim" x1="256" y1="32" x2="256" y2="480" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#93C5FD" stop-opacity="0.42" />
      <stop offset="100%" stop-color="#020617" stop-opacity="0.5" />
    </linearGradient>
  </defs>
  <rect x="32" y="32" width="448" height="448" rx="100" fill="url(#hub-bg)" />
  <rect x="32" y="32" width="448" height="448" rx="100" fill="url(#hub-glow)" />
  <rect x="35" y="35" width="442" height="442" rx="97" stroke="url(#hub-rim)" stroke-width="6" />
  <g stroke-linejoin="round">
${polyLines}
  </g>
</svg>
`;
  }

  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" fill="none">
  <defs>
    <linearGradient id="hub-dbg-bg" x1="256" y1="32" x2="256" y2="480" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#D98A0B" />
      <stop offset="52%" stop-color="#A86405" />
      <stop offset="100%" stop-color="#6B3D02" />
    </linearGradient>
    <radialGradient id="hub-dbg-glow" cx="256" cy="250" r="190" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#FACC15" stop-opacity="0.36" />
      <stop offset="100%" stop-color="#6B3D02" stop-opacity="0" />
    </radialGradient>
  </defs>
  <rect x="32" y="32" width="448" height="448" rx="100" fill="url(#hub-dbg-bg)" />
  <rect x="32" y="32" width="448" height="448" rx="100" fill="url(#hub-dbg-glow)" />
  <rect x="36" y="36" width="440" height="440" rx="96" stroke="#FDE047" stroke-width="8" stroke-opacity="0.82" />
  <g stroke-linejoin="round">
${polyLines}
  </g>
</svg>
`;
}

fs.mkdirSync(ICONS_DIR, { recursive: true });
fs.mkdirSync(WEB_PUBLIC_DIR, { recursive: true });

const icoSizes = [16, 24, 32, 48, 64, 128, 256];
const allSizes = [...icoSizes, 512, 1024];

const releaseFrames = new Map();
const debugFrames = new Map();
for (const sz of allSizes) {
  releaseFrames.set(sz, encodePng(sz, sz, renderRgba(sz, false)));
  debugFrames.set(sz, encodePng(sz, sz, renderRgba(sz, true)));
}

fs.writeFileSync(path.join(ICONS_DIR, "icon.svg"), generateSvg(false));
fs.writeFileSync(path.join(ICONS_DIR, "icon-debug.svg"), generateSvg(true));
fs.writeFileSync(path.join(WEB_PUBLIC_DIR, "favicon.svg"), generateSvg(false));

fs.writeFileSync(path.join(ICONS_DIR, "icon.png"), releaseFrames.get(512));
fs.writeFileSync(path.join(ICONS_DIR, "icon-debug.png"), debugFrames.get(512));
fs.writeFileSync(path.join(ICONS_DIR, "32x32.png"), releaseFrames.get(32));
fs.writeFileSync(path.join(ICONS_DIR, "128x128.png"), releaseFrames.get(128));
fs.writeFileSync(
  path.join(ICONS_DIR, "128x128@2x.png"),
  releaseFrames.get(256),
);

fs.writeFileSync(
  path.join(ICONS_DIR, "icon.ico"),
  encodeIco(icoSizes.map((size) => ({ size, png: releaseFrames.get(size) }))),
);
fs.writeFileSync(
  path.join(ICONS_DIR, "icon-debug.ico"),
  encodeIco(icoSizes.map((size) => ({ size, png: debugFrames.get(size) }))),
);

fs.writeFileSync(
  path.join(ICONS_DIR, "icon.icns"),
  encodeIcns([
    ["ic07", releaseFrames.get(128)],
    ["ic08", releaseFrames.get(256)],
    ["ic09", releaseFrames.get(512)],
    ["ic10", releaseFrames.get(1024)],
  ]),
);
fs.writeFileSync(
  path.join(ICONS_DIR, "icon-debug.icns"),
  encodeIcns([
    ["ic07", debugFrames.get(128)],
    ["ic08", debugFrames.get(256)],
    ["ic09", debugFrames.get(512)],
    ["ic10", debugFrames.get(1024)],
  ]),
);

if (process.argv[2]) {
  const W = 760;
  const H = 360;
  const sheet = Buffer.alloc(W * H * 4);
  for (let y = 0; y < H; y++) {
    const dark = y >= H / 2;
    const [r, g, b] = dark ? [17, 22, 34] : [244, 246, 250];
    for (let x = 0; x < W; x++) {
      const i = (y * W + x) * 4;
      sheet[i] = r;
      sheet[i + 1] = g;
      sheet[i + 2] = b;
      sheet[i + 3] = 255;
    }
  }
  function blit(rgba, sz, ox, oy) {
    for (let y = 0; y < sz; y++) {
      for (let x = 0; x < sz; x++) {
        const si = (y * sz + x) * 4;
        const a = rgba[si + 3] / 255;
        if (a <= 0) continue;
        const di = ((oy + y) * W + (ox + x)) * 4;
        sheet[di] = Math.round(sheet[di] * (1 - a) + rgba[si] * a);
        sheet[di + 1] = Math.round(sheet[di + 1] * (1 - a) + rgba[si + 1] * a);
        sheet[di + 2] = Math.round(sheet[di + 2] * (1 - a) + rgba[si + 2] * a);
      }
    }
  }
  const cols = [
    [128, false, 32],
    [64, false, 184],
    [32, false, 272],
    [16, false, 324],
    [128, true, 392],
    [64, true, 544],
    [32, true, 632],
    [16, true, 684],
  ];
  for (const [sz, dbg, ox] of cols) {
    const raw = renderRgba(sz, dbg);
    blit(raw, sz, ox, Math.round(90 - sz / 2));
    blit(raw, sz, ox, Math.round(270 - sz / 2));
  }
  fs.mkdirSync(path.dirname(process.argv[2]), { recursive: true });
  fs.writeFileSync(process.argv[2], encodePng(W, H, sheet));
}

console.log("Generated HUB Release & Debug icons successfully.");
