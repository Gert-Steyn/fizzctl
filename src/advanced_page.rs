//! The Advanced keys page: tap/hold and toggle keys.
//!
//! An advanced key is a slot (40 of them) holding the behaviour, plus a key-map
//! entry that points the physical key at the slot. Saving writes both, slots
//! first. Dynamic keystroke slots are shown and kept but can't be edited yet.

use std::sync::mpsc::Sender;

use egui::{Align, Layout, Ui};
use lucide_icons::Icon;

use fizz::keymap::{self, CATALOGUE, LAYOUT};
use fizz::protocol::{self, ADVANCED_SLOTS, AdvancedKey, KeyAction};

use crate::graphite::{self, Tone, Type, size, space};
use crate::worker::{Request, Snapshot};

/// Hold time range of the vendor app's slider (raw byte, steps of 10).
const HOLD_MIN: u8 = 150;
const HOLD_MAX: u8 = 250;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NewKind {
    TapHold,
    Toggle,
}

impl NewKind {
    fn name(self) -> &'static str {
        match self {
            NewKind::TapHold => "Tap / hold",
            NewKind::Toggle => "Toggle",
        }
    }
}

pub struct AdvancedPage {
    stored: Option<Vec<Option<AdvancedKey>>>,
    edit: Option<Vec<Option<AdvancedKey>>>,
    stored_keys: Option<Vec<KeyAction>>,
    edit_keys: Option<Vec<KeyAction>>,
    saving: bool,
    new_slot: usize,
    new_kind: NewKind,
}

impl Default for AdvancedPage {
    fn default() -> Self {
        Self {
            stored: None,
            edit: None,
            stored_keys: None,
            edit_keys: None,
            saving: false,
            new_slot: 66, // Caps Lock, the classic tap/hold key
            new_kind: NewKind::TapHold,
        }
    }
}

/// Name of an action, or "Not set".
fn action_name(a: KeyAction) -> String {
    keymap::describe(a)
}

fn action_picker(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, action: &mut KeyAction) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(action_name(*action))
        .height(size::DIALOG)
        .show_ui(ui, |ui| {
            ui.selectable_value(action, KeyAction::default(), "Not set");
            for def in CATALOGUE.iter().filter(|d| d.action.kind == keymap::kind::KEY) {
                ui.selectable_value(action, def.action, def.name);
            }
        });
}

fn key_label(slot: usize) -> &'static str {
    LAYOUT.iter().find(|k| k.slot == slot).map_or("?", |k| k.label)
}

impl AdvancedPage {
    pub fn on_snapshot(&mut self, snapshot: &Snapshot) {
        let unchanged = !self.is_changed();
        self.stored = snapshot.advanced.clone();
        self.stored_keys = snapshot.keymap_default.clone();
        if unchanged || self.edit.is_none() || self.edit_keys.is_none() {
            self.edit = self.stored.clone();
            self.edit_keys = self.stored_keys.clone();
        }
    }

    pub fn on_saved(&mut self, slots: Vec<Option<AdvancedKey>>) {
        self.stored = Some(slots.clone());
        self.edit = Some(slots);
        self.saving = false;
        // The key map is saved right after, and arrives through `on_keymap_saved`.
    }

    pub fn on_keymap_saved(&mut self, keys: Vec<KeyAction>) {
        self.stored_keys = Some(keys.clone());
        self.edit_keys = Some(keys);
    }

    pub fn on_error(&mut self) {
        self.saving = false;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn is_changed(&self) -> bool {
        self.edit != self.stored || self.edit_keys != self.stored_keys
    }

    /// Advanced-key slot a physical key points at, if any.
    fn slot_of(keys: &[KeyAction], key_slot: usize) -> Option<usize> {
        keys.get(key_slot).copied().and_then(protocol::advanced_slot_of)
    }

    pub fn show(&mut self, ui: &mut Ui, tx: &Sender<Request>) {
        let (Some(mut slots), Some(mut keys)) = (self.edit.clone(), self.edit_keys.clone()) else {
            graphite::empty_state(
                ui,
                Some(Icon::CircleAlert.unicode()),
                "Couldn't read the advanced keys",
                "The keyboard didn't answer the advanced-key requests. Read it again to retry.",
                Some("Read again"),
            )
            .then(|| tx.send(Request::Refresh));
            return;
        };
        let p = graphite::palette(ui);
        let changed = self.is_changed();

        ui.horizontal(|ui| {
            ui.label(graphite::text("Advanced keys", Type::Heading));
            let used = LAYOUT.iter().filter(|k| Self::slot_of(&keys, k.slot).is_some()).count();
            graphite::badge(ui, &format!("{used} keys"), Tone::Neutral);
            if changed {
                graphite::badge(ui, "Unsaved changes", Tone::Accent);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.saving {
                    ui.add(egui::Spinner::new().size(size::ICON));
                    ui.label(graphite::text("Saving", Type::Body).color(p.text_secondary));
                    return;
                }
                if graphite::primary_button(ui, "Save advanced keys").clicked() && changed {
                    self.saving = true;
                    let _ = tx.send(Request::SaveAdvanced { slots: slots.clone(), keymap: keys.clone() });
                }
                if ui.add_enabled(changed, egui::Button::new("Discard changes")).clicked() {
                    self.edit = self.stored.clone();
                    self.edit_keys = self.stored_keys.clone();
                    if let (Some(s), Some(k)) = (self.edit.clone(), self.edit_keys.clone()) {
                        slots = s;
                        keys = k;
                    }
                }
            });
        });
        ui.add_space(space::S2);
        ui.label(
            graphite::text(
                "Give a key a second job. Tap / hold sends one key when tapped and another when held. Toggle turns a key on or off with a tap, like a latching switch. Dynamic keystroke slots made in the vendor app are kept, but can't be edited here yet.",
                Type::Body,
            )
            .color(p.text_secondary),
        );
        ui.add_space(space::S4);

        ui.add_enabled_ui(!self.saving, |ui| {
            graphite::card(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut remove: Option<usize> = None;
                let mut first = true;
                for key in LAYOUT {
                    let Some(slot) = Self::slot_of(&keys, key.slot) else { continue };
                    if !first {
                        graphite::divider(ui);
                    }
                    first = false;
                    let entry = slots[slot].as_mut();
                    match entry {
                        Some(AdvancedKey::Mt { hold, tap, duration }) => {
                            graphite::setting_row(
                                ui,
                                &format!("{}: tap / hold", key.label),
                                Some("Tap sends the first key; holding sends the second."),
                                |ui| {
                                    if graphite::icon_button(ui, Icon::Trash2.unicode(), "Remove").clicked() {
                                        remove = Some(key.slot);
                                    }
                                    let mut ms = (*duration).clamp(HOLD_MIN, HOLD_MAX);
                                    if ui
                                        .add(
                                            egui::Slider::new(&mut ms, HOLD_MIN..=HOLD_MAX)
                                                .step_by(10.0)
                                                .suffix(" ms"),
                                        )
                                        .changed()
                                    {
                                        *duration = ms;
                                    }
                                    action_picker(ui, ("mt-hold", key.slot), hold);
                                    ui.label(graphite::text("hold", Type::Small).color(p.text_muted));
                                    action_picker(ui, ("mt-tap", key.slot), tap);
                                    ui.label(graphite::text("tap", Type::Small).color(p.text_muted));
                                },
                            );
                        }
                        Some(AdvancedKey::Tgl { key: target }) => {
                            graphite::setting_row(
                                ui,
                                &format!("{}: toggle", key.label),
                                Some("Tap to switch the key on or off. Hold to use it normally."),
                                |ui| {
                                    if graphite::icon_button(ui, Icon::Trash2.unicode(), "Remove").clicked() {
                                        remove = Some(key.slot);
                                    }
                                    action_picker(ui, ("tgl", key.slot), target);
                                },
                            );
                        }
                        Some(other) => {
                            let what = match other {
                                AdvancedKey::Dks { .. } => "dynamic keystroke",
                                _ => "other advanced key",
                            };
                            graphite::setting_row(
                                ui,
                                &format!("{}: {what}", key.label),
                                Some("Made in the vendor app. It's kept as it is; remove it to start over."),
                                |ui| {
                                    if graphite::icon_button(ui, Icon::Trash2.unicode(), "Remove").clicked() {
                                        remove = Some(key.slot);
                                    }
                                },
                            );
                        }
                        None => {
                            graphite::setting_row(
                                ui,
                                &format!("{}: empty advanced slot", key.label),
                                Some("The key points at a slot with nothing in it."),
                                |ui| {
                                    if graphite::icon_button(ui, Icon::Trash2.unicode(), "Remove").clicked() {
                                        remove = Some(key.slot);
                                    }
                                },
                            );
                        }
                    }
                }
                if let Some(key_slot) = remove {
                    if let Some(slot) = Self::slot_of(&keys, key_slot) {
                        slots[slot] = None;
                    }
                    // Back to the key's factory action.
                    if let Some(def) = LAYOUT.iter().find(|k| k.slot == key_slot) {
                        keys[key_slot] = def.default;
                    }
                }
                if first {
                    ui.label(
                        graphite::text("No advanced keys yet. Add one below.", Type::Body)
                            .color(p.text_secondary),
                    );
                }

                graphite::divider(ui);
                ui.add_space(space::S3);
                ui.label(graphite::text("Add an advanced key", Type::Label));
                ui.add_space(space::S2);
                let free = slots.iter().position(Option::is_none);
                let taken = Self::slot_of(&keys, self.new_slot).is_some();
                let problem = if taken {
                    Some("This key already has an advanced behaviour.")
                } else if free.is_none() {
                    Some("All 40 advanced-key slots are in use. Remove one first.")
                } else {
                    None
                };
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("adv-new-key")
                        .selected_text(key_label(self.new_slot))
                        .show_ui(ui, |ui| {
                            for key in LAYOUT {
                                ui.selectable_value(&mut self.new_slot, key.slot, key.label);
                            }
                        });
                    egui::ComboBox::from_id_salt("adv-new-kind")
                        .selected_text(self.new_kind.name())
                        .show_ui(ui, |ui| {
                            for kind in [NewKind::TapHold, NewKind::Toggle] {
                                ui.selectable_value(&mut self.new_kind, kind, kind.name());
                            }
                        });
                    if ui
                        .add_enabled(problem.is_none(), egui::Button::new("Add key"))
                        .clicked()
                        && let Some(free) = free
                    {
                        // Start from what the key does now, so nothing is lost.
                        let current = keys.get(self.new_slot).copied().unwrap_or_default();
                        slots[free] = Some(match self.new_kind {
                            NewKind::TapHold => AdvancedKey::Mt {
                                hold: KeyAction::default(),
                                tap: current,
                                duration: 200,
                            },
                            NewKind::Toggle => AdvancedKey::Tgl { key: current },
                        });
                        keys[self.new_slot] = protocol::advanced_binding(free);
                    }
                });
                if let Some(problem) = problem {
                    graphite::field_hint(ui, problem, false);
                }
            });
        });
        debug_assert!(slots.len() == ADVANCED_SLOTS);
        self.edit = Some(slots);
        self.edit_keys = Some(keys);
    }
}
