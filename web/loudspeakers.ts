/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * LOUDSPEAKERS (MONITORING drop-up): the PA (Public Address) zones of the place, one M495 Stereo Monitor Module each.
 *
 * Why: the user asked for a monitor controller for each zone (user, 2026-12-10: "in a stadium you may have 30
 * zones", "call it 16 zones", "we should have a monitor controller for each zone", "a zone can receive any of the 8
 * sub groups", "and has a talk back input", "each outspeaker M495 needs a key on the intercom"). src/app.ts mounts
 * this view.
 *
 * The M495 (1975|8, MODULES.MONITORING.M495-Stereo-Monitor-Module) has five interlocked stereo source keys, a stereo
 * level, MUTE with its LED, and a talkback input on the left channel. Here, from top to bottom:
 * - The name of the zone (yellow, the user's). Eight characters, the width of the module.
 * - Its square VU (Volume Unit) meter.
 * - The five keys MIX · MST · M1 · M2 · SUB. Press SUB again for the next sub group (1 … 8).
 * - MUTE · DIM · MONO, and TALK (held; it is also lit while the intercom key ZONE<n> of the zone carries a voice).
 * - DIM LEVEL (−40 … −3 decibels), at the right of MUTE · DIM · MONO · TALK; their names are between the keys and the knob.
 * - `AMB` under `DIM LVL`: the zone's M417 Ambient Compensator (Ambient-Compensator.WBSps.ca; DSP (Digital Signal
 *   Processing) Modules Audit 2026-12-13, 2026|59, XTM (Ward-Beck XTM console) issue 121: "each venue PA zone"). A sensing microphone in the zone raises its programme as the crowd rises.
 *   The key: in / out (green, lit while it compensates); its name opens the red list: CONT or GATED, then the sensing
 *   microphone. With no microphone the key opens the list.
 * - LEVEL.
 *
 * The LIMITER of the M466 is at the left of the five source keys (user, 2026-12-12: "these need a limiter built in...
 * so add the limiter functions and knobs from the M466"). From the top: the LIMIT 12 / 6 lamps, `LIMIT THLD` (the
 * threshold, yellow, 0 … +20, 0 = −20 dBFS), the `LIM` lamp over the red `LIM` key, `RLS` (the release, yellow,
 * 0.1 … 5 seconds). The names are the M466's. It is the last thing before the loudspeakers (the Tap's venues
 * limiter.rs). The lamps follow `lim_gr_db` on each frame.
 *
 * The keys are at the right edge, each with its name on its left (user, 2026-12-12: "on the right with text on the
 * left of the button").
 *
 * Tap: SUB MODULE - ENGINE.PLACE.WBSps.ca/rust/venues zones.rs, /api/<place> {zone: n, …}. The placement on the map is the place.
 * The face imports the Elma knob and the wink key through the XTM shell (src/modules/elma-knob.ts, src/modules/wink.ts).
 */

import { ShownTimer, shownFrames } from '../../../../src/modules/visible-loop';
import { squareVuSvg, moveDial, SQVU_DEFINITIONS } from '../../../../src/modules/square-vu';
import { dotName } from '../../../../src/views/xtm/lib/dot-name';
import { openDotKeyboard } from '../../../../src/views/xtm/lib/dot-keyboard';
import { ELMA_GAIN } from '../../../../src/modules/elma-knob';
import { elmaKnobSvg } from '../../../../src/modules/insert-rack';
import { wink } from '../../../../src/modules/wink';
import { onPlacement } from '../../../../src/modules/venue/current';
import { tapBase } from '../../../../src/core/tap-base';
import { tapOrHold } from '../../../../src/core/tap-or-hold';
import { racks } from '../../../../src/audio/engine/racks';
import { openDotMenu, dotMenuOpenFrom, closeDotMenu, type DotChoice } from '../../../../src/views/xtm/lib/dot-select';
import { escapeMarkup } from '../../../../src/core/escape-markup';

/** The Tap's address. */
const DAEMON = tapBase();
/** The key of the picked placement in localStorage. */
const PLACE_KEY = 'xtm.placement.v1';
/** The key of the zone names, for the ZONE keys of the intercom (COMS.WBSps.ca web/index.ts zoneName). */
const COMS_ZONES = 'xtm.coms.zones';
/** The range of LEVEL, in decibels. */
const LEVEL: [number, number] = [-60, 10];
/** The number of modules in one rack. */
const RACK = 10;

/** One zone, as GET /api/<place> gives it (zones[]). */
export interface Zone {
  n: number; name: string; src: string; label: string; tb_src: string; tb_label: string; level_db: number;
  mute: boolean; dim: boolean; dim_db?: number; mono: boolean; talk: boolean; keyed?: boolean; key_flow?: string; out_flow: string; out_dbfs: number[];
  /** The LIMITER (the M466's): `LIM`, `LIMIT THLD` (panel decibels, 0 = −20 dBFS), `RLS` (seconds), its gain reduction and lamps. */
  lim?: boolean; lim_thld_db?: number; lim_rls_s?: number; lim_gr_db?: number; lim_led?: boolean; led6?: boolean; led12?: boolean;
  /** RMS (Root Mean Square), the M466R before it (XTM.WBSps.ca#139): in, `RMS THLD` (dBFS RMS), `RMS WIN` (seconds), its gain reduction and lamp. */
  rms?: boolean; rms_thld_db?: number; rms_win_s?: number; rms_gr_db?: number; rms_led?: boolean;
  /** `AMB`, the M417: in, its sensing microphone (flow) and label, its settings (mode 0 CONT / 1 GATED …), its gain now. */
  amb?: boolean; amb_src?: string; amb_label?: string; amb_settings?: { mode?: number }; amb_gain_db?: number; amb_noise_db?: number;
}

/** Gives the key of the picked place (default: stage). Why: the zones belong to the picked place. */
const place = (): string => { try { return localStorage.getItem(PLACE_KEY) || 'stage'; } catch { return 'stage'; } };
/** Gives the rotation of the LEVEL knob for a level, in degrees (−135 … +135). */
const levelAngle = (decibels: number) => ((Math.max(LEVEL[0], Math.min(LEVEL[1], decibels)) - LEVEL[0]) / (LEVEL[1] - LEVEL[0])) * 270 - 135;
/** The range of DIM LEVEL, in decibels: how much quieter DIM makes the zone (user, 2026-12-12: "Dim needs a dim level as well"). */
const DIM: [number, number] = [-40, -3];
/** Gives the rotation of the DIM LEVEL knob, in degrees. */
const dimAngle = (decibels: number) => ((Math.max(DIM[0], Math.min(DIM[1], decibels)) - DIM[0]) / (DIM[1] - DIM[0])) * 270 - 135;
/** The range of the limiter threshold (`LIMIT THLD`) on the panel, in decibels, as on the M466 (0 = −20 dBFS). */
const THRESHOLD_RANGE: [number, number] = [0, 20];
/** The limiter threshold of a new zone (the Tap's limiter.rs threshold default): +18, −2 dBFS. */
const THRESHOLD_DEFAULT = 18;
/** The range and new-zone value of the RMS threshold (`RMS THLD`), dBFS RMS (the Tap's limiter.rs RMS threshold range and default). */
const RMS_THRESHOLD_RANGE: [number, number] = [-40, 0];
const RMS_THRESHOLD_DEFAULT = -10;
/** Gives the knob angle of an RMS threshold. Why: the knob shows the Tap's value. */
const rmsThresholdAngle = (decibels: number) => ((Math.max(RMS_THRESHOLD_RANGE[0], Math.min(RMS_THRESHOLD_RANGE[1], decibels)) - RMS_THRESHOLD_RANGE[0]) / (RMS_THRESHOLD_RANGE[1] - RMS_THRESHOLD_RANGE[0])) * 270 - 135;
/** The range of the release (`RLS`), in seconds, as on the M466 (a logarithmic knob). */
const RELEASE_RANGE: [number, number] = [0.1, 5];
/** Gives the rotation of the limiter threshold knob, in degrees. */
const thresholdAngle = (decibels: number) => ((Math.max(THRESHOLD_RANGE[0], Math.min(THRESHOLD_RANGE[1], decibels)) - THRESHOLD_RANGE[0]) / (THRESHOLD_RANGE[1] - THRESHOLD_RANGE[0])) * 270 - 135;
/** Gives where a release is on its logarithmic knob, 0 … 1. Why: the M466's release is a logarithmic knob (M466.ts `log: true`). */
const releaseTravel = (seconds: number) => Math.log(Math.max(RELEASE_RANGE[0], Math.min(RELEASE_RANGE[1], seconds)) / RELEASE_RANGE[0]) / Math.log(RELEASE_RANGE[1] / RELEASE_RANGE[0]);
/** Gives the release for a travel 0 … 1 of its knob, in seconds (two digits). */
const releaseOf = (travel: number) => +(RELEASE_RANGE[0] * (RELEASE_RANGE[1] / RELEASE_RANGE[0]) ** travel).toFixed(2);
/** Formats a limiter threshold: `+18 (−2 dBFS)`. */
const formatThreshold = (decibels: number) => `+${decibels} (${decibels - 20 === 0 ? '0' : `−${20 - decibels}`} dBFS)`;

/** Formats a level: `OFF` or `+1.5 dB`. */
const formatLevel = (decibels: number) => (decibels <= LEVEL[0] ? 'OFF' : `${decibels > 0 ? '+' : ''}${decibels.toFixed(1)} dB`);

/** Matches a sub group flow, wbs-faders-s1 … s8. */
const SUB = /^wbs-faders-s([1-8])$/;
/** The five source keys: name, title, is it on, and the source that a press sets. */
const KEYS: [string, string, (zone: Zone) => boolean, (zone: Zone) => string][] = [
  ['MIX', 'the place\'s own mix', (zone) => zone.src === 'mix', () => 'mix'],
  ['MST', 'the console\'s MASTER (M1 + M2)', (zone) => zone.src === 'wbs-faders-master', () => 'wbs-faders-master'],
  ['M1', 'MASTER 1 alone', (zone) => zone.src === 'wbs-faders-master#1', () => 'wbs-faders-master#1'],
  ['M2', 'MASTER 2 alone', (zone) => zone.src === 'wbs-faders-master#2', () => 'wbs-faders-master#2'],
  ['SUB', 'a sub group (pressed again: the next, 1 … 8)', (zone) => SUB.test(zone.src), (zone) => {
    const subGroupMatch = SUB.exec(zone.src);
    return `wbs-faders-s${subGroupMatch ? (+subGroupMatch[1]! % 8) + 1 : 1}`;
  }],
];

/** Gives the M495 of zone `zone`. `online`: the Tap answers. data-bs-flow: the circuit board finds the zone's device by its flow. Why: render draws one for each zone. */
function zoneModuleHtml(zone: Zone, online: boolean): string {
  // Tall wink keys, each with its name on the panel to its left (user, 2026-12-10: "these need their input labels on
  // the left of the buttons", "the buttons need to be tall", "not wide").
  const row = (silk: string, key: string) => `<span class="mf-silk">${silk}</span>${online ? key.replace(' disabled', '') : key}`;
  // MUTE · DIM · MONO · TALK: each name on the panel to the right of its key (user, 2026-12-12: "text on the right
  // side of the button"). `DIM LVL` stays at the far right (user, 2026-12-12: "other side").
  const rowNameRight = (silk: string, key: string) => `${online ? key.replace(' disabled', '') : key}<span class="mf-silk">${silk}</span>`;
  const keys = KEYS.map(([label, title, on]) =>
    row(label === 'SUB' && on(zone) ? `SUB ${SUB.exec(zone.src)![1]}` : label, wink(`data-ls-src="${label}" data-ls-zone="${zone.n}"`, on(zone), `${label}: ${title}`, 'green'))).join('');
  const other = !KEYS.some(([, , on]) => on(zone)) && zone.src ? `<span class="ls-other" title="${escapeMarkup(zone.label || zone.src)}">${dotName(zone.label || zone.src, 8, '', 'red')}</span>` : '';
  const talkbackSource = zone.tb_src ? (zone.tb_label || zone.tb_src) : `the M718P PAGING ZONE ${zone.n} (its pages, else its intercom key ZONE ${zone.n})`;
  // The LIMITER, as on the M466: yellow knobs, the red `LIM` key under its lamp, the LIMIT 12 / 6 lamps.
  const threshold = zone.lim_thld_db ?? THRESHOLD_DEFAULT, release = zone.lim_rls_s ?? 0.5, disabledAttribute = online ? '' : ' disabled';
  const limiterWink = wink(`data-ls-k="lim" data-ls-zone="${zone.n}"`, zone.lim ?? true, 'LIM: the limiter in (out: no limiter)', true);
  const limiterKey = online ? limiterWink.replace(' disabled', '') : limiterWink;
  // RMS: the M466R RMS Limiter before the limiter, the slow (thermal) limit (XTM.WBSps.ca#139); out until pressed in.
  const rmsThreshold = zone.rms_thld_db ?? RMS_THRESHOLD_DEFAULT;
  const rmsWink = wink(`data-ls-k="rms" data-ls-zone="${zone.n}"`, !!zone.rms, 'RMS: the slow RMS limiter in, before LIM (the loudspeakers\' long-term power)', true);
  const lamp = (lampKey: string, colour: string, title: string) => `<i class="ir-led ir-led-${colour}" data-ls-lamp="${lampKey}" title="${escapeMarkup(title)}"></i>`;
  const limiter = `<div class="ls-lim">
        <span class="ls-lim-leds">${lamp('led12', 'amber', 'LIMIT 12: it takes 12 dB or more')}<b>12</b>${lamp('led6', 'green', 'LIMIT 6: it takes 6 dB or more')}<b>6</b></span>
        <span class="mf-lbl">LIMIT</span>
        <div class="wr-pan ls-lim-knob" style="--rot:${thresholdAngle(threshold)}deg"><span class="wr-elma ir-knob">${elmaKnobSvg('yellow')}</span>
          <input type="range" class="wr-mix-pan" data-ls-thld="${zone.n}" min="${THRESHOLD_RANGE[0]}" max="${THRESHOLD_RANGE[1]}" step="0.5" value="${threshold}" aria-label="${escapeMarkup(`${zone.name} LIMIT THLD`)}" title="${escapeMarkup(`LIMIT THLD ${formatThreshold(threshold)}: the loudspeakers never get more (double-click: +${THRESHOLD_DEFAULT})`)}"${disabledAttribute}></div>
        <span class="mf-lbl">LIMIT THLD</span>
        <span class="ls-rms"><span class="ls-lim-key">${lamp('lim_led', 'red', 'LIM: the limiter is taking 1 dB or more')}${limiterKey}</span>
          <span class="ls-lim-key">${lamp('rms_led', 'red', 'RMS: the RMS limiter is taking 1 dB or more')}${online ? rmsWink.replace(' disabled', '') : rmsWink}</span></span>
        <span class="ls-rms"><span class="mf-lbl">LIM</span><span class="mf-lbl">RMS</span></span>
        <span class="ls-rms"><span class="wr-pan ls-lim-knob" style="--rot:${releaseTravel(release) * 270 - 135}deg"><span class="wr-elma ir-knob">${elmaKnobSvg('yellow')}</span>
          <input type="range" class="wr-mix-pan" data-ls-rls="${zone.n}" min="0" max="1" step="0.01" value="${releaseTravel(release).toFixed(2)}" aria-label="${escapeMarkup(`${zone.name} limiter RLS`)}" title="${escapeMarkup(`RLS ${release} s: the limiter's release (double-click: 0.5 s)`)}"${disabledAttribute}></span>
          <span class="wr-pan ls-lim-knob" style="--rot:${rmsThresholdAngle(rmsThreshold)}deg"><span class="wr-elma ir-knob">${elmaKnobSvg('yellow')}</span>
          <input type="range" class="wr-mix-pan" data-ls-rmst="${zone.n}" min="${RMS_THRESHOLD_RANGE[0]}" max="${RMS_THRESHOLD_RANGE[1]}" step="0.5" value="${rmsThreshold}" aria-label="${escapeMarkup(`${zone.name} RMS THLD`)}" title="${escapeMarkup(`RMS THLD ${rmsThreshold} dBFS RMS over ${zone.rms_win_s ?? 1} s: the loudspeakers' long-term power (double-click: ${RMS_THRESHOLD_DEFAULT})`)}"${disabledAttribute}></span></span>
        <span class="ls-rms"><span class="mf-lbl">RLS</span><span class="mf-lbl">THLD</span></span>
      </div>`;
  return `<section class="wbs-mod ls-mod${online ? '' : ' ir-idle'}" data-ls="${zone.n}" data-bs-flow="${escapeMarkup(zone.out_flow)}" aria-label="${escapeMarkup(`M495 ${zone.name}`)}">
    <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M495</span></div>
    <div class="mf-page ls-page">
      <span class="ls-name" data-ls-name="${zone.n}" role="button" tabindex="0" title="${escapeMarkup(`ZONE ${zone.n}: ${zone.name}. Click to name it`)}">${dotName(zone.name, 8, '', 'yellow')}</span>
      <div class="ls-vu" data-ls-vu="${zone.n}" title="${escapeMarkup(`${zone.out_flow}: what leaves for the loudspeakers`)}">${squareVuSvg(undefined, 'crop')}</div>
      <div class="ls-keys ls-src">${limiter}${keys}</div>
      ${other}
      <div class="ls-keys ls-ctl">
        <div class="ls-dim"><div class="wr-pan ls-dim-knob" style="--rot:${dimAngle(zone.dim_db ?? -20)}deg">${ELMA_GAIN}
          <input type="range" class="wr-mix-pan" data-ls-dim="${zone.n}" min="${DIM[0]}" max="${DIM[1]}" step="1" value="${zone.dim_db ?? -20}" aria-label="${escapeMarkup(`${zone.name} DIM level`)}" title="${escapeMarkup(`DIM LEVEL ${formatLevel(zone.dim_db ?? -20)}: how much quieter DIM makes it (double-click: −20 dB)`)}"${online ? '' : ' disabled'}></div>
          <span class="mf-lbl">DIM LVL</span>${ambientKey(zone, online)}</div>
        ${rowNameRight('MUTE', wink(`data-ls-k="mute" data-ls-zone="${zone.n}"`, zone.mute, 'MUTE (the relay; its LED lit)', true))}
        ${rowNameRight('DIM', wink(`data-ls-k="dim" data-ls-zone="${zone.n}"`, zone.dim, `DIM ${formatLevel(zone.dim_db ?? -20)}`))}
        ${rowNameRight('MONO', wink(`data-ls-k="mono" data-ls-zone="${zone.n}"`, zone.mono, 'MONO'))}
        ${rowNameRight('TALK', wink(`data-ls-talk="${zone.n}"`, zone.talk || !!zone.keyed, `TALK (held): ${talkbackSource} to these loudspeakers, the programme dipped 15 dB`, true))}
      </div>
      <div class="wr-pan ls-level" style="--rot:${levelAngle(zone.level_db)}deg">${ELMA_GAIN}
        <input type="range" class="wr-mix-pan" data-ls-level="${zone.n}" min="${LEVEL[0]}" max="${LEVEL[1]}" step="0.5" value="${zone.level_db}" aria-label="${escapeMarkup(`${zone.name} level`)}" title="${escapeMarkup(`LEVEL ${formatLevel(zone.level_db)} (double-click: 0 dB)`)}"${online ? '' : ' disabled'}></div>
      <span class="mf-lbl">LEVEL</span>
    </div>
    <div class="wbs-mod-does">${escapeMarkup(`ZONE ${zone.n}`)}</div>
  </section>`;
}

/**
 * Gives the `AMB` key of zone `zone` (lit green while the M417 compensates) over its name, which opens the list.
 *
 * Why: the M417 of each zone (issue 121) sits under `DIM LVL`, in the column's free height (no row added: the module keeps
 * its height); its mode and sensing microphone are picked from one red list.
 */
function ambientKey(zone: Zone, online: boolean): string {
  const gated = zone.amb_settings?.mode === 1;
  const microphone = zone.amb_src ? (zone.amb_label || zone.amb_src) : 'no sensing microphone';
  const gain = zone.amb && zone.amb_src ? `, +${(zone.amb_gain_db ?? 0).toFixed(1)} dB now` : '';
  const title = `AMB (M417 Ambient Compensator): ${gated ? 'GATED' : 'CONT'}, ${microphone}${gain}. The name: CONT / GATED and the microphone`;
  const key = wink(`data-ls-amb="${zone.n}"`, !!zone.amb && !!zone.amb_src, title, 'green');
  return `<span class="ls-amb">${online ? key.replace(' disabled', '') : key}<span class="mf-lbl ls-amb-pick" data-ls-amb-pick="${zone.n}" role="button" tabindex="0" title="${escapeMarkup(title)}">${gated ? 'AMB G' : 'AMB'}</span></span>`;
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

  constructor(private element: HTMLElement) {}

  /** Connects the poll, the paint and the events, and draws the view. Why: src/app.ts calls it one time. */
  build(): this {
    if (!document.getElementById('sqvu-defs')) document.body.insertAdjacentHTML('beforeend', SQVU_DEFINITIONS);
    new ShownTimer(100, () => void this.poll()).watch(this.element);
    shownFrames(this.element, () => this.paint());
    onPlacement(() => { if (place() !== this.key) { this.key = place(); this.shape = ''; void this.poll(); } });
    this.element.addEventListener('click', (clickEvent) => {
      const target = clickEvent.target as HTMLElement;
      const nameElement = target.closest<HTMLElement>('[data-ls-name]');
      if (nameElement) {
        const zone = this.zones[+nameElement.dataset.lsName! - 1];
        openDotKeyboard({ title: `ZONE ${nameElement.dataset.lsName}`, value: zone?.name ?? '', maximum: 8, words: this.zones.map((otherZone) => otherZone.name), done: (name) => this.post({ zone: +nameElement.dataset.lsName!, name }) });
        return;
      }
      const ambientPick = target.closest<HTMLElement>('[data-ls-amb-pick]');
      const ambientButton = target.closest<HTMLElement>('[data-ls-amb]');
      if (ambientPick || ambientButton) {
        const zone = this.zones[+(ambientPick?.dataset.lsAmbPick ?? ambientButton!.dataset.lsAmb!) - 1];
        if (!zone || !this.online) return;
        if (ambientButton && zone.amb_src) { this.set(zone, { amb: !zone.amb }); return; }
        this.ambientMenu(ambientPick ?? ambientButton!, zone);
        return;
      }
      const sourceButton = target.closest<HTMLElement>('[data-ls-src]');
      if (sourceButton) {
        const zone = this.zones[+sourceButton.dataset.lsZone! - 1], sourceKey = KEYS.find(([label]) => label === sourceButton.dataset.lsSrc);
        if (zone && sourceKey) this.set(zone, { src: sourceKey[3](zone) });
        return;
      }
      const button = target.closest<HTMLElement>('[data-ls-k]');
      if (button) {
        const zone = this.zones[+button.dataset.lsZone! - 1], setting = button.dataset.lsK as 'mute' | 'dim' | 'mono' | 'lim' | 'rms';
        // `LIM` is in until it is pressed out (a Tap without the limiter gives no `lim`).
        if (zone) this.set(zone, { [setting]: !(zone[setting] ?? setting === 'lim') });
      }
    });
    // TALK: on only while it is held, by a pointer or by Space / Enter (the console's one rule for held keys, XTM issue
    // 405). A cancelled touch, a hidden page and a closed page let it go: TALK is never left on.
    tapOrHold(this.element, (target) => {
      const talkButton = target.closest<HTMLButtonElement>('[data-ls-talk]');
      const zone = talkButton && !talkButton.disabled ? this.zones[+talkButton.dataset.lsTalk! - 1] : undefined;
      if (!zone) return null;
      // The zone is found again at each change: a poll during the hold makes the zones new.
      return { name: `${this.key}/zone/${zone.n}/talk`, manner: 'hold_only', lit: false, turn: (on) => { const now = this.zones[zone.n - 1]; if (now) this.set(now, { talk: on }); } };
    });
    // A knob in the hand: the rack is not drawn again under it.
    this.element.addEventListener('pointerdown', (pointerEvent) => {
      if ((pointerEvent.target as HTMLElement).closest('[data-ls-level], [data-ls-dim], [data-ls-thld], [data-ls-rls], [data-ls-rmst]')) this.held = true;
    });
    for (const eventName of ['pointerup', 'pointercancel'] as const) window.addEventListener(eventName, () => { this.held = false; });
    this.element.addEventListener('input', (inputEvent) => {
      const target = inputEvent.target as HTMLElement;
      const dimInput = target.closest<HTMLInputElement>('[data-ls-dim]');
      if (dimInput) {
        dimInput.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${dimAngle(+dimInput.value)}deg`);
        this.post({ zone: +dimInput.dataset.lsDim!, dim_db: +dimInput.value });
        return;
      }
      const thresholdInput = target.closest<HTMLInputElement>('[data-ls-thld]');
      if (thresholdInput) {
        thresholdInput.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${thresholdAngle(+thresholdInput.value)}deg`);
        this.post({ zone: +thresholdInput.dataset.lsThld!, lim_thld_db: +thresholdInput.value });
        return;
      }
      const rmsThresholdInput = target.closest<HTMLInputElement>('[data-ls-rmst]');
      if (rmsThresholdInput) {
        rmsThresholdInput.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${rmsThresholdAngle(+rmsThresholdInput.value)}deg`);
        this.post({ zone: +rmsThresholdInput.dataset.lsRmst!, rms_thld_db: +rmsThresholdInput.value });
        return;
      }
      const releaseInput = target.closest<HTMLInputElement>('[data-ls-rls]');
      if (releaseInput) {
        releaseInput.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${+releaseInput.value * 270 - 135}deg`);
        this.post({ zone: +releaseInput.dataset.lsRls!, lim_rls_s: releaseOf(+releaseInput.value) });
        return;
      }
      const levelInput = target.closest<HTMLInputElement>('[data-ls-level]');
      if (!levelInput) return;
      levelInput.closest<HTMLElement>('.wr-pan')?.style.setProperty('--rot', `${levelAngle(+levelInput.value)}deg`);
      const now = performance.now();
      if (now - this.last < 66) return;
      this.last = now;
      this.post({ zone: +levelInput.dataset.lsLevel!, level_db: +levelInput.value });
    });
    this.element.addEventListener('change', (changeEvent) => {
      const levelInput = (changeEvent.target as HTMLElement).closest<HTMLInputElement>('[data-ls-level]');
      if (levelInput) this.post({ zone: +levelInput.dataset.lsLevel!, level_db: +levelInput.value });
    });
    this.element.addEventListener('dblclick', (doubleClickEvent) => {
      const target = doubleClickEvent.target as HTMLElement;
      const levelInput = target.closest<HTMLInputElement>('[data-ls-level]');
      if (levelInput) { levelInput.value = '0'; this.post({ zone: +levelInput.dataset.lsLevel!, level_db: 0 }); }
      const dimInput = target.closest<HTMLInputElement>('[data-ls-dim]');
      if (dimInput) { dimInput.value = '-20'; this.post({ zone: +dimInput.dataset.lsDim!, dim_db: -20 }); }
      const thresholdInput = target.closest<HTMLInputElement>('[data-ls-thld]');
      if (thresholdInput) { thresholdInput.value = String(THRESHOLD_DEFAULT); this.post({ zone: +thresholdInput.dataset.lsThld!, lim_thld_db: THRESHOLD_DEFAULT }); }
      const releaseInput = target.closest<HTMLInputElement>('[data-ls-rls]');
      if (releaseInput) { releaseInput.value = releaseTravel(0.5).toFixed(2); this.post({ zone: +releaseInput.dataset.lsRls!, lim_rls_s: 0.5 }); }
      const rmsThresholdInput = target.closest<HTMLInputElement>('[data-ls-rmst]');
      if (rmsThresholdInput) { rmsThresholdInput.value = String(RMS_THRESHOLD_DEFAULT); this.post({ zone: +rmsThresholdInput.dataset.lsRmst!, rms_thld_db: RMS_THRESHOLD_DEFAULT }); }
    });
    this.render();
    return this;
  }

  /**
   * Opens the `AMB` list of zone `zone` under `at`: CONT, GATED, then the sensing microphones (every flow but the zones').
   *
   * Why: one red list for the two things the M495 has no room for (issue 121).
   */
  private ambientMenu(at: HTMLElement, zone: Zone): void {
    if (dotMenuOpenFrom(at)) { closeDotMenu(); return; }
    const gated = zone.amb_settings?.mode === 1;
    const choices: DotChoice[] = [
      { value: 'mode:0', label: `${gated ? '' : '> '}CONT`, group: 'AMB MODE', title: 'follows the crowd all the time (the loudspeaker heard in the microphone taken out)' },
      { value: 'mode:1', label: `${gated ? '> ' : ''}GATED`, group: 'AMB MODE', title: 'samples the crowd only in the programme\'s pauses' },
      { value: 'src:', label: 'NO MICROPHONE', group: 'SENSING MICROPHONE' },
      ...racks.flows.filter((flow) => !/-zone-\d+$/.test(flow.id)).map((flow) => ({ value: `src:${flow.id}`, label: `${flow.label || flow.id}${flow.channels ? ` (${flow.channels})` : ''}`, group: 'SENSING MICROPHONE', title: flow.id })),
    ];
    openDotMenu(at, choices, `src:${zone.amb_src ?? ''}`, (choice) => {
      if (choice.startsWith('mode:')) this.set(zone, { amb_settings: { ...(zone.amb_settings ?? {}), mode: +choice.slice(5) } });
      // a microphone picked switches the compensator in; none switches it out
      else this.set(zone, { amb_src: choice.slice(4), amb: !!choice.slice(4) });
    }, undefined, `ZONE ${zone.n} AMB`);
  }

  /** Changes a zone: it shows the change at once and sends it. */
  private set(zone: Zone, body: Partial<Zone>): void {
    Object.assign(zone, body);
    this.render();
    this.post({ zone: zone.n, ...body });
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
      const reply = await (await fetch(`${DAEMON}/api/${this.key}`, { cache: 'no-store' })).json();
      this.zones = Array.isArray(reply.zones) ? reply.zones : [];
      this.online = true;
    } catch {
      this.online = false;
    } finally {
      this.busy = false;
    }
    // The zone names for the MATRIX of the INTERCOM. Tell it only when they change (it draws only then, issue 66).
    const zones = JSON.stringify(this.zones.map((zone) => zone.name));
    try {
      if (localStorage.getItem(COMS_ZONES) !== zones) { localStorage.setItem(COMS_ZONES, zones); window.dispatchEvent(new Event('xtm-coms-zones')); }
    } catch { /* none */ }
    const shape = JSON.stringify([this.online, this.zones.map((zone) => [zone.name, zone.src, zone.label, zone.tb_src, zone.mute, zone.dim, zone.dim_db, zone.mono, zone.talk, zone.keyed, zone.level_db, zone.lim, zone.lim_thld_db, zone.lim_rls_s, zone.rms, zone.rms_thld_db, zone.amb, zone.amb_src, zone.amb_label, zone.amb_settings?.mode])]);
    if (shape !== this.shape && !this.held) { this.shape = shape; this.render(); }
  }

  /** Draws the M495s in racks of ten, or one red module when there are no zones or no Tap. */
  private render(): void {
    const modules = this.zones.map((zone) => zoneModuleHtml(zone, this.online));
    const empty = !this.zones.length
      ? `<section class="wbs-mod ls-mod ir-idle ls-none"><div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M495</span></div>
          <div class="mf-page ls-page">${dotName(this.online ? `${this.key.toUpperCase()}: NO ZONES` : 'NO TAP', 8, '', 'red')}</div><div class="wbs-mod-does">ZONES</div></section>`
      : '';
    // Racks of ten: a second rack for zones 11 … 16.
    const bays: string[] = [];
    for (let moduleIndex = 0; moduleIndex < Math.max(1, modules.length); moduleIndex += RACK) bays.push(`<div class="wbs-bay mf-bay ls-bay">${modules.slice(moduleIndex, moduleIndex + RACK).join('') || empty}</div>`);
    this.element.innerHTML = bays.join('');
  }

  /** Moves the VU meter of each zone and lights its limiter lamps on each frame. 0 VU is −20 dBFS. */
  private paint(): void {
    // The lamps change too often to draw the module again: only their `lit` (if it glows it goes).
    this.element.querySelectorAll<HTMLElement>('[data-ls-lamp]').forEach((lamp) => {
      const zone = this.zones[+(lamp.closest<HTMLElement>('[data-ls]')?.dataset.ls ?? 0) - 1], lampKey = lamp.dataset.lsLamp as 'lim_led' | 'led6' | 'led12' | 'rms_led';
      lamp.classList.toggle('lit', this.online && !!zone?.[lampKey]);
    });
    this.element.querySelectorAll<HTMLElement>('[data-ls-vu]').forEach((meter) => {
      const zone = this.zones[+meter.dataset.lsVu! - 1], needle = meter.querySelector('.ir-vusq-needle');
      const loudest = this.online && zone?.out_dbfs?.length ? Math.max(...zone.out_dbfs) : -120;
      if (needle) moveDial(needle, loudest + 20);
    });
  }
}
