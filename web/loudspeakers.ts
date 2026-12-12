/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * LOUDSPEAKERS (MONITORING drop-up): the place's PA zones, an M495 Stereo Monitor Module each (user, 2026-12-10:
 * "in a stadium you may have 30 zones", "call it 16 zones", "we should have a monitor controller for each zone", "a zone
 * can receive any of the 8 sub groups", "and has a talk back input", "each outspeaker M495 needs a key on the intercom").
 *
 * The M495 (1975|8, MODULES.MONITORING.M495-Stereo-Monitor-Module): five interlocked stereo source keys, a stereo level,
 * MUTE with its LED, a talkback input on the left channel. Here, top to foot: the zone's name (yellow, yours), its square
 * VU, the five keys MIX · MST · M1 · M2 · SUB (SUB pressed again: the next sub group, 1 … 8), MUTE · DIM · MONO, TALK
 * (held; lit too while the zone's intercom key ZONE<n> carries a voice), LEVEL. The keys stand at the right edge,
 * each named to its left (user, 2026-12-12: "on the right with text on the left of the button"); the space left of
 * MUTE · DIM · MONO · TALK holds DIM LEVEL (−40 … −3 dB). The name is eight characters, the module's width.
 *
 * TAP: PLACE.STAGE.WBSps.ca/rust/venues zones.rs, /api/<place> {zone: n, …}; the placement on the map is the place.
 */

import { ShownTimer, shownFrames } from '../../src/modules/visible-loop';
import { squareVuSvg, moveDial, SQVU_DEFS } from '../../src/modules/square-vu';
import { dotName } from '../../src/views/xtm/lib/dot-name';
import { openDotKeyboard } from '../../src/views/xtm/lib/dot-keyboard';
import { ELMA_KNOB } from '../../WebRouter/src/ams81';
import { wink } from '../../Faders.WBSps.ca/web/M470F';
import { onPlacement } from '../../src/modules/venue/current';

const DAEMON = 'http://localhost:8467';
const PLACE_KEY = 'xtm.placement.v1';
/** the zone names, for the intercom's ZONE keys (COMS.WBSps.ca web/index.ts zoneName) */
const COMS_ZONES = 'xtm.coms.zones';
const LEVEL: [number, number] = [-60, 10];
const RACK = 10;

export interface Zone {
  n: number; name: string; src: string; label: string; tb_src: string; tb_label: string; level_db: number;
  mute: boolean; dim: boolean; dim_db?: number; mono: boolean; talk: boolean; keyed?: boolean; key_flow?: string; out_flow: string; out_dbfs: number[];
}

const esc = (v: unknown): string => String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));
const place = (): string => { try { return localStorage.getItem(PLACE_KEY) || 'stage'; } catch { return 'stage'; } };
const rot = (db: number) => ((Math.max(LEVEL[0], Math.min(LEVEL[1], db)) - LEVEL[0]) / (LEVEL[1] - LEVEL[0])) * 270 - 135;
/** DIM LEVEL (user, 2026-12-12: "Dim needs a dim level as well"): how much quieter DIM makes the zone */
const DIM: [number, number] = [-40, -3];
const dimRot = (db: number) => ((Math.max(DIM[0], Math.min(DIM[1], db)) - DIM[0]) / (DIM[1] - DIM[0])) * 270 - 135;
const fmt = (db: number) => (db <= LEVEL[0] ? 'OFF' : `${db > 0 ? '+' : ''}${db.toFixed(1)} dB`);

/** the five source keys: what each takes */
const SUB = /^wbs-faders-s([1-8])$/;
const KEYS: [string, string, (z: Zone) => boolean, (z: Zone) => string][] = [
  ['MIX', 'the place\'s own mix', (z) => z.src === 'mix', () => 'mix'],
  ['MST', 'the console\'s MASTER (M1 + M2)', (z) => z.src === 'wbs-faders-master', () => 'wbs-faders-master'],
  ['M1', 'MASTER 1 alone', (z) => z.src === 'wbs-faders-master#1', () => 'wbs-faders-master#1'],
  ['M2', 'MASTER 2 alone', (z) => z.src === 'wbs-faders-master#2', () => 'wbs-faders-master#2'],
  ['SUB', 'a sub group (pressed again: the next, 1 … 8)', (z) => SUB.test(z.src), (z) => {
    const m = SUB.exec(z.src);
    return `wbs-faders-s${m ? (+m[1]! % 8) + 1 : 1}`;
  }],
];

function m495(z: Zone, online: boolean): string {
  // tall wink keys, each named on the panel to its left (user, 2026-12-10: "these need their input labels on the left
  // of the buttons", "the buttons need to be tall", "not wide")
  const row = (silk: string, key: string) => `<span class="mf-silk">${silk}</span>${online ? key.replace(' disabled', '') : key}`;
  const keys = KEYS.map(([l, t, on]) =>
    row(l === 'SUB' && on(z) ? `SUB ${SUB.exec(z.src)![1]}` : l, wink(`data-ls-src="${l}" data-ls-zone="${z.n}"`, on(z), `${l}: ${t}`, 'green'))).join('');
  const other = !KEYS.some(([, , on]) => on(z)) && z.src ? `<span class="ls-other" title="${esc(z.label || z.src)}">${dotName(z.label || z.src, 8, '', 'red')}</span>` : '';
  const tb = z.tb_src ? (z.tb_label || z.tb_src) : `its intercom key ZONE ${z.n}`;
  return `<section class="wbs-mod ls-mod${online ? '' : ' ir-idle'}" data-ls="${z.n}" aria-label="${esc(`M495 ${z.name}`)}">
    <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M495</span></div>
    <div class="mf-page ls-page">
      <span class="ls-name" data-ls-name="${z.n}" role="button" tabindex="0" title="${esc(`ZONE ${z.n}: ${z.name}. Click to name it`)}">${dotName(z.name, 8, '', 'yellow')}</span>
      <div class="ls-vu" data-ls-vu="${z.n}" title="${esc(`${z.out_flow}: what leaves for the loudspeakers`)}">${squareVuSvg(undefined, 'crop')}</div>
      <div class="ls-keys">${keys}</div>
      ${other}
      <div class="ls-keys ls-ctl">
        <div class="ls-dim"><div class="wr-pan ls-dim-knob" style="--rot:${dimRot(z.dim_db ?? -20)}deg">${ELMA_KNOB}
          <input type="range" class="wr-mix-pan" data-ls-dim="${z.n}" min="${DIM[0]}" max="${DIM[1]}" step="1" value="${z.dim_db ?? -20}" aria-label="${esc(`${z.name} DIM level`)}" title="${esc(`DIM LEVEL ${fmt(z.dim_db ?? -20)}: how much quieter DIM makes it (double-click: −20 dB)`)}"${online ? '' : ' disabled'}></div>
          <span class="mf-lbl">DIM LVL</span></div>
        ${row('MUTE', wink(`data-ls-k="mute" data-ls-zone="${z.n}"`, z.mute, 'MUTE (the relay; its LED lit)', true))}
        ${row('DIM', wink(`data-ls-k="dim" data-ls-zone="${z.n}"`, z.dim, `DIM ${fmt(z.dim_db ?? -20)}`))}
        ${row('MONO', wink(`data-ls-k="mono" data-ls-zone="${z.n}"`, z.mono, 'MONO'))}
        ${row('TALK', wink(`data-ls-talk="${z.n}"`, z.talk || !!z.keyed, `TALK (held): ${tb} to these loudspeakers, the programme dipped 15 dB`, true))}
      </div>
      <div class="wr-pan ls-level" style="--rot:${rot(z.level_db)}deg">${ELMA_KNOB}
        <input type="range" class="wr-mix-pan" data-ls-level="${z.n}" min="${LEVEL[0]}" max="${LEVEL[1]}" step="0.5" value="${z.level_db}" aria-label="${esc(`${z.name} level`)}" title="${esc(`LEVEL ${fmt(z.level_db)} (double-click: 0 dB)`)}"${online ? '' : ' disabled'}></div>
      <span class="mf-lbl">LEVEL</span>
    </div>
    <div class="wbs-mod-does">${esc(`ZONE ${z.n}`)}</div>
  </section>`;
}

export class LoudspeakersView {
  private zones: Zone[] = [];
  private online = false;
  private shape = '';
  private key = place();
  private held = false;
  private last = 0;

  constructor(private el: HTMLElement) {}

  build(): this {
    if (!document.getElementById('sqvu-defs')) document.body.insertAdjacentHTML('beforeend', SQVU_DEFS);
    new ShownTimer(100, () => void this.poll()).watch(this.el);
    shownFrames(this.el, () => this.paint());
    onPlacement(() => { if (place() !== this.key) { this.key = place(); this.shape = ''; void this.poll(); } });
    this.el.addEventListener('click', (e) => {
      const t = e.target as HTMLElement;
      const nm = t.closest<HTMLElement>('[data-ls-name]');
      if (nm) {
        const z = this.zones[+nm.dataset.lsName! - 1];
        openDotKeyboard({ title: `ZONE ${nm.dataset.lsName}`, value: z?.name ?? '', max: 8, words: this.zones.map((x) => x.name), done: (v) => this.post({ zone: +nm.dataset.lsName!, name: v }) });
        return;
      }
      const s = t.closest<HTMLElement>('[data-ls-src]');
      if (s) {
        const z = this.zones[+s.dataset.lsZone! - 1], k = KEYS.find(([l]) => l === s.dataset.lsSrc);
        if (z && k) this.set(z, { src: k[3](z) });
        return;
      }
      const b = t.closest<HTMLElement>('[data-ls-k]');
      if (b) {
        const z = this.zones[+b.dataset.lsZone! - 1], k = b.dataset.lsK as 'mute' | 'dim' | 'mono';
        if (z) this.set(z, { [k]: !z[k] });
      }
    });
    // TALK: held
    this.el.addEventListener('pointerdown', (e) => {
      const t = (e.target as HTMLElement).closest<HTMLElement>('[data-ls-talk]');
      if (!t) { if ((e.target as HTMLElement).closest('[data-ls-level], [data-ls-dim]')) this.held = true; return; }
      const z = this.zones[+t.dataset.lsTalk! - 1];
      if (!z) return;
      e.preventDefault();
      t.setPointerCapture(e.pointerId);
      this.set(z, { talk: true });
      // let go however the finger leaves (a cancelled touch never leaves TALK on)
      const up = () => { t.removeEventListener('pointerup', up); t.removeEventListener('pointercancel', up); this.set(z, { talk: false }); };
      t.addEventListener('pointerup', up);
      t.addEventListener('pointercancel', up);
    });
    for (const ev of ['pointerup', 'pointercancel'] as const) window.addEventListener(ev, () => { this.held = false; });
    this.el.addEventListener('input', (e) => {
      const dm = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-dim]');
      if (dm) {
        dm.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${dimRot(+dm.value)}deg`);
        this.post({ zone: +dm.dataset.lsDim!, dim_db: +dm.value });
        return;
      }
      const r = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-level]');
      if (!r) return;
      r.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${rot(+r.value)}deg`);
      const t = performance.now();
      if (t - this.last < 66) return;
      this.last = t;
      this.post({ zone: +r.dataset.lsLevel!, level_db: +r.value });
    });
    this.el.addEventListener('change', (e) => {
      const r = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-level]');
      if (r) this.post({ zone: +r.dataset.lsLevel!, level_db: +r.value });
    });
    this.el.addEventListener('dblclick', (e) => {
      const r = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-level]');
      if (r) { r.value = '0'; this.post({ zone: +r.dataset.lsLevel!, level_db: 0 }); }
      const dm = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-dim]');
      if (dm) { dm.value = '-20'; this.post({ zone: +dm.dataset.lsDim!, dim_db: -20 }); }
    });
    this.render();
    return this;
  }

  private set(z: Zone, body: Partial<Zone>): void {
    Object.assign(z, body);
    this.render();
    this.post({ zone: z.n, ...body });
  }

  private post(body: Record<string, unknown>): void {
    void fetch(`${DAEMON}/api/${this.key}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }).then(() => this.poll()).catch(() => {});
  }

  private busy = false;
  private async poll(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const d = await (await fetch(`${DAEMON}/api/${this.key}`, { cache: 'no-store' })).json();
      this.zones = Array.isArray(d.zones) ? d.zones : [];
      this.online = true;
    } catch {
      this.online = false;
    } finally {
      this.busy = false;
    }
    // the zones' names for the INTERCOM's MATRIX: told when they change (it draws only then, XTM#66, not every poll)
    const zones = JSON.stringify(this.zones.map((z) => z.name));
    try {
      if (localStorage.getItem(COMS_ZONES) !== zones) { localStorage.setItem(COMS_ZONES, zones); window.dispatchEvent(new Event('xtm-coms-zones')); }
    } catch { /* none */ }
    const shape = JSON.stringify([this.online, this.zones.map((z) => [z.name, z.src, z.label, z.tb_src, z.mute, z.dim, z.dim_db, z.mono, z.talk, z.keyed, z.level_db])]);
    if (shape !== this.shape && !this.held) { this.shape = shape; this.render(); }
  }

  private render(): void {
    const mods = this.zones.map((z) => m495(z, this.online));
    const empty = !this.zones.length
      ? `<section class="wbs-mod ls-mod ir-idle ls-none"><div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M495</span></div>
          <div class="mf-page ls-page">${dotName(this.online ? `${this.key.toUpperCase()}: NO ZONES` : 'NO TAP', 8, '', 'red')}</div><div class="wbs-mod-does">ZONES</div></section>`
      : '';
    // racks of ten, a second rack for zones 11 … 16
    const racks: string[] = [];
    for (let i = 0; i < Math.max(1, mods.length); i += RACK) racks.push(`<div class="wbs-bay mf-bay ls-bay">${mods.slice(i, i + RACK).join('') || empty}</div>`);
    this.el.innerHTML = racks.join('');
  }

  private paint(): void {
    this.el.querySelectorAll<HTMLElement>('[data-ls-vu]').forEach((v) => {
      const z = this.zones[+v.dataset.lsVu! - 1], n = v.querySelector('.ir-vusq-needle');
      const d = this.online && z?.out_dbfs?.length ? Math.max(...z.out_dbfs) : -120;
      if (n) moveDial(n, d + 20);
    });
  }
}
