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
- The engines are in [ENGINE.PLACE.WBSps.ca](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca); the Ward-Beck Audio Tap runs them: crate `wbs-stage` (`/api/stage`) and crate `wbs-venues` (one path for
  each place).
- The user asked for it (user, 2026-12-06: "a STAGE that is a 3D SET that has a BUNCH OF POSITIONS ON IT … the 3d
  space is where and how the mix is panned and how tall it is is how loud it is").

## Manual

<!-- made:manual -->
The same manual is in the console: put the pointer on the module and press **?**.

- M456 Stage
- M456B Position
- M477 Return

### M456 Stage

#### What it is for

The M456 Stage mixes up to sixteen microphones by where they stand on a stage. Use it to place a band or a panel in front of the listener, without a pan knob for each channel.

#### How it works

You look at the stage from the house. Left and right on the floor is left and right in the sound. The back of the stage goes to the front loudspeakers, and the front edge goes to the surrounds. The height of a column is its level. The stage is the only place with three M477 modules, so it makes three mixes at the same time. The Audio Tap does the mixing, and the flows start with wbs-stage-mix.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Top screw** | Opens the list of all places. Click a name to go to that place. |
| 2 | **Map** | Shows the stage with a column for each position. A flat column is off, and the top is +10 dB. Green has sound, and a yellow ring shows the picked one. Drag a column to move it, and drag its top for its level. Drag it with Shift for its height. |
| 3 | **POP OUT** | Opens the bucket in a window of its own, to fill a second screen. |
| 4 | **DEMO screw** | The bottom screw. It moves all meters with a pretended event. No sound goes out. |

#### How to place a band on the stage

1. Start the Ward-Beck Audio Tap.
2. Click the first column on the Map.
3. Pick the microphone at the red screen of the M456B.
4. Drag the column to the place where the player stands.
5. Do the same for the other players.
6. Pick the flow wbs-stage-mix as an input of the console.

**Result:** You hear each player from the place where the column stands.

#### How to change the balance of the mix

1. Play the music.
2. Drag the top of a column up to make it louder.
3. Drag the top of a column down to make it quieter.

**Result:** The height of the columns shows the balance.

#### How to make a stereo mix and a 5.1 mix at the same time

1. Push 2.0 on the first M477.
2. Push 5.1 on the second M477.
3. Listen to the flow of each M477.

**Result:** Both flows have the same stage, each for its own loudspeakers.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| Nothing moves when you drag a column. | The Audio Tap does not run. The stage needs it for each change. | Start the Ward-Beck Audio Tap. |
| A column stays flat on the floor as a ring. | The position has no source. | Pick a source on the M456B beside the map. |
| A sound comes from behind the listener. | Its column is near the front edge, which belongs to the surrounds. | Drag the column toward the back of the stage. |

#### Good to know

- The sixteen sources are the same in all places. The other places show the same microphones at other marks.

### M456B Position

#### What it is for

The M456B holds the settings of the one position that you picked on the map. Use it to give the position a sound, a name and an exact place.

#### How it works

The map and this module work on the same position: a drag on the map turns these knobs, and a knob moves the column. The source is a flow of the Audio Tap. The Tap makes it mono and puts it into the mix of the place. All places share the same sixteen sources, but each place keeps its own marks and levels. The Stage has no list of objects.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Name** | Shows the name of the position. Click it to type up to 8 characters. |
| 2 | **Source screen** | The red screen. Selects the flow that sounds at this position. The mix of a place is not in the list. |
| 3 | **Object screen** | In all places except the Stage. Selects what the map draws at the position, such as a podium, a chair or a guitar. It does not change the sound. |
| 4 | **BACK and NEXT** | Pick the position before or after this one, 1 to 16. |
| 5 | **LEVEL** | Sets the level from OFF (−60 dB) to +10 dB. It starts at 0 dB. The column gets taller or shorter. |
| 6 | **PAN** | Moves the position to the left or to the right. |
| 7 | **PUSH** | Moves the position nearer to you (F) or farther away (B). |
| 8 | **PICK** | Moves the position up to the ceiling (C) or down to the floor (F). |
| 9 | **Signal lamp** | Green while the source is above −50 dBFS. |
| 10 | **ON** | Lit: the position is in the mix. Out: it stands on the map, but you do not hear it. |

#### How to give a microphone its place

1. Push NEXT until the Name shows the position that you want.
2. Click the Source screen and pick the microphone.
3. Push ON until it lights.
4. Turn PAN and PUSH until the column stands where the person stands.
5. Turn LEVEL to set how loud it is.

**Result:** The Signal lamp is green when the person speaks, and the sound comes from that place.

#### How to name the positions

1. Click the Name.
2. Type the name and push the Enter key.
3. Push NEXT and do the same for the next position.

**Result:** The map and this module show the names.

#### How to take one microphone out for a moment

1. Click its column on the map.
2. Push ON so that its light goes out.
3. Push ON again to bring it back.

**Result:** Its place and its level stay the same.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The Signal lamp is dark. | The source is silent, or no source is picked. | Click the Source screen and pick a flow that has sound. |
| The Signal lamp is green, but you do not hear the position. | ON is out, or LEVEL is at OFF. | Push ON until it lights, and turn LEVEL up. |
| A new source also changed in another place. | All places share one set of sources. | This is normal. Only the marks and the levels are different in each place. |
| The Source screen shows no TAP. | The Audio Tap does not run on this computer. | Start the Ward-Beck Audio Tap. |

### M477 Return

#### What it is for

The M477 sets for which loudspeakers a place is mixed, and how loud that mix is. Use it to change from stereo to surround, and to watch the level of the mix.

#### How it works

The Audio Tap mixes the sixteen positions for the format that you select. The mix leaves as a flow with the name of the place, such as wbs-arena-mix, that any other module can take. Each place has one M477. Only the Stage has three, and each of those makes its own mix.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **VU meter** | Shows the loudest channel of the mix. 0 VU is −20 dBFS. |
| 2 | **2.0, 4.0 and 5.1** | Select the loudspeakers: left and right, the same with two surrounds, or full surround with centre and LFE. The start depends on the place. |
| 3 | **RETURN LEVEL** | Sets the level of the full mix from OFF (−60 dB) to +10 dB. It starts at 0 dB. |

#### How to send the mix of a place to the air

1. Push 2.0 for a stereo programme, or 5.1 for a surround programme.
2. Turn RETURN LEVEL until the VU meter moves around 0 VU.
3. Open the list of an input of the console and pick the mix of the place.

**Result:** The console has the full place on one input.

#### How to compare stereo and surround

1. Listen to the mix.
2. Push 5.1, then push 2.0.
3. Look at the loudspeakers on the map.

**Result:** The map draws the loudspeakers of the lit format, and the sound follows.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The VU meter stays at the bottom. | No position has sound, or RETURN LEVEL is at OFF. | Look for green columns on the map, then turn RETURN LEVEL up. |
| The surround loudspeakers are silent. | 2.0 is lit, or all positions stand at the front. | Push 5.1 and move a position to the sides or behind. |
| The keys do nothing. | The Audio Tap does not run. The format needs it. | Start the Ward-Beck Audio Tap. |
<!-- /made:manual -->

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
`wbs-<place>-mix`, and up to 16 PA zones. Each place has its own meaning of the floor (`rust/venues/src/pan.rs` in [ENGINE.PLACE](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca)).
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
| LIMIT 12 · 6 · LIMIT THLD · LIM · RLS | The limiter of the M466, the last stage before the loudspeakers (`rust/venues/src/limiter.rs` in [ENGINE.PLACE](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca)). LIMIT THLD: the ceiling, 0 … +20 (0 = −20 dBFS; double-click: +18 = −2 dBFS). LIM: in / out, its lamp lit at 1 dB of gain reduction. RLS: the release, 0.1 … 5 s. LIMIT 6 / 12 are lit at 6 / 12 dB. The loudspeakers never get more than the ceiling. |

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
`tennis`, `pingpong`, `hockey`, `boxing`, `swimming`, `sports`, `places`. The crate docs (`rust/venues/src/lib.rs` in [ENGINE.PLACE](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca))
give each field.

- A position cannot take a stage or place mix (a loop). A zone cannot take a zone.
- A position source can be one channel of a flow: `flow#n` (n from 1).
- The Tap keeps the settings in `stage.json` and `venues.json` beside its log.
- The parameters `stage/<n>/…` and `stage/master/<n>/…` give the STAGE to IS-07, IS-12, the API card and LOGIC.

## Files

| File | Job |
|---|---|
| `web/index.ts` | The face of the STAGE rack and its events |
| `web/faces.ts` | The markup of the M456, M456B and M477 modules |
| `web/set.ts` | The set on its canvas: the drawing and the drags |
| `web/stage.ts` | The face's state: the poll of `GET /api/stage`, the `POST`s and the position names |
| `web/loudspeakers.ts` | The LOUDSPEAKERS view: one M495 for each PA zone |
| `web/stage.css` | The face's styles |
| `test/module-test.json` | The checks for `tools/module-test.mjs` (see [TEST.md](TEST.md)) |
| `test/golden/` | The snapshots of the face for `tools/module-test.mjs --golden` (one file per view) |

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
