# Test: STAGE

## Automated test

From a clone of this repository alone: `node test/run.mjs` (it fetches the shell that
[module-interface.json](module-interface.json) names and writes `test/results/`; the guide is "Test a module" in the XTM's
[docs/SDK.md](https://github.com/WardBeckSystems/XTM.WBSps.ca/blob/main/docs/SDK.md#test-a-module)).

Run this command in the XTM ([XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca)):

```sh
node tools/module-test.mjs PLACE.STAGE.WBSps.ca
```

The command uses [test/module-test.json](test/module-test.json). It checks these items:

| Check | What it checks |
|---|---|
| Links | Each link in the Markdown and HTML of this repo resolves. The files are tracked by git. The `#anchors` are on their headings. |
| `cargo test -p wbs-stage` | The devices list (16 positions, 3 masters). The pan keeps the power. Where a position stands is where it sounds. The level (flat = OFF, max. +10 dB). A position cannot take a stage mix. The sixteen marks are different. Each parameter reads a value and its body parses. |
| Golden files (part of `cargo test -p wbs-stage`) | The mix of one block (`render.rs`: the pan, the level and the MASTER LEVEL, after the ramps settle) of three positions in each of 2.0, 4.0 and 5.1. An impulse and a 1 kHz staircase (−60 … 0 dBFS) go in; the first samples, the third-octave bands, the energy, the tail and the level of each step are compared with `rust/stage/tests/golden/` (samples ±1e-4, levels ±0.1 dB). After a meant change of the sound: `WBS_GOLDEN_BLESS=1 cargo test -p wbs-stage --test golden`, then commit the files. |
| `cargo test -p wbs-venues` | Each pan of each place keeps the power. Where a position stands is where it sounds. The delays, the distance gains and the room sends. The picked fields. The sixteen marks of each place. `flow#n`. The delay line. The zones of each place. The reverb rings and dies. |
| The XTM, headless, on PLACEMENT → STAGE | At least 3 modules: M456, M456B and M477. No part outside a module. No script error. |
| The XTM, headless, with `--golden` | Each view above, with the Tap blocked in the page: the model, the number of keys, the lit keys and the dot-matrix text of each module, compared with `test/golden/<view>.json`. After a meant change of the face: `node tools/module-test.mjs PLACE.STAGE.WBSps.ca --no-rust --no-api --bless`, then commit the files. |
| `GET /api/stage` (only when the Tap answers on :8467) | The keys `positions`, `masters`, `formats` |

Exit 0: each part passed or was skipped. A failure gives the reason under the summary table. The screenshot is in
the scratch folder. Add `--external` to check the outside links too.

## Test by hand

Start the Audio Tap (`http://localhost:8467`) and open the XTM.

1. Open PLACEMENT → STAGE. Make sure that the bucket shows the M456 (eight wide), the M456B and three M477.
2. Click a column. Make sure that the M456B shows its name and source. Push BACK / NEXT to step through the sixteen
   positions.
3. Drag a column across the floor. Make sure that its pan follows (watch the M477 VU and the meters).
4. Drag its top (or turn the wheel over it). Make sure that flat is OFF and taller is louder, max. +10 dB.
5. Push FORMAT 2.0 / 4.0 / 5.1 on an M477. Make sure that the mix changes its width, and the VU follows.
6. Open ARENA. Make sure that it mixes in the same way (`wbs-venues`).
7. Open MONITORING → LOUDSPEAKERS. Make sure that each zone of the place shows one M495. Hold TALK and make sure that
   the key is lit.
8. On one M495, turn LIMIT THLD down to 0 (−20 dBFS) and play the programme loud. Make sure that the LIM lamp and
   LIMIT 6 light and the VU stays at or below 0 VU. Push LIM out: the lamps go dark and the VU goes up.

Last test by hand: no record in this repository.

## Links

[.github/workflows/links.yml](.github/workflows/links.yml) checks each Markdown link on each push, each pull request
and each week (two at a time; a 429 counts as a pass).

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/stage/Cargo.toml
cargo test --locked --manifest-path rust/venues/Cargo.toml
```
