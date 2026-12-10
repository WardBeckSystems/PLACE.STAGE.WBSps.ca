/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The STAGE's client: the TAP does the mixing (PLACE.STAGE.WBSps.ca/rust/stage, /api/stage). Sixteen positions on the set, each a receiver;
 * where it stands its pan (x across −1 … 1, y depth 0 downstage … 1 upstage), how tall its level (−60 off … +10 dB);
 * three M477 masters, each its own mix of the stage (wbs-stage-mix, -2, -3), 2.0 / 4.0 / 5.1.
 *
 * Polled ten times a second while the stage shows; a change is shown at once and sent, the next poll has the TAP's
 * word. Without the TAP the set still stands (dim) and nothing moves.
 */

import { onState } from '../../src/state/statebase';
import { refill } from '../../src/modules/masking-tape';
import { ShownTimer } from '../../src/modules/visible-loop';
import { inputOf, setInput, shareInputs } from '../../src/modules/venue/inputs';

const DAEMON = 'http://localhost:8467';

export interface Pos { n: number; flow: string; label: string; x: number; y: number; /** PICK: −1 down … +1 up */ z?: number; level_db: number; on: boolean; dbfs: number[] }
export type Format = '2.0' | '4.0' | '5.1';
export interface Master { n: number; format: Format; master_db: number; channels: number; out_flow: string; out_label: string; out_dbfs: number[] }
export interface StageState { positions: Pos[]; masters: Master[]; error: string }

export const POSITIONS = 16;
export const LEVEL: [number, number] = [-60, 10];
export const FORMATS: Format[] = ['2.0', '4.0', '5.1'];
export const MASTERS = 3;
/** the stage's own mixes: a position may not take them */
export const OUTS = ['wbs-stage-mix', 'wbs-stage-mix-2', 'wbs-stage-mix-3'];
const FMT0: Format[] = ['2.0', '5.1', '4.0'];
const freshMaster = (m: number): Master => ({ n: m + 1, format: FMT0[m] ?? '2.0', master_db: 0, channels: 2, out_flow: OUTS[m], out_label: '', out_dbfs: [] });

/** The sixteen marks (the TAP's home()): four on the riser upstage, six mid-stage, six downstage. */
export function home(k: number): [number, number] {
  const rows: [number, number[]][] = [[0.85, [-0.6, -0.2, 0.2, 0.6]], [0.55, [-0.75, -0.45, -0.15, 0.15, 0.45, 0.75]], [0.25, [-0.75, -0.45, -0.15, 0.15, 0.45, 0.75]]];
  for (const [y, xs] of rows) { if (k < xs.length) return [xs[k], y]; k -= xs.length; }
  return [0, 0.5];
}

const freshPos = (k: number): Pos => { const [x, y] = home(k); return { n: k + 1, flow: inputOf(k + 1) ?? '', label: '', x, y, level_db: 0, on: true, dbfs: [] }; };

class StageClient {
  s: StageState = { positions: Array.from({ length: POSITIONS }, (_, k) => freshPos(k)), masters: Array.from({ length: MASTERS }, (_, m) => freshMaster(m)), error: '' };
  online = false;
  /** bumped on every word from the TAP and every change made here */
  stamp = 0;
  private listeners = new Set<() => void>();
  private shape = '';
  private timer = new ShownTimer(100, () => void this.poll());
  private busy = false;
  /** a position being dragged: its own word wins over the poll's until let go */
  held = 0;
  /** one set of inputs for every placement map: what was asked of the STAGE's mix (inputs.ts) */
  private sent = new Map<number, string>();

  onChange(cb: () => void): void { this.listeners.add(cb); }
  private emit(): void { this.listeners.forEach((cb) => cb()); }
  watch(el: Element): () => void { return this.timer.watch(el); }

  pos(n: number): Pos { return this.s.positions[n - 1] ?? freshPos(n - 1); }
  master(n: number): Master { return this.s.masters[n - 1] ?? freshMaster(n - 1); }

  private async poll(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const d = await (await fetch(`${DAEMON}/api/stage`, { cache: 'no-store' })).json();
      const keep = this.held ? this.pos(this.held) : null;
      this.s = { positions: (d.positions ?? []).length ? d.positions : this.s.positions, masters: (d.masters ?? []).length ? d.masters : this.s.masters, error: d.error ?? '' };
      if (keep) this.s.positions[keep.n - 1] = { ...this.s.positions[keep.n - 1], x: keep.x, y: keep.y, z: keep.z, level_db: keep.level_db };
      shareInputs(this.s.positions, this.sent, (n, flow) => this.send({ n, flow }));
      this.online = true;
      this.stamp++;
    } catch {
      if (this.online) { this.online = false; this.stamp++; this.shape = ''; this.emit(); }
      else if (!this.shape) { this.shape = 'off'; this.emit(); }
      return;
    } finally {
      this.busy = false;
    }
    // the modules drawn again when anything but where they stand and the meters changed (the set draws every frame)
    const shape = JSON.stringify([this.s.positions.map((p) => [p.flow, p.label, p.on]), this.s.masters.map((m) => m.format), this.s.error]);
    if (shape !== this.shape) { this.shape = shape; this.emit(); }
  }

  /** A position's change ({x, y, level_db, on, flow}); shown at once, sent. */
  setPos(n: number, body: Partial<Pos>): void {
    if (body.flow !== undefined) setInput(n, body.flow);
    if (!this.online) return;
    Object.assign(this.s.positions[n - 1], body);
    this.stamp++;
    this.send({ n, ...body });
  }

  /** A master's change ({format, master_db}). */
  setMix(master: number, body: { format?: Format; master_db?: number }): void {
    if (!this.online) return;
    Object.assign(this.master(master), body);
    this.stamp++;
    this.send({ master, ...body });
    if (body.format) { this.shape = ''; this.emit(); }
  }

  private send(body: Record<string, unknown>): void {
    void fetch(`${DAEMON}/api/stage`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }).catch(() => {});
  }
}

export const stage = new StageClient();

/** The positions' names: the user's, on yellow, eight letters (dot keyboard); kept in this browser. */
const NAME_KEY = 'xtm.stage.names';
export const NAMES: Record<string, string> = (() => { try { return JSON.parse(localStorage.getItem(NAME_KEY) || '{}'); } catch { return {}; } })();
onState((k) => k === NAME_KEY, () => refill(NAMES, NAME_KEY));
/** A position's name: the user's, else what it receives, else its number. */
export const posName = (p: Pos): string => (NAMES[p.n] || p.label || `POS ${p.n}`).toUpperCase().slice(0, 8);
export const setPosName = (n: number, v: string): void => {
  if (v) NAMES[n] = v; else delete NAMES[n];
  try { localStorage.setItem(NAME_KEY, JSON.stringify(NAMES)); } catch {}
};

/** 0 … 1 of the height a position may stand: flat (OFF) … +10 dB. */
export const tall = (db: number): number => Math.max(0, Math.min(1, (db - LEVEL[0]) / (LEVEL[1] - LEVEL[0])));
export const dbOf = (t: number): number => Math.round((LEVEL[0] + Math.max(0, Math.min(1, t)) * (LEVEL[1] - LEVEL[0])) * 2) / 2;
export const fmtDb = (v: number): string => (v <= LEVEL[0] ? 'OFF' : `${v > 0 ? '+' : ''}${v.toFixed(1)} dB`);
