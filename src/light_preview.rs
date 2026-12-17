//! The keyboard drawing at the top of the Lighting page: plays the chosen
//! effect with the settings being edited, before anything is sent.

use std::time::{Duration, Instant};

use egui::Ui;

use fizz::effects::{self, Press};
use fizz::keymap::{LAYOUT, PhysKey};
use fizz::protocol::{KeyAction, LightConfig};

use crate::capture;
use crate::keyboard_view::{KeyFace, KeyState, keyboard_view};
use crate::neu;

/// 30 frames a second: smooth enough, and half the work of 60.
const FRAME: Duration = Duration::from_millis(33);
/// Sample presses wait this long after a real one.
const HANDS_OFF: Duration = Duration::from_secs(3);
const MAX_PRESSES: usize = 24;

pub struct LightPreview {
    /// Position in the effect; see [`effects`] for ticks.
    tick: f64,
    last_frame: Option<Instant>,
    /// The effect and direction being played: changing them starts over.
    playing: Option<(u8, u8)>,
    presses: Vec<Press>,
    pressed: usize,
    next_sample: Instant,
}

impl LightPreview {
    pub fn new() -> Self {
        Self {
            tick: 0.0,
            last_frame: None,
            playing: None,
            presses: Vec::new(),
            pressed: 0,
            next_sample: Instant::now(),
        }
    }

    fn press(&mut self, slot: usize) {
        if self.presses.len() == MAX_PRESSES {
            self.presses.remove(0);
        }
        self.presses.push(Press { slot, at: self.tick, nth: self.pressed });
        self.pressed += 1;
    }

    /// Move time on, and collect typed keys and sample presses.
    fn advance(&mut self, ui: &Ui, cfg: &LightConfig) {
        let now = Instant::now();
        if self.playing != Some((cfg.mode, cfg.direction)) {
            self.playing = Some((cfg.mode, cfg.direction));
            self.tick = 0.0;
            self.presses.clear();
            self.next_sample = now;
        }
        // A long gap means the page was hidden: carry on, don't jump ahead.
        let passed = self
            .last_frame
            .map_or(Duration::ZERO, |last| now - last)
            .min(Duration::from_millis(100));
        self.last_frame = Some(now);
        self.tick += passed.as_secs_f64() * 1000.0 / effects::tick_ms(cfg.speed);

        if !effects::needs_presses(cfg.mode) {
            return;
        }
        let typed = ui.input(|i| capture::key_events(&i.events));
        for (code, down) in typed {
            let key = LAYOUT.iter().find(|k| k.default == KeyAction::key(code));
            if let (true, Some(key)) = (down, key) {
                self.press(key.slot);
                self.next_sample = now + HANDS_OFF;
            }
        }
        if now >= self.next_sample {
            self.press(LAYOUT[effects::shuffled(self.pressed)].slot);
            self.next_sample = now + sample_pause(cfg.mode, self.pressed);
        }
    }

    /// Draw the keyboard, at most `max_height` tall.
    pub fn show(&mut self, ui: &mut Ui, cfg: &LightConfig, max_brightness: u8, max_height: f32) {
        self.advance(ui, cfg);
        // Eyes see half the light as more than half as bright.
        let level = f32::from(cfg.brightness) / f32::from(max_brightness.max(1));
        let level = level.min(1.0).powf(0.6);
        let text = neu::palette(ui).text;
        let face = |key: &PhysKey| KeyFace {
            top: String::new(),
            main: key.label.to_owned(),
            main_color: text,
            unsaved: false,
            light: Some(effects::colour(cfg, key, self.tick, &self.presses).map(|v| v * level)),
            state: KeyState::Rest,
            tooltip: String::new(),
        };
        let clicked = keyboard_view(ui, "light-preview", max_height, |_| false, face);
        if let Some(click) = clicked {
            self.press(click.slot);
            self.next_sample = Instant::now() + HANDS_OFF;
        }
        if cfg.mode != effects::mode::STATIC {
            ui.ctx().request_repaint_after(FRAME);
        }
    }
}

/// Time until the sample press after the `nth` one.
fn sample_pause(mode: u8, nth: usize) -> Duration {
    use effects::mode::{ACTION_RESPONSE, REACTIVE};
    Duration::from_millis(match mode {
        // Bursts of typing, so the rows fill up and empty again.
        ACTION_RESPONSE if nth.is_multiple_of(20) => 3000,
        ACTION_RESPONSE => 140,
        REACTIVE => 260,
        _ => 1100,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_a_key_plays_on_that_key() {
        let cfg = LightConfig { mode: effects::mode::RIPPLE, ..LightConfig::default() };
        let mut preview = LightPreview::new();
        let ctx = egui::Context::default();
        let typed = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::G,
                physical_key: Some(egui::Key::G),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(typed, |ui| preview.advance(ui, &cfg));
        output.textures_delta.clear();
        let g = LAYOUT.iter().find(|k| k.label == "G").unwrap().slot;
        assert_eq!(preview.presses.iter().map(|p| p.slot).collect::<Vec<_>>(), [g]);
    }
}
