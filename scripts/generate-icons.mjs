#!/usr/bin/env node
/**
 * Generates crisp multi-resolution HUB Release & Debug (yellow-masked) icons:
 * - crates/hub-app/icons/icon.svg & icon-debug.svg
 * - crates/hub-app/icons/icon.png (512x512) & icon-debug.png (512x512)
 * - crates/hub-app/icons/32x32.png, 128x128.png, 128x128@2x.png
 * - crates/hub-app/icons/icon.ico & icon-debug.ico (16, 24, 32, 48, 64, 128, 256 px)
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

// Exact signed distance to a convex regular pointy-side (flat-top) hexagon centered at (cx, cy)
// with circumradius R and corner rounding cr (Inigo Quilez exact sdHexagon formula).
function sdRoundedHexagon(px, py, cx, cy, R, cr) {
  // For pointy-left/right, flat-top/bottom regular hexagon of circumradius R0 = R - cr,
  // apothem (inradius) is rIn = R0 * sqrt(3)/2. Swap axes vs pointy-top sdHexagon:
  const rIn = Math.max(0.001, (R - cr) * 0.8660254037844386);
  // Swap (dx, dy) so flat sides are top/bottom and vertices point left/right!
  let x = Math.abs(py - cy);
  let y = Math.abs(px - cx);
  const kx = -0.8660254037844386;
  const ky = 0.5;
  const kz = 0.5773502691896258;
  const dot = 2 * Math.min(kx * x + ky * y, 0);
  x -= dot * kx;
  y -= dot * ky;
  const dx = x - clamp(x, -kz * rIn, kz * rIn);
  const dy = y - rIn;
  return Math.hypot(dx, dy) * Math.sign(dy) - cr;
}

// Signed distance to line segment AB with thickness radius r
function sdCapsule(px, py, ax, ay, bx, by, r) {
  const pax = px - ax;
  const pay = py - ay;
  const bax = bx - ax;
  const bay = by - ay;
  const h = clamp((pax * bax + pay * bay) / (bax * bax + bay * bay));
  return Math.hypot(pax - bax * h, pay - bay * h) - r;
}

function sdCircle(px, py, cx, cy, r) {
  return Math.hypot(px - cx, py - cy) - r;
}

// Crisp vector SDF for "DEV" label centered at (cx, cy) with height H
function sdDevLabel(px, py, cx, cy, H) {
  const s = H * 0.5; // half-height
  const stroke = H * 0.145;
  const w = H * 0.58; // char width
  const gap = H * 0.3;

  // 'D' centered at cx - w - gap
  const dX = cx - w - gap;
  const dStem = sdCapsule(
    px,
    py,
    dX - w * 0.42,
    cy - s,
    dX - w * 0.42,
    cy + s,
    stroke,
  );
  const dTop = sdCapsule(
    px,
    py,
    dX - w * 0.42,
    cy - s,
    dX + w * 0.05,
    cy - s,
    stroke,
  );
  const dBot = sdCapsule(
    px,
    py,
    dX - w * 0.42,
    cy + s,
    dX + w * 0.05,
    cy + s,
    stroke,
  );
  const dCurveTop = sdCapsule(
    px,
    py,
    dX + w * 0.05,
    cy - s,
    dX + w * 0.42,
    cy - s * 0.42,
    stroke,
  );
  const dCurveMid = sdCapsule(
    px,
    py,
    dX + w * 0.42,
    cy - s * 0.42,
    dX + w * 0.42,
    cy + s * 0.42,
    stroke,
  );
  const dCurveBot = sdCapsule(
    px,
    py,
    dX + w * 0.42,
    cy + s * 0.42,
    dX + w * 0.05,
    cy + s,
    stroke,
  );
  const dD = Math.min(dStem, dTop, dBot, dCurveTop, dCurveMid, dCurveBot);

  // 'E' centered at cx
  const eX = cx;
  const eStem = sdCapsule(
    px,
    py,
    eX - w * 0.38,
    cy - s,
    eX - w * 0.38,
    cy + s,
    stroke,
  );
  const eTop = sdCapsule(
    px,
    py,
    eX - w * 0.38,
    cy - s,
    eX + w * 0.38,
    cy - s,
    stroke,
  );
  const eMid = sdCapsule(px, py, eX - w * 0.38, cy, eX + w * 0.26, cy, stroke);
  const eBot = sdCapsule(
    px,
    py,
    eX - w * 0.38,
    cy + s,
    eX + w * 0.38,
    cy + s,
    stroke,
  );
  const dE = Math.min(eStem, eTop, eMid, eBot);

  // 'V' centered at cx + w + gap
  const vX = cx + w + gap;
  const vLeft = sdCapsule(px, py, vX - w * 0.44, cy - s, vX, cy + s, stroke);
  const vRight = sdCapsule(px, py, vX + w * 0.44, cy - s, vX, cy + s, stroke);
  const dV = Math.min(vLeft, vRight);

  return Math.min(dD, dE, dV);
}

// Blend straight-alpha foreground [r,g,b,a] (0..1) over premultiplied accumulator [pr,pg,pb,pa]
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

/**
 * Evaluates a single sample at normalized coordinates (u, v) in [0, 1]^2.
 */
function sampleIcon(u, v, pxSize, isDebug) {
  const aa = pxSize * 0.85;
  const smallBoost = pxSize >= 1 / 24 ? 1.22 : pxSize >= 1 / 32 ? 1.1 : 1.0;

  // 1. Squircle container
  const pad = pxSize >= 1 / 24 ? 0.03 : 0.055;
  const half = 0.5 - pad;
  const radius = half * 0.45;
  const dBody = sdRoundedBox(u, v, 0.5, 0.5, half, half, radius);

  // Subtle exterior drop shadow (for sizes >= 32)
  let acc = [0, 0, 0, 0];
  if (pxSize < 1 / 24) {
    const dShadow = sdRoundedBox(u, v, 0.5, 0.522, half, half, radius);
    const shAlpha = (1 - smoothstep(-0.005, 0.045, dShadow)) * 0.28;
    if (shAlpha > 0) {
      acc = blendOver(acc, 0.02, 0.05, 0.14, shAlpha);
    }
  }

  const bodyCov = 1 - smoothstep(-aa, aa, dBody);
  if (bodyCov <= 0) {
    return acc;
  }

  // 2. Background gradient (Cobalt-Blue HUB primary ramp)
  const gy = clamp((v - pad) / (1 - 2 * pad));
  const radialGlow = 1 - clamp(Math.hypot(u - 0.48, v - 0.2) / 0.75);

  let bgR = mix(0.145, 0.042, gy) + radialGlow * 0.085;
  let bgG = mix(0.37, 0.122, gy) + radialGlow * 0.145;
  let bgB = mix(0.825, 0.345, gy) + radialGlow * 0.165;

  // Subtle orbital toolchain bus ring connecting caller & target endpoints
  const orbitR = 0.305;
  const dOrbit =
    Math.abs(sdCircle(u, v, 0.49, 0.5, orbitR)) - 0.0085 * smallBoost;
  const orbitCov = (1 - smoothstep(-aa, aa, dOrbit)) * 0.17;
  bgR = mix(bgR, 0.65, orbitCov);
  bgG = mix(bgG, 0.84, orbitCov);
  bgB = mix(bgB, 1.0, orbitCov);

  // Inner top specular rim (Law 10: Light comes from above)
  const rimWidth = Math.max(0.014, pxSize * 1.15);
  const inRimBand =
    smoothstep(-rimWidth * 1.6, -rimWidth * 0.2, dBody) *
    (1 - smoothstep(-aa, aa, dBody));
  const topLight = clamp(1 - gy * 1.8) * 0.38;
  const botShade = clamp((gy - 0.6) * 2.2) * 0.32;
  bgR = clamp(bgR + inRimBand * topLight - inRimBand * botShade * 0.5);
  bgG = clamp(bgG + inRimBand * topLight - inRimBand * botShade * 0.5);
  bgB = clamp(bgB + inRimBand * topLight * 1.1 - inRimBand * botShade * 0.4);

  let surf = [bgR, bgG, bgB, 1];

  // 3. Toolchain Relay Geometry:
  //    Left Upstream Caller Node (0.185, 0.50)
  //      ──▶ Central Convex Hexagonal HUB Router Core (0.480, 0.50)
  //      ──▶ Top-Right Tool Endpoint (0.785, 0.275) + Bottom-Right Tool Endpoint (0.785, 0.725)
  const shiftY = isDebug && pxSize <= 1 / 48 ? -0.028 : 0.0;
  const leftX = 0.185,
    leftY = 0.5 + shiftY;
  const hubX = 0.48,
    hubY = 0.5 + shiftY;
  const trX = 0.785,
    trY = 0.275 + shiftY * 0.7;
  const brX = 0.785,
    brY = 0.725 + shiftY * 0.7;

  const pipeR = 0.028 * smallBoost;
  const hexR = 0.16 * smallBoost;

  // Soft elevation shadow under foreground relay glyph
  const dGlyphShadow = Math.min(
    sdRoundedHexagon(u, v - 0.018, hubX, hubY, hexR, 0.026),
    sdCapsule(u, v - 0.015, leftX, leftY, hubX, hubY, pipeR),
    sdCapsule(u, v - 0.015, hubX, hubY, trX, trY, pipeR),
    sdCapsule(u, v - 0.015, hubX, hubY, brX, brY, pipeR),
    sdRoundedBox(
      u,
      v - 0.015,
      leftX,
      leftY,
      0.062 * smallBoost,
      0.062 * smallBoost,
      0.022,
    ),
    sdCircle(u, v - 0.015, trX, trY, 0.064 * smallBoost),
    sdRoundedBox(
      u,
      v - 0.015,
      brX,
      brY,
      0.06 * smallBoost,
      0.06 * smallBoost,
      0.02,
    ),
  );
  const fgShadowAlpha = (1 - smoothstep(-0.004, 0.032, dGlyphShadow)) * 0.32;
  surf = blendOver(surf, 0.02, 0.06, 0.18, fgShadowAlpha);

  // Relay Conduits (Inbound + Dual Branched Outbound)
  const dInPipe = sdCapsule(
    u,
    v,
    leftX + 0.03,
    leftY,
    hubX - 0.05,
    hubY,
    pipeR,
  );
  const dOutTop = sdCapsule(
    u,
    v,
    hubX + 0.05,
    hubY - 0.03,
    trX - 0.02,
    trY + 0.015,
    pipeR * 0.94,
  );
  const dOutBot = sdCapsule(
    u,
    v,
    hubX + 0.05,
    hubY + 0.03,
    brX - 0.02,
    brY - 0.015,
    pipeR * 0.94,
  );
  const dPipes = Math.min(dInPipe, dOutTop, dOutBot);
  const pipeCov = 1 - smoothstep(-aa, aa, dPipes);
  surf = blendOver(surf, 0.79, 0.93, 1.0, pipeCov * 0.96);

  // Left Upstream Caller Port (Rounded tool square + inner socket)
  const dLeftPort = sdRoundedBox(
    u,
    v,
    leftX,
    leftY,
    0.063 * smallBoost,
    0.063 * smallBoost,
    0.022,
  );
  const leftCov = 1 - smoothstep(-aa, aa, dLeftPort);
  surf = blendOver(surf, 0.5, 0.85, 0.99, leftCov);
  const dLeftDot = sdCircle(u, v, leftX, leftY, 0.022);
  surf = blendOver(
    surf,
    0.07,
    0.22,
    0.52,
    (1 - smoothstep(-aa, aa, dLeftDot)) * leftCov,
  );

  // Top-Right Target Tool Port (Crisp circular tool endpoint)
  const dTopPort = sdCircle(u, v, trX, trY, 0.065 * smallBoost);
  const topCov = 1 - smoothstep(-aa, aa, dTopPort);
  surf = blendOver(surf, 0.96, 0.99, 1.0, topCov);
  const dTopInner = sdCircle(u, v, trX, trY, 0.026);
  surf = blendOver(
    surf,
    0.12,
    0.36,
    0.82,
    (1 - smoothstep(-aa, aa, dTopInner)) * topCov,
  );

  // Bottom-Right Target Tool Port (Crisp mint-cyan modular tool endpoint)
  const dBotPort = sdRoundedBox(
    u,
    v,
    brX,
    brY,
    0.061 * smallBoost,
    0.061 * smallBoost,
    0.021,
  );
  const botCov = 1 - smoothstep(-aa, aa, dBotPort);
  surf = blendOver(surf, 0.38, 0.94, 0.83, botCov);
  const dBotInner = sdRoundedBox(u, v, brX, brY, 0.023, 0.023, 0.007);
  surf = blendOver(
    surf,
    0.05,
    0.28,
    0.34,
    (1 - smoothstep(-aa, aa, dBotInner)) * botCov,
  );

  // Central Convex Regular Hexagon HUB Core (Primary visual focal point!)
  const dHex = sdRoundedHexagon(u, v, hubX, hubY, hexR, 0.026);
  const hexCov = 1 - smoothstep(-aa, aa, dHex);
  const hexShade = mix(1.0, 0.93, clamp((v - 0.33) / 0.34));
  surf = blendOver(surf, hexShade, hexShade * 0.99, 1.0, hexCov);

  // Inner Routing Core inside the Convex Hexagon: deep royal blue cavity + directional relay arrow `->`
  if (pxSize < 1 / 20) {
    const dInnerHex = sdRoundedHexagon(u, v, hubX, hubY, hexR * 0.65, 0.015);
    const innerHexCov = 1 - smoothstep(-aa, aa, dInnerHex);
    surf = blendOver(surf, 0.08, 0.24, 0.6, innerHexCov);

    // Crisp Relay Arrow (`->`) inside the central HUB core
    const chevTipX = hubX + 0.04;
    const chevArmX = hubX - 0.004;
    const chevArmY = 0.039;
    const chevR = 0.0155;
    const dChevTop = sdCapsule(
      u,
      v,
      chevArmX,
      hubY - chevArmY,
      chevTipX,
      hubY,
      chevR,
    );
    const dChevBot = sdCapsule(
      u,
      v,
      chevArmX,
      hubY + chevArmY,
      chevTipX,
      hubY,
      chevR,
    );
    const dChevBar = sdCapsule(
      u,
      v,
      hubX - 0.046,
      hubY,
      hubX + 0.026,
      hubY,
      chevR * 0.92,
    );
    const dChev = Math.min(dChevTop, dChevBot, dChevBar);
    const chevCov = (1 - smoothstep(-aa, aa, dChev)) * innerHexCov;
    surf = blendOver(surf, 0.98, 0.99, 1.0, chevCov);
  } else {
    const dCoreDot = sdCircle(u, v, hubX, hubY, hexR * 0.38);
    surf = blendOver(surf, 0.08, 0.24, 0.6, 1 - smoothstep(-aa, aa, dCoreDot));
  }

  // 4. DEBUG YELLOW MASK ("debug 版本的图标要有黄色蒙版")
  if (isDebug) {
    const lum = 0.2126 * surf[0] + 0.7152 * surf[1] + 0.0722 * surf[2];

    const goldDark = [0.66, 0.42, 0.03]; // #A86B08 deep warm amber
    const goldMid = [0.97, 0.72, 0.06]; // #F7B80F vivid golden yellow
    const goldBright = [1.0, 0.99, 0.88]; // #FFFCE0 crisp sunlit cream-white for foreground glyph!

    let maskedR, maskedG, maskedB;
    if (lum < 0.52) {
      const t = clamp(lum / 0.52);
      maskedR = mix(goldDark[0], goldMid[0], t);
      maskedG = mix(goldDark[1], goldMid[1], t);
      maskedB = mix(goldDark[2], goldMid[2], t);
    } else {
      const t = clamp((lum - 0.52) / 0.48);
      maskedR = mix(goldMid[0], goldBright[0], Math.pow(t, 0.72));
      maskedG = mix(goldMid[1], goldBright[1], Math.pow(t, 0.72));
      maskedB = mix(goldMid[2], goldBright[2], Math.pow(t, 0.82));
    }

    const maskStrength = 0.86;
    surf[0] = clamp(mix(surf[0], maskedR, maskStrength) + radialGlow * 0.06);
    surf[1] = clamp(mix(surf[1], maskedG, maskStrength) + radialGlow * 0.05);
    surf[2] = clamp(mix(surf[2], maskedB, maskStrength));

    // Vivid yellow inner border around the squircle (#FDE047)
    const frameThickness = Math.max(0.026, pxSize * 1.55);
    const dFrame =
      Math.abs(dBody + frameThickness * 0.5) - frameThickness * 0.5;
    const frameCov = (1 - smoothstep(-aa, aa, dFrame)) * 0.9;
    surf = blendOver(surf, 1.0, 0.92, 0.24, frameCov);

    // Crisp "DEV" badge pill at bottom for sizes >= 48px
    if (pxSize <= 1 / 48) {
      const badgeY = 0.858;
      const dBadge = sdRoundedBox(u, v, 0.5, badgeY, 0.195, 0.062, 0.031);
      const badgeCov = 1 - smoothstep(-aa, aa, dBadge);
      if (badgeCov > 0) {
        surf = blendOver(surf, 0.15, 0.09, 0.02, badgeCov * 0.94);
        const dBadgeBorder = Math.abs(dBadge) - 0.007;
        surf = blendOver(
          surf,
          1.0,
          0.9,
          0.22,
          (1 - smoothstep(-aa, aa, dBadgeBorder)) * 0.92,
        );
        const dDev = sdDevLabel(u, v, 0.5, badgeY, 0.064);
        surf = blendOver(
          surf,
          1.0,
          0.92,
          0.24,
          (1 - smoothstep(-aa, aa, dDev)) * badgeCov,
        );
      }
    }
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
  const offsets = [
    [0.125, 0.375],
    [0.625, 0.125],
    [0.375, 0.875],
    [0.875, 0.625],
  ];

  let idx = 0;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      let pr = 0,
        pg = 0,
        pb = 0,
        pa = 0;
      for (let s = 0; s < 4; s++) {
        const u = (x + offsets[s][0]) / size;
        const v = (y + offsets[s][1]) / size;
        const [r, g, b, a] = sampleIcon(u, v, pxSize, isDebug);
        pr += r;
        pg += g;
        pb += b;
        pa += a;
      }
      pr *= 0.25;
      pg *= 0.25;
      pb *= 0.25;
      pa *= 0.25;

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

function generateSvg(isDebug) {
  if (!isDebug) {
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" fill="none">
  <defs>
    <linearGradient id="hub-bg" x1="256" y1="28" x2="256" y2="484" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#2B6EE8" />
      <stop offset="52%" stop-color="#1947A8" />
      <stop offset="100%" stop-color="#0B2154" />
    </linearGradient>
    <linearGradient id="hub-rim" x1="256" y1="28" x2="256" y2="484" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#BAE6FD" stop-opacity="0.48" />
      <stop offset="100%" stop-color="#040C22" stop-opacity="0.45" />
    </linearGradient>
  </defs>
  <rect x="28" y="28" width="456" height="456" rx="102" fill="url(#hub-bg)" />
  <rect x="31" y="31" width="450" height="450" rx="99" stroke="url(#hub-rim)" stroke-width="6" />
  <circle cx="251" cy="256" r="156" stroke="#BAE6FD" stroke-opacity="0.17" stroke-width="9" />
  <g stroke="#CAEAFF" stroke-width="29" stroke-linecap="round">
    <line x1="110" y1="256" x2="220" y2="256" />
    <line x1="272" y1="241" x2="392" y2="148" />
    <line x1="272" y1="271" x2="392" y2="364" />
  </g>
  <rect x="63" y="224" width="64" height="64" rx="20" fill="#7DD3FC" />
  <circle cx="95" cy="256" r="11" fill="#123884" />
  <circle cx="402" cy="141" r="33" fill="#F8FAFC" />
  <circle cx="402" cy="141" r="13" fill="#1E56C5" />
  <rect x="371" y="340" width="62" height="62" rx="20" fill="#5EEAD4" />
  <rect x="390" y="359" width="24" height="24" rx="7" fill="#0D4754" />
  <polygon points="328,256 287,327 205,327 164,256 205,185 287,185" fill="#FFFFFF" stroke="#E0F2FE" stroke-width="6" stroke-linejoin="round" />
  <polygon points="299,256 273,301 219,301 193,256 219,211 273,211" fill="#143D96" />
  <path d="M222 256H259M244 236L266 256L244 276" stroke="#FFFFFF" stroke-width="16" stroke-linecap="round" stroke-linejoin="round" />
</svg>
`;
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" fill="none">
  <defs>
    <linearGradient id="hub-dbg-bg" x1="256" y1="28" x2="256" y2="484" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#FACC15" />
      <stop offset="55%" stop-color="#D97706" />
      <stop offset="100%" stop-color="#92400E" />
    </linearGradient>
  </defs>
  <rect x="28" y="28" width="456" height="456" rx="102" fill="url(#hub-dbg-bg)" />
  <rect x="34" y="34" width="444" height="444" rx="96" stroke="#FEF08A" stroke-width="12" stroke-opacity="0.92" />
  <circle cx="251" cy="242" r="156" stroke="#FEF9C3" stroke-opacity="0.24" stroke-width="9" />
  <g stroke="#FEF3C7" stroke-width="29" stroke-linecap="round">
    <line x1="110" y1="242" x2="220" y2="242" />
    <line x1="272" y1="227" x2="392" y2="138" />
    <line x1="272" y1="257" x2="392" y2="346" />
  </g>
  <rect x="63" y="210" width="64" height="64" rx="20" fill="#FDE047" />
  <circle cx="95" cy="242" r="11" fill="#78350F" />
  <circle cx="402" cy="131" r="33" fill="#FFFBEB" />
  <circle cx="402" cy="131" r="13" fill="#B45309" />
  <rect x="371" y="326" width="62" height="62" rx="20" fill="#FDE68A" />
  <rect x="390" y="345" width="24" height="24" rx="7" fill="#78350F" />
  <polygon points="328,242 287,313 205,313 164,242 205,171 287,171" fill="#FFFBEB" stroke="#FDE047" stroke-width="6" stroke-linejoin="round" />
  <polygon points="299,242 273,287 219,287 193,242 219,197 273,197" fill="#92400E" />
  <path d="M222 242H259M244 222L266 242L244 262" stroke="#FFFBEB" stroke-width="16" stroke-linecap="round" stroke-linejoin="round" />
  <rect x="156" y="408" width="200" height="62" rx="31" fill="#261705" fill-opacity="0.94" stroke="#FDE047" stroke-width="6" />
  <text x="256" y="451" text-anchor="middle" fill="#FDE047" font-family="ui-monospace, SFMono-Regular, Consolas, monospace" font-weight="800" font-size="36" letter-spacing="4">DEV</text>
</svg>
`;
}

fs.mkdirSync(ICONS_DIR, { recursive: true });
fs.mkdirSync(WEB_PUBLIC_DIR, { recursive: true });

const icoSizes = [16, 24, 32, 48, 64, 128, 256];

const releaseFrames = new Map();
const debugFrames = new Map();
for (const sz of [...icoSizes, 512]) {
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

if (process.argv[2]) {
  const W = 760,
    H = 360;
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
