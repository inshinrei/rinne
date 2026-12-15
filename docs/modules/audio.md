# module: audio

Layer L2. Depends on: kira (feature "audio"), serde_json (feature "audio"), assets, world, mem. Status: APPROVED 2026-12-14 (see decisions.md). Signatures are sketches (no bodies).


## Types
~~~rust
pub struct Audio { /* kira AudioManager, or no-op without the feature */ voices: Pool<Voice> /* <= MemBudgets.max_voices */ }
#[derive(Copy, Clone, Eq, PartialEq)] pub struct SoundId(Handle<Voice>);      // generational: a finished voice's id reads as stale
impl Audio {
    pub fn play(&mut self, s: Handle<SoundData>, p: PlayParams) -> Option<SoundId>;                 // None when out of voices
    pub fn play_at(&mut self, s: Handle<SoundData>, pos: Vec3, p: PlayParams) -> Option<SoundId>;   // spatial, optional
    pub fn stop(&mut self, id: SoundId, fade: f32);
    pub fn set_listener(&mut self, t: Affine3A);
    pub fn set_bus_volume(&mut self, bus: Bus, v: f32);
}
#[derive(Copy, Clone)] pub struct PlayParams { pub volume: f32, pub pitch: f32, pub looping: bool, pub bus: Bus }
#[derive(Copy, Clone, Eq, PartialEq, Deserialize)] pub enum Bus { Sfx, Music, Ui }

/// Closed set of cue keys, one per bank "events" key. Index into the compiled bank: no string lookup at runtime.
#[derive(Copy, Clone, Eq, PartialEq)] #[repr(u8)]
pub enum EventKey { Jumped, LandedSoft, LandedHard, LandedRoll, FootstepLeft, FootstepRight, SlideStart, SlideEnd,
    TraversalStartVault, TraversalStartMantle, TraversalStartClimbUp, TraversalStartLadderTop,
    TraversalEndVault, TraversalEndMantle, TraversalEndClimbUp, TraversalEndLadderTop,
    LedgeGrabbed, LedgeReleased, Shimmy, WallRunStart, WallRunEnd, WallJumped, WallClimbStart, LadderEnter, LadderExit, Roll, Respawned,
    AirDashStart, AirDashEnd, BoostPad, WallRunCurve /*v4: loop swap on curved walls*/, Custom0, Custom1, Custom2, Custom3, Custom4, Custom5, Custom6, Custom7 }   // Custom* map from MovementEvent::Custom(id) so a game's own moves can have sound without engine changes
impl EventKey { pub const COUNT: usize; pub fn from_event(e: &MovementEvent) -> Option<(Self, f32 /*impact, 0 if n/a*/)>; }

/// Compiled from bank.json at load (cold path). Hot path indexes cues by EventKey.
pub struct MovementSoundBank { cues: [Option<Cue>; EventKey::COUNT], clips: Vec<Handle<SoundData>> }
pub struct Cue { clips: ArrayVec<u16, 8> /* indices into clips */, pick: Pick, volume: [f32; 2], pitch: [f32; 2], cooldown_s: f32,
                 max_voices: u8, impact: Option<ImpactCurve>, looping: bool, bus: Bus, stop_on: Option<EventKey>, stop_fade_s: f32 }
impl MovementSoundBank { pub fn load(assets: &mut Assets, path: &str) -> Result<Self, BankError>; }   // resolves ids, loads OGGs, validates

/// Engine helper (game-side mapping). Narrow borrows, no Ctx.
pub fn movement_sounds(audio: &mut Audio, events: &[MovementEvent], bank: &MovementSoundBank, state: &mut CueState, now: f32, rng: &mut Rng32);
~~~

## bank.json schema (version 1)
One file per bank, authored by the audio side as OGG + `spec.md` + `bank.json`, e.g. `<audio-source-dir>/<id>/`, shipped to `games/test-a16277/assets/audio/<id>/`. `<audio-source-dir>` is the audio folder in the team workspace outside this repository. Paths are relative to the bank.json folder. **JSON is the exception to D16 (RON):** it is a tool-delivered file, parsed with serde_json at load only. Unknown fields are an error (`deny_unknown_fields`); a missing file is not (see invariants).

~~~json
{
  "version": 1,
  "sounds": {
    "footstep_01": { "file": "footstep_01.ogg", "gain_db": -3.0, "loop": false, "bus": "Sfx" },
    "land_hard":   { "file": "land_hard.ogg" },
    "slide_loop":  { "file": "slide_loop.ogg", "loop": true }
  },
  "events": {
    "FootstepLeft":  { "sounds": ["footstep_01", "footstep_02"], "pick": "round_robin",
                       "volume": [0.8, 1.0], "pitch": [0.97, 1.03], "cooldown_s": 0.08, "max_voices": 2 },
    "LandedHard":    { "sounds": ["land_hard"], "volume_by_impact": { "min": 8.0, "max": 20.0, "gain": [0.4, 1.0] } },
    "SlideStart":    { "sounds": ["slide_loop"], "loop_until": "SlideEnd" },
    "SlideEnd":      { "stop": "SlideStart", "fade_s": 0.15 }
  }
}
~~~

| Field | Type | Default | Maps to |
|---|---|---|---|
| `version` | u32 | required (`1`) | checked at load |
| `sounds.<id>` | object; id matches `[a-z0-9_]+`, unique | — | a clip: one OGG decoded fully at load into `SoundData` |
| `sounds.<id>.file` | string, relative path to a `.ogg` | required | `assets.sounds` load |
| `sounds.<id>.gain_db` | f32 dB | 0.0 | multiplied into `PlayParams.volume` (10^(dB/20)) |
| `sounds.<id>.loop` | bool | false | `PlayParams.looping` |
| `sounds.<id>.bus` | `"Sfx"` / `"Music"` / `"Ui"` | `"Sfx"` | `PlayParams.bus` |
| `events.<EventKey>` | object; key is an `EventKey` variant name | — | a cue; keys not in the bank stay silent |
| `events.*.sounds` | array of sound ids (1–8) | [] | clips to choose from (empty only with `stop`) |
| `events.*.pick` | `"round_robin"` / `"random"` / `"first"` | `"round_robin"` | variation choice; random uses the presentation RNG, never sim |
| `events.*.volume` | [min, max] linear, each 0–2 | [1.0, 1.0] | uniform random in range → `PlayParams.volume` |
| `events.*.pitch` | [min, max] playback-rate ratio, each 0.5–2 | [1.0, 1.0] | uniform random in range → `PlayParams.pitch` |
| `events.*.cooldown_s` | f32 ≥ 0 | 0.0 | minimum time between plays of this cue |
| `events.*.max_voices` | u8 1–8 | 4 | concurrent voices for this cue; extra plays are dropped |
| `events.*.volume_by_impact` | {min, max: f32 m/s, gain: [f32; 2]} | none | for `Landed*`: gain lerps from gain[0] at impact ≤ min to gain[1] at ≥ max, multiplied into volume (impact = `MovementEvent::Landed.impact`) |
| `events.*.loop_until` | EventKey | none | marks the cue looping; the voice stops (with `fade_s`) when that event arrives |
| `events.*.stop` | EventKey | none | this event stops the voice(s) of the named cue |
| `events.*.fade_s` | f32 ≥ 0 | 0.1 | fade used by `stop` / `loop_until` |

EventKey ↔ MovementEvent: `Jumped`←`Jumped`; `LandedSoft`/`LandedHard`/`LandedRoll`←`Landed {kind}`; `FootstepLeft`/`FootstepRight`←`Footstep {foot}`; `TraversalStart*`/`TraversalEnd*`←`TraversalStart/End {kind: Vault|Mantle|ClimbUp|LadderTop}`; the rest map one-to-one by name (`SlideStart`, `SlideEnd`, `LedgeGrabbed`, `LedgeReleased`, `Shimmy`, `WallRunStart`, `WallRunEnd`, `WallJumped`, `WallClimbStart`, `LadderEnter`, `LadderExit`, `Roll`, `Respawned`). Types in the table are the serde types of `BankFile` / `SoundDef` / `CueDef` (`serde(default)` for every default above).

## Responsibilities / invariants
- Audio is presentation: driven by events after the tick, never feeds sim.
- Missing sound file or unknown sound id at load = that clip silent + one warning at load (never in the hot path). Unknown event key, bad range, duplicate id, or `version` mismatch = `BankError` with the JSON path.
- Voice limit: `MemBudgets.max_voices` (32). Out of voices = drop the new sound, count `OverflowDrops`.
- Events consumed once per frame, after all of that frame's ticks.

## Performance & memory
- **Hot path:** `movement_sounds` (events → cues → `Audio::play`), once per frame; the mixing callback runs on kira's audio thread.
- **Allocation policy:** mapping is allocation-free (compiled bank indexed by `EventKey`, fixed arrays, ArrayVec of ≤ 8 clips, no strings, no maps). `Audio::play` calls into kira and may allocate a few small objects; it runs under `AllocTag::Audio` with a cap of 8 allocs per play. The audio callback must not allocate or take locks (kira's design; verify in R-090). Decode OGG at load; no file I/O or decode after init.
- **Data layout:** `cues` is a fixed array of ~27 entries (a few KB), contiguous; `clips` holds handles (8 B). Voice table is a `Pool<Voice>` ≤ 32.
- **Memory budget:** decoded audio ≤ 24 MiB total (48 kHz mono f32 ≈ 187.5 KiB/s); one clip ≤ 5 s, loops ≤ 30 s; loads over budget fail with `AssetError::Budget`. Music streaming is out of the milestone.
- **Budget share:** F4 = 0.05 ms per frame on the main thread (0.6 %); audio thread mix ≤ 0.25 ms per 5.33 ms callback (5 %).
- **Measured by:** bench `events_to_sounds` (≤ 5 µs for 32 events), scope `frame.audio`, `Counter::AudioAllocs` per play, overlay voice count.

## Left out
Streaming music, DSP effects, occlusion, HRTF.
