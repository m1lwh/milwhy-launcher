use chrono::Datelike;
use egui::{Color32, Context, Id, LayerId, Order, Pos2, Rect};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const NORMAL_LIMIT: usize = 16;
const COMPACT_LIMIT: usize = 5;
const NORMAL_RATE: f32 = 0.55;
const COMPACT_RATE: f32 = 0.18;

#[derive(Clone, Copy)]
struct Snowflake {
    pos: Pos2,
    speed: f32,
    drift: f32,
    phase: f32,
    radius: f32,
    alpha: u8,
}

pub struct SnowController {
    flakes: Vec<Snowflake>,
    rng: u64,
    spawn_accumulator: f32,
    last_frame: Option<Instant>,
    next_calendar_check: Instant,
    last_focused: bool,
    local_winter: bool,
}

impl SnowController {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            flakes: Vec::with_capacity(NORMAL_LIMIT),
            rng: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos() as u64)
                .unwrap_or(0x63d4_91a7_2f8b_5c01),
            spawn_accumulator: 0.0,
            last_frame: None,
            next_calendar_check: now,
            last_focused: true,
            local_winter: false,
        }
    }

    pub fn update_and_draw(
        &mut self,
        ctx: &Context,
        owner: bool,
        owner_enabled: bool,
        compact: bool,
    ) {
        if ctx.input(|input| input.viewport().minimized.unwrap_or(false)) {
            self.last_frame = None;
            return;
        }

        let focused = ctx.input(|input| input.viewport().focused.unwrap_or(true));
        let now = Instant::now();
        if now >= self.next_calendar_check || (focused && !self.last_focused) {
            self.local_winter = matches!(chrono::Local::now().month(), 12 | 1 | 2);
            self.next_calendar_check = now + Duration::from_secs(60);
        }
        self.last_focused = focused;

        if !focused || !self.local_winter || (owner && !owner_enabled) {
            self.flakes.clear();
            self.spawn_accumulator = 0.0;
            self.last_frame = None;
            return;
        }

        let screen = ctx.screen_rect();
        let width = if compact { 70.0 } else { 206.0 };
        let sidebar = Rect::from_min_max(
            screen.min,
            Pos2::new((screen.left() + width).min(screen.right()), screen.bottom()),
        );
        let limit = if compact { COMPACT_LIMIT } else { NORMAL_LIMIT };
        let rate = if compact { COMPACT_RATE } else { NORMAL_RATE };
        self.flakes.truncate(limit);

        let dt = self
            .last_frame
            .map(|last| now.duration_since(last).as_secs_f32().clamp(0.0, 0.1))
            .unwrap_or(0.0);
        self.last_frame = Some(now);
        if self.flakes.len() >= limit {
            self.spawn_accumulator = 0.0;
        } else {
            self.spawn_accumulator += dt * rate;
            while self.spawn_accumulator >= 1.0 && self.flakes.len() < limit {
                self.spawn_accumulator -= 1.0;
                let left = (sidebar.left() + 5.0).min(sidebar.right());
                let right = (sidebar.right() - 5.0).max(left);
                let flake = Snowflake {
                    pos: Pos2::new(self.random_range(left, right), sidebar.top() - 2.0),
                    speed: self.random_range(22.0, 36.0),
                    drift: self.random_range(-4.0, 4.0),
                    phase: self.random_range(0.0, std::f32::consts::TAU),
                    radius: self.random_range(1.0, 2.0),
                    alpha: self.random_range(120.0, 185.0) as u8,
                };
                self.flakes.push(flake);
            }
        }

        self.flakes.retain_mut(|flake| {
            flake.phase += dt * 0.7;
            flake.pos.x += (flake.drift + flake.phase.sin() * 3.0) * dt;
            flake.pos.y += flake.speed * dt;
            flake.pos.y < sidebar.bottom() + flake.radius
                && flake.pos.x >= sidebar.left()
                && flake.pos.x <= sidebar.right()
        });

        let painter = ctx
            .layer_painter(LayerId::new(Order::Foreground, Id::new("sidebar-snow")))
            .with_clip_rect(sidebar);
        for flake in &self.flakes {
            painter.circle_filled(
                flake.pos,
                flake.radius,
                Color32::from_white_alpha(flake.alpha),
            );
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    fn random(&mut self) -> f32 {
        let mut value = self.rng;
        value ^= value >> 12;
        value ^= value << 25;
        value ^= value >> 27;
        self.rng = value;
        ((value.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) as u32) as f32 / (u32::MAX as f32)
    }

    fn random_range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.random()
    }
}
