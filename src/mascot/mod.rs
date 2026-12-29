mod animation;
mod assets;
mod assets_list;
mod interaction;
mod render;
mod routes;
pub mod season;

pub use routes::SurfaceKind;

use crate::app::Page;
use crate::mascot::animation::{smoothstep, AnimationController, Clip, BLINK_TOTAL_MS};
use crate::mascot::assets::{AnimationAssets, VisualLayer};
use crate::mascot::interaction::{InteractionController, PointerEvents};
use crate::mascot::routes::{RouteManager, SidebarGeom, Surface};
use crate::mascot::season::{Season, SeasonManager};
use crate::models::config::{MascotConfig, MascotSize};
use crate::theme::Palette;
use egui::{Context, Pos2, Rect, Vec2};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Fraction of the canvas width occupied by the widest sprite in the packs
/// (autumn). Used to keep the whole sprite inside the sidebar column and
/// landing blocks.
const SPRITE_WIDTH_FRAC: f32 = 0.98;
/// Repaint interval while the mascot is animating: ~30 FPS.
const FRAME_MS: u64 = 33;

/// Registers the top edge of a UI block (card, panel) as a landing surface.
pub fn register_block(ui: &egui::Ui, rect: Rect) {
    routes::register_block_rect(ui, rect);
}

/// Registers a landing block rect when only the context is available.
pub fn register_block_rect_ctx(ctx: &Context, rect: Rect) {
    routes::register_block_rect_ctx(ctx, rect);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Idle,
    Sitting,
    Sleeping,
    Walking,
    Reacting,
    Dragged,
    Falling,
    Settling,
}

#[derive(Clone)]
struct WalkState {
    from_x: f32,
    to_x: f32,
    start: f64,
    dur: f64,
    surface: Surface,
}

#[derive(Clone)]
struct SettleState {
    from: Pos2,
    to: Pos2,
    start: f64,
    dur: f64,
    surface: Surface,
    walk_clip: Option<Clip>,
}

#[derive(Clone)]
struct FallState {
    from: Pos2,
    to: Pos2,
    start: f64,
    v0: f32,
    gravity: f32,
    surface: Surface,
}

#[derive(Clone, Copy)]
struct SeasonFade {
    season: Season,
    clip: Clip,
    elapsed_ms: f32,
    start: f64,
    dur: f64,
}

struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x1234_5678_9abc_def0);
        Self {
            state: (nanos ^ 0x9e37_79b9_7f4a_7c15).max(1),
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }

    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next_f32()
    }

    fn range_f64(&mut self, a: f32, b: f32) -> f64 {
        self.range(a, b) as f64
    }

    fn chance(&mut self, p: f32) -> bool {
        self.next_f32() < p
    }
}

pub struct MascotController {
    seasons: SeasonManager,
    active_season: Season,
    assets: AnimationAssets,
    anim: AnimationController,
    routes: RouteManager,
    interaction: InteractionController,
    rng: SimpleRng,
    initialized: bool,
    page: Page,
    last_page: Option<Page>,
    /// Internal animation clock. It only advances while the mascot is visible
    /// and the window is neither minimized nor covered by a modal.
    clock: f64,
    last_frame_time: Option<f64>,
    anchor: Pos2,
    canvas_px: f32,
    facing_left: bool,
    mode: Mode,
    current_surface: Option<Surface>,
    idle_alt: bool,
    next_blink_at: f64,
    blink_until: f64,
    next_pose_swap_at: f64,
    next_plan_at: f64,
    last_activity_at: f64,
    walk: Option<WalkState>,
    settle: Option<SettleState>,
    fall: Option<FallState>,
    react_until: f64,
    react_resume_sit: bool,
    sitting_until: f64,
    sleeping_until: f64,
    season_fade: Option<SeasonFade>,
    prev_focused: bool,
    reduced_motion: bool,
    pos_dirty: bool,
}

impl MascotController {
    pub fn new() -> Self {
        let seasons = SeasonManager::new();
        let active_season = seasons.current();
        let reduced_motion = ["MILWHY_REDUCED_MOTION", "REDUCED_MOTION"]
            .iter()
            .any(|key| {
                std::env::var(key)
                    .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
                    .unwrap_or(false)
            });
        Self {
            seasons,
            active_season,
            assets: AnimationAssets::new(),
            anim: AnimationController::new(),
            routes: RouteManager::new(),
            interaction: InteractionController::new(),
            rng: SimpleRng::new(),
            initialized: false,
            page: Page::Home,
            last_page: None,
            clock: 0.0,
            last_frame_time: None,
            anchor: Pos2::new(80.0, 400.0),
            canvas_px: MascotSize::Medium.canvas_px(),
            facing_left: false,
            mode: Mode::Idle,
            current_surface: None,
            idle_alt: false,
            next_blink_at: 0.0,
            blink_until: 0.0,
            next_pose_swap_at: 0.0,
            next_plan_at: 0.0,
            last_activity_at: 0.0,
            walk: None,
            settle: None,
            fall: None,
            react_until: 0.0,
            react_resume_sit: false,
            sitting_until: 0.0,
            sleeping_until: 0.0,
            season_fade: None,
            prev_focused: true,
            reduced_motion,
            pos_dirty: false,
        }
    }

    /// Starts a new frame: clears surfaces and the landing-block collector
    /// before the UI registers this frame's sidebar geometry and blocks.
    pub fn begin_frame(&mut self, ctx: &Context, page: Page) {
        self.page = page;
        self.routes.begin_frame();
        routes::clear_collected_blocks(ctx);
    }

    /// Registers a safe free zone (sidebar rest band above the bottom block).
    pub fn register_free(&mut self, clip: Rect, line_rect: Rect, kind: SurfaceKind, rest: bool) {
        self.routes.add_free(self.page, kind, line_rect, rest, clip);
    }

    /// Registers the left sidebar column geometry for the current frame.
    pub fn register_sidebar(&mut self, rect: Rect, compact: bool) {
        self.routes.set_sidebar(SidebarGeom { rect, compact });
    }

    /// Current effective season label for settings UI.
    pub fn season_label(&self, ru: bool) -> &'static str {
        self.seasons.current().label(ru)
    }

    /// Automatic season label (ignoring a DEV override).
    pub fn auto_season_label(&self, ru: bool) -> &'static str {
        self.seasons.auto().label(ru)
    }

    pub fn is_manual_season(&self) -> bool {
        self.seasons.has_manual()
    }

    #[allow(dead_code)]
    pub fn current_season(&self) -> Season {
        self.seasons.current()
    }

    /// Applies (or clears) the owner-only DEV season override.
    pub fn set_dev_override(&mut self, manual: Option<Season>) {
        if let Some(new_season) = self.seasons.set_manual(manual) {
            self.apply_season_change(new_season);
        }
    }

    pub fn reset_position(&mut self) {
        self.interaction.abort_drag();
        self.initialized = false;
        self.last_page = None;
        self.mode = Mode::Idle;
        self.walk = None;
        self.settle = None;
        self.fall = None;
        self.current_surface = None;
        self.season_fade = None;
        self.anim.reset(Clip::Idle, self.clock);
        self.idle_alt = false;
    }

    fn deactivate(&mut self) {
        self.interaction.abort_drag();
        self.initialized = false;
        self.last_page = None;
        self.mode = Mode::Idle;
        self.walk = None;
        self.settle = None;
        self.fall = None;
        self.current_surface = None;
        self.season_fade = None;
        self.last_frame_time = None;
        self.anim.reset(Clip::Idle, self.clock);
    }

    fn idle_clip(&self) -> Clip {
        if self.idle_alt {
            Clip::IdleAlt
        } else {
            Clip::Idle
        }
    }

    fn enter_idle(&mut self, now: f64, plan_min_s: f32, plan_max_s: f32) {
        self.mode = Mode::Idle;
        self.walk = None;
        self.settle = None;
        self.fall = None;
        self.anim.set_external_elapsed(None);
        self.anim
            .transition(self.idle_clip(), now, Clip::Idle.fade_ms());
        self.reset_idle_timers(now, plan_min_s, plan_max_s);
    }

    fn reset_idle_timers(&mut self, now: f64, plan_min_s: f32, plan_max_s: f32) {
        self.blink_until = 0.0;
        self.next_blink_at = now + self.rng.range_f64(4.0, 9.0);
        self.next_pose_swap_at = now + self.rng.range_f64(20.0, 46.0);
        self.next_plan_at = now + self.rng.range_f64(plan_min_s * 0.55, plan_max_s * 0.55);
    }

    fn enter_sit(&mut self, now: f64, duration_s: f32) {
        self.mode = Mode::Sitting;
        self.walk = None;
        self.settle = None;
        self.fall = None;
        self.anim.set_external_elapsed(None);
        self.sitting_until = now + duration_s.max(4.0) as f64;
        self.anim.transition(Clip::Sit, now, 520.0);
    }

    fn start_sleep(&mut self, now: f64) {
        self.mode = Mode::Sleeping;
        self.walk = None;
        self.settle = None;
        self.fall = None;
        self.anim.set_external_elapsed(None);
        self.sleeping_until = now + self.rng.range_f64(60.0, 130.0);
        self.anim.transition(Clip::Sleep, now, 900.0);
    }

    fn start_blink(&mut self, now: f64) {
        self.anim.transition(Clip::Blink, now, 60.0);
        self.blink_until = now + BLINK_TOTAL_MS as f64 / 1000.0 + 0.04;
        self.next_blink_at = now + self.rng.range_f64(4.2, 9.0);
    }

    fn start_reaction(&mut self, now: f64, resume_sit: bool) {
        let clip = if self.rng.chance(0.62) {
            Clip::Wave
        } else {
            Clip::Happy
        };
        self.mode = Mode::Reacting;
        self.react_resume_sit = resume_sit;
        self.react_until = now + 1.7;
        self.walk = None;
        self.settle = None;
        self.fall = None;
        self.anim.set_external_elapsed(None);
        self.anim.transition(clip, now, clip.fade_ms());
    }

    // ---- geometry helpers -------------------------------------------------

    /// Half width that keeps the entire sprite (widest frame) inside a surface.
    fn safe_half(&self, canvas_px: f32) -> f32 {
        canvas_px * SPRITE_WIDTH_FRAC * 0.5 + 2.0
    }

    /// Horizontal half-margin for the sidebar rest band. In the compact
    /// column it is slightly tighter so the fox can still take a few steps
    /// left and right without leaving the column.
    fn rest_half(&self, canvas_px: f32) -> f32 {
        let compact = self.routes.sidebar.map(|s| s.compact).unwrap_or(false);
        if compact {
            canvas_px * 0.44 + 1.0
        } else {
            self.safe_half(canvas_px)
        }
    }

    /// Half width of the visible body, used for landing overlap and clamping
    /// on landing blocks narrower than the sprite.
    fn body_half(&self, canvas_px: f32) -> f32 {
        canvas_px * 0.30
    }

    fn canvas_px(&self, size: MascotSize, screen: Rect) -> f32 {
        // Adapt slightly to window height; egui coordinates are already DPI
        // independent, so scaling follows display scaling automatically.
        let mut px = size.canvas_px() * (screen.height() / 700.0).clamp(0.92, 1.06);
        if let Some(sb) = self.routes.sidebar {
            if sb.compact {
                // In the compact left column the fox is capped so even the
                // widest sprite (autumn) fits inside the 70 px column; the
                // Medium size (64-68 px) is not reduced at all.
                let cap = ((sb.rect.width() - 2.0) / 0.973).min(72.0).max(40.0);
                px = px.min(cap);
            }
        }
        px
    }

    fn stand_min_y(&self, screen: Rect, canvas_px: f32) -> f32 {
        // The sprite may fill the whole source canvas above the ground line.
        // Keep its top edge below the 52 px tall top bar.
        screen.top() + 54.0 + canvas_px * 0.94
    }

    fn stand_max_y(&self, screen: Rect) -> f32 {
        screen.bottom() - 4.0
    }

    fn clamp_anchor(&self, pos: Pos2, screen: Rect, canvas_px: f32) -> Pos2 {
        let half_w = self.safe_half(canvas_px);
        let min_x = screen.left() + half_w;
        let max_x = (screen.right() - half_w).max(min_x);
        let min_y = self.stand_min_y(screen, canvas_px);
        let max_y = self.stand_max_y(screen).max(min_y);
        Pos2::new(pos.x.clamp(min_x, max_x), pos.y.clamp(min_y, max_y))
    }

    fn surface_standable(&self, s: &Surface, screen: Rect, canvas_px: f32) -> bool {
        s.y >= self.stand_min_y(screen, canvas_px) - 0.5 && s.y <= self.stand_max_y(screen) + 0.5
    }

    /// Surface directly at the feet (snap tolerance), preferring the closest.
    fn snap_surface(
        &self,
        surfaces: &[Surface],
        pos: Pos2,
        screen: Rect,
        canvas_px: f32,
        tol_y: f32,
    ) -> Option<Surface> {
        let body = self.body_half(canvas_px);
        surfaces
            .iter()
            .filter(|s| self.surface_standable(s, screen, canvas_px))
            .filter(|s| s.covers_x(pos.x, body * 0.35))
            .filter(|s| {
                let dy = s.y - pos.y;
                dy >= -4.0 && dy <= tol_y
            })
            .min_by(|a, b| {
                (a.y - pos.y)
                    .abs()
                    .partial_cmp(&(b.y - pos.y).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned()
    }

    /// Nearest standable block strictly below the mascot. With `require_overlap`
    /// the block must be under the body horizontally; otherwise the nearest
    /// block below anywhere on screen is used.
    fn block_below(
        &self,
        surfaces: &[Surface],
        anchor: Pos2,
        screen: Rect,
        canvas_px: f32,
        require_overlap: bool,
    ) -> Option<Surface> {
        let body = self.body_half(canvas_px);
        surfaces
            .iter()
            .filter(|s| self.surface_standable(s, screen, canvas_px))
            .filter(|s| s.y >= anchor.y + 0.5)
            .filter(|s| !require_overlap || s.covers_x(anchor.x, body * 0.75))
            .min_by(|a, b| {
                let ka = (a.y, a.dx_to(anchor.x));
                let kb = (b.y, b.dx_to(anchor.x));
                ka.0.partial_cmp(&kb.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(ka.1.partial_cmp(&kb.1).unwrap_or(std::cmp::Ordering::Equal))
            })
            .cloned()
    }

    fn place_default_rest(&mut self, screen: Rect, canvas_px: f32) {
        let surfaces = self.routes.for_page(self.page);
        let rest = if self.sidebar_compact() {
            surfaces
                .iter()
                .find(|s| s.kind == SurfaceKind::MainLane)
                .or_else(|| surfaces.iter().find(|s| s.kind == SurfaceKind::SidebarRest))
        } else {
            surfaces
                .iter()
                .find(|s| s.kind == SurfaceKind::SidebarRest)
                .or_else(|| surfaces.iter().find(|s| s.kind == SurfaceKind::MainLane))
        }
        .cloned();
        self.current_surface = None;
        if let Some(s) = rest {
            let half = self.rest_half(canvas_px);
            let x = s.clamp_center(s.center_x(), half);
            self.anchor = self.clamp_anchor(Pos2::new(x, s.y), screen, canvas_px);
            if (self.anchor.y - s.y).abs() <= 1.0 && s.covers_x(self.anchor.x, 1.0) {
                self.current_surface = Some(s);
            }
        } else {
            let pos = Pos2::new(screen.left() + canvas_px * 0.75, screen.bottom() - 86.0);
            self.anchor = self.clamp_anchor(pos, screen, canvas_px);
        }
    }

    /// Lands immediately on `s`: snaps the anchor, cancels any motion and
    /// returns to a calm Idle. Position persistence is handled by the caller.
    fn land_on(&mut self, s: &Surface, now: f64, screen: Rect, canvas_px: f32) {
        let half = if s.rest {
            self.rest_half(canvas_px)
        } else {
            self.body_half(canvas_px)
        };
        let x = s.clamp_center(self.anchor.x, half);
        let pos = self.clamp_anchor(Pos2::new(x, s.y), screen, canvas_px);
        self.anchor = pos;
        self.walk = None;
        self.settle = None;
        self.fall = None;
        self.mode = Mode::Idle;
        self.current_surface = Some(s.clone());
        self.anim.set_external_elapsed(None);
        self.anim.transition(self.idle_clip(), now, 300.0);
        self.reset_idle_timers(now, 5.0, 11.0);
        self.last_activity_at = now;
    }

    fn start_fall(&mut self, now: f64, surface: Surface, screen: Rect, canvas_px: f32) -> bool {
        let body = self.body_half(canvas_px);
        let x = surface.clamp_center(self.anchor.x, body);
        let to = self.clamp_anchor(Pos2::new(x, surface.y), screen, canvas_px);
        let dy = to.y - self.anchor.y;
        if dy <= 0.75 {
            return false;
        }
        self.walk = None;
        self.settle = None;
        self.mode = Mode::Falling;
        self.facing_left = to.x < self.anchor.x;
        self.fall = Some(FallState {
            from: self.anchor,
            to,
            start: now,
            v0: 30.0,
            gravity: 2400.0,
            surface,
        });
        self.anim.set_external_elapsed(None);
        self.anim
            .transition(Clip::Surprised, now, Clip::Surprised.fade_ms());
        true
    }

    /// Finds where a free mascot should settle: snap at the feet, otherwise
    /// fall to the nearest block below (physics), otherwise glide to the
    /// closest standable surface. Returns true when a trajectory was started.
    fn land_find(&mut self, now: f64, screen: Rect, canvas_px: f32) -> bool {
        let surfaces = self.routes.for_page(self.page);
        if let Some(s) = self.snap_surface(&surfaces, self.anchor, screen, canvas_px, 8.0) {
            self.land_on(&s, now, screen, canvas_px);
            return true;
        }
        if let Some(s) = self.block_below(&surfaces, self.anchor, screen, canvas_px, true) {
            if self.start_fall(now, s, screen, canvas_px) {
                return true;
            }
        }
        if let Some(s) = self.block_below(&surfaces, self.anchor, screen, canvas_px, false) {
            if self.start_fall(now, s, screen, canvas_px) {
                return true;
            }
        }
        if let Some(s) = nearest_surface(&surfaces, self.anchor)
            .filter(|s| self.surface_standable(s, screen, canvas_px))
        {
            self.start_settle(now, s, 0.45, screen, canvas_px);
            return true;
        }
        false
    }

    fn home_to_sidebar(&mut self, now: f64, screen: Rect, canvas_px: f32, dur: f64) -> bool {
        let rest = self
            .routes
            .for_page(self.page)
            .into_iter()
            .find(|s| s.kind == SurfaceKind::SidebarRest || s.rest);
        if let Some(s) = rest {
            self.start_settle(now, s, dur, screen, canvas_px);
            true
        } else {
            false
        }
    }

    fn lost_surface_recovery(&mut self, now: f64, screen: Rect, canvas_px: f32, dur: f64) -> bool {
        self.current_surface = None;
        if self.home_to_sidebar(now, screen, canvas_px, dur) {
            return true;
        }
        let surfaces = self.routes.for_page(self.page);
        if let Some(s) = nearest_surface(&surfaces, self.anchor) {
            self.start_settle(now, s, dur, screen, canvas_px);
            true
        } else {
            false
        }
    }

    fn walk_range(&self, s: &Surface, canvas_px: f32) -> (f32, f32) {
        let half = if s.rest {
            self.rest_half(canvas_px)
        } else {
            self.body_half(canvas_px)
        };
        s.walk_range(half)
    }

    fn sidebar_compact(&self) -> bool {
        self.routes.sidebar.map(|s| s.compact).unwrap_or(false)
    }

    /// Surfaces where the fox may stroll on its own. The page lane is always
    /// available; the sidebar and page blocks are also available in full mode.
    fn is_walkable(&self, s: &Surface) -> bool {
        s.kind == SurfaceKind::MainLane
            || (!self.sidebar_compact()
                && (s.kind == SurfaceKind::SidebarRest || s.kind == SurfaceKind::Block))
    }

    fn start_walk(&mut self, now: f64, cfg: &MascotConfig, canvas_px: f32) -> bool {
        let Some(surface) = self.current_surface.clone() else {
            return false;
        };
        if !self.is_walkable(&surface) {
            return false;
        }
        let half = if surface.rest {
            self.rest_half(canvas_px)
        } else {
            self.body_half(canvas_px)
        };
        let (lo, hi) = self.walk_range(&surface, canvas_px);
        let range = (hi - lo).max(0.0);
        let from_x = surface.clamp_center(self.anchor.x, half);

        if range < 6.0 || (!surface.rest && range < 24.0) {
            return false;
        }

        // Prefer the far side of the surface so walks alternate left/right
        // instead of hovering around the same spot.
        let mut target_x = from_x;
        let mut best = (target_x - from_x).abs();
        for _ in 0..5 {
            let x = lo + self.rng.next_f32() * range;
            let d = (x - from_x).abs();
            if d > best {
                best = d;
                target_x = x;
            }
        }
        let min_step = (range * 0.45).clamp(4.0, 30.0);
        if best < min_step {
            return false;
        }
        let target_x = surface.clamp_center(target_x, half);
        let dist = (target_x - from_x).abs();
        if dist < 4.0 {
            return false;
        }
        let speed = cfg.speed.px_per_sec().max(8.0);
        let dur = (dist / speed).clamp(0.55, 14.0) as f64;
        self.anchor.x = from_x;
        self.anchor.y = surface.y;
        self.facing_left = target_x < from_x;
        self.mode = Mode::Walking;
        self.settle = None;
        self.fall = None;
        self.walk = Some(WalkState {
            from_x,
            to_x: target_x,
            start: now,
            dur,
            surface: surface.clone(),
        });
        let clip = if self.facing_left {
            Clip::WalkLeft
        } else {
            Clip::WalkRight
        };
        self.anim.transition(clip, now, Clip::WalkLeft.fade_ms());
        self.anim.set_external_elapsed(Some(0.0));
        true
    }

    fn start_settle(&mut self, now: f64, surface: Surface, dur: f64, screen: Rect, canvas_px: f32) {
        let half = if surface.rest {
            self.rest_half(canvas_px)
        } else {
            self.body_half(canvas_px)
        };
        let to = Pos2::new(surface.clamp_center(self.anchor.x, half), surface.y);
        let to = self.clamp_anchor(to, screen, canvas_px);
        let dx = to.x - self.anchor.x;
        let dy = to.y - self.anchor.y;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 2.0 {
            self.anchor = to;
            self.current_surface = Some(surface);
            self.mode = Mode::Idle;
            self.enter_idle(now, 5.0, 11.0);
            return;
        }
        let walk_clip = if dx.abs() > 14.0 {
            Some(if dx < 0.0 {
                Clip::WalkLeft
            } else {
                Clip::WalkRight
            })
        } else {
            None
        };
        self.mode = Mode::Settling;
        self.walk = None;
        self.fall = None;
        self.facing_left = dx < 0.0;
        self.settle = Some(SettleState {
            from: self.anchor,
            to,
            start: now,
            dur: dur.max(0.3),
            surface,
            walk_clip,
        });
        match walk_clip {
            Some(clip) => {
                self.anim.transition(clip, now, Clip::WalkLeft.fade_ms());
                self.anim.set_external_elapsed(Some(0.0));
            }
            None => {
                self.anim.set_external_elapsed(None);
                self.anim
                    .transition(self.idle_clip(), now, Clip::Idle.fade_ms());
            }
        }
    }

    fn plan_next(&mut self, now: f64, cfg: &MascotConfig, screen: Rect, canvas_px: f32) {
        if self.reduced_motion || !cfg.autonomous {
            self.next_plan_at = now + 10.0;
            return;
        }
        let inactive = now - self.last_activity_at;
        if inactive >= 80.0 && self.rng.chance(0.45) {
            self.start_sleep(now);
            return;
        }
        let roll = self.rng.next_f32();
        let walkable = self
            .current_surface
            .as_ref()
            .map(|s| self.is_walkable(s))
            .unwrap_or(false);
        if walkable && roll < 0.76 {
            if self.start_walk(now, cfg, canvas_px) {
                return;
            }
            // No room for a step right now: try again shortly instead of
            // switching to a long sit.
            self.next_plan_at = now + self.rng.range_f64(0.8, 1.8);
            return;
        }
        // In the full layout, occasionally cross between the sidebar and the
        // page lane. In compact mode the page lane is the fox's home area.
        if !self.sidebar_compact() && (0.76..0.91).contains(&roll) {
            let current_kind = self.current_surface.as_ref().map(|s| s.kind);
            let targets: Vec<Surface> = self
                .routes
                .for_page(self.page)
                .into_iter()
                .filter(|s| {
                    matches!(s.kind, SurfaceKind::MainLane | SurfaceKind::SidebarRest)
                        && Some(s.kind) != current_kind
                })
                .collect();
            if !targets.is_empty() {
                let target = targets[self.rng.next_u64() as usize % targets.len()].clone();
                let duration = self.rng.range_f64(0.8, 1.4);
                self.start_settle(now, target, duration, screen, canvas_px);
                return;
            }
        }
        if self.current_surface.is_some() && (0.91..0.97).contains(&roll) {
            let dur = self.rng.range(9.0, 22.0);
            self.enter_sit(now, dur);
            return;
        }
        // Stay in idle briefly, then make another small plan.
        self.next_plan_at = now + self.rng.range_f64(2.0, 4.5);
    }

    fn tick_idle(&mut self, now: f64, cfg: &MascotConfig, screen: Rect, canvas_px: f32) {
        if self.reduced_motion {
            self.anim.transition(Clip::Idle, now, 1.0);
            return;
        }
        if now < self.blink_until {
            return;
        }
        if self.anim.current() == Clip::Blink {
            // Blink sequence finished: smoothly return to the resting pose.
            self.anim.transition(self.idle_clip(), now, 110.0);
            self.blink_until = 0.0;
        }
        if now >= self.next_pose_swap_at {
            self.idle_alt = !self.idle_alt;
            self.anim.transition(self.idle_clip(), now, 650.0);
            self.next_pose_swap_at = now + self.rng.range_f64(20.0, 46.0);
            self.next_blink_at = self.next_blink_at.max(now + self.rng.range_f64(2.5, 5.0));
            return;
        }
        if now >= self.next_blink_at {
            self.start_blink(now);
            if self.next_plan_at < self.blink_until + 0.3 {
                self.next_plan_at = self.blink_until + 0.3;
            }
            return;
        }
        if now >= self.next_plan_at {
            self.plan_next(now, cfg, screen, canvas_px);
        }
    }

    fn tick_falling(&mut self, now: f64, screen: Rect, canvas_px: f32) {
        let Some(mut f) = self.fall.clone() else {
            self.enter_idle(now, 5.0, 11.0);
            return;
        };
        let surfaces = self.routes.for_page(self.page);
        let resolved = self
            .routes
            .resolve(&f.surface)
            .or_else(|| self.block_below(&surfaces, self.anchor, screen, canvas_px, true))
            .or_else(|| self.block_below(&surfaces, self.anchor, screen, canvas_px, false));
        let Some(resolved) = resolved else {
            self.fall = None;
            if !self.lost_surface_recovery(now, screen, canvas_px, 0.4) {
                self.enter_idle(now, 5.0, 11.0);
            }
            return;
        };
        let body = self.body_half(canvas_px);
        let tx = resolved.clamp_center(f.to.x, body);
        let to = self.clamp_anchor(Pos2::new(tx, resolved.y), screen, canvas_px);
        if to.y <= self.anchor.y + 0.5 {
            // The surface moved up to the mascot (layout change): land calmly.
            self.fall = None;
            self.start_settle(now, resolved, 0.3, screen, canvas_px);
            return;
        }
        f.to = to;
        f.surface = resolved.clone();
        self.fall = Some(f.clone());

        let t = (now - f.start).max(0.0) as f32;
        let y = f.from.y + f.v0 * t + 0.5 * f.gravity * t * t;
        if y >= to.y {
            // Touchdown.
            self.anchor = to;
            self.current_surface = Some(resolved);
            self.fall = None;
            self.mode = Mode::Idle;
            self.anim.set_external_elapsed(None);
            self.anim.transition(self.idle_clip(), now, 280.0);
            self.reset_idle_timers(now, 5.0, 11.0);
            self.last_activity_at = now;
            self.pos_dirty = true;
        } else {
            let p = ((y - f.from.y) / (to.y - f.from.y).max(0.01)).clamp(0.0, 1.0);
            self.anchor = Pos2::new(f.from.x + (to.x - f.from.x) * smoothstep(p), y);
            if (to.x - self.anchor.x).abs() > 0.25 {
                self.facing_left = to.x < self.anchor.x;
            }
        }
    }

    fn tick_activity(&mut self, now: f64, cfg: &MascotConfig, screen: Rect, canvas_px: f32) {
        match self.mode {
            Mode::Idle => self.tick_idle(now, cfg, screen, canvas_px),
            Mode::Sitting => {
                if now >= self.sitting_until {
                    if cfg.autonomous
                        && !self.reduced_motion
                        && now - self.last_activity_at >= 80.0
                        && self.rng.chance(0.5)
                    {
                        self.start_sleep(now);
                    } else {
                        self.enter_idle(now, 5.0, 11.0);
                    }
                }
            }
            Mode::Sleeping => {
                if now >= self.sleeping_until {
                    self.enter_idle(now, 5.0, 11.0);
                }
            }
            Mode::Reacting => {
                if self.react_until.is_finite() && now >= self.react_until {
                    if self.react_resume_sit {
                        let dur = self.rng.range(15.0, 30.0);
                        self.enter_sit(now, dur);
                    } else {
                        self.enter_idle(now, 5.0, 11.0);
                    }
                }
            }
            Mode::Walking => {
                if !cfg.autonomous || self.reduced_motion {
                    self.walk = None;
                    self.anim.set_external_elapsed(None);
                    self.pos_dirty = true;
                    self.enter_idle(now, 4.0, 9.0);
                    return;
                }
                let Some(mut w) = self.walk.clone() else {
                    self.enter_idle(now, 5.0, 11.0);
                    return;
                };
                let Some(resolved) = self.routes.resolve(&w.surface) else {
                    self.walk = None;
                    self.anim.set_external_elapsed(None);
                    if !self.lost_surface_recovery(now, screen, canvas_px, 0.5) {
                        self.enter_idle(now, 5.0, 11.0);
                    }
                    return;
                };
                if !self.is_walkable(&resolved) {
                    self.walk = None;
                    self.anim.set_external_elapsed(None);
                    if !self.lost_surface_recovery(now, screen, canvas_px, 0.5) {
                        self.enter_idle(now, 5.0, 11.0);
                    }
                    return;
                }
                let half = if resolved.rest {
                    self.rest_half(canvas_px)
                } else {
                    self.body_half(canvas_px)
                };
                let in_place = (w.to_x - w.from_x).abs() < 0.01;
                let target_x = resolved.clamp_center(w.to_x, half);
                if !in_place && (target_x - w.to_x).abs() > 0.5 {
                    let remaining = (target_x - self.anchor.x).abs();
                    w.start = now;
                    w.from_x = self.anchor.x;
                    w.dur = (remaining / cfg.speed.px_per_sec().max(8.0)).clamp(0.55, 14.0) as f64;
                    w.to_x = target_x;
                }
                w.surface = resolved.clone();
                self.walk = Some(w.clone());
                self.current_surface = Some(resolved.clone());
                self.anchor.y = resolved.y;
                let u = ((now - w.start) / w.dur).clamp(0.0, 1.0) as f32;
                let p = smootherstep(u);
                let x = if in_place {
                    w.from_x
                } else {
                    w.from_x + (w.to_x - w.from_x) * p
                };
                self.anchor.x = x;
                self.anchor = self.clamp_anchor(self.anchor, screen, canvas_px);
                let moved = if in_place {
                    (now - w.start).max(0.0) as f32 * cfg.speed.px_per_sec() * 0.55
                } else {
                    (x - w.from_x).abs()
                };
                self.anim.set_external_elapsed(Some(moved * 1000.0));
                if u >= 1.0 {
                    let x_final = if in_place {
                        w.from_x
                    } else {
                        resolved.clamp_center(w.to_x, half)
                    };
                    self.anchor =
                        self.clamp_anchor(Pos2::new(x_final, resolved.y), screen, canvas_px);
                    self.walk = None;
                    self.anim.set_external_elapsed(None);
                    self.enter_idle(now, 5.0, 11.0);
                    self.pos_dirty = true;
                }
            }
            Mode::Settling => {
                let Some(mut s) = self.settle.clone() else {
                    self.enter_idle(now, 5.0, 11.0);
                    return;
                };
                let Some(resolved) = self.routes.resolve(&s.surface) else {
                    self.settle = None;
                    self.anim.set_external_elapsed(None);
                    if !self.lost_surface_recovery(now, screen, canvas_px, 0.5) {
                        self.enter_idle(now, 5.0, 11.0);
                    }
                    return;
                };
                let half = if resolved.rest {
                    self.rest_half(canvas_px)
                } else {
                    self.body_half(canvas_px)
                };
                s.to = Pos2::new(resolved.clamp_center(s.to.x, half), resolved.y);
                let s_clamped = self.clamp_anchor(s.to, screen, canvas_px);
                s.to = s_clamped;
                s.surface = resolved.clone();
                self.settle = Some(s.clone());
                let u = ((now - s.start) / s.dur).clamp(0.0, 1.0) as f32;
                let p = smoothstep(u);
                let hop = (canvas_px * 0.18).clamp(8.0, 16.0);
                self.anchor = Pos2::new(
                    s.from.x + (s.to.x - s.from.x) * p,
                    s.from.y + (s.to.y - s.from.y) * p - (std::f32::consts::PI * u).sin() * hop,
                );
                self.anchor = self.clamp_anchor(self.anchor, screen, canvas_px);
                if s.walk_clip.is_some() {
                    let moved = (self.anchor.x - s.from.x).abs();
                    self.anim.set_external_elapsed(Some(moved * 1000.0));
                }
                if u >= 1.0 {
                    self.anchor = s.to;
                    self.current_surface = Some(resolved);
                    self.settle = None;
                    self.anim.set_external_elapsed(None);
                    self.pos_dirty = true;
                    self.enter_idle(now, 5.0, 11.0);
                }
            }
            Mode::Falling => self.tick_falling(now, screen, canvas_px),
            Mode::Dragged => {}
        }
    }

    /// Keeps the mascot glued to the widget it rests on, or smoothly returns
    /// it to the sidebar when its surface disappeared / the section changed.
    fn sync_with_layout(&mut self, page_changed: bool, now: f64, screen: Rect, canvas_px: f32) {
        if matches!(
            self.mode,
            Mode::Dragged | Mode::Walking | Mode::Settling | Mode::Falling
        ) {
            if self.mode != Mode::Dragged {
                self.anchor = self.clamp_anchor(self.anchor, screen, canvas_px);
            }
            return;
        }
        if self.sidebar_compact()
            && self
                .current_surface
                .as_ref()
                .is_some_and(|s| s.kind == SurfaceKind::SidebarRest)
        {
            if let Some(main) = self
                .routes
                .for_page(self.page)
                .into_iter()
                .find(|s| s.kind == SurfaceKind::MainLane)
            {
                self.start_settle(now, main, 0.9, screen, canvas_px);
                return;
            }
        }
        if page_changed {
            // Keep the fox in its current safe lane while switching sections.
            let keep = self.current_surface.as_ref().and_then(|cur| {
                if matches!(cur.kind, SurfaceKind::SidebarRest | SurfaceKind::MainLane) {
                    self.routes.resolve(cur)
                } else {
                    None
                }
            });
            if let Some(s) = keep {
                let half = if s.kind == SurfaceKind::SidebarRest {
                    self.rest_half(canvas_px)
                } else {
                    self.body_half(canvas_px)
                };
                self.anchor.x = s.clamp_center(self.anchor.x, half);
                self.anchor.y = s.y;
                self.current_surface = Some(s);
            } else if !self.home_to_sidebar(now, screen, canvas_px, 0.55) {
                self.current_surface = None;
                if !self.lost_surface_recovery(now, screen, canvas_px, 0.55) {
                    self.enter_idle(now, 5.0, 11.0);
                }
            }
        } else if let Some(cur) = self.current_surface.clone() {
            if let Some(new_s) = self.routes.resolve(&cur) {
                let half = if new_s.rest {
                    self.rest_half(canvas_px)
                } else {
                    self.body_half(canvas_px)
                };
                self.anchor.x = new_s.clamp_center(self.anchor.x, half);
                self.anchor.y = new_s.y;
                self.current_surface = Some(new_s);
            } else if !self.lost_surface_recovery(now, screen, canvas_px, 0.5) {
                self.enter_idle(now, 5.0, 11.0);
            }
        } else {
            // Free-floating mascot (mid-air position restored from an old
            // config): fall to the nearest block below or glide to the sidebar.
            if !self.land_find(now, screen, canvas_px) {
                let _ = self.home_to_sidebar(now, screen, canvas_px, 0.55);
            }
        }
        self.anchor = self.clamp_anchor(self.anchor, screen, canvas_px);
    }

    fn write_pos_to_cfg(&self, cfg: &mut MascotConfig, screen: Rect) {
        let w = screen.width().max(1.0);
        let h = screen.height().max(1.0);
        cfg.pos_x = Some(((self.anchor.x - screen.left()) / w).clamp(0.0, 1.0));
        cfg.pos_y = Some(((self.anchor.y - screen.top()) / h).clamp(0.0, 1.0));
    }

    fn handle_events(
        &mut self,
        ev: &PointerEvents,
        cfg: &mut MascotConfig,
        now: f64,
        screen: Rect,
        canvas_px: f32,
    ) {
        if !cfg.interactive {
            if self.interaction.dragging || self.mode == Mode::Dragged {
                self.interaction.abort_drag();
                self.enter_idle(now, 5.0, 11.0);
            }
            return;
        }

        // Drag start cancels any autonomous movement or fall immediately.
        if ev.drag_started || (self.interaction.dragging && self.mode != Mode::Dragged) {
            self.walk = None;
            self.settle = None;
            self.fall = None;
            self.anim.set_external_elapsed(None);
            self.mode = Mode::Dragged;
            self.current_surface = None;
            self.anim
                .transition(Clip::Surprised, now, Clip::Surprised.fade_ms());
            self.last_activity_at = now;
        }

        if self.interaction.dragging && self.mode == Mode::Dragged {
            if let Some(p) = ev.pointer_pos {
                let target = p - self.interaction.drag_offset;
                let clamped = self.clamp_anchor(target, screen, canvas_px);
                if (clamped.x - self.anchor.x).abs() > 0.5 {
                    self.facing_left = clamped.x < self.anchor.x;
                }
                self.anchor = clamped;
            }
        }

        if ev.drag_stopped && !self.interaction.dragging && self.mode == Mode::Dragged {
            self.anchor = self.clamp_anchor(self.anchor, screen, canvas_px);
            self.last_activity_at = now;
            let in_sidebar = self
                .routes
                .sidebar
                .map(|sb| {
                    self.anchor.x >= sb.rect.left() - 1.0 && self.anchor.x <= sb.rect.right() + 1.0
                })
                .unwrap_or(false);
            if in_sidebar && self.sidebar_compact() {
                if let Some(main) = self
                    .routes
                    .for_page(self.page)
                    .into_iter()
                    .find(|s| s.kind == SurfaceKind::MainLane)
                {
                    self.start_settle(now, main, 0.9, screen, canvas_px);
                }
            } else if self.land_find(now, screen, canvas_px) {
                if self.mode == Mode::Idle {
                    // Landed directly on a block under the feet.
                    self.write_pos_to_cfg(cfg, screen);
                    self.pos_dirty = true;
                }
                // For a fall/glide the final position is saved on touchdown.
            } else {
                self.enter_idle(now, 5.0, 11.0);
                self.write_pos_to_cfg(cfg, screen);
                self.pos_dirty = true;
            }
        }

        // Short click: brief reaction, only from calm resting states.
        if !self.reduced_motion
            && ev.clicked
            && !ev.dragged
            && !self.interaction.dragging
            && self.mode != Mode::Dragged
        {
            self.last_activity_at = now;
            match self.mode {
                Mode::Idle | Mode::Sitting | Mode::Sleeping => {
                    let resume_sit = self.mode == Mode::Sitting;
                    self.start_reaction(now, resume_sit);
                }
                _ => {}
            }
        }

        // Long press without movement: surprised hold, returns to calm on release.
        if !self.reduced_motion
            && ev.held
            && !self.interaction.dragging
            && !matches!(
                self.mode,
                Mode::Dragged | Mode::Reacting | Mode::Walking | Mode::Settling | Mode::Falling
            )
        {
            let resume_sit = self.mode == Mode::Sitting;
            self.react_resume_sit = resume_sit;
            self.react_until = f64::INFINITY;
            self.mode = Mode::Reacting;
            self.walk = None;
            self.settle = None;
            self.fall = None;
            self.anim.set_external_elapsed(None);
            self.anim
                .transition(Clip::Surprised, now, Clip::Surprised.fade_ms());
            self.last_activity_at = now;
        }
        if self.mode == Mode::Reacting
            && self.react_until.is_infinite()
            && !ev.held
            && !self.interaction.dragging
        {
            if self.react_resume_sit {
                let dur = self.rng.range(15.0, 30.0);
                self.enter_sit(now, dur);
            } else {
                self.enter_idle(now, 5.0, 11.0);
            }
        }
    }

    fn next_repaint_ms(&self) -> u64 {
        if self.reduced_motion {
            500
        } else {
            FRAME_MS
        }
    }

    pub fn update_and_draw(
        &mut self,
        ctx: &Context,
        page: Page,
        cfg: &mut MascotConfig,
        _p: &Palette,
        blocked: bool,
    ) -> bool {
        self.pos_dirty = false;
        self.routes.drain_blocks(ctx, page);
        if let Some(sidebar) = self.routes.sidebar {
            self.routes
                .add_main_lane(page, ctx.screen_rect(), sidebar.rect.right());
        }

        // Season checking: startup, next local midnight, periodic poll for
        // timezone changes, and on focus regain.
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let focus_gained = focused && !self.prev_focused;
        self.prev_focused = focused;
        if let Some(new_season) = self.seasons.refresh(focus_gained) {
            self.apply_season_change(new_season);
        }

        if !cfg.enabled || !cfg.character.is_available() {
            if self.assets.loaded_count() > 0 {
                self.assets.clear();
            }
            if self.initialized || self.mode != Mode::Idle {
                self.deactivate();
            }
            return false;
        }
        self.assets.set_character(cfg.character);

        if blocked || ctx.input(|i| i.viewport().minimized.unwrap_or(false)) {
            self.last_frame_time = None;
            return false;
        }

        let raw_now = ctx.input(|i| i.time as f64);
        let dt = match self.last_frame_time {
            Some(t) => (raw_now - t).clamp(0.0, 0.1),
            None => 0.0,
        };
        self.last_frame_time = Some(raw_now);
        self.clock += dt;
        let now = self.clock;

        let screen = ctx.screen_rect();
        let canvas_px = self.canvas_px(cfg.size, screen);
        self.canvas_px = canvas_px;

        let pointer_active = ctx.input(|i| {
            i.pointer.delta() != Vec2::ZERO || i.pointer.any_click() || i.pointer.any_down()
        });
        if pointer_active {
            self.last_activity_at = now;
        }

        let page_changed = self.last_page != Some(page);
        if page_changed {
            self.last_page = Some(page);
            self.last_activity_at = now;
        }

        if !self.initialized {
            self.initialized = true;
            self.interaction.abort_drag();
            self.mode = Mode::Idle;
            self.walk = None;
            self.settle = None;
            self.fall = None;
            self.current_surface = None;
            self.season_fade = None;
            self.idle_alt = false;
            self.anim.reset(Clip::Idle, now);
            self.last_activity_at = now;
            self.reset_idle_timers(now, 5.0, 11.0);
            let mut placed = false;
            if let (Some(fx), Some(fy)) = (cfg.pos_x, cfg.pos_y) {
                let pos = Pos2::new(
                    screen.left() + fx.clamp(0.0, 1.0) * screen.width(),
                    screen.top() + fy.clamp(0.0, 1.0) * screen.height(),
                );
                // A saved position inside the sidebar column always belongs
                // to the sidebar rest band, even if the sidebar changed width
                // (full <-> compact) or the window was resized.
                let in_sidebar = self
                    .routes
                    .sidebar
                    .map(|sb| pos.x >= sb.rect.left() - 1.0 && pos.x <= sb.rect.right() + 1.0)
                    .unwrap_or(false);
                if in_sidebar && !self.sidebar_compact() {
                    if let Some(rest) = self
                        .routes
                        .for_page(self.page)
                        .into_iter()
                        .find(|s| s.kind == SurfaceKind::SidebarRest || s.rest)
                    {
                        self.anchor = self.clamp_anchor(pos, screen, canvas_px);
                        self.land_on(&rest, now, screen, canvas_px);
                        placed = true;
                    }
                } else if in_sidebar && self.sidebar_compact() {
                    if let Some(main) = self
                        .routes
                        .for_page(self.page)
                        .into_iter()
                        .find(|s| s.kind == SurfaceKind::MainLane)
                    {
                        self.anchor = self.clamp_anchor(pos, screen, canvas_px);
                        self.start_settle(now, main, 0.9, screen, canvas_px);
                        placed = true;
                    }
                }
                if !placed {
                    self.anchor = self.clamp_anchor(pos, screen, canvas_px);
                    placed = self.land_find(now, screen, canvas_px);
                }
            }
            if !placed {
                self.place_default_rest(screen, canvas_px);
            }
        } else {
            self.sync_with_layout(page_changed, now, screen, canvas_px);
        }

        self.tick_activity(now, cfg, screen, canvas_px);
        if self.pos_dirty {
            // Fall touchdown / snap keeps the saved position in sync.
            self.write_pos_to_cfg(cfg, screen);
        }

        // ---- collect visual layers ----
        let season = self.active_season;
        let active_clip = self.anim.current();
        let elapsed_ms = if self.reduced_motion {
            0.0
        } else {
            self.anim.elapsed_ms(now)
        };

        let mut layers: Vec<VisualLayer> = Vec::with_capacity(3);
        let mut new_alpha = 1.0f32;
        if let Some(fade) = self.season_fade {
            let u = (((now - fade.start) / fade.dur).clamp(0.0, 1.0)) as f32;
            if u >= 1.0 {
                self.assets.drop_season(fade.season);
                self.season_fade = None;
            } else {
                new_alpha = smoothstep(u);
                layers.push(VisualLayer {
                    season: fade.season,
                    clip: fade.clip,
                    elapsed_ms: fade.elapsed_ms,
                    weight: 1.0 - new_alpha,
                });
            }
        }
        let prev_visual = self.anim.previous(now);
        let old_clip_alpha = prev_visual.map(|(_, _, a)| a).unwrap_or(0.0);
        if let Some((clip, ms, alpha)) = prev_visual {
            layers.push(VisualLayer {
                season,
                clip,
                elapsed_ms: ms,
                weight: new_alpha * alpha,
            });
        }
        layers.push(VisualLayer {
            season,
            clip: active_clip,
            elapsed_ms,
            weight: new_alpha * (1.0 - old_clip_alpha),
        });

        let Some((texture, bbox)) = self.assets.composite(ctx, &layers) else {
            ctx.request_repaint_after(Duration::from_millis(400));
            return self.pos_dirty;
        };

        let anchor = self.anchor;
        let opacity = cfg.effective_opacity();
        let interactive = cfg.interactive;
        let hit_rect = render::visual_rect(anchor, canvas_px, bbox).expand(4.0);
        let area_rect = render::canvas_rect(anchor, canvas_px).expand(canvas_px * 0.12);

        let mut events = PointerEvents::default();
        let interaction = &mut self.interaction;
        egui::Area::new(egui::Id::new("milwhy_mascot_layer"))
            .order(egui::Order::Middle)
            .fixed_pos(area_rect.min)
            .constrain_to(screen.expand(canvas_px * 2.0))
            .show(ctx, |ui| {
                let _ = ui.allocate_exact_size(area_rect.size(), egui::Sense::hover());
                let painter = ui.painter();
                render::paint_shadow(painter, anchor, canvas_px, opacity);
                render::paint_texture(painter, anchor, canvas_px, opacity, texture);
                events = interaction.probe(ui, hit_rect, interactive, now, anchor);
            });

        self.handle_events(&events, cfg, now, screen, canvas_px);
        self.anim.clear_finished_fade(now);

        let wait_ms = self.next_repaint_ms();
        ctx.request_repaint_after(Duration::from_millis(wait_ms));
        self.pos_dirty
    }

    fn apply_season_change(&mut self, new_season: Season) {
        let old_season = self.active_season;
        if old_season == new_season {
            return;
        }
        if self.initialized {
            // Cross-fade the frozen old look into the new season while keeping
            // position, mode and state untouched.
            if let Some(old_fade) = self.season_fade.take() {
                self.assets.drop_season(old_fade.season);
            }
            let clip = self.anim.current();
            let elapsed_ms = self.anim.elapsed_ms(self.clock);
            self.season_fade = Some(SeasonFade {
                season: old_season,
                clip,
                elapsed_ms,
                start: self.clock,
                dur: 0.85,
            });
        } else {
            self.assets.drop_season(old_season);
        }
        self.active_season = new_season;
    }

    #[allow(dead_code)]
    pub fn loaded_clip_count(&self) -> usize {
        self.assets.loaded_count()
    }
}

fn smootherstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn nearest_surface(surfaces: &[Surface], anchor: Pos2) -> Option<Surface> {
    surfaces
        .iter()
        .min_by(|a, b| {
            let sa = a.dx_to(anchor.x) + (a.y - anchor.y).abs() * 2.0;
            let sb = b.dx_to(anchor.x) + (b.y - anchor.y).abs() * 2.0;
            sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
        })
        .cloned()
}
