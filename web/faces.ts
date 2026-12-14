/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The faces of the STAGE rack: ten modules in one rack.
 *
 * - M456 STAGE: eight modules wide. The set (set.ts) fills the face.
 * - M456B POSITION: the position picked on the set. Its yellow name, a red input selector (its source), BACK / NEXT,
 *   its LEVEL (how tall it stands), PAN / PUSH / PICK, a signal lamp and ON.
 * - M477 RETURN ×3: each is the mix of one speaker set (user, 2026-12-06: "needs 2 more M477"): FORMAT (2.0 / 4.0 /
 *   5.1), its VU and RETURN LEVEL. The set draws the speakers of the one touched last. It was MASTER, and is now the
 *   return from the PA (user, 2026-12-10: "this really isnt a master level... its actually a return... from the pa
 *   system", "the console creates the master").
 *
 * Why a separate file: the module markup is a different job from the events (index.ts) and the set (set.ts). Only
 * index.ts uses it.
 */

import { demoScrew } from '../../../../src/modules/venue/meter-column';
import { PPP, pushOfY } from '../../../../src/modules/venue/faces';
import type { Panel, PanelKnob } from '../../../../src/modules/insert-rack';
import { panelHtml, vuSize } from '../../../../src/modules/insert-rack';
import { racks } from '../../../../src/audio/engine/racks';
import { flowOptions } from '../../../../src/modules/flow-options';
import { stage, FORMATS, OUTS, LEVEL, fmtDb } from './stage';

/** The width of one module, in mm (8 HP). Why: the panels are drawn in mm. */
export const STRIP = 40.64;
/** Escapes text for HTML. Why: flow labels and errors go into innerHTML. */
export const esc = (v: unknown): string => String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));

/** Gives the LEVEL knob of the M456B: −60 (OFF) … +10 dB. Why: the panel and the drag use the same knob. */
export const levelKnob = (): PanelKnob => ({
  kind: 'knob', key: 'lv', label: 'LEVEL (how tall it stands)', at: [STRIP / 2, 66], d: 14, min: LEVEL[0], max: LEVEL[1], step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: fmtDb,
});
/** Gives the RETURN LEVEL knob of an M477: −60 (OFF) … +10 dB. Why: the panel and the drag use the same knob. */
export const masterKnob = (): PanelKnob => ({
  kind: 'knob', key: 'mlv', label: 'RETURN LEVEL', at: [STRIP / 2, 30], d: 12, min: LEVEL[0], max: LEVEL[1], step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: fmtDb,
});

const cx = STRIP / 2;
/** The panel of the M456B POSITION. */
const positionPanel: Panel = {
  w: STRIP, top: 128, bottom: 8, items: [
    { kind: 'html', key: 'name', at: [cx, 121], w: 38 },
    { kind: 'html', key: 'in', at: [cx, 110], w: 38 },
    { kind: 'push', key: 'prev', label: 'the position before', at: [cx - 9, 96], d: 7, colour: 'black' },
    { kind: 'text', at: [cx - 9, 89.5], s: 'BACK', size: 2.1 },
    { kind: 'push', key: 'next', label: 'the next position', at: [cx + 9, 96], d: 7, colour: 'black' },
    { kind: 'text', at: [cx + 9, 89.5], s: 'NEXT', size: 2.1 },
    { ...levelKnob(), at: [cx, 67] }, { kind: 'text', at: [cx, 52.5], s: 'LEVEL', size: 2.1 },
    // PAN / PUSH / PICK, the three knobs of the M470F (user, 2026-12-09: "this needs the pan push pull controls").
    // PICK was PULL (user, 2026-12-10). The M456B of the places has them too.
    PPP.pan, PPP.push, PPP.pull,
    { kind: 'text', at: [cx - 12, 35], s: 'PAN', size: 1.9 }, { kind: 'text', at: [cx, 35], s: 'PUSH', size: 1.9 }, { kind: 'text', at: [cx + 12, 35], s: 'PICK', size: 1.9 },
    { kind: 'led', label: 'the position has signal', at: [cx - 11, 24], colour: 'green', meter: 'sig' },
    { kind: 'push', key: 'on', label: 'the position ON (off: it stands but is not heard)', at: [cx, 24], d: 8, colour: 'white' },
    { kind: 'text', at: [cx, 16.5], s: 'ON', size: 2.1 },
  ],
};

const [VW, VH] = vuSize(STRIP);
/** The panel of the M477 RETURN. */
const masterPanel: Panel = {
  w: STRIP, top: 128, bottom: 8, items: [
    { kind: 'vu', at: [cx - 7, 118 - VH / 2], w: VW, h: VH, meter: 'out' },
    ...FORMATS.flatMap((f, i) => [
      { kind: 'push' as const, key: 'fmt', label: `FORMAT ${f}`, at: [cx + 11, 112 - i * 15] as [number, number], d: 7, colour: 'black' as const, value: i },
      { kind: 'text' as const, at: [cx + 11, 105.8 - i * 15] as [number, number], s: f, size: 2.2 },
    ]),
    masterKnob(), { kind: 'text', at: [cx, 14.5], s: 'RETURN LEVEL', size: 2.1 },
  ],
};

/**
 * Gives the red input selector of position `n`: each MXL flow except the stage's own mixes.
 *
 * Why: a position can take any flow, but not a stage mix (a loop). A flow that is gone stays as an option.
 */
function pick(n: number, cur: string, label: string): string {
  // The options of the flows are made one time and shared by each picker. The picker holds only the picked one
  // until it opens (XTM#65).
  const { attr, opts } = flowOptions('stage', (f) => OUTS.includes(f.id), cur);
  const lost = cur && !racks.flows.some((f) => f.id === cur) ? `<option value="${esc(cur)}" selected>${esc(label || cur)}</option>` : '';
  return `<select class="ir-rx-pick"${attr} data-st-input="${n}" data-dm-cols="8" data-dm-rows="2" aria-label="${esc(`POSITION ${n} source`)}"${stage.online ? '' : ' disabled title="Start the Ward-Beck Audio Tap: it does the mixing"'}><option value="">${stage.online ? `POS ${n} —` : 'no TAP'}</option>${lost}${opts}</select>`;
}

/** Gives the M456 STAGE: the set fills the face. Why: index.ts makes the canvas one time and keeps it. */
export const setHtml = (): string => `<section class="wbs-mod st-mod st-set" data-rack-units="8" aria-label="M456 STAGE" title="M456 STAGE: where a position stands is its pan, how tall it stands is how loud. Drag a column to move it, drag its top (or the wheel) to make it taller or shorter">
    <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M456</span></div>
    <div class="st-screen"><canvas></canvas></div>
    <div class="wbs-mod-does">STAGE</div>
  ${demoScrew()}
  </section>`;

/** Gives the M456B POSITION of position `n`. Why: index.ts draws it again when the pick or the state changes. */
export function positionHtml(n: number): string {
  const p = stage.pos(n);
  const s = { lv: p.level_db, on: p.on, prev: false, next: false, pan: p.x, push: pushOfY(p.y, [1, -1]), pull: -(p.z ?? 0) };
  const html = {
    name: `<span class="st-name" data-st-name="${n}" role="button" tabindex="0" title="Name position ${n}"></span>`,
    in: pick(n, p.flow, p.label),
  };
  return `<div class="ir-slot st-slot" data-rack-units="1" data-st-slot="pos">
    <section class="wbs-mod ir-mod st-mod" data-st="POS" aria-label="M456B POSITION ${n}" title="${esc(stage.s.error || `M456B POSITION ${n}: the one picked on the stage`)}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M456B</span></div>
      <div class="wbs-mod-grp ir-panel-grp${stage.online ? '' : ' ir-idle'}">${panelHtml({ id: 'POS' }, positionPanel, s, html)}</div>
      <div class="wbs-mod-does">POSITION</div>
    </section></div>`;
}

/**
 * Gives the M477 RETURN `m`. `shown`: the set shows its speakers.
 *
 * Why: index.ts draws it again when the state changes.
 */
export function masterHtml(m: number, shown: boolean): string {
  const x = stage.master(m);
  const s = { fmt: Math.max(0, FORMATS.indexOf(x.format)), mlv: x.master_db };
  return `<div class="ir-slot st-slot" data-rack-units="1" data-st-slot="master${m}">
    <section class="wbs-mod ir-mod st-mod${shown ? ' st-shown' : ''}" data-st="MASTER${m}" aria-label="M477 RETURN ${m}" title="M477 Return ${m}: what leaves speaker set ${m}, a ${esc(x.format)} mix of the stage, transmitted as ${esc(x.out_flow)}${shown ? ' (its speakers on the set)' : ' (click: its speakers on the set)'}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M477</span></div>
      <div class="wbs-mod-grp ir-panel-grp${stage.online ? '' : ' ir-idle'}">${panelHtml({ id: `MASTER${m}` }, masterPanel, s)}</div>
      <div class="wbs-mod-does">RETURN ${m}</div>
    </section></div>`;
}
