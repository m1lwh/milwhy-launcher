use egui::{CursorIcon, Pos2, Rect, Sense, Ui, Vec2};

#[derive(Debug, Default, Clone, Copy)]
pub struct PointerEvents {
    pub hovered: bool,
    pub clicked: bool,
    pub drag_started: bool,
    pub dragged: bool,
    pub drag_stopped: bool,
    pub held: bool,
    pub pointer_pos: Option<Pos2>,
}

pub struct InteractionController {
    pub dragging: bool,
    pub drag_offset: Vec2,
    press_started_at: Option<f64>,
}

impl InteractionController {
    pub fn new() -> Self {
        Self {
            dragging: false,
            drag_offset: Vec2::ZERO,
            press_started_at: None,
        }
    }

    pub fn abort_drag(&mut self) {
        self.dragging = false;
        self.press_started_at = None;
        self.drag_offset = Vec2::ZERO;
    }

    pub fn probe(
        &mut self,
        ui: &mut Ui,
        hit_rect: Rect,
        interactive: bool,
        now: f64,
        anchor: Pos2,
    ) -> PointerEvents {
        let sense = if interactive {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let resp = ui.interact(hit_rect, ui.id().with("mascot_hit"), sense);
        let mut ev = PointerEvents::default();
        ev.hovered = resp.hovered();
        ev.pointer_pos = ui
            .ctx()
            .input(|i| i.pointer.interact_pos())
            .or_else(|| resp.interact_pointer_pos());

        if !interactive {
            self.abort_drag();
            return ev;
        }

        if resp.hovered() && !self.dragging {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }

        if resp.is_pointer_button_down_on() {
            if self.press_started_at.is_none() {
                self.press_started_at = Some(now);
            }
        } else if !self.dragging {
            self.press_started_at = None;
        }

        if resp.drag_started() {
            self.dragging = true;
            self.press_started_at = None;
            if let Some(p) = ev.pointer_pos {
                self.drag_offset = p - anchor;
            }
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            ev.drag_started = true;
        }
        if resp.dragged() || (self.dragging && ui.ctx().input(|i| i.pointer.primary_down())) {
            self.dragging = true;
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            ev.dragged = true;
        }
        if resp.drag_stopped() || (self.dragging && !ui.ctx().input(|i| i.pointer.primary_down())) {
            self.dragging = false;
            self.press_started_at = None;
            ev.drag_stopped = true;
        }
        if resp.clicked() {
            ev.clicked = true;
        }
        if !self.dragging
            && resp.is_pointer_button_down_on()
            && self
                .press_started_at
                .map(|t| now - t >= 0.35)
                .unwrap_or(false)
        {
            ev.held = true;
        }
        ev
    }
}
