# Tachyon Flow: reference clips and sources

Internal reference only, for Rinne test-game design (movement, animation, traversal feel, grey polygon world). Do not redistribute or upload these files.

Collected 2026-12-14. All clips are 1280x720 H.264 MP4, each under 150 MB. Contact sheets: 1 fps, 4x3 tiles, local clip time burned in (yellow, top-left).

Timestamps below are **local clip time** unless marked "source". For clip 03, source time = local time + 1:48.

Observations come from still frames (contact sheets plus a few 6 fps strips). Moves marked *(possible)* or *(uncertain)* are not confirmed. The magenta overlay text in the dev's clips is the watermark "IG/TikTok/X: @jankyanims", not a move label.

## Priority for Ivan: wall runs and air dashes

- **Wall runs: well covered.** The clearest clips are **02** (almost the whole minute is wall runs on a blue/grey polygon city), **01** (race track, horizontal wall runs from 0:01), **03** (grey polygon gauntlet, wall runs from local 0:19) and **04** (2:08–2:58, blue greybox wall runs).
- **Air dash: not confirmed in any clip.** No store, press or dev text found names a dash. The "dash" hits on the Steam page are video manifest keys (`dashManifests`), not move names. Frames that could be mistaken for one:
  - 01 0:01–0:05 and 0:47: body stretched horizontal in the air. At 0:01–0:05 it is against a wall (wall run). At 0:47 it is a horizontal airborne pose over a gap, most likely a dive, jump or wall-run exit *(uncertain)*.
  - 03 local 0:18–0:21: purple burst next to a wall while airborne. Looks like an impact/ability VFX during a wall interaction, not a dash *(uncertain)*.
  - 04 0:24–0:27: cyan/pink streaks behind the character on flat ground and at a jump. Speed trail VFX.
  - 06 0:28–0:30: cyan trail inside the pipe tunnel. Underwater or slide trail.
  - 07: cyan/pink energy streaks belong to TAG-mode abilities (vision mode, attacks, shields).
  - If an air dash exists, it may be in footage not retrieved (Instagram, Reddit). Treat it as unconfirmed, not absent.

## Game facts

- **Title:** Tachyon Flow. Steam app 4413210: https://store.steampowered.com/app/4413210/Tachyon_Flow/
- **Developer/publisher:** JankyAnims (solo; Unity).
- **Platform:** Windows PC. **Release:** Coming soon / TBA.
- **Genre:** Action, platformer. **Third-person** parkour runner. Player character **Kaia**.
- **Modes:** single-player courses and races, with ghost replays and leaderboards (seen in 03). A multiplayer **TAG** demo was shown in Oct 2026 (07). Custom characters via VRM upload (X, 2026-10-11).
- **Store blurb:** "Run around, traverse obstacle courses, and weave through environments creatively in this third person parkour runner!" / "Play as Kaia, running through courses and using your parkour abilities to traverse the environment in any way you see fit."
- **Socials:** X @jankyanims, Instagram @jankyanims, Discord, Reddit (r/Unity3D dev updates).
- **Movement design points from the dev, via press:**
  - Momentum-based running replaced a generic run/sprint system (80.lv, "Enjoy Smoother Movement").
  - Skill-based, no auto-assist: "You have to press Space to roll right before you hit the ground, or you get stuck in a small landing pose. Have to press Ctrl midair to tuck over obstacles in time/on the ground to slide under things, or you get held up" (JankyAnims, quoted by 80.lv).
  - Swing bars reworked to an immediate swing-off; chaining reworked swings with new pole mechanics and pole launches (80.lv, 2026-05-26).
  - Started as a wall-running demo (80.lv, 2026-02-25; Yelzkizi).

## Clips

| # | File | Duration | Source |
|---|------|----------|--------|
| 01 | 01-steam-race-mode-gameplay.mp4 | 0:59 | Steam trailer "Race Mode Gameplay" |
| 02 | 02-x-blue-greybox-wall-runs.mp4 | 1:01 | X, JankyAnims, 2026-03-12 |
| 03 | 03-devlog-grey-polygon-gauntlet.mp4 | 1:36 | YouTube, JankyAnims devlog, trimmed |
| 04 | 04-bosco-gameplay-compilation.mp4 | 3:21 | YouTube, Bosco Weekly |
| 05 | 05-x-new-anims-ledge-pole.mp4 | 0:57 | X, JankyAnims, 2026-03-23 |
| 06 | 06-x-environment-brutalist-greybox.mp4 | 1:13 | X, JankyAnims, 2026-03-25 |
| 07 | 07-dev-multiplayer-tag-abilities.mp4 | 3:02 | YouTube, JankyAnims TAG demo |
| 08 | 08-x-swimming.mp4 | 0:57 | X, JankyAnims, 2026-11-03 |

### 01 — 01-steam-race-mode-gameplay.mp4
- Source: Steam store page, trailer "Race Mode Gameplay" (manifest id 817769405), https://store.steampowered.com/app/4413210/Tachyon_Flow/ . Author: JankyAnims.
- Duration 59.5 s. Full trailer, downscaled from 1080p to 720p. 27 MB.
- Third-person chase camera, grey/pink brutalist greybox race track, purple boost-pad chevrons.
- Moves: horizontal wall runs in a corridor (0:01–0:05, 0:08–0:10), wall runs (0:13–0:14, 0:21–0:23, 0:42–0:45), bar hangs (0:12, 0:20), vertical pole (0:17), slides/rolls (0:19, 0:25–0:26, 0:31, 0:52), zipline hang (0:37–0:39), horizontal airborne pose (0:47, uncertain), finish (0:53–0:54), logo 0:56–0:58.
- Sheets: 01-steam-race-mode-gameplay-sheet-01.jpg … -05.jpg

### 02 — 02-x-blue-greybox-wall-runs.mp4
- Source: X, https://x.com/jankyanims/status/2031913548725755904 , JankyAnims, 2026-03-12. Caption: "Figured I'll post this one here too for those who haven't seen it yet! Super appreciative of everyone who pushed and convinced me to keep developing this idea into a full fledged game."
- Duration 60.5 s, 30 fps, full clip. 16 MB.
- Third-person, blue and light-grey polygon city, grid-textured walls. **Best clean wall-run reference.**
- Moves: wall runs almost throughout: 0:03–0:07, 0:11–0:13, 0:19–0:20, 0:23, 0:27–0:28, 0:32, 0:34, 0:36–0:37, 0:39–0:40, 0:43–0:44, 0:48–0:50, 0:53, 0:57, 0:59. Slide close-up 0:15; roll/tumble 0:30; low slide 0:47.
- Sheets: 02-x-blue-greybox-wall-runs-sheet-01.jpg … -05.jpg

### 03 — 03-devlog-grey-polygon-gauntlet.mp4
- Source: YouTube "Tachyon Flow, Plus-Sized Devlog Update", JankyAnims, 2026-10-05, 8:50. https://www.youtube.com/watch?v=ZBiSyAT7PUg
- Trim: source 1:48–3:24 (108 s + 96 s). Local 0:00 = source 1:48. 42 MB.
- Race "Talia's Lab Rat Gauntlet" against a cyan ghost (VelvetBadger7). Grey polygon platforms and walls, grid texture, sky. **Best reference for the grey test-polygon world.** HUD: world record, attempts, total time, ghost distance.
- Moves: start stretch and slide (local 0:06–0:11); slides (0:13–0:16); airborne beside wall with purple burst (0:18–0:21); wall run then push off wall (0:22–0:25); wall climbs and flips (0:26–0:30); slide (0:34–0:35); wall runs (0:36–0:39); bars and poles (0:31, 0:40–0:45); wall runs and wall jumps between blocks (0:43, 0:46, 0:48, 0:57–0:58, 1:00, 1:04); zipline hang (1:05–1:07); landing (1:08); results from 1:11.
- Subtitles (dev commentary): local ~0:19–0:24 "No wonder they got such a good time… just skipping a wall run like that!"; ~0:27–0:31 "And finding unintended ways to use bars…"; ~0:34 "Hey… you're not supposed to just skip that!". So players chain moves to skip intended sections.
- After local ~1:12: results, menus, level editor, cosmetics. Not movement.
- Sheets: 03-devlog-grey-polygon-gauntlet-sheet-01.jpg … -08.jpg

### 04 — 04-bosco-gameplay-compilation.mp4
- Source: YouTube "New Third-Person Parkour Runner Game | Tachyon Flow Gameplay", Bosco Weekly, 2026-07-06. https://www.youtube.com/watch?v=dXMI3jiMrPg . Full clip, 3:21. 71 MB.
- Chapters (description): 0:00 Tachyon Flow; 0:06 Parkour Free Run; 0:32 Swing Gameplay; 1:01 Wall Run Gameplay; 1:11 Swing Gameplay 2; 1:30 Vault Gameplay; 1:52 Swing Gameplay 3; 2:05 Gameplay; 3:02 Swing Gameplay 4. Description calls it "momentum-based traversal".
- Camera: third-person, some close-ups. Mostly white/blue greybox; 1:46–2:04 rooftop/container area.
- Moves: slides (0:03, 0:05–0:06); cyan speed trails (0:07–0:09, 0:24–0:27); green ladder/pole climb (0:09–0:10, 0:28–0:31); wall runs (0:14–0:15, 0:18, 0:20); swing bars with flips and spin releases (0:33–0:40, 1:14–1:27); slide into bowl (0:42); curved-wall runs (0:52–0:56); wall-run chapter (1:01–1:07); **vault over a low block** (1:33–1:34); wall climb on block face (1:41, 1:45); poles (1:52, 2:00–2:04); dense wall runs in blue greybox (2:08–2:13, 2:16, 2:20, 2:22, 2:24, 2:28, 2:31–2:33, 2:40–2:47, 2:53–2:54, 2:57); pole swings (3:04–3:09). Outro from ~3:14.
- Sheets: 04-bosco-gameplay-compilation-sheet-01.jpg … -17.jpg

### 05 — 05-x-new-anims-ledge-pole.mp4
- Source: X, https://x.com/jankyanims/status/2035878835796033536 , JankyAnims, 2026-03-23. Caption: "Heya, took a small break. Here's a quick vid of first iteration of some new anims I'm working on, still some JANK to iron out but they're feelin pretty good! Spot the Tomb Raider reference..."
- Duration 57.4 s, full clip. 13 MB.
- White grid greybox, third-person plus close-ups. **Best animation reference** (early anim pass).
- Moves: slide (0:01, 0:15); wall runs (0:07, 0:11, 0:23); flips (0:08–0:09, 0:20, 0:44); dive to pole (0:24); pole climb/spin (0:25–0:28); wall/ledge climb (0:33–0:37); ledge hang and drop (0:47–0:56, likely the Tomb Raider reference).
- Sheets: 05-x-new-anims-ledge-pole-sheet-01.jpg … -05.jpg

### 06 — 06-x-environment-brutalist-greybox.mp4
- Source: X, https://x.com/jankyanims/status/2036942856674566146 , JankyAnims, 2026-03-25. Caption: "Started doing some initial ideation on actual environments. I'm figuring I can end up with a mix of areas, some more techy/futuristic, and some more brutalist/concrete jungle type like this."
- Duration 73.0 s, full clip. 19 MB.
- White/grey brutalist concrete, stairs, round tunnels, blue curved walls, pipes. **Good environment-look reference.**
- Moves: slides (0:13, 0:22, 0:45–0:46, 0:49, 1:01); run into round pipe (0:24–0:26); underwater tunnel swim/glide with cyan trail (0:27–0:31); curved-wall runs (0:32–0:35, 0:54–0:58); roll (0:41); boost pad (0:51); bar hang (0:52); wall run on red wall (1:00).
- Sheets: 06-x-environment-brutalist-greybox-sheet-01.jpg … -07.jpg

### 07 — 07-dev-multiplayer-tag-abilities.mp4
- Source: YouTube "Tachyon Flow Update - MULTIPLAYER! A first look at the TAG game mode", JankyAnims, 2026-10-23. https://www.youtube.com/watch?v=dnp6YQsPMgM . Full clip, 3:02. 72 MB. Same video as Steam trailer "Multiplayer Tag Gameplay".
- Description: "Okay, BIIIG announcement. Multiplayer!! I didn't think I was going to bother, but implementing ghosts gave me an idea for a way to do it... anyways, made a short demo vid of the first game mode, TAG, and some of the gameplay abilities within."
- Blue/purple neon city, HUD with ability slots F and Q ("SWAP"), charge pips, timer. Slides and jumps (e.g. 0:10, 1:40, 2:00, 2:05), occasional wall contact. Most effects are TAG abilities: energy bursts, shields/bubbles, projectiles, yellow silhouette vision mode (0:47–0:50, 2:06, 2:55–2:56), fog (1:17–1:25, 2:42–2:44).
- Lower priority for movement feel. Useful for ability VFX and multiplayer ghosts only.
- Sheets: 07-dev-multiplayer-tag-abilities-sheet-01.jpg … -16.jpg

### 08 — 08-x-swimming.mp4
- Source: X, https://x.com/jankyanims/status/2117687680373071872 , JankyAnims, 2026-11-03. Caption: "Yep, I even added some swimming!"
- Duration 56.7 s, full clip. 15 MB.
- Dive variants with on-screen labels: "STRAIGHT DIVE" (0:04–0:09), "PENCIL DIVE" (0:16–0:23), "CANNONBALL" (0:31–0:36); underwater swim (0:45–0:47, 0:52–0:55); surface swim (0:10–0:13, 0:24–0:26, 0:37–0:43, 0:48–0:51). Extra traversal, not a priority.
- Sheets: 08-x-swimming-sheet-01.jpg … -05.jpg

## Move and traversal catalog

Times are local clip time. 03 source time in brackets.

| Move / trick | Where seen | Confidence |
|---|---|---|
| **Wall run** (horizontal, along a wall) | 01 0:01–0:05, 0:08–0:10, 0:13–0:14, 0:21–0:23, 0:42–0:45; 02 0:03–0:07, 0:11–0:13, 0:19–0:20, 0:23, 0:27–0:28, 0:34, 0:36–0:37, 0:39–0:40, 0:43–0:44, 0:48–0:50, 0:53, 0:59; 03 0:22–0:23 [2:10–2:11], 0:36–0:39 [2:24–2:27], 0:46 [2:34], 0:57–0:58 [2:45–2:46], 1:04 [2:52], 1:06–1:07 [2:54–2:55]; 04 0:18, 0:20, 1:01–1:07, 2:08–2:13, 2:16, 2:20, 2:22, 2:24, 2:31–2:33, 2:40–2:47, 2:53–2:54; 05 0:07, 0:11, 0:23 | Clear |
| **Curved-wall run** | 04 0:52–0:56; 06 0:32–0:35, 0:54–0:58 | Clear |
| **Wall jump / push off wall** | 03 0:23–0:25 [2:11–2:13], 0:43 [2:31], 0:48 [2:36]; 04 2:28 (leaving wall) | Possible: exits from wall runs, not clearly a separate input |
| **Wall climb / vertical wall run** | 03 0:29–0:30 [2:17–2:18]; 04 1:41, 1:45; 05 0:33–0:37 | Possible |
| **Air dash** | none confirmed | Not seen |
| **Slide** (ground, under obstacles; Ctrl per dev) | 01 0:19, 0:52; 02 0:15, 0:47; 03 0:08 [1:56], 0:13–0:16 [2:01–2:04], 0:34–0:35 [2:22–2:23]; 04 0:03, 0:05–0:06, 0:42; 05 0:01, 0:15; 06 0:13, 0:22, 0:45–0:46, 0:49, 1:01; 07 2:00, 2:05 | Clear |
| **Roll** (landing roll; Space before ground per dev) | 01 0:25–0:26, 0:31; 02 0:30; 03 ~1:08 [~2:56]; 06 0:41 | Likely |
| **Air tuck over obstacles** (Ctrl midair per dev) | not isolated in frames | From dev quote only |
| **Vault** (over low block, hands plant) | 04 1:33–1:34 | Clear |
| **Flip / aerial rotation** | 04 0:37–0:39 (bar release), 0:50; 05 0:08–0:09, 0:20, 0:44; 03 0:26–0:28 [2:14–2:16] | Clear as animation |
| **Swing bar** (hang, swing, swing-off) | 01 0:12, 0:20; 03 0:31 [2:19], 0:40–0:43 [2:28–2:31]; 04 0:33–0:40, 1:14–1:27; 06 0:52 | Clear |
| **Pole** (vertical pole climb, spin, pole launch) | 01 0:17, 0:27–0:28; 03 0:44–0:45 [2:32–2:33]; 04 0:09–0:10, 0:28–0:31, 1:52, 2:00–2:04, 3:04–3:09; 05 0:24–0:28 | Clear |
| **Zipline / cable hang** | 01 0:37–0:39; 03 1:05–1:07 [2:53–2:55] | Clear |
| **Grapple** | none | Not seen |
| **Ledge grab / ledge hang / drop** | 05 0:47–0:56; 01 0:51 | Clear for hang |
| **Sliding ledge grab** (slide into ledge, grab, slide along, flip up) | not isolated in frames | Press (Yelzkizi, 80.lv) |
| **Boost pad** (purple chevrons) | 01 0:07, 0:16, 0:36; 06 0:51 | Clear |
| **Momentum chaining / skips** | 03 commentary 0:19–0:34 about skipping a wall run and unintended bar use; continuous chains in 01, 02, 04 | Clear as play style |
| **Dive / horizontal airborne pose** | 01 0:47; 05 0:24 (dive to pole) | Uncertain |
| **Pipe tunnel** (run in, underwater glide) | 06 0:24–0:31 | Clear |
| **Swimming and dive variants** | 08 whole clip | Clear |
| **Speed trail VFX** (cyan/pink) | 04 0:07–0:09, 0:24–0:27 | Clear as VFX |
| **Ghost replay racing, leaderboards** | 03 0:00–0:05 and throughout | Clear |
| **TAG abilities** (F/Q, shields, projectiles, vision mode) | 07 throughout | Mode-specific |
| **Level editor, cosmetics, VRM characters** | 03 1:19–1:35; X 2026-10-11 | Out of movement scope |

## Other downloaded sources (kept in _raw/, not in the clip set)

- _raw/yt-Telk6wjhpbg.mp4 — "Tachyon Flow - Gameplay Trailer", New Indie Games, 2026-09-03, 0:54. Same race footage as 01.
- _raw/yt-Bbtm2w6PVPU.mp4 — "the smoothest parkour game you'll see this year", Indie Game Joe, 2026-08-31, 0:54, vertical. Same race footage as 01.
- _raw/x-2094312482781438425.mp4 — X 2026-08-31, vertical, low-res race track: "Showing off a bit of progress on some new moves".
- _raw/x-2031759322129314269.mp4 — X 2026-03-11, early white test space: runs, slides, wall run, pole.
- _raw/x-2109115366974849466.mp4 — X 2026-10-11, custom VRM characters.
- _raw/steam-tag.mp4 — Steam "Multiplayer Tag Gameplay", same as 07.

## Non-video sources

- Steam: https://store.steampowered.com/app/4413210/Tachyon_Flow/
- SteamDB: https://steamdb.info/app/4413210/
- Gematsu: https://www.gematsu.com/games/tachyon-flow
- 80.lv, 2026-02-25, gymnastics tricks, sliding edge grab: https://80.lv/articles/this-cool-parkour-game-levels-up-with-gymnastics-tricks
- 80.lv, 2026-05-26, spin moves, swing/pole rework: https://80.lv/articles/tachyon-flow-parkour-game-adds-new-fluid-spin-moves
- 80.lv, smoother movement, momentum, Space roll / Ctrl slide and tuck: https://80.lv/articles/tachyon-flow-parkour-game-just-got-even-smoother
- Yelzkizi, 2026-03-03, move list: https://yelzkizi.org/tachyon-flow-parkour-game-with-gymnastics-tricks/
- Reddit dev update (not retrieved, blocked from this machine): https://www.reddit.com/r/Unity3D/comments/1ro9vyx/tachyon_flow_update_3_improved_overall_ground/

## Not retrieved

- Instagram @jankyanims: not downloaded.
- Reddit: 403 / timeouts from this machine.
- X search via API returned no posts for the account; X clips were found another way and downloaded with yt-dlp.
