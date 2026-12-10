# PLACE.STAGE.WBSps.ca

The **STAGE** of the Ward-Beck XTM (the footer's PLACEMENT drop-up): a 3D set with sixteen positions, the M456 Dual
Mixdown's job done as a picture. Where a position stands is its pan (across = left … right, depth = front …
surround), how tall it stands is how loud (flat = OFF … +10 dB). The rack: the STAGE (M456, eight wide), the
POSITION picked (M456B) and three M477 masters; one mix, `wbs-stage-mix`, 2.0 / 4.0 / 5.1.

## Layout

The face and the engine go together, one repo:

| | |
|---|---|
| `web/` | the STAGE's face, mounted in [XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca) as `PLACE.STAGE.WBSps.ca/` |
| `rust/stage/` | the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) plugin for the STAGE (crate `wbs-stage`, `/api/stage`) |
| `rust/venues/` | the Tap plugin for the places mixed like it (crate `wbs-venues`, `/api/arena`, `/api/stadium`, `/api/studio`, `/api/gathering`, `/api/audience`, `/api/concerthall`, `/api/openfield`; the SPORTS `/api/bobsleigh`, `/api/tennis`, `/api/pingpong`, `/api/hockey`, `/api/boxing`, `/api/swimming`; the picked places `/api/sports`, `/api/places`, whose field the XTM sends on pick): their faces are [Arena](https://github.com/WardBeckSystems/PLACE.ARENA.WBSps.ca), [Stadium](https://github.com/WardBeckSystems/PLACE.STADIUM.WBSps.ca), [Studio](https://github.com/WardBeckSystems/PLACE.STUDIO.WBSps.ca), [Gathering](https://github.com/WardBeckSystems/PLACE.GATHERING.WBSps.ca), [StudioAudience](https://github.com/WardBeckSystems/PLACE.STUDIOAUDIENCE.WBSps.ca), [ConcertHall](https://github.com/WardBeckSystems/PLACE.CONCERTHALL.WBSps.ca) [OpenField](https://github.com/WardBeckSystems/PLACE.OPENFIELD.WBSps.ca), and the sports [Bobsleigh](https://github.com/WardBeckSystems/PLACE.BOBSLEIGH.WBSps.ca), [Tennis](https://github.com/WardBeckSystems/PLACE.TENNIS.WBSps.ca), [PingPong](https://github.com/WardBeckSystems/PLACE.PINGPONG.WBSps.ca), [Hockey](https://github.com/WardBeckSystems/PLACE.HOCKEY.WBSps.ca), [Boxing](https://github.com/WardBeckSystems/PLACE.BOXING.WBSps.ca) [Swimming](https://github.com/WardBeckSystems/PLACE.SWIMMING.WBSps.ca), and the picked [Sports](https://github.com/WardBeckSystems/PLACE.SPORTS.WBSps.ca) and [Places](https://github.com/WardBeckSystems/PLACE.PLACES.WBSps.ca) |

Both crates are mounted in the Tap as `modules/PLACE.STAGE.WBSps.ca/` and built in its workspace (they plug into the Tap's
`plugin/` contract).

Test procedure and link check: [TEST.md](TEST.md).

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (1@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
