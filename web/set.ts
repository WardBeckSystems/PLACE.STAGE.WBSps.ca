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
 * - A position is a column on its mark. Its height is its level (flat = OFF, the top = +10 decibels). It is green while
 *   it plays ("if it glows it goes"), the theme's legend colour while assigned and quiet, a ring on the floor while it
 *   has no source, and grey while OFF. The picked position has a yellow ring. The POSITION module shows it.
 * - The speakers are those of the M477 master that the user touched last (`master`).
 *
 * Controls:
 * - Drag a column to move it on the floor (its pan).
 * - Drag its top up and down, or turn the wheel over it, to change its height (its level).
 * - Shift-drag it (or Shift + wheel) to pull it up off its mark or down: its PICK, the height of the sound, the
 *   M470F's PICK (user, 2026-12-09: "moving in the 3d space should change the PPP of the m470").
 * - Click a column to pick it.
 *
 * The names `n`, `x`, `y`, `z`, `level_db`, `dbfs` and `out_dbfs` of a position and a master are the Tap's wire names
 * (stage.ts); the keys handed to `drawColumn` are the venue kit's (src/modules/venue/meter-column.ts).
 */

import { demoOn, demoDecibels, demoOutputDecibels, vuOf, drawColumn, litMask } from '../../../../src/modules/venue/meter-column';
import { glowBox, textPicture, written, type TextBox } from '../../../../src/modules/venue/glow-pics';
import { stage, positionName, tall, decibelsOf, formatDecibels, type Position, type Format } from './stage';

// The set, in metres: half its width, its depth, the riser (upstage of RISER_START, RISER_HEIGHT high), the tallest
// column, the radius of a column, the camera height, the camera distance and the backdrop height.
const HALF_WIDTH = 5, DEPTH = 6, RISER_START = 0.7, RISER_HEIGHT = 0.45, TALLEST_COLUMN = 2.4, COLUMN_RADIUS = 0.3;
const CAMERA_HEIGHT = 4.2, CAMERA_DISTANCE = 5.5, BACKDROP_HEIGHT = 3.4;
/** The speakers of each format: name, place across, depth (as the positions) and the channel of the mix. */
const SPEAKERS: Record<Format, [string, number, number, number][]> = {
  '2.0': [['L', -1, 1, 0], ['R', 1, 1, 1]],
  '4.0': [['L', -1, 1, 0], ['R', 1, 1, 1], ['Ls', -1.12, -0.12, 2], ['Rs', 1.12, -0.12, 3]],
  '5.1': [['L', -1, 1, 0], ['R', 1, 1, 1], ['C', 0, 1, 2], ['Ls', -1.12, -0.12, 4], ['Rs', 1.12, -0.12, 5]],
};
/** The level over which a position is live (green), in decibels relative to full scale. */
const LIVE_DECIBELS = -50;

/** A point in the set, in metres: [across, up, depth]. */
type SetPoint = [number, number, number];
/** The theme colours of the set. */
interface StageColours { screen: string; floor: string; board: string; edge: string; drop: string; ink: string; legend: string; live: string; pick: string; off: string; speaker: string }
/** Where a column is on the screen: its position's number, the base, the top, the radius and the pixels for each metre. */
interface Hit { positionNumber: number; baseHorizontal: number; baseVertical: number; topHorizontal: number; topVertical: number; radiusHorizontal: number; radiusVertical: number; pixelsPerMetre: number }

/** Gives the height of the floor under a position: on the riser or not. */
const floorHeight = (position: Position) => (position.y >= RISER_START ? RISER_HEIGHT : 0);
/** PICK: how far a column goes up (+1) or down (−1) from its mark, in metres. */
const PICK_RANGE = 1.2;
/** Gives the point in the set of a position's mark. */
const markPoint = (position: Position): SetPoint => [position.x * HALF_WIDTH, floorHeight(position), position.y * DEPTH];
/** Gives the loudest channel of a list of levels in decibels relative to full scale (−120 when empty). */
const loudest = (levels: number[]) => (levels.length ? Math.max(...levels) : -120);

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
  private context: CanvasRenderingContext2D;
  /** The fit of the view: pixels for each unit of the projection, the offset of its origin, the device pixel ratio. */
  private scale = 1; private offsetHorizontal = 0; private offsetVertical = 0; private pixelRatio = 1;
  private hits: Hit[] = [];
  private drag: { positionNumber: number; mode: 'move' | 'lift' | 'pull'; startHorizontal: number; startVertical: number; startValue: number; moved: boolean; sent: number } | null = null;
  /**
   * The size of the canvas from its last ResizeObserver call, and its colours as last read (for each theme). Why: the
   * GPU (Graphics Processing Unit) audit 3.8 (XTM.WBSps.ca#115): a clientWidth and a getComputedStyle in each frame made
   * the browser restyle in each frame (as the venue set of the XTM (Ward-Beck XTM console), number 70).
   */
  private size: [number, number] = [0, 0];
  private colours: { signature: string; palette: StageColours } | null = null;
  /**
   * The backdrop, the floor and the riser as last drawn, and their key (size, device pixel ratio, theme). Why: #115:
   * they are the same in each frame; each frame copies them and draws the speakers and the positions over them (as the
   * venue set, XTM number 97).
   */
  private floor: { key: string; canvas: HTMLCanvasElement } | null = null;
  /**
   * What the last drawn frame showed (everything that changes a pixel). Why: #115: a frame that would draw the same
   * picture again is skipped; the canvas keeps the last one.
   */
  private shown = '';

  /** Connects the pointer and wheel events of the canvas. `onPick` is called when the pick changes. */
  constructor(private canvas: HTMLCanvasElement, private onPick: (positionNumber: number) => void) {
    this.context = canvas.getContext('2d')!;
    new ResizeObserver(([entry]) => { this.size = [entry!.contentRect.width, entry!.contentRect.height]; }).observe(canvas);
    canvas.addEventListener('pointerdown', (event) => this.down(event));
    canvas.addEventListener('pointermove', (event) => this.move(event));
    canvas.addEventListener('pointerup', (event) => this.up(event));
    canvas.addEventListener('pointercancel', (event) => this.up(event));
    canvas.addEventListener('wheel', (event) => this.wheel(event), { passive: false });
  }

  // ── Projection: the view from the house, fitted to the screen ───────────────────────────────────────────────────
  /** Projects a point to the screen before the fit. */
  private raw([across, up, depth]: SetPoint): [number, number] {
    const distance = depth + CAMERA_DISTANCE;
    return [across / distance, (CAMERA_HEIGHT - up) / distance];
  }
  /** Projects a point to the screen in pixels. */
  private project(point: SetPoint): [number, number] {
    const [horizontal, vertical] = this.raw(point);
    return [this.offsetHorizontal + horizontal * this.scale, this.offsetVertical + vertical * this.scale];
  }
  /** Gives the pixels for each metre at `depth`. */
  private pixelsPerMetre(depth: number): number { return this.scale / (depth + CAMERA_DISTANCE); }

  /** Fits the view to a canvas of `width` × `height`. Why: the whole set must show at each size of the module. */
  private fit(width: number, height: number): void {
    // These must show: the surrounds (on each side, downstage), the top of the backdrop, the lip of the apron.
    const mustShow: SetPoint[] = [
      [-HALF_WIDTH * 1.12 - 0.4, 0.8, -0.72], [HALF_WIDTH * 1.12 + 0.4, 0.8, -0.72],
      [-HALF_WIDTH, BACKDROP_HEIGHT, DEPTH], [HALF_WIDTH, BACKDROP_HEIGHT, DEPTH], [0, -0.4, 0],
    ];
    const projected = mustShow.map((point) => this.raw(point));
    const [left, right] = [Math.min(...projected.map((point) => point[0])), Math.max(...projected.map((point) => point[0]))];
    const [top, bottom] = [Math.min(...projected.map((point) => point[1])), Math.max(...projected.map((point) => point[1]))];
    const margin = 0.04;
    this.scale = Math.min((width * (1 - 2 * margin)) / (right - left), (height * (1 - 2 * margin)) / (bottom - top));
    this.offsetHorizontal = width / 2 - ((left + right) / 2) * this.scale;
    this.offsetVertical = height * margin - top * this.scale + (height * (1 - 2 * margin) - (bottom - top) * this.scale) / 2;
  }

  /**
   * Gives where a screen point lands on the floor at `height`: across −1 … 1, depth 0 … 1. Why: a drag moves a
   * column.
   */
  private floorAt(screenHorizontal: number, screenVertical: number, height: number): [number, number] {
    const horizontal = (screenHorizontal - this.offsetHorizontal) / this.scale, vertical = (screenVertical - this.offsetVertical) / this.scale;
    const distance = vertical > 1e-4 ? (CAMERA_HEIGHT - height) / vertical : 1e4;
    const across = horizontal * distance, depth = distance - CAMERA_DISTANCE;
    return [Math.max(-1, Math.min(1, across / HALF_WIDTH)), Math.max(0, Math.min(1, depth / DEPTH))];
  }

  /**
   * Reads the theme colours from the CSS (Cascading Style Sheets) of the canvas. Why: draw reads them again only when
   * the theme changes.
   */
  private readColours(): StageColours {
    const style = getComputedStyle(this.canvas);
    const colour = (name: string, fallback: string) => style.getPropertyValue(name).trim() || fallback;
    return {
      screen: colour('--stage-screen', '#050608'), floor: colour('--stage-floor', '#3b2a1d'), board: colour('--stage-board', 'rgba(0,0,0,0.35)'),
      edge: colour('--stage-edge', '#1b130c'), drop: colour('--stage-drop', '#20120f'), ink: colour('--stage-ink', 'rgba(236,230,214,0.9)'),
      legend: colour('--wbs-legend', '#ea580c'), live: colour('--stage-live', '#22c55e'), pick: colour('--stage-pick', '#facc15'),
      off: colour('--stage-off', '#6b7280'), speaker: colour('--stage-speaker', '#16181b'),
    };
  }

  /** Draws the backdrop, the floor and the riser on `context`. Why: draw keeps them in a canvas and copies it (#115). */
  private drawFloor(context: CanvasRenderingContext2D, width: number, height: number, pixelRatio: number, palette: StageColours): void {
    context.fillStyle = palette.screen; context.fillRect(0, 0, width, height);
    const polygon = (points: SetPoint[], fill: string, stroke?: string) => {
      context.beginPath();
      points.forEach((point, index) => {
        const [screenHorizontal, screenVertical] = this.project(point);
        if (index) context.lineTo(screenHorizontal, screenVertical); else context.moveTo(screenHorizontal, screenVertical);
      });
      context.closePath();
      context.fillStyle = fill; context.fill(); if (stroke) { context.strokeStyle = stroke; context.lineWidth = pixelRatio; context.stroke(); }
    };
    // The backdrop, lit from below.
    const [, backdropTop] = this.project([0, BACKDROP_HEIGHT, DEPTH]), [, backdropBottom] = this.project([0, 0, DEPTH]);
    const gradient = context.createLinearGradient(0, backdropTop, 0, backdropBottom);
    gradient.addColorStop(0, palette.screen); gradient.addColorStop(1, palette.drop);
    polygon([[-HALF_WIDTH, 0, DEPTH], [HALF_WIDTH, 0, DEPTH], [HALF_WIDTH, BACKDROP_HEIGHT, DEPTH], [-HALF_WIDTH, BACKDROP_HEIGHT, DEPTH]], gradient as unknown as string);
    // The floor, with its boards up and down the stage, and the lip of the apron at the front.
    polygon([[-HALF_WIDTH, 0, 0], [HALF_WIDTH, 0, 0], [HALF_WIDTH, 0, DEPTH], [-HALF_WIDTH, 0, DEPTH]], palette.floor);
    context.strokeStyle = palette.board; context.lineWidth = pixelRatio;
    context.beginPath();
    for (let across = -HALF_WIDTH; across <= HALF_WIDTH + 1e-6; across += 0.5) {
      const near = this.project([across, 0, 0]), far = this.project([across, 0, DEPTH]);
      context.moveTo(near[0], near[1]); context.lineTo(far[0], far[1]);
    }
    context.stroke();
    polygon([[-HALF_WIDTH, 0, 0], [HALF_WIDTH, 0, 0], [HALF_WIDTH, -0.4, 0], [-HALF_WIDTH, -0.4, 0]], palette.edge);
    // The riser across the back: its face, then its top.
    const riserDepth = DEPTH * RISER_START;
    polygon([[-HALF_WIDTH, 0, riserDepth], [HALF_WIDTH, 0, riserDepth], [HALF_WIDTH, RISER_HEIGHT, riserDepth], [-HALF_WIDTH, RISER_HEIGHT, riserDepth]], palette.edge);
    polygon([[-HALF_WIDTH, RISER_HEIGHT, riserDepth], [HALF_WIDTH, RISER_HEIGHT, riserDepth], [HALF_WIDTH, RISER_HEIGHT, DEPTH], [-HALF_WIDTH, RISER_HEIGHT, DEPTH]], palette.floor, palette.board);
    // The marks of the pan: the centre line, faint.
    context.setLineDash([4 * pixelRatio, 6 * pixelRatio]); context.strokeStyle = palette.board;
    context.beginPath();
    {
      const apronFront = this.project([0, 0, 0]), riserFoot = this.project([0, 0, riserDepth]);
      const riserEdge = this.project([0, RISER_HEIGHT, riserDepth]), backdropFoot = this.project([0, RISER_HEIGHT, DEPTH]);
      context.moveTo(apronFront[0], apronFront[1]); context.lineTo(riserFoot[0], riserFoot[1]);
      context.moveTo(riserEdge[0], riserEdge[1]); context.lineTo(backdropFoot[0], backdropFoot[1]);
    }
    context.stroke(); context.setLineDash([]);
  }

  // ── Drawing ────────────────────────────────────────────────────────────────────────────────────────────────────
  /** Draws the set: the backdrop, the floor, the riser, the speakers and the positions. Why: index.ts calls it on each frame. */
  draw(): void {
    const canvas = this.canvas, pixelRatio = (this.pixelRatio = window.devicePixelRatio || 1);
    const width = Math.round(this.size[0] * pixelRatio), height = Math.round(this.size[1] * pixelRatio);
    if (!width || !height) return;
    const resized = canvas.width !== width || canvas.height !== height;
    if (resized) { canvas.width = width; canvas.height = height; }
    const context = this.context;
    const themeSignature = `${document.body.className}|${document.documentElement.className}`;
    if (this.colours?.signature !== themeSignature) this.colours = { signature: themeSignature, palette: this.readColours() };
    const palette = this.colours.palette;
    context.setTransform(1, 0, 0, 1, 0, 0);
    this.fit(width, height);
    const state = stage.state;
    // The backdrop, the floor and the riser: drawn again only when the size, the device pixel ratio or the theme changes.
    const key = `${width}|${height}|${pixelRatio}|${themeSignature}`;
    if (this.floor?.key !== key) {
      const floorCanvas = this.floor?.canvas ?? document.createElement('canvas');
      floorCanvas.width = width; floorCanvas.height = height; // Also clears it.
      this.drawFloor(floorCanvas.getContext('2d')!, width, height, pixelRatio, palette);
      this.floor = { key, canvas: floorCanvas };
    }
    // Each part of the frame: what it shows (`said`) and how it is drawn (`operations`). Nothing is drawn before the end.
    const said: (string | number | boolean)[] = [key, this.master];
    const operations: (() => void)[] = [];

    // The speakers of the format. Their channel of the mix lights them.
    const font = (pixels: number, weight = 800) => `${weight} ${Math.max(9 * pixelRatio, pixels).toFixed(0)}px 'Helvetica Neue', Helvetica, Arial, sans-serif`;
    const shownMaster = stage.master(this.master);
    for (const [name, speakerAcross, speakerDepth, channel] of SPEAKERS[shownMaster.format] ?? SPEAKERS['2.0']) {
      const depth = speakerDepth * DEPTH, across = speakerAcross * HALF_WIDTH, up = speakerDepth > 0.5 ? BACKDROP_HEIGHT * 0.72 : 1.3;
      const scale = this.pixelsPerMetre(depth), [screenHorizontal, screenVertical] = this.project([across, up, depth]), boxWidth = 0.7 * scale, boxHeight = 1.0 * scale;
      const level = demoOn() ? demoOutputDecibels(channel) : stage.online ? shownMaster.out_dbfs[channel] ?? -120 : -120, glow = Math.max(0, Math.min(1, (level + 50) / 50));
      // The glow shows only as its whole-pixel blur (glowBox), so a frame with the same blur is the same picture.
      said.push(name, screenHorizontal, screenVertical, boxWidth, boxHeight, Math.round(glow * 18 * pixelRatio), glow > 0);
      operations.push(() => {
        // Its glow is a picture (XTM src/modules/venue/glow-pics.ts, #115), not a shadowBlur in each frame.
        glowBox(context, screenHorizontal - boxWidth / 2, screenVertical - boxHeight / 2, boxWidth, boxHeight, glow * 18 * pixelRatio, palette.live, palette.speaker, glow > 0 ? palette.live : palette.off, 1.5 * pixelRatio);
        context.beginPath(); context.arc(screenHorizontal, screenVertical + boxHeight * 0.12, boxWidth * 0.3, 0, Math.PI * 2); context.stroke();
        textPicture(context, name, screenHorizontal, screenVertical - boxHeight / 2 - 2 * pixelRatio, font(boxWidth * 0.42), palette.ink, 'bottom');
      });
    }

    // The positions, from far to near, so that the near ones stand in front.
    const order = [...state.positions].sort((first, second) => second.y - first.y || first.x - second.x);
    this.hits = [];
    for (const position of order) {
      const [across, floorUp, depth] = markPoint(position), scale = this.pixelsPerMetre(depth);
      const columnHeight = tall(position.level_db) * TALLEST_COLUMN, baseUp = floorUp + (position.z ?? 0) * PICK_RANGE;
      const [markHorizontal, markVertical] = this.project([across, floorUp, depth]), [baseHorizontal, baseVertical] = this.project([across, baseUp, depth]);
      const [topHorizontal, topVertical] = this.project([across, baseUp + columnHeight, depth]);
      const radiusHorizontal = COLUMN_RADIUS * scale, radiusVertical = radiusHorizontal * Math.max(0.25, Math.min(0.6, (CAMERA_HEIGHT - baseUp) / (depth + CAMERA_DISTANCE)));
      this.hits.push({ positionNumber: position.n, baseHorizontal, baseVertical, topHorizontal, topVertical, radiusHorizontal, radiusVertical, pixelsPerMetre: scale });
      // DEMO (XTM src/modules/venue/meter-column.ts): a pretend event on each position.
      const demo = demoOn(), hasSource = !!position.flow || demo, signal = demo ? demoDecibels(position.n) : loudest(position.dbfs);
      const live = (demo || (stage.online && !!position.flow)) && position.on && signal > LIVE_DECIBELS && position.level_db > -60;
      const body = !hasSource ? '' : !position.on ? palette.off : live ? palette.live : palette.legend;
      const picked = position.n === this.picked, column = hasSource && columnHeight > 0;
      // The ballistics move in each frame, drawn or not; the column shows only its lit rings.
      const { vu: volumeUnits, peak: heldPeak } = column
        ? vuOf(`stage.${position.n}`, (demo || stage.online) && position.on ? signal : -120)
        : { vu: -60, peak: -60 };
      const label = hasSource ? positionName(position) : String(position.n);
      said.push(position.n, markHorizontal, markVertical, baseHorizontal, baseVertical, topHorizontal, topVertical, radiusHorizontal, radiusVertical, picked, body, column, column ? litMask(volumeUnits, heldPeak) : 0, label);
      operations.push(() => {
        // The mark on the floor: its shadow and its ring.
        context.beginPath(); context.ellipse(markHorizontal, markVertical, radiusHorizontal * 1.35, radiusVertical * 1.35, 0, 0, Math.PI * 2);
        context.fillStyle = 'rgba(0,0,0,0.45)'; context.fill();
        context.lineWidth = (picked ? 2.5 : 1.2) * pixelRatio; context.strokeStyle = picked ? palette.pick : body || palette.off; context.stroke();
        // Pulled up or down: a dashed plumb line from the mark to the column.
        if (Math.abs(baseVertical - markVertical) > 1) {
          context.save(); context.setLineDash([3 * pixelRatio, 3 * pixelRatio]); context.lineWidth = 1 * pixelRatio;
          context.beginPath(); context.moveTo(markHorizontal, markVertical); context.lineTo(baseHorizontal, baseVertical); context.stroke(); context.restore();
        }
        // The column is a floating AMS-81, as tall as its level, lit by what it plays.
        if (column) {
          drawColumn({
            context: context, pixelRatio: pixelRatio, footHorizontal: baseHorizontal, footVertical: baseVertical, topHorizontal: topHorizontal, topVertical: topVertical, radiusAcross: radiusHorizontal, ringDepth: radiusVertical,
            vu: volumeUnits, peak: heldPeak, off: palette.off, cap: picked ? palette.pick : body,
          });
        }
        // Its name over its top (yellow: the user's label). The number on the mark while it has no source.
        textPicture(context, label, topHorizontal, (column ? topVertical - radiusVertical : baseVertical - radiusVertical) - 3 * pixelRatio, font(radiusHorizontal * 0.85), picked ? palette.pick : hasSource ? palette.ink : palette.off, 'bottom');
      });
    }
    if (this.drag?.mode === 'lift' || this.drag?.mode === 'pull') {
      const dragged = this.drag.positionNumber;
      const hit = this.hits.find((candidate) => candidate.positionNumber === dragged), position = stage.position(dragged), pick = position.z ?? 0;
      const text = this.drag.mode === 'lift' ? formatDecibels(position.level_db) : `PICK ${pick > 0 ? '+' : ''}${Math.round(pick * 100)}`;
      if (hit) {
        said.push(text, hit.baseHorizontal, hit.baseVertical, hit.radiusHorizontal);
        operations.push(() => textPicture(context, text, hit.baseHorizontal, hit.baseVertical + hit.radiusVertical + 3 * pixelRatio, font(hit.radiusHorizontal * 0.8), palette.pick, 'top'));
      }
    }

    // The same picture as the last frame: nothing is drawn (#115). A resize clears the canvas, and its key is in `said`.
    const now = said.join('|');
    if (now === this.shown && !resized) return;
    this.shown = now;
    context.save(); context.globalCompositeOperation = 'copy'; context.drawImage(this.floor.canvas, 0, 0); context.restore();
    // What the set says and where, for Placements.WBSps.ca/tools/check-set-labels.mjs.
    (canvas as HTMLCanvasElement & { xtmTexts?: TextBox[] }).xtmTexts = written(() => { for (const operation of operations) operation(); });
  }

  // ── Events ─────────────────────────────────────────────────────────────────────────────────────────────────────
  /** Gives the canvas pixel of a pointer event. */
  private at(event: PointerEvent | WheelEvent): [number, number] {
    const bounds = this.canvas.getBoundingClientRect();
    return [((event.clientX - bounds.left) / bounds.width) * this.canvas.width, ((event.clientY - bounds.top) / bounds.height) * this.canvas.height];
  }

  /**
   * Gives the position under a point, the nearest first: its top (mode lift: the level) or its body or mark (mode
   * move: the pan). Why: the drag and the wheel find their column.
   */
  private hitAt(canvasHorizontal: number, canvasVertical: number): { positionNumber: number; mode: 'move' | 'lift' } | null {
    // A finger gets a wider target than the mouse (touch audit, 2026-12-12).
    const near = [...this.hits].reverse(), pad = (this.touch ? 14 : 4) * this.pixelRatio;
    for (const hit of near) {
      const onTop = Math.hypot((canvasHorizontal - hit.topHorizontal) / (hit.radiusHorizontal + pad), (canvasVertical - hit.topVertical) / (hit.radiusVertical + pad)) <= 1.25;
      if (onTop && stage.position(hit.positionNumber).flow) return { positionNumber: hit.positionNumber, mode: 'lift' };
    }
    for (const hit of near) {
      const inBody = Math.abs(canvasHorizontal - hit.baseHorizontal) <= hit.radiusHorizontal + pad && canvasVertical >= hit.topVertical && canvasVertical <= hit.baseVertical + hit.radiusVertical;
      const onMark = Math.hypot((canvasHorizontal - hit.baseHorizontal) / (hit.radiusHorizontal * 1.35 + pad), (canvasVertical - hit.baseVertical) / (hit.radiusVertical * 1.35 + pad)) <= 1;
      if (inBody || onMark) return { positionNumber: hit.positionNumber, mode: 'move' };
    }
    return null;
  }

  /** Starts a drag on a column (Shift: PICK) and picks it. */
  private down(event: PointerEvent): void {
    this.touch = event.pointerType === 'touch';
    const [canvasHorizontal, canvasVertical] = this.at(event), hit = this.hitAt(canvasHorizontal, canvasVertical);
    if (!hit) return;
    event.preventDefault();
    this.canvas.setPointerCapture(event.pointerId);
    const pull = event.shiftKey && hit.mode === 'move';
    const startValue = pull ? stage.position(hit.positionNumber).z ?? 0 : tall(stage.position(hit.positionNumber).level_db);
    this.drag = { positionNumber: hit.positionNumber, mode: pull ? 'pull' : hit.mode, startHorizontal: canvasHorizontal, startVertical: canvasVertical, startValue, moved: false, sent: 0 };
    stage.held = hit.positionNumber;
    this.pick(hit.positionNumber);
  }

  /** Moves the dragged column (at most one POST each 40 milliseconds). Without a drag, it sets the cursor. */
  private move(event: PointerEvent): void {
    const [canvasHorizontal, canvasVertical] = this.at(event);
    if (!this.drag) {
      const hit = this.hitAt(canvasHorizontal, canvasVertical);
      this.canvas.style.cursor = !hit ? 'default' : hit.mode === 'lift' || event.shiftKey ? 'ns-resize' : 'grab';
      return;
    }
    const drag = this.drag, position = stage.position(drag.positionNumber);
    if (!drag.moved && Math.hypot(canvasHorizontal - drag.startHorizontal, canvasVertical - drag.startVertical) < 3 * this.pixelRatio) return;
    drag.moved = true;
    if (!stage.online) return;
    if (drag.mode === 'lift') {
      const hit = this.hits.find((candidate) => candidate.positionNumber === drag.positionNumber)!;
      position.level_db = decibelsOf(drag.startValue + (drag.startVertical - canvasVertical) / (hit.pixelsPerMetre * TALLEST_COLUMN));
    } else if (drag.mode === 'pull') {
      const hit = this.hits.find((candidate) => candidate.positionNumber === drag.positionNumber)!;
      position.z = Math.round(Math.max(-1, Math.min(1, drag.startValue + (drag.startVertical - canvasVertical) / (hit.pixelsPerMetre * PICK_RANGE))) * 100) / 100;
    } else {
      [position.x, position.y] = this.floorAt(canvasHorizontal, canvasVertical, floorHeight(position));
    }
    stage.stamp++;
    const now = performance.now();
    if (now - drag.sent > 40) { drag.sent = now; this.send(drag.positionNumber, drag.mode); }
  }

  /** Sends the value that the drag mode changes. */
  private send(positionNumber: number, mode: 'move' | 'lift' | 'pull'): void {
    const position = stage.position(positionNumber);
    stage.setPosition(positionNumber, mode === 'lift' ? { level_db: position.level_db } : mode === 'pull' ? { z: position.z ?? 0 } : { x: +position.x.toFixed(3), y: +position.y.toFixed(3) });
  }

  /** Ends a drag and sends the last value. Why: the last value must reach the Tap. */
  private up(event: PointerEvent): void {
    const drag = this.drag;
    if (!drag) return;
    this.drag = null;
    stage.held = 0;
    try { this.canvas.releasePointerCapture(event.pointerId); } catch {}
    if (drag.moved) this.send(drag.positionNumber, drag.mode);
  }

  /** Changes the level by 1 decibel for each wheel step (Shift: PICK by 0.1). */
  private wheel(event: WheelEvent): void {
    const [canvasHorizontal, canvasVertical] = this.at(event), hit = this.hitAt(canvasHorizontal, canvasVertical);
    if (!hit || !stage.online || !stage.position(hit.positionNumber).flow) return;
    event.preventDefault();
    const position = stage.position(hit.positionNumber);
    if (event.shiftKey) {
      const step = (event.deltaY || event.deltaX) < 0 ? 0.1 : -0.1;
      stage.setPosition(hit.positionNumber, { z: Math.round(Math.max(-1, Math.min(1, (position.z ?? 0) + step)) * 10) / 10 });
      this.pick(hit.positionNumber);
      return;
    }
    stage.setPosition(hit.positionNumber, { level_db: Math.max(-60, Math.min(10, position.level_db + (event.deltaY < 0 ? 1 : -1))) });
    this.pick(hit.positionNumber);
  }

  /** Picks the position numbered `positionNumber` and tells index.ts. Why: the M456B shows the picked position. */
  pick(positionNumber: number): void {
    if (this.picked === positionNumber) return;
    this.picked = positionNumber;
    this.onPick(positionNumber);
  }
}
