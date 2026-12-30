# Block diagrams: SUB MODULE - PLACE.STAGE.WBSps.ca

Written from `blocks.json` by `tools/block_diagrams.py`; do not edit by hand. Solid lines: audio or data. Dotted lines: side chain or control.

## M456 STAGE, M456B position and M477 returns

Read from: [rust/stage/src/mix.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/stage/src/mix.rs), [rust/stage/src/render.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/stage/src/render.rs), [rust/stage/src/pan.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/stage/src/pan.rs), [rust/stage/src/lib.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/stage/src/lib.rs), [rust/stage/src/plugin.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/stage/src/plugin.rs)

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

| Block | Role | What it does | Parameters |
|---|---|---|---|
| 16 POSITIONS | input | one flow for each position, 48 kHz | – |
| MONO SUM | mixer | the average of the flow's channels | – |
| POSITION METER | meter | peak of each position, before level and pan | – |
| PAN AND LEVEL | gain | equal power for 2.0, 4.0 or 5.1 by across and depth; -60 dB is off, up to +10 dB; off is silent; 10 ms ramp | – |
| THREE MIXES | mixer | each of the three returns sums all positions for its own format | – |
| RETURN LEVEL | gain | -60 dB off to +10 dB, 10 ms ramp | – |
| RETURN VU | meter | peaks of each mix | – |
| STAGE MIX FLOWS | output | wbs-stage-mix, -2 and -3 | – |

## PLACE MIX Places: 16 positions and the M477 master

Read from: [rust/venues/src/mix.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/mix.rs), [rust/venues/src/pan.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/pan.rs), [rust/venues/src/room.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/room.rs), [rust/venues/src/zones.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/zones.rs), [rust/venues/src/limiter.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/limiter.rs), [rust/venues/src/lib.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/lib.rs)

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

| Block | Role | What it does | Parameters |
|---|---|---|---|
| 16 POSITIONS | input | one flow, or one channel of a flow, for each position, 48 kHz | – |
| MONO SUM | mixer | the average of the channels taken | – |
| POSITION METER | meter | peak of each position | – |
| DISTANCE DELAY | delay | places with late sound only: distance at 343 m/s, fractional, gliding over 0.15 s | – |
| PAN AND LEVEL | gain | the place's own pan law times the position level (-60 dB off to +10 dB) and distance gain; 10 ms ramp | – |
| ROOM SEND | gain | a share set by the place and the position, only in places with a room | – |
| ROOM REVERB | processor | four combs and two all-passes a side; a longer set for halls | – |
| PLACE SUM | mixer | the dry positions and the reverb, in 2.0, 4.0 or 5.1 | – |
| MASTER LEVEL | gain | -60 dB off to +10 dB, 10 ms ramp | – |
| MASTER METER | meter | peaks of the mix | – |
| PLACE MIX FLOW | output | wbs-<place>-mix; silent and resting after 4 s with no sound | – |

## M495 LOUDSPEAKERS: PA zones

Read from: [rust/venues/src/mix.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/mix.rs), [rust/venues/src/pan.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/pan.rs), [rust/venues/src/room.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/room.rs), [rust/venues/src/zones.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/zones.rs), [rust/venues/src/limiter.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/limiter.rs), [rust/venues/src/lib.rs](https://github.com/WardBeckSystems/ENGINE.PLACE.WBSps.ca/blob/main/rust/venues/src/lib.rs), [web/loudspeakers.ts](web/loudspeakers.ts)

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

| Block | Role | What it does | Parameters |
|---|---|---|---|
| ZONE SOURCE | switch | the place mix, the console master (default), a master or a sub group flow; up to 16 zones | – |
| MONO | switch | all channels get their average | – |
| SENSING MIC | input | the flow of the ambient noise | – |
| AMBIENT COMPENSATOR | dynamics | the M417 of Plugin-Core, keyed by the sensing mic, when it is on | – |
| TALKBACK | input | the chosen talkback, else the zone's paging flow | – |
| TALK KEY | detector | TALK, or talkback over 0.003 of full scale, held 0.5 s | – |
| LEVEL MUTE DIM | gain | zone level, DIM -40 to -3 dB (default -20), MUTE; the programme dips 15 dB under talk; 10 ms ramp | – |
| TALK IN | mixer | the talkback is added to every channel, not when muted | – |
| RMS LIMITER | dynamics | the M466R: threshold -40 to 0 dB, window 0.1 to 10 s; off at start | – |
| PEAK LIMITER | dynamics | the M466L: threshold 0 to 20 (default 18, -2 dBFS), release 0.1 to 5 s, then a hard clamp at the ceiling | – |
| ZONE VU | meter | peaks after the limiter; gain reduction lamps | – |
| ZONE FLOWS | output | wbs-<place>-zone-N, to the loudspeakers | – |
