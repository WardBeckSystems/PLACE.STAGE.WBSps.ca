/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The STAGE rack's faces, ten modules, one rack:
 *
 *   M456   STAGE     eight wide: the set (set.ts) fills the face
 *   M456B  POSITION  the position picked on the set: its yellow name, a red input selector (its source), BACK / NEXT,
 *                    its LEVEL (how tall it stands), a signal lamp, ON
 *   M477   RETURN ×3 (was MASTER: the return from the PA (user, 2026-12-10: "this really isnt a master level... its actually a return... from the pa system", "the console creates the master")), each a speaker set's own mix of the stage (user, 2026-12-06: "needs 2 more M477"): FORMAT (2.0 / 4.0 / 5.1),
 *                    its VU, RETURN LEVEL; the set draws the speakers of the one touched last
 */

import { demoScrew } from '../../src/modules/venue/meter-column';
import { PPP, pushOfY } from '../../src/modules/venue/faces';
import type { Panel, PanelKnob } from '../../src/modules/insert-rack';
import { panelHtml, vuSize } from '../../src/modules/insert-rack';
import { racks } from '../../src/audio/engine/racks';
import { flowOptions } from '../../src/modules/flow-options';
import { stage, FORMATS, OUTS, LEVEL, fmtDb } from './stage';

export const STRIP = 40.64;
export const esc = (v: unknown): string => String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));

export const levelKnob = (): PanelKnob => ({
  kind: 'knob', key: 'lv', label: 'LEVEL (how tall it stands)', at: [STRIP / 2, 66], d: 14, min: LEVEL[0], max: LEVEL[1], step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: fmtDb,
});
export const masterKnob = (): PanelKnob => ({
  kind: 'knob', key: 'mlv', label: 'RETURN LEVEL', at: [STRIP / 2, 30], d: 12, min: LEVEL[0], max: LEVEL[1], step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: fmtDb,
});

const cx = STRIP / 2;
const positionPanel: Panel = {
  w: STRIP, top: 128, bottom: 8, items: [
    { kind: 'html', key: 'name', at: [cx, 121], w: 34 },
    { kind: 'html', key: 'in', at: [cx, 110], w: 34 },
    { kind: 'push', key: 'prev', label: 'the position before', at: [cx - 9, 96], d: 7, colour: 'black' },
    { kind: 'text', at: [cx - 9, 89.5], s: 'BACK', size: 2.1 },
    { kind: 'push', key: 'next', label: 'the next position', at: [cx + 9, 96], d: 7, colour: 'black' },
    { kind: 'text', at: [cx + 9, 89.5], s: 'NEXT', size: 2.1 },
    { ...levelKnob(), at: [cx, 67] }, { kind: 'text', at: [cx, 52.5], s: 'LEVEL', size: 2.1 },
    // PAN / PUSH / PICK, the M470F's three (PICK was PULL: user, 2026-12-10) (user, 2026-12-09: "this needs the pan push pull controls"; the places' M456B too)
    PPP.pan, PPP.push, PPP.pull,
    { kind: 'text', at: [cx - 12, 35], s: 'PAN', size: 1.9 }, { kind: 'text', at: [cx, 35], s: 'PUSH', size: 1.9 }, { kind: 'text', at: [cx + 12, 35], s: 'PICK', size: 1.9 },
    { kind: 'led', label: 'the position has signal', at: [cx - 11, 24], colour: 'green', meter: 'sig' },
    { kind: 'push', key: 'on', label: 'the position ON (off: it stands but is not heard)', at: [cx, 24], d: 8, colour: 'white' },
    { kind: 'text', at: [cx, 16.5], s: 'ON', size: 2.1 },
  ],
};

const [VW, VH] = vuSize(STRIP);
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

/** A red input selector: any MXL flow but the stage's own mix. */
function pick(n: number, cur: string, label: string): string {
  // the flows' options built once, shared by every picker; the picked one alone until it opens (XTM#65)
  const { attr, opts } = flowOptions('stage', (f) => OUTS.includes(f.id), cur);
  const lost = cur && !racks.flows.some((f) => f.id === cur) ? `<option value="${esc(cur)}" selected>${esc(label || cur)}</option>` : '';
  return `<select class="ir-rx-pick"${attr} data-st-input="${n}" data-dm-cols="8" data-dm-rows="2" aria-label="${esc(`POSITION ${n} source`)}"${stage.online ? '' : ' disabled title="Start the Ward-Beck Audio Tap: it does the mixing"'}><option value="">${stage.online ? `POS ${n} —` : 'no TAP'}</option>${lost}${opts}</select>`;
}

/** M456 STAGE: the set fills the face (its canvas made once, kept across redraws). */
export const setHtml = (): string => `<section class="wbs-mod st-mod st-set" data-rack-units="8" aria-label="M456 STAGE" title="M456 STAGE: where a position stands is its pan, how tall it stands is how loud. Drag a column to move it, drag its top (or the wheel) to make it taller or shorter">
    <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M456</span></div>
    <div class="st-screen"><canvas></canvas></div>
    <div class="wbs-mod-does">STAGE</div>
  ${demoScrew()}
  </section>`;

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
