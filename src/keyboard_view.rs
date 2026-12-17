//! The clickable keyboard drawing shared by the pages: raised keycaps in an
//! inset tray.

use egui::{Color32, Rect, Sense, Ui, Vec2, pos2};

use fizz::keymap::{LAYOUT, LAYOUT_SIZE, PhysKey};

use crate::neu::{self, Lift, Type, radius, space};

/// Largest drawing scale, so the keyboard doesn't get cartoonishly big on a
/// wide window. Layout units are about 1 px per unit at scale 1.
const MAX_SCALE: f32 = 1.75;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum KeyState {
    #[default]
    Rest,
    /// Held down right now: sunk and lit with the accent gradient.
    Pressed,
    /// Finished (a key that has been calibrated): green.
    Done,
}

/// What to draw on one keycap.
pub struct KeyFace {
    /// Small line at the top, e.g. the keycap label. Empty for none.
    pub top: String,
    /// Main text.
    pub main: String,
    pub main_color: Color32,
    /// Shows the unsaved-change dot.
    pub unsaved: bool,
    /// A colour bar along the bottom of the keycap (per-key lighting).
    pub swatch: Option<[u8; 3]>,
    pub state: KeyState,
    pub tooltip: String,
}

pub struct Click {
    pub slot: usize,
    /// Ctrl or Shift was held: add to / remove from a selection.
    pub extend: bool,
}

/// Draw the keyboard, at most `max_height` tall. Returns the key that was
/// clicked, if any.
pub fn keyboard_view(
    ui: &mut Ui,
    salt: &str,
    max_height: f32,
    is_selected: impl Fn(usize) -> bool,
    face: impl Fn(&PhysKey) -> KeyFace,
) -> Option<Click> {
    let p = neu::palette(ui);
    let pad = space::S3;
    let width = ui.available_width();
    let scale = ((width - 2.0 * pad) / LAYOUT_SIZE.0)
        .min((max_height - 2.0 * pad) / LAYOUT_SIZE.1)
        .min(MAX_SCALE);
    let drawing = Vec2::new(LAYOUT_SIZE.0, LAYOUT_SIZE.1) * scale;
    let (area, _) =
        ui.allocate_exact_size(Vec2::new(width, drawing.y + 2.0 * pad), Sense::hover());
    ui.painter().add(neu::inset(ui, area, radius::CARD, 16.0));
    let origin = area.center() - drawing / 2.0;
    let mut clicked = None;
    // Small drawings get smaller print.
    let print = |role: Type| {
        let mut font = role.font();
        font.size *= (scale / 1.2).clamp(0.8, 1.0);
        font
    };

    for key in LAYOUT {
        // The gap leaves room for each keycap's shadow.
        let rect = Rect::from_min_size(
            origin + Vec2::new(key.x, key.y) * scale,
            Vec2::new(key.w, key.h) * scale,
        )
        .shrink(space::S1);
        let id = ui.scope_id().with((salt, key.slot));
        let response = ui.interact(rect, id, Sense::click());
        if response.clicked() {
            let m = ui.input(|i| i.modifiers);
            clicked = Some(Click {
                slot: key.slot,
                extend: m.command || m.shift,
            });
        }

        let selected = is_selected(key.slot);
        let face = face(key);
        let enabled = ui.is_enabled();
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, &face.tooltip)
        });
        let r = radius::KEY;
        let painter = ui.painter();
        let sunk = selected
            || face.state == KeyState::Done
            || response.is_pointer_button_down_on();
        painter.add(if face.state == KeyState::Pressed {
            neu::lit(ui, rect, r, true)
        } else if sunk {
            neu::inset(ui, rect, r, 8.0)
        } else {
            neu::raised(ui, rect, r, Lift::Key, response.hovered())
        });
        if face.state == KeyState::Done {
            painter.add(neu::ring(ui, rect, r, 1.5, p.success));
        } else if selected && face.state == KeyState::Rest {
            painter.add(neu::gradient_ring(ui, rect, r, 2.0));
        }
        if response.has_focus() {
            painter.add(neu::ring(ui, rect.expand(1.0), r + 1.0, 2.0, p.accent));
        }

        let color = match face.state {
            KeyState::Pressed => p.on_accent,
            _ => face.main_color,
        };
        // A colour bar takes the bottom of the cap; centre the text above it.
        let bar_height = space::S2 + space::S1;
        let mut middle = rect.center();
        if face.swatch.is_some() {
            middle.y -= bar_height / 2.0 + space::S1;
        }
        let wrap = rect.width() - space::S2 * 2.0;
        let mut job = egui::text::LayoutJob::simple(face.main, print(Type::Key), color, wrap);
        job.wrap.max_rows = 2;
        job.halign = egui::Align::Center;
        let main = painter.layout_job(job);
        let top = (!face.top.is_empty())
            .then(|| painter.layout_no_wrap(face.top, print(Type::Caption), p.text_muted));
        let top_height = top.as_ref().map_or(0.0, |t| t.size().y);
        let y = middle.y - (top_height + main.size().y) / 2.0;
        if let Some(top) = top {
            painter.galley(pos2(middle.x - top.size().x / 2.0, y), top, p.text_muted);
        }
        painter.galley(pos2(middle.x, y + top_height), main, color);

        if let Some([r, g, b]) = face.swatch {
            let bar = Rect::from_min_max(
                pos2(rect.left() + space::S3, rect.bottom() - space::S3 - bar_height + space::S1),
                pos2(rect.right() - space::S3, rect.bottom() - space::S3 + space::S1),
            );
            painter.add(neu::inset(ui, bar, bar_height / 2.0, 4.0));
            // Black means off: leave the groove empty.
            if [r, g, b] != [0, 0, 0] {
                painter.rect_filled(bar, bar_height / 2.0, Color32::from_rgb(r, g, b));
            }
        }

        if face.unsaved {
            let dot = rect.right_top() + Vec2::new(-space::S3, space::S3);
            painter.circle_filled(dot, space::S2 - 1.0, p.accent);
        }
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(face.tooltip);
    }
    clicked
}

/// Keep keyboard focus on an invisible widget and tell egui it wants Tab, the
/// arrows and Esc. While this runs, pressing keys can't move focus around the
/// window or click the button that was last used (Space and Enter would).
/// Call it every frame for as long as keys are being captured.
pub fn capture_keys(ui: &mut Ui, id_salt: &str) {
    let id = ui.make_persistent_id(id_salt);
    let rect = Rect::from_min_size(ui.cursor().min, Vec2::splat(1.0));
    ui.interact(rect, id, Sense::focusable_noninteractive());
    ui.memory_mut(|m| {
        m.request_focus(id);
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            },
        );
    });
}
