//! What each lighting effect looks like, for the preview on the Lighting page.
//!
//! The keyboard runs its effects itself and can't report the result, so this
//! recreates them from how the vendor app's own preview behaves: the same
//! movement, timing and colours, worked out directly from the time instead of
//! stepping a simulated LED controller. It is an approximation.
//!
//! Time is counted in *ticks*, one step of the effect. The speed setting only
//! changes how long a tick takes.

use crate::keymap::{LAYOUT, PhysKey};
use crate::protocol::LightConfig;

/// A colour with components from 0 to 1.
pub type Rgb = [f32; 3];

/// Mode numbers; see [`crate::protocol::mode_name`].
pub mod mode {
    pub const STATIC: u8 = 0;
    pub const BREATHING: u8 = 1;
    pub const WAVE: u8 = 2;
    pub const NEON: u8 = 3;
    pub const RADAR: u8 = 4;
    pub const REACTIVE: u8 = 6;
    pub const LASER: u8 = 7;
    pub const RIPPLE: u8 = 8;
    pub const TWINKLE: u8 = 9;
    pub const CROSS: u8 = 11;
    pub const ACTION_RESPONSE: u8 = 12;
    pub const AUTO_RIPPLE: u8 = 14;
    pub const STRIATION: u8 = 15;
    pub const DRIP: u8 = 16;
}

/// A key press that an effect reacts to.
#[derive(Clone, Copy, Debug)]
pub struct Press {
    pub slot: usize,
    /// When, in ticks.
    pub at: f64,
    /// Counts up with every press; picks the ripple colour.
    pub nth: usize,
}

/// Whether this module can show the effect.
pub fn has_preview(m: u8) -> bool {
    matches!(m, 0..=4 | 6..=9 | 11 | 12 | 14..=16)
}

/// Effects that only do something when keys are pressed.
pub fn needs_presses(m: u8) -> bool {
    use mode::*;
    matches!(m, REACTIVE | LASER | RIPPLE | CROSS | ACTION_RESPONSE | DRIP)
}

/// Length of one tick at a speed setting.
pub fn tick_ms(speed: u8) -> f64 {
    [28.0, 24.0, 16.0, 12.0, 8.0][usize::from(speed.min(4))]
}

/// Distance between the centres of neighbouring keys, in layout units.
const PITCH: f32 = 38.0;
const ROWS: f32 = 5.0;
/// Width of the keyboard in keys.
const COLUMNS: f32 = 15.0;

/// Centre of a key counted in keys from the top left one.
fn position(key: &PhysKey) -> (f32, f32) {
    (
        (key.x + key.w / 2.0 - 27.5) / PITCH,
        (key.y + key.h / 2.0 - 27.5) / PITCH,
    )
}

fn hue(degrees: f32) -> Rgb {
    let h = degrees.rem_euclid(360.0) / 60.0;
    [0.0, 4.0, 2.0].map(|offset: f32| (((h + offset) % 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0))
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn rgb(c: [u8; 3]) -> Rgb {
    c.map(|v| f32::from(v) / 255.0)
}

/// Up and down again once per cycle: 0 at whole numbers, 1 halfway.
fn triangle(cycles: f32) -> f32 {
    1.0 - (cycles.rem_euclid(1.0) * 2.0 - 1.0).abs()
}

/// A fixed shuffle: where `n` lands among `0..61`.
pub fn shuffled(n: usize) -> usize {
    // Seventh powers modulo the prime 61 hit every number once.
    let n = (n % LAYOUT.len()) as u64;
    ((n.pow(7) * 5 + 7) % LAYOUT.len() as u64) as usize
}

/// Light on a key some ticks after the effect reached it: colour and strength.
/// One colour fades out over `fade` ticks; rainbow first runs from orange
/// through green and blue to magenta, `step` ticks per colour.
fn trail(cfg: &LightConfig, age: f32, fade: f32, step: f32) -> (Rgb, f32) {
    if age < 0.0 {
        return ([0.0; 3], 0.0);
    }
    if !cfg.full_color {
        return (rgb(cfg.foreground), (1.0 - age / fade).max(0.0));
    }
    const COLOURS: f32 = 9.0;
    let run = age / step;
    let strength = (COLOURS + 1.0 - run).clamp(0.0, 1.0);
    (hue(30.0 + 270.0 * (run / COLOURS).min(1.0)), strength)
}

/// Colour of one key at `tick`, at full brightness.
pub fn colour(cfg: &LightConfig, key: &PhysKey, tick: f64, presses: &[Press]) -> Rgb {
    use mode::*;
    let t = tick as f32;
    let fg = rgb(cfg.foreground);
    let base = rgb(cfg.background);
    let (x, y) = position(key);
    let (cx, cy) = ((COLUMNS - 1.0) / 2.0, (ROWS - 1.0) / 2.0);
    let reversed = cfg.direction & 1 == 1;
    // Cycles done by something that takes `ticks` per cycle. Wrapped before
    // going to f32, so it stays smooth however long the preview runs.
    let cycles = |ticks: f64| (tick / ticks).rem_euclid(1.0) as f32;
    let onward = |ticks: f64| if reversed { -cycles(ticks) } else { cycles(ticks) };

    let (light, strength) = match cfg.mode {
        STATIC => (fg, 1.0),
        BREATHING => {
            // Up, down, then a short pause in the dark; a new colour each time.
            const CYCLE: f64 = 262.0;
            let t = tick + 127.0;
            let nth = (t / CYCLE) as usize;
            let strength = (1.0 - ((t % CYCLE) as f32 / 127.5 - 1.0).abs()).max(0.0);
            let light = if cfg.full_color {
                match nth % 7 {
                    6 => [1.0; 3],
                    n => hue(60.0 * n as f32),
                }
            } else if nth % 2 == 1 && cfg.background != [0; 3] {
                base
            } else {
                fg
            };
            return mix([0.0; 3], light, strength);
        }
        WAVE => {
            let along = match cfg.direction {
                0 | 1 => x / 18.0,
                2 | 3 => (ROWS - y) / 6.0,
                _ => (x - cx).abs() / 11.0,
            };
            if cfg.full_color {
                (hue(360.0 * (along - onward(170.0))), 1.0)
            } else {
                (fg, triangle(along - onward(128.0)))
            }
        }
        NEON if cfg.full_color => (hue(360.0 * cycles(255.0)), 1.0),
        NEON => (fg, triangle(cycles(517.0))),
        RADAR => {
            let angle = (y - cy).atan2(x - cx) / std::f32::consts::TAU;
            if cfg.full_color {
                (hue(360.0 * (angle - 0.25 - onward(180.0))), 1.0)
            } else {
                (fg, triangle(angle - 0.25 - onward(170.0)))
            }
        }
        TWINKLE => {
            // Every key gets its turn once per round, in a scattered order.
            const ROUND: f64 = 264.0;
            let index = LAYOUT.iter().position(|k| k.slot == key.slot).unwrap_or(0);
            let t = tick + ROUND - ROUND * shuffled(index) as f64 / LAYOUT.len() as f64;
            let round = (t / ROUND) as usize;
            let strength = (1.0 - ((t % ROUND) as f32 / 64.0 - 1.0).abs()).max(0.0);
            let light = if cfg.full_color {
                palette(index + 3 * round)
            } else {
                fg
            };
            (light, strength)
        }
        STRIATION => {
            // A light runs along each row, each row starting later.
            const STEP: f64 = 6.0;
            const TRACK: f64 = 22.0;
            let from_start = if reversed { COLUMNS - 1.0 - x } else { x };
            let late = 9.0 + 10.0 * y.round();
            let since = (tick / STEP - f64::from(late + from_start)).rem_euclid(TRACK);
            trail(cfg, (since * STEP) as f32, 36.0, 6.0)
        }
        AUTO_RIPPLE => {
            const EVERY: f64 = 150.0;
            let nth = (tick / EVERY) as usize;
            let press = Press {
                slot: LAYOUT[shuffled(nth)].slot,
                at: nth as f64 * EVERY,
                nth: shuffled(nth),
            };
            ripple(cfg, (x, y), tick, &press)
        }
        ACTION_RESPONSE => {
            // Rows fill up with typing speed: presses in the last 2 seconds.
            let recent: f32 = presses
                .iter()
                .map(|p| {
                    let ms = (tick - p.at) * tick_ms(cfg.speed);
                    ((2400.0 - ms) / 400.0).clamp(0.0, 1.0) as f32
                })
                .sum();
            const FOR_ROWS: [f32; 6] = [0.0, 1.0, 3.0, 5.0, 8.0, 12.0];
            let row = if reversed { y } else { ROWS - 1.0 - y }.round();
            let (from, to) = (FOR_ROWS[row as usize], FOR_ROWS[row as usize + 1]);
            let light = if cfg.full_color { hue(120.0 - 45.0 * row) } else { fg };
            (light, ((recent - from) / (to - from)).clamp(0.0, 1.0))
        }
        REACTIVE | CROSS | LASER | DRIP | RIPPLE => {
            return presses.iter().fold(base, |under, press| {
                let (light, strength) = on_press(cfg, key, t - press.at as f32, tick, press);
                mix(under, light, strength)
            });
        }
        _ => return [0.0; 3],
    };
    mix(base, light, strength)
}

/// What one press does to `key`, `age` ticks later.
fn on_press(cfg: &LightConfig, key: &PhysKey, age: f32, tick: f64, press: &Press) -> (Rgb, f32) {
    use mode::*;
    const DARK: (Rgb, f32) = ([0.0; 3], 0.0);
    let Some(source) = LAYOUT.iter().find(|k| k.slot == press.slot) else {
        return DARK;
    };
    let ((x, y), (sx, sy)) = (position(key), position(source));
    let same_row = key.slot / 22 == press.slot / 22;
    let same_column = key.slot % 22 == press.slot % 22;
    match cfg.mode {
        REACTIVE if key.slot == press.slot => trail(cfg, age, 127.0, 18.0),
        CROSS if same_row || same_column => trail(cfg, age, 127.0, 18.0),
        LASER if same_row => {
            // Shoots out along the row, or in from both ends.
            let distance = (x - sx).abs();
            let steps = if cfg.direction == 5 {
                sx.max(COLUMNS - 1.0 - sx) - distance
            } else {
                distance
            };
            trail(cfg, age - 6.0 * steps, 36.0, 6.0)
        }
        DRIP => {
            // Two small rings around the key.
            let ring = (x - sx).hypot(y - sy).round();
            if ring > 2.0 {
                return DARK;
            }
            let ring = if cfg.direction & 1 == 1 { 2.0 - ring } else { ring };
            trail(cfg, age - 6.0 * ring, 50.0, 6.0)
        }
        RIPPLE => ripple(cfg, (x, y), tick, press),
        _ => DARK,
    }
}

/// A diamond-shaped ring growing from a key, or closing in on it.
fn ripple(cfg: &LightConfig, (x, y): (f32, f32), tick: f64, press: &Press) -> (Rgb, f32) {
    let Some(source) = LAYOUT.iter().find(|k| k.slot == press.slot) else {
        return ([0.0; 3], 0.0);
    };
    let (sx, sy) = position(source);
    let distance = (x - sx).abs() + (y - sy).abs();
    // To the corner furthest from the pressed key: where a closing ring starts.
    let reach = sx.max(COLUMNS - 1.0 - sx) + sy.max(ROWS - 1.0 - sy);
    let moved = (tick - press.at) as f32 / 5.0;
    // How far the front of the ring has passed this key.
    let passed = if cfg.direction & 1 == 1 {
        distance - (reach - moved)
    } else {
        moved - distance
    };
    let strength = if moved < 0.0 || passed < 0.0 {
        0.0
    } else {
        passed.min(1.0).min((10.0 - passed) / 5.0).max(0.0)
    };
    let light = if cfg.full_color {
        palette(press.nth)
    } else {
        rgb(cfg.foreground)
    };
    (light, strength)
}

/// The eight colours ripples and twinkles pick from.
fn palette(n: usize) -> Rgb {
    match n % 8 {
        7 => [1.0; 3],
        n => hue([0.0, 30.0, 60.0, 120.0, 180.0, 240.0, 300.0][n]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(mode: u8) -> LightConfig {
        LightConfig {
            mode,
            brightness: 4,
            speed: 2,
            foreground: [255, 0, 0],
            ..LightConfig::default()
        }
    }

    fn key(label: &str) -> &'static PhysKey {
        LAYOUT.iter().find(|k| k.label == label).unwrap()
    }

    fn press(label: &str) -> Press {
        Press { slot: key(label).slot, at: 0.0, nth: 0 }
    }

    /// The modes this keyboard lists, as read from it.
    const MODES: [u8; 14] = [2, 1, 3, 9, 4, 0, 14, 15, 6, 7, 11, 12, 16, 8];

    #[test]
    fn every_listed_effect_lights_up_and_stays_in_range() {
        for mode in MODES {
            assert!(has_preview(mode), "mode {mode}");
            for direction in 0..6 {
                for full_color in [false, true] {
                    let cfg = LightConfig { direction, full_color, ..cfg(mode) };
                    let mut brightest = 0.0_f32;
                    for step in 0..200 {
                        for key in LAYOUT {
                            for v in colour(&cfg, key, f64::from(step) * 2.3, &[press("G")]) {
                                assert!((0.0..=1.0).contains(&v), "mode {mode}: {v}");
                                brightest = brightest.max(v);
                            }
                        }
                    }
                    assert!(brightest > 0.3, "mode {mode} direction {direction} stays dark");
                }
            }
        }
    }

    #[test]
    fn only_typing_effects_need_presses() {
        for mode in MODES {
            let lit = (0..200).any(|t| {
                LAYOUT
                    .iter()
                    .any(|k| colour(&cfg(mode), k, f64::from(t), &[]) != [0.0; 3])
            });
            assert_eq!(lit, !needs_presses(mode), "mode {mode}");
        }
    }

    #[test]
    fn the_shuffle_visits_every_key() {
        let seen: std::collections::HashSet<_> = (0..LAYOUT.len()).map(shuffled).collect();
        assert_eq!(seen.len(), LAYOUT.len());
    }

    /// Where the brightest key of the home row is.
    fn peak(cfg: &LightConfig, tick: f64) -> f32 {
        LAYOUT
            .iter()
            .filter(|k| k.slot / 22 == key("A").slot / 22)
            .max_by(|a, b| colour(cfg, a, tick, &[])[0].total_cmp(&colour(cfg, b, tick, &[])[0]))
            .map(|k| position(k).0)
            .unwrap()
    }

    #[test]
    fn the_wave_moves_right_and_reversed_moves_left() {
        let forward = cfg(mode::WAVE);
        assert!(peak(&forward, 20.0) > peak(&forward, 0.0));
        let reversed = LightConfig { direction: 1, ..forward };
        assert!(peak(&reversed, 20.0) < peak(&reversed, 0.0));
    }

    #[test]
    fn laser_stays_in_its_row_and_spreads() {
        let cfg = cfg(mode::LASER);
        let at = |label, tick| colour(&cfg, key(label), tick, &[press("G")])[0];
        assert!(at("G", 1.0) > 0.9);
        assert_eq!(at("K", 1.0), 0.0);
        assert!(at("K", 20.0) > 0.5);
        assert_eq!(at("T", 20.0), 0.0);
    }

    #[test]
    fn a_closing_ripple_starts_right_away() {
        let cfg = LightConfig { direction: 5, ..cfg(mode::RIPPLE) };
        for source in LAYOUT {
            let press = Press { slot: source.slot, at: 0.0, nth: 0 };
            let lit = LAYOUT.iter().any(|k| colour(&cfg, k, 12.0, &[press])[0] > 0.0);
            assert!(lit, "dark after pressing {}", source.label);
        }
    }

    #[test]
    fn the_background_shows_where_the_effect_is_not() {
        let cfg = LightConfig { background: [0, 0, 255], ..cfg(mode::REACTIVE) };
        assert_eq!(colour(&cfg, key("Q"), 5.0, &[press("G")]), [0.0, 0.0, 1.0]);
    }
}
