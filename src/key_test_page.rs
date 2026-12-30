//! The Key test page: shows how far the key you are pressing is down, live.
//!
//! Like the vendor app, it shows one key at a time (the one being pressed) and
//! marks where that key actuates. The stream is only requested while this page
//! is open and is always stopped when it is left.

use std::collections::BTreeMap;
use std::sync::mpsc::Sender;

use egui::{Align, Layout, Ui};

use fizz::keymap::LAYOUT;
use fizz::protocol::{KeyTrigger, TriggerConfig};

use crate::neu::{self, Accent, Gauge, Side, Tone, Type, size, space};
use crate::keyboard_view::{KeyFace, KeyState, capture_keys, keyboard_view};
use crate::worker::Request;

/// Steps below this count as "not pressed" (the sensor idles at a few steps).
const PRESSED_MIN: u16 = 6;

pub struct KeyTestPage {
    running: bool,
    /// A start or stop request is on its way.
    pending: bool,
    config: Option<TriggerConfig>,
    triggers: Vec<Option<KeyTrigger>>,
    /// Latest depth of every key that has reported, in steps.
    depths: BTreeMap<usize, u16>,
    /// The key shown in the readout: the one most recently pressed.
    current: Option<usize>,
    /// Deepest value seen for the current key since it was last released.
    deepest: u16,
    /// Developer override (`FIZZ_KEYTEST_DEMO`): simulated readings, nothing sent.
    demo: bool,
}

impl KeyTestPage {
    pub fn new() -> Self {
        Self {
            running: false,
            pending: false,
            config: None,
            triggers: Vec::new(),
            depths: BTreeMap::new(),
            current: None,
            deepest: 0,
            demo: std::env::var("FIZZ_KEYTEST_DEMO").is_ok(),
        }
    }

    fn send(&self, tx: &Sender<Request>, request: Request) {
        if !self.demo {
            let _ = tx.send(request);
        }
    }

    /// Stop the stream because the user went elsewhere.
    pub fn leave(&mut self, tx: &Sender<Request>) {
        if self.running || self.pending {
            self.send(tx, Request::StopTravelTest);
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.pending = false;
        self.depths.clear();
        self.current = None;
        self.deepest = 0;
    }

    pub fn on_started(&mut self, config: Option<TriggerConfig>, triggers: Vec<Option<KeyTrigger>>) {
        self.running = true;
        self.pending = false;
        self.config = config;
        self.triggers = triggers;
        self.depths.clear();
        self.current = None;
        self.deepest = 0;
    }

    pub fn on_stopped(&mut self) {
        self.reset();
    }

    pub fn on_error(&mut self) {
        self.pending = false;
    }

    pub fn on_travel(&mut self, batch: Vec<(usize, u16)>) {
        for (slot, depth) in batch {
            self.depths.insert(slot, depth);
            if depth >= PRESSED_MIN {
                if self.current != Some(slot) {
                    self.current = Some(slot);
                    self.deepest = 0;
                }
                self.deepest = self.deepest.max(depth);
            }
        }
    }

    fn unit(&self) -> f32 {
        self.config.map_or(0.01, |c| c.unit_mm)
    }

    pub fn show(&mut self, ui: &mut Ui, tx: &Sender<Request>) {
        if self.demo && !self.running {
            self.running = true;
            self.config = Some(TriggerConfig { unit_mm: 0.01, min_steps: 10, max_steps: 340, rt_unit_mm: 0.01 });
            self.triggers = vec![Some(KeyTrigger { mode: 0x0C, travel: 170, press: 51, release: 51 }); 132];
            self.depths = LAYOUT.iter().map(|k| (k.slot, 0)).collect();
            self.depths.insert(22, 215);
            self.current = Some(22);
            self.deepest = 262;
        }
        if self.running {
            capture_keys(ui, "key-test");
        }
        let p = neu::palette(ui);
        let running = self.running;

        neu::card(ui, |ui| {
            neu::columns(ui, size::GAUGE, |ui, side| match side {
                Side::Left => self.dial(ui),
                Side::Right => self.details(ui, tx),
            });
        });
        ui.add_space(space::S6);

        let depths = &self.depths;
        let unit = self.unit();
        let height = neu::viewport_height(ui) * 0.5;
        keyboard_view(
            ui,
            "key-test",
            height,
            |slot| Some(slot) == self.current,
            |key| {
                let depth = depths.get(&key.slot).copied().unwrap_or(0);
                let pressed = depth >= PRESSED_MIN;
                KeyFace {
                    top: String::new(),
                    main: key.label.to_owned(),
                    main_color: if running { p.text } else { p.text_muted },
                    unsaved: false,
                    light: None,
                    state: if pressed { KeyState::Pressed } else { KeyState::Rest },
                    tooltip: format!("{}: {:.2} mm", key.label, depth as f32 * unit),
                }
            },
        );
    }

    fn current_trigger(&self) -> Option<KeyTrigger> {
        self.current
            .and_then(|slot| self.triggers.get(slot).copied().flatten())
    }

    fn current_depth(&self) -> u16 {
        self.current
            .and_then(|slot| self.depths.get(&slot).copied())
            .unwrap_or(0)
    }

    /// The gauge: how deep the key is, with a tick where it actuates.
    fn dial(&self, ui: &mut Ui) {
        let max = self.config.map_or(340, |c| c.max_steps).max(1);
        let share = |steps: u16| steps as f32 / max as f32;
        let depth = self.current_depth();
        neu::gauge(
            ui,
            size::GAUGE,
            &Gauge {
                value: share(depth),
                big: &format!("{:.2}", depth as f32 * self.unit()),
                unit: "mm",
                marker: self.current_trigger().map(|t| share(t.travel)),
                accent: Accent::Amber,
            },
        );
    }

    /// The key's name and numbers, or what to do; and the start/stop button.
    fn details(&mut self, ui: &mut Ui, tx: &Sender<Request>) {
        let p = neu::palette(ui);
        let running = self.running;
        let unit = self.unit();
        ui.set_min_height(size::GAUGE);

        ui.horizontal(|ui| {
            let (label, tone) = match running {
                true => ("Testing", Tone::Accent),
                false => ("Not started", Tone::Neutral),
            };
            neu::badge(ui, label, tone);
            let actuated = self
                .current_trigger()
                .is_some_and(|t| self.current_depth() >= t.travel);
            if running && actuated {
                neu::badge(ui, "Actuated", Tone::Success);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.pending {
                    neu::spinner(ui);
                    return;
                }
                let (label, accent) = if running {
                    ("Stop test", Accent::Coral)
                } else {
                    ("Start test", Accent::Lime)
                };
                if neu::primary_button_accent(ui, label, accent).clicked() {
                    self.pending = true;
                    if running {
                        self.send(tx, Request::StopTravelTest);
                    } else {
                        self.send(tx, Request::StartTravelTest);
                    }
                    if self.demo {
                        self.pending = false;
                        if running {
                            self.reset();
                        }
                    }
                }
            });
        });
        ui.add_space(space::S4);

        let name = self
            .current
            .and_then(|slot| LAYOUT.iter().find(|k| k.slot == slot))
            .map(|k| k.label);
        match name {
            Some(name) => {
                ui.label(neu::text(name, Type::Display).color(p.text));
                ui.add_space(space::S3);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::S7;
                    let mm = |steps: u16| format!("{:.2}", steps as f32 * unit);
                    neu::stat(ui, "Deepest this press", &mm(self.deepest), "mm", Type::Title);
                    if let Some(t) = self.current_trigger() {
                        neu::stat(ui, "Actuates at", &mm(t.travel), "mm", Type::Title);
                    }
                });
            }
            None => {
                let (title, body) = if running {
                    ("Press a key", "While the test runs, key presses don't operate this window.")
                } else {
                    (
                        "Test the keys",
                        "Choose Start test, then press a key to see how far down it is, in millimetres. The tick on the dial shows where the key actuates. Handy for checking that a setting feels like you expect.",
                    )
                };
                ui.label(neu::text(title, Type::Title).color(p.text));
                ui.add_space(space::S2);
                ui.label(neu::text(body, Type::Body).color(p.text_secondary));
            }
        }
    }
}
