//! Warna, tema, dan latar

use super::*;

pub(super) const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// (nama, latar, panel, teks, teks redup, aksen)
pub(super) const THEMES: [(&str, u32, u32, u32, u32, u32); 5] = [
    ("Terang", 0xfafafa, 0xffffff, 0x222222, 0x5f6368, 0x2563eb),
    ("Malam Biru", 0x1a1b26, 0x24283b, 0xc0caf5, 0x9aa5ce, 0x7aa2f7),
    ("Kutub", 0x2e3440, 0x3b4252, 0xeceff4, 0xd8dee9, 0x88c0d0),
    ("Lavender", 0x1e1e2e, 0x313244, 0xcdd6f4, 0xa6adc8, 0x89b4fa),
    ("Retro", 0x282828, 0x3c3836, 0xebdbb2, 0xbdae93, 0xfabd2f),
];

pub(super) fn mix(a: Color32, b: Color32, part: f32) -> Color32 {
    let c = |x: u8, y: u8| (x as f32 * (1.0 - part) + y as f32 * part).round() as u8;
    Color32::from_rgb(c(a.r(), b.r()), c(a.g(), b.g()), c(a.b(), b.b()))
}

pub(super) fn shadow(y: f32, blur: f32, alpha: u8) -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: vec2(0.0, y), blur, spread: 0.0, color: Color32::from_black_alpha(alpha) }
}

/// Bingkai kotak mengambang, seperti `.card` di konsep
pub(super) fn card_frame(style: &egui::Style) -> egui::Frame {
    let v = &style.visuals;
    egui::Frame {
        fill: v.faint_bg_color,
        stroke: v.widgets.noninteractive.bg_stroke,
        rounding: egui::Rounding::same(16.0),
        inner_margin: egui::Margin::symmetric(10.0, 6.0),
        outer_margin: egui::Margin::same(6.0),
        shadow: shadow(8.0, 26.0, 55),
    }
}

/// Gradasi melingkar di belakang semua kotak
pub(super) fn background(ctx: &egui::Context, index: usize) {
    let (_, bg, _, _, _, accent) = THEMES[index];
    let painter = ctx.layer_painter(egui::LayerId::background());
    let screen = ctx.screen_rect();
    painter.rect_filled(screen, 0.0, rgb(bg));
    let center = pos2(screen.left() + screen.width() * 0.55, screen.top() + screen.height() * 0.45);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, mix(rgb(bg), rgb(accent), 0.18));
    const STEPS: u32 = 64;
    for i in 0..=STEPS {
        let a = i as f32 / STEPS as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(center + vec2(a.cos() * screen.width() * 0.55, a.sin() * screen.height() * 0.7), rgb(bg));
    }
    for i in 1..=STEPS {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub(super) fn apply_theme(ctx: &egui::Context, index: usize) {
    let (_, bg, panel, text, muted, accent) = THEMES[index];
    let light = index == 0;
    ctx.set_theme(if light { egui::Theme::Light } else { egui::Theme::Dark });
    let mut v = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    let field = mix(rgb(panel), rgb(text), 0.08);
    let line = Stroke::new(1.0_f32, mix(rgb(panel), rgb(text), 0.12));
    v.panel_fill = Color32::TRANSPARENT;
    v.faint_bg_color = rgb(panel).gamma_multiply(0.9);
    v.window_fill = field;
    v.window_stroke = Stroke::new(1.0_f32, rgb(accent));
    v.window_rounding = egui::Rounding::same(14.0);
    v.menu_rounding = egui::Rounding::same(12.0);
    v.popup_shadow = shadow(18.0, 44.0, 150);
    v.window_shadow = shadow(18.0, 44.0, 130);
    v.extreme_bg_color = rgb(bg);
    v.selection.bg_fill = rgb(accent);
    v.selection.stroke = Stroke::new(1.0_f32, rgb(if light { 0xffffff } else { bg }));
    let w = &mut v.widgets;
    for (state, color) in [(&mut w.noninteractive, muted), (&mut w.inactive, text),
        (&mut w.hovered, text), (&mut w.active, text), (&mut w.open, text)] {
        state.bg_fill = field;
        state.weak_bg_fill = field;
        state.bg_stroke = line;
        state.fg_stroke.color = rgb(color);
        state.rounding = egui::Rounding::same(9.0);
    }
    w.hovered.bg_stroke = Stroke::new(1.0_f32, rgb(accent));
    w.open.bg_stroke = w.hovered.bg_stroke;
    ctx.set_visuals(v);
    ctx.tessellation_options_mut(|t| t.feathering_size_in_pixels = 1.4);
    ctx.style_mut(|s| {
        s.spacing.button_padding = vec2(7.0, 2.0);
        s.spacing.item_spacing = vec2(5.0, 4.0);
        s.spacing.interact_size.y = 21.0;
        s.spacing.icon_width = 14.0;
        for (style, size) in [(egui::TextStyle::Heading, 14.0), (egui::TextStyle::Body, 12.0),
            (egui::TextStyle::Button, 12.0), (egui::TextStyle::Small, 10.0)] {
            s.text_styles.insert(style, FontId::proportional(size));
        }
    });
}

/// Palet warna jendela submenu-kartu, diturunkan langsung dari `THEMES`
#[derive(Clone, Copy)]
pub(super) struct CardTheme {
    pub(super) light: bool,
    pub(super) pn: Color32,
    pub(super) tx: Color32,
    pub(super) ac: Color32,
    pub(super) on: Color32,
    pub(super) card: Color32,
    pub(super) ln: Color32,
    pub(super) inp: Color32,
    pub(super) note: Color32,
    pub(super) head_top: Color32,
    pub(super) head_bot: Color32,
    pub(super) res_bg: Color32,
    pub(super) go_bot: Color32,
    pub(super) swatch_line: Color32,
    pub(super) theme_on_bg: Color32,
}

impl CardTheme {
    pub(super) fn from_index(index: usize) -> Self {
        let (_, bg, panel, text, _, accent) = THEMES[index.min(THEMES.len() - 1)];
        let light = index == 0;
        let (bg, pn, tx, ac) = (rgb(bg), rgb(panel), rgb(text), rgb(accent));
        let on = if light { Color32::WHITE } else { bg };
        let card = if light { Color32::WHITE } else { mix(pn, tx, 0.10) };
        let ln = mix(pn, tx, 0.22);
        let inp = if light { rgb(0xe9ebf0) } else { mix(bg, Color32::BLACK, 0.25) };
        let note = mix(card, tx, 0.75);
        let head_top = mix(pn, ac, 0.26);
        let head_bot = mix(pn, ac, 0.10);
        let res_bg = mix(pn, ac, 0.18);
        let go_bot = mix(ac, Color32::BLACK, 0.20);
        let swatch_line = if light { Color32::from_black_alpha(32) } else { Color32::from_white_alpha(51) };
        let theme_on_bg = mix(card, ac, 0.16);
        Self { light, pn, tx, ac, on, card, ln, inp, note, head_top, head_bot, res_bg, go_bot, swatch_line, theme_on_bg }
    }
}
