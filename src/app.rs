use std::collections::VecDeque;
use std::time::{Duration, Instant};

use egui::{Align, Layout, Margin, ScrollArea, Ui};
use lucide_icons::Icon;

use fizz::device::{Dir, Ident, PRODUCT_IDS};
use fizz::protocol::{self as p, Layer, LightConfig};

use crate::neu::{self, Accent, Gauge, Lift, Side, Tone, Type, radius, size, space};
use crate::actuation_page::ActuationPage;
use crate::backup::BackupSection;
use crate::advanced_page::AdvancedPage;
use crate::calibration_page::CalibrationPage;
use crate::key_test_page::KeyTestPage;
use crate::keyboard_view::{KeyFace, KeyState, keyboard_view};
use crate::keymap_page::{KeymapPage, Outcome};
use crate::light_preview::LightPreview;
use crate::macros_page::MacrosPage;
use crate::socd_page::SocdPage;
use crate::worker::{LogEntry, Request, Snapshot, Update, Worker};

const THEME_KEY: &str = "theme";
const LOG_LIMIT: usize = 500;
const NOTICE_FOR: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum ThemeChoice {
    System,
    Dark,
    Light,
}

impl ThemeChoice {
    fn preference(self) -> egui::ThemePreference {
        match self {
            ThemeChoice::System => egui::ThemePreference::System,
            ThemeChoice::Dark => egui::ThemePreference::Dark,
            ThemeChoice::Light => egui::ThemePreference::Light,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Keymap,
    Actuation,
    Calibration,
    KeyTest,
    Socd,
    Advanced,
    Macros,
    Lighting,
    Packets,
    Settings,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Overview => "Overview",
            Page::Keymap => "Key mapping",
            Page::Actuation => "Actuation",
            Page::Calibration => "Calibration",
            Page::KeyTest => "Key test",
            Page::Socd => "Snap tap",
            Page::Advanced => "Advanced keys",
            Page::Macros => "Macros",
            Page::Lighting => "Lighting",
            Page::Packets => "Packet log",
            Page::Settings => "Settings",
        }
    }

    fn icon(self) -> char {
        match self {
            Page::Overview => Icon::Info,
            Page::Keymap => Icon::Keyboard,
            Page::Actuation => Icon::Gauge,
            Page::Calibration => Icon::Crosshair,
            Page::KeyTest => Icon::Activity,
            Page::Socd => Icon::ArrowLeftRight,
            Page::Advanced => Icon::Layers,
            Page::Macros => Icon::ListVideo,
            Page::Lighting => Icon::Lightbulb,
            Page::Packets => Icon::Terminal,
            Page::Settings => Icon::Settings,
        }
        .unicode()
    }

    fn accent(self) -> Accent {
        match self {
            Page::Overview => Accent::Coral,
            Page::Keymap => Accent::Blue,
            Page::Actuation => Accent::Amber,
            Page::Calibration => Accent::Lime,
            Page::KeyTest => Accent::Cyan,
            Page::Socd => Accent::Magenta,
            Page::Advanced => Accent::Violet,
            Page::Macros => Accent::Coral,
            Page::Lighting => Accent::Magenta,
            Page::Packets => Accent::Blue,
            Page::Settings => Accent::Violet,
        }
    }
}

enum Notice {
    Success(String),
    Error(String),
}

pub struct FizzApp {
    worker: Worker,
    page: Page,
    theme: ThemeChoice,
    device: Option<Ident>,
    snapshot: Option<Snapshot>,
    /// Lighting being edited; `None` until the keyboard has been read.
    light_edit: Option<LightConfig>,
    light_preview: LightPreview,
    keymap: KeymapPage,
    actuation: ActuationPage,
    socd: SocdPage,
    advanced: AdvancedPage,
    macros: MacrosPage,
    backup: BackupSection,
    calibration: CalibrationPage,
    key_test: KeyTestPage,
    applying: bool,
    /// Per-key colours being edited (Custom effect); `None` until read.
    colour_edit: Option<Vec<[u8; 3]>>,
    /// Colour that clicking a key paints with.
    brush: [u8; 3],
    saving_colours: bool,
    /// Polling rate being set, while waiting for the keyboard to confirm.
    setting_poll_rate: Option<u32>,
    notice: Option<(Notice, Instant)>,
    log: VecDeque<LogEntry>,
    started: Instant,
}

impl FizzApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let theme = cc
            .storage
            .and_then(|s| eframe::get_value(s, THEME_KEY))
            .unwrap_or(ThemeChoice::Dark);
        cc.egui_ctx.set_theme(theme.preference());

        // Developer overrides for screenshots; not persisted.
        let env = |k: &str| std::env::var(k).unwrap_or_default().to_lowercase();
        match env("FIZZ_THEME").as_str() {
            "dark" => cc.egui_ctx.set_theme(egui::ThemePreference::Dark),
            "light" => cc.egui_ctx.set_theme(egui::ThemePreference::Light),
            _ => {}
        }
        let page = match env("FIZZ_PAGE").as_str() {
            "keys" => Page::Keymap,
            "actuation" => Page::Actuation,
            "calibration" => Page::Calibration,
            "keytest" => Page::KeyTest,
            "socd" => Page::Socd,
            "advanced" => Page::Advanced,
            "macros" => Page::Macros,
            "lighting" => Page::Lighting,
            "packets" => Page::Packets,
            "settings" => Page::Settings,
            _ => Page::Overview,
        };
        let mut keymap = KeymapPage::default();
        let mut actuation = ActuationPage::default();
        if let Ok(slot) = env("FIZZ_KEY").parse() {
            keymap.select(slot);
            actuation.select(slot);
        }
        if env("FIZZ_LAYER") == "fn" {
            keymap.set_layer(Layer::Fn);
        }

        Self {
            worker: Worker::spawn(cc.egui_ctx.clone()),
            page,
            theme,
            device: None,
            snapshot: None,
            light_edit: None,
            light_preview: LightPreview::new(),
            keymap,
            actuation,
            socd: SocdPage::default(),
            advanced: AdvancedPage::default(),
            macros: MacrosPage::default(),
            backup: BackupSection::new(),
            calibration: CalibrationPage::new(),
            key_test: KeyTestPage::new(),
            applying: false,
            colour_edit: None,
            brush: [0xFF, 0xFF, 0xFF],
            saving_colours: false,
            setting_poll_rate: None,
            notice: None,
            log: VecDeque::new(),
            started: Instant::now(),
        }
    }

    fn handle_updates(&mut self) {
        while let Ok(update) = self.worker.rx.try_recv() {
            match update {
                Update::Connected(ident) => {
                    self.device = Some(ident);
                    self.snapshot = None;
                }
                Update::Disconnected => {
                    self.device = None;
                    self.snapshot = None;
                    self.light_edit = None;
                    self.applying = false;
                    self.colour_edit = None;
                    self.saving_colours = false;
                    self.keymap.reset();
                    self.actuation.reset();
                    self.socd.reset();
                    self.advanced.reset();
                    self.macros.reset();
                    self.backup.on_error();
                    self.calibration.reset();
                    self.key_test.reset();
                }
                Update::Snapshot(snapshot) => {
                    let device_light = self.snapshot.as_ref().and_then(|s| s.light);
                    // Keep unsaved edits; otherwise follow the keyboard.
                    if self.light_edit.is_none() || self.light_edit == device_light {
                        self.light_edit = snapshot.light;
                        // Developer override for screenshots: "custom" or a mode number.
                        if let Ok(effect) = std::env::var("FIZZ_EFFECT")
                            && let Some(edit) = self.light_edit.as_mut()
                        {
                            edit.mode = effect.parse().unwrap_or(p::CUSTOM_LIGHT_MODE);
                        }
                    }
                    let device_colours = self.snapshot.as_ref().and_then(|s| s.colours.clone());
                    if self.colour_edit.is_none() || self.colour_edit == device_colours {
                        self.colour_edit = snapshot.colours.clone();
                    }
                    self.keymap.on_snapshot(&snapshot);
                    self.actuation.on_snapshot(&snapshot);
                    self.socd.on_snapshot(&snapshot);
                    self.advanced.on_snapshot(&snapshot);
                    self.macros.on_snapshot(&snapshot);
                    self.keymap.set_macros(self.macros.defined());
                    self.snapshot = Some(*snapshot);
                }
                Update::LightApplied(stored) => {
                    if let Some(s) = self.snapshot.as_mut() {
                        s.light = Some(stored);
                    }
                    self.light_edit = Some(stored);
                    self.applying = false;
                    self.notify(Notice::Success("Lighting applied.".into()));
                }
                Update::KeymapSaved(layer, stored) => {
                    if let Some(s) = self.snapshot.as_mut() {
                        match layer {
                            Layer::Default => s.keymap_default = Some(stored.clone()),
                            Layer::Fn => s.keymap_fn = Some(stored.clone()),
                        }
                    }
                    if layer == Layer::Default {
                        self.advanced.on_keymap_saved(stored.clone());
                    }
                    if let Outcome::Saved = self.keymap.on_saved(layer, stored) {
                        self.notify(Notice::Success("Key map saved to the keyboard.".into()));
                    }
                }
                Update::AdvancedSaved(stored) => {
                    if let Some(s) = self.snapshot.as_mut() {
                        s.advanced = Some(stored.clone());
                    }
                    self.advanced.on_saved(stored);
                    self.notify(Notice::Success("Advanced keys saved to the keyboard.".into()));
                }
                Update::TriggersSaved(stored) => {
                    if let Some(s) = self.snapshot.as_mut()
                        && let Some(all) = s.triggers.as_mut()
                    {
                        for (slot, t) in &stored {
                            all[*slot] = *t;
                        }
                    }
                    self.actuation.on_saved(stored);
                    self.notify(Notice::Success("Actuation saved to the keyboard.".into()));
                }
                Update::ColoursSaved(_layer, stored) => {
                    if let Some(s) = self.snapshot.as_mut() {
                        s.colours = Some(stored.clone());
                    }
                    self.colour_edit = Some(stored);
                    self.saving_colours = false;
                    if !self.applying {
                        self.notify(Notice::Success("Key colours saved to the keyboard.".into()));
                    }
                }
                Update::SocdPairsSaved(stored) => {
                    if let Some(s) = self.snapshot.as_mut() {
                        s.socd_pairs = Some(stored.clone());
                    }
                    self.socd.on_pairs_saved(stored);
                    self.notify(Notice::Success("SOCD pairs saved to the keyboard.".into()));
                }
                Update::MacrosSaved(stored) => {
                    if let Some(s) = self.snapshot.as_mut() {
                        s.macros = Some(stored.clone());
                    }
                    self.macros.on_saved(stored);
                    self.keymap.set_macros(self.macros.defined());
                    self.notify(Notice::Success("Macros saved to the keyboard.".into()));
                }
                Update::SocdPowerSet(power) => {
                    if let Some(s) = self.snapshot.as_mut()
                        && power.is_some()
                    {
                        s.socd_power = power;
                    }
                    self.socd.on_power_set(power);
                    if let Some(power) = power {
                        self.notify(Notice::Success(format!(
                            "SOCD turned {}.",
                            if power.on { "on" } else { "off" }
                        )));
                    }
                }
                Update::CalibrationStarted(log) => self.calibration.on_started(log),
                Update::Calibration(event) => self.calibration.on_event(event),
                Update::CalibrationStopped => {
                    if let Some(message) = self.calibration.on_stopped() {
                        self.notify(Notice::Success(message));
                    }
                }
                Update::TravelStarted { config, triggers } => self.key_test.on_started(config, triggers),
                Update::Travel(batch) => self.key_test.on_travel(batch),
                Update::TravelStopped => self.key_test.on_stopped(),
                Update::ProfileSaved(result) => match self.backup.on_saved(result) {
                    Ok(message) => self.notify(Notice::Success(message)),
                    Err(message) => self.notify(Notice::Error(message)),
                },
                Update::ProfileRestored(result) => match self.backup.on_restored(result) {
                    Ok(message) => self.notify(Notice::Success(message)),
                    Err(message) => self.notify(Notice::Error(message)),
                },
                Update::PollRateSet(stored) => {
                    if let Some(s) = self.snapshot.as_mut() {
                        s.poll_rate_hz = stored;
                    }
                    if let (Some(wanted), Some(got)) = (self.setting_poll_rate, stored)
                        && wanted == got
                    {
                        self.notify(Notice::Success(format!("Polling rate set to {got} Hz.")));
                    }
                    self.setting_poll_rate = None;
                }
                Update::Error(message) => {
                    self.backup.on_error();
                    self.calibration.on_error();
                    self.key_test.on_error();
                    self.setting_poll_rate = None;
                    self.saving_colours = false;
                    self.applying = false;
                    self.keymap.on_error();
                    self.actuation.on_error();
                    self.socd.on_error();
                    self.advanced.on_error();
                    self.macros.on_error();
                    self.notify(Notice::Error(message));
                }
                Update::Packet(entry) => {
                    if self.log.len() == LOG_LIMIT {
                        self.log.pop_front();
                    }
                    self.log.push_back(entry);
                }
            }
        }
    }

    fn notify(&mut self, notice: Notice) {
        self.notice = Some((notice, Instant::now()));
    }

    fn refresh(&mut self) {
        let _ = self.worker.tx.send(Request::Refresh);
    }

    // -----------------------------------------------------------------------
    // Shell
    // -----------------------------------------------------------------------

    /// A raised slab holding the app's name and the pages.
    fn sidebar(&mut self, ui: &mut Ui) {
        let slab = ui.max_rect();
        ui.painter()
            .add(neu::raised(ui, slab, radius::CARD, Lift::Card, false));
        egui::Frame::new()
            .inner_margin(Margin::same(space::S4 as i8))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = space::S2;
                neu::brand(ui, Icon::Keyboard.unicode(), "Fizz control");
                ui.add_space(space::S3);
                for page in [
                    Page::Overview,
                    Page::Keymap,
                    Page::Actuation,
                    Page::Calibration,
                    Page::KeyTest,
                    Page::Socd,
                    Page::Advanced,
                    Page::Macros,
                    Page::Lighting,
                    Page::Packets,
                ] {
                    self.nav(ui, page);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    self.nav(ui, Page::Settings);
                });
            });
    }

    fn nav(&mut self, ui: &mut Ui, page: Page) {
        if neu::nav_row_accent(ui, page.icon(), page.title(), self.page == page, page.accent())
            .clicked()
        {
            self.page = page;
        }
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.label(neu::text(self.page.title(), Type::Title).color(neu::palette(ui).text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = space::S5;
                if self.device.is_some()
                    && neu::round_button(ui, Icon::RefreshCw.unicode(), "Read keyboard again")
                        .clicked()
                {
                    self.refresh();
                }
                match &self.device {
                    Some(_) => neu::badge(ui, "Connected", Tone::Success),
                    None => neu::badge(ui, "Not connected", Tone::Neutral),
                };
            });
        });
    }

    fn notice(&mut self, ui: &mut Ui) {
        let Some((notice, at)) = &self.notice else {
            return;
        };
        let expired = matches!(notice, Notice::Success(_)) && at.elapsed() > NOTICE_FOR;
        if expired {
            self.notice = None;
            return;
        }
        match notice {
            Notice::Success(m) => {
                neu::banner(ui, Tone::Success, Icon::CircleCheck.unicode(), m);
                ui.ctx().request_repaint_after(NOTICE_FOR);
            }
            Notice::Error(m) => {
                neu::banner(ui, Tone::Danger, Icon::CircleAlert.unicode(), m);
            }
        }
        ui.add_space(space::S4);
    }

    // -----------------------------------------------------------------------
    // Pages
    // -----------------------------------------------------------------------

    /// Shared "not connected" / "reading" states. Returns the snapshot when
    /// the page can draw its content.
    fn connected_or_placeholder(&self, ui: &mut Ui) -> Option<Snapshot> {
        if self.device.is_none() {
            ui.add_space(space::S8);
            neu::empty_state(
                ui,
                Icon::Unplug.unicode(),
                "No keyboard connected",
                "Plug in the Fizz Magnetic Plus with its USB cable. It's detected automatically.",
                None,
            );
            return None;
        }
        match &self.snapshot {
            Some(s) => Some(s.clone()),
            None => {
                ui.add_space(space::S8);
                ui.vertical_centered(|ui| {
                    neu::spinner(ui);
                    ui.label(
                        neu::text("Reading keyboard", Type::Body)
                            .color(neu::palette(ui).text_secondary),
                    );
                });
                None
            }
        }
    }

    fn page_contents(&mut self, ui: &mut Ui, page: Page) {
        match page {
            Page::Overview => return self.overview(ui),
            Page::Lighting => return self.lighting(ui),
            Page::Settings => return self.settings(ui),
            Page::Packets => return self.packets(ui),
            _ => {}
        }
        if self.connected_or_placeholder(ui).is_none() {
            return;
        }
        let tx = &self.worker.tx;
        match page {
            Page::Keymap => self.keymap.show(ui, tx),
            Page::Actuation => self.actuation.show(ui, tx),
            Page::Calibration => self.calibration.show(ui, tx),
            Page::KeyTest => self.key_test.show(ui, tx),
            Page::Socd => self.socd.show(ui, tx),
            Page::Advanced => self.advanced.show(ui, tx),
            Page::Macros => self.macros.show(ui, tx),
            Page::Overview | Page::Lighting | Page::Settings | Page::Packets => {}
        }
    }

    fn overview(&mut self, ui: &mut Ui) {
        let Some(snap) = self.connected_or_placeholder(ui) else {
            return;
        };
        let ident = self.device.clone().unwrap_or_else(|| Ident {
            vendor_id: 0,
            product_id: 0,
            product_name: String::new(),
            manufacturer: String::new(),
            path: String::new(),
        });
        neu::columns(ui, size::OVERVIEW_GAUGE, |ui, side| match side {
            Side::Left => neu::card(ui, |ui| {
                ui.set_min_height(size::OVERVIEW_HEIGHT);
                self.poll_rate(ui, &snap);
            }),
            Side::Right => neu::card(ui, |ui| {
                ui.set_min_height(size::OVERVIEW_HEIGHT);
                device_details(ui, &snap, &ident);
            }),
        });

        if let Some(status) = &snap.status {
            ui.add_space(space::S6);
            neu::card(ui, |ui| {
                neu::setting_row(ui, "Supported features", None, |ui| {
                    for feature in status.support.features().into_iter().rev() {
                        neu::badge(ui, feature, Tone::Neutral);
                    }
                });
            });
        }
    }

    /// The polling rate: a gauge, and the choices if the keyboard has them.
    fn poll_rate(&mut self, ui: &mut Ui, snap: &Snapshot) {
        let muted = neu::palette(ui).text_muted;
        let shown = self.setting_poll_rate.or(snap.poll_rate_hz);
        neu::heading(ui, "Polling rate");
        ui.add_space(space::S4);
        ui.vertical_centered(|ui| {
            let big = match shown {
                Some(hz) if hz % 1000 == 0 => format!("{}", hz / 1000),
                Some(hz) => format!("{:.1}", hz as f32 / 1000.0),
                None => "?".to_owned(),
            };
            neu::gauge(
                ui,
                size::GAUGE,
                &Gauge {
                    value: shown.unwrap_or(0) as f32 / 8000.0,
                    big: &big,
                    unit: "kHz",
                    marker: None,
                    accent: Accent::Cyan,
                },
            );
            ui.add_space(space::S3);
            let supported = snap.status.as_ref().is_some_and(|s| s.support.poll_rate);
            if let Some(current) = snap.poll_rate_hz.filter(|_| supported) {
                let mut choice = self.setting_poll_rate.unwrap_or(current);
                let options = [(1000, "1 kHz"), (2000, "2 kHz"), (4000, "4 kHz"), (8000, "8 kHz")];
                let busy = self.setting_poll_rate.is_some();
                ui.add_enabled_ui(!busy, |ui| {
                    if neu::segmented(ui, &mut choice, &options) {
                        self.setting_poll_rate = Some(choice);
                        let _ = self.worker.tx.send(Request::SetPollRate(choice));
                    }
                });
                ui.add_space(space::S2);
            }
            ui.label(
                neu::text(
                    "How often the keyboard reports to the PC. Higher is faster but uses a little more CPU.",
                    Type::Small,
                )
                .color(muted),
            );
        });
    }

    fn lighting(&mut self, ui: &mut Ui) {
        let Some(snap) = self.connected_or_placeholder(ui) else {
            return;
        };
        let (Some(device_light), Some(mut edit)) = (snap.light, self.light_edit) else {
            neu::empty_state(
                ui,
                Icon::CircleAlert.unicode(),
                "Couldn't read the lighting",
                "The keyboard didn't answer the lighting request. Read it again to retry.",
                Some("Read again"),
            )
            .then(|| self.refresh());
            return;
        };
        let (mut modes, max_brightness, max_speed) = match &snap.modes {
            Some(m) => (m.modes.clone(), m.max_brightness, m.max_speed),
            None => (vec![edit.mode], 4, 4),
        };
        // The keyboard's mode list leaves out Custom; the vendor app adds it
        // when the keyboard reports per-key RGB support.
        let custom_supported = snap.status.as_ref().is_some_and(|s| s.support.custom_light)
            && snap.colours.is_some();
        if custom_supported && !modes.contains(&p::CUSTOM_LIGHT_MODE) {
            modes.push(p::CUSTOM_LIGHT_MODE);
        }
        let p = neu::palette(ui);
        let busy = self.applying || self.saving_colours;
        let colours_changed = self.colour_edit.is_some() && self.colour_edit != snap.colours;

        let custom = edit.mode == p::CUSTOM_LIGHT_MODE;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            neu::heading(ui, "Key lighting");
            if edit != device_light || colours_changed {
                neu::badge(ui, "Unsaved changes", Tone::Accent);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if busy {
                    neu::spinner(ui);
                    ui.label(neu::text("Applying", Type::Body).color(p.text_secondary));
                    return;
                }
                if neu::primary_button(ui, "Apply lighting").clicked() {
                    self.apply_lighting(&snap, edit, edit != device_light, colours_changed);
                }
                if neu::button_if(ui, edit != device_light || colours_changed, "Discard changes")
                    .clicked()
                {
                    edit = device_light;
                    self.colour_edit = snap.colours.clone();
                }
            });
        });
        ui.add_space(space::S4);

        // The drawing stays in view while the settings below it scroll.
        let height = (ui.available_height() * size::PREVIEW_SHARE).min(size::PREVIEW_MAX);
        let hint = if custom {
            ui.add_enabled_ui(!busy, |ui| self.key_colours(ui, &snap, height));
            "Click a key to paint it. Ctrl-click a key to pick up its colour. Black keys are off."
        } else if fizz::effects::has_preview(edit.mode) {
            self.light_preview.show(ui, &edit, max_brightness, height);
            if fizz::effects::needs_presses(edit.mode) {
                "This effect reacts to typing. Click keys or type to try it."
            } else {
                "A preview of your settings. The keyboard itself may look slightly different."
            }
        } else {
            "There is no preview for this effect."
        };
        ui.add_space(space::S2);
        ui.label(neu::text(hint, Type::Small).color(p.text_muted));
        ui.add_space(space::S2);

        neu::scroll(ui, "lighting-settings", |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                neu::card(ui, |ui| {
                    neu::setting_row(ui, "Effect", None, |ui| {
                        neu::picker(ui, "effect", p::mode_name(edit.mode), |ui| {
                            for mode in &modes {
                                ui.selectable_value(&mut edit.mode, *mode, p::mode_name(*mode));
                            }
                        });
                    });
                    if custom {
                        neu::divider(ui);
                        self.brush_row(ui);
                    }
                    neu::divider(ui);
                    neu::setting_row(ui, "Brightness", None, |ui| {
                        neu::slider_accent(
                            ui,
                            &mut edit.brightness,
                            0..=max_brightness,
                            1.0,
                            0,
                            "",
                            Accent::Amber,
                        );
                    });
                    if !custom {
                        effect_settings(ui, &mut edit, max_speed);
                    }
                });
            });
        });
        self.light_edit = Some(edit);
    }

    fn apply_lighting(
        &mut self,
        snap: &Snapshot,
        edit: LightConfig,
        light_changed: bool,
        colours_changed: bool,
    ) {
        if !light_changed && !colours_changed {
            self.notify(Notice::Success(
                "The keyboard already has these settings.".into(),
            ));
            return;
        }
        // Colours first. Writing colours switches the keyboard to the Custom
        // effect with that effect's own stored brightness, so the lighting
        // settings must always follow a colour write.
        let mut sent_colours = false;
        if colours_changed
            && let (Some(layer), Some(colours)) = (snap.colour_layer, self.colour_edit.clone())
        {
            self.saving_colours = true;
            sent_colours = true;
            let _ = self.worker.tx.send(Request::SaveColours(layer, colours));
        }
        if light_changed || sent_colours {
            self.applying = true;
            let _ = self.worker.tx.send(Request::ApplyLight(edit));
        }
    }

    /// The Custom effect's brush.
    fn brush_row(&mut self, ui: &mut Ui) {
        let Some(colours) = self.colour_edit.as_mut() else {
            return;
        };
        neu::setting_row(ui, "Brush", Some("The colour that clicking a key paints."), |ui| {
            if neu::ghost_button(ui, "Clear all keys").clicked() {
                colours.fill([0, 0, 0]);
            }
            if neu::ghost_button(ui, "Fill all keys").clicked() {
                for key in fizz::keymap::LAYOUT {
                    colours[key.slot] = self.brush;
                }
            }
            ui.label(neu::value_text(ui, hex_color(self.brush), true));
            neu::colour_button(ui, &mut self.brush);
        });
    }

    /// The Custom effect's per-key colours, painted on the keyboard drawing.
    fn key_colours(&mut self, ui: &mut Ui, snap: &Snapshot, height: f32) {
        let p = neu::palette(ui);
        let Some(colours) = self.colour_edit.as_mut() else {
            return;
        };
        let stored = snap.colours.as_ref();
        let clicked = keyboard_view(
            ui,
            "colours",
            height,
            |_| false,
            |key| {
                let c = colours[key.slot];
                KeyFace {
                    top: String::new(),
                    main: key.label.to_owned(),
                    main_color: p.text,
                    unsaved: stored.is_some_and(|s| s[key.slot] != c),
                    light: Some(c.map(|v| f32::from(v) / 255.0)),
                    state: KeyState::Rest,
                    tooltip: format!("{}: {}", key.label, hex_color(c)),
                }
            },
        );
        if let Some(click) = clicked {
            if click.extend {
                self.brush = colours[click.slot];
            } else {
                colours[click.slot] = self.brush;
            }
        }
    }

    fn packets(&mut self, ui: &mut Ui) {
        let p = neu::palette(ui);
        ui.horizontal(|ui| {
            ui.label(
                neu::text(
                    "Every configuration packet sent to and from the keyboard. Heartbeats are hidden.",
                    Type::Small,
                )
                .color(p.text_muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if neu::ghost_button(ui, "Clear log").clicked() {
                    self.log.clear();
                }
            });
        });
        ui.add_space(space::S3);
        if self.log.is_empty() {
            ui.add_space(space::S8);
            neu::empty_state(
                ui,
                Icon::Terminal.unicode(),
                "No packets yet",
                "Packets appear here as the app talks to the keyboard.",
                None,
            );
            return;
        }
        neu::well(ui, |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = space::S2;
                    for entry in &self.log {
                        let secs = entry.at.duration_since(self.started).as_secs_f32();
                        ui.horizontal(|ui| {
                            ui.label(
                                neu::text(format!("{secs:>8.3}"), Type::Mono)
                                    .color(p.text_muted),
                            );
                            match entry.dir {
                                Dir::Out => neu::badge(ui, "Sent", Tone::Accent),
                                Dir::In => neu::badge(ui, "Received", Tone::Neutral),
                            };
                            ui.add(
                                egui::Label::new(neu::text(
                                    trimmed_hex(&entry.packet),
                                    Type::Mono,
                                ))
                                .wrap(),
                            );
                        });
                    }
                });
        });
    }

    fn settings(&mut self, ui: &mut Ui) {
        section_heading(ui, "Appearance");
        neu::card(ui, |ui| {
            let mut theme = self.theme;
            neu::setting_row(ui, "Theme", Some("System follows your OS setting."), |ui| {
                neu::segmented(
                    ui,
                    &mut theme,
                    &[
                        (ThemeChoice::System, "System"),
                        (ThemeChoice::Dark, "Dark"),
                        (ThemeChoice::Light, "Light"),
                    ],
                );
            });
            if theme != self.theme {
                self.theme = theme;
                ui.ctx().set_theme(theme.preference());
            }
        });

        ui.add_space(space::S6);
        let connected = self.device.is_some();
        let product = self
            .snapshot
            .as_ref()
            .and_then(|s| s.product.as_ref())
            .and_then(|p| p.product())
            .map(str::to_owned);
        self.backup.show(ui, &self.worker.tx, connected, product.as_deref());

        ui.add_space(space::S6);
        section_heading(ui, "About");
        neu::card(ui, |ui| {
            neu::setting_row(ui, "Version", None, |ui| {
                ui.label(neu::value_text(ui, env!("CARGO_PKG_VERSION"), true));
            });
        });
    }
}

impl eframe::App for FizzApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.handle_updates();
        // A macro recording belongs to the Macros page: end it if we leave.
        if self.page != Page::Macros {
            self.macros.stop_recording();
        }
        if self.page != Page::Settings {
            self.backup.invalidate();
        }
        // Never leave the keyboard calibrating once the page is closed.
        if self.page != Page::Calibration {
            self.calibration.leave(&self.worker.tx);
        }
        if self.page != Page::KeyTest {
            self.key_test.leave(&self.worker.tx);
        }
        let edge = space::S5 as i8;
        let pad = size::PAGE_PAD as i8;
        egui::Panel::left("sidebar")
            .exact_size(size::SIDEBAR)
            .resizable(false)
            .show_separator_line(false)
            .frame(neu::shell_frame(
                ui,
                Margin { left: edge, right: space::S3 as i8, top: edge, bottom: edge + space::S2 as i8 },
            ))
            .show(ui, |ui| self.sidebar(ui));
        egui::Panel::top("toolbar")
            .exact_size(size::TOOLBAR)
            .show_separator_line(false)
            .frame(neu::shell_frame(ui, Margin::symmetric(pad, 0)))
            .show(ui, |ui| self.toolbar(ui));
        egui::CentralPanel::default()
            .frame(neu::shell_frame(ui, Margin::symmetric(pad, 0)))
            .show(ui, |ui| {
                // `set_max_width` sets the width outright, so cap it ourselves.
                ui.set_max_width(ui.available_width().min(size::CONTENT_MAX));
                self.notice(ui);
                let page = self.page;
                if matches!(page, Page::Packets | Page::Keymap | Page::Lighting) {
                    // These fill the window and scroll a part of their own.
                    ui.add_space(space::S4);
                    self.page_contents(ui, page);
                    return;
                }
                neu::scroll(ui, page.title(), |ui| self.page_contents(ui, page));
            });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, THEME_KEY, &self.theme);
    }
}

fn section_heading(ui: &mut Ui, title: &str) {
    neu::heading(ui, title);
    ui.add_space(space::S3);
}

/// The settings that shape an effect: speed, colours and direction.
fn effect_settings(ui: &mut Ui, edit: &mut LightConfig, max_speed: u8) {
    neu::divider(ui);
    neu::setting_row(ui, "Speed", Some("For animated effects."), |ui| {
        neu::slider_accent(ui, &mut edit.speed, 0..=max_speed, 1.0, 0, "", Accent::Coral);
    });
    neu::divider(ui);
    neu::setting_row(
        ui,
        "Rainbow colours",
        Some("Cycle through all colours instead of using the colour below."),
        |ui| {
            neu::toggle_accent(ui, &mut edit.full_color, "Rainbow colours", Accent::Magenta);
        },
    );
    neu::divider(ui);
    neu::setting_row(ui, "Colour", None, |ui| {
        neu::colour_button(ui, &mut edit.foreground);
        ui.label(neu::value_text(ui, hex_color(edit.foreground), true));
    });
    neu::divider(ui);
    neu::setting_row(
        ui,
        "Background colour",
        Some("Used by effects that light keys over a base colour."),
        |ui| {
            neu::colour_button(ui, &mut edit.background);
            ui.label(neu::value_text(ui, hex_color(edit.background), true));
        },
    );
    neu::divider(ui);
    neu::setting_row(ui, "Direction", Some("For moving effects."), |ui| {
        neu::picker(ui, "direction", p::direction_name(edit.direction), |ui| {
            for d in 0..6 {
                ui.selectable_value(&mut edit.direction, d, p::direction_name(d));
            }
        });
    });
}

/// Name, firmware and identifiers of the connected keyboard.
fn device_details(ui: &mut Ui, snap: &Snapshot, ident: &Ident) {
    let unknown = || "Unknown".to_owned();
    let product = snap.product.as_ref();
    let name = if ident.product_name.is_empty() {
        "Unknown keyboard".to_owned()
    } else {
        ident.product_name.clone()
    };
    neu::heading(ui, &name);
    ui.add_space(space::S3);

    let firmware = product.and_then(|p| p.firmware()).unwrap_or_else(unknown);
    let built = product
        .and_then(|p| p.build_date.as_ref())
        .map(|d| format!("Built {d}"));
    neu::setting_row(ui, "Firmware", built.as_deref(), |ui| {
        ui.label(neu::value_text(ui, firmware, true));
    });
    neu::divider(ui);
    let code = product
        .and_then(|p| p.product())
        .map(str::to_owned)
        .unwrap_or_else(unknown);
    neu::setting_row(ui, "Product code", None, |ui| {
        ui.label(neu::value_text(ui, code, true));
    });
    neu::divider(ui);
    let serial = snap.serial.clone().unwrap_or_else(unknown);
    neu::setting_row(ui, "Serial number", None, |ui| {
        ui.label(neu::value_text(ui, serial, true));
    });
    neu::divider(ui);
    let usb = format!("{:04X}:{:04X}", ident.vendor_id, ident.product_id);
    let mode = if ident.product_id == PRODUCT_IDS[0] {
        "Wired USB, keyboard mode"
    } else {
        "Wired USB, gamepad mode"
    };
    neu::setting_row(ui, "Connection", Some(mode), |ui| {
        ui.label(neu::value_text(ui, usb, true));
    });
    neu::divider(ui);
    let calibrated = snap.status.as_ref().map(|s| s.support.calibrated);
    neu::setting_row(ui, "Switch calibration", None, |ui| {
        match calibrated {
            Some(true) => neu::badge(ui, "Calibrated", Tone::Success),
            Some(false) => neu::badge(ui, "Not calibrated", Tone::Warning),
            None => neu::badge(ui, "Unknown", Tone::Neutral),
        };
    });
}

fn hex_color(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Hex of a packet without its trailing zero padding.
fn trimmed_hex(packet: &p::Packet) -> String {
    let end = packet.iter().rposition(|b| *b != 0).map_or(1, |i| i + 1);
    let mut s = p::hex(&packet[..end]);
    if end < packet.len() {
        s.push_str(" …");
    }
    s
}
