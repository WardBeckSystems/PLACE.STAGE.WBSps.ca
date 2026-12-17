/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The set: a stage in perspective, seen from the house.
 *
 * Why: the user asked for a 3D set (user, 2026-12-06: "a STAGE that is a 3D SET that has a BUNCH OF POSITIONS ON IT …
 * the 3d space is where and how the mix is panned and how tall it is is how loud it is"). This file draws the set on
 * a canvas and handles the drags on it. index.ts uses it.
 *
 * - The floor is the pan. Across is left … right. Upstage (far) is the FRONT speakers. Downstage (near) is the
 *   surrounds. The set has a riser across the back, a backdrop, and the speakers of the format in their places. The
 *   mix to each speaker lights it.
 * - A position is a column on its mark. Its height is its level (flat = OFF, the top = +10 dB). It is green while it
 *   plays ("if it glows it goes"), the theme's legend colour while assigned and quiet, a ring on the floor while it
 *   has no source, and grey while OFF. The picked position has a yellow ring. The POSITION module shows it.
 * - The speakers are those of the M477 master that the user touched last (`master`).
 *
 * Controls:
 * - Drag a column to move it on the floor (its pan).
 * - Drag its top up and down, or turn the wheel over it, to change its height (its level).
 * - Shift-drag it (or Shift + wheel) to pull it up off its mark or down: its PICK, the height of the sound, the
 *   M470F's PICK (user, 2026-12-09: "moving in the 3d space should change the PPP of the m470").
 * - Click a column to pick it.
 */

import { demoOn, demoDb, demoOutDb, vuOf, drawColumn, litMask } from '../../../../src/modules/venue/meter-column';
import { glowBox, textPic, written, type TextBox } from '../../../../src/modules/venue/glow-pics';
import { stage, posName, tall, dbOf, fmtDb, type Pos, type Format } from './stage';

// The set, in metres: half its width, its depth, the riser (upstage of RISER_Y, RISER_H high), the tallest column,
// the radius of a column, the camera height, the camera distance and the backdrop height.
const SW = 5, SD = 6, RISER_Y = 0.7, RISER_H = 0.45, HMAX = 2.4, R = 0.3, CAM_Y = 4.2, Z0 = 5.5, DROP_H = 3.4;
/** The speakers of each format: name, x across, y depth (as the positions) and the channel of the mix. */
const SPEAKERS: Record<Format, [string, number, number, number][]> = {
  '2.0': [['L', -1, 1, 0], ['R', 1, 1, 1]],
  '4.0': [['L', -1, 1, 0], ['R', 1, 1, 1], ['Ls', -1.12, -0.12, 2], ['Rs', 1.12, -0.12, 3]],
  '5.1': [['L', -1, 1, 0], ['R', 1, 1, 1], ['C', 0, 1, 2], ['Ls', -1.12, -0.12, 4], ['Rs', 1.12, -0.12, 5]],
};
/** The level over which a position is live (green), in dBFS. */
const LIVE_DB = -50;

/** A point in the set, in metres: [X across, Y up, Z depth]. */
type V3 = [number, number, number];
/** The theme colours of the set. */
interface StageColours { screen: string; floor: string; board: string; edge: string; drop: string; ink: string; legend: string; live: string; pick: string; off: string; spk: string }
/** Where a column is on the screen: the base, the top, the radius and the pixels for each metre. */
interface Hit { n: number; bx: number; by: number; tx: number; ty: number; rx: number; ry: number; ppm: number }

/** Gives the height of the floor under a position: on the riser or not. */
const baseY = (p: Pos) => (p.y >= RISER_Y ? RISER_H : 0);
/** PICK: how far a column goes up (+1) or down (−1) from its mark, in metres. */
const ZH = 1.2;
/** Gives the point in the set of a position's mark. */
const world = (p: Pos): V3 => [p.x * SW, baseY(p), p.y * SD];
/** Gives the loudest channel of a list of dBFS (−120 when empty). */
const peak = (d: number[]) => (d.length ? Math.max(...d) : -120);

/**
 * The set on its canvas: the drawing, the hit test and the drags.
 *
 * Why: index.ts keeps one set for the rack and calls `draw` on each frame.
 */
export class StageSet {
  /** The last pointer was a finger. Why: a finger gets a wider target. */
  private touch = false;
  /** The picked position (1 … 16). */
  picked = 1;
  /** The master whose speakers the set shows (1 … 3). */
  master = 1;
  private g: CanvasRenderingContext2D;
  private k = 1; private ox = 0; private oy = 0; private dpr = 1;
  private hits: Hit[] = [];
  private drag: { n: number; mode: 'move' | 'lift' | 'pull'; x0: number; y0: number; t0: number; moved: boolean; sent: number } | null = null;
  /**
   * The size of the canvas from its last ResizeObserver call, and its colours as last read (for each theme). Why: GPU
   * audit 3.8 (XTM.WBSps.ca#115): a clientWidth and a getComputedStyle in each frame made the browser restyle in each
   * frame (as the venue set, XTM#70).
   */
  private size: [number, number] = [0, 0];
  private colours: { sig: string; c: StageColours } | null = null;
  /**
   * The backdrop, the floor and the riser as last drawn, and their key (size, dpr, theme). Why: #115: they are the same
   * in each frame; each frame copies them and draws the speakers and the positions over them (as the venue set, XTM#97).
   */
  private floor: { key: string; cv: HTMLCanvasElement } | null = null;
  /**
   * What the last drawn frame showed (everything that changes a pixel). Why: #115: a frame that would draw the same
   * picture again is skipped; the canvas keeps the last one.
   */
  private shown = '';

  /** Connects the pointer and wheel events of the canvas. `onPick` is called when the pick changes. */
  constructor(private cv: HTMLCanvasElement, private onPick: (n: number) => void) {
    this.g = cv.getContext('2d')!;
    new ResizeObserver(([e]) => { this.size = [e!.contentRect.width, e!.contentRect.height]; }).observe(cv);
    cv.addEventListener('pointerdown', (e) => this.down(e));
    cv.addEventListener('pointermove', (e) => this.move(e));
    cv.addEventListener('pointerup', (e) => this.up(e));
    cv.addEventListener('pointercancel', (e) => this.up(e));
    cv.addEventListener('wheel', (e) => this.wheel(e), { passive: false });
  }

  // ── Projection: the view from the house, fitted to the screen ───────────────────────────────────────────────────
  /** Projects a point to the screen before the fit. */
  private raw([X, Y, Z]: V3): [number, number] { const zc = Z + Z0; return [X / zc, (CAM_Y - Y) / zc]; }
  /** Projects a point to the screen in pixels. */
  private P(v: V3): [number, number] { const [u, w] = this.raw(v); return [this.ox + u * this.k, this.oy + w * this.k]; }
  /** Gives the pixels for each metre at depth Z. */
  private ppm(Z: number): number { return this.k / (Z + Z0); }

  /** Fits the view to a w × h canvas. Why: the whole set must show at each size of the module. */
  private fit(w: number, h: number): void {
    // These must show: the surrounds (on each side, downstage), the top of the backdrop, the lip of the apron.
    const pts: V3[] = [[-SW * 1.12 - 0.4, 0.8, -0.72], [SW * 1.12 + 0.4, 0.8, -0.72], [-SW, DROP_H, SD], [SW, DROP_H, SD], [0, -0.4, 0]];
    const uv = pts.map((p) => this.raw(p));
    const [u0, u1] = [Math.min(...uv.map((p) => p[0])), Math.max(...uv.map((p) => p[0]))];
    const [w0, w1] = [Math.min(...uv.map((p) => p[1])), Math.max(...uv.map((p) => p[1]))];
    const m = 0.04;
    this.k = Math.min((w * (1 - 2 * m)) / (u1 - u0), (h * (1 - 2 * m)) / (w1 - w0));
    this.ox = w / 2 - ((u0 + u1) / 2) * this.k;
    this.oy = h * m - w0 * this.k + (h * (1 - 2 * m) - (w1 - w0) * this.k) / 2;
  }

  /** Gives where a screen point lands on the floor at height `Y`: x −1 … 1, y 0 … 1. Why: a drag moves a column. */
  private floorAt(sx: number, sy: number, Y: number): [number, number] {
    const u = (sx - this.ox) / this.k, v = (sy - this.oy) / this.k;
    const zc = v > 1e-4 ? (CAM_Y - Y) / v : 1e4;
    const X = u * zc, Z = zc - Z0;
    return [Math.max(-1, Math.min(1, X / SW)), Math.max(0, Math.min(1, Z / SD))];
  }

  /** Reads the theme colours from the CSS of the canvas. Why: draw reads them again only when the theme changes. */
  private readColours(): StageColours {
    const cs = getComputedStyle(this.cv);
    const col = (n: string, d: string) => cs.getPropertyValue(n).trim() || d;
    return {
      screen: col('--stage-screen', '#050608'), floor: col('--stage-floor', '#3b2a1d'), board: col('--stage-board', 'rgba(0,0,0,0.35)'),
      edge: col('--stage-edge', '#1b130c'), drop: col('--stage-drop', '#20120f'), ink: col('--stage-ink', 'rgba(236,230,214,0.9)'),
      legend: col('--wbs-legend', '#ea580c'), live: col('--stage-live', '#22c55e'), pick: col('--stage-pick', '#facc15'),
      off: col('--stage-off', '#6b7280'), spk: col('--stage-speaker', '#16181b'),
    };
  }

  /** Draws the backdrop, the floor and the riser on g. Why: draw keeps them in a canvas and copies it (#115). */
  private drawFloor(g: CanvasRenderingContext2D, W: number, H: number, dpr: number, c: StageColours): void {
    g.fillStyle = c.screen; g.fillRect(0, 0, W, H);
    const poly = (pts: V3[], fill: string, stroke?: string) => {
      g.beginPath(); pts.forEach((p, i) => { const [x, y] = this.P(p); if (i) g.lineTo(x, y); else g.moveTo(x, y); }); g.closePath();
      g.fillStyle = fill; g.fill(); if (stroke) { g.strokeStyle = stroke; g.lineWidth = dpr; g.stroke(); }
    };
    // The backdrop, lit from below.
    const [, dTop] = this.P([0, DROP_H, SD]), [, dBot] = this.P([0, 0, SD]);
    const grd = g.createLinearGradient(0, dTop, 0, dBot);
    grd.addColorStop(0, c.screen); grd.addColorStop(1, c.drop);
    poly([[-SW, 0, SD], [SW, 0, SD], [SW, DROP_H, SD], [-SW, DROP_H, SD]], grd as unknown as string);
    // The floor, with its boards up and down the stage, and the lip of the apron at the front.
    poly([[-SW, 0, 0], [SW, 0, 0], [SW, 0, SD], [-SW, 0, SD]], c.floor);
    g.strokeStyle = c.board; g.lineWidth = dpr;
    g.beginPath();
    for (let x = -SW; x <= SW + 1e-6; x += 0.5) { const a = this.P([x, 0, 0]), b = this.P([x, 0, SD]); g.moveTo(a[0], a[1]); g.lineTo(b[0], b[1]); }
    g.stroke();
    poly([[-SW, 0, 0], [SW, 0, 0], [SW, -0.4, 0], [-SW, -0.4, 0]], c.edge);
    // The riser across the back: its face, then its top.
    const rz = SD * RISER_Y;
    poly([[-SW, 0, rz], [SW, 0, rz], [SW, RISER_H, rz], [-SW, RISER_H, rz]], c.edge);
    poly([[-SW, RISER_H, rz], [SW, RISER_H, rz], [SW, RISER_H, SD], [-SW, RISER_H, SD]], c.floor, c.board);
    // The marks of the pan: the centre line, faint.
    g.setLineDash([4 * dpr, 6 * dpr]); g.strokeStyle = c.board;
    g.beginPath();
    { const a = this.P([0, 0, 0]), b = this.P([0, 0, rz]), d = this.P([0, RISER_H, rz]), e = this.P([0, RISER_H, SD]); g.moveTo(a[0], a[1]); g.lineTo(b[0], b[1]); g.moveTo(d[0], d[1]); g.lineTo(e[0], e[1]); }
    g.stroke(); g.setLineDash([]);
  }

  // ── Drawing ────────────────────────────────────────────────────────────────────────────────────────────────────
  /** Draws the set: the backdrop, the floor, the riser, the speakers and the positions. Why: index.ts calls it on each frame. */
  draw(): void {
    const cv = this.cv, dpr = (this.dpr = window.devicePixelRatio || 1);
    const W = Math.round(this.size[0] * dpr), H = Math.round(this.size[1] * dpr);
    if (!W || !H) return;
    const resized = cv.width !== W || cv.height !== H;
    if (resized) { cv.width = W; cv.height = H; }
    const g = this.g;
    const sig = `${document.body.className}|${document.documentElement.className}`;
    if (this.colours?.sig !== sig) this.colours = { sig, c: this.readColours() };
    const c = this.colours.c;
    g.setTransform(1, 0, 0, 1, 0, 0);
    this.fit(W, H);
    const s = stage.s;
    // The backdrop, the floor and the riser: drawn again only when the size, the dpr or the theme changes.
    const key = `${W}|${H}|${dpr}|${sig}`;
    if (this.floor?.key !== key) {
      const fc = this.floor?.cv ?? document.createElement('canvas');
      fc.width = W; fc.height = H; // Also clears it.
      this.drawFloor(fc.getContext('2d')!, W, H, dpr, c);
      this.floor = { key, cv: fc };
    }
    // Each part of the frame: what it shows (`said`) and how it is drawn (`ops`). Nothing is drawn before the end.
    const said: (string | number | boolean)[] = [key, this.master];
    const ops: (() => void)[] = [];

    // The speakers of the format. Their channel of the mix lights them.
    const font = (px: number, wgt = 800) => `${wgt} ${Math.max(9 * dpr, px).toFixed(0)}px 'Helvetica Neue', Helvetica, Arial, sans-serif`;
    const mm = stage.master(this.master);
    for (const [name, sx, sy, ch] of SPEAKERS[mm.format] ?? SPEAKERS['2.0']) {
      const Z = sy * SD, X = sx * SW, Y = sy > 0.5 ? DROP_H * 0.72 : 1.3;
      const m = this.ppm(Z), [px, py] = this.P([X, Y, Z]), bw = 0.7 * m, bh = 1.0 * m;
      const lvl = demoOn() ? demoOutDb(ch) : stage.online ? mm.out_dbfs[ch] ?? -120 : -120, glow = Math.max(0, Math.min(1, (lvl + 50) / 50));
      // The glow shows only as its whole-pixel blur (glowBox), so a frame with the same blur is the same picture.
      said.push(name, px, py, bw, bh, Math.round(glow * 18 * dpr), glow > 0);
      ops.push(() => {
        // Its glow is a picture (XTM src/modules/venue/glow-pics.ts, #115), not a shadowBlur in each frame.
        glowBox(g, px - bw / 2, py - bh / 2, bw, bh, glow * 18 * dpr, c.live, c.spk, glow > 0 ? c.live : c.off, 1.5 * dpr);
        g.beginPath(); g.arc(px, py + bh * 0.12, bw * 0.3, 0, Math.PI * 2); g.stroke();
        textPic(g, name, px, py - bh / 2 - 2 * dpr, font(bw * 0.42), c.ink, 'bottom');
      });
    }

    // The positions, from far to near, so that the near ones stand in front.
    const order = [...s.positions].sort((a, b) => b.y - a.y || a.x - b.x);
    this.hits = [];
    for (const p of order) {
      const [X, Yf, Z] = world(p), m = this.ppm(Z), hgt = tall(p.level_db) * HMAX, Yb = Yf + (p.z ?? 0) * ZH;
      const [fx, fy] = this.P([X, Yf, Z]), [bx, by] = this.P([X, Yb, Z]), [tx, ty] = this.P([X, Yb + hgt, Z]);
      const rx = R * m, ry = rx * Math.max(0.25, Math.min(0.6, (CAM_Y - Yb) / (Z + Z0)));
      this.hits.push({ n: p.n, bx, by, tx, ty, rx, ry, ppm: m });
      // DEMO (XTM src/modules/venue/meter-column.ts): a pretend event on each position.
      const demo = demoOn(), has = !!p.flow || demo, sig = demo ? demoDb(p.n) : peak(p.dbfs);
      const live = (demo || (stage.online && !!p.flow)) && p.on && sig > LIVE_DB && p.level_db > -60;
      const body = !has ? '' : !p.on ? c.off : live ? c.live : c.legend;
      const picked = p.n === this.picked, column = has && hgt > 0;
      // The ballistics move in each frame, drawn or not; the column shows only its lit rings.
      const { vu, pk } = column ? vuOf(`stage.${p.n}`, (demo || stage.online) && p.on ? sig : -120) : { vu: -60, pk: -60 };
      const label = has ? posName(p) : String(p.n);
      said.push(p.n, fx, fy, bx, by, tx, ty, rx, ry, picked, body, column, column ? litMask(vu, pk) : 0, label);
      ops.push(() => {
        // The mark on the floor: its shadow and its ring.
        g.beginPath(); g.ellipse(fx, fy, rx * 1.35, ry * 1.35, 0, 0, Math.PI * 2);
        g.fillStyle = 'rgba(0,0,0,0.45)'; g.fill();
        g.lineWidth = (picked ? 2.5 : 1.2) * dpr; g.strokeStyle = picked ? c.pick : body || c.off; g.stroke();
        // Pulled up or down: a dashed plumb line from the mark to the column.
        if (Math.abs(by - fy) > 1) { g.save(); g.setLineDash([3 * dpr, 3 * dpr]); g.lineWidth = 1 * dpr; g.beginPath(); g.moveTo(fx, fy); g.lineTo(bx, by); g.stroke(); g.restore(); }
        // The column is a floating AMS-81, as tall as its level, lit by what it plays.
        if (column) drawColumn({ g, dpr, bx, by, tx, ty, rx, ry, vu, pk, off: c.off, cap: picked ? c.pick : body });
        // Its name over its top (yellow: the user's label). The number on the mark while it has no source.
        textPic(g, label, tx, (column ? ty - ry : by - ry) - 3 * dpr, font(rx * 0.85), picked ? c.pick : has ? c.ink : c.off, 'bottom');
      });
    }
    if (this.drag?.mode === 'lift' || this.drag?.mode === 'pull') {
      const h = this.hits.find((x) => x.n === this.drag!.n), p = stage.pos(this.drag.n), z = p.z ?? 0;
      const t = this.drag.mode === 'lift' ? fmtDb(p.level_db) : `PICK ${z > 0 ? '+' : ''}${Math.round(z * 100)}`;
      if (h) {
        said.push(t, h.bx, h.by, h.rx);
        ops.push(() => textPic(g, t, h.bx, h.by + h.ry + 3 * dpr, font(h.rx * 0.8), c.pick, 'top'));
      }
    }

    // The same picture as the last frame: nothing is drawn (#115). A resize clears the canvas, and its key is in `said`.
    const now = said.join('|');
    if (now === this.shown && !resized) return;
    this.shown = now;
    g.save(); g.globalCompositeOperation = 'copy'; g.drawImage(this.floor.cv, 0, 0); g.restore();
    // What the set says and where, for Placements.WBSps.ca/tools/check-set-labels.mjs.
    (cv as HTMLCanvasElement & { xtmTexts?: TextBox[] }).xtmTexts = written(() => { for (const op of ops) op(); });
  }

  // ── Events ─────────────────────────────────────────────────────────────────────────────────────────────────────
  /** Gives the canvas pixel of a pointer event. */
  private at(e: PointerEvent | WheelEvent): [number, number] {
    const r = this.cv.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * this.cv.width, ((e.clientY - r.top) / r.height) * this.cv.height];
  }

  /**
   * Gives the position under a point, the nearest first: its top (mode lift: the level) or its body or mark (mode
   * move: the pan). Why: the drag and the wheel find their column.
   */
  private hitAt(x: number, y: number): { n: number; mode: 'move' | 'lift' } | null {
    // A finger gets a wider target than the mouse (touch audit, 2026-12-12).
    const near = [...this.hits].reverse(), pad = (this.touch ? 14 : 4) * this.dpr;
    for (const h of near) if (Math.hypot((x - h.tx) / (h.rx + pad), (y - h.ty) / (h.ry + pad)) <= 1.25 && stage.pos(h.n).flow) return { n: h.n, mode: 'lift' };
    for (const h of near) {
      const inBody = Math.abs(x - h.bx) <= h.rx + pad && y >= h.ty && y <= h.by + h.ry;
      const onMark = Math.hypot((x - h.bx) / (h.rx * 1.35 + pad), (y - h.by) / (h.ry * 1.35 + pad)) <= 1;
      if (inBody || onMark) return { n: h.n, mode: 'move' };
    }
    return null;
  }

  /** Starts a drag on a column (Shift: PICK) and picks it. */
  private down(e: PointerEvent): void {
    this.touch = e.pointerType === 'touch';
    const [x, y] = this.at(e), hit = this.hitAt(x, y);
    if (!hit) return;
    e.preventDefault();
    this.cv.setPointerCapture(e.pointerId);
    const pull = e.shiftKey && hit.mode === 'move';
    this.drag = { n: hit.n, mode: pull ? 'pull' : hit.mode, x0: x, y0: y, t0: pull ? stage.pos(hit.n).z ?? 0 : tall(stage.pos(hit.n).level_db), moved: false, sent: 0 };
    stage.held = hit.n;
    this.pick(hit.n);
  }

  /** Moves the dragged column (max. one POST each 40 ms). Without a drag, it sets the cursor. */
  private move(e: PointerEvent): void {
    const [x, y] = this.at(e);
    if (!this.drag) {
      const h = this.hitAt(x, y);
      this.cv.style.cursor = !h ? 'default' : h.mode === 'lift' || e.shiftKey ? 'ns-resize' : 'grab';
      return;
    }
    const d = this.drag, p = stage.pos(d.n);
    if (!d.moved && Math.hypot(x - d.x0, y - d.y0) < 3 * this.dpr) return;
    d.moved = true;
    if (!stage.online) return;
    if (d.mode === 'lift') {
      const h = this.hits.find((k) => k.n === d.n)!;
      p.level_db = dbOf(d.t0 + (d.y0 - y) / (h.ppm * HMAX));
    } else if (d.mode === 'pull') {
      const h = this.hits.find((k) => k.n === d.n)!;
      p.z = Math.round(Math.max(-1, Math.min(1, d.t0 + (d.y0 - y) / (h.ppm * ZH))) * 100) / 100;
    } else {
      [p.x, p.y] = this.floorAt(x, y, baseY(p));
    }
    stage.stamp++;
    const now = performance.now();
    if (now - d.sent > 40) { d.sent = now; this.send(d.n, d.mode); }
  }

  /** Sends the value that the drag mode changes. */
  private send(n: number, mode: 'move' | 'lift' | 'pull'): void {
    const p = stage.pos(n);
    stage.setPos(n, mode === 'lift' ? { level_db: p.level_db } : mode === 'pull' ? { z: p.z ?? 0 } : { x: +p.x.toFixed(3), y: +p.y.toFixed(3) });
  }

  /** Ends a drag and sends the last value. Why: the last value must reach the Tap. */
  private up(e: PointerEvent): void {
    const d = this.drag;
    if (!d) return;
    this.drag = null;
    stage.held = 0;
    try { this.cv.releasePointerCapture(e.pointerId); } catch {}
    if (d.moved) this.send(d.n, d.mode);
  }

  /** Changes the level by 1 dB for each wheel step (Shift: PICK by 0.1). */
  private wheel(e: WheelEvent): void {
    const [x, y] = this.at(e), hit = this.hitAt(x, y);
    if (!hit || !stage.online || !stage.pos(hit.n).flow) return;
    e.preventDefault();
    const p = stage.pos(hit.n);
    if (e.shiftKey) { stage.setPos(hit.n, { z: Math.round(Math.max(-1, Math.min(1, (p.z ?? 0) + ((e.deltaY || e.deltaX) < 0 ? 0.1 : -0.1))) * 10) / 10 }); this.pick(hit.n); return; }
    stage.setPos(hit.n, { level_db: Math.max(-60, Math.min(10, p.level_db + (e.deltaY < 0 ? 1 : -1))) });
    this.pick(hit.n);
  }

  /** Picks position `n` and tells index.ts. Why: the M456B shows the picked position. */
  pick(n: number): void {
    if (this.picked === n) return;
    this.picked = n;
    this.onPick(n);
  }
}
