/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The Tap client of the STAGE. The Tap does the mixing (SUB MODULE - ENGINE.PLACE.WBSps.ca/rust/stage, /api/stage; API (Application
 * Programming Interface)).
 *
 * - Sixteen positions on the set, each a receiver. Where a position stands is its pan (x across −1 … 1, y depth 0
 *   downstage … 1 upstage). How tall it stands is its level (−60 off … +10 decibels).
 * - Three M477 masters. Each is its own mix of the stage (wbs-stage-mix, -2, -3), 2.0 / 4.0 / 5.1.
 * - The client polls 10 times a second while the stage shows. A change shows at once and goes to the Tap. The next
 *   poll gives the Tap's state. Without the Tap, the set stays (dim) and nothing moves.
 *
 * Why a separate file: the state and the API calls are a different job from the drawing. index.ts, faces.ts and
 * set.ts use it.
 */

import { onState } from '../../../../src/state/statebase';
import { refill } from '../../../../src/modules/masking-tape';
import { ShownTimer } from '../../../../src/modules/visible-loop';
import { inputOf, setInput, shareInputs } from '../../../../src/modules/venue/inputs';
import { tapBase } from '../../../../src/core/tap-base';

/** The Tap's address. */
const DAEMON = tapBase();

/** One position, as GET /api/stage gives it. */
export interface Position { n: number; flow: string; label: string; x: number; y: number; /** PICK: −1 down … +1 up. */ z?: number; level_db: number; on: boolean; dbfs: number[] }
/** The format of an M477 master. */
export type Format = '2.0' | '4.0' | '5.1';
/** One M477 master, as GET /api/stage gives it. */
export interface Master { n: number; format: Format; master_db: number; channels: number; out_flow: string; out_label: string; out_dbfs: number[] }
/** The state of the stage that the face keeps. */
export interface StageState { positions: Position[]; masters: Master[]; error: string }

/** The number of positions. Why: the same as the Tap's POSITIONS. */
export const POSITIONS = 16;
/** The range of a level, in decibels. Why: the same as the Tap's LEVEL_RANGE. */
export const LEVEL: [number, number] = [-60, 10];
/** The formats of an M477. Why: the FORMAT keys. */
export const FORMATS: Format[] = ['2.0', '4.0', '5.1'];
/** The number of M477 masters. Why: the same as the Tap's MASTERS. */
export const MASTERS = 3;
/** The stage's own mixes. Why: a position must not take them (a loop). */
export const STAGE_MIXES = ['wbs-stage-mix', 'wbs-stage-mix-2', 'wbs-stage-mix-3'];
/** The default format of each master, as in the Tap. */
const DEFAULT_FORMATS: Format[] = ['2.0', '5.1', '4.0'];
/** Makes master `masterIndex` (0-based) before the Tap answers. Why: the face draws before the first poll. */
const freshMaster = (masterIndex: number): Master => ({ n: masterIndex + 1, format: DEFAULT_FORMATS[masterIndex] ?? '2.0', master_db: 0, channels: 2, out_flow: STAGE_MIXES[masterIndex], out_label: '', out_dbfs: [] });

/**
 * Gives the home mark of position `positionIndex` (0-based), as the Tap's home(): four on the riser upstage, six mid-stage, six
 * downstage.
 *
 * Why: the set shows the positions on their marks before the Tap answers.
 */
export function home(positionIndex: number): [number, number] {
  const rows: [number, number[]][] = [[0.85, [-0.6, -0.2, 0.2, 0.6]], [0.55, [-0.75, -0.45, -0.15, 0.15, 0.45, 0.75]], [0.25, [-0.75, -0.45, -0.15, 0.15, 0.45, 0.75]]];
  let indexInRow = positionIndex;
  for (const [depth, acrossMarks] of rows) { if (indexInRow < acrossMarks.length) return [acrossMarks[indexInRow], depth]; indexInRow -= acrossMarks.length; }
  return [0, 0.5];
}

/** Makes position `positionIndex` (0-based) on its mark before the Tap answers. Why: the face draws before the first poll. */
const freshPosition = (positionIndex: number): Position => { const [across, depth] = home(positionIndex); return { n: positionIndex + 1, flow: inputOf(positionIndex + 1) ?? '', label: '', x: across, y: depth, level_db: 0, on: true, dbfs: [] }; };

/** The client of /api/stage: the state, the poll and the POSTs. Why: one client for all parts of the face. */
class StageClient {
  state: StageState = { positions: Array.from({ length: POSITIONS }, (_, positionIndex) => freshPosition(positionIndex)), masters: Array.from({ length: MASTERS }, (_, masterIndex) => freshMaster(masterIndex)), error: '' };
  online = false;
  /** Incremented on each reply from the Tap and on each change made here. Why: the paint draws only on a change. */
  stamp = 0;
  private listeners = new Set<() => void>();
  private shape = '';
  private timer = new ShownTimer(100, () => void this.poll());
  private busy = false;
  /** The position that the user drags (0: none). Its local value wins over the poll until the user lets go. */
  held = 0;
  /** The inputs sent to the Tap. Why: all placement maps share one set of inputs (src/modules/venue/inputs.ts). */
  private sent = new Map<number, string>();

  /** Adds a listener for a change of shape. Why: index.ts draws the modules again. */
  onChange(listener: () => void): void { this.listeners.add(listener); }
  /** Calls each listener. */
  private emit(): void { this.listeners.forEach((listener) => listener()); }
  /** Polls while `element` shows. Why: a hidden rack must not load the Tap ("lazy off screen"). */
  watch(element: Element): () => void { return this.timer.watch(element); }

  /** Gives position `positionNumber` (1-based). Why: a missing position gives a new one, so callers need no check. */
  position(positionNumber: number): Position { return this.state.positions[positionNumber - 1] ?? freshPosition(positionNumber - 1); }
  /** Gives master `masterNumber` (1-based). Why: a missing master gives a new one, so callers need no check. */
  master(masterNumber: number): Master { return this.state.masters[masterNumber - 1] ?? freshMaster(masterNumber - 1); }

  /**
   * Reads GET /api/stage. It keeps the local value of a dragged position and shares the inputs.
   *
   * Why: the face shows the Tap's state. Only a change of shape (not of place or meters) calls the listeners.
   */
  private async poll(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const reply = await (await fetch(`${DAEMON}/api/stage`, { cache: 'no-store' })).json();
      const keep = this.held ? this.position(this.held) : null;
      this.state = { positions: (reply.positions ?? []).length ? reply.positions : this.state.positions, masters: (reply.masters ?? []).length ? reply.masters : this.state.masters, error: reply.error ?? '' };
      if (keep) this.state.positions[keep.n - 1] = { ...this.state.positions[keep.n - 1], x: keep.x, y: keep.y, z: keep.z, level_db: keep.level_db };
      shareInputs(this.state.positions, this.sent, (positionNumber, flow) => this.send({ n: positionNumber, flow }));
      this.online = true;
      this.stamp++;
    } catch {
      if (this.online) { this.online = false; this.stamp++; this.shape = ''; this.emit(); }
      else if (!this.shape) { this.shape = 'off'; this.emit(); }
      return;
    } finally {
      this.busy = false;
    }
    // Draw the modules again only when something other than the places and the meters changed. The set draws on
    // each frame.
    const shape = JSON.stringify([this.state.positions.map((position) => [position.flow, position.label, position.on]), this.state.masters.map((master) => master.format), this.state.error]);
    if (shape !== this.shape) { this.shape = shape; this.emit(); }
  }

  /** Changes a position ({x, y, level_db, on, flow}): it shows the change at once and sends it. Why: no wait for the poll. */
  setPosition(positionNumber: number, body: Partial<Position>): void {
    if (body.flow !== undefined) setInput(positionNumber, body.flow);
    if (!this.online) return;
    Object.assign(this.state.positions[positionNumber - 1], body);
    this.stamp++;
    this.send({ n: positionNumber, ...body });
  }

  /** Changes a master ({format, master_db}): it shows the change at once and sends it. Why: no wait for the poll. */
  setMix(master: number, body: { format?: Format; master_db?: number }): void {
    if (!this.online) return;
    Object.assign(this.master(master), body);
    this.stamp++;
    this.send({ master, ...body });
    if (body.format) { this.shape = ''; this.emit(); }
  }

  /** Sends a POST (the HTTP (HyperText Transfer Protocol) method) /api/stage. It ignores errors. Why: the next poll shows the real state. */
  private send(body: Record<string, unknown>): void {
    void fetch(`${DAEMON}/api/stage`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }).catch(() => {});
  }
}

/** The one client of the stage. Why: all files of the face share it. */
export const stage = new StageClient();

/** The key of the position names in the statebase. */
const NAME_KEY = 'xtm.stage.names';
/**
 * The names of the positions: the user's, on yellow, eight letters (dot keyboard). This browser keeps them.
 *
 * Why: the user names what stands where. The statebase shares the names with the other pages.
 */
export const NAMES: Record<string, string> = (() => { try { return JSON.parse(localStorage.getItem(NAME_KEY) || '{}'); } catch { return {}; } })();
onState((stateKey) => stateKey === NAME_KEY, () => refill(NAMES, NAME_KEY));
/** Gives the name of a position: the user's, else the label of its source, else its number. Why: the set and the M456B. */
export const positionName = (position: Position): string => (NAMES[position.n] || position.label || `POS ${position.n}`).toUpperCase().slice(0, 8);
/** Sets (or clears) the name of position `positionNumber` and saves it. Why: the dot keyboard of the M456B. */
export const setPositionName = (positionNumber: number, name: string): void => {
  if (name) NAMES[positionNumber] = name; else delete NAMES[positionNumber];
  try { localStorage.setItem(NAME_KEY, JSON.stringify(NAMES)); } catch {}
};

/** Converts a level to a height 0 … 1: flat (OFF) … +10 decibels. Why: the set draws the columns by height. */
export const tall = (decibels: number): number => Math.max(0, Math.min(1, (decibels - LEVEL[0]) / (LEVEL[1] - LEVEL[0])));
/** Converts a height 0 … 1 to a level, in 0.5 decibel steps. Why: a drag of a column top sets the level. */
export const decibelsOf = (height: number): number => Math.round((LEVEL[0] + Math.max(0, Math.min(1, height)) * (LEVEL[1] - LEVEL[0])) * 2) / 2;
/** Formats a level: `OFF` or `+1.5 dB`. Why: the knobs and the set show levels in the same way. */
export const formatDecibels = (decibels: number): string => (decibels <= LEVEL[0] ? 'OFF' : `${decibels > 0 ? '+' : ''}${decibels.toFixed(1)} dB`);
