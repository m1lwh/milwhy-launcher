use crate::mascot::assets::LoadedGif;
use crate::mascot::season::Season;

/// Logical clips used by the calm behaviour controller. The pack has 72 GIFs,
/// but only the ones that suit a situation are ever loaded and played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Clip {
    Idle,
    IdleAlt,
    Blink,
    Sit,
    Sleep,
    WalkLeft,
    WalkRight,
    Wave,
    Happy,
    Surprised,
}

/// Distance covered by one complete walk cycle. Animation phase is tied to
/// real travelled distance, so the feet stay in sync at any walking speed.
pub const WALK_STRIDE_CYCLE_PX: f32 = 32.0;

/// Total duration of the custom blink sequence in milliseconds.
pub const BLINK_TOTAL_MS: f32 = 360.0;

impl Clip {
    pub fn gif(self) -> &'static str {
        match self {
            Clip::Idle | Clip::IdleAlt => "idle",
            Clip::Blink => "idle-blink",
            Clip::Sit => "sit-idle",
            Clip::Sleep => "sleep-deep",
            Clip::WalkLeft => "walk-left",
            Clip::WalkRight => "walk-right",
            Clip::Wave => "wave",
            Clip::Happy => "happy",
            Clip::Surprised => "surprised",
        }
    }

    /// Stable small id used for visual cache signatures.
    #[allow(dead_code)]
    pub fn id(self) -> u8 {
        match self {
            Clip::Idle => 0,
            Clip::IdleAlt => 1,
            Clip::Blink => 2,
            Clip::Sit => 3,
            Clip::Sleep => 4,
            Clip::WalkLeft => 5,
            Clip::WalkRight => 6,
            Clip::Wave => 7,
            Clip::Happy => 8,
            Clip::Surprised => 9,
        }
    }

    /// Consecutive-frame difference (mean premultiplied RGBA) above which a
    /// hard pose cut in the source GIF is detected. Idle/Sleep/Wave/Happy/
    /// Surprised packs contain separate sub-loops divided by such a cut; we
    /// play a coherent sub-loop and never interpolate across the cut.
    fn split_threshold(self) -> f32 {
        match self {
            Clip::Idle | Clip::IdleAlt | Clip::Wave | Clip::Happy | Clip::Surprised => 18.0,
            Clip::Sleep => 10.0,
            Clip::WalkLeft | Clip::WalkRight => 20.0,
            Clip::Sit => f32::MAX,
            Clip::Blink => f32::MAX,
        }
    }

    /// Walk cycles use the whole file: the large pose changes are the real
    /// step keyframes, not cuts between alternative loops.
    fn full_loop(self) -> bool {
        matches!(self, Clip::WalkLeft | Clip::WalkRight | Clip::Blink)
    }

    /// Which smooth sub-loop of the source GIF to use.
    /// Idle: pose A. IdleAlt: occasional second resting pose. Wave/Happy: the
    /// short cheerful loop with the heart effect. Everything else: first loop.
    fn segment_index(self) -> usize {
        match self {
            Clip::IdleAlt | Clip::Wave | Clip::Happy => 1,
            _ => 0,
        }
    }

    /// Nominal loop duration. Walk clips use a synthetic distance-based clock
    /// (milliseconds are thousandths of a pixel of travelled path).
    pub fn cycle_ms(self) -> f32 {
        match self {
            Clip::Idle | Clip::IdleAlt => 2400.0,
            Clip::Sit => 3000.0,
            Clip::Sleep => 4200.0,
            Clip::Wave | Clip::Happy => 900.0,
            Clip::Surprised => 1100.0,
            Clip::WalkLeft | Clip::WalkRight => WALK_STRIDE_CYCLE_PX * 1000.0,
            Clip::Blink => BLINK_TOTAL_MS,
        }
    }

    pub fn fade_ms(self) -> f32 {
        match self {
            Clip::Blink => 70.0,
            Clip::WalkLeft | Clip::WalkRight => 260.0,
            Clip::Wave | Clip::Happy => 320.0,
            Clip::Surprised => 200.0,
            _ => 420.0,
        }
    }

    /// Clips whose neighbouring frames are separate drawn poses with large
    /// silhouette changes. Interpolating between them leaves semi-transparent
    /// "double" limbs, tails and headwear, so these clips are sampled as
    /// discrete source frames instead (display motion stays at 30 FPS).
    pub fn uses_pose_cut(self) -> bool {
        matches!(
            self,
            Clip::Blink
                | Clip::WalkLeft
                | Clip::WalkRight
                | Clip::Wave
                | Clip::Happy
                | Clip::Surprised
        )
    }

    /// Returns `(frame_a, frame_b, t)` where `frame_a` and `frame_b` are
    /// consecutive frames of the active loop and `t` in `0..1` is the blend
    /// amount. Calm rest clips are interpolated between them on the CPU,
    /// turning the 8-10 FPS source GIFs into smooth 30 FPS breathing without
    /// inventing any new poses or artwork. Pose-cut clips return one discrete
    /// source frame (`frame_a == frame_b`, `t == 0`).
    pub fn frame_at(
        self,
        loaded: &LoadedGif,
        season: Season,
        elapsed_ms: f32,
    ) -> (usize, usize, f32) {
        if self == Clip::Blink {
            let idx = blink_frame_index(season, elapsed_ms);
            return (idx, idx, 0.0);
        }
        let (start, end) = segment_bounds(self, loaded);
        let len = (end.saturating_sub(start)).max(1);
        let cycle = self.cycle_ms().max(1.0);
        let t = elapsed_ms.rem_euclid(cycle) / cycle;
        let pos = t * len as f32;
        let i0 = (pos.floor() as usize).min(len - 1);
        if self.uses_pose_cut() {
            return (start + i0, start + i0, 0.0);
        }
        let frac = (pos - i0 as f32).clamp(0.0, 1.0);
        if frac < 0.001 && i0 == 0 {
            return (start, start, 0.0);
        }
        let i1 = (i0 + 1) % len;
        (start + i0, start + i1, frac)
    }
}

/// Blink frames picked from the source clip. The pack renders a closed-eyes
/// pose only at specific frames and the minimum GIF timing is too slow for a
/// natural blink, so durations are controlled by us.
fn blink_sequence(season: Season) -> (&'static [usize], &'static [f32]) {
    const DUR: &[f32] = &[45.0, 55.0, 140.0, 55.0, 65.0];
    match season {
        // Spring pack has 7 frames; standing open -> half -> closed -> ...
        Season::Spring => (&[0, 1, 2, 1, 0], DUR),
        // Winter / Summer / Autumn have 10 frames: 1 open, 2 half, 3 closed.
        Season::Winter | Season::Summer | Season::Autumn => (&[1, 2, 3, 2, 1], DUR),
    }
}

fn blink_frame_index(season: Season, elapsed_ms: f32) -> usize {
    let (frames, durations) = blink_sequence(season);
    let mut t = elapsed_ms.max(0.0);
    for (i, d) in durations.iter().enumerate() {
        if t < *d {
            return frames[i];
        }
        t -= *d;
    }
    *frames.last().unwrap_or(&0)
}

fn segment_bounds(clip: Clip, loaded: &LoadedGif) -> (usize, usize) {
    let n = loaded.len();
    if n <= 1 {
        return (0, n);
    }
    if clip.full_loop() {
        return (0, n);
    }
    let thr = clip.split_threshold();
    let wanted = clip.segment_index();
    let mut s = 0usize;
    let mut cur = 0usize;
    let mut first: Option<(usize, usize)> = None;
    for i in 1..=n {
        let boundary = if i == n {
            true
        } else {
            loaded.diffs.get(i).copied().unwrap_or(0.0) > thr
        };
        if boundary {
            let seg = (s, i);
            if first.is_none() {
                first = Some(seg);
            }
            if cur == wanted {
                return seg;
            }
            cur += 1;
            s = i;
        }
    }
    first.unwrap_or((0, n))
}

#[derive(Debug, Clone, Copy)]
struct PrevFrame {
    clip: Clip,
    elapsed_ms: f32,
}

/// Owns which clip is visible and handles smooth cross-fades between clips.
pub struct AnimationController {
    current: Clip,
    started_at: f64,
    external_elapsed_ms: Option<f32>,
    prev: Option<PrevFrame>,
    fade_started: f64,
    fade_ms: f32,
}

impl AnimationController {
    pub fn new() -> Self {
        Self {
            current: Clip::Idle,
            started_at: 0.0,
            external_elapsed_ms: None,
            prev: None,
            fade_started: 0.0,
            fade_ms: 1.0,
        }
    }

    pub fn current(&self) -> Clip {
        self.current
    }

    pub fn elapsed_ms(&self, now: f64) -> f32 {
        match self.external_elapsed_ms {
            Some(ms) => ms.max(0.0),
            None => (((now - self.started_at) * 1000.0).max(0.0)) as f32,
        }
    }

    pub fn set_external_elapsed(&mut self, ms: Option<f32>) {
        self.external_elapsed_ms = ms;
    }

    /// Switches to `clip`. Switching to the already active clip keeps its
    /// phase, which prevents restarting loops on every frame.
    pub fn transition(&mut self, clip: Clip, now: f64, fade_ms: f32) {
        if self.current == clip {
            return;
        }
        let prev_elapsed = self.elapsed_ms(now);
        // Cross-fading a walk or reaction pose over the new clip produces
        // visible translucent "ghosts" for up to a second. Those transitions
        // are hard cuts; only calm rest-to-rest transitions keep a soft fade.
        if self.current.uses_pose_cut() || clip.uses_pose_cut() {
            self.prev = None;
            self.fade_ms = 1.0;
        } else {
            self.prev = Some(PrevFrame {
                clip: self.current,
                elapsed_ms: prev_elapsed,
            });
            self.fade_ms = fade_ms.max(16.0);
        }
        self.current = clip;
        self.started_at = now;
        self.external_elapsed_ms = None;
        self.fade_started = now;
    }

    /// Hard reset (used when the mascot is re-enabled/repositioned). No fade.
    pub fn reset(&mut self, clip: Clip, now: f64) {
        self.current = clip;
        self.started_at = now;
        self.external_elapsed_ms = None;
        self.prev = None;
        self.fade_ms = 1.0;
        self.fade_started = now;
    }

    /// Fading-out previous clip: (clip, frozen elapsed, alpha of the old clip).
    pub fn previous(&self, now: f64) -> Option<(Clip, f32, f32)> {
        let prev = self.prev?;
        let t = (((now - self.fade_started) * 1000.0) / self.fade_ms as f64).clamp(0.0, 1.0) as f32;
        if t >= 1.0 {
            return None;
        }
        let alpha = 1.0 - smoothstep(t);
        Some((prev.clip, prev.elapsed_ms, alpha))
    }

    pub fn clear_finished_fade(&mut self, now: f64) {
        if self.prev.is_some() {
            let t = ((now - self.fade_started) * 1000.0) / self.fade_ms as f64;
            if t >= 1.0 {
                self.prev = None;
            }
        }
    }
}

pub fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
