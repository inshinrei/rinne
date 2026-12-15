# Tachyon Flow: feel analysis

Reference only. Internal design analysis for Rinne's test game. We copy feel, not assets or IP (see `design/feel.md`). Video files stay on the box in `/workspace/engine-y/refs/tachyon-flow/` and are not in the design zip.

Written 2026-12-14. Companion: `sources.md` (clip metadata, links, per-clip move notes). The catalog below is merged from it.

## 0. How to read the numbers

- **Observed** = seen in a contact sheet or strip (clip and timestamp given).
- **Estimate** = quantitative value from the video analysis pass (frame counting against a ~1.8 m character). Treat as ±25 %. Every estimate is a starting tunable for `tachyon.ron`, not a fact about the game.
- **Dev/press** = quoted from the developer or an article (links in sources.md).
- Clip timestamps are local clip time. Clip 03 source time = local + 1:48.
- **No air dash was seen in any clip** and none is documented. The Rinne air dash is our own design (movement.md §5.15).

## 1. Clip index

| # | File | Length | Use it for |
|---|---|---|---|
| 01 | 01-steam-race-mode-gameplay.mp4 | 0:59 | race flow, wall runs, bars, zipline, boost pads, pink/grey look |
| 02 | 02-x-blue-greybox-wall-runs.mp4 | 1:01 | **wall runs** (flat + curved), camera roll and lag, blue/grey world |
| 03 | 03-devlog-grey-polygon-gauntlet.mp4 | 1:36 | **grey polygon world**, wall run chains, wall jumps, bars, poles, zipline |
| 04 | 04-bosco-gameplay-compilation.mp4 | 3:21 | swing bars, vault, poles, curved walls, speed trails, long wall-run sections |
| 05 | 05-x-new-anims-ledge-pole.mp4 | 0:57 | animation: flips, pole, ledge hang and drop |
| 06 | 06-x-environment-brutalist-greybox.mp4 | 1:13 | brutalist environment, curved walls, pipe slide |
| 07 | 07-dev-multiplayer-tag-abilities.mp4 | 3:02 | TAG abilities and FX only; low priority for movement |
| 08 | 08-x-swimming.mp4 | 0:57 | swimming (out of scope) |

### Game facts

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


## 2. Findings by area

Format: **finding** (kind) · clips.

### 2.1 Ground locomotion
- Run speed 4–5 body lengths/s = 7.2–9 m/s at 1.8 m (estimate). Near-instant acceleration. · 01 0:15–0:18, 02 0:24–0:26, 04 2:30–2:36.
- Ground turns are snappy but not instant: a slight turn arc, no pivot-in-place at speed (estimate). · 02 0:24–0:27, 06 0:12–0:17.
- Air control is moderate and mostly commits to momentum (estimate). · 02 0:30–0:35 (jumps hold their line), 04 0:35–0:40.
- Running is momentum-based, not sprint-button based (dev/press: 80.lv "Enjoy Smoother Movement").

### 2.2 Jump and landing
- Jump height about 1.5–2× character height, airtime 1–1.5 s, slightly floaty but predictable (estimate; ambiguous whether this counts the run-up arc). · 02 0:12–0:14, 03 0:34–0:38 [2:22–2:26] (long airborne stretches).
- Standard leaps often play a front flip (observed, presentation only). · 04 0:37–0:39 (bar release), 05 0:08–0:09, 0:20.
- Landing roll after high drops pops straight up into a sprint, speed kept (estimate). Skill-based: roll right before touchdown or get stuck in a landing pose (dev/press). · 01 0:25–0:26, 0:31; 02 0:30; 05 0:09.

### 2.3 Wall run (the signature move)
- Works on flat and curved/concave walls. · flat: 02 0:03–0:07, 0:36–0:40; curved: 04 0:52–0:56, 06 0:32–0:35, 0:54–0:58, 02 0:42–0:44.
- Entry at a shallow 20–45° to the wall. Perpendicular hits give a bump or wall kick (estimate). · 02 0:03, 0:11; 03 0:21–0:22 [2:09–2:10].
- Shape: slight upward arc on entry, a plateau, then smooth gravity pull-down. Duration 1.5–2.5 s (estimate). · 02 0:04–0:07, 0:48–0:50.
- Ends with a jump-off or a fall. Chains into another wall run or a roll (estimate). Wall jumps go between parallel walls (observed). · 03 0:24–0:25 [2:12–2:13], 0:43–0:47 [2:31–2:35]; 04 2:08–2:13.
- It began as a wall-run prototype and is the identity of the game (dev/press: 80.lv 2026-02-25).

### 2.4 Slides, vaults, ledges
- Momentum through slides, rolls and swings is extremely high. Slides keep 100 % speed and only shrink the hitbox (estimate). · 02 0:15, 05 0:01, 06 0:12–0:13, 01 0:19.
- Vault over waist-high blocks without breaking stride (observed). · 04 1:33–1:34.
- Ledge hang and climb is slower paced (observed). · 05 0:47–0:56.
- A sliding edge grab and a flip-vault exist (dev/press: Yelzkizi, 80.lv). Not isolated in frames.

### 2.5 Interactables (all momentum builders)
- Swing bar: 360° swing then a forward launch (observed + dev/press: reworked to an immediate swing-off). · 04 0:33–0:40, 1:14–1:27; 03 0:40–0:43 [2:28–2:31].
- Vertical pole: climb or spin, then a directional launch. · 05 0:24–0:28, 04 0:28–0:31, 2:00–2:04.
- Zipline. · 01 0:37–0:39, 03 1:05–1:07 [2:53–2:55].
- Boost pad (forward + up). · 01 0:07, 0:16, 0:36; 06 0:51.
- Tunnel / pipe slide. · 06 0:24–0:31.
- Swimming and dives. · 08 (out of scope).

### 2.6 Camera
- Follows 3–4 m behind, slightly above the head, angled down (estimate). · all third-person clips.
- FOV kick at boosts, bar exits and top speed (estimate). · 04 0:24–0:27, 01 0:07.
- Roll banking of 10–20° into wall runs (estimate; direction to verify). · 02 0:05–0:08, 0:36–0:40 (horizon tilts hard).
- Elastic positional lag: the character drifts off-centre then catches up (estimate). · 02 0:24–0:30, 04 2:08–2:13.
- Tight pull-in on collision in narrow corridors. · 01 0:01–0:05, 02 0:36–0:41.
- Shake only on heavy landings and boosts (estimate). · 02 0:30, 01 0:25.

### 2.7 Animation
- Canned stylized clips plus strong procedural IK: hands on bars and ledges, feet on angled walls. · 04 0:33–0:40, 05 0:47–0:56, 02 0:04–0:07.
- Spine lean into turns. · 02 0:24–0:27, 06 0:12–0:17.
- Acrobatic flourishes (flips, rolls) hide state transitions. Blends are very smooth. · 04 0:37–0:39, 05 0:08–0:09, 0:44.

### 2.8 Game-feel FX
- Radial speed lines at high speed. · 04 0:24–0:27.
- Glowing trails on hands and feet (observed on abilities and boosts; trails on the body at speed are an estimate). · 04 0:07–0:09, 07 throughout (ability VFX).
- Dust on footsteps, slides, landings (estimate; low visibility in frames).

### 2.9 World look
- Brutalist grey/white blocks at massive scale, parallel corridors, wide gaps. · 03 whole clip, 06 0:00–0:25.
- Subtle world-space grid texture reads speed and distance. · 02, 03, 05.
- Flat light, one directional shadow, AO in corners. · 03, 06 0:36–0:47.
- Interactables signposted by emissive neon accents (pink, blue, green) against the grey. · pink pads 01 0:07, 0:16; green pole 05 0:24; blue bars 04 0:36–0:42; purple chevron 03 0:18.

### 2.10 Feel factors ranked (estimate)
1. Momentum preservation. 2. Wall-run camera roll. 3. Neon signposting. 4. Elastic camera lag. 5. Seamless slides. 6. Smooth blending with flourishes. 7. Wall-run gravity arc. 8. FOV kicks and speed lines. 9. Momentum-building interactables. 10. Hand/foot IK.

### Move catalog (from sources.md)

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


## 3. Gaps and caveats
- All numbers are estimates from a 60 fps screen analysis, not engine data.
- Jump height wording is ambiguous (see 2.2); feel.md picks a value and says why.
- Camera roll direction (toward or away from the wall) is not settled from stills; feel.md makes it a signed tunable.
- Sliding edge grab, air tuck, and the dash-like effects in 03 (purple burst) and 07 (abilities) were not confirmed as moves.
- Instagram and Reddit footage was not retrieved.
