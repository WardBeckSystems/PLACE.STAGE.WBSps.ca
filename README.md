# PLACE.STAGE: the STAGE, the places and their PA zones

<!-- made:blocks -->
## Block diagrams

Solid lines: audio or data. Dotted lines: side chain or control. What each block does: [BLOCKS.md](BLOCKS.md).

### M456 STAGE, M456B position and M477 returns

```mermaid
flowchart LR
    M456__input(["16 POSITIONS"])
    M456__mono(("MONO SUM"))
    M456__peak>"POSITION METER"]
    M456__pan[/"PAN AND LEVEL"\]
    M456__sum(("THREE MIXES"))
    M456__master[/"RETURN LEVEL"\]
    M456__meter>"RETURN VU"]
    M456__flow(["STAGE MIX FLOWS"])
    M456__input --> M456__mono
    M456__mono --> M456__pan
    M456__pan --> M456__sum
    M456__sum --> M456__master
    M456__master --> M456__flow
    M456__mono --> M456__peak
    M456__master --> M456__meter
```

### PLACE MIX Places: 16 positions and the M477 master

```mermaid
flowchart LR
    PLACE_MIX__input(["16 POSITIONS"])
    PLACE_MIX__mono(("MONO SUM"))
    PLACE_MIX__peak>"POSITION METER"]
    PLACE_MIX__delay["DISTANCE DELAY"]
    PLACE_MIX__pan[/"PAN AND LEVEL"\]
    PLACE_MIX__send[/"ROOM SEND"\]
    PLACE_MIX__room["ROOM REVERB"]
    PLACE_MIX__sum(("PLACE SUM"))
    PLACE_MIX__master[/"MASTER LEVEL"\]
    PLACE_MIX__meter>"MASTER METER"]
    PLACE_MIX__flow(["PLACE MIX FLOW"])
    PLACE_MIX__input --> PLACE_MIX__mono
    PLACE_MIX__mono --> PLACE_MIX__delay
    PLACE_MIX__delay --> PLACE_MIX__pan
    PLACE_MIX__pan --> PLACE_MIX__sum
    PLACE_MIX__sum --> PLACE_MIX__master
    PLACE_MIX__master --> PLACE_MIX__flow
    PLACE_MIX__mono --> PLACE_MIX__peak
    PLACE_MIX__delay --> PLACE_MIX__send
    PLACE_MIX__send --> PLACE_MIX__room
    PLACE_MIX__room --> PLACE_MIX__sum
    PLACE_MIX__master --> PLACE_MIX__meter
```

### M495 LOUDSPEAKERS: PA zones

```mermaid
flowchart LR
    M495__source{{"ZONE SOURCE"}}
    M495__mono{{"MONO"}}
    M495__sensing(["SENSING MIC"])
    M495__ambient["AMBIENT COMPENSATOR"]
    M495__talkback(["TALKBACK"])
    M495__key>"TALK KEY"]
    M495__level[/"LEVEL MUTE DIM"\]
    M495__add(("TALK IN"))
    M495__rms["RMS LIMITER"]
    M495__limiter["PEAK LIMITER"]
    M495__meter>"ZONE VU"]
    M495__flow(["ZONE FLOWS"])
    PLACE_MIX__master --> M495__source
    M495__source --> M495__mono
    M495__mono --> M495__ambient
    M495__ambient --> M495__level
    M495__level --> M495__add
    M495__add --> M495__rms
    M495__rms --> M495__limiter
    M495__limiter --> M495__flow
    M495__sensing -.-> M495__ambient
    M495__talkback --> M495__add
    M495__talkback --> M495__key
    M495__key -.-> M495__level
    M495__key -.-> M495__add
    M495__limiter --> M495__meter
    PLACE_MIX__master["PLACE MIX · MASTER LEVEL"]:::outside
    classDef outside stroke-dasharray: 4 4
```

<!-- /made:blocks -->

PLACE.STAGE.WBSps.ca holds the **STAGE** of the Ward-Beck XTM and the Tap engine of the other places.

- The STAGE is a 3D set with sixteen positions. It does the job of the M456 Dual Mixdown as a picture.
- Where a position stands is its pan: across = left … right, depth = front … surround.
- How tall a position stands is its level: flat = OFF … +10 dB.
- The XTM shows the STAGE under **PLACEMENT → STAGE**, and the PA zones under **MONITORING → LOUDSPEAKERS**.
- The Ward-Beck Audio Tap runs the engines: crate `wbs-stage` (`/api/stage`) and crate `wbs-venues` (one path for
  each place).
- The user asked for it (user, 2026-12-06: "a STAGE that is a 3D SET that has a BUNCH OF POSITIONS ON IT … the 3d
  space is where and how the mix is panned and how tall it is is how loud it is").

## The STAGE bucket

| Module | What it does |
|---|---|
| **M456 STAGE** | Eight modules wide. The set fills the face: the floor, a riser, a backdrop, the speakers of the format and a column for each position. |
| **M456B POSITION** | The position picked on the set. |
| **M477 RETURN 1 … 3** | Each is its own mix of the stage: `wbs-stage-mix`, `wbs-stage-mix-2`, `wbs-stage-mix-3`, 2.0 / 4.0 / 5.1. |

### Controls

On the set (M456):

| Control | What it does |
|---|---|
| Drag a column | Moves it on the floor (its pan). |
| Drag the top of a column, or turn the wheel over it | Changes its height (its level, −60 dB = OFF … +10 dB). |
| Shift-drag (or Shift + wheel) | Pulls the column up off its mark or down: its PICK (z, −1 … +1). |
| Click a column | Picks it. The M456B shows it. |

A column is green while it plays, the theme's legend colour while assigned and quiet, a ring while it has no source,
and grey while OFF. The picked position has a yellow ring.

M456B POSITION:

| Control | What it does |
|---|---|
| Name | Yellow screen: the name of the position (8 characters). Click it to type a name. Ctrl+← / → goes to the neighbour positions. |
| Input | Red selector: the MXL flow of the position. Each flow except the stage's own mixes. |
| BACK / NEXT | Steps through the sixteen positions. |
| LEVEL | The height of the position (−60 dB = OFF … +10 dB). |
| PAN / PUSH / PICK | The x, the depth and the height of the position (the three knobs of the M470F). |
| Signal lamp | Green while the position has signal over −50 dBFS. |
| ON | Turns the position on and off. OFF: it stands, but it is not heard. |

M477 RETURN:

| Control | What it does |
|---|---|
| VU | The level of the mix (0 VU = −20 dBFS). |
| FORMAT 2.0 / 4.0 / 5.1 | The width of the mix. |
| RETURN LEVEL | The level of the mix (−60 dB = OFF … +10 dB). |
| Click the module | The set shows the speakers of this return. |

Without the Tap, the bucket is dim and nothing moves.

## The places

Crate `wbs-venues` mixes each other place in the same way: sixteen positions, one M477 master, a mix
`wbs-<place>-mix`, and up to 16 PA zones. Each place has its own meaning of the floor (`rust/venues/src/pan.rs`).
The faces of the places are in their own repositories:

- Places: [Arena](https://github.com/WardBeckSystems/PLACE.ARENA.WBSps.ca), [Stadium](https://github.com/WardBeckSystems/PLACE.STADIUM.WBSps.ca), [Studio](https://github.com/WardBeckSystems/PLACE.STUDIO.WBSps.ca), [Gathering](https://github.com/WardBeckSystems/PLACE.GATHERING.WBSps.ca), [StudioAudience](https://github.com/WardBeckSystems/PLACE.STUDIOAUDIENCE.WBSps.ca), [ConcertHall](https://github.com/WardBeckSystems/PLACE.CONCERTHALL.WBSps.ca), [OpenField](https://github.com/WardBeckSystems/PLACE.OPENFIELD.WBSps.ca).
- Sports: [Bobsleigh](https://github.com/WardBeckSystems/PLACE.BOBSLEIGH.WBSps.ca), [Tennis](https://github.com/WardBeckSystems/PLACE.TENNIS.WBSps.ca), [PingPong](https://github.com/WardBeckSystems/PLACE.PINGPONG.WBSps.ca), [Hockey](https://github.com/WardBeckSystems/PLACE.HOCKEY.WBSps.ca), [Boxing](https://github.com/WardBeckSystems/PLACE.BOXING.WBSps.ca), [Swimming](https://github.com/WardBeckSystems/PLACE.SWIMMING.WBSps.ca).
- Picked places (the XTM sends the picked field): [Sports](https://github.com/WardBeckSystems/PLACE.SPORTS.WBSps.ca), [Places](https://github.com/WardBeckSystems/PLACE.PLACES.WBSps.ca).

## LOUDSPEAKERS: the PA zones

Each zone of the picked place is one M495 Stereo Monitor Module (`web/loudspeakers.ts`), in buckets of ten:

| Control | What it does |
|---|---|
| Name | Yellow screen: the name of the zone (8 characters). Click it to type a name. |
| VU | The level that leaves for the loudspeakers (`wbs-<place>-zone-<n>`). |
| MIX · MST · M1 · M2 · SUB | The source: the place's mix, the console's master, master 1, master 2, or a sub group (press SUB again: the next, 1 … 8). |
| DIM LVL | How much quieter DIM makes the zone (−40 … −3 dB; double-click: −20 dB). |
| MUTE · DIM · MONO | The relays of the zone. |
| TALK | Held: the talkback goes to the zone, with the programme dipped 15 dB. It is also lit while the intercom key ZONE<n> carries a voice. |
| LEVEL | The return level of the zone (−60 dB = OFF … +10 dB; double-click: 0 dB). |
| LIMIT 12 · 6 · LIMIT THLD · LIM · RLS | The limiter of the M466, the last stage before the loudspeakers (`rust/venues/src/limiter.rs`). LIMIT THLD: the ceiling, 0 … +20 (0 = −20 dBFS; double-click: +18 = −2 dBFS). LIM: in / out, its lamp lit at 1 dB of gain reduction. RLS: the release, 0.1 … 5 s. LIMIT 6 / 12 are lit at 6 / 12 dB. The loudspeakers never get more than the ceiling. |

## API

```
GET  /api/stage   {positions: [{n, flow, label, x, y, z, level_db, on, dbfs}] ×16,
                   masters: [{n, format, master_db, channels, out_flow, out_label, out_dbfs}] ×3,
                   error, level_range, formats}
POST /api/stage   {"n": 1…16, "flow"?, "x"?: −1…1, "y"?: 0…1, "z"?: −1…1, "level_db"?, "on"?}
POST /api/stage   {"master": 1…3, "format"?: "2.0" | "4.0" | "5.1", "master_db"?}
```

```
GET  /api/<place> {venue, pick, positions: [{n, flow, label, x, y, z, level_db, on, dbfs, delay_ms}] ×16,
                   master: {format, master_db, channels, out_flow, out_label, out_dbfs},
                   zones: [...], zones_max, subs, error, level_range, formats, y_range}
POST /api/<place> {"n": 1…16, ...} | {"master": 1, ...} | {"zone": 1…16, ...} | {"zone_add": name?} | {"zone_remove": n}
POST /api/sports | /api/places  {"pick": {key, name, half: [w, d], near, room, hall, late, home: [[x, y]] ×16}}
```

`<place>` is one of `arena`, `stadium`, `studio`, `gathering`, `audience`, `concerthall`, `openfield`, `bobsleigh`,
`tennis`, `pingpong`, `hockey`, `boxing`, `swimming`, `sports`, `places`. The crate docs (`rust/venues/src/lib.rs`)
give each field.

- A position cannot take a stage or place mix (a loop). A zone cannot take a zone.
- A position source can be one channel of a flow: `flow#n` (n from 1).
- The Tap keeps the settings in `stage.json` and `venues.json` beside its log.
- The parameters `stage/<n>/…` and `stage/master/<n>/…` give the STAGE to IS-07, IS-12, the API card and LOGIC.

## Files

| File | Job |
|---|---|
| `rust/stage/src/lib.rs` | The STAGE's state, `GET`/`POST /api/stage`, the devices list and the start |
| `rust/stage/src/pan.rs` | The level, the width of a format, the pan and the sixteen home marks |
| `rust/stage/src/mix.rs` | The worker thread: the positions in, the three mixes out |
| `rust/stage/src/render.rs` | The mix of one block: a position panned into a master, then the MASTER LEVEL, on their ramps |
| `rust/stage/src/store.rs` | The settings in `stage.json` |
| `rust/stage/src/plugin.rs` | The plugin for the Tap host: the route, the signal path and the parameters |
| `rust/stage/build.rs` | Writes the plugin's endpoint catalogue |
| `rust/venues/src/lib.rs` | The state of the places, `GET`/`POST /api/<place>`, the picks, the zones' API and the start |
| `rust/venues/src/venue.rs` | The places, their size and sound, and the picked fields |
| `rust/venues/src/pan.rs` | The pan of each place, the delay, the distance gain and the room send |
| `rust/venues/src/marks.rs` | The sixteen home marks of each place |
| `rust/venues/src/zones.rs` | The PA zones: their state, flows, names and first places |
| `rust/venues/src/limiter.rs` | The limiter of each zone: the M466's (Plugin-Core inserts M466L), then a hard ceiling |
| `rust/venues/src/room.rs` | The reverb of the rooms and the hall |
| `rust/venues/src/mix.rs` | The worker thread of each place: positions, delay, room, mix and zones |
| `rust/venues/src/store.rs` | The settings in `venues.json` |
| `rust/venues/src/plugin.rs` | The plugin for the Tap host: one route for each place, the devices and the signal path |
| `rust/venues/build.rs` | The build step of the plugin |
| `web/index.ts` | The face of the STAGE rack and its events |
| `web/faces.ts` | The markup of the M456, M456B and M477 modules |
| `web/set.ts` | The set on its canvas: the drawing and the drags |
| `web/stage.ts` | The face's state: the poll of `GET /api/stage`, the `POST`s and the position names |
| `web/loudspeakers.ts` | The LOUDSPEAKERS view: one M495 for each PA zone |
| `web/stage.css` | The face's styles |
| `test/module-test.json` | The checks for `tools/module-test.mjs` (see [TEST.md](TEST.md)) |
| `test/golden/` | The snapshots of the face for `tools/module-test.mjs --golden` (one file per view) |
| `rust/stage/tests/golden.rs` | The golden-file test of the sound (see [TEST.md](TEST.md)) |
| `rust/stage/tests/golden/` | The stored responses of `golden.rs` (one file per case) |

The face imports shared parts only through the XTM shell (`src/modules/*`, `src/views/xtm/lib/*`). The Elma knob
comes from `src/modules/elma-knob.ts`, and the wink key from `src/modules/wink.ts`. Both crates are mounted in the
Tap as `modules/PLACE.STAGE.WBSps.ca/` and depend only on the shell libraries.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/stage/Cargo.toml
cargo test --locked --manifest-path rust/venues/Cargo.toml
```

## Licence

Licensed under the Apache License 2.0 (see LICENSE and NOTICE). © 2016 Tony Kuzub, contributor and maintainer.
