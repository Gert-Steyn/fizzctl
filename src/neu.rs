//! The app's design system: colourful neumorphism ("soft UI") for egui / eframe.
//!
//! Every surface is the same charcoal (or cool off-white in light mode) as the
//! window. Depth comes only from soft shadows: things you press or that hold
//! content are *raised*, things that contain or track something are *inset*.
//! Vibrant, glowing multi-colour gradients (`Accent`) highlight primary actions,
//! active states, status chips, toggles, sliders, gauges and live data.
//!
//! egui has no gradient fills or inner shadows, so they are small vertex-coloured
//! meshes built here. Screen code uses the palette, accents, constants and
//! helpers from this module and never hard-codes a colour, size, radius or
//! spacing value.
//!
//! Call [`install`] once at startup.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

use egui::epaint::{Mesh, RectShape, Vertex, WHITE_UV};
use egui::{
    Align, Align2, Color32, Context, CornerRadius, CursorIcon, FontData, FontDefinitions,
    FontFamily, FontId, Frame, Galley, Layout, Margin, Pos2, Rect, Response, RichText,
    Sense, Shadow, Shape, Stroke, Style, TextStyle, Theme, Ui, UiBuilder, Vec2, WidgetInfo, pos2,
    vec2,
};

// ---------------------------------------------------------------------------
// Colour
// ---------------------------------------------------------------------------

/// Colour roles. Use these by role; never write a hex value in screen code.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// The one material: window, cards, buttons and wells all sit on it.
    pub bg: Color32,
    /// Lighter top and darker bottom of a raised surface.
    pub surface_top: Color32,
    pub surface_btm: Color32,
    /// Top of an inset well (it fades to `bg`).
    pub well: Color32,
    pub shadow_dark: Color32,
    pub shadow_deep: Color32,
    /// Faint light caught by lower edges, and by the top edge of raised things.
    pub hilite: Color32,
    pub hilite_edge: Color32,
    /// Dark side of an inner shadow.
    pub inner_shadow: Color32,
    /// Dashed rule between rows.
    pub rule: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub text_disabled: Color32,
    /// Flat sky-blue accent, only for small text and focus rings. Fills use [`Accent`].
    pub accent: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub knob_light: Color32,
    pub knob_dark: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

/// Colourful glowing accent gradients used across buttons, nav discs, chips,
/// toggles, sliders, gauges and banners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    Cyan,
    Blue,
    Lime,
    Amber,
    Coral,
    Violet,
    Magenta,
}

impl Accent {
    /// Two-stop gradient from start (top-right / left) to end (bottom-left / right).
    pub const fn stops(self) -> (Color32, Color32) {
        match self {
            Self::Cyan => (hex(0x00F0D8), hex(0x00B8FF)),
            Self::Blue => (hex(0x2EB2FF), hex(0x2C62FF)),
            Self::Lime => (hex(0x88F53B), hex(0x1ED878)),
            Self::Amber => (hex(0xFFD21A), hex(0xFF7E00)),
            Self::Coral => (hex(0xFF5E7E), hex(0xEE1F4B)),
            Self::Violet => (hex(0xA05BFF), hex(0x4E5DFF)),
            Self::Magenta => (hex(0xFF3AD4), hex(0xB345FF)),
        }
    }

    /// Soft coloured bloom behind a glowing surface.
    pub const fn glow(self) -> Color32 {
        match self {
            Self::Cyan => hex(0x00D8F0),
            Self::Blue => hex(0x288CFF),
            Self::Lime => hex(0x4CE860),
            Self::Amber => hex(0xFFA200),
            Self::Coral => hex(0xFF3860),
            Self::Violet => hex(0x7E57FF),
            Self::Magenta => hex(0xE83CE8),
        }
    }

    /// Readable ink for text or icons drawn directly on top of this gradient.
    pub const fn on_fill(self) -> Color32 {
        match self {
            Self::Cyan | Self::Lime | Self::Amber => hex(0x14181F),
            Self::Blue | Self::Coral | Self::Violet | Self::Magenta => hex(0xFFFFFF),
        }
    }

    /// Flat readable tint for text and outlines on neutral surfaces.
    pub const fn tint(self, dark: bool) -> Color32 {
        match (self, dark) {
            (Self::Cyan, true) => hex(0x2CE6FF),
            (Self::Blue, true) => hex(0x48B6FF),
            (Self::Lime, true) => hex(0x5AE874),
            (Self::Amber, true) => hex(0xFFB830),
            (Self::Coral, true) => hex(0xFF6B86),
            (Self::Violet, true) => hex(0xB288FF),
            (Self::Magenta, true) => hex(0xFF6EE0),
            (Self::Cyan, false) => hex(0x0082AD),
            (Self::Blue, false) => hex(0x0E6CD6),
            (Self::Lime, false) => hex(0x14803C),
            (Self::Amber, false) => hex(0xB35900),
            (Self::Coral, false) => hex(0xCC1E44),
            (Self::Violet, false) => hex(0x5D38D6),
            (Self::Magenta, false) => hex(0xB81FA8),
        }
    }

    /// Sample this accent's gradient at `t` in `0..=1`.
    pub fn at(self, t: f32) -> Color32 {
        let (a, b) = self.stops();
        mix(a, b, t)
    }

    /// Flat tint for whichever theme `ui` is currently drawn in.
    pub fn color(self, ui: &Ui) -> Color32 {
        self.tint(ui.visuals().dark_mode)
    }
}

impl Palette {
    pub const DARK: Self = Self {
        bg: hex(0x24272D),
        surface_top: hex(0x2B2F36),
        surface_btm: hex(0x23262C),
        well: hex(0x1D2026),
        shadow_dark: Color32::from_black_alpha(138),
        shadow_deep: Color32::from_black_alpha(86),
        hilite: white(12),
        hilite_edge: white(18),
        inner_shadow: Color32::from_black_alpha(135),
        rule: white(26),
        text: hex(0xF4F5F7),
        text_secondary: hex(0xB4B9C2),
        text_muted: hex(0x9AA1AB),
        text_disabled: hex(0x6E747F),
        accent: hex(0x38B6FF),
        success: hex(0x4EE878),
        warning: hex(0xFFB82E),
        danger: hex(0xFF5A78),
        knob_light: hex(0xF4F5F7),
        knob_dark: hex(0xA6AAB2),
    };

    /// Light theme: the same shapes with crisp cool-porcelain tokens.
    pub const LIGHT: Self = Self {
        bg: hex(0xE7EBF2),
        surface_top: hex(0xF1F4F9),
        surface_btm: hex(0xE0E5EE),
        well: hex(0xD7DDE7),
        shadow_dark: Color32::from_rgba_premultiplied(50, 60, 83, 110),
        shadow_deep: Color32::from_rgba_premultiplied(26, 31, 43, 55),
        hilite: white(180),
        hilite_edge: white(230),
        inner_shadow: Color32::from_rgba_premultiplied(50, 60, 83, 110),
        rule: Color32::from_black_alpha(34),
        text: hex(0x222630),
        text_secondary: hex(0x4B515E),
        text_muted: hex(0x596070),
        text_disabled: hex(0x8D94A3),
        accent: hex(0x0E76CC),
        success: hex(0x14803C),
        warning: hex(0xB35900),
        danger: hex(0xCC1E44),
        knob_light: hex(0xFFFFFF),
        knob_dark: hex(0xC5CBD6),
    };

    pub const fn of(theme: Theme) -> Self {
        match theme {
            Theme::Dark => Self::DARK,
            Theme::Light => Self::LIGHT,
        }
    }
}

/// The palette for whichever theme this `Ui` is currently drawn in.
pub fn palette(ui: &Ui) -> Palette {
    if ui.visuals().dark_mode {
        Palette::DARK
    } else {
        Palette::LIGHT
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// Position along the diagonal of `rect`: 0 top right, 1 bottom left.
fn diagonal(rect: Rect, p: Pos2) -> f32 {
    ((rect.right() - p.x) / rect.width().max(1.0) + (p.y - rect.top()) / rect.height().max(1.0))
        / 2.0
}

// ---------------------------------------------------------------------------
// Spacing, shape, size
// ---------------------------------------------------------------------------

/// The spacing scale. Nothing in between these values.
pub mod space {
    pub const S1: f32 = 2.0;
    pub const S2: f32 = 4.0;
    pub const S3: f32 = 8.0;
    pub const S4: f32 = 12.0;
    pub const S5: f32 = 18.0;
    pub const S6: f32 = 28.0;
    pub const S7: f32 = 36.0;
    pub const S8: f32 = 56.0;
}

pub mod radius {
    /// Keycaps and small chips.
    pub const KEY: f32 = 9.0;
    /// Buttons, pickers, banners.
    pub const CONTROL: f32 = 13.0;
    /// Cards and wells.
    pub const CARD: f32 = 24.0;
}

pub mod size {
    pub const CONTROL_SM: f32 = 28.0;
    pub const CONTROL: f32 = 36.0;
    pub const CONTROL_PAD_X: f32 = 18.0;
    pub const ROW: f32 = 40.0;
    pub const ICON: f32 = 16.0;
    pub const SIDEBAR: f32 = 244.0;
    pub const INSPECTOR: f32 = 250.0;
    pub const TOOLBAR: f32 = 76.0;
    /// Space around pages. Must leave room for card shadows.
    pub const PAGE_PAD: f32 = 28.0;
    pub const CARD_PAD: f32 = 22.0;
    pub const CONTENT_MAX: f32 = 1040.0;
    pub const DIALOG: f32 = 440.0;
    pub const SLIDER: f32 = 190.0;
    pub const GAUGE: f32 = 208.0;
    pub const OVERVIEW_GAUGE: f32 = 320.0;
    pub const OVERVIEW_HEIGHT: f32 = 344.0;
    /// The lighting preview: share of the page height, and its limit.
    pub const PREVIEW_SHARE: f32 = 0.45;
    pub const PREVIEW_MAX: f32 = 290.0;
    /// Side-by-side columns stack when the second would be narrower than this.
    pub const COLUMN_MIN: f32 = 280.0;
}

const ANIMATION: f32 = 0.14;

// ---------------------------------------------------------------------------
// Typography
// ---------------------------------------------------------------------------

const FAMILY_MEDIUM: &str = "neu-medium";
const FAMILY_SEMIBOLD: &str = "neu-semibold";
const FAMILY_BOLD: &str = "neu-bold";
const FAMILY_ICONS: &str = "lucide";

/// Font files to bundle. egui has no font-weight axis, so each weight is a
/// separate static font file.
pub struct Fonts {
    pub regular: &'static [u8],
    pub medium: &'static [u8],
    pub semibold: &'static [u8],
    pub bold: &'static [u8],
    pub mono: &'static [u8],
    pub icons: &'static [u8],
}

/// Type roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    /// Big readouts.
    Display,
    /// Page and dialog titles.
    Title,
    /// Section and card headings.
    Heading,
    Body,
    Label,
    Small,
    /// Small uppercase meta text; use [`caption`].
    Caption,
    /// Text printed on a keycap.
    Key,
    Mono,
}

impl Type {
    pub fn font(self) -> FontId {
        let medium = || FontFamily::Name(FAMILY_MEDIUM.into());
        let semibold = || FontFamily::Name(FAMILY_SEMIBOLD.into());
        match self {
            Self::Display => FontId::new(52.0, FontFamily::Name(FAMILY_BOLD.into())),
            Self::Title => FontId::new(24.0, semibold()),
            Self::Heading => FontId::new(16.0, semibold()),
            Self::Body => FontId::new(13.5, FontFamily::Proportional),
            Self::Label => FontId::new(13.5, medium()),
            Self::Small => FontId::new(12.5, FontFamily::Proportional),
            Self::Caption => FontId::new(11.0, semibold()),
            Self::Key => FontId::new(12.0, medium()),
            Self::Mono => FontId::new(12.5, FontFamily::Monospace),
        }
    }
}

fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY_ICONS.into()))
}

/// Text in a type role: `ui.label(neu::text("Projects", Type::Heading))`.
pub fn text(s: impl Into<String>, role: Type) -> RichText {
    RichText::new(s).font(role.font())
}

/// Small uppercase label with open letter spacing, muted.
pub fn caption(ui: &Ui, s: &str) -> RichText {
    text(s.to_uppercase(), Type::Caption)
        .extra_letter_spacing(0.8)
        .color(palette(ui).text_muted)
}

fn font_definitions(fonts: &Fonts) -> FontDefinitions {
    // Start from egui's defaults so they remain as fallbacks for glyphs the
    // bundled fonts lack.
    let mut defs = FontDefinitions::default();
    let fallback = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (name, bytes) in [
        ("ui-regular", fonts.regular),
        ("ui-medium", fonts.medium),
        ("ui-semibold", fonts.semibold),
        ("ui-bold", fonts.bold),
        ("ui-mono", fonts.mono),
        ("ui-icons", fonts.icons),
    ] {
        defs.font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }
    for (family, first) in [
        (FontFamily::Proportional, "ui-regular"),
        (FontFamily::Monospace, "ui-mono"),
    ] {
        defs.families
            .entry(family)
            .or_default()
            .insert(0, first.to_owned());
    }
    for (family, first) in [
        (FAMILY_MEDIUM, "ui-medium"),
        (FAMILY_SEMIBOLD, "ui-semibold"),
        (FAMILY_BOLD, "ui-bold"),
        (FAMILY_ICONS, "ui-icons"),
    ] {
        let mut list = vec![first.to_owned()];
        list.extend(fallback.iter().cloned());
        defs.families.insert(FontFamily::Name(family.into()), list);
    }
    defs
}

// ---------------------------------------------------------------------------
// Style
// ---------------------------------------------------------------------------

/// The egui `Style` for one theme: what stock widgets, menus and dialogs use.
fn style(theme: Theme) -> Style {
    let p = Palette::of(theme);
    let mut style = Style {
        text_styles: [
            (TextStyle::Small, Type::Small.font()),
            (TextStyle::Body, Type::Body.font()),
            (TextStyle::Button, Type::Label.font()),
            (TextStyle::Heading, Type::Title.font()),
            (TextStyle::Monospace, Type::Mono.font()),
        ]
        .into(),
        animation_time: ANIMATION,
        ..Style::default()
    };
    style.interaction.tooltip_delay = 0.5;

    let s = &mut style.spacing;
    s.item_spacing = Vec2::splat(space::S3);
    s.button_padding = vec2(space::S4, 7.0);
    s.interact_size = vec2(44.0, 32.0);
    s.window_margin = Margin::same(size::PAGE_PAD as i8);
    s.menu_margin = Margin::same(space::S3 as i8);
    s.combo_height = 320.0;
    s.tooltip_width = 320.0;
    s.scroll = egui::style::ScrollStyle::thin();
    s.scroll.bar_width = 8.0;

    let control = CornerRadius::same(radius::CONTROL as u8);
    let item = CornerRadius::same(radius::KEY as u8);
    let mut v = match theme {
        Theme::Dark => egui::Visuals::dark(),
        Theme::Light => egui::Visuals::light(),
    };
    v.weak_text_color = Some(p.text_muted);
    v.hyperlink_color = p.accent;
    v.faint_bg_color = p.surface_top;
    v.extreme_bg_color = p.well;
    v.code_bg_color = p.well;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;
    v.panel_fill = p.bg;
    v.window_fill = p.bg;
    v.window_stroke = Stroke::new(1.0, p.hilite_edge);
    v.window_corner_radius = CornerRadius::same(radius::CARD as u8);
    v.menu_corner_radius = control;
    let floating = Shadow {
        offset: [0, 18],
        blur: 40,
        spread: 0,
        color: p.shadow_dark,
    };
    v.window_shadow = floating;
    v.popup_shadow = floating;
    v.selection.bg_fill = Accent::Blue.glow();
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);

    let w = &mut v.widgets;
    for (state, fill, weak) in [
        (&mut w.noninteractive, p.bg, p.bg),
        (&mut w.inactive, p.surface_top, Color32::TRANSPARENT),
        (&mut w.hovered, p.surface_top, p.hilite_edge),
        (&mut w.active, p.well, p.hilite_edge),
        (&mut w.open, p.surface_top, p.hilite_edge),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = weak;
        state.bg_stroke = Stroke::NONE;
        state.fg_stroke = Stroke::new(1.0, p.text);
        state.corner_radius = item;
        state.expansion = 0.0;
    }
    // Keyboard focus on stock widgets (menu entries, colour pickers).
    w.active.bg_stroke = Stroke::new(1.5, p.accent);
    style.visuals = v;
    style
}

/// Install the fonts and both themes. Call once at startup, then choose the
/// theme with `ctx.set_theme(..)`.
pub fn install(ctx: &Context, fonts: &Fonts) {
    ctx.set_fonts(font_definitions(fonts));
    ctx.set_style_of(Theme::Dark, style(Theme::Dark));
    ctx.set_style_of(Theme::Light, style(Theme::Light));
}

// ---------------------------------------------------------------------------
// Surfaces: gradient fills, inner shadows and glows as shapes
// ---------------------------------------------------------------------------

/// A point on a closed outline and its outward normal.
type Edge = (Pos2, Vec2);

/// Points around a rounded rectangle, clockwise. Straight sides get points in
/// between so that gradients across them stay smooth.
fn outline(rect: Rect, r: f32) -> Vec<Edge> {
    let r = r.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let corner_steps = ((r * 0.7) as usize).clamp(3, 24);
    let inner = rect.shrink(r);
    let corners = [
        (inner.right_top(), -FRAC_PI_2),
        (inner.right_bottom(), 0.0),
        (inner.left_bottom(), FRAC_PI_2),
        (inner.left_top(), 2.0 * FRAC_PI_2),
    ];
    let mut points: Vec<Edge> = Vec::with_capacity(4 * (corner_steps + 8));
    for (i, (centre, start)) in corners.into_iter().enumerate() {
        for s in 0..=corner_steps {
            let n = Vec2::angled(start + FRAC_PI_2 * s as f32 / corner_steps as f32);
            points.push((centre + n * r, n));
        }
        // Along the side to the next corner.
        let n = Vec2::angled(start + FRAC_PI_2);
        let from = centre + n * r;
        let to = corners[(i + 1) % 4].0 + n * r;
        let steps = ((from.distance(to) / 14.0) as usize).min(10);
        for s in 1..steps {
            points.push((from.lerp(to, s as f32 / steps as f32), n));
        }
    }
    points
}

fn vertex(mesh: &mut Mesh, pos: Pos2, color: Color32) {
    mesh.vertices.push(Vertex {
        pos,
        uv: WHITE_UV,
        color,
    });
}

/// A filled outline with an antialiased edge, coloured per point.
fn fill(edge: &[Edge], centre: Pos2, px: f32, color: impl Fn(Pos2) -> Color32) -> Mesh {
    let mut mesh = Mesh::default();
    vertex(&mut mesh, centre, color(centre));
    let n = edge.len() as u32;
    for &(p, normal) in edge {
        vertex(&mut mesh, p - normal * (px / 2.0), color(p));
        vertex(&mut mesh, p + normal * (px / 2.0), Color32::TRANSPARENT);
    }
    for i in 0..n {
        let (a, b) = (1 + 2 * i, 1 + 2 * ((i + 1) % n));
        mesh.add_triangle(0, a, b);
        mesh.add_triangle(a, a + 1, b);
        mesh.add_triangle(b, a + 1, b + 1);
    }
    mesh
}

/// Bands that follow an outline. `stops` are offsets along the normal
/// (negative = inside) with a strength passed to `color`.
fn bands(
    edge: &[Edge],
    closed: bool,
    stops: &[(f32, f32)],
    color: impl Fn(Pos2, Vec2, f32) -> Color32,
) -> Mesh {
    let mut mesh = Mesh::default();
    for &(p, n) in edge {
        for &(offset, strength) in stops {
            let pos = p + n * offset;
            vertex(&mut mesh, pos, color(pos, n, strength));
        }
    }
    let (k, count) = (stops.len() as u32, edge.len() as u32);
    for i in 0..if closed { count } else { count - 1 } {
        let j = (i + 1) % count;
        for s in 0..k - 1 {
            let (a, b) = (i * k + s, j * k + s);
            mesh.add_triangle(a, a + 1, b);
            mesh.add_triangle(b, a + 1, b + 1);
        }
    }
    mesh
}

/// A line of `width` centred `offset` from the outline, with soft edges.
fn line(
    edge: &[Edge],
    closed: bool,
    offset: f32,
    width: f32,
    px: f32,
    color: impl Fn(Pos2) -> Color32,
) -> Mesh {
    let half = width / 2.0;
    let solid = (half - px / 2.0).max(0.0);
    bands(
        edge,
        closed,
        &[
            (offset - half - px / 2.0, 0.0),
            (offset - solid, 1.0),
            (offset + solid, 1.0),
            (offset + half + px / 2.0, 0.0),
        ],
        |p, _, s| if s > 0.0 { color(p) } else { Color32::TRANSPARENT },
    )
}

/// How far a surface stands out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lift {
    Card,
    Control,
    Key,
}

impl Lift {
    /// Drop shadows: (offset y, blur, spread, deep).
    fn shadows(self) -> [(f32, f32, f32, bool); 2] {
        match self {
            Self::Card => [(14.0, 30.0, -6.0, false), (5.0, 10.0, 0.0, true)],
            Self::Control => [(7.0, 14.0, -3.0, false), (2.0, 5.0, 0.0, true)],
            Self::Key => [(4.0, 8.0, -2.0, false), (1.5, 3.0, 0.0, true)],
        }
    }
}

fn blurred(rect: Rect, r: f32, dy: f32, blur: f32, spread: f32, color: Color32) -> Shape {
    let rect = rect.translate(vec2(0.0, dy)).expand(spread);
    let r = (r + spread).clamp(0.0, 127.0);
    RectShape::filled(rect, CornerRadius::same(r as u8), color)
        .with_blur_width(blur)
        .into()
}

fn px(ui: &Ui) -> f32 {
    1.0 / ui.pixels_per_point()
}

/// A surface pushed out of the background.
pub fn raised(ui: &Ui, rect: Rect, r: f32, lift: Lift, hovered: bool) -> Shape {
    let p = palette(ui);
    let edge = outline(rect, r);
    let (top, btm) = if hovered {
        (mix(p.surface_top, p.knob_light, 0.06), p.surface_top)
    } else {
        (p.surface_top, p.surface_btm)
    };
    let mut shapes: Vec<Shape> = lift
        .shadows()
        .into_iter()
        .map(|(dy, blur, spread, deep)| {
            let color = if deep { p.shadow_deep } else { p.shadow_dark };
            blurred(rect, r, dy, blur, spread, color)
        })
        .collect();
    shapes.push(
        fill(&edge, rect.center(), px(ui), |q| {
            mix(top, btm, (q.y - rect.top()) / rect.height())
        })
        .into(),
    );
    shapes.push(top_light(&edge, p.hilite_edge).into());
    Shape::Vec(shapes)
}

/// The thin light caught by the top edge of a raised thing.
fn top_light(edge: &[Edge], color: Color32) -> Mesh {
    bands(
        edge,
        true,
        &[(-0.2, 0.0), (-0.7, 1.0), (-1.2, 1.0), (-2.0, 0.0)],
        |_, n, s| color.gamma_multiply(s * (-n.y).max(0.0)),
    )
}

/// Inner shadow: dark from the top left, a faint light at the bottom right.
fn inner_shadow(edge: &[Edge], depth: f32, p: &Palette) -> Shape {
    let toward_light = vec2(-0.6, -0.8);
    Shape::Vec(vec![
        bands(
            edge,
            true,
            &[(0.0, 1.0), (-0.3 * depth, 0.5), (-0.6 * depth, 0.17), (-depth, 0.0)],
            |_, n, s| {
                p.inner_shadow
                    .gamma_multiply(s * (0.18 + 0.82 * n.dot(toward_light).max(0.0)))
            },
        )
        .into(),
        bands(
            edge,
            true,
            &[(0.0, 1.0), (-0.5 * depth, 0.3), (-0.8 * depth, 0.0)],
            |_, n, s| p.hilite.gamma_multiply(s * (-n.dot(toward_light)).max(0.0)),
        )
        .into(),
        // The lower lip outside the well.
        bands(
            edge,
            true,
            &[(0.0, 1.0), (1.0, 0.8), (1.8, 0.0)],
            |_, n, s| p.hilite.gamma_multiply(s * n.y.max(0.0)),
        )
        .into(),
    ])
}

/// A surface pressed into the background. `depth` is how far its inner shadow
/// reaches: about 14 for panels, 6 for controls.
pub fn inset(ui: &Ui, rect: Rect, r: f32, depth: f32) -> Shape {
    let p = palette(ui);
    let edge = outline(rect, r);
    Shape::Vec(vec![
        fill(&edge, rect.center(), px(ui), |q| {
            mix(p.well, p.bg, (q.y - rect.top()) / rect.height())
        })
        .into(),
        inner_shadow(&edge, depth, &p),
    ])
}

/// An accent-gradient surface with its coloured glow.
pub fn lit_with(ui: &Ui, rect: Rect, r: f32, pressed: bool, accent: Accent) -> Shape {
    let p = palette(ui);
    let edge = outline(rect, r);
    let reach = rect.height().clamp(8.0, 40.0);
    let glow_alpha = if ui.visuals().dark_mode {
        if pressed { 0.28 } else { 0.55 }
    } else if pressed {
        0.20
    } else {
        0.42
    };
    let glow = accent.glow().gamma_multiply(glow_alpha);
    let mut shapes = vec![
        blurred(rect, r, reach * 0.16, reach * 0.62, -1.0, glow),
        fill(&edge, rect.center(), px(ui), |q| accent.at(diagonal(rect, q))).into(),
    ];
    if pressed {
        shapes.push(inner_shadow(&edge, 7.0, &p));
    } else {
        shapes.push(top_light(&edge, Color32::from_white_alpha(95)).into());
    }
    Shape::Vec(shapes)
}

/// A keycap's face under a backlight: the light's own colour at full strength,
/// mixed into the material by how bright the light is. The light theme takes
/// less of it, so its dark text stays readable on deep blue.
fn backlight(ui: &Ui, surface: Color32, light: [f32; 3]) -> (Color32, f32) {
    let strength = light.into_iter().fold(0.0, f32::max).clamp(0.0, 1.0);
    if strength <= 0.0 {
        return (surface, 0.0);
    }
    let [r, g, b] = light.map(|v| (v / strength * 255.0) as u8);
    let colour = Color32::from_rgb(r, g, b);
    let most = if ui.visuals().dark_mode { 0.88 } else { 0.62 };
    (mix(surface, colour, strength * most), strength)
}

/// A raised keycap with a light under it. `light` has components 0 to 1.
pub fn backlit(ui: &Ui, rect: Rect, r: f32, light: [f32; 3], hovered: bool) -> Shape {
    let p = palette(ui);
    let (face, strength) = backlight(ui, p.surface_top, light);
    if strength <= 0.0 {
        return raised(ui, rect, r, Lift::Key, hovered);
    }
    // Many of these are redrawn for every frame of an effect, so this is kept
    // to one shadow and one glow.
    let edge = outline(rect, r);
    let (below, _) = backlight(ui, p.surface_btm, light.map(|v| v * 0.85));
    let face = if hovered { mix(face, p.knob_light, 0.12) } else { face };
    Shape::Vec(vec![
        blurred(rect, r, 3.0, 6.0, -1.0, p.shadow_dark),
        blurred(rect, r, 1.0, 12.0, 1.0, face.gamma_multiply(0.6 * strength)),
        fill(&edge, rect.center(), px(ui), |q| {
            mix(face, below, (q.y - rect.top()) / rect.height())
        })
        .into(),
        top_light(&edge, white((90.0 * strength) as u8)).into(),
    ])
}

/// A soft edge behind the text on a [`backlit`] keycap. The text keeps one
/// colour whatever the light does, and this keeps it readable when the two are
/// close. Paint it just before the text, at the same position.
pub fn backlit_text_edge(ui: &Ui, pos: Pos2, text: &Arc<egui::Galley>, light: [f32; 3]) {
    let p = palette(ui);
    let (_, strength) = backlight(ui, p.surface_top, light);
    if strength <= 0.0 {
        return;
    }
    let edge = if ui.visuals().dark_mode { Color32::BLACK } else { Color32::WHITE };
    let edge = edge.gamma_multiply(0.5 * strength);
    for offset in [vec2(-0.8, 0.0), vec2(0.8, 0.0), vec2(0.0, -0.8), vec2(0.0, 1.0)] {
        ui.painter()
            .galley_with_override_text_color(pos + offset, text.clone(), edge);
    }
}

/// An accent-gradient outline just inside `rect`.
pub fn gradient_ring_with(ui: &Ui, rect: Rect, r: f32, width: f32, accent: Accent) -> Shape {
    line(&outline(rect, r), true, -width / 2.0, width, px(ui), |q| {
        accent.at(diagonal(rect, q))
    })
    .into()
}

/// A flat outline just inside `rect`.
pub fn ring(ui: &Ui, rect: Rect, r: f32, width: f32, color: Color32) -> Shape {
    line(&outline(rect, r), true, -width / 2.0, width, px(ui), |_| color).into()
}

fn focus_ring(ui: &Ui, rect: Rect, r: f32) -> Shape {
    ring(ui, rect.expand(4.0), r + 4.0, 2.0, palette(ui).accent)
}

/// A silver knob; with `on`, the given accent gradient and coloured glow instead.
fn knob(ui: &Ui, centre: Pos2, r: f32, on: f32, accent: Accent) -> Shape {
    let p = palette(ui);
    let rect = Rect::from_center_size(centre, Vec2::splat(2.0 * r));
    let edge = outline(rect, r);
    let silver = |q: Pos2| {
        let t = ((q.x - rect.left()) * 0.35 + (q.y - rect.top()) * 0.65) / (2.0 * r);
        mix(p.knob_light, p.knob_dark, t)
    };
    let color = |q: Pos2| mix(silver(q), accent.at(diagonal(rect, q)), on);
    let glow_strength = if ui.visuals().dark_mode { 0.68 } else { 0.50 };
    Shape::Vec(vec![
        blurred(rect, r, r * 0.3, r * 0.9, 0.0, p.shadow_dark),
        blurred(
            rect,
            r,
            r * 0.18,
            r * 1.35,
            0.0,
            accent.glow().gamma_multiply(glow_strength * on),
        ),
        fill(&edge, centre, px(ui), color).into(),
        line(&edge, true, -r * 0.18, r * 0.28, px(ui), |_| {
            Color32::from_white_alpha(80)
        })
        .into(),
    ])
}

// ---------------------------------------------------------------------------
// Containers
// ---------------------------------------------------------------------------

/// Lay out contents, then paint `background` behind them.
fn backed<R>(
    ui: &mut Ui,
    margin: Margin,
    contents: impl FnOnce(&mut Ui) -> R,
    background: impl FnOnce(&Ui, Rect) -> Shape,
) -> R {
    let slot = ui.painter().add(Shape::Noop);
    let inner = Frame::new().inner_margin(margin).show(ui, contents);
    let shape = background(ui, inner.response.rect);
    ui.painter().set(slot, shape);
    inner.inner
}

/// A raised card as wide as the space it is in.
pub fn card<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    backed(
        ui,
        Margin::same(size::CARD_PAD as i8),
        |ui| {
            ui.set_width(ui.available_width());
            contents(ui)
        },
        |ui, rect| raised(ui, rect, radius::CARD, Lift::Card, false),
    )
}

/// A recessed panel as wide as the space it is in: lists, logs, readouts.
pub fn well<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    backed(
        ui,
        Margin::same(space::S5 as i8),
        |ui| {
            ui.set_width(ui.available_width());
            contents(ui)
        },
        |ui, rect| inset(ui, rect, radius::CONTROL + space::S2, 12.0),
    )
}

/// Frame for the panels of the window shell: plain background.
pub fn shell_frame(ui: &Ui, margin: Margin) -> Frame {
    Frame::new().fill(palette(ui).bg).inner_margin(margin)
}

/// A scrolling region that reaches into the page padding on both sides, so
/// that card shadows aren't cut off at the edges of the column.
pub fn scroll<R>(ui: &mut Ui, salt: &str, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    let rect = ui
        .available_rect_before_wrap()
        .expand2(vec2(size::PAGE_PAD, 0.0));
    let result = ui
        .scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            egui::ScrollArea::vertical()
                .id_salt(salt)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin {
                            left: size::PAGE_PAD as i8,
                            right: size::PAGE_PAD as i8,
                            top: space::S4 as i8,
                            bottom: size::PAGE_PAD as i8 + space::S4 as i8,
                        })
                        .show(ui, |ui| {
                            ui.set_width(width);
                            contents(ui)
                        })
                        .inner
                })
                .inner
        })
        .inner;
    // Content fades out under the toolbar instead of being cut.
    let bg = palette(ui).bg;
    let fade = Rect::from_min_size(rect.min, vec2(rect.width(), space::S4));
    let mut mesh = Mesh::default();
    for (pos, color) in [
        (fade.left_top(), bg),
        (fade.right_top(), bg),
        (fade.right_bottom(), Color32::TRANSPARENT),
        (fade.left_bottom(), Color32::TRANSPARENT),
    ] {
        vertex(&mut mesh, pos, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(mesh);
    result
}

/// Height of the visible part of the page, for sizing things inside [`scroll`].
pub fn viewport_height(ui: &Ui) -> f32 {
    ui.clip_rect().height()
}

/// Which half of [`columns`] is being drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A fixed-width column and a flexible one, stacked when there isn't room.
/// `add` is called once for each.
pub fn columns(ui: &mut Ui, left_width: f32, mut add: impl FnMut(&mut Ui, Side)) {
    if ui.available_width() - left_width - space::S6 < size::COLUMN_MIN {
        add(ui, Side::Left);
        ui.add_space(space::S6);
        add(ui, Side::Right);
        return;
    }
    let gap = space::S6;
    let area = ui.available_rect_before_wrap();
    let left = area.with_max_x(area.left() + left_width);
    let right = area.with_min_x(left.right() + gap);
    let mut bottom = area.top();
    for (rect, side) in [(left, Side::Left), (right, Side::Right)] {
        let response = ui
            .scope_builder(
                UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)),
                |ui| add(ui, side),
            )
            .response;
        bottom = bottom.max(response.rect.bottom());
    }
    // Continue below the taller column.
    let used = Rect::from_min_max(area.min, pos2(area.right(), bottom));
    ui.advance_cursor_after_rect(used);
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Primary(Accent),
    Raised,
    Flat,
}

fn button_galley(ui: &Ui, label: &str, color: Color32) -> Arc<Galley> {
    let job = egui::text::LayoutJob::single_section(
        label.to_uppercase(),
        egui::TextFormat {
            font_id: FontId::new(12.0, Type::Caption.font().family),
            extra_letter_spacing: 0.6,
            color,
            ..Default::default()
        },
    );
    ui.painter().layout_job(job)
}

fn paint_button(ui: &Ui, response: &Response, kind: Kind, r: f32) -> Rect {
    let down = response.is_pointer_button_down_on();
    let hovered = response.hovered() && !down;
    // A hovered button lifts by a pixel; a pressed one sinks in.
    let lift = if hovered && kind != Kind::Flat { -1.0 } else { 0.0 };
    let rect = response.rect.translate(vec2(0.0, lift));
    let painter = ui.painter();
    match (kind, down) {
        (Kind::Primary(accent), _) => {
            painter.add(lit_with(ui, rect, r, down, accent));
        }
        (_, true) => {
            painter.add(inset(ui, rect, r, 8.0));
        }
        (Kind::Raised, false) => {
            painter.add(raised(ui, rect, r, Lift::Control, hovered));
        }
        (Kind::Flat, false) => {
            if hovered {
                painter.add(raised(ui, rect, r, Lift::Control, false));
            }
        }
    }
    if response.has_focus() {
        painter.add(focus_ring(ui, rect, r));
    }
    rect
}

fn text_button(ui: &mut Ui, label: &str, kind: Kind) -> Response {
    let p = palette(ui);
    let color = match kind {
        Kind::Primary(accent) => accent.on_fill(),
        Kind::Raised => p.text,
        Kind::Flat => p.text_secondary,
    };
    let galley = button_galley(ui, label, color);
    let pad = if kind == Kind::Flat { space::S4 } else { size::CONTROL_PAD_X };
    let (_, response) = ui.allocate_exact_size(
        vec2(galley.size().x + 2.0 * pad, size::CONTROL),
        Sense::click(),
    );
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if ui.is_rect_visible(response.rect.expand(size::CONTROL)) {
        let rect = paint_button(ui, &response, kind, radius::CONTROL);
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The one main action of a view, in vibrant cyan. At most one per view.
pub fn primary_button(ui: &mut Ui, label: &str) -> Response {
    primary_button_accent(ui, label, Accent::Cyan)
}

/// A main action button in a specific accent colour (e.g. Amber to start, Coral to stop/delete).
pub fn primary_button_accent(ui: &mut Ui, label: &str, accent: Accent) -> Response {
    text_button(ui, label, Kind::Primary(accent))
}

/// A normal raised button.
pub fn button(ui: &mut Ui, label: &str) -> Response {
    text_button(ui, label, Kind::Raised)
}

/// A raised button that is greyed out unless `enabled`.
pub fn button_if(ui: &mut Ui, enabled: bool, label: &str) -> Response {
    ui.add_enabled_ui(enabled, |ui| button(ui, label)).inner
}

/// Low-emphasis button: flat until hovered. "Cancel" and helpers.
pub fn ghost_button(ui: &mut Ui, label: &str) -> Response {
    text_button(ui, label, Kind::Flat)
}

fn glyph_button(ui: &mut Ui, glyph: char, tooltip: &str, kind: Kind, side: f32) -> Response {
    let p = palette(ui);
    let (_, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, tooltip));
    if ui.is_rect_visible(response.rect.expand(side)) {
        let rect = paint_button(ui, &response, kind, side / 2.0);
        let color = if response.hovered() || kind == Kind::Raised {
            p.text
        } else {
            p.text_muted
        };
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, glyph, icon_font(size::ICON), color);
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

/// Small round icon button, flat until hovered: actions inside rows.
pub fn icon_button(ui: &mut Ui, glyph: char, tooltip: &str) -> Response {
    glyph_button(ui, glyph, tooltip, Kind::Flat, size::CONTROL_SM)
}

/// Raised round icon button: the toolbar.
pub fn round_button(ui: &mut Ui, glyph: char, tooltip: &str) -> Response {
    glyph_button(ui, glyph, tooltip, Kind::Raised, size::ROW)
}

/// A small selectable key-like tile, for pickers with many options.
pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let p = palette(ui);
    let accent = Accent::Blue;
    let color = if selected { accent.on_fill() } else { p.text };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), Type::Key.font(), color);
    let width = (galley.size().x + 2.0 * space::S4).max(size::CONTROL_SM + space::S3);
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::CONTROL_SM), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, enabled, selected, label));
    if ui.is_rect_visible(rect.expand(size::CONTROL_SM)) {
        let shape = if selected {
            lit_with(ui, rect, radius::KEY, false, accent)
        } else if response.is_pointer_button_down_on() {
            inset(ui, rect, radius::KEY, 6.0)
        } else {
            raised(ui, rect, radius::KEY, Lift::Key, response.hovered())
        };
        ui.painter().add(shape);
        if response.has_focus() {
            ui.painter().add(ring(ui, rect.expand(2.0), radius::KEY + 2.0, 2.0, p.accent));
        }
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

// ---------------------------------------------------------------------------
// Navigation and headings
// ---------------------------------------------------------------------------

/// Full-width navigation / list row with a chosen accent colour for the active icon disc.
pub fn nav_row_accent(
    ui: &mut Ui,
    glyph: char,
    label: &str,
    selected: bool,
    accent: Accent,
) -> Response {
    let p = palette(ui);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), size::ROW), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, enabled, selected, label));
    if ui.is_rect_visible(rect) {
        let r = radius::CONTROL;
        let active = selected || response.hovered();
        if selected || response.is_pointer_button_down_on() {
            ui.painter().add(inset(ui, rect, r, 8.0));
        }
        let disc = Rect::from_center_size(
            pos2(rect.left() + size::ROW / 2.0, rect.center().y),
            Vec2::splat(size::CONTROL_SM - space::S2),
        );
        let (icon_color, text_color) = match (selected, active) {
            (true, _) => (accent.on_fill(), p.text),
            (_, true) => (accent.color(ui), p.text),
            _ => (p.text_muted, p.text_secondary),
        };
        if selected {
            ui.painter()
                .add(lit_with(ui, disc, disc.width() / 2.0, false, accent));
        }
        let glyph_size = if selected { size::ICON - space::S1 } else { size::ICON };
        ui.painter().text(
            disc.center(),
            Align2::CENTER_CENTER,
            glyph,
            icon_font(glyph_size),
            icon_color,
        );
        ui.painter().text(
            pos2(rect.left() + size::ROW + space::S2, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            Type::Label.font(),
            text_color,
        );
        if response.has_focus() {
            ui.painter().add(ring(ui, rect, r, 2.0, p.accent));
        }
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The app's mark: a glowing accent orb with an icon, and the name beside it.
pub fn brand(ui: &mut Ui, glyph: char, name: &str) {
    let p = palette(ui);
    let accent = Accent::Violet;
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), size::TOOLBAR - space::S6), Sense::hover());
    let orb = Rect::from_center_size(
        pos2(rect.left() + size::ROW / 2.0, rect.center().y),
        Vec2::splat(size::CONTROL),
    );
    let painter = ui.painter();
    painter.add(lit_with(ui, orb, orb.width() / 2.0, false, accent));
    painter.text(
        orb.center(),
        Align2::CENTER_CENTER,
        glyph,
        icon_font(size::ICON + space::S1),
        accent.on_fill(),
    );
    painter.text(
        pos2(orb.right() + space::S4, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        Type::Heading.font(),
        p.text,
    );
}

/// Heading inside a card or above a group of cards.
pub fn heading(ui: &mut Ui, title: &str) {
    ui.label(text(title, Type::Heading).color(palette(ui).text));
}

/// Caption above a set of chips or rows.
pub fn group_header(ui: &mut Ui, label: &str) {
    ui.add_space(space::S4);
    let label = caption(ui, label);
    ui.label(label);
    ui.add_space(space::S1);
}

/// Dashed rule between rows.
pub fn divider(ui: &mut Ui) {
    let p = palette(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().extend(Shape::dashed_line(
        &[rect.left_center(), rect.right_center()],
        Stroke::new(1.0, p.rule),
        5.0,
        5.0,
    ));
}

/// One setting row: label (and optional description) on the left, the
/// control on the right. Put [`divider`] between rows.
pub fn setting_row(
    ui: &mut Ui,
    label: &str,
    description: Option<&str>,
    add_control: impl FnOnce(&mut Ui),
) {
    let p = palette(ui);
    Frame::new()
        .inner_margin(Margin::symmetric(0, space::S2 as i8))
        .show(ui, |ui| {
            // `Sides` centres the label block against the control and wraps a
            // long description instead of widening the row.
            egui::Sides::new()
                .height(size::ROW)
                .spacing(space::S5)
                .shrink_left()
                .wrap()
                .show(
                    ui,
                    |ui| match description {
                        // A lone label is centred by `Sides`; a `vertical`
                        // block would pin it to the top.
                        None => {
                            ui.label(text(label, Type::Label).color(p.text));
                        }
                        Some(description) => {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = space::S1;
                                ui.label(text(label, Type::Label).color(p.text));
                                ui.label(text(description, Type::Small).color(p.text_muted));
                            });
                        }
                    },
                    add_control,
                );
        });
}

/// A read-only value for the right side of a setting row.
pub fn value_text(ui: &Ui, s: impl Into<String>, mono: bool) -> RichText {
    let role = if mono { Type::Mono } else { Type::Body };
    text(s, role).color(palette(ui).text_secondary)
}

// ---------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------

/// Segmented control for 2–4 mutually exclusive choices: an inset tray with
/// the choice lit. Returns true when the value changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let p = palette(ui);
    let mut changed = false;
    let galleys: Vec<_> = options
        .iter()
        .map(|(_, label)| {
            ui.painter()
                .layout_no_wrap((*label).to_owned(), Type::Label.font(), Color32::PLACEHOLDER)
        })
        .collect();
    let width = |g: &Arc<Galley>| g.size().x + 2.0 * space::S4;
    // Allocated as one piece, so it centres and right-aligns like a button.
    let total: f32 = galleys.iter().map(width).sum();
    let (tray, whole) = ui.allocate_exact_size(
        vec2(total + 2.0 * space::S2, size::CONTROL_SM + 2.0 * space::S2),
        Sense::hover(),
    );
    ui.painter().add(inset(ui, tray, tray.height() / 2.0, 8.0));
    let mut x = tray.left() + space::S2;
    for (i, ((option, label), galley)) in options.iter().zip(galleys).enumerate() {
        let rect = Rect::from_min_size(
            pos2(x, tray.top() + space::S2),
            vec2(width(&galley), size::CONTROL_SM),
        );
        x = rect.right();
        let selected = *value == *option;
        let response = ui
            .interact(rect, whole.id.with(i), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let enabled = ui.is_enabled();
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::RadioButton, enabled, selected, *label)
        });
        let r = rect.height() / 2.0;
        let color = if selected {
            ui.painter().add(raised(ui, rect, r, Lift::Control, false));
            Accent::Blue.color(ui)
        } else if response.hovered() {
            p.text
        } else {
            p.text_secondary
        };
        if response.has_focus() {
            ui.painter().add(ring(ui, rect, r, 2.0, p.accent));
        }
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, color);
        if response.clicked() && !selected {
            *value = *option;
            changed = true;
        }
    }
    changed
}

/// On/off switch (defaults to glowing emerald-lime). `name` is what screen readers call it.
pub fn toggle(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    toggle_accent(ui, on, name, Accent::Lime)
}

/// On/off switch with a chosen glowing knob accent.
pub fn toggle_accent(ui: &mut Ui, on: &mut bool, name: &str, accent: Accent) -> Response {
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(52.0, size::CONTROL_SM), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(egui::Role::CheckBox, enabled, *on, name));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(response.id, *on);
        let track = rect.shrink2(vec2(space::S1, space::S1));
        let r = rect.height() / 2.0 - 1.0;
        ui.painter().add(inset(ui, track, track.height() / 2.0, 8.0));
        if response.has_focus() {
            ui.painter().add(focus_ring(ui, track, track.height() / 2.0));
        }
        let x = egui::lerp(rect.left() + r..=rect.right() - r, t);
        ui.painter().add(knob(ui, pos2(x, rect.center().y), r, t, accent));
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Make stock widgets invisible except for their text, so a surface from this
/// module can be painted instead.
fn bare(ui: &mut Ui) {
    let v = ui.visuals_mut();
    v.slider_trailing_fill = false;
    v.extreme_bg_color = Color32::TRANSPARENT;
    v.text_edit_bg_color = Some(Color32::TRANSPARENT);
    let w = &mut v.widgets;
    for state in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        state.bg_fill = Color32::TRANSPARENT;
        state.weak_bg_fill = Color32::TRANSPARENT;
        state.bg_stroke = Stroke::NONE;
    }
}

/// A number in a small well: drag it, or click to type.
pub fn number(ui: &mut Ui, value: egui::DragValue<'_>) -> Response {
    number_sized(ui, value, 64.0)
}

fn number_sized(ui: &mut Ui, value: egui::DragValue<'_>, width: f32) -> Response {
    let slot = ui.painter().add(Shape::Noop);
    let response = ui
        .scope(|ui| {
            bare(ui);
            ui.spacing_mut().interact_size = vec2(width, size::CONTROL_SM);
            ui.add(value)
        })
        .inner;
    let mut shape = vec![inset(ui, response.rect, radius::KEY, 6.0)];
    if response.has_focus() {
        shape.push(ring(ui, response.rect, radius::KEY, 1.5, palette(ui).accent));
    }
    ui.painter().set(slot, Shape::Vec(shape));
    response
}

/// Slider with a chosen glowing track accent, inset groove and silver knob.
pub fn slider_accent<N: egui::emath::Numeric>(
    ui: &mut Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    step: f64,
    decimals: usize,
    suffix: &str,
    accent: Accent,
) -> Response {
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    let number_width = 84.0;
    ui.allocate_ui_with_layout(
        vec2(size::SLIDER + space::S4 + number_width, size::CONTROL_SM),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = space::S4;
            let slider = ui
                .scope(|ui| {
                    bare(ui);
                    let w = &mut ui.visuals_mut().widgets;
                    for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
                        state.fg_stroke = Stroke::NONE;
                    }
                    ui.visuals_mut().handle_shape = egui::style::HandleShape::Circle;
                    ui.spacing_mut().slider_width = size::SLIDER;
                    ui.spacing_mut().interact_size.y = size::CONTROL_SM;
                    ui.add(
                        egui::Slider::new(value, range.clone())
                            .step_by(step)
                            .show_value(false),
                    )
                })
                .inner;
            let rect = slider.rect;
            // Same geometry as egui's slider, so the knob is under the pointer.
            let r = rect.height() / 2.5;
            let t = if hi > lo { ((value.to_f64() - lo) / (hi - lo)) as f32 } else { 0.0 };
            let x = egui::lerp(rect.left() + r..=rect.right() - r, t.clamp(0.0, 1.0));
            let groove = Rect::from_center_size(rect.center(), vec2(rect.width(), space::S3));
            let half = groove.height() / 2.0;
            ui.painter().add(inset(ui, groove, half, 5.0));
            let filled = groove.with_max_x(x);
            if filled.width() > 2.0 {
                let glow_alpha = if ui.visuals().dark_mode { 0.42 } else { 0.28 };
                ui.painter().add(blurred(
                    filled,
                    half,
                    0.0,
                    8.0,
                    0.0,
                    accent.glow().gamma_multiply(glow_alpha),
                ));
                let edge = outline(filled, half);
                ui.painter().add(fill(&edge, filled.center(), px(ui), |q| {
                    accent.at((q.x - groove.left()) / groove.width())
                }));
            }
            if slider.has_focus() {
                ui.painter()
                    .circle_stroke(pos2(x, rect.center().y), r + 3.0, Stroke::new(2.0, palette(ui).accent));
            }
            ui.painter()
                .add(knob(ui, pos2(x, rect.center().y), r - 1.0, 0.0, accent));
            let speed = step.max((hi - lo) / 400.0);
            let typed = number_sized(
                ui,
                egui::DragValue::new(value)
                    .range(range)
                    .speed(speed)
                    .fixed_decimals(decimals)
                    .suffix(suffix),
                number_width,
            );
            slider | typed
        },
    )
    .inner
    .on_hover_cursor(CursorIcon::PointingHand)
}

/// A raised drop-down. Fill the menu with `ui.selectable_value(..)`.
pub fn picker<R>(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    selected: impl Into<String>,
    menu: impl FnOnce(&mut Ui) -> R,
) -> Response {
    let menu_style = ui.style().clone();
    let slot = ui.painter().add(Shape::Noop);
    let response = ui
        .scope(|ui| {
            bare(ui);
            ui.spacing_mut().button_padding = vec2(space::S4, 7.0);
            ui.spacing_mut().interact_size.y = size::CONTROL;
            egui::ComboBox::from_id_salt(id)
                .selected_text(text(selected, Type::Label))
                .icon(|ui, rect, visuals, _open| {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        lucide_icons::Icon::ChevronDown.unicode(),
                        icon_font(size::ICON),
                        visuals.fg_stroke.color,
                    );
                })
                .show_ui(ui, |ui| {
                    ui.set_style(menu_style);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    ui.spacing_mut().item_spacing.y = space::S1;
                    menu(ui)
                })
                .response
        })
        .inner;
    let mut shape = vec![raised(
        ui,
        response.rect,
        radius::CONTROL,
        Lift::Control,
        response.hovered(),
    )];
    if response.has_focus() {
        shape.push(focus_ring(ui, response.rect, radius::CONTROL));
    }
    ui.painter().set(slot, Shape::Vec(shape));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Colour swatch that opens a colour picker.
pub fn colour_button(ui: &mut Ui, rgb: &mut [u8; 3]) -> Response {
    let slot = ui.painter().add(Shape::Noop);
    let response = backed(
        ui,
        Margin::same(space::S2 as i8),
        |ui| {
            ui.spacing_mut().interact_size = vec2(size::CONTROL, size::CONTROL_SM - space::S3);
            ui.color_edit_button_srgb(rgb)
        },
        |_, _| Shape::Noop,
    );
    let shape = raised(
        ui,
        response.rect.expand(space::S2),
        radius::KEY + space::S2,
        Lift::Control,
        response.hovered(),
    );
    ui.painter().set(slot, shape);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Full-width search box.
pub fn search(ui: &mut Ui, query: &mut String, hint: &str) -> Response {
    let p = palette(ui);
    let slot = ui.painter().add(Shape::Noop);
    let response = ui
        .scope(|ui| {
            bare(ui);
            ui.add(
                egui::TextEdit::singleline(query)
                    .hint_text(text(hint, Type::Body).color(p.text_muted))
                    .frame(Frame::new().inner_margin(Margin {
                        left: size::ROW as i8,
                        right: space::S5 as i8,
                        top: space::S3 as i8 + 1,
                        bottom: space::S3 as i8 + 1,
                    }))
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;
    let rect = response.rect;
    let mut shape = vec![inset(ui, rect, radius::CONTROL, 8.0)];
    if response.has_focus() {
        shape.push(ring(ui, rect, radius::CONTROL, 1.5, p.accent));
    }
    ui.painter().set(slot, Shape::Vec(shape));
    ui.painter().text(
        pos2(rect.left() + size::ROW / 2.0, rect.center().y),
        Align2::CENTER_CENTER,
        lucide_icons::Icon::Search.unicode(),
        icon_font(size::ICON),
        p.text_muted,
    );
    response
}

// ---------------------------------------------------------------------------
// Status and data
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

impl Tone {
    fn accent(self) -> Option<Accent> {
        match self {
            Self::Neutral => None,
            Self::Accent => Some(Accent::Cyan),
            Self::Success => Some(Accent::Lime),
            Self::Warning => Some(Accent::Amber),
            Self::Danger => Some(Accent::Coral),
        }
    }
}

/// Status chip. Semantic tones are bright glowing pills; neutral stays inset.
pub fn badge(ui: &mut Ui, label: &str, tone: Tone) -> Response {
    let p = palette(ui);
    let accent = tone.accent();
    let color = match accent {
        Some(a) => a.on_fill(),
        None => p.text_secondary,
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), Type::Key.font(), color);
    let size = vec2(galley.size().x + 2.0 * space::S4, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, enabled, label));
    let r = size.y / 2.0;
    if let Some(accent) = accent {
        ui.painter().add(lit_with(ui, rect, r, false, accent));
    } else {
        ui.painter().add(inset(ui, rect, r, 6.0));
    }
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

/// Inline banner for persistent, in-context status, with a glowing icon tile.
pub fn banner(ui: &mut Ui, tone: Tone, glyph: char, message: &str) {
    let p = palette(ui);
    let accent = tone.accent().unwrap_or(Accent::Blue);
    well(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::S4;
            let (tile, _) = ui.allocate_exact_size(Vec2::splat(size::CONTROL_SM), Sense::hover());
            ui.painter()
                .add(lit_with(ui, tile, radius::KEY, false, accent));
            ui.painter().text(
                tile.center(),
                Align2::CENTER_CENTER,
                glyph,
                icon_font(size::ICON),
                accent.on_fill(),
            );
            // `horizontal` doesn't wrap by default, and a long message would
            // stretch the whole page past the window edge.
            ui.add(egui::Label::new(text(message, Type::Body).color(p.text)).wrap());
        });
    });
}

/// Helper or error text beneath a field.
pub fn field_hint(ui: &mut Ui, hint: &str, is_error: bool) {
    let p = palette(ui);
    let color = if is_error { p.danger } else { p.text_muted };
    ui.label(text(hint, Type::Small).color(color));
}

/// A muted remark beside an action bar's buttons, left out when the window is
/// too narrow for it.
pub fn side_note(ui: &mut Ui, note: &str) {
    let color = palette(ui).text_muted;
    let galley = ui
        .painter()
        .layout_no_wrap(note.to_owned(), Type::Small.font(), color);
    if galley.size().x + space::S5 < ui.available_width() {
        ui.label(galley);
    }
}

/// Waiting indicator.
pub fn spinner(ui: &mut Ui) {
    let color = palette(ui).accent;
    ui.add(egui::Spinner::new().size(size::ICON + space::S2).color(color));
}

/// Centred empty / error state: icon, heading, one line, one action.
/// Returns true when the action button was clicked.
pub fn empty_state(
    ui: &mut Ui,
    glyph: char,
    heading: &str,
    body: &str,
    action: Option<&str>,
) -> bool {
    let p = palette(ui);
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.set_max_width(size::DIALOG.min(ui.available_width()));
        ui.add_space(space::S5);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size::TOOLBAR), Sense::hover());
        let r = rect.width() / 2.0;
        ui.painter().add(raised(ui, rect, r, Lift::Card, false));
        ui.painter()
            .add(inset(ui, rect.shrink(space::S3), r - space::S3, 8.0));
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            glyph,
            icon_font(size::CONTROL_SM),
            p.text_secondary,
        );
        ui.add_space(space::S5);
        ui.label(text(heading, Type::Heading).color(p.text));
        ui.label(text(body, Type::Body).color(p.text_secondary));
        if let Some(action) = action {
            ui.add_space(space::S4);
            clicked = button(ui, action).clicked();
        }
        ui.add_space(space::S5);
    });
    clicked
}

/// A labelled readout: caption above, a big number with a small unit.
pub fn stat(ui: &mut Ui, label: &str, value: &str, unit: &str, role: Type) {
    let p = palette(ui);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = space::S1;
        let label = caption(ui, label);
        ui.label(label);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::S2;
            let value = ui.label(text(value, role).color(p.text));
            // Sit the unit on the number's baseline.
            let font = role.font();
            let drop = value.rect.bottom() - font.size * 0.24;
            ui.painter().text(
                pos2(value.rect.right() + space::S2, drop),
                Align2::LEFT_BOTTOM,
                unit,
                Type::Label.font(),
                p.text_muted,
            );
            let unit_width = ui
                .painter()
                .layout_no_wrap(unit.to_owned(), Type::Label.font(), p.text_muted)
                .size()
                .x;
            ui.add_space(unit_width);
        });
    });
}

/// What a [`gauge`] shows.
pub struct Gauge<'a> {
    /// How full the arc is, 0 to 1.
    pub value: f32,
    pub big: &'a str,
    pub unit: &'a str,
    /// A tick on the arc, 0 to 1, for a threshold.
    pub marker: Option<f32>,
    /// Accent gradient for the arc and its glow.
    pub accent: Accent,
}

/// Ring gauge: a 270° glowing accent arc around a raised dial with a big number.
pub fn gauge(ui: &mut Ui, side: f32, g: &Gauge<'_>) -> Response {
    let p = palette(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    let enabled = ui.is_enabled();
    response.widget_info(|| {
        WidgetInfo::labeled(egui::Role::Label, enabled, format!("{} {}", g.big, g.unit))
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let centre = rect.center();
    let width = side * 0.085;
    let r = side / 2.0 - width / 2.0 - 1.0;
    let soft = px(ui);
    // Clockwise from half past seven to half past four.
    let (start, sweep) = (TAU * 0.375, TAU * 0.75);
    let arc = |to: f32| -> Vec<Edge> {
        let steps = ((to * 96.0) as usize).max(2);
        (0..=steps)
            .map(|i| {
                let n = Vec2::angled(start + sweep * to * i as f32 / steps as f32);
                (centre + n * r, n)
            })
            .collect()
    };
    let shade = |q: Pos2| {
        let t = ((q.x - rect.left()) + (rect.bottom() - q.y)) / (2.0 * side);
        g.accent.at(1.0 - (t - 0.15) / 0.7)
    };
    let painter = ui.painter();

    // Groove for the whole sweep.
    let groove = p.inner_shadow.gamma_multiply(0.45);
    let full = arc(1.0);
    painter.add(line(&full, false, 0.0, width * 0.55, soft, |_| groove));

    let value = g.value.clamp(0.0, 1.0);
    if value > 0.0 {
        let edge = arc(value);
        let glow_alpha = if ui.visuals().dark_mode { 0.34 } else { 0.24 };
        painter.add(bands(
            &edge,
            false,
            &[(-width, 0.0), (-width * 0.4, 1.0), (width * 0.4, 1.0), (width, 0.0)],
            |_, _, s| g.accent.glow().gamma_multiply(glow_alpha * s),
        ));
        painter.add(line(&edge, false, 0.0, width, soft, shade));
        for (q, _) in [edge[0], edge[edge.len() - 1]] {
            let cap = Rect::from_center_size(q, Vec2::splat(width));
            painter.add(fill(&outline(cap, width / 2.0), q, soft, shade));
        }
    }
    if let Some(m) = g.marker {
        let n = Vec2::angled(start + sweep * m.clamp(0.0, 1.0));
        let reach = width * 0.75;
        painter.line_segment(
            [centre + n * (r - reach), centre + n * (r + reach * 0.6)],
            Stroke::new(3.0, p.text),
        );
    }

    let plate = Rect::from_center_size(centre, Vec2::splat(side * 0.74));
    painter.add(raised(ui, plate, plate.width() / 2.0, Lift::Card, false));
    let face = Rect::from_center_size(centre, Vec2::splat(side * 0.58));
    painter.add(inset(ui, face, face.width() / 2.0, 12.0));

    let mut font = Type::Display.font();
    font.size = side * 0.2;
    let big = painter.layout_no_wrap(g.big.to_owned(), font, p.text);
    let unit = painter.layout_no_wrap(g.unit.to_owned(), Type::Label.font(), p.text_muted);
    let height = big.size().y + unit.size().y - space::S2;
    let top = centre.y - height / 2.0;
    painter.galley(pos2(centre.x - big.size().x / 2.0, top), big, p.text);
    painter.galley(
        pos2(centre.x - unit.size().x / 2.0, top + height - unit.size().y),
        unit,
        p.text_muted,
    );
    response
}

/// Title, body and buttons of a confirmation dialog.
/// Returns (confirmed, closed without confirming).
pub fn confirm_dialog(
    ui: &Ui,
    id: egui::Id,
    title: &str,
    confirm: &str,
    body: impl FnOnce(&mut Ui),
) -> (bool, bool) {
    confirm_dialog_accent(ui, id, title, confirm, Accent::Coral, body)
}

/// Confirmation dialog with a chosen accent colour for the confirm button.
pub fn confirm_dialog_accent(
    ui: &Ui,
    id: egui::Id,
    title: &str,
    confirm: &str,
    accent: Accent,
    body: impl FnOnce(&mut Ui),
) -> (bool, bool) {
    let mut yes = false;
    let mut no = false;
    let v = ui.visuals();
    let frame = Frame::new()
        .fill(v.window_fill)
        .stroke(v.window_stroke)
        .corner_radius(v.window_corner_radius)
        .shadow(v.window_shadow)
        .inner_margin(Margin::same(size::PAGE_PAD as i8));
    let response = egui::Modal::new(id).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(size::DIALOG);
        ui.label(text(title, Type::Title).color(palette(ui).text));
        ui.add_space(space::S4);
        body(ui);
        ui.add_space(space::S6);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            yes = primary_button_accent(ui, confirm, accent).clicked();
            ui.add_space(space::S2);
            no = ghost_button(ui, "Cancel").clicked();
        });
    });
    (yes, !yes && (no || response.should_close()))
}
