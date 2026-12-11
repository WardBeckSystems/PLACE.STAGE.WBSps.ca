/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The STAGE rack in MIX (user, 2026-12-06: "I would like a STAGE that is a 3D SET that has a BUNCH OF POSITIONS ON
 * IT. it's a mix module that is 8 modules wide"; "the 3d space is where and how the mix is panned and how tall it is
 * is how loud it is"): the M456 STAGE eight modules wide, the M456B POSITION (the one picked) and three M477 MASTERs
 * ("needs 2 more M477"), each its own mix of the stage.
 *
 * stage.ts the TAP client (PLACE.STAGE.WBSps.ca/rust/stage → /api/stage), set.ts the set, faces.ts the modules. Without the TAP: dim.
 */

import { PPP, pushOfY, yOfPush } from '../../src/modules/venue/faces';
import { installKnobDefs, toT, fromT, moveVane, type PanelKnob } from '../../src/modules/insert-rack';
import { racks } from '../../src/audio/engine/racks';
import { shownFrames, drawWhenShown } from '../../src/modules/visible-loop';
import { setDotName } from '../../src/views/xtm/lib/dot-name';
import { openDotKeyboard, type DotKeyboard } from '../../src/views/xtm/lib/dot-keyboard';
import { stage, NAMES, posName, setPosName, POSITIONS, FORMATS, MASTERS } from './stage';
import { demoOn, demoDb, demoOutDb, installDemo } from '../../src/modules/venue/meter-column';
import { setHtml, positionHtml, masterHtml, levelKnob, masterKnob } from './faces';
import { StageSet } from './set';
import { sayPlace, placementPicked } from '../../src/modules/venue/current';
import { onState } from '../../src/state/statebase';
import { OUTS } from './stage';

export class StageView {
  private set!: StageSet;
  private dragging = false;
  private stamp = -1;
  constructor(private el: HTMLElement) {}

  build(): this {
    installKnobDefs();
    installDemo();
    this.el.innerHTML = `<div class="wbs-bay ir-bay st-bay">${setHtml()}${positionHtml(1)}${[1, 2, 3].map((m) => masterHtml(m, m === 1)).join('')}</div>`;
    this.set = new StageSet(this.el.querySelector<HTMLCanvasElement>('.st-screen canvas')!, () => this.render());
    stage.onChange(() => this.render());
    stage.watch(this.el);
    onState((k) => k === 'xtm.stage.names', () => { this.render(); placementPicked(); });
    // FADERS channel n = position n (src/modules/venue/current.ts)
    sayPlace('stage', {
      name: (n) => posName(stage.pos(n)), level: (n) => stage.pos(n).level_db, setLevel: (n, db) => stage.setPos(n, { level_db: db }),
      online: () => stage.online,
      xy: (n) => [stage.pos(n).x, stage.pos(n).y],
      setXY: (n, x, y) => stage.setPos(n, { x: Math.max(-1, Math.min(1, x)), y: Math.max(-1, Math.min(1, y)) }),
      depth: [1, -1],
      z: (n) => stage.pos(n).z ?? 0,
      setZ: (n, z) => stage.setPos(n, { z: Math.max(-1, Math.min(1, z)) }),
      mix: OUTS[0], watch: (el) => stage.watch(el), onChange: (cb) => stage.onChange(cb),
    });
    racks.onChange(drawWhenShown(this.el, () => this.render())); // the flows the selector offers
    racks.watch(this.el);
    this.render();
    this.el.addEventListener('change', (e) => {
      const t = (e.target as HTMLElement).closest<HTMLSelectElement>('select[data-st-input]');
      if (t) stage.setPos(+t.dataset.stInput!, { flow: t.value });
    });
    this.el.addEventListener('click', (e) => this.click(e));
    this.el.addEventListener('pointerdown', (e) => this.drag(e));
    this.el.addEventListener('wheel', (e) => this.wheel(e), { passive: false });
    shownFrames(this.el, () => this.paint());
    return this;
  }

  /** The POSITION and MASTER modules drawn again (the set draws itself every frame). */
  private render(): void {
    if (this.dragging) return;
    const n = this.set.picked;
    this.el.querySelector('[data-st-slot="pos"]')!.outerHTML = positionHtml(n);
    for (let m = 1; m <= MASTERS; m++) this.el.querySelector(`[data-st-slot="master${m}"]`)!.outerHTML = masterHtml(m, m === this.set.master);
    setDotName(this.el.querySelector('[data-st-name]'), posName(stage.pos(n)), 8, 'yellow');
    this.stamp = -1;
  }

  private click(e: Event): void {
    const t = e.target as HTMLElement;
    const nm = t.closest<HTMLElement>('[data-st-name]');
    if (nm) {
      const n = +nm.dataset.stName!;
      // its neighbours a Ctrl+← / → (or Ctrl+Enter, one number up) away
      const kb = (n: number): DotKeyboard => ({
        title: `POSITION ${n} NAME`, value: NAMES[n] ?? '', max: 8, words: Object.values(NAMES),
        done: (v) => { setPosName(n, v); this.render(); placementPicked(); },
        neighbour: (dir) => (n + dir >= 1 && n + dir <= POSITIONS ? kb(n + dir) : null),
      });
      openDotKeyboard(kb(n));
      return;
    }
    // a touch on a master: the set shows its speakers
    const mod = t.closest<HTMLElement>('[data-st^="MASTER"]');
    const mn = mod ? +mod.dataset.st!.slice(6) : 0;
    if (mn && mn !== this.set.master) { this.set.master = mn; this.render(); }
    const b = t.closest<HTMLElement>('button[data-ir-mod]');
    if (!b) return;
    const key = b.dataset.irKey!, n = this.set.picked;
    if (key === 'prev' || key === 'next') { this.set.pick(((n - 1 + (key === 'next' ? 1 : POSITIONS - 1)) % POSITIONS) + 1); return; }
    if (!stage.online) return;
    if (key === 'on') stage.setPos(n, { on: !stage.pos(n).on });
    else if (key === 'fmt' && mn) stage.setMix(mn, { format: FORMATS[+b.dataset.irVal!] });
    this.render();
  }

  /** The knob a panel key turns, and what it sends. */
  private knobOf(mod: string, key: string): { k: PanelKnob; now: number; send: (v: number) => void } | null {
    const n = this.set.picked, m = mod.startsWith('MASTER') ? +mod.slice(6) : 0;
    if (key === 'lv') return { k: levelKnob(), now: stage.pos(n).level_db, send: (v) => stage.setPos(n, { level_db: v }) };
    // PAN / PUSH / PICK: the position's x, depth (y +1 far … −1 near) and height
    const p = stage.pos(n), cl = (v: number) => Math.max(-1, Math.min(1, v));
    if (key === 'pan') return { k: PPP.pan, now: p.x, send: (v) => stage.setPos(n, { x: cl(v) }) };
    if (key === 'push') return { k: PPP.push, now: pushOfY(p.y, [1, -1]), send: (v) => stage.setPos(n, { y: cl(yOfPush(v, [1, -1])) }) };
    if (key === 'pull') return { k: PPP.pull, now: -(p.z ?? 0), send: (v) => stage.setPos(n, { z: cl(-v) }) };
    if (key === 'mlv' && m) return { k: masterKnob(), now: stage.master(m).master_db, send: (v) => stage.setMix(m, { master_db: v }) };
    return null;
  }

  private turn(knob: HTMLElement, t: number): void {
    const k = this.knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!k) return;
    const v = fromT(k.k, Math.max(0, Math.min(1, t)));
    if (v === k.now) return;
    k.send(v);
    knob.querySelectorAll('.ir-rot').forEach((g) => g.setAttribute('transform', `rotate(${(-150 + 300 * toT(k.k, v)).toFixed(1)})`));
    knob.title = `${k.k.label} ${k.k.fmt!(v)}`;
  }

  private drag(e: PointerEvent): void {
    const knob = (e.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
    if (!knob || !stage.online) return;
    const k = this.knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!k) return;
    e.preventDefault();
    knob.setPointerCapture(e.pointerId);
    this.dragging = true;
    const y0 = e.clientY, start = toT(k.k, k.now);
    const move = (m: PointerEvent) => this.turn(knob, start + (y0 - m.clientY) / 160);
    const up = () => { knob.removeEventListener('pointermove', move); this.dragging = false; this.render(); };
    knob.addEventListener('pointermove', move);
    knob.addEventListener('pointerup', up, { once: true });
    knob.addEventListener('pointercancel', up, { once: true });
  }

  private wheel(e: WheelEvent): void {
    const knob = (e.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
    if (!knob || !stage.online) return;
    const k = this.knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!k) return;
    e.preventDefault();
    this.turn(knob, toT(k.k, k.now) + (e.deltaY < 0 ? 0.02 : -0.02));
  }

  /** Each frame the rack shows: the set, the picked position's lamp and knob, the master's VU. */
  private paint(): void {
    this.set.draw();
    const fresh = stage.stamp !== this.stamp || demoOn();
    this.stamp = stage.stamp;
    if (fresh) {
      const p = stage.pos(this.set.picked);
      const lit = demoOn() ? p.on && demoDb(p.n) > -50 : stage.online && !!p.flow && Math.max(-120, ...p.dbfs) > -50;
      this.el.querySelector('[data-st="POS"] [data-ir-lamp="sig"]')?.classList.toggle('lit', lit);
      // the LEVEL knob follows the column dragged on the set
      const knob = this.el.querySelector<HTMLElement>('[data-st="POS"] .ir-knob[data-ir-key="lv"]');
      if (knob && !this.dragging) knob.querySelectorAll('.ir-rot').forEach((g) => g.setAttribute('transform', `rotate(${(-150 + 300 * toT(levelKnob(), p.level_db)).toFixed(1)})`));
      if (!this.dragging) for (const k of ['pan', 'push', 'pull']) {
        const o = this.knobOf('POS', k)!;
        this.el.querySelectorAll(`[data-st="POS"] .ir-knob[data-ir-key="${k}"] .ir-rot`).forEach((g) => g.setAttribute('transform', `rotate(${(-150 + 300 * toT(o.k, o.now)).toFixed(1)})`));
      }
    }
    for (let m = 1; m <= MASTERS; m++) {
      const needle = this.el.querySelector(`[data-st="MASTER${m}"] [data-ir-vu="out"] .ir-vu-needle`);
      const d = stage.master(m).out_dbfs;
      // 0 VU at the console's −20 dBFS
      if (needle) moveVane(needle, demoOn() ? Math.max(demoOutDb(0, performance.now() + m * 900), demoOutDb(1, performance.now() + m * 900)) + 20 : stage.online && d.length ? Math.max(...d) + 20 : -30);
    }
  }
}
