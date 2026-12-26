/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The faces of the STAGE rack: ten modules in one rack.
 *
 * - M456 STAGE: eight modules wide. The set (set.ts) fills the face.
 * - M456B POSITION: the position picked on the set. Its yellow name, a red input selector (its source), BACK / NEXT,
 *   its LEVEL (how tall it stands), PAN / PUSH / PICK, a signal lamp and ON.
 * - M477 RETURN ×3: each is the mix of one speaker set (user, 2026-12-06: "needs 2 more M477"): FORMAT (2.0 / 4.0 /
 *   5.1), its VU (Volume Unit) meter and RETURN LEVEL. The set draws the speakers of the one touched last. It was MASTER, and is now the
 *   return from the PA (Public Address) (user, 2026-12-10: "this really isnt a master level... its actually a return... from the pa
 *   system", "the console creates the master").
 *
 * Why a separate file: the module markup is a different job from the events (index.ts) and the set (set.ts). Only
 * index.ts uses it.
 */

import { demoScrew } from '../../../../src/modules/venue/meter-column';
import { popOutKeyHtml } from '../../../../src/modules/venue/pop-out';
import { PAN_PUSH_PICK, pushOfDepth } from '../../../../src/modules/venue/faces';
import type { Panel, PanelKnob } from '../../../../src/modules/insert-rack';
import { panelHtml, vuSize } from '../../../../src/modules/insert-rack';
import { racks } from '../../../../src/audio/engine/racks';
import { flowOptions } from '../../../../src/modules/flow-options';
import { stage, FORMATS, STAGE_MIXES, LEVEL, formatDecibels } from './stage';

/** The width of one module, in millimetres (8 HP (Horizontal Pitch)). Why: the panels are drawn in millimetres. */
export const STRIP = 40.64;
/** Escapes text for HTML (HyperText Markup Language). Why: flow labels and errors go into innerHTML. */
export const escapeHtml = (value: unknown): string => String(value ?? '').replace(/[&<>"]/g, (character) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[character]!));

/** Gives the LEVEL knob of the M456B: −60 (OFF) … +10 decibels. Why: the panel and the drag use the same knob. */
export const levelKnob = (): PanelKnob => ({
  kind: 'knob', key: 'lv', label: 'LEVEL (how tall it stands)', at: [STRIP / 2, 66], d: 14, min: LEVEL[0], max: LEVEL[1], step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: formatDecibels,
});
/** Gives the RETURN LEVEL knob of an M477: −60 (OFF) … +10 decibels. Why: the panel and the drag use the same knob. */
export const masterKnob = (): PanelKnob => ({
  kind: 'knob', key: 'mlv', label: 'RETURN LEVEL', at: [STRIP / 2, 30], d: 12, min: LEVEL[0], max: LEVEL[1], step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: formatDecibels,
});

/** The middle of a module, across. */
const centre = STRIP / 2;
/** The panel of the M456B POSITION. */
const positionPanel: Panel = {
  w: STRIP, top: 128, bottom: 8, items: [
    { kind: 'html', key: 'name', at: [centre, 121], w: 38 },
    { kind: 'html', key: 'in', at: [centre, 110], w: 38 },
    { kind: 'push', key: 'prev', label: 'the position before', at: [centre - 9, 96], d: 7, colour: 'black' },
    { kind: 'text', at: [centre - 9, 89.5], s: 'BACK', size: 2.1 },
    { kind: 'push', key: 'next', label: 'the next position', at: [centre + 9, 96], d: 7, colour: 'black' },
    { kind: 'text', at: [centre + 9, 89.5], s: 'NEXT', size: 2.1 },
    { ...levelKnob(), at: [centre, 67] }, { kind: 'text', at: [centre, 52.5], s: 'LEVEL', size: 2.1 },
    // PAN / PUSH / PICK, the three knobs of the M470F (user, 2026-12-09: "this needs the pan push pull controls").
    // PICK was PULL (user, 2026-12-10). The M456B of the places has them too.
    PAN_PUSH_PICK.pan, PAN_PUSH_PICK.push, PAN_PUSH_PICK.pull,
    { kind: 'text', at: [centre - 12, 35], s: 'PAN', size: 1.9 }, { kind: 'text', at: [centre, 35], s: 'PUSH', size: 1.9 }, { kind: 'text', at: [centre + 12, 35], s: 'PICK', size: 1.9 },
    { kind: 'led', label: 'the position has signal', at: [centre - 11, 24], colour: 'green', meter: 'sig' },
    { kind: 'push', key: 'on', label: 'the position ON (off: it stands but is not heard)', at: [centre, 24], d: 8, colour: 'white' },
    { kind: 'text', at: [centre, 16.5], s: 'ON', size: 2.1 },
  ],
};

const [meterWidth, meterHeight] = vuSize(STRIP);
/** The panel of the M477 RETURN. */
const masterPanel: Panel = {
  w: STRIP, top: 128, bottom: 8, items: [
    { kind: 'vu', at: [centre - 7, 118 - meterHeight / 2], w: meterWidth, h: meterHeight, meter: 'out' },
    ...FORMATS.flatMap((format, formatIndex) => [
      { kind: 'push' as const, key: 'fmt', label: `FORMAT ${format}`, at: [centre + 11, 112 - formatIndex * 15] as [number, number], d: 7, colour: 'black' as const, value: formatIndex },
      { kind: 'text' as const, at: [centre + 11, 105.8 - formatIndex * 15] as [number, number], s: format, size: 2.2 },
    ]),
    masterKnob(), { kind: 'text', at: [centre, 14.5], s: 'RETURN LEVEL', size: 2.1 },
  ],
};

/**
 * Gives the red input selector of position `positionNumber`: each MXL (Media eXchange Layer) flow except the stage's own mixes.
 *
 * Why: a position can take any flow, but not a stage mix (a loop). A flow that is gone stays as an option.
 */
function pick(positionNumber: number, current: string, label: string): string {
  // The options of the flows are made one time and shared by each picker. The picker holds only the picked one
  // until it opens (XTM (Ward-Beck XTM console) issue 65).
  const { attribute: attributes, options: options } = flowOptions('stage', (flow) => STAGE_MIXES.includes(flow.id), current);
  const lost = current && !racks.flows.some((flow) => flow.id === current) ? `<option value="${escapeHtml(current)}" selected>${escapeHtml(label || current)}</option>` : '';
  return `<select class="ir-rx-pick"${attributes} data-st-input="${positionNumber}" data-dm-cols="8" data-dm-rows="2" aria-label="${escapeHtml(`POSITION ${positionNumber} source`)}"${stage.online ? '' : ' disabled title="Start the Ward-Beck Audio Tap: it does the mixing"'}><option value="">${stage.online ? `POS ${positionNumber} —` : 'no TAP'}</option>${lost}${options}</select>`;
}

/** Gives the M456 STAGE: the set fills the face. Why: index.ts makes the canvas one time and keeps it. */
export const setHtml = (): string => `<section class="wbs-mod st-mod st-set" data-rack-units="8" aria-label="M456 STAGE" title="M456 STAGE: where a position stands is its pan, how tall it stands is how loud. Drag a column to move it, drag its top (or the wheel) to make it taller or shorter">
    <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M456</span></div>
    <div class="st-screen"><canvas></canvas></div>
    <div class="vn-layers">${popOutKeyHtml()}</div><div class="wbs-mod-does">STAGE</div>
  ${demoScrew()}
  </section>`;

/** Gives the M456B POSITION of position `positionNumber`. Why: index.ts draws it again when the pick or the state changes. */
export function positionHtml(positionNumber: number): string {
  const position = stage.position(positionNumber);
  const values = { lv: position.level_db, on: position.on, prev: false, next: false, pan: position.x, push: pushOfDepth(position.y, [1, -1]), pull: -(position.z ?? 0) };
  const html = {
    name: `<span class="st-name" data-st-name="${positionNumber}" role="button" tabindex="0" title="Name position ${positionNumber}"></span>`,
    in: pick(positionNumber, position.flow, position.label),
  };
  return `<div class="ir-slot st-slot" data-rack-units="1" data-st-slot="pos">
    <section class="wbs-mod ir-mod st-mod" data-st="POS" aria-label="M456B POSITION ${positionNumber}" title="${escapeHtml(stage.state.error || `M456B POSITION ${positionNumber}: the one picked on the stage`)}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M456B</span></div>
      <div class="wbs-mod-grp ir-panel-grp${stage.online ? '' : ' ir-idle'}">${panelHtml({ id: 'POS' }, positionPanel, values, html)}</div>
      <div class="wbs-mod-does">POSITION</div>
    </section></div>`;
}

/**
 * Gives the M477 RETURN `masterNumber`. `shown`: the set shows its speakers.
 *
 * Why: index.ts draws it again when the state changes.
 */
export function masterHtml(masterNumber: number, shown: boolean): string {
  const master = stage.master(masterNumber);
  const values = { fmt: Math.max(0, FORMATS.indexOf(master.format)), mlv: master.master_db };
  return `<div class="ir-slot st-slot" data-rack-units="1" data-st-slot="master${masterNumber}">
    <section class="wbs-mod ir-mod st-mod${shown ? ' st-shown' : ''}" data-st="MASTER${masterNumber}" aria-label="M477 RETURN ${masterNumber}" title="M477 Return ${masterNumber}: what leaves speaker set ${masterNumber}, a ${escapeHtml(master.format)} mix of the stage, transmitted as ${escapeHtml(master.out_flow)}${shown ? ' (its speakers on the set)' : ' (click: its speakers on the set)'}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M477</span></div>
      <div class="wbs-mod-grp ir-panel-grp${stage.online ? '' : ' ir-idle'}">${panelHtml({ id: `MASTER${masterNumber}` }, masterPanel, values)}</div>
      <div class="wbs-mod-does">RETURN ${masterNumber}</div>
    </section></div>`;
}
