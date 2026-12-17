/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * LOUDSPEAKERS (MONITORING drop-up): the PA zones of the place, one M495 Stereo Monitor Module each.
 *
 * Why: the user asked for a monitor controller for each zone (user, 2026-12-10: "in a stadium you may have 30
 * zones", "call it 16 zones", "we should have a monitor controller for each zone", "a zone can receive any of the 8
 * sub groups", "and has a talk back input", "each outspeaker M495 needs a key on the intercom"). src/app.ts mounts
 * this view.
 *
 * The M495 (1975|8, MODULES.MONITORING.M495-Stereo-Monitor-Module) has five interlocked stereo source keys, a stereo
 * level, MUTE with its LED, and a talkback input on the left channel. Here, from top to bottom:
 * - The name of the zone (yellow, the user's). Eight characters, the width of the module.
 * - Its square VU.
 * - The five keys MIX · MST · M1 · M2 · SUB. Press SUB again for the next sub group (1 … 8).
 * - MUTE · DIM · MONO, and TALK (held; it is also lit while the intercom key ZONE<n> of the zone carries a voice).
 * - DIM LEVEL (−40 … −3 dB), at the right of MUTE · DIM · MONO · TALK; their names are between the keys and the knob.
 * - AMB under DIM LVL: the zone's M417 Ambient Compensator (Ambient-Compensator.WBSps.ca; DSP Modules Audit 2026-12-13,
 *   2026|59, XTM#121: "each venue PA zone"). A sensing microphone in the zone raises its programme as the crowd rises.
 *   The key: in / out (green, lit while it compensates); its name opens the red list: CONT or GATED, then the sensing
 *   microphone. With no microphone the key opens the list.
 * - LEVEL.
 *
 * The LIMITER of the M466 is at the left of the five source keys (user, 2026-12-12: "these need a limiter built in...
 * so add the limiter functions and knobs from the M466"). From the top: the LIMIT 12 / 6 lamps, LIMIT THLD (yellow,
 * 0 … +20, 0 = −20 dBFS), the LIM lamp over the red LIM key, RLS (yellow, 0.1 … 5 s). The names are the M466's. It is
 * the last thing before the loudspeakers (the Tap's venues limiter.rs). The lamps follow lim_gr_db on each frame.
 *
 * The keys are at the right edge, each with its name on its left (user, 2026-12-12: "on the right with text on the
 * left of the button").
 *
 * Tap: PLACE.STAGE.WBSps.ca/rust/venues zones.rs, /api/<place> {zone: n, …}. The placement on the map is the place.
 * The face imports the Elma knob and the wink key through the XTM shell (src/modules/elma-knob.ts, src/modules/wink.ts).
 */

import { ShownTimer, shownFrames } from '../../../../src/modules/visible-loop';
import { squareVuSvg, moveDial, SQVU_DEFS } from '../../../../src/modules/square-vu';
import { dotName } from '../../../../src/views/xtm/lib/dot-name';
import { openDotKeyboard } from '../../../../src/views/xtm/lib/dot-keyboard';
import { ELMA_GAIN } from '../../../../src/modules/elma-knob';
import { elmaKnobSvg } from '../../../../src/modules/insert-rack';
import { wink } from '../../../../src/modules/wink';
import { onPlacement } from '../../../../src/modules/venue/current';
import { tapBase } from '../../../../src/core/tap-base';
import { racks } from '../../../../src/audio/engine/racks';
import { openDotMenu, dotMenuOpenFrom, closeDotMenu, type DotChoice } from '../../../../src/views/xtm/lib/dot-select';

/** The Tap's address. */
const DAEMON = tapBase();
/** The key of the picked placement in localStorage. */
const PLACE_KEY = 'xtm.placement.v1';
/** The key of the zone names, for the ZONE keys of the intercom (COMS.WBSps.ca web/index.ts zoneName). */
const COMS_ZONES = 'xtm.coms.zones';
/** The range of LEVEL, in dB. */
const LEVEL: [number, number] = [-60, 10];
/** The number of modules in one rack. */
const RACK = 10;

/** One zone, as GET /api/<place> gives it (zones[]). */
export interface Zone {
  n: number; name: string; src: string; label: string; tb_src: string; tb_label: string; level_db: number;
  mute: boolean; dim: boolean; dim_db?: number; mono: boolean; talk: boolean; keyed?: boolean; key_flow?: string; out_flow: string; out_dbfs: number[];
  /** The LIMITER (the M466's): LIM, LIMIT THLD (panel dB, 0 = −20 dBFS), RLS (s), its gain reduction and lamps. */
  lim?: boolean; lim_thld_db?: number; lim_rls_s?: number; lim_gr_db?: number; lim_led?: boolean; led6?: boolean; led12?: boolean;
  /** RMS, the M466R before it (XTM.WBSps.ca#139): in, RMS THLD (dBFS RMS), RMS WIN (s), its gain reduction and lamp. */
  rms?: boolean; rms_thld_db?: number; rms_win_s?: number; rms_gr_db?: number; rms_led?: boolean;
  /** AMB, the M417: in, its sensing microphone (flow) and label, its settings (mode 0 CONT / 1 GATED …), its gain now. */
  amb?: boolean; amb_src?: string; amb_label?: string; amb_settings?: { mode?: number }; amb_gain_db?: number; amb_noise_db?: number;
}

/** Escapes text for HTML. Why: names and labels go into innerHTML. */
const esc = (v: unknown): string => String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));
/** Gives the key of the picked place (default: stage). Why: the zones belong to the picked place. */
const place = (): string => { try { return localStorage.getItem(PLACE_KEY) || 'stage'; } catch { return 'stage'; } };
/** Gives the rotation of the LEVEL knob for a level, in degrees (−135 … +135). */
const rot = (db: number) => ((Math.max(LEVEL[0], Math.min(LEVEL[1], db)) - LEVEL[0]) / (LEVEL[1] - LEVEL[0])) * 270 - 135;
/** The range of DIM LEVEL, in dB: how much quieter DIM makes the zone (user, 2026-12-12: "Dim needs a dim level as well"). */
const DIM: [number, number] = [-40, -3];
/** Gives the rotation of the DIM LEVEL knob, in degrees. */
const dimRot = (db: number) => ((Math.max(DIM[0], Math.min(DIM[1], db)) - DIM[0]) / (DIM[1] - DIM[0])) * 270 - 135;
/** The range of LIMIT THLD on the panel, in dB, as on the M466 (0 = −20 dBFS). */
const THLD: [number, number] = [0, 20];
/** The LIMIT THLD of a new zone (the Tap's limiter.rs THLD0): +18, −2 dBFS. */
const THLD0 = 18;
/** The range and new-zone value of RMS THLD, dBFS RMS (the Tap's limiter.rs RMS_THLD_RANGE, RMS_THLD0). */
const RMS_THLD: [number, number] = [-40, 0];
const RMS_THLD0 = -10;
/** Gives the knob angle of an RMS THLD. Why: the knob shows the Tap's value. */
const rmsRot = (db: number) => ((Math.max(RMS_THLD[0], Math.min(RMS_THLD[1], db)) - RMS_THLD[0]) / (RMS_THLD[1] - RMS_THLD[0])) * 270 - 135;
/** The range of RLS, in seconds, as on the M466 (a log knob). */
const RLS: [number, number] = [0.1, 5];
/** Gives the rotation of the LIMIT THLD knob, in degrees. */
const thldRot = (db: number) => ((Math.max(THLD[0], Math.min(THLD[1], db)) - THLD[0]) / (THLD[1] - THLD[0])) * 270 - 135;
/** Gives where RLS is on its log knob, 0 … 1. Why: the M466's RLS is a log knob (M466.ts `log: true`). */
const rlsT = (s: number) => Math.log(Math.max(RLS[0], Math.min(RLS[1], s)) / RLS[0]) / Math.log(RLS[1] / RLS[0]);
/** Gives the RLS for a place 0 … 1 on its knob, in seconds (two digits). */
const rlsOf = (t: number) => +(RLS[0] * (RLS[1] / RLS[0]) ** t).toFixed(2);
/** Formats LIMIT THLD: "+18 (−2 dBFS)". */
const fmtThld = (db: number) => `+${db} (${db - 20 === 0 ? '0' : `−${20 - db}`} dBFS)`;

/** Formats a level: "OFF" or "+1.5 dB". */
const fmt = (db: number) => (db <= LEVEL[0] ? 'OFF' : `${db > 0 ? '+' : ''}${db.toFixed(1)} dB`);

/** Matches a sub group flow, wbs-faders-s1 … s8. */
const SUB = /^wbs-faders-s([1-8])$/;
/** The five source keys: name, title, is it on, and the source that a press sets. */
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

/** Gives the M495 of zone `z`. `online`: the Tap answers. data-bs-flow: the circuit board finds the zone's device by its flow. Why: render draws one for each zone. */
function m495(z: Zone, online: boolean): string {
  // Tall wink keys, each with its name on the panel to its left (user, 2026-12-10: "these need their input labels on
  // the left of the buttons", "the buttons need to be tall", "not wide").
  const row = (silk: string, key: string) => `<span class="mf-silk">${silk}</span>${online ? key.replace(' disabled', '') : key}`;
  // MUTE · DIM · MONO · TALK: each name on the panel to the right of its key (user, 2026-12-12: "text on the right
  // side of the button"). DIM LVL stays at the far right (user, 2026-12-12: "other side").
  const rowR = (silk: string, key: string) => `${online ? key.replace(' disabled', '') : key}<span class="mf-silk">${silk}</span>`;
  const keys = KEYS.map(([l, t, on]) =>
    row(l === 'SUB' && on(z) ? `SUB ${SUB.exec(z.src)![1]}` : l, wink(`data-ls-src="${l}" data-ls-zone="${z.n}"`, on(z), `${l}: ${t}`, 'green'))).join('');
  const other = !KEYS.some(([, , on]) => on(z)) && z.src ? `<span class="ls-other" title="${esc(z.label || z.src)}">${dotName(z.label || z.src, 8, '', 'red')}</span>` : '';
  const tb = z.tb_src ? (z.tb_label || z.tb_src) : `the M718P PAGING ZONE ${z.n} (its pages, else its intercom key ZONE ${z.n})`;
  // The LIMITER, as on the M466: yellow knobs, the red LIM key under its lamp, the LIMIT 12 / 6 lamps.
  const thld = z.lim_thld_db ?? THLD0, rls = z.lim_rls_s ?? 0.5, off = online ? '' : ' disabled';
  const limWink = wink(`data-ls-k="lim" data-ls-zone="${z.n}"`, z.lim ?? true, 'LIM: the limiter in (out: no limiter)', true);
  const limKey = online ? limWink.replace(' disabled', '') : limWink;
  // RMS: the M466R RMS Limiter before LIM, the slow (thermal) limit (XTM.WBSps.ca#139); out until pressed in.
  const rmsT = z.rms_thld_db ?? RMS_THLD0;
  const rmsWink = wink(`data-ls-k="rms" data-ls-zone="${z.n}"`, !!z.rms, 'RMS: the slow RMS limiter in, before LIM (the loudspeakers\' long-term power)', true);
  const lamp = (k: string, colour: string, title: string) => `<i class="ir-led ir-led-${colour}" data-ls-lamp="${k}" title="${esc(title)}"></i>`;
  const limiter = `<div class="ls-lim">
        <span class="ls-lim-leds">${lamp('led12', 'amber', 'LIMIT 12: it takes 12 dB or more')}<b>12</b>${lamp('led6', 'green', 'LIMIT 6: it takes 6 dB or more')}<b>6</b></span>
        <span class="mf-lbl">LIMIT</span>
        <div class="wr-pan ls-lim-knob" style="--rot:${thldRot(thld)}deg"><span class="wr-elma ir-knob">${elmaKnobSvg('yellow')}</span>
          <input type="range" class="wr-mix-pan" data-ls-thld="${z.n}" min="${THLD[0]}" max="${THLD[1]}" step="0.5" value="${thld}" aria-label="${esc(`${z.name} LIMIT THLD`)}" title="${esc(`LIMIT THLD ${fmtThld(thld)}: the loudspeakers never get more (double-click: +${THLD0})`)}"${off}></div>
        <span class="mf-lbl">LIMIT THLD</span>
        <span class="ls-rms"><span class="ls-lim-key">${lamp('lim_led', 'red', 'LIM: the limiter is taking 1 dB or more')}${limKey}</span>
          <span class="ls-lim-key">${lamp('rms_led', 'red', 'RMS: the RMS limiter is taking 1 dB or more')}${online ? rmsWink.replace(' disabled', '') : rmsWink}</span></span>
        <span class="ls-rms"><span class="mf-lbl">LIM</span><span class="mf-lbl">RMS</span></span>
        <span class="ls-rms"><span class="wr-pan ls-lim-knob" style="--rot:${rlsT(rls) * 270 - 135}deg"><span class="wr-elma ir-knob">${elmaKnobSvg('yellow')}</span>
          <input type="range" class="wr-mix-pan" data-ls-rls="${z.n}" min="0" max="1" step="0.01" value="${rlsT(rls).toFixed(2)}" aria-label="${esc(`${z.name} limiter RLS`)}" title="${esc(`RLS ${rls} s: the limiter's release (double-click: 0.5 s)`)}"${off}></span>
          <span class="wr-pan ls-lim-knob" style="--rot:${rmsRot(rmsT)}deg"><span class="wr-elma ir-knob">${elmaKnobSvg('yellow')}</span>
          <input type="range" class="wr-mix-pan" data-ls-rmst="${z.n}" min="${RMS_THLD[0]}" max="${RMS_THLD[1]}" step="0.5" value="${rmsT}" aria-label="${esc(`${z.name} RMS THLD`)}" title="${esc(`RMS THLD ${rmsT} dBFS RMS over ${z.rms_win_s ?? 1} s: the loudspeakers' long-term power (double-click: ${RMS_THLD0})`)}"${off}></span></span>
        <span class="ls-rms"><span class="mf-lbl">RLS</span><span class="mf-lbl">THLD</span></span>
      </div>`;
  return `<section class="wbs-mod ls-mod${online ? '' : ' ir-idle'}" data-ls="${z.n}" data-bs-flow="${esc(z.out_flow)}" aria-label="${esc(`M495 ${z.name}`)}">
    <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M495</span></div>
    <div class="mf-page ls-page">
      <span class="ls-name" data-ls-name="${z.n}" role="button" tabindex="0" title="${esc(`ZONE ${z.n}: ${z.name}. Click to name it`)}">${dotName(z.name, 8, '', 'yellow')}</span>
      <div class="ls-vu" data-ls-vu="${z.n}" title="${esc(`${z.out_flow}: what leaves for the loudspeakers`)}">${squareVuSvg(undefined, 'crop')}</div>
      <div class="ls-keys ls-src">${limiter}${keys}</div>
      ${other}
      <div class="ls-keys ls-ctl">
        <div class="ls-dim"><div class="wr-pan ls-dim-knob" style="--rot:${dimRot(z.dim_db ?? -20)}deg">${ELMA_GAIN}
          <input type="range" class="wr-mix-pan" data-ls-dim="${z.n}" min="${DIM[0]}" max="${DIM[1]}" step="1" value="${z.dim_db ?? -20}" aria-label="${esc(`${z.name} DIM level`)}" title="${esc(`DIM LEVEL ${fmt(z.dim_db ?? -20)}: how much quieter DIM makes it (double-click: −20 dB)`)}"${online ? '' : ' disabled'}></div>
          <span class="mf-lbl">DIM LVL</span>${ambKey(z, online)}</div>
        ${rowR('MUTE', wink(`data-ls-k="mute" data-ls-zone="${z.n}"`, z.mute, 'MUTE (the relay; its LED lit)', true))}
        ${rowR('DIM', wink(`data-ls-k="dim" data-ls-zone="${z.n}"`, z.dim, `DIM ${fmt(z.dim_db ?? -20)}`))}
        ${rowR('MONO', wink(`data-ls-k="mono" data-ls-zone="${z.n}"`, z.mono, 'MONO'))}
        ${rowR('TALK', wink(`data-ls-talk="${z.n}"`, z.talk || !!z.keyed, `TALK (held): ${tb} to these loudspeakers, the programme dipped 15 dB`, true))}
      </div>
      <div class="wr-pan ls-level" style="--rot:${rot(z.level_db)}deg">${ELMA_GAIN}
        <input type="range" class="wr-mix-pan" data-ls-level="${z.n}" min="${LEVEL[0]}" max="${LEVEL[1]}" step="0.5" value="${z.level_db}" aria-label="${esc(`${z.name} level`)}" title="${esc(`LEVEL ${fmt(z.level_db)} (double-click: 0 dB)`)}"${online ? '' : ' disabled'}></div>
      <span class="mf-lbl">LEVEL</span>
    </div>
    <div class="wbs-mod-does">${esc(`ZONE ${z.n}`)}</div>
  </section>`;
}

/**
 * Gives the AMB key of zone `z` (lit green while the M417 compensates) over its name, which opens the list.
 *
 * Why: the M417 of each zone (XTM#121) sits under DIM LVL, in the column's free height (no row added: the module keeps
 * its height); its mode and sensing microphone are picked from one red list.
 */
function ambKey(z: Zone, online: boolean): string {
  const gated = z.amb_settings?.mode === 1;
  const mic = z.amb_src ? (z.amb_label || z.amb_src) : 'no sensing microphone';
  const gain = z.amb && z.amb_src ? `, +${(z.amb_gain_db ?? 0).toFixed(1)} dB now` : '';
  const title = `AMB (M417 Ambient Compensator): ${gated ? 'GATED' : 'CONT'}, ${mic}${gain}. The name: CONT / GATED and the microphone`;
  const key = wink(`data-ls-amb="${z.n}"`, !!z.amb && !!z.amb_src, title, 'green');
  return `<span class="ls-amb">${online ? key.replace(' disabled', '') : key}<span class="mf-lbl ls-amb-pick" data-ls-amb-pick="${z.n}" role="button" tabindex="0" title="${esc(title)}">${gated ? 'AMB G' : 'AMB'}</span></span>`;
}

/**
 * The LOUDSPEAKERS view: one M495 for each zone of the picked place, in racks of ten.
 *
 * Why: src/app.ts mounts it under MONITORING → LOUDSPEAKERS.
 */
export class LoudspeakersView {
  private zones: Zone[] = [];
  private online = false;
  private shape = '';
  private key = place();
  private held = false;
  private last = 0;

  constructor(private el: HTMLElement) {}

  /** Connects the poll, the paint and the events, and draws the view. Why: src/app.ts calls it one time. */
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
      const ap = t.closest<HTMLElement>('[data-ls-amb-pick]');
      const ak = t.closest<HTMLElement>('[data-ls-amb]');
      if (ap || ak) {
        const z = this.zones[+(ap?.dataset.lsAmbPick ?? ak!.dataset.lsAmb!) - 1];
        if (!z || !this.online) return;
        if (ak && z.amb_src) { this.set(z, { amb: !z.amb }); return; }
        this.ambMenu(ap ?? ak!, z);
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
        const z = this.zones[+b.dataset.lsZone! - 1], k = b.dataset.lsK as 'mute' | 'dim' | 'mono' | 'lim' | 'rms';
        // LIM is in until it is pressed out (a Tap without the limiter gives no `lim`).
        if (z) this.set(z, { [k]: !(z[k] ?? k === 'lim') });
      }
    });
    // TALK: held.
    this.el.addEventListener('pointerdown', (e) => {
      const t = (e.target as HTMLElement).closest<HTMLElement>('[data-ls-talk]');
      if (!t) { if ((e.target as HTMLElement).closest('[data-ls-level], [data-ls-dim], [data-ls-thld], [data-ls-rls], [data-ls-rmst]')) this.held = true; return; }
      const z = this.zones[+t.dataset.lsTalk! - 1];
      if (!z) return;
      e.preventDefault();
      t.setPointerCapture(e.pointerId);
      this.set(z, { talk: true });
      // Let go on each way that the finger leaves. A cancelled touch must not leave TALK on.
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
      const th = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-thld]');
      if (th) {
        th.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${thldRot(+th.value)}deg`);
        this.post({ zone: +th.dataset.lsThld!, lim_thld_db: +th.value });
        return;
      }
      const rt = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-rmst]');
      if (rt) {
        rt.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${rmsRot(+rt.value)}deg`);
        this.post({ zone: +rt.dataset.lsRmst!, rms_thld_db: +rt.value });
        return;
      }
      const rl = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-rls]');
      if (rl) {
        rl.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${+rl.value * 270 - 135}deg`);
        this.post({ zone: +rl.dataset.lsRls!, lim_rls_s: rlsOf(+rl.value) });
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
      const th = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-thld]');
      if (th) { th.value = String(THLD0); this.post({ zone: +th.dataset.lsThld!, lim_thld_db: THLD0 }); }
      const rl = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-rls]');
      if (rl) { rl.value = rlsT(0.5).toFixed(2); this.post({ zone: +rl.dataset.lsRls!, lim_rls_s: 0.5 }); }
      const rt = (e.target as HTMLElement).closest<HTMLInputElement>('[data-ls-rmst]');
      if (rt) { rt.value = String(RMS_THLD0); this.post({ zone: +rt.dataset.lsRmst!, rms_thld_db: RMS_THLD0 }); }
    });
    this.render();
    return this;
  }

  /**
   * Opens the AMB list of zone `z` under `at`: CONT, GATED, then the sensing microphones (every flow but the zones').
   *
   * Why: one red list for the two things the M495 has no room for (XTM#121).
   */
  private ambMenu(at: HTMLElement, z: Zone): void {
    if (dotMenuOpenFrom(at)) { closeDotMenu(); return; }
    const gated = z.amb_settings?.mode === 1;
    const choices: DotChoice[] = [
      { value: 'mode:0', label: `${gated ? '' : '> '}CONT`, group: 'AMB MODE', title: 'follows the crowd all the time (the loudspeaker heard in the microphone taken out)' },
      { value: 'mode:1', label: `${gated ? '> ' : ''}GATED`, group: 'AMB MODE', title: 'samples the crowd only in the programme\'s pauses' },
      { value: 'src:', label: 'NO MICROPHONE', group: 'SENSING MICROPHONE' },
      ...racks.flows.filter((f) => !/-zone-\d+$/.test(f.id)).map((f) => ({ value: `src:${f.id}`, label: `${f.label || f.id}${f.channels ? ` (${f.channels})` : ''}`, group: 'SENSING MICROPHONE', title: f.id })),
    ];
    openDotMenu(at, choices, `src:${z.amb_src ?? ''}`, (v) => {
      if (v.startsWith('mode:')) this.set(z, { amb_settings: { ...(z.amb_settings ?? {}), mode: +v.slice(5) } });
      // a microphone picked switches AMB in; none switches it out
      else this.set(z, { amb_src: v.slice(4), amb: !!v.slice(4) });
    }, undefined, `ZONE ${z.n} AMB`);
  }

  /** Changes a zone: it shows the change at once and sends it. */
  private set(z: Zone, body: Partial<Zone>): void {
    Object.assign(z, body);
    this.render();
    this.post({ zone: z.n, ...body });
  }

  /** Sends a POST /api/<place>, then polls. It ignores errors. */
  private post(body: Record<string, unknown>): void {
    void fetch(`${DAEMON}/api/${this.key}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }).then(() => this.poll()).catch(() => {});
  }

  private busy = false;
  /**
   * Reads GET /api/<place> and its zones. It tells the intercom the zone names when they change.
   *
   * Why: the view shows the Tap's zones. It draws again only on a change of shape, and not during a knob drag.
   */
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
    // The zone names for the MATRIX of the INTERCOM. Tell it only when they change (it draws only then, XTM#66).
    const zones = JSON.stringify(this.zones.map((z) => z.name));
    try {
      if (localStorage.getItem(COMS_ZONES) !== zones) { localStorage.setItem(COMS_ZONES, zones); window.dispatchEvent(new Event('xtm-coms-zones')); }
    } catch { /* none */ }
    const shape = JSON.stringify([this.online, this.zones.map((z) => [z.name, z.src, z.label, z.tb_src, z.mute, z.dim, z.dim_db, z.mono, z.talk, z.keyed, z.level_db, z.lim, z.lim_thld_db, z.lim_rls_s, z.rms, z.rms_thld_db, z.amb, z.amb_src, z.amb_label, z.amb_settings?.mode])]);
    if (shape !== this.shape && !this.held) { this.shape = shape; this.render(); }
  }

  /** Draws the M495s in racks of ten, or one red module when there are no zones or no Tap. */
  private render(): void {
    const mods = this.zones.map((z) => m495(z, this.online));
    const empty = !this.zones.length
      ? `<section class="wbs-mod ls-mod ir-idle ls-none"><div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M495</span></div>
          <div class="mf-page ls-page">${dotName(this.online ? `${this.key.toUpperCase()}: NO ZONES` : 'NO TAP', 8, '', 'red')}</div><div class="wbs-mod-does">ZONES</div></section>`
      : '';
    // Racks of ten: a second rack for zones 11 … 16.
    const racks: string[] = [];
    for (let i = 0; i < Math.max(1, mods.length); i += RACK) racks.push(`<div class="wbs-bay mf-bay ls-bay">${mods.slice(i, i + RACK).join('') || empty}</div>`);
    this.el.innerHTML = racks.join('');
  }

  /** Moves the VU of each zone and lights its limiter lamps on each frame. 0 VU is −20 dBFS. */
  private paint(): void {
    // The lamps change too often to draw the module again: only their `lit` (if it glows it goes).
    this.el.querySelectorAll<HTMLElement>('[data-ls-lamp]').forEach((l) => {
      const z = this.zones[+(l.closest<HTMLElement>('[data-ls]')?.dataset.ls ?? 0) - 1], k = l.dataset.lsLamp as 'lim_led' | 'led6' | 'led12' | 'rms_led';
      l.classList.toggle('lit', this.online && !!z?.[k]);
    });
    this.el.querySelectorAll<HTMLElement>('[data-ls-vu]').forEach((v) => {
      const z = this.zones[+v.dataset.lsVu! - 1], n = v.querySelector('.ir-vusq-needle');
      const d = this.online && z?.out_dbfs?.length ? Math.max(...z.out_dbfs) : -120;
      if (n) moveDial(n, d + 20);
    });
  }
}
