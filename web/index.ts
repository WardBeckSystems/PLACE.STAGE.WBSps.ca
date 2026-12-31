/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the STAGE rack (PLACEMENT → STAGE): the M456 STAGE (eight modules wide), the M456B POSITION (the picked
 * position) and three M477 RETURNs, each its own mix of the stage.
 *
 * Why: the user asked for it (user, 2026-12-06: "I would like a STAGE that is a 3D SET that has a BUNCH OF POSITIONS
 * ON IT. it's a mix module that is 8 modules wide"; "the 3d space is where and how the mix is panned and how tall it
 * is is how loud it is"; "needs 2 more M477"). This file builds the rack and sends the user's clicks, drags and wheel
 * turns.
 *
 * Other files: stage.ts is the Tap client (SUB MODULE - ENGINE.PLACE.WBSps.ca/rust/stage, /api/stage), set.ts draws the set,
 * faces.ts draws the modules. Without the Tap, the rack is dim.
 */

import { PAN_PUSH_PICK, pushOfDepth, depthOfPush } from '../../../../src/modules/venue/faces';
import { installKnobDefs, toT, fromT, moveVane, type PanelKnob } from '../../../../src/modules/insert-rack';
import { knobDragTravel, wheelTravel } from '../../../../src/modules/knob-drag';
import { racks } from '../../../../src/audio/engine/racks';
import { shownFrames, drawWhenShown } from '../../../../src/modules/visible-loop';
import { setDotName } from '../../../../src/views/xtm/lib/dot-name';
import { openDotKeyboard, type DotKeyboard } from '../../../../src/views/xtm/lib/dot-keyboard';
import { stage, NAMES, positionName, setPositionName, POSITIONS, FORMATS, MASTERS } from './stage';
import { demoOn, demoDecibels, demoOutputDecibels, installDemo } from '../../../../src/modules/venue/meter-column';
import { setHtml, positionHtml, masterHtml, levelKnob, masterKnob } from './faces';
import { StageSet } from './set';
import { sayPlace, placementPicked } from '../../../../src/modules/venue/current';
import { onState } from '../../../../src/state/statebase';
import { STAGE_MIXES } from './stage';

/**
 * The STAGE rack view.
 *
 * Why: src/app.ts mounts it when the user opens PLACEMENT → STAGE.
 */
export class StageView {
  private set!: StageSet;
  private dragging = false;
  private stamp = -1;
  constructor(private element: HTMLElement) {}

  /** Draws the rack and connects the events, the poll and the placement. Why: src/app.ts calls it one time. */
  build(): this {
    installKnobDefs();
    installDemo();
    this.element.innerHTML = `<div class="wbs-bay ir-bay st-bay">${setHtml()}${positionHtml(1)}${[1, 2, 3].map((masterNumber) => masterHtml(masterNumber, masterNumber === 1)).join('')}</div>`;
    this.set = new StageSet(this.element.querySelector<HTMLCanvasElement>('.st-screen canvas')!, () => this.render());
    stage.onChange(() => this.render());
    stage.watch(this.element);
    onState((stateKey) => stateKey === 'xtm.stage.names', () => { this.render(); placementPicked(); });
    // FADERS channel n = position n (src/modules/venue/current.ts).
    sayPlace('stage', {
      name: (positionNumber) => positionName(stage.position(positionNumber)), level: (positionNumber) => stage.position(positionNumber).level_db,
      setLevel: (positionNumber, decibels) => stage.setPosition(positionNumber, { level_db: decibels }),
      online: () => stage.online,
      position: (positionNumber) => [stage.position(positionNumber).x, stage.position(positionNumber).y],
      setPosition: (positionNumber, across, depth) => stage.setPosition(positionNumber, { x: Math.max(-1, Math.min(1, across)), y: Math.max(-1, Math.min(1, depth)) }),
      depth: [1, -1],
      height: (positionNumber) => stage.position(positionNumber).z ?? 0,
      setHeight: (positionNumber, height) => stage.setPosition(positionNumber, { z: Math.max(-1, Math.min(1, height)) }),
      mix: STAGE_MIXES[0], watch: (watchedElement) => stage.watch(watchedElement), onChange: (listener) => stage.onChange(listener),
    });
    racks.onChange(drawWhenShown(this.element, () => this.render())); // The flows that the selector shows.
    racks.watch(this.element);
    this.render();
    this.element.addEventListener('change', (changeEvent) => {
      const selector = (changeEvent.target as HTMLElement).closest<HTMLSelectElement>('select[data-st-input]');
      if (selector) stage.setPosition(+selector.dataset.stInput!, { flow: selector.value });
    });
    this.element.addEventListener('click', (clickEvent) => this.click(clickEvent));
    this.element.addEventListener('pointerdown', (pointerEvent) => this.drag(pointerEvent));
    this.element.addEventListener('wheel', (wheelEvent) => this.wheel(wheelEvent), { passive: false });
    shownFrames(this.element, () => this.paint());
    return this;
  }

  /**
   * Draws the POSITION and RETURN modules again. It does nothing during a drag.
   *
   * Why: a change of state changes the modules. The set draws itself on each frame, so it is not drawn here.
   */
  private render(): void {
    if (this.dragging) return;
    const positionNumber = this.set.picked;
    this.element.querySelector('[data-st-slot="pos"]')!.outerHTML = positionHtml(positionNumber);
    for (let masterNumber = 1; masterNumber <= MASTERS; masterNumber++) this.element.querySelector(`[data-st-slot="master${masterNumber}"]`)!.outerHTML = masterHtml(masterNumber, masterNumber === this.set.master);
    setDotName(this.element.querySelector('[data-st-name]'), positionName(stage.position(positionNumber)), 8, 'yellow');
    this.stamp = -1;
  }

  /** Handles a click: the name keyboard, the pick of a master, BACK / NEXT, ON and FORMAT. Why: the panel keys. */
  private click(clickEvent: Event): void {
    const target = clickEvent.target as HTMLElement;
    const nameElement = target.closest<HTMLElement>('[data-st-name]');
    if (nameElement) {
      const namedNumber = +nameElement.dataset.stName!;
      // Control+← / → goes to the neighbour positions (Control+Enter: one number up).
      const keyboardFor = (positionNumber: number): DotKeyboard => ({
        title: `POSITION ${positionNumber} NAME`, value: NAMES[positionNumber] ?? '', maximum: 8, words: Object.values(NAMES),
        done: (name) => { setPositionName(positionNumber, name); this.render(); placementPicked(); },
        neighbour: (direction) => (positionNumber + direction >= 1 && positionNumber + direction <= POSITIONS ? keyboardFor(positionNumber + direction) : null),
      });
      openDotKeyboard(keyboardFor(namedNumber));
      return;
    }
    // A touch on a master: the set shows its speakers.
    const masterModule = target.closest<HTMLElement>('[data-st^="MASTER"]');
    const masterNumber = masterModule ? +masterModule.dataset.st!.slice(6) : 0;
    if (masterNumber && masterNumber !== this.set.master) { this.set.master = masterNumber; this.render(); }
    const button = target.closest<HTMLElement>('button[data-ir-mod]');
    if (!button) return;
    const key = button.dataset.irKey!, positionNumber = this.set.picked;
    if (key === 'prev' || key === 'next') { this.set.pick(((positionNumber - 1 + (key === 'next' ? 1 : POSITIONS - 1)) % POSITIONS) + 1); return; }
    if (!stage.online) return;
    if (key === 'on') stage.setPosition(positionNumber, { on: !stage.position(positionNumber).on });
    else if (key === 'fmt' && masterNumber) stage.setMix(masterNumber, { format: FORMATS[+button.dataset.irVal!] });
    this.render();
  }

  /**
   * Gives the knob of a panel key, its value now and the function that sends a new value (null: no knob).
   *
   * Why: the drag, the wheel and the paint use the same table of knobs.
   */
  private knobOf(moduleName: string, key: string): { knob: PanelKnob; now: number; send: (value: number) => void } | null {
    const positionNumber = this.set.picked, masterNumber = moduleName.startsWith('MASTER') ? +moduleName.slice(6) : 0;
    if (key === 'lv') return { knob: levelKnob(), now: stage.position(positionNumber).level_db, send: (value) => stage.setPosition(positionNumber, { level_db: value }) };
    // PAN / PUSH / PICK: the across of the position, its depth (+1 far … −1 near) and its height.
    const position = stage.position(positionNumber), clamp = (value: number) => Math.max(-1, Math.min(1, value));
    if (key === 'pan') return { knob: PAN_PUSH_PICK.pan, now: position.x, send: (value) => stage.setPosition(positionNumber, { x: clamp(value) }) };
    if (key === 'push') return { knob: PAN_PUSH_PICK.push, now: pushOfDepth(position.y, [1, -1]), send: (value) => stage.setPosition(positionNumber, { y: clamp(depthOfPush(value, [1, -1])) }) };
    if (key === 'pull') return { knob: PAN_PUSH_PICK.pull, now: -(position.z ?? 0), send: (value) => stage.setPosition(positionNumber, { z: clamp(-value) }) };
    if (key === 'mlv' && masterNumber) return { knob: masterKnob(), now: stage.master(masterNumber).master_db, send: (value) => stage.setMix(masterNumber, { master_db: value }) };
    return null;
  }

  /** Turns a knob to `travel` (0 … 1), sends the value and moves the knob's art. Why: the drag and the wheel use it. */
  private turn(knob: HTMLElement, travel: number): void {
    const knobEntry = this.knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!knobEntry) return;
    const value = fromT(knobEntry.knob, Math.max(0, Math.min(1, travel)));
    if (value === knobEntry.now) return;
    knobEntry.send(value);
    knob.querySelectorAll('.ir-rot').forEach((rotated) => rotated.setAttribute('transform', `rotate(${(-150 + 300 * toT(knobEntry.knob, value)).toFixed(1)})`));
    knob.title = `${knobEntry.knob.label} ${knobEntry.knob.fmt!(value)}`;
  }

  /** Turns a knob by the drag law (src/modules/knob-drag.ts). Why: the knobs on the panels follow the pointer. */
  private drag(pointerEvent: PointerEvent): void {
    const knob = (pointerEvent.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
    if (!knob || !stage.online) return;
    const knobEntry = this.knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!knobEntry) return;
    this.dragging = true;
    knobDragTravel(pointerEvent, knob, knobEntry.knob, toT(knobEntry.knob, knobEntry.now), (travel) => this.turn(knob, travel), () => { this.dragging = false; this.render(); });
  }

  /** Turns a knob by the wheel (1 % a notch, or a step). Why: fine changes without a drag. */
  private wheel(wheelEvent: WheelEvent): void {
    const knob = (wheelEvent.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
    if (!knob || !stage.online) return;
    const knobEntry = this.knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!knobEntry) return;
    wheelEvent.preventDefault();
    const travelStep = wheelTravel(wheelEvent, knobEntry.knob);
    if (travelStep) this.turn(knob, toT(knobEntry.knob, knobEntry.now) + travelStep);
  }

  /**
   * Paints one frame while the rack shows: the set, the lamp and the knobs of the picked position, and the VU (Volume Unit) meter of
   * each master.
   *
   * Why: the meters and the set move on each frame. The modules are drawn again only on a change (render).
   */
  private paint(): void {
    this.set.draw();
    const fresh = stage.stamp !== this.stamp || demoOn();
    this.stamp = stage.stamp;
    if (fresh) {
      const position = stage.position(this.set.picked);
      const lit = demoOn() ? position.on && demoDecibels(position.n) > -50 : stage.online && !!position.flow && Math.max(-120, ...position.dbfs) > -50;
      this.element.querySelector('[data-st="POS"] [data-ir-lamp="sig"]')?.classList.toggle('lit', lit);
      // The LEVEL knob follows the column that the user drags on the set.
      // Each knob is written only when its turn changes (issue 115: the DEMO made every frame fresh, and each write restyled the module).
      if (!this.dragging) for (const knobKey of ['lv', 'pan', 'push', 'pull']) {
        const knobEntry = this.knobOf('POS', knobKey)!, transform = `rotate(${(-150 + 300 * toT(knobEntry.knob, knobEntry.now)).toFixed(1)})`;
        this.element.querySelectorAll(`[data-st="POS"] .ir-knob[data-ir-key="${knobKey}"] .ir-rot`).forEach((rotated) => { if (rotated.getAttribute('transform') !== transform) rotated.setAttribute('transform', transform); });
      }
    }
    for (let masterNumber = 1; masterNumber <= MASTERS; masterNumber++) {
      const needle = this.element.querySelector(`[data-st="MASTER${masterNumber}"] [data-ir-vu="out"] .ir-vu-needle`);
      const outputPeaks = stage.master(masterNumber).out_dbfs;
      // 0 VU is at the console's −20 dBFS.
      if (needle) moveVane(needle, demoOn() ? Math.max(demoOutputDecibels(0, performance.now() + masterNumber * 900), demoOutputDecibels(1, performance.now() + masterNumber * 900)) + 20 : stage.online && outputPeaks.length ? Math.max(...outputPeaks) + 20 : -30);
    }
  }
}
