//! A simulated keyboard (`FIZZ_DEMO=1`), for screenshots and for trying the
//! app without hardware. It never opens a USB device: it hands the UI a
//! believable snapshot and echoes every save back.

use std::sync::mpsc::Receiver;
use std::time::Instant;

use fizz::device::{Dir, Ident, PRODUCT_IDS};
use fizz::keymap::{self, LAYOUT};
use fizz::protocol::{
    ADVANCED_SLOTS, AdvancedKey, KEY_SLOTS, KeyAction, KeyTrigger, LightConfig, MACRO_SLOTS, Macro,
    MacroStep, ModeList, Packet, ProductInfo, SOCD_SLOTS, SocdPair, SocdPower, Status, Support,
    TriggerConfig, advanced_binding, macro_play, trigger_mode,
};

use crate::worker::{Link, LogEntry, Request, Snapshot, Update};

pub fn requested() -> bool {
    std::env::var("FIZZ_DEMO").is_ok_and(|v| v != "0")
}

fn slot_of(label: &str) -> usize {
    LAYOUT.iter().find(|k| k.label == label).map_or(0, |k| k.slot)
}

fn snapshot() -> Snapshot {
    let key = KeyAction::key;
    let mut keys = keymap::default_layer();
    keys[slot_of("Caps")] = advanced_binding(0);
    keys[slot_of("Menu")] = KeyAction::new(keymap::kind::MACRO, 0x65, 0, 0);
    let mut advanced: Vec<Option<AdvancedKey>> = vec![None; ADVANCED_SLOTS];
    advanced[0] = Some(AdvancedKey::Mt {
        hold: key(0xE0),
        tap: key(0x29),
        duration: 200,
    });

    let mut triggers = vec![None; KEY_SLOTS];
    let mut colours = vec![[0, 0, 0]; KEY_SLOTS];
    for k in LAYOUT {
        let fast = ["W", "A", "S", "D"].contains(&k.label);
        triggers[k.slot] = Some(KeyTrigger {
            mode: if k.w > 60.0 { trigger_mode::NORMAL } else { trigger_mode::RT_SINGLE },
            travel: if fast { 60 } else { 170 },
            press: if fast { 15 } else { 51 },
            release: if fast { 15 } else { 51 },
        });
        colours[k.slot] = if fast { [0xFF, 0x4D, 0x6D] } else { [0x2A, 0x6B, 0xFF] };
    }

    let mut socd_pairs = vec![None; SOCD_SLOTS];
    socd_pairs[0] = Some(SocdPair { state: 1, mode: 0, key1: 0x04, key2: 0x07 });
    let step = |press, code, delay_ms| MacroStep { press, mouse: false, code, delay_ms };
    let mut macros = vec![None; MACRO_SLOTS];
    macros[0] = Some(Macro {
        play: macro_play::ONCE,
        count: 1,
        steps: vec![
            step(true, 0xE0, 20),
            step(true, 0x06, 30),
            step(false, 0x06, 20),
            step(false, 0xE0, 20),
        ],
    });

    Snapshot {
        status: Some(Status {
            mode: 0,
            support: Support {
                raw: Vec::new(),
                lock_keys: false,
                any_key_calibration: true,
                custom_light: true,
                poll_rate: true,
                dead_band: false,
                music_rhythm: false,
                high_precision: false,
                gamepad: false,
                rapid_trigger: false,
                dks: false,
                calibrated: true,
                six_key_mode: false,
                storing: false,
            },
        }),
        product: Some(ProductInfo {
            raw: String::new(),
            fields: ["", "", "", "", "7153USHEXYXACPARGB", "V3.17.01"].map(str::to_owned).to_vec(),
            build_date: Some("Oct 22 2025".to_owned()),
        }),
        serial: Some("DEMO-0000-0000".to_owned()),
        poll_rate_hz: Some(8000),
        modes: Some(ModeList {
            modes: vec![2, 1, 3, 9, 4, 0, 14, 15, 6, 7, 11, 12, 16, 8],
            max_brightness: 4,
            max_speed: 4,
        }),
        light: Some(LightConfig {
            mode: 2,
            brightness: 3,
            speed: 2,
            foreground: [0xFF, 0x4D, 0x6D],
            background: [0, 0, 0],
            direction: 2,
            full_color: true,
            power: 0,
            timer: 0,
        }),
        keymap_default: Some(keys),
        keymap_fn: Some(vec![KeyAction::default(); KEY_SLOTS]),
        trigger_config: Some(TriggerConfig {
            unit_mm: 0.01,
            min_steps: 10,
            max_steps: 340,
            rt_unit_mm: 0.01,
        }),
        triggers: Some(triggers),
        colour_layer: Some(0),
        colours: Some(colours),
        socd_pairs: Some(socd_pairs),
        advanced: Some(advanced),
        socd_power: Some(SocdPower { on: true, code1: 0xFA, code2: 0xE5 }),
        macros: Some(macros),
    }
}

/// Stand in for the keyboard thread until the app closes.
pub fn run(rx: Receiver<Request>, link: &Link) {
    link.send(Update::Connected(Ident {
        vendor_id: 0x2E3C,
        product_id: PRODUCT_IDS[0],
        product_name: "Fizz Magnetic Plus (demo)".to_owned(),
        manufacturer: String::new(),
        path: String::new(),
    }));
    // A few lines for the packet log: status, product info, polling rate.
    for (dir, bytes) in [
        (Dir::Out, &[0x01][..]),
        (Dir::In, &[0x01, 0, 0, 0, 0x12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x0B, 0, 0x01]),
        (Dir::Out, &[0x21, 0, 0, 0, 0x01, 0x09]),
        (Dir::In, &[0x21, 0, 0, 0, 0x01, 0x09, 0x08]),
    ] {
        let mut packet: Packet = [0; 63];
        packet[..bytes.len()].copy_from_slice(bytes);
        link.send(Update::Packet(LogEntry { at: Instant::now(), dir, packet }));
    }
    link.send(Update::Snapshot(Box::new(snapshot())));
    while let Ok(request) = rx.recv() {
        let reply = match request {
            Request::Refresh => Update::Snapshot(Box::new(snapshot())),
            Request::ApplyLight(light) => Update::LightApplied(light),
            Request::SaveKeymap(layer, keys) => Update::KeymapSaved(layer, keys),
            Request::SaveTriggers(groups) => Update::TriggersSaved(
                groups
                    .into_iter()
                    .flat_map(|(t, slots)| slots.into_iter().map(move |s| (s, Some(t))))
                    .collect(),
            ),
            Request::SetPollRate(hz) => Update::PollRateSet(Some(hz)),
            Request::SaveColours(layer, colours) => Update::ColoursSaved(layer, colours),
            Request::SaveSocdPairs(pairs) => Update::SocdPairsSaved(pairs),
            Request::SetSocdPower(on) => {
                Update::SocdPowerSet(Some(SocdPower { on, code1: 0xFA, code2: 0xE5 }))
            }
            Request::SaveAdvanced { slots, keymap } => {
                link.send(Update::AdvancedSaved(slots));
                Update::KeymapSaved(fizz::protocol::Layer::Default, keymap)
            }
            Request::SaveMacros(macros) => Update::MacrosSaved(macros),
            Request::StopCalibration => Update::CalibrationStopped,
            Request::StopTravelTest => Update::TravelStopped,
            Request::SaveProfile(_)
            | Request::RestoreProfile { .. }
            | Request::StartCalibration
            | Request::StartTravelTest => {
                Update::Error("This needs a real keyboard; the app is running in demo mode.".into())
            }
        };
        link.send(reply);
    }
}
