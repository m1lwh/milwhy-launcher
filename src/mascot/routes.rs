use crate::app::Page;
use egui::{Context, Id, Rect, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    /// Free resting/walking band in the left sidebar column.
    SidebarRest,
    /// Safe walking band immediately above the bottom dock in the page area.
    MainLane,
    /// Top edge of a visual UI block (card, bottom block, dock) used as a
    /// landing surface when the mascot is dropped in empty space.
    Block,
}

/// Geometry of the left sidebar column for the current frame.
#[derive(Debug, Clone, Copy)]
pub struct SidebarGeom {
    /// Full panel rectangle of the sidebar (left column).
    pub rect: Rect,
    /// True for the narrow icon-only sidebar.
    pub compact: bool,
}

/// A horizontal resting/walking/landing line discovered from real widgets
/// during the current frame.
#[derive(Debug, Clone)]
pub struct Surface {
    pub page: Page,
    pub kind: SurfaceKind,
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
    /// Only the sidebar rest band allows autonomous strolling.
    pub rest: bool,
}

impl Surface {
    pub fn width(&self) -> f32 {
        (self.x1 - self.x0).max(0.0)
    }

    pub fn center_x(&self) -> f32 {
        (self.x0 + self.x1) * 0.5
    }

    /// Clamps an anchor x so the full sprite (half-width `half_w`) stays on
    /// the surface. If the surface is narrower than the sprite, it is centered.
    pub fn clamp_center(&self, x: f32, half_w: f32) -> f32 {
        let lo = self.x0 + half_w;
        let hi = self.x1 - half_w;
        if lo <= hi {
            x.clamp(lo, hi)
        } else {
            self.center_x()
        }
    }

    /// Allowed anchor x range for calm walking inside the sprite-safe zone.
    pub fn walk_range(&self, half_w: f32) -> (f32, f32) {
        let lo = self.x0 + half_w;
        let hi = self.x1 - half_w;
        if lo <= hi {
            (lo, hi)
        } else {
            let c = self.center_x();
            (c, c)
        }
    }

    pub fn covers_x(&self, x: f32, tolerance: f32) -> bool {
        x >= self.x0 - tolerance && x <= self.x1 + tolerance
    }

    /// Horizontal distance from `x` to the nearest point of `[x0, x1]`.
    pub fn dx_to(&self, x: f32) -> f32 {
        if x < self.x0 {
            self.x0 - x
        } else if x > self.x1 {
            x - self.x1
        } else {
            0.0
        }
    }
}

pub struct RouteManager {
    pub surfaces: Vec<Surface>,
    pub sidebar: Option<SidebarGeom>,
}

const BLOCK_RECTS_ID: &str = "milwhy_mascot_block_rects";

/// Clears landing blocks collected from the UI during the previous frame.
pub fn clear_collected_blocks(ctx: &Context) {
    ctx.data_mut(|d| {
        d.insert_temp(Id::new(BLOCK_RECTS_ID), Vec::<Rect>::new());
    });
}

fn push_block_rect(ctx: &Context, r: Rect) {
    if r.width() < 16.0 || r.height() < 1.0 {
        return;
    }
    ctx.data_mut(|d| {
        let v = d.get_temp_mut_or_default::<Vec<Rect>>(Id::new(BLOCK_RECTS_ID));
        if v.len() < 512
            && !v.iter().any(|o| {
                (o.top() - r.top()).abs() < 1.0
                    && (o.left() - r.left()).abs() < 1.0
                    && (o.right() - r.right()).abs() < 1.0
            })
        {
            v.push(r);
        }
    });
}

/// Registers the top edge of a UI block (card, bottom panel, etc.) as a
/// landing surface. Visible portion is clipped to the widget's clip rect.
pub fn register_block_rect(ui: &Ui, rect: Rect) {
    let clip = ui.clip_rect().intersect(ui.ctx().screen_rect());
    push_block_rect(ui.ctx(), rect.intersect(clip));
}

/// Same as `register_block_rect`, for widgets that only have the context.
pub fn register_block_rect_ctx(ctx: &Context, rect: Rect) {
    push_block_rect(ctx, rect.intersect(ctx.screen_rect()));
}

impl RouteManager {
    pub fn new() -> Self {
        Self {
            surfaces: Vec::new(),
            sidebar: None,
        }
    }

    pub fn begin_frame(&mut self) {
        self.surfaces.clear();
        self.sidebar = None;
    }

    pub fn set_sidebar(&mut self, geom: SidebarGeom) {
        self.sidebar = Some(geom);
    }

    /// Registers an explicitly safe free area (the sidebar rest band above the
    /// bottom block). Interactive cards are never walkable, so the mascot
    /// cannot stroll across buttons, inputs or version rows.
    pub fn add_free(
        &mut self,
        page: Page,
        kind: SurfaceKind,
        line_rect: Rect,
        rest: bool,
        clip: Rect,
    ) {
        if line_rect.width() <= 0.0 || clip.width() <= 1.0 || clip.height() <= 1.0 {
            return;
        }
        let y = line_rect.top();
        if y < clip.top() || y > clip.bottom() {
            return;
        }
        let x0 = line_rect.left().max(clip.left());
        let x1 = line_rect.right().min(clip.right());
        if x1 - x0 < 18.0 {
            return;
        }
        self.push(Surface {
            page,
            kind,
            x0,
            x1,
            y,
            rest,
        });
    }

    /// Drains landing blocks collected by widgets while drawing this frame.
    pub fn drain_blocks(&mut self, ctx: &Context, page: Page) {
        let rects: Vec<Rect> = ctx.data_mut(|d| {
            let v = d.get_temp_mut_or_default::<Vec<Rect>>(Id::new(BLOCK_RECTS_ID));
            std::mem::take(v)
        });
        for r in rects {
            self.push(Surface {
                page,
                kind: SurfaceKind::Block,
                x0: r.left(),
                x1: r.right(),
                y: r.top(),
                rest: false,
            });
        }
    }

    /// Creates a safe page-area walking lane from the top edge of the bottom
    /// dock. This lets the fox explore the page without walking across buttons
    /// or form controls inside the page content.
    pub fn add_main_lane(&mut self, page: Page, screen: Rect, sidebar_right: f32) {
        let dock = self
            .surfaces
            .iter()
            .filter(|s| {
                s.page == page
                    && s.kind == SurfaceKind::Block
                    && s.y >= screen.center().y
                    && s.x1 >= screen.right() - 4.0
                    && s.width() >= screen.width() * 0.45
            })
            .min_by(|a, b| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
            .cloned();
        let Some(dock) = dock else {
            return;
        };
        self.push(Surface {
            page,
            kind: SurfaceKind::MainLane,
            x0: sidebar_right.max(dock.x0),
            x1: dock.x1.min(screen.right()),
            y: dock.y,
            rest: false,
        });
    }

    fn push(&mut self, s: Surface) {
        // Avoid duplicate surfaces registered by nested layout passes.
        if self.surfaces.iter().any(|o| {
            o.page == s.page
                && o.kind == s.kind
                && (o.y - s.y).abs() < 2.0
                && (o.x0 - s.x0).abs() < 2.0
                && (o.x1 - s.x1).abs() < 2.0
        }) {
            return;
        }
        self.surfaces.push(s);
    }

    /// Matches a surface from the previous frame against freshly measured UI.
    pub fn resolve(&self, old: &Surface) -> Option<Surface> {
        let mut best: Option<(&Surface, f32)> = None;
        for s in &self.surfaces {
            if s.page != old.page || s.kind != old.kind {
                continue;
            }
            let overlap = old.x1.min(s.x1) - old.x0.max(s.x0);
            let min_w = old.width().min(s.width()).max(1.0);
            if overlap / min_w < 0.45 {
                continue;
            }
            let dy = (s.y - old.y).abs();
            if dy > 220.0 {
                continue;
            }
            let score = dy + (s.x0 - old.x0).abs() * 0.25;
            if best.map(|(_, b)| score < b).unwrap_or(true) {
                best = Some((s, score));
            }
        }
        best.map(|(s, _)| s.clone())
    }

    pub fn for_page(&self, page: Page) -> Vec<Surface> {
        self.surfaces
            .iter()
            .filter(|s| s.page == page && s.width() >= 18.0)
            .cloned()
            .collect()
    }
}
