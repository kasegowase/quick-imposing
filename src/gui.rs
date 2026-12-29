use crate::layout::{self, plan, Cfg, Kind};
use crate::{run, Mode, Opts, Res, MM};
use crate::stick::{self, Stick};
use crate::units::{self, Unit};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Stroke};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use pdfium_render::prelude::*;
use std::sync::{Mutex, OnceLock};

const PAPERS: &[(&str, f32, f32)] = &[
    ("Otomatis", 0.0, 0.0), ("A0", 841.0, 1189.0), ("A1", 594.0, 841.0), ("A2", 420.0, 594.0),
    ("A3", 297.0, 420.0), ("A3+", 320.0, 480.0), ("A3+ (330x483)", 330.0, 483.0), ("A4", 210.0, 297.0), ("A5", 148.0, 210.0),
    ("SRA3", 320.0, 450.0), ("SRA4", 225.0, 320.0), ("B2", 500.0, 707.0), ("B3", 353.0, 500.0),
    ("B4", 250.0, 353.0), ("B5", 176.0, 250.0), ("F4 / Folio", 210.0, 330.0),
    ("Letter", 215.9, 279.4), ("Legal", 215.9, 355.6), ("Tabloid", 279.4, 431.8),
    ("12x18 inci", 304.8, 457.2), ("13x19 inci", 330.2, 482.6), ("Plano 65x100", 650.0, 1000.0),
    ("Plano 79x109", 790.0, 1090.0),
];

const ITEMS: &[(&str, f32, f32)] = &[
    ("Ikut file", 0.0, 0.0), ("Kartu nama 90x55", 90.0, 55.0), ("ID card", 85.6, 54.0),
    ("A3", 297.0, 420.0), ("A4", 210.0, 297.0), ("A5", 148.0, 210.0), ("A6", 105.0, 148.0),
    ("B5", 176.0, 250.0), ("F4", 210.0, 330.0), ("DL flyer", 99.0, 210.0),
    ("Foto 2R", 60.0, 90.0), ("Foto 3R", 89.0, 127.0), ("Foto 4R", 102.0, 152.0),
    ("Foto 5R", 127.0, 178.0), ("Pas foto 2x3", 20.0, 30.0), ("Pas foto 3x4", 30.0, 40.0),
    ("Pas foto 4x6", 40.0, 60.0),
];

/// Ukuran buatan sendiri, disimpan per baris: nama|lebar|tinggi
type Sizes = Vec<(String, f32, f32)>;

fn sizes_path(kind: &str) -> PathBuf {
    config().with_file_name(format!("quick-imposing-{kind}.sizes"))
}

fn load_sizes(kind: &str) -> Sizes {
    std::fs::read_to_string(sizes_path(kind)).unwrap_or_default().lines().filter_map(|l| {
        let mut part = l.rsplitn(3, '|');
        let h = part.next()?.parse().ok()?;
        let w = part.next()?.parse().ok()?;
        Some((part.next()?.to_string(), w, h))
    }).collect()
}

fn save_sizes(kind: &str, sizes: &Sizes) {
    let text: String = sizes.iter().map(|(n, w, h)| format!("{n}|{w}|{h}\n")).collect();
    let path = sizes_path(kind);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, text);
}

/// Lebar panel kiri ("opsi") dan batas atas panel kanan ("film") mengikuti lebar jendela.
/// Di layar lebar (>= 1060 pt) semua ukuran tetap normal.
fn panel_widths(screen_w: f32) -> (bool, f32, f32) {
    if screen_w >= 1060.0 {
        return (false, 280.0, 360.0);
    }
    let t = ((screen_w - 640.0) / (1060.0 - 640.0)).clamp(0.0, 1.0);
    let opsi_w = 196.0 + t * (280.0 - 196.0);
    let film_max = (screen_w * 0.105).clamp(66.0, 150.0);
    (true, opsi_w, film_max)
}

/// Pilihan template atau ukuran custom. Mengembalikan true kalau berubah.
#[allow(clippy::too_many_arguments)]
fn size_picker(
    ui: &mut egui::Ui,
    title: &str,
    list: &[(&str, f32, f32)],
    w: &mut f32,
    h: &mut f32,
    custom: &mut bool,
    default: (f32, f32),
    en: bool,
    kind: &str,
    mine: &mut Sizes,
    new_name: &mut String,
) -> bool {
    let mut changed = false;
    let same = |a: f32, b: f32| (a - b).abs() < 0.05;
    let fits = |tw: f32, th: f32, w: f32, h: f32| (same(tw, w) && same(th, h)) || (same(th, w) && same(tw, h));
    let own = mine.iter().position(|t| fits(t.1, t.2, *w, *h));
    let current = match (own, list.iter().find(|t| fits(t.1, t.2, *w, *h))) {
        (Some(i), _) => mine[i].0.clone(),
        (None, Some(t)) if !*custom => tr(t.0, en),
        _ => "Custom".to_string(),
    };
    ui.label(title);
    let (compact, _, _) = panel_widths(ui.ctx().screen_rect().width());
    egui::ComboBox::from_id_salt(kind).selected_text(&current).width((ui.available_width() - if compact { 6.0 } else { 8.0 }).max(40.0)).show_ui(ui, |ui| {
        if ui.selectable_label(current == "Custom", "Custom...").clicked() {
            *custom = true;
            if *w <= 0.0 || *h <= 0.0 {
                (*w, *h) = default;
                changed = true;
            }
        }
        // ukuran sendiri tampil paling atas
        for (name, tw, th) in mine.iter() {
            if ui.selectable_label(current == *name, name).clicked() {
                *custom = false;
                (*w, *h) = (*tw, *th);
                changed = true;
            }
        }
        for &(name, tw, th) in list {
            let label = tr(name, en);
            if ui.selectable_label(current == label, &label).clicked() {
                *custom = false;
                (*w, *h) = (tw, th);
                changed = true;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        let drag = egui::DragValue::new(w).update_while_editing(false).range(0.0..=2000.0).unit();
        let edited_w = ui.add(drag).changed();
        ui.label("x");
        let drag = egui::DragValue::new(h).update_while_editing(false).range(0.0..=2000.0).unit();
        let edited_h = ui.add(drag).changed();
        if edited_w || edited_h {
            *custom = true;
            changed = true;
        }
        if ui.button(if en { "Rotate" } else { "Putar" }).clicked() {
            std::mem::swap(w, h);
            changed = true;
        }
    });
    if let Some(i) = own {
        if ui.small_button(if en { "Delete this size" } else { "Hapus ukuran ini" }).clicked() {
            mine.remove(i);
            save_sizes(kind, mine);
            *custom = true;
        }
    } else if current == "Custom" && *w > 0.0 && *h > 0.0 {
        ui.horizontal_wrapped(|ui| {
            let hint = if en { "Size name" } else { "Nama ukuran" };
            let edit_w = (ui.available_width() - if en { 66.0 } else { 56.0 }).clamp(56.0, 130.0);
            ui.add(egui::TextEdit::singleline(new_name).hint_text(hint).desired_width(edit_w));
            let name = new_name.replace('|', "-").trim().to_string();
            if ui.button(if en { "Save size" } else { "Simpan" }).clicked() && !name.is_empty() {
                mine.retain(|t| t.0 != name);
                mine.push((name, *w, *h));
                save_sizes(kind, mine);
                new_name.clear();
            }
        });
    }
    changed
}

/// Terjemahan nama template dan tema
fn tr(name: &str, en: bool) -> String {
    if !en {
        return name.to_string();
    }
    match name {
        "Ikut file" => "From file".into(),
        "Otomatis" => "Auto".into(),
        "Terang" => "Light".into(),
        "Malam Biru" => "Night Blue".into(),
        "Kutub" => "Polar".into(),
        _ => name.replace("Kartu nama", "Business card").replace("Pas foto", "ID photo")
            .replace("Foto", "Photo").replace("inci", "in"),
    }
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// (nama, latar, panel, teks, teks redup, aksen)
const THEMES: [(&str, u32, u32, u32, u32, u32); 5] = [
    ("Terang", 0xfafafa, 0xffffff, 0x222222, 0x5f6368, 0x2563eb),
    ("Malam Biru", 0x1a1b26, 0x24283b, 0xc0caf5, 0x9aa5ce, 0x7aa2f7),
    ("Kutub", 0x2e3440, 0x3b4252, 0xeceff4, 0xd8dee9, 0x88c0d0),
    ("Lavender", 0x1e1e2e, 0x313244, 0xcdd6f4, 0xa6adc8, 0x89b4fa),
    ("Retro", 0x282828, 0x3c3836, 0xebdbb2, 0xbdae93, 0xfabd2f),
];

fn mix(a: Color32, b: Color32, part: f32) -> Color32 {
    let c = |x: u8, y: u8| (x as f32 * (1.0 - part) + y as f32 * part).round() as u8;
    Color32::from_rgb(c(a.r(), b.r()), c(a.g(), b.g()), c(a.b(), b.b()))
}

fn shadow(y: f32, blur: f32, alpha: u8) -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: vec2(0.0, y), blur, spread: 0.0, color: Color32::from_black_alpha(alpha) }
}

/// Bingkai kotak mengambang, seperti `.card` di konsep
fn card_frame(style: &egui::Style) -> egui::Frame {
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
fn background(ctx: &egui::Context, index: usize) {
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

/// Pilihan bersegmen: semua tombol sama lebar, yang aktif berwarna aksen
fn seg<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str)]) -> bool {
    let mut changed = false;
    let (compact, opsi_w, _) = panel_widths(ui.ctx().screen_rect().width());
    let side_gap = if compact { 4.0 } else { 8.0 };
    let pad = if compact { 2.0 } else { 3.0 };
    let gap = if compact { 2.0 } else { 3.0 };
    let btn_h = if compact { 20.0 } else { 22.0 };
    let font = if compact {
        (9.5 + 2.5 * ((opsi_w - 196.0) / 84.0).clamp(0.0, 1.0)).clamp(9.5, 12.0)
    } else {
        12.0
    };
    let width = (ui.available_width() - side_gap).max(40.0);
    let n = items.len() as f32;
    egui::Frame::none()
        .fill(ui.visuals().extreme_bg_color)
        .rounding(if compact { 9.0 } else { 11.0 })
        .inner_margin(pad)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.spacing_mut().button_padding.x = if compact { 2.0 } else { 4.0 };
                let each = ((width - 2.0 * pad - gap * (n - 1.0)) / n).max(20.0);
                for &(item, label) in items {
                    let on = *value == item;
                    let color = if on { ui.visuals().selection.stroke.color } else { ui.visuals().widgets.inactive.fg_stroke.color };
                    let fill = if on { ui.visuals().selection.bg_fill } else { Color32::TRANSPARENT };
                    let button = egui::Button::new(egui::RichText::new(label).size(font).color(color))
                        .fill(fill)
                        .stroke(Stroke::NONE);
                    if ui.add_sized([each, btn_h], button).clicked() && !on {
                        *value = item;
                        changed = true;
                    }
                }
            });
        });
    changed
}

fn apply_theme(ctx: &egui::Context, index: usize) {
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
        s.spacing.button_padding = vec2(9.0, 3.0);
        s.spacing.item_spacing = vec2(6.0, 5.0);
        s.spacing.interact_size.y = 24.0;
    });
}

/// Baris menu selebar popup. `open`: Some kalau bisa dibuka ke bawah.
fn menu_row(ui: &mut egui::Ui, icon: &str, title: &str, open: Option<bool>) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), egui::Sense::click());
    let v = ui.visuals();
    let line = if response.hovered() || open == Some(true) {
        Stroke::new(1.0_f32, v.selection.bg_fill)
    } else {
        v.widgets.noninteractive.bg_stroke
    };
    let (accent, text) = (v.selection.bg_fill, v.widgets.inactive.fg_stroke.color);
    let painter = ui.painter();
    painter.rect(rect, 9.0, v.extreme_bg_color, line);
    let spot = pos2(rect.left() + 18.0, rect.center().y);
    if icon.is_empty() {
        for (x, y) in [(-4.0, -4.0), (1.0, -4.0), (-4.0, 1.0), (1.0, 1.0)] {
            painter.rect_filled(Rect::from_min_size(spot + vec2(x, y), vec2(3.5, 3.5)), 0.5, accent);
        }
    } else {
        painter.text(spot, Align2::CENTER_CENTER, icon, FontId::proportional(13.0), accent);
    }
    painter.text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(13.0), text);
    if let Some(open) = open {
        let c = pos2(rect.right() - 14.0, rect.center().y);
        let points = if open {
            vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
        } else {
            vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
        };
        painter.add(egui::Shape::convex_polygon(points, accent, Stroke::NONE));
    }
    response.clicked()
}

/// Kartu bernomor di panel kiri
fn card(ui: &mut egui::Ui, number: usize, title: &str, id: &str, open: bool, body: impl FnOnce(&mut egui::Ui)) {
    let (compact, opsi_w, _) = panel_widths(ui.ctx().screen_rect().width());
    let s = if compact { ((opsi_w - 196.0) / 84.0).clamp(0.0, 1.0) } else { 1.0 };
    let mut frame = card_frame(ui.style());
    frame.outer_margin = egui::Margin::symmetric(0.0, if compact { 2.5 } else { 3.0 });
    frame.inner_margin = egui::Margin::symmetric(if compact { 8.0 } else { 14.0 }, if compact { 4.0 } else { 6.0 });
    frame.rounding = egui::Rounding::same(if compact { 10.0 } else { 12.0 });
    frame.shadow = shadow(3.0, 10.0, 45);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), ui.make_persistent_id(id), open);
        let row_h = if compact { 20.0 } else { 24.0 };
        let (rect, click) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), egui::Sense::click());
        if click.clicked() {
            state.toggle(ui);
        }
        let v = ui.visuals();
        let (badge, ink) = if state.is_open() {
            (v.selection.bg_fill, v.selection.stroke.color)
        } else {
            (v.window_fill, v.selection.bg_fill)
        };
        let text = v.widgets.inactive.fg_stroke.color;
        let muted = v.widgets.noninteractive.fg_stroke.color;
        let badge_r = if compact { 9.0 } else { 11.0 };
        let num_font = if compact { 9.5 } else { 11.0 };
        let title_x = if compact { 24.0 } else { 31.0 };
        let title_font = if compact { 11.5 + 2.5 * s } else { 14.0 };
        let center = pos2(rect.left() + badge_r, rect.center().y);
        ui.painter().circle_filled(center, badge_r, badge);
        ui.painter().text(center, Align2::CENTER_CENTER, number.to_string(), FontId::proportional(num_font), ink);
        ui.painter().text(pos2(rect.left() + title_x, rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(title_font), text);
        let c = pos2(rect.right() - if compact { 8.0 } else { 10.0 }, rect.center().y);
        let points = if state.is_open() {
            vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
        } else {
            vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
        };
        ui.painter().add(egui::Shape::convex_polygon(points, muted, Stroke::NONE));
        let body_font = if compact { 10.0 + 2.0 * s } else { 12.0 };
        state.show_body_unindented(ui, |ui| {
            for style in [egui::TextStyle::Body, egui::TextStyle::Button] {
                ui.style_mut().text_styles.insert(style, FontId::proportional(body_font));
            }
            if compact {
                ui.spacing_mut().button_padding = vec2(5.0, 2.0);
                ui.spacing_mut().item_spacing = vec2(3.5, 3.5);
                ui.spacing_mut().interact_size = vec2(32.0, 20.0);
            }
            ui.add_space(if compact { 2.0 } else { 4.0 });
            body(ui);
            ui.add_space(if compact { 2.0 } else { 4.0 });
        });
    });
}

/// Isian nomor dan teks, dipakai tab Halaman dan Ujung kertas
fn stick_form(ui: &mut egui::Ui, s: &mut Stick, en: bool, ct: CardTheme) {
    let t = |id: &'static str, english: &'static str| if en { english } else { id };
    let int = |ui: &mut egui::Ui, v: &mut usize, min: usize| {
        ui.add(egui::DragValue::new(v).update_while_editing(false).range(min..=9_999_999));
    };
    card_checkbox(ui, ct, &mut s.numbering, t("Pakai nomor", "Add numbers"));
    egui::Grid::new("stick_grid").num_columns(2).show(ui, |ui| {
        if s.numbering {
            for (label, v) in [(t("Nomor pertama", "First number"), &mut s.start),
                (t("Digit (nol di depan)", "Digits (leading zeros)"), &mut s.digits),
                (t("Ulangi tiap nomor", "Repeat each number"), &mut s.repeat),
                (t("Lalu naik", "Then increase by"), &mut s.step)] {
                ui.label(label);
                int(ui, v, 1);
                ui.end_row();
            }
        }
        for (label, v) in [(t("Teks sebelum", "Text before"), &mut s.before), (t("Teks sesudah", "Text after"), &mut s.after)] {
            ui.label(label);
            ui.add(
                egui::TextEdit::singleline(v)
                    .desired_width(108.0)
                    .margin(egui::Margin::symmetric(8.0, 5.0)),
            );
            ui.end_row();
        }
        ui.label(t("Tiap berapa halaman", "Every N pages"));
        int(ui, &mut s.every, 1);
        ui.end_row();
        ui.label("Font");
        egui::ComboBox::from_id_salt("font").selected_text(stick::FONTS[s.font]).show_ui(ui, |ui| {
            for (i, name) in stick::FONTS.iter().enumerate() {
                ui.selectable_value(&mut s.font, i, *name);
            }
        });
        ui.end_row();
        ui.label(t("Ukuran huruf", "Font size"));
        ui.add(egui::DragValue::new(&mut s.size).update_while_editing(false).range(4.0..=200.0).suffix(" pt"));
        ui.end_row();
    });
    card_checkbox(ui, ct, &mut s.registration, t("Warna registrasi", "Registration colour"));
    egui::Grid::new("posisi_grid").num_columns(3).show(ui, |ui| {
        let names = [t("Atas kiri", "Top left"), t("Atas tengah", "Top centre"), t("Atas kanan", "Top right"),
            t("Bawah kiri", "Bottom left"), t("Bawah tengah", "Bottom centre"), t("Bawah kanan", "Bottom right")];
        for (i, name) in names.into_iter().enumerate() {
            ui.radio_value(&mut s.anchor, i, name);
            if i % 3 == 2 {
                ui.end_row();
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("X");
        ui.add(egui::DragValue::new(&mut s.x).update_while_editing(false).range(-1000.0..=1000.0).unit());
        ui.label("Y");
        ui.add(egui::DragValue::new(&mut s.y).update_while_editing(false).range(-1000.0..=1000.0).unit());
    });
    ui.horizontal(|ui| {
        ui.label(t("Dari", "From"));
        int(ui, &mut s.from, 1);
        ui.label(t("sampai (0 = akhir)", "to (0 = last)"));
        int(ui, &mut s.to, 0);
    });
    ui.horizontal(|ui| {
        for (i, name) in [t("Semua", "All"), t("Ganjil", "Odd"), t("Genap", "Even")].into_iter().enumerate() {
            ui.radio_value(&mut s.parity, i, name);
        }
    });
}

/// (nomor hasil imposisi, lembar, resolusi)
type Key = (u32, usize, u32);

/// Posisi atas tiap varian logo di file SVG, urut sesuai THEMES
const LOGO_TOP: [f32; 5] = [0.0, 276.217, 532.907, 800.913, 1081.898];

fn logos() -> [std::sync::Arc<[u8]>; 5] {
    let svg = include_str!("../assets/logo.svg");
    LOGO_TOP.map(|top| svg.replacen("VIEWBOX", &format!("42 {} 942 170", top + 15.0), 1).into_bytes().into())
}

fn thumb_file() -> PathBuf {
    config().with_file_name("quick-imposing-thumb")
}

fn unit_file() -> PathBuf {
    config().with_file_name("quick-imposing-unit")
}

/// Penanda cek update otomatis dimatikan
fn update_off() -> PathBuf {
    config().with_file_name("quick-imposing-noupdate")
}

fn preset_dir() -> PathBuf {
    config().with_file_name("quick-imposing-presets")
}

fn list_presets() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(preset_dir()).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().into_string().ok()?.strip_suffix(".preset").map(String::from))
        .collect();
    names.sort();
    names
}

/// Nilai sebuah kunci di file preset
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' '))
}

const KINDS: [Kind; 5] = [Kind::Nup, Kind::Repeat, Kind::Saddle, Kind::Perfect, Kind::Stack];

struct App {
    logos: [std::sync::Arc<[u8]>; 5],
    version: u32,
    cache: HashMap<Key, Option<egui::TextureHandle>>, // None = gagal
    pending: Option<Key>,
    tx: Sender<(Key, Result<egui::ColorImage, String>)>,
    rx: Receiver<(Key, Result<egui::ColorImage, String>)>,
    input: Option<PathBuf>,
    src: (f32, f32),
    pages: usize,
    kind: Kind,
    custom_paper: bool,
    custom_item: bool,
    cols: usize,
    rows: usize,
    auto_grid: bool,
    gap: f32,
    saddle_gap: f32,
    section: usize,
    numbers: bool,
    scroll: f32,
    zoom: f32,
    pzoom: f32,
    o: Opts,
    en: bool,
    theme: usize,
    bars: [f32; 2], // lebar baris tombol, untuk rata tengah
    status: String,
    dirty: bool,
    ready: bool,
    sheet: usize,
    margins: [f32; 4], // atas, bawah, kiri, kanan
    file_pages: usize,
    spine: f32,
    qty: usize,
    waste: f32,
    preset_name: String,
    presets: Vec<String>,
    confirm_delete: Option<String>,
    tools: bool,
    sizes: [Sizes; 2],
    size_names: [String; 2],
    updater: crate::update::Updater,
    tile_open: bool,
    tile: (f32, f32, f32),
    stick: Stick,
    number_open: bool,
    number_tab: usize,
    sheet_on: bool,
    sheet_stick: Stick,
    stamp_page: usize,
    stamp: Option<(PathBuf, Stick, usize, egui::TextureHandle)>,
    numbered_from: Option<PathBuf>, // file asli sebelum diberi nomor
    thumb_width: f32,
    thumbs: HashMap<usize, Option<egui::TextureHandle>>,
    thumb_busy: bool,
    thumb_tx: Sender<(u32, usize, Result<egui::ColorImage, String>)>,
    thumb_rx: Receiver<(u32, usize, Result<egui::ColorImage, String>)>,
    menu: bool,
    preset_open: bool,
    settings_open: bool,
    menu_anchor: Rect,
    link: bool, // margin keempat sisi disamakan
    focus: Option<egui::Id>,
    both: bool, // tampilkan depan dan belakang sekaligus
    page_sizes: Vec<(f32, f32)>,
    bleed_status: String,
    gen_busy: bool,
    gen_tx: Sender<(u32, Result<PathBuf, String>)>,
    gen_rx: Receiver<(u32, Result<PathBuf, String>)>,
    ready_pdf: Option<PathBuf>,
    stale_pdfs: Vec<PathBuf>,
    numbered_tmp: Option<PathBuf>,
    stamp_seq: u32,
    stamp_busy: bool,
    stamp_key: Option<(u32, PathBuf, Stick, usize)>,
    stamp_tx: Sender<(u32, PathBuf, Stick, usize, Result<egui::ColorImage, String>)>,
    stamp_rx: Receiver<(u32, PathBuf, Stick, usize, Result<egui::ColorImage, String>)>,
    applied_theme: Option<usize>,
    footer_h: [f32; 2], // tinggi isi kartu export dan nav di footer gabungan
}

/// Cetak lama sebuah langkah ke terminal saat selesai
struct Timer(&'static str, std::time::Instant);

impl Drop for Timer {
    fn drop(&mut self) {
        eprintln!("[waktu] {}: {} ms", self.0, self.1.elapsed().as_millis());
    }
}

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("imposisi-{}", std::process::id()))
}

/// Pindahkan file/folder pengaturan lama dari ~/.config ke ~/.config/quick-imposing
#[cfg(not(windows))]
fn migrate_config(old_dir: &Path, new_dir: &Path) {
    let names = [
        "quick-imposing.conf",
        "quick-imposing-noupdate",
        "quick-imposing-presets",
        "quick-imposing-unit",
        "quick-imposing-thumb",
        "quick-imposing-kertas.sizes",
        "quick-imposing-jadi.sizes",
    ];
    for name in names {
        let old = old_dir.join(name);
        let new = new_dir.join(name);
        if old.exists() && !new.exists() {
            let _ = std::fs::rename(&old, &new);
        }
    }
}

/// Windows: %APPDATA%\quick-imposing, lainnya: ~/.config/quick-imposing
fn config() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        #[cfg(windows)]
        let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("quick-imposing");
        #[cfg(not(windows))]
        let dir = {
            let base = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config");
            let sub = base.join("quick-imposing");
            let _ = std::fs::create_dir_all(&sub);
            migrate_config(&base, &sub);
            sub
        };
        let _ = std::fs::create_dir_all(&dir);
        dir.join("quick-imposing.conf")
    }).clone()
}

/// Palet warna jendela submenu-kartu, diturunkan langsung dari `THEMES`
#[derive(Clone, Copy)]
struct CardTheme {
    light: bool,
    pn: Color32,
    tx: Color32,
    ac: Color32,
    on: Color32,
    card: Color32,
    ln: Color32,
    inp: Color32,
    note: Color32,
    head_top: Color32,
    head_bot: Color32,
    res_bg: Color32,
    go_bot: Color32,
    swatch_line: Color32,
    theme_on_bg: Color32,
}

impl CardTheme {
    fn from_index(index: usize) -> Self {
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

#[derive(Clone, Copy)]
enum WinIcon {
    Settings,
    Preset,
    Tile,
    Estimate,
    Number,
}

/// Titik sudut poligon kotak dengan sudut membulat (hanya atas atau keempat sudut)
fn rounded_pts(r: Rect, rad: f32, all_corners: bool) -> Vec<egui::Pos2> {
    let rad = rad.min(r.width() * 0.5).min(r.height() * 0.5).max(0.0);
    let segs = 8usize;
    let mut pts = Vec::with_capacity(segs * 4 + 4);
    let arc = |pts: &mut Vec<egui::Pos2>, c: egui::Pos2, a0: f32, a1: f32| {
        for i in 0..=segs {
            let a = a0 + (a1 - a0) * (i as f32 / segs as f32);
            pts.push(pos2(c.x + a.cos() * rad, c.y + a.sin() * rad));
        }
    };
    let pi = std::f32::consts::PI;
    arc(&mut pts, pos2(r.left() + rad, r.top() + rad), pi, 1.5 * pi);
    arc(&mut pts, pos2(r.right() - rad, r.top() + rad), 1.5 * pi, 2.0 * pi);
    if all_corners {
        arc(&mut pts, pos2(r.right() - rad, r.bottom() - rad), 0.0, 0.5 * pi);
        arc(&mut pts, pos2(r.left() + rad, r.bottom() - rad), 0.5 * pi, pi);
    } else {
        pts.push(pos2(r.right(), r.bottom()));
        pts.push(pos2(r.left(), r.bottom()));
    }
    pts
}

/// Bentuk gradasi vertikal dengan sudut membulat (atas saja atau semua sudut)
fn vgrad_shape(r: Rect, rad: f32, all_corners: bool, top: Color32, bot: Color32) -> egui::Shape {
    let pts = rounded_pts(r, rad, all_corners);
    if pts.len() < 3 {
        return egui::Shape::Noop;
    }
    let h = r.height().max(1.0);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(r.center(), mix(top, bot, 0.5));
    for p in &pts {
        let t = ((p.y - r.top()) / h).clamp(0.0, 1.0);
        mesh.colored_vertex(*p, mix(top, bot, t));
    }
    let n = pts.len() as u32;
    for i in 1..=n {
        let next = if i == n { 1 } else { i + 1 };
        mesh.add_triangle(0, i, next);
    }
    egui::Shape::mesh(mesh)
}

/// Isi gradasi vertikal dengan sudut membulat (atas saja atau semua sudut)
fn paint_vgrad(painter: &egui::Painter, r: Rect, rad: f32, all_corners: bool, top: Color32, bot: Color32) {
    painter.add(vgrad_shape(r, rad, all_corners, top, bot));
}

/// Potong poligon konveks dengan setengah-bidang f(p) <= 0 (Sutherland-Hodgman)
fn clip_halfplane(poly: &[egui::Pos2], f: impl Fn(egui::Pos2) -> f32) -> Vec<egui::Pos2> {
    let mut out = Vec::with_capacity(poly.len() + 2);
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (fa, fb) = (f(a), f(b));
        let (ina, inb) = (fa <= 0.0, fb <= 0.0);
        if ina {
            out.push(a);
        }
        if ina != inb {
            let t = fa / (fa - fb);
            out.push(pos2(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
        }
    }
    out
}

/// Gambar bintang 5 sudut dengan mesh agar rapi di semua font/OS
fn paint_star(painter: &egui::Painter, c: egui::Pos2, outer: f32, inner: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, color);
    for i in 0..10 {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * (std::f32::consts::TAU / 10.0);
        let r = if i % 2 == 0 { outer } else { inner };
        mesh.colored_vertex(pos2(c.x + a.cos() * r, c.y + a.sin() * r), color);
    }
    for i in 1..=10u32 {
        let next = if i == 10 { 1 } else { i + 1 };
        mesh.add_triangle(0, i, next);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Ikon vektor pada badge kepala jendela
fn draw_win_icon(painter: &egui::Painter, c: egui::Pos2, icon: WinIcon, color: Color32) {
    match icon {
        WinIcon::Settings => {
            painter.circle_stroke(c, 5.0, Stroke::new(2.2_f32, color));
            for i in 0..8 {
                let a = i as f32 * (std::f32::consts::TAU / 8.0);
                let dir = vec2(a.cos(), a.sin());
                painter.line_segment([c + dir * 5.2, c + dir * 8.1], Stroke::new(2.6_f32, color));
            }
        }
        WinIcon::Preset => {
            paint_star(painter, c + vec2(0.0, 0.5), 8.2, 3.6, color);
        }
        WinIcon::Tile => {
            let s = 5.4;
            let g = 1.4;
            for (dx, dy) in [(-g - s, -g - s), (g, -g - s), (-g - s, g), (g, g)] {
                painter.rect_filled(Rect::from_min_size(c + vec2(dx, dy), vec2(s, s)), 1.2, color);
            }
        }
        WinIcon::Estimate => {
            let st = Stroke::new(2.1_f32, color);
            let p0 = c + vec2(5.2, -6.2);
            let p1 = c + vec2(-5.2, -6.2);
            let p2 = c + vec2(1.4, 0.0);
            let p3 = c + vec2(-5.2, 6.2);
            let p4 = c + vec2(5.2, 6.2);
            painter.line_segment([p0, p1], st);
            painter.line_segment([p1, p2], st);
            painter.line_segment([p2, p3], st);
            painter.line_segment([p3, p4], st);
        }
        WinIcon::Number => {
            let st = Stroke::new(2.0_f32, color);
            painter.line_segment([c + vec2(-2.2, -6.5), c + vec2(-3.6, 6.5)], st);
            painter.line_segment([c + vec2(3.6, -6.5), c + vec2(2.2, 6.5)], st);
            painter.line_segment([c + vec2(-6.5, -2.5), c + vec2(6.5, -2.5)], st);
            painter.line_segment([c + vec2(-6.5, 2.5), c + vec2(6.5, 2.5)], st);
        }
    }
}

/// Garis bayangan dalam halus di sisi atas bidang cekung (input / seg)
fn paint_inset_top(painter: &egui::Painter, rect: Rect, inset_x: f32, light: bool) {
    let alpha = if light { 24 } else { 70 };
    painter.line_segment(
        [pos2(rect.left() + inset_x, rect.top() + 1.0), pos2(rect.right() - inset_x, rect.top() + 1.0)],
        Stroke::new(1.0_f32, Color32::from_black_alpha(alpha)),
    );
}

/// Gaya kolom input di dalam kartu (DragValue / TextEdit)
fn card_input_style(ui: &mut egui::Ui, ct: CardTheme) {
    let v = ui.visuals_mut();
    v.extreme_bg_color = ct.inp;
    let states = [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open];
    for st in states {
        st.bg_fill = ct.inp;
        st.weak_bg_fill = ct.inp;
        st.fg_stroke.color = ct.tx;
        st.rounding = egui::Rounding::same(9.0);
        st.expansion = 0.0;
    }
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, ct.ln);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ct.ac);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ct.ac);
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, ct.ac);
    v.selection.bg_fill = ct.ac;
    v.selection.stroke = Stroke::new(1.0_f32, ct.on);
    ui.spacing_mut().button_padding = vec2(10.0, 5.0);
    ui.spacing_mut().interact_size.y = 28.0;
}

/// Checkbox bergaya kartu dengan sudut kotak membulat dan warna aksen saat aktif
fn card_checkbox(ui: &mut egui::Ui, ct: CardTheme, checked: &mut bool, label: &str) -> egui::Response {
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        for st in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            st.rounding = egui::Rounding::same(4.0);
        }
        if *checked {
            v.widgets.inactive.bg_fill = ct.ac;
            v.widgets.inactive.weak_bg_fill = ct.ac;
            v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, ct.ac);
            v.widgets.inactive.fg_stroke.color = ct.on;
            v.widgets.hovered.bg_fill = mix(ct.ac, Color32::WHITE, 0.12);
            v.widgets.hovered.weak_bg_fill = mix(ct.ac, Color32::WHITE, 0.12);
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ct.ac);
            v.widgets.hovered.fg_stroke.color = ct.on;
            v.widgets.active.bg_fill = ct.ac;
            v.widgets.active.weak_bg_fill = ct.ac;
            v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ct.ac);
            v.widgets.active.fg_stroke.color = ct.on;
        }
        ui.checkbox(checked, egui::RichText::new(label).color(ct.tx))
    }).inner
}

/// Kotak kartu berbayang di dalam jendela submenu
fn card_box(ui: &mut egui::Ui, ct: CardTheme, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(ct.card)
        .stroke(Stroke::new(1.0_f32, ct.ln))
        .rounding(12.0)
        .inner_margin(12.0)
        .shadow(shadow(4.0, 10.0, 51))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 9.0;
            body(ui);
        });
}

/// Judul bagian di dalam kartu dengan garis aksen kiri (4×16)
fn card_h3(ui: &mut egui::Ui, ct: CardTheme, title: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (bar, _) = ui.allocate_exact_size(vec2(4.0, 16.0), egui::Sense::hover());
        ui.painter().rect_filled(bar, 2.0, ct.ac);
        ui.label(egui::RichText::new(title).size(15.0).strong().color(ct.tx));
    });
}

/// Kotak hasil aksen (.res)
fn res_box(ui: &mut egui::Ui, ct: CardTheme, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(ct.res_bg)
        .stroke(Stroke::new(1.0_f32, ct.ac))
        .rounding(12.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                body(ui);
            });
        });
}

/// Baris form `.f`: label di kiri, DragValue rata kanan di dalam kolom cekung
fn card_drag_row(ui: &mut egui::Ui, ct: CardTheme, label: &str, widget: impl egui::Widget) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(13.0).color(ct.tx));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let resp = ui.add_sized([94.0, 28.0], widget);
            paint_inset_top(ui.painter(), resp.rect, 6.0, ct.light);
        });
    });
}

/// Baris ringkasan `.f`: label di kiri, angka tebal di kanan
fn card_kv_row(ui: &mut egui::Ui, ct: CardTheme, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(13.0).color(ct.tx));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).size(13.5).strong().color(ct.tx));
        });
    });
}

/// Tombol segmen gaya kartu; mengembalikan Some(indeks) saat pilihan berubah
fn win_seg_idx(ui: &mut egui::Ui, ct: CardTheme, current: usize, labels: &[&str]) -> Option<usize> {
    let mut picked = None;
    let avail = ui.available_width().max(60.0);
    let n = labels.len().max(1) as f32;
    let pad = 4.0;
    let gap = 3.0;
    let res = egui::Frame::none()
        .fill(ct.inp)
        .rounding(11.0)
        .inner_margin(pad)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.spacing_mut().button_padding = vec2(4.0, 0.0);
                ui.visuals_mut().widgets.hovered.expansion = 0.0;
                ui.visuals_mut().widgets.active.expansion = 0.0;
                let each = ((avail - 2.0 * pad - gap * (n - 1.0)) / n).max(24.0);
                for (i, &label) in labels.iter().enumerate() {
                    let on = i == current;
                    let text = if on {
                        egui::RichText::new(label).size(13.0).strong().color(ct.on)
                    } else {
                        egui::RichText::new(label).size(13.0).color(ct.tx)
                    };
                    let sh_idx = ui.painter().add(egui::Shape::Noop);
                    let fill = if on { ct.ac } else { Color32::TRANSPARENT };
                    let btn = egui::Button::new(text).fill(fill).stroke(Stroke::NONE).rounding(8.0);
                    let resp = ui.add_sized([each, 28.0], btn);
                    if on {
                        ui.painter().set(sh_idx, shadow(3.0, 8.0, 85).as_shape(resp.rect, egui::Rounding::same(8.0)));
                    } else if resp.hovered() {
                        ui.painter().set(sh_idx, egui::Shape::rect_filled(resp.rect, 8.0, mix(ct.inp, ct.tx, 0.08)));
                    }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
                        picked = Some(i);
                    }
                }
            });
        });
    paint_inset_top(ui.painter(), res.response.rect, 8.0, ct.light);
    picked
}

/// Tombol utama bergradasi aksen (.go)
fn go_button(ui: &mut egui::Ui, ct: CardTheme, label: &str, full_width: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(13.5), ct.on);
    let w = if full_width { ui.available_width() } else { (galley.size().x + 32.0).max(76.0) };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 34.0), egui::Sense::click());
    let (top, bot) = if resp.is_pointer_button_down_on() {
        (mix(ct.ac, Color32::BLACK, 0.08), mix(ct.go_bot, Color32::BLACK, 0.12))
    } else if resp.hovered() {
        (mix(ct.ac, Color32::WHITE, 0.12), ct.ac)
    } else {
        (ct.ac, ct.go_bot)
    };
    ui.painter().add(shadow(4.0, 10.0, 68).as_shape(rect, egui::Rounding::same(9.0)));
    paint_vgrad(ui.painter(), rect, 9.0, true, top, bot);
    let dy = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    let pos = pos2(rect.center().x - galley.size().x * 0.5, rect.center().y - galley.size().y * 0.5 + dy);
    ui.painter().galley(pos, galley, ct.on);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Tombol sekunder bergaya kotak cekung di dalam kartu
fn card_sec_button(ui: &mut egui::Ui, ct: CardTheme, label: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(13.0), ct.tx);
    let w = (galley.size().x + 26.0).max(76.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 34.0), egui::Sense::click());
    let (fill, stroke) = if resp.hovered() {
        (mix(ct.inp, ct.ac, 0.10), Stroke::new(1.0_f32, ct.ac))
    } else {
        (ct.inp, Stroke::new(1.0_f32, ct.ln))
    };
    ui.painter().rect(rect, 9.0, fill, stroke);
    let pos = pos2(rect.center().x - galley.size().x * 0.5, rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(pos, galley, ct.tx);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Kotak pilihan tema dengan potongan diagonal (135°, bg 55% / aksen 45%)
fn theme_swatch(ui: &mut egui::Ui, ct: CardTheme, each: f32, bg_hex: u32, ac_hex: u32, label: &str, selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(each, 58.0), egui::Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect(rect, 10.0, ct.theme_on_bg, Stroke::new(2.0_f32, ct.ac));
    } else if resp.hovered() {
        painter.rect(rect, 10.0, mix(ct.card, ct.ac, 0.08), Stroke::new(2.0_f32, mix(ct.card, ct.ac, 0.35)));
    }
    let swatch = Rect::from_min_size(pos2(rect.left() + 5.0, rect.top() + 5.0), vec2((rect.width() - 10.0).max(16.0), 30.0));
    painter.add(shadow(3.0, 7.0, 85).as_shape(swatch, egui::Rounding::same(7.0)));
    let poly = rounded_pts(swatch, 7.0, true);
    let cut = 0.55 * (swatch.width() + swatch.height());
    let d = |p: egui::Pos2| (p.x - swatch.left()) + (p.y - swatch.top()) - cut;
    let p_bg = clip_halfplane(&poly, |p| d(p));
    let p_ac = clip_halfplane(&poly, |p| -d(p));
    if p_bg.len() >= 3 {
        painter.add(egui::Shape::convex_polygon(p_bg, rgb(bg_hex), Stroke::NONE));
    }
    if p_ac.len() >= 3 {
        painter.add(egui::Shape::convex_polygon(p_ac, rgb(ac_hex), Stroke::NONE));
    }
    painter.rect(swatch, 7.0, Color32::TRANSPARENT, Stroke::new(1.0_f32, ct.swatch_line));
    let txt_color = if selected { ct.tx } else { ct.note };
    painter.text(pos2(rect.center().x, swatch.bottom() + 11.0), Align2::CENTER_CENTER, label, FontId::proportional(11.0), txt_color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Kerangka jendela submenu mengambang dengan kepala gradasi aksen dan kartu berbayang
fn tool_window(
    ctx: &egui::Context,
    title: &str,
    id: Option<&str>,
    icon: WinIcon,
    ct: CardTheme,
    open: &mut bool,
    width: f32,
    default_pos: egui::Pos2,
    scroll: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    let mut win_open = *open;
    let frame = egui::Frame::none()
        .fill(ct.pn)
        .stroke(Stroke::new(1.0_f32, ct.ln))
        .rounding(14.0)
        .inner_margin(0.0)
        .outer_margin(0.0)
        .shadow(shadow(24.0, 48.0, 119));
    let mut window = egui::Window::new(title)
        .title_bar(false)
        .frame(frame)
        .open(&mut win_open)
        .collapsible(false)
        .resizable(false)
        .default_width(width)
        .default_pos(default_pos);
    if let Some(id) = id {
        window = window.id(egui::Id::new(id));
    }
    window.show(ctx, |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        // Kepala jendela (header) berwarna gradasi aksen
        let head_h = 54.0;
        let (head_rect, _) = ui.allocate_exact_size(vec2(width, head_h), egui::Sense::hover());
        let bg_slot = ui.painter().add(egui::Shape::Noop);
        let sep_slot = ui.painter().add(egui::Shape::Noop);
        // Badge ikon aksen di kiri (30×30)
        let badge = Rect::from_min_size(pos2(head_rect.left() + 14.0, head_rect.center().y - 15.0), vec2(30.0, 30.0));
        ui.painter().add(shadow(4.0, 10.0, 68).as_shape(badge, egui::Rounding::same(9.0)));
        ui.painter().rect_filled(badge, 9.0, ct.ac);
        draw_win_icon(ui.painter(), badge.center(), icon, ct.on);
        // Judul jendela
        ui.painter().text(
            pos2(badge.right() + 10.0, head_rect.center().y),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(17.0),
            ct.tx,
        );
        // Isi jendela dalam padding 12px dengan jarak antar kartu 10px
        let max_h = (ctx.screen_rect().height() - 78.0).max(180.0);
        let render_body = |ui: &mut egui::Ui| {
            egui::Frame::none()
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.set_width((width - 24.0).max(120.0));
                    ui.spacing_mut().item_spacing = vec2(6.0, 10.0);
                    body(ui);
                });
        };
        if scroll {
            egui::ScrollArea::vertical().max_height(max_h).show(ui, render_body);
        } else {
            render_body(ui);
        }
        // Gradasi header, garis bawah, dan tombol × mengikuti lebar aktual jendela (tanpa garis putih atas)
        let real_w = ui.min_rect().width().max(head_rect.width()).max(width);
        let full_head = Rect::from_min_max(head_rect.min, pos2(head_rect.left() + real_w, head_rect.bottom()));
        let inner_head = Rect::from_min_max(
            pos2(full_head.left() + 1.0, full_head.top() + 1.0),
            pos2(full_head.right() - 1.0, full_head.bottom()),
        );
        ui.painter().set(bg_slot, vgrad_shape(inner_head, 13.0, false, ct.head_top, ct.head_bot));
        ui.painter().set(
            sep_slot,
            egui::Shape::line_segment(
                [pos2(inner_head.left(), full_head.bottom()), pos2(inner_head.right(), full_head.bottom())],
                Stroke::new(1.0_f32, ct.ln),
            ),
        );
        let close_rect = Rect::from_center_size(pos2(full_head.right() - 26.0, full_head.center().y), vec2(26.0, 26.0));
        let close_resp = ui.interact(close_rect, ui.id().with("win_close"), egui::Sense::click());
        if close_resp.hovered() {
            ui.painter().rect_filled(close_rect, 6.0, mix(ct.head_top, ct.tx, 0.12));
        }
        ui.painter().text(close_rect.center(), Align2::CENTER_CENTER, "×", FontId::proportional(20.0), ct.tx);
        if close_resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *open = false;
        }
    });
    if !win_open {
        *open = false;
    }
}

impl App {
    fn new() -> Self {
        let saved = std::fs::read_to_string(config()).unwrap_or_default();
        units::set(std::fs::read_to_string(unit_file()).ok().and_then(|u| u.trim().parse().ok()).unwrap_or(0));
        let (tx, rx) = channel();
        let (thumb_tx, thumb_rx) = channel();
        let (gen_tx, gen_rx) = channel();
        let (stamp_tx, stamp_rx) = channel();
        Self {
            version: 0, cache: HashMap::new(), pending: None, tx, rx,
            input: None, src: (148.0, 210.0), pages: 16, kind: Kind::Nup,
            custom_paper: true, custom_item: false, cols: 2, rows: 2, auto_grid: true, gap: 4.0,
            saddle_gap: 0.0, section: 16, numbers: false, scroll: 0.0, pzoom: 1.0,
            zoom: saved.split_whitespace().nth(2).and_then(|z| z.parse().ok()).unwrap_or(1.3),
            o: Opts { width: 480.0, height: 320.0, item_w: 0.0, item_h: 0.0, stretch: false,
                bleed: 0.0, make_bleed: false, margin: 8.0, marks: true, mirror: false, section: 0, num_on: false, num_start: 1, num_count: 100, num_digits: 4,
                num_x: 5.0, num_y: 5.0, num_size: 10.0, num_label: true, part: 0, cover_single: false, spine: 0.0, duplex: false, from: 1, to: 0, reg: false, colorbar: false, info: false, up: 0, margin_top: None, margin_bottom: None,
                margin_left: None, margin_right: None, fold_gap: 6.0, creep: 0.0, shift_x: 0.0, shift_y: 0.0, mark_len: 5.0, mark_off: 2.0, mark_w: 0.25 },
            en: saved.contains("en"), theme: saved.split_whitespace().nth(1).and_then(|t| t.parse().ok()).unwrap_or(1).min(4),
            bars: [0.0; 2],
            status: String::new(), dirty: false, ready: false, sheet: 0, both: true, logos: logos(), file_pages: 0, spine: 3.0, qty: 100, waste: 5.0, preset_name: String::new(), presets: list_presets(),
            confirm_delete: None, tools: false, sizes: [load_sizes("kertas"), load_sizes("jadi")], size_names: Default::default(), updater: crate::update::Updater::new(update_off()), tile_open: false, tile: (0.0, 10.0, 5.0), stick: Stick::default(), number_open: false, number_tab: 0, sheet_on: false,
            sheet_stick: Stick { anchor: 3, x: 3.0, y: 3.0, size: 8.0, digits: 2, ..Stick::default() },
            stamp_page: 1, stamp: None, numbered_from: None,
            thumb_width: std::fs::read_to_string(thumb_file()).ok().and_then(|w| w.trim().parse().ok()).unwrap_or(150.0),
            thumbs: HashMap::new(), thumb_busy: false, thumb_tx, thumb_rx, menu: false, preset_open: false, settings_open: false, menu_anchor: Rect::NOTHING, link: true, focus: None, margins: [0.0; 4],
            page_sizes: Vec::new(), bleed_status: String::new(), gen_busy: false, gen_tx, gen_rx,
            ready_pdf: None, stale_pdfs: Vec::new(), numbered_tmp: None,
            stamp_seq: 0, stamp_busy: false, stamp_key: None, stamp_tx, stamp_rx,
            applied_theme: None,
            footer_h: [49.0, 51.0],
        }
    }

    fn save_config(&self) {
        let lang = if self.en { "en" } else { "id" };
        let theme = self.theme;
        let _ = std::fs::write(config(), format!("{lang} {theme} {}", self.zoom));
    }

    /// Mode yang dilipat di tengah (2 halaman per sisi)
    /// Setting efektif: opsi cover hanya berlaku di mode jilid
    fn job(&self) -> Opts {
        let mut o = self.o;
        if !self.folded() {
            o.part = 0;
        } else {
            o.duplex = false;
        }
        o.spine = if self.kind == Kind::Perfect { self.spine } else { self.saddle_gap };
        o
    }

    /// Halaman yang dipakai (indeks asli di file)
    fn chosen(&self) -> Vec<usize> {
        let o = self.job();
        let list = layout::select(self.pages, o.from, o.to, o.part, o.cover_single);
        crate::numbered(list, self.cfg(), self.src, o)
    }

    /// Hasilnya bolak-balik?
    fn two_sided(&self) -> bool {
        let o = self.job();
        if self.folded() { !(o.part == 2 && o.cover_single) } else { o.duplex }
    }

    /// Perbarui `src` dari ukuran halaman pertama sesuai setting bleed saat ini
    fn refresh_src(&mut self) {
        if let Some(&(w, h)) = self.page_sizes.first() {
            let (tw, th) = crate::trim_from_pt(w, h, self.o);
            self.src = (tw / MM, th / MM);
        }
    }

    fn reset_stamp(&mut self) {
        self.stamp = None;
        self.stamp_key = None;
        self.stamp_seq = self.stamp_seq.wrapping_add(1);
    }

    /// Buka file dari awal (rentang halaman direset, isi file dibaca ulang)
    fn load_file(&mut self, path: PathBuf) {
        if let Some(old) = self.numbered_tmp.take() {
            if old != path {
                self.stale_pdfs.push(old);
            } else {
                self.numbered_tmp = Some(old);
            }
        }
        self.input = None;
        self.numbered_from = None;
        self.page_sizes.clear();
        self.bleed_status.clear();
        self.reset_stamp();
        self.preview_reset();
        self.open(path);
    }

    /// Semua setting yang disimpan di preset
    fn fields(&mut self) -> (Vec<(&'static str, &mut f32)>, Vec<(&'static str, &mut usize)>, Vec<(&'static str, &mut bool)>) {
        let [top, bottom, left, right] = &mut self.margins;
        let o = &mut self.o;
        (
            vec![("width", &mut o.width), ("height", &mut o.height), ("item_w", &mut o.item_w),
                ("item_h", &mut o.item_h), ("bleed", &mut o.bleed), ("fold_gap", &mut o.fold_gap),
                ("creep", &mut o.creep), ("shift_x", &mut o.shift_x), ("shift_y", &mut o.shift_y),
                ("mark_len", &mut o.mark_len), ("mark_off", &mut o.mark_off), ("mark_w", &mut o.mark_w),
                ("gap", &mut self.gap), ("saddle_gap", &mut self.saddle_gap), ("spine", &mut self.spine),
                ("top", top), ("bottom", bottom), ("left", left), ("right", right)],
            vec![("part", &mut o.part), ("up", &mut o.up), ("cols", &mut self.cols),
                ("rows", &mut self.rows), ("section", &mut self.section)],
            vec![("stretch", &mut o.stretch), ("make_bleed", &mut o.make_bleed), ("mirror", &mut o.mirror),
                ("marks", &mut o.marks), ("reg", &mut o.reg), ("colorbar", &mut o.colorbar),
                ("info", &mut o.info), ("cover_single", &mut o.cover_single), ("duplex", &mut o.duplex),
                ("auto_grid", &mut self.auto_grid), ("link", &mut self.link),
                ("custom_paper", &mut self.custom_paper), ("custom_item", &mut self.custom_item)],
        )
    }

    fn save_preset(&mut self) {
        let name = self.preset_name.replace('/', "-").trim().trim_start_matches('.').to_string();
        if name.is_empty() {
            self.status = self.t("Isi nama preset dulu", "Enter a preset name").into();
            return;
        }
        let kind = KINDS.iter().position(|k| *k == self.kind).unwrap_or(0);
        let mut text = format!("kind {kind}\n");
        let (floats, ints, flags) = self.fields();
        for (key, v) in floats {
            text += &format!("{key} {v}\n");
        }
        for (key, v) in ints {
            text += &format!("{key} {v}\n");
        }
        for (key, v) in flags {
            text += &format!("{key} {v}\n");
        }
        let result = std::fs::create_dir_all(preset_dir())
            .and_then(|_| std::fs::write(preset_dir().join(format!("{name}.preset")), text));
        self.status = match result {
            Ok(()) => format!("{}: {name}", self.t("Tersimpan", "Saved")),
            Err(e) => e.to_string(),
        };
        self.presets = list_presets();
    }

    fn load_preset(&mut self, name: &str) -> bool {
        let Ok(text) = std::fs::read_to_string(preset_dir().join(format!("{name}.preset"))) else { return false };
        if let Some(kind) = value(&text, "kind").and_then(|v| v.parse::<usize>().ok()) {
            self.kind = KINDS[kind.min(4)];
        }
        let (floats, ints, flags) = self.fields();
        for (key, v) in floats {
            if let Some(new) = value(&text, key).and_then(|t| t.parse().ok()) {
                *v = new;
            }
        }
        for (key, v) in ints {
            if let Some(new) = value(&text, key).and_then(|t| t.parse().ok()) {
                *v = new;
            }
        }
        for (key, v) in flags {
            if let Some(new) = value(&text, key).and_then(|t| t.parse().ok()) {
                *v = new;
            }
        }
        self.preset_name = name.to_string();
        self.sheet = 0;
        true
    }

    /// Alat: hitungan bahan
    fn estimate(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        let repeat = self.kind == Kind::Repeat;
        let calc = plan(self.cfg(), self.chosen().len(), self.src).ok().map(|p| {
            let per = p.sheets[0].len();
            // dengan nomorator, jumlah lembar sudah ditentukan jumlah nomor
            let fixed = repeat && self.o.num_on;
            let qty = if fixed { 1 } else { self.qty };
            let (exact, total, extra) = layout::stock(p.sheets.len(), self.two_sided(), per, qty, self.waste, repeat && !fixed);
            (exact, total, extra, p.w, p.h)
        });
        let note = self.t("Memakai susunan yang lagi aktif.", "Uses the current job setup.");
        let qty_label = if repeat { self.t("Pesanan per desain (pcs)", "Pieces per design") } else { self.t("Jumlah set / eksemplar", "Sets / copies") };
        let waste_label = self.t("Cadangan rusak", "Waste allowance");
        let exact_label = self.t("Lembar pas", "Exact sheets");
        let extra_label = self.t("Kelebihan", "Surplus");
        let prep_label = self.t("Siapkan", "Prepare");
        let sheets_label = self.t("lembar", "sheets");
        let no_fit = self.t("Susunan belum muat", "Layout does not fit");
        card_box(ui, ct, |ui| {
            ui.label(egui::RichText::new(note).size(12.0).color(ct.note));
            card_input_style(ui, ct);
            card_drag_row(ui, ct, qty_label, egui::DragValue::new(&mut self.qty).update_while_editing(false).range(1..=1_000_000));
            card_drag_row(ui, ct, waste_label, egui::DragValue::new(&mut self.waste).update_while_editing(false).range(0.0..=100.0).suffix(" %"));
            if let Some((exact, _, extra, _, _)) = calc {
                card_kv_row(ui, ct, exact_label, &exact.to_string());
                if extra > 0 {
                    card_kv_row(ui, ct, extra_label, &format!("{extra} pcs"));
                }
            }
        });
        res_box(ui, ct, |ui| {
            if let Some((_, total, _, pw, ph)) = calc {
                ui.label(egui::RichText::new(prep_label).size(13.0).color(ct.tx));
                ui.label(egui::RichText::new(total.to_string()).size(30.0).strong().color(ct.tx));
                ui.label(egui::RichText::new(format!("{sheets_label} · {pw:.0} × {ph:.0} mm")).size(12.5).color(ct.note));
            } else {
                ui.label(egui::RichText::new(no_fit).size(13.5).color(ct.tx));
            }
        });
    }

    /// Menu preset; true kalau setting berubah
    fn preset_menu(&mut self, ui: &mut egui::Ui, ct: CardTheme) -> bool {
        let mut changed = false;
        let en = self.en;
        let t = |id: &'static str, english: &'static str| if en { english } else { id };
        let mut do_save = false;
        card_box(ui, ct, |ui| {
            card_h3(ui, ct, t("Simpan setelan sekarang", "Save current setup"));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                card_input_style(ui, ct);
                let save_label = t("Simpan", "Save");
                let save_w = (ui.painter().layout_no_wrap(save_label.to_string(), FontId::proportional(13.5), ct.on).size().x + 32.0).max(76.0);
                let edit_w = (ui.available_width() - save_w - 8.0).max(80.0);
                let margin_x = 10.0_f32;
                let edit_h = 34.0_f32;
                let font_h = ui.text_style_height(&egui::TextStyle::Body);
                let margin_y = ((edit_h - font_h) * 0.5).max(5.0);
                // desired_width egui = lebar teks dalam, kurangi margin kiri-kanan + 2px stroke
                let inner_w = (edit_w - margin_x * 2.0 - 2.0).max(40.0);
                let edit = egui::TextEdit::singleline(&mut self.preset_name)
                    .hint_text(t("Nama preset", "Preset name"))
                    .desired_width(inner_w)
                    .margin(egui::Margin::symmetric(margin_x, margin_y));
                let edit_resp = ui.add_sized([edit_w, edit_h], edit);
                paint_inset_top(ui.painter(), edit_resp.rect, 6.0, ct.light);
                if go_button(ui, ct, save_label, false).clicked() {
                    do_save = true;
                }
            });
        });
        if do_save {
            self.save_preset();
        }
        let presets = self.presets.clone();
        card_box(ui, ct, |ui| {
            card_h3(ui, ct, t("Tersimpan", "Saved"));
            if presets.is_empty() {
                ui.label(egui::RichText::new(t("Belum ada preset", "No presets yet")).size(12.0).color(ct.note));
            } else {
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for name in presets {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            // hapus perlu dua kali klik
                            let asking = self.confirm_delete.as_ref() == Some(&name);
                            let del_label = if asking { t("Hapus?", "Delete?") } else { "×" };
                            let del_w = if asking { 66.0 } else { 30.0 };
                            let name_w = (ui.available_width() - del_w - 6.0).max(80.0);
                            let (nrect, nresp) = ui.allocate_exact_size(vec2(name_w, 32.0), egui::Sense::click());
                            let nstroke = Stroke::new(1.0_f32, if nresp.hovered() { ct.ac } else { ct.ln });
                            let nfill = if nresp.hovered() { mix(ct.inp, ct.ac, 0.08) } else { ct.inp };
                            ui.painter().rect(nrect, 9.0, nfill, nstroke);
                            paint_star(ui.painter(), pos2(nrect.left() + 15.0, nrect.center().y), 5.6, 2.5, ct.ac);
                            let text_clip = Rect::from_min_max(pos2(nrect.left() + 26.0, nrect.top()), pos2(nrect.right() - 8.0, nrect.bottom()));
                            let clipped = ui.painter().with_clip_rect(text_clip);
                            let galley = clipped.layout_no_wrap(name.clone(), FontId::proportional(13.0), ct.tx);
                            clipped.galley(pos2(text_clip.left(), nrect.center().y - galley.size().y * 0.5), galley, ct.tx);
                            if nresp.on_hover_text(&name).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                changed |= self.load_preset(&name);
                            }
                            let (drect, dresp) = ui.allocate_exact_size(vec2(del_w, 32.0), egui::Sense::click());
                            let danger = rgb(0xd94848);
                            let (dfill, dstroke, dcol) = if asking {
                                (danger, Stroke::new(1.0_f32, danger), Color32::WHITE)
                            } else if dresp.hovered() {
                                (mix(ct.inp, danger, 0.14), Stroke::new(1.0_f32, danger), danger)
                            } else {
                                (ct.inp, Stroke::new(1.0_f32, ct.ln), ct.note)
                            };
                            ui.painter().rect(drect, 9.0, dfill, dstroke);
                            ui.painter().text(drect.center(), Align2::CENTER_CENTER, del_label, FontId::proportional(if asking { 12.0 } else { 15.0 }), dcol);
                            if dresp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                if asking {
                                    let _ = std::fs::remove_file(preset_dir().join(format!("{name}.preset")));
                                    self.presets = list_presets();
                                    self.confirm_delete = None;
                                } else {
                                    self.confirm_delete = Some(name.clone());
                                }
                            }
                        });
                    }
                });
            }
        });
        changed
    }

    /// Tema, bahasa, dan ukuran teks
    fn settings_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, ct: CardTheme) {
        let before = (self.en, self.theme);
        let mut zoom = ctx.zoom_factor();
        let old_zoom = zoom;
        let en = self.en;
        let t = |id: &'static str, english: &'static str| if en { english } else { id };
        card_box(ui, ct, |ui| {
            ui.spacing_mut().item_spacing.y = 7.0;
            card_h3(ui, ct, t("Tema", "Theme"));
            ui.horizontal(|ui| {
                let gap = 6.0;
                ui.spacing_mut().item_spacing.x = gap;
                let each = ((ui.available_width() - gap * (THEMES.len() as f32 - 1.0)) / THEMES.len() as f32).max(40.0);
                for (i, theme) in THEMES.iter().enumerate() {
                    let name = tr(theme.0, en);
                    if theme_swatch(ui, ct, each, theme.1, theme.5, &name, self.theme == i) {
                        self.theme = i;
                    }
                }
            });
        });
        card_box(ui, ct, |ui| {
            ui.spacing_mut().item_spacing.y = 7.0;
            card_h3(ui, ct, t("Bahasa", "Language"));
            if let Some(i) = win_seg_idx(ui, ct, usize::from(self.en), &["Indonesia", "English"]) {
                self.en = i == 1;
            }
            card_h3(ui, ct, t("Ukuran teks", "Text size"));
            let zooms = [1.0_f32, 1.3, 1.5, 1.75];
            let cur_z = zooms.iter().position(|&z| (z - zoom).abs() < 0.02).unwrap_or(usize::MAX);
            if let Some(i) = win_seg_idx(ui, ct, cur_z, &["100%", "130%", "150%", "175%"]) {
                zoom = zooms[i];
            }
            card_h3(ui, ct, t("Satuan", "Units"));
            let unit_names: Vec<&str> = units::UNITS.iter().map(|(n, _, _)| *n).collect();
            let cur_u = units::get();
            if let Some(i) = win_seg_idx(ui, ct, cur_u, &unit_names) {
                units::set(i);
                let _ = std::fs::write(unit_file(), i.to_string());
            }
        });
        if zoom != old_zoom {
            ctx.set_zoom_factor(zoom);
        }
        if before != (self.en, self.theme) {
            self.save_config();
        }
    }

    /// Alat: nomor di halaman, di ujung kertas, atau nomor tiket
    fn number_window(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        let names = [self.t("Halaman", "Pages"), self.t("Ujung kertas", "Sheet corner"), self.t("Tiket / nota", "Tickets")];
        if let Some(i) = win_seg_idx(ui, ct, self.number_tab, &names) {
            self.number_tab = i;
        }
        match self.number_tab {
            0 => self.page_tab(ui, ct),
            1 => {
                let title = self.t("Ujung kertas", "Sheet corner");
                let label = self.t("Nomori lembar hasil susunan", "Number the imposed sheets");
                let hint = self.t(
                    "Posisi dihitung dari tepi kertas. Depan dan belakang dihitung terpisah; isi \"Ulangi\" 2 kalau mau sama.",
                    "Measured from the paper edges. Front and back count separately; set Repeat to 2 to match them.",
                );
                let mut changed = false;
                card_box(ui, ct, |ui| {
                    card_h3(ui, ct, title);
                    card_input_style(ui, ct);
                    changed = card_checkbox(ui, ct, &mut self.sheet_on, label).changed();
                    if self.sheet_on {
                        ui.label(egui::RichText::new(hint).size(12.0).color(ct.note));
                        let before = self.sheet_stick.clone();
                        stick_form(ui, &mut self.sheet_stick, self.en, ct);
                        changed |= before != self.sheet_stick;
                    }
                });
                self.dirty |= changed;
            }
            _ => self.ticket_tab(ui, ct),
        }
    }

    /// Nomor di halaman file, dengan preview di sebelah setting
    fn page_tab(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        let Some(input) = self.input.clone() else {
            let msg = self.t("Buka file dulu", "Open a file first");
            res_box(ui, ct, |ui| {
                ui.label(egui::RichText::new(msg).size(13.5).color(ct.tx));
            });
            return;
        };
        // selalu kerjakan file asli supaya revisi tidak menumpuk
        let source = self.numbered_from.clone().unwrap_or_else(|| input.clone());
        let total = if self.numbered_from.is_some() { self.pages } else { self.file_pages };
        let avail = ui.available_width();
        let left_w = ((avail - 10.0) * 0.56).max(340.0);
        let right_w = (avail - 10.0 - left_w).max(200.0);
        let form_title = self.t("Nomor & teks", "Numbers & text");
        let prev_label = self.t("Preview halaman", "Preview page");
        let use_label = self.t("Pakai untuk disusun", "Use for imposing");
        let rem_label = self.t("Lepas nomor", "Remove numbers");
        let diff_name = self.t("Nama harus beda dengan file asal", "Use a different file name");
        let has_numbered = self.numbered_from.is_some();

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.vertical(|ui| {
                ui.set_width(left_w);
                card_box(ui, ct, |ui| {
                    card_h3(ui, ct, form_title);
                    card_input_style(ui, ct);
                    stick_form(ui, &mut self.stick, self.en, ct);
                });
            });
            ui.vertical(|ui| {
                ui.set_width(right_w);
                card_box(ui, ct, |ui| {
                    card_h3(ui, ct, "Preview");
                    card_input_style(ui, ct);
                    card_drag_row(ui, ct, prev_label, egui::DragValue::new(&mut self.stamp_page).update_while_editing(false).range(1..=total.max(1)));
                    let desired = (self.stamp_seq, source.clone(), self.stick.clone(), self.stamp_page);
                    let have_tex = self.stamp.as_ref().map_or(false, |(file, settings, page, _)| {
                        *file == source && *settings == self.stick && *page == self.stamp_page
                    });
                    let attempted = self.stamp_key.as_ref() == Some(&desired);
                    if !have_tex && !attempted && !self.stamp_busy && !ui.input(|i| i.pointer.any_down()) {
                        self.stamp_busy = true;
                        self.stamp_key = Some(desired);
                        let (seq, stick, page) = (self.stamp_seq, self.stick.clone(), self.stamp_page);
                        let src_job = source.clone();
                        let (tx, ctx) = (self.stamp_tx.clone(), ui.ctx().clone());
                        std::thread::spawn(move || {
                            let pdf = temp_dir().join(format!("stamp-{seq}-{page}.pdf"));
                            let result = std::fs::create_dir_all(temp_dir())
                                .map_err(|e| e.to_string())
                                .and_then(|_| {
                                    stick::export(&src_job.to_string_lossy(), &pdf.to_string_lossy(), &stick, Some(page))
                                        .map_err(|e| e.to_string())
                                })
                                .and_then(|_| render_file(pdf.clone(), 1, 900).map_err(|e| e.to_string()));
                            let _ = std::fs::remove_file(&pdf);
                            let _ = tx.send((seq, src_job, stick, page, result));
                            ctx.request_repaint();
                        });
                    }
                    ui.vertical_centered(|ui| {
                        if self.stamp_busy {
                            ui.spinner();
                        } else if let Some((.., texture)) = &self.stamp {
                            ui.add(egui::Image::new(texture).max_size(vec2((right_w - 28.0).max(160.0), 360.0)));
                        }
                    });
                });
            });
        });

        let (mut do_use, mut do_remove, mut do_export) = (false, false, false);
        let status_text = self.status.clone();
        card_box(ui, ct, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                if go_button(ui, ct, use_label, false).clicked() {
                    do_use = true;
                }
                if has_numbered && card_sec_button(ui, ct, rem_label).clicked() {
                    do_remove = true;
                }
                if card_sec_button(ui, ct, "Export PDF...").clicked() {
                    do_export = true;
                }
            });
            if !status_text.is_empty() {
                ui.label(egui::RichText::new(status_text).size(12.0).color(ct.note));
            }
        });
        if do_use {
            self.stamp_seq = self.stamp_seq.wrapping_add(1);
            let output = temp_dir().join(format!("bernomor-{}.pdf", self.stamp_seq));
            let result = std::fs::create_dir_all(temp_dir())
                .map_err(|e| e.to_string())
                .and_then(|_| {
                    stick::export(&source.to_string_lossy(), &output.to_string_lossy(), &self.stick, None)
                        .map_err(|e| e.to_string())
                });
            match result {
                Ok(()) => {
                    self.load_file(output.clone());
                    if self.input.is_some() {
                        self.numbered_from = Some(source.clone());
                        self.numbered_tmp = Some(output);
                    } else {
                        self.stale_pdfs.push(output);
                    }
                }
                Err(e) => self.status = e,
            }
        }
        if do_remove {
            self.load_file(source.clone());
        }
        if do_export {
            let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("bernomor.pdf");
            if let Some(output) = dialog.save_file() {
                self.status = if output == source || output == input {
                    diff_name.into()
                } else {
                    match stick::export(&source.to_string_lossy(), &output.to_string_lossy(), &self.stick, None) {
                        Ok(()) => format!("OK: {}", output.display()),
                        Err(e) => e.to_string(),
                    }
                };
            }
        }
    }

    /// Nomor urut per potongan, khusus Step & Repeat
    fn ticket_tab(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        if self.kind != Kind::Repeat {
            let title = self.t("Tiket / nota", "Tickets");
            let msg = self.t("Khusus mode Step & Repeat.", "Step & Repeat mode only.");
            let btn = self.t("Pindah ke Step & Repeat", "Switch to Step & Repeat");
            let mut switch = false;
            card_box(ui, ct, |ui| {
                card_h3(ui, ct, title);
                ui.label(egui::RichText::new(msg).size(12.5).color(ct.note));
                if go_button(ui, ct, btn, true).clicked() {
                    switch = true;
                }
            });
            if switch {
                self.kind = Kind::Repeat;
                self.sheet = 0;
                self.dirty = true;
            }
            return;
        }
        let en = self.en;
        let t = |id: &'static str, english: &'static str| if en { english } else { id };
        let o = &mut self.o;
        let mut changed = false;
        card_box(ui, ct, |ui| {
            card_h3(ui, ct, t("Tiket / nota", "Tickets"));
            card_input_style(ui, ct);
            changed |= card_checkbox(ui, ct, &mut o.num_on, t("Pakai nomor urut", "Add serial numbers")).changed();
            if o.num_on {
                changed |= card_checkbox(ui, ct, &mut o.num_label, "\"No. \"").changed();
                let before = (o.num_start, o.num_count, o.num_digits, o.num_x, o.num_y, o.num_size);
                for (label, v, max) in [
                    (t("Mulai dari", "Start at"), &mut o.num_start, 9_999_999),
                    (t("Jumlah", "Count"), &mut o.num_count, 20_000),
                    (t("Digit", "Digits"), &mut o.num_digits, 12),
                ] {
                    card_drag_row(ui, ct, label, egui::DragValue::new(v).update_while_editing(false).range(1..=max));
                }
                for (label, v) in [(t("Dari kiri", "From left"), &mut o.num_x), (t("Dari bawah", "From bottom"), &mut o.num_y)] {
                    card_drag_row(ui, ct, label, egui::DragValue::new(v).update_while_editing(false).range(0.0..=1000.0).unit());
                }
                card_drag_row(ui, ct, t("Ukuran huruf", "Font size"), egui::DragValue::new(&mut o.num_size).update_while_editing(false).range(4.0..=72.0).suffix(" pt"));
                changed |= before != (o.num_start, o.num_count, o.num_digits, o.num_x, o.num_y, o.num_size);
            }
        });
        self.dirty |= changed;
    }

    /// Alat: pecah halaman besar ke beberapa lembar
    fn tile_window(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        let t = crate::tile::Tile {
            paper: if self.o.width > 0.0 && self.o.height > 0.0 { (self.o.width, self.o.height) } else { (320.0, 450.0) },
            width: self.tile.0,
            overlap: self.tile.1,
            margin: self.tile.2,
        };
        let paper_label = self.t("Kertas", "Paper");
        let w_label = self.t("Lebar poster (0 = asli)", "Poster width (0 = original)");
        let ov_label = self.t("Sambungan", "Overlap");
        let open_first = self.t("Buka file dulu", "Open a file first");
        let per_page = self.t("lembar per halaman", "sheets per page");
        let diff_name = self.t("Nama harus beda dengan file asal", "Use a different file name");
        card_box(ui, ct, |ui| {
            card_kv_row(ui, ct, paper_label, &format!("{:.0} × {:.0} mm", t.paper.0, t.paper.1));
        });
        card_box(ui, ct, |ui| {
            card_input_style(ui, ct);
            card_drag_row(ui, ct, w_label, egui::DragValue::new(&mut self.tile.0).update_while_editing(false).range(0.0..=20000.0).unit());
            card_drag_row(ui, ct, ov_label, egui::DragValue::new(&mut self.tile.1).update_while_editing(false).range(0.0..=100.0).unit());
            card_drag_row(ui, ct, "Margin", egui::DragValue::new(&mut self.tile.2).update_while_editing(false).range(0.0..=50.0).unit());
        });
        let input = self.input.clone();
        let orig = self.original_input().cloned();
        let src = self.src;
        let status = self.status.clone();
        let mut new_status = None;
        res_box(ui, ct, |ui| {
            let Some(input) = input else {
                ui.label(egui::RichText::new(open_first).size(13.5).color(ct.tx));
                return;
            };
            let w = if t.width > 0.0 { t.width } else { src.0 };
            let size = (w, w * src.1 / src.0.max(1.0));
            let (_, cols, rows) = crate::tile::grid(size, t);
            ui.label(egui::RichText::new(format!("{:.0} × {:.0} mm · {cols} × {rows}", size.0, size.1)).size(12.5).color(ct.note));
            ui.label(egui::RichText::new(format!("{}", cols * rows)).size(28.0).strong().color(ct.tx));
            ui.label(egui::RichText::new(per_page).size(12.5).color(ct.note));
            ui.add_space(6.0);
            if go_button(ui, ct, "Export PDF...", true).clicked() {
                let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("tile.pdf");
                if let Some(output) = dialog.save_file() {
                    new_status = Some(if orig.as_ref() == Some(&output) || output == input {
                        diff_name.into()
                    } else {
                        match crate::tile::export(&input.to_string_lossy(), &output.to_string_lossy(), t) {
                            Ok(()) => format!("OK: {}", output.display()),
                            Err(e) => e.to_string(),
                        }
                    });
                }
            }
            if !status.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(status).size(12.0).color(ct.note));
            }
        });
        if let Some(s) = new_status {
            self.status = s;
        }
    }

    /// File asli sebelum diberi nomor lewat tab Halaman (kalau ada)
    fn original_input(&self) -> Option<&PathBuf> {
        self.numbered_from.as_ref().or(self.input.as_ref())
    }

    /// Kembali ke keadaan tanpa file
    fn close_file(&mut self) {
        if let Some(old) = self.numbered_tmp.take() {
            self.stale_pdfs.push(old);
        }
        self.input = None;
        self.numbered_from = None;
        self.page_sizes.clear();
        self.bleed_status.clear();
        self.reset_stamp();
        self.preview_reset();
        self.pages = 16;
        self.file_pages = 0;
        self.stamp_page = 1;
        self.src = (148.0, 210.0);
        (self.o.from, self.o.to) = (1, 0);
        self.sheet = 0;
        self.dirty = false;
        self.status.clear();
    }

    fn preview_reset(&mut self) {
        self.ready = false;
        self.version += 1;
        self.cache.clear();
        self.thumbs.clear();
        if let Some(old) = self.ready_pdf.take() {
            self.stale_pdfs.push(old);
        }
    }

    /// Thumbnail di kanan: hanya yang terlihat yang dirender, di background
    fn filmstrip(&mut self, ctx: &egui::Context, p: &layout::Plan, total: usize) {
        let unit = if self.two_sided() { 2 } else { 1 };
        let count = total.div_ceil(unit);
        let (compact, _, film_max) = panel_widths(ctx.screen_rect().width());
        let mut frame = card_frame(&ctx.style());
        if compact {
            frame.outer_margin = egui::Margin::symmetric(3.0, 4.0);
            frame.inner_margin = egui::Margin::symmetric(4.0, 4.0);
            frame.rounding = egui::Rounding::same(12.0);
        }
        let side = if compact {
            egui::SidePanel::right("film_compact")
                .show_separator_line(false)
                .frame(frame)
                .resizable(false)
                .exact_width(self.thumb_width.min(film_max))
        } else {
            egui::SidePanel::right("film")
                .show_separator_line(false)
                .frame(frame)
                .resizable(true)
                .default_width(self.thumb_width)
                .width_range(96.0..=360.0)
        };
        let panel = side.show(ctx, |ui| {
                let pad_x = if compact { 3.0 } else { 6.0 };
                let width = (ui.available_width() - if compact { 10.0 } else { 28.0 }).max(24.0);
                let height = width * p.h / p.w;
                let row = height + if compact { 20.0 } else { 26.0 };
                ui.add_space(if compact { 3.0 } else { 6.0 });
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, row, count, |ui, rows| {
                    for n in rows {
                        let index = (n * unit).min(total - 1);
                        let (area, click) = ui.allocate_exact_size(vec2(ui.available_width(), row), egui::Sense::click());
                        let image = Rect::from_min_size(pos2(area.center().x - width / 2.0, area.top() + 3.0), vec2(width, height));
                        let visuals = ui.visuals();
                        let border = if self.sheet / unit == n {
                            Stroke::new(2.0_f32, visuals.selection.bg_fill)
                        } else {
                            Stroke::new(2.0_f32, visuals.widgets.noninteractive.bg_stroke.color)
                        };
                        let tile = Rect::from_min_max(image.min - vec2(pad_x, 3.0), pos2(image.right() + pad_x, area.bottom() - 2.0));
                        ui.painter().rect(tile, if compact { 7.0 } else { 9.0 }, visuals.window_fill, border);
                        if self.input.is_none() {
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(image));
                            self.schematic(&mut child, p, (width / p.w).min(height / p.h), index);
                        } else if let Some(Some(texture)) = self.thumbs.get(&index) {
                            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                            ui.painter().image(texture.id(), image, uv, Color32::WHITE);
                        } else {
                            ui.painter().rect_filled(image, 4.0, ui.visuals().window_fill);
                            if self.ready && !self.thumb_busy && !self.thumbs.contains_key(&index) {
                                if let Some(pdf) = self.ready_pdf.clone() {
                                    self.thumb_busy = true;
                                    let (tx, ctx, version) = (self.thumb_tx.clone(), ui.ctx().clone(), self.version);
                                    std::thread::spawn(move || {
                                        let result = render_file(pdf, index + 1, 360).map_err(|e| e.to_string());
                                        let _ = tx.send((version, index, result));
                                        ctx.request_repaint();
                                    });
                                }
                            }
                        }
                        ui.painter().text(
                            pos2(image.center().x, image.bottom() + if compact { 8.0 } else { 10.0 }),
                            Align2::CENTER_CENTER,
                            (n + 1).to_string(),
                            FontId::proportional(if compact { 10.5 } else { 12.0 }),
                            ui.visuals().text_color(),
                        );
                        if click.clicked() {
                            self.sheet = index;
                        }
                    }
                });
            });
        // lebar disimpan setelah selesai ditarik (hanya di mode normal agar mode sempit tidak menimpa)
        let width = panel.response.rect.width();
        if !compact && (width - self.thumb_width).abs() > 1.0 && !ctx.input(|i| i.pointer.any_down()) {
            self.thumb_width = width;
            let _ = std::fs::write(thumb_file(), width.to_string());
        }
    }

    /// Menu Tools; true kalau setting berubah
    fn tools_popup(&mut self, ctx: &egui::Context) {
        if !self.menu {
            return;
        }
        let anchor = self.menu_anchor;
        let width = 260.0;
        let frame = egui::Frame::popup(&ctx.style()).inner_margin(8.0).rounding(14.0);
        let area = egui::Area::new(egui::Id::new("tools_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(anchor.right() - width - 16.0, anchor.bottom() + 10.0))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    if menu_row(ui, "", self.t("Hitungan bahan...", "Paper estimate..."), None) {
                        self.tools = true;
                        self.menu = false;
                    }
                    if menu_row(ui, "#", self.t("Nomor & teks...", "Text & numbers..."), None) {
                        self.number_open = true;
                        self.menu = false;
                    }
                    if menu_row(ui, "", "Tile poster...", None) {
                        self.tile_open = true;
                        self.menu = false;
                    }
                    if menu_row(ui, "★", "Preset", None) {
                        self.preset_open = true;
                        self.menu = false;
                    }
                    if menu_row(ui, "⚙", self.t("Pengaturan", "Settings"), None) {
                        self.settings_open = true;
                        self.menu = false;
                    }
                    if self.updater.settings(ui, self.en, update_off()) {
                        self.menu = false;
                    }
                });
            });
        // ujung runcing yang menunjuk ke tombol Tools
        let rect = area.response.rect;
        let visuals = ctx.style().visuals.clone();
        let painter = ctx.layer_painter(area.response.layer_id);
        let tip = pos2(anchor.center().x, rect.top() - 8.0);
        let (left, right) = (pos2(tip.x - 9.0, rect.top() + 1.5), pos2(tip.x + 9.0, rect.top() + 1.5));
        painter.add(egui::Shape::convex_polygon(vec![tip, right, left], visuals.window_fill, Stroke::NONE));
        painter.line_segment([left, tip], visuals.window_stroke);
        painter.line_segment([tip, right], visuals.window_stroke);
        // klik di luar atau Esc menutup menu
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p) && !anchor.contains(p))
        });
        if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.menu = false;
        }
    }

    fn pair(&self) -> bool {
        self.both
    }

    /// Resolusi preview, tinggi hanya saat di-zoom
    fn px(&self) -> u32 {
        if self.pzoom > 1.2 { 2800 } else { 1400 }
    }

    /// Satu sisi lembar: preview asli kalau ada PDF, skema kalau belum
    fn side(&self, ui: &mut egui::Ui, p: &layout::Plan, index: usize, k: f32) {
        let sheet = Rect::from_min_size(ui.cursor().min, vec2(p.w, p.h) * k);
        ui.painter().add(shadow(14.0, 34.0, 100).as_shape(sheet, egui::Rounding::ZERO));
        if self.input.is_none() {
            self.schematic(ui, p, k, index);
            return;
        }
        let Some(Some(tex)) = self.cache.get(&(self.version, index, self.px())) else {
            ui.add_sized(vec2(p.w, p.h) * k, egui::Spinner::new());
            return;
        };
        let area = ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(p.w, p.h) * k)).rect;
        if !self.numbers {
            return;
        }
        let (_, bg, _, _, _, accent) = THEMES[self.theme];
        let on = rgb(if self.theme == 0 { 0xffffff } else { bg });
        for s in &p.sheets[index] {
            let [x, y, w, h] = s.trim;
            let center = pos2(area.left() + (x + w / 2.0) * k, area.bottom() - (y + h / 2.0) * k);
            let size = w.min(h) * k * 0.14;
            ui.painter().circle_filled(center, size, rgb(accent));
            page_number(ui.painter(), center, s, size, on, &self.chosen());
        }
    }

    fn folded(&self) -> bool {
        matches!(self.kind, Kind::Saddle | Kind::Perfect)
    }

    fn t<'a>(&self, id: &'a str, en: &'a str) -> &'a str {
        if self.en { en } else { id }
    }

    fn grid(&self) -> (usize, usize) {
        if self.auto_grid { (0, 0) } else { (self.cols, self.rows) }
    }

    fn cfg(&self) -> Cfg {
        let (cols, rows) = self.grid();
        let o = self.job();
        let cover = o.part == 2;
        Cfg { kind: if cover { Kind::Saddle } else { self.kind }, paper: (o.width, o.height), item: (o.item_w, o.item_h), cols, rows,
            margin: layout::sides(self.margins).0, offset: layout::sides(self.margins).1, up: if cover { 2 } else { o.up },
            gap: if cover { o.spine } else if self.folded() { self.saddle_gap } else { self.gap },
            duplex: o.duplex, front_only: cover && o.cover_single,
            bleed: o.bleed, section: self.section, fold_gap: o.fold_gap }
    }

    fn open(&mut self, path: PathBuf) {
        let _t = Timer("baca PDF", std::time::Instant::now());
        match crate::inspect(&path.to_string_lossy()) {
            Ok(sizes) => {
                let count = sizes.len();
                self.page_sizes = sizes;
                self.refresh_src();
                if self.input.as_ref() != Some(&path) {
                    (self.o.from, self.o.to) = (1, count);
                }
                self.file_pages = count;
                self.pages = count;
                self.stamp_page = self.stamp_page.clamp(1, count.max(1));
                self.reset_stamp();
                self.input = Some(path);
                self.sheet = 0;
                self.dirty = true;
                self.status.clear();
            }
            Err(e) => {
                self.pages = 16;
                self.file_pages = 0;
                self.stamp_page = 1;
                self.src = (148.0, 210.0);
                (self.o.from, self.o.to) = (1, 0);
                self.sheet = 0;
                self.dirty = false;
                self.status = e.to_string();
            }
        }
    }

    fn poll_workers(&mut self, ctx: &egui::Context) {
        while let Ok((version, result)) = self.gen_rx.try_recv() {
            self.gen_busy = false;
            if version != self.version {
                if let Ok(pdf) = result {
                    self.stale_pdfs.push(pdf);
                }
                continue;
            }
            match result {
                Ok(pdf) => {
                    if let Some(old) = self.ready_pdf.replace(pdf) {
                        self.stale_pdfs.push(old);
                    }
                    self.ready = true;
                }
                Err(e) => self.status = e,
            }
        }
        while let Ok((key, result)) = self.rx.try_recv() {
            self.pending = None;
            if key.0 != self.version {
                continue; // hasil lama, buang
            }
            if self.cache.len() >= 8 {
                self.cache.clear();
            }
            let texture = match result {
                Ok(img) => Some(ctx.load_texture("preview", img, Default::default())),
                Err(e) => {
                    self.status = format!("Preview: {e}");
                    None
                }
            };
            self.cache.insert(key, texture);
        }
        while let Ok((version, index, result)) = self.thumb_rx.try_recv() {
            self.thumb_busy = false;
            if version != self.version {
                continue;
            }
            if self.thumbs.len() > 200 {
                self.thumbs.clear();
            }
            let texture = result.ok().map(|img| ctx.load_texture("thumb", img, Default::default()));
            self.thumbs.insert(index, texture);
        }
        while let Ok((seq, file, settings, page, result)) = self.stamp_rx.try_recv() {
            self.stamp_busy = false;
            if seq != self.stamp_seq {
                continue;
            }
            match result {
                Ok(image) => {
                    let texture = ctx.load_texture("stamp", image, Default::default());
                    self.stamp = Some((file, settings, page, texture));
                }
                Err(e) => {
                    self.status = e;
                }
            }
        }
        if self.pending.is_none()
            && !self.thumb_busy
            && !self.gen_busy
            && !self.stamp_busy
            && !self.stale_pdfs.is_empty()
        {
            for path in self.stale_pdfs.drain(..) {
                if self.ready_pdf.as_ref() != Some(&path)
                    && self.numbered_tmp.as_ref() != Some(&path)
                    && self.input.as_ref() != Some(&path)
                {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
    }

    fn start_generate(&mut self, ctx: &egui::Context) {
        self.preview_reset();
        self.status.clear();
        let Some(input) = self.input.clone() else { return };
        let input = input.to_string_lossy().into_owned();
        let version = self.version;
        let pdf_path = temp_dir().join(format!("preview-{version}.pdf"));
        let output = pdf_path.to_string_lossy().into_owned();
        let (cols, rows) = self.grid();
        let (mut o, gap) = (self.job(), self.gap);
        [o.margin_top, o.margin_bottom, o.margin_left, o.margin_right] = self.margins.map(Some);
        o.section = if self.kind == Kind::Perfect { self.section } else { 0 };
        let mode = if self.folded() {
            Mode::SaddleStitch { input, output, gap: self.saddle_gap, o }
        } else {
            let (stack, repeat) = (self.kind == Kind::Stack, self.kind == Kind::Repeat);
            Mode::Nup { input, output, cols, rows, gap, stack, repeat, o }
        };
        let sheet_stick = self.sheet_on.then(|| self.sheet_stick.clone());
        let (tx, ctx) = (self.gen_tx.clone(), ctx.clone());
        self.gen_busy = true;
        std::thread::spawn(move || {
            let _t = Timer("proses imposisi", std::time::Instant::now());
            let result = std::fs::create_dir_all(temp_dir())
                .map_err(|e| e.to_string())
                .and_then(|_| run(mode, sheet_stick.as_ref()).map_err(|e| e.to_string()))
                .map(|()| pdf_path.clone());
            if result.is_err() {
                let _ = std::fs::remove_file(&pdf_path);
            }
            let _ = tx.send((version, result));
            ctx.request_repaint();
        });
    }

    /// Minta render preview yang belum ada di cache
    fn render(&mut self, ctx: &egui::Context, total: usize) {
        let Some(pdf) = self.ready_pdf.clone() else { return };
        let px = self.px();
        if self.pending.is_some() {
            return;
        }
        let last = total - 1;
        let partner = if self.pair() { (self.sheet ^ 1).min(last) } else { self.sheet };
        let wanted = [self.sheet, partner, (self.sheet + 2).min(last)];
        let mut keys = wanted.into_iter().map(|i| (self.version, i, px));
        let Some(key) = keys.find(|k| !self.cache.contains_key(k)) else { return };
        self.pending = Some(key);
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _t = Timer("render preview", std::time::Instant::now());
            let result = render_file(pdf, key.1 + 1, key.2).map_err(|e| e.to_string());
            let _ = tx.send((key, result));
            ctx.request_repaint();
        });
    }

    fn export(&mut self) {
        let Some(src_pdf) = self.ready_pdf.clone() else { return };
        let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("hasil.pdf");
        let Some(output) = dialog.save_file() else { return };
        if self.original_input() == Some(&output) || self.input.as_ref() == Some(&output) {
            self.status = self.t("Nama harus beda dengan file asal", "Use a different file name").into();
            return;
        }
        self.status = match std::fs::copy(&src_pdf, &output) {
            Ok(_) => format!("OK: {}", output.display()),
            Err(e) => e.to_string(),
        };
    }

    /// Preview skema (nomor halaman) sebelum ada PDF
    fn schematic(&self, ui: &mut egui::Ui, p: &layout::Plan, k: f32, index: usize) {
        let (area, painter) = ui.allocate_painter(vec2(p.w, p.h) * k, egui::Sense::hover());
        let at = |x: f32, y: f32| pos2(area.rect.left() + x * k, area.rect.bottom() - y * k);
        let edge = Color32::from_rgb(182, 187, 196);
        let ink = Color32::from_rgb(110, 117, 129);
        painter.rect_filled(area.rect, 0.0, Color32::WHITE);
        let slots = &p.sheets[index];
        for s in slots {
            let [x, y, w, h] = s.trim;
            let r = Rect::from_two_pos(at(x, y), at(x + w, y + h));
            painter.rect(r, 0.0, Color32::from_rgb(236, 237, 240), Stroke::new(1.0_f32, edge));
            page_number(&painter, r.center(), s, r.width().min(r.height()) * 0.28, ink, &self.chosen());
        }
        if self.o.marks {
            for [a, b, c, d] in layout::marks(slots, (p.w, p.h), self.o.bleed, self.o.mark_off, self.o.mark_len) {
                painter.line_segment([at(a, b), at(c, d)], Stroke::new(1.0_f32, Color32::BLACK));
            }
        }
    }
}

/// Nomor halaman; diputar 180 derajat kalau dicetak kebalik
fn page_number(painter: &egui::Painter, center: egui::Pos2, slot: &layout::Slot, size: f32, color: Color32, map: &[usize]) {
    let label = slot.page.map_or("-".to_string(), |n| (map.get(n).copied().unwrap_or(n) + 1).to_string());
    let galley = painter.layout_no_wrap(label, FontId::proportional(size), color);
    let half = galley.size() / 2.0;
    let angle = if slot.flip { std::f32::consts::PI } else { 0.0 };
    let pos = if slot.flip { center + half } else { center - half };
    painter.add(egui::epaint::TextShape::new(pos, galley, color).with_angle(angle));
}

type RenderResult = Result<egui::ColorImage, String>;
/// (file PDF, halaman mulai 0, sisi terpanjang dalam piksel, tempat balasan)
type Job = (PathBuf, usize, i32, Sender<RenderResult>);

/// Cari libpdfium di samping program, di ~/.local/lib, lalu di sistem
fn open_pdfium() -> Result<Pdfium, String> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        dirs.push(dir.join("lib"));
        dirs.push(dir);
    }
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    dirs.push(home.join(".local/lib/quick-imposing"));
    for dir in dirs {
        let file = Pdfium::pdfium_platform_library_name_at_path(&dir);
        if file.exists() {
            return Pdfium::bind_to_library(&file).map(Pdfium::new).map_err(|e| e.to_string());
        }
    }
    Pdfium::bind_to_system_library()
        .map(Pdfium::new)
        .map_err(|_| "libpdfium tidak ditemukan".to_string())
}

fn rasterize(pdfium: &Pdfium, path: &Path, page: usize, px: i32) -> RenderResult {
    let text = |e: PdfiumError| e.to_string();
    let document = pdfium.load_pdf_from_file(path, None).map_err(text)?;
    let page = document.pages().get(page as _).map_err(text)?;
    let config = PdfRenderConfig::new().set_target_width(px).set_maximum_height(px);
    let bitmap = page.render_with_config(&config).map_err(text)?;
    let size = [bitmap.width() as usize, bitmap.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, &bitmap.as_rgba_bytes()))
}

/// PDFium tidak aman dipakai banyak thread, jadi semua render lewat satu thread
fn renderer() -> &'static Mutex<Sender<Job>> {
    static WORKER: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || {
            let pdfium = open_pdfium();
            for (path, page, px, reply) in rx {
                let result = match &pdfium {
                    Ok(pdfium) => rasterize(pdfium, &path, page, px),
                    Err(e) => Err(e.clone()),
                };
                let _ = reply.send(result);
            }
        });
        Mutex::new(tx)
    })
}

fn render_file(path: PathBuf, page: usize, px: u32) -> Res<egui::ColorImage> {
    let (reply, answer) = channel();
    renderer()
        .lock()
        .map_err(|_| "renderer rusak")?
        .send((path, page - 1, px as i32, reply))?;
    Ok(answer.recv()??)
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(temp_dir());
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_workers(ctx);
        if self.applied_theme != Some(self.theme) {
            apply_theme(ctx, self.theme);
            self.applied_theme = Some(self.theme);
        }
        background(ctx, self.theme);
        self.updater.banner(ctx, self.en);
        let (_, bg, _, _, _, accent) = THEMES[self.theme];
        let on = rgb(if self.theme == 0 { 0xffffff } else { bg });
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            self.load_file(path);
        }
        // pindah kolom (Tab) langsung memblok isinya, jadi tinggal ketik
        let focus = ctx.memory(|m| m.focused());
        if focus != self.focus {
            self.focus = focus;
            if let Some(id) = focus {
                use egui::text::{CCursor, CCursorRange};
                let mut state = egui::widgets::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
                state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(100))));
                state.store(ctx, id);
                ctx.request_repaint();
            }
        }
        let mut changed = false;

        let mut head = card_frame(&ctx.style());
        head.inner_margin = egui::Margin::symmetric(10.0, 6.0);
        egui::TopBottomPanel::top("header").show_separator_line(false).frame(head).show(ctx, |ui| {
            if ctx.zoom_factor() != self.zoom {
                self.zoom = ctx.zoom_factor();
                self.save_config();
            }
            // tiap bagian ditaruh di kotak sendiri supaya tepat di tengah baris
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), egui::Sense::hover());
            let middle = row.center().y;

            let uri = format!("bytes://logo{}.svg", self.theme);
            ctx.include_bytes(uri.clone(), self.logos[self.theme].clone());
            let size = vec2(156.0, 28.0);
            let px = size * ctx.pixels_per_point() * 2.0;
            let hint = egui::load::SizeHint::Size(px.x.round() as u32, px.y.round() as u32);
            if let Ok(egui::load::TexturePoll::Ready { texture }) =
                ctx.try_load_texture(&uri, egui::TextureOptions::LINEAR, hint)
            {
                let logo = Rect::from_min_size(pos2(row.left(), middle - size.y / 2.0), size);
                ui.put(logo, egui::Image::new(texture).fit_to_exact_size(size));
            }

            let right_left = (row.left() + size.x + 12.0).min(row.right());
            let right = Rect::from_min_max(pos2(right_left, middle - 14.0), pos2(row.right(), middle + 14.0));
            let mut side = ui.new_child(egui::UiBuilder::new().max_rect(right)
                .layout(egui::Layout::right_to_left(egui::Align::Center)));
            side.spacing_mut().interact_size.y = 28.0;
            let ui = &mut side;
            let tools = ui.button("☰  Tools");
            if tools.clicked() {
                self.menu = !self.menu;
            }
            self.menu_anchor = tools.rect;
            let add = egui::Button::new(egui::RichText::new(self.t("Tambah file", "Add file")).color(on).strong())
                .fill(rgb(accent));
            if ui.add(add).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("PDF / JPG / PNG", &["pdf", "jpg", "jpeg", "png"]).pick_file() {
                    self.load_file(f);
                }
            }
            if let Some(path) = self.original_input().cloned() {
                if ui.button(self.t("Tutup file", "Close file")).clicked() {
                    self.close_file();
                }
                if ui.button(self.t("Muat ulang", "Reload")).clicked() {
                    self.load_file(path.clone());
                }
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let label = if self.numbered_from.is_some() {
                    format!("{name} ({})", self.t("bernomor", "numbered"))
                } else {
                    name
                };
                ui.add(egui::Label::new(label).truncate());
            }
        });

        self.tools_popup(ctx);

        let (compact, opsi_w, _) = panel_widths(ctx.screen_rect().width());
        let opsi_pad_x = if compact { 4.0 } else { 6.0 };

        let p0 = plan(self.cfg(), self.chosen().len(), self.src);
        let total0 = p0.as_ref().map_or(1, |p| p.sheets.len());
        self.sheet = self.sheet.min(total0 - 1);
        if let Ok(p) = &p0 {
            self.filmstrip(ctx, p, total0);
        }

        // Satu panel bawah gabungan agar kartu export (kiri) dan nav (tengah) selalu setinggi & sejajar persis
        let footer_frame = egui::Frame::none().inner_margin(egui::Margin::same(opsi_pad_x));
        egui::TopBottomPanel::bottom("footer").show_separator_line(false).frame(footer_frame).show(ctx, |ui| {
            let full = ui.available_width();
            let gap = if compact { 8.0_f32 } else { 12.0_f32 };
            let left_w = (opsi_w - 2.0 * opsi_pad_x).min(full);
            let right_w = (full - left_w - gap).max(0.0);
            let mut base = card_frame(ui.style());
            if compact {
                base.rounding = egui::Rounding::same(12.0);
            }
            let pad_y = if compact { 6.0_f32 } else { 10.0_f32 };
            let pad_xl = if compact { 6.0_f32 } else { 8.0_f32 };
            let pad_xr = if compact { 6.0_f32 } else { base.inner_margin.left };
            let content_h = self.footer_h[0].max(self.footer_h[1]);
            let bar_h = content_h + 2.0 * pad_y;
            let origin = ui.cursor().min;

            let left_shadow_slot = ui.painter().add(egui::Shape::Noop);
            let left_box_slot = ui.painter().add(egui::Shape::Noop);
            let right_shadow_slot = ui.painter().add(egui::Shape::Noop);
            let right_box_slot = ui.painter().add(egui::Shape::Noop);

            let left_inner = Rect::from_min_size(
                pos2(origin.x + pad_xl, origin.y + pad_y),
                vec2((left_w - 2.0 * pad_xl).max(0.0), content_h),
            );
            let mut left_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            let left_pad = ((content_h - self.footer_h[0]) / 2.0).max(0.0);
            if left_pad > 0.0 {
                left_ui.add_space(left_pad);
            }
            let left_content = left_ui.scope(|ui| {
                let export = egui::Button::new(egui::RichText::new("Export PDF").strong().color(on)).fill(rgb(accent));
                let size = vec2(ui.available_width(), if compact { 28.0 } else { 32.0 });
                let ready = self.ready && !self.dirty && !self.gen_busy && self.ready_pdf.is_some();
                if ui.add_enabled_ui(ready, |ui| ui.add_sized(size, export)).inner.clicked() {
                    self.export();
                }
                let hint = if self.input.is_none() && self.status.is_empty() {
                    self.t("Buka PDF dulu", "Open a PDF first").to_string()
                } else if self.gen_busy {
                    self.t("Menyusun preview...", "Building preview...").to_string()
                } else {
                    self.status.clone()
                };
                if !hint.is_empty() {
                    ui.vertical_centered(|ui| ui.small(hint));
                }
            });
            let left_raw_h = left_content.response.rect.height();

            let right_inner = Rect::from_min_size(
                pos2(origin.x + left_w + gap + pad_xr, origin.y + pad_y),
                vec2((right_w - 2.0 * pad_xr).max(0.0), content_h),
            );
            let mut right_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            let right_pad = ((content_h - self.footer_h[1]) / 2.0).max(0.0);
            if right_pad > 0.0 {
                right_ui.add_space(right_pad);
            }
            let right_content = right_ui.scope(|ui| {
                if compact {
                    for style in [egui::TextStyle::Body, egui::TextStyle::Button] {
                        ui.style_mut().text_styles.insert(style, FontId::proportional(11.0));
                    }
                    ui.spacing_mut().button_padding = vec2(5.0, 2.0);
                    ui.spacing_mut().item_spacing = vec2(3.5, 3.0);
                    ui.spacing_mut().interact_size = vec2(22.0, 22.0);
                }
                let pad = ((ui.available_width() - self.bars[0]) / 2.0).max(0.0);
                let nav_h = if compact { 22.0 } else { 28.0 };
                let sheet_w = if compact { 72.0 } else { 130.0 };
                let side_w = if compact { 88.0 } else { 120.0 };
                let zoom_w = if compact { 38.0 } else { 52.0 };
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(pad);
                    let start = ui.cursor().left();
                    let saddle = self.folded();
                    if ui.button("|<").clicked() {
                        self.sheet = 0;
                    }
                    if ui.button("<").clicked() {
                        self.sheet = self.sheet.saturating_sub(if self.pair() { 2 } else { 1 });
                    }
                    let (n, all) = if self.two_sided() { (self.sheet / 2 + 1, total0.div_ceil(2)) } else { (self.sheet + 1, total0) };
                    let label = egui::Label::new(format!("{} {n} / {all}", self.t("Lembar", "Sheet")));
                    ui.add_sized([sheet_w, nav_h], label);
                    if ui.button(">").clicked() {
                        self.sheet = (self.sheet + if self.pair() { 2 } else { 1 }).min(total0 - 1);
                    }
                    if ui.button(">|").clicked() {
                        self.sheet = total0 - 1;
                    }
                    if saddle && !self.both {
                        let side = if self.sheet % 2 == 0 { self.t("Sisi depan", "Front side") }
                            else { self.t("Sisi belakang", "Back side") };
                        if ui.add_sized([side_w, nav_h], egui::Button::new(side)).clicked() {
                            self.sheet = (self.sheet ^ 1).min(total0 - 1);
                        }
                    }
                    ui.separator();
                    if ui.button("−").clicked() {
                        self.pzoom = (self.pzoom / 1.25).max(1.0);
                    }
                    ui.add_sized([zoom_w, nav_h], egui::Label::new(format!("{:.0}%", self.pzoom * 100.0)));
                    if ui.button("+").clicked() {
                        self.pzoom = (self.pzoom * 1.25).min(8.0);
                    }
                    if ui.button(self.t("Pas", "Fit")).clicked() {
                        self.pzoom = 1.0;
                    }
                    {
                        let label = self.t("Dua sisi", "Both sides");
                        ui.checkbox(&mut self.both, label);
                    }
                    if self.input.is_some() {
                        let label = self.t("Nomor halaman", "Page numbers");
                        ui.checkbox(&mut self.numbers, label);
                    }
                    self.bars[0] = ui.min_rect().right() - start;
                });
                if let Ok(p) = &p0 {
                    let mut info = format!("{} {} × {} · {} {:.1}%", self.t("Susunan", "Layout"), p.cols, p.rows,
                        self.t("Skala", "Scale"), p.scale * 100.0);
                    let blanks = (p.sheets.len() * p.sheets[0].len()).saturating_sub(self.chosen().len());
                    if self.folded() && blanks > 0 {
                        info += &format!(" · {} {blanks}", self.t("Halaman kosong:", "Blank pages:"));
                    }
                    ui.vertical_centered(|ui| ui.label(info));
                }
            });
            let right_raw_h = right_content.response.rect.height();

            if (left_raw_h - self.footer_h[0]).abs() > 0.5 || (right_raw_h - self.footer_h[1]).abs() > 0.5 {
                self.footer_h = [left_raw_h, right_raw_h];
                ctx.request_repaint();
            }

            let outer_h = (left_raw_h.max(right_raw_h) + 2.0 * pad_y).max(bar_h);
            let left_rect = Rect::from_min_size(origin, vec2(left_w, outer_h));
            let right_rect = Rect::from_min_size(pos2(origin.x + left_w + gap, origin.y), vec2(right_w, outer_h));
            ui.painter().set(left_shadow_slot, base.shadow.as_shape(left_rect, base.rounding));
            ui.painter().set(left_box_slot, egui::epaint::RectShape::new(left_rect, base.rounding, base.fill, base.stroke));
            ui.painter().set(right_shadow_slot, base.shadow.as_shape(right_rect, base.rounding));
            ui.painter().set(right_box_slot, egui::epaint::RectShape::new(right_rect, base.rounding, base.fill, base.stroke));
            ui.allocate_space(vec2(full, outer_h));
        });

        egui::SidePanel::left("opsi").show_separator_line(false)
            .frame(egui::Frame::none().inner_margin(egui::Margin { left: opsi_pad_x, right: opsi_pad_x, top: 4.0, bottom: 0.0 })).exact_width(opsi_w).resizable(false).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // baris "label + angka mm"
                let mm = |ui: &mut egui::Ui, label: &str, v: &mut f32, min: f32, max: f32| {
                    ui.label(label);
                    let drag = egui::DragValue::new(v).update_while_editing(false).range(min..=max).speed(0.1).max_decimals(2).unit();
                    let changed = ui.add(drag).changed();
                    ui.end_row();
                    changed
                };
                ui.add_space(4.0);
                card(ui, 1, "Mode", "mode", true, |ui| {
                    let modes = [
                        (Kind::Nup, "N-Up"),
                        (Kind::Repeat, "Step & Repeat"),
                        (Kind::Saddle, "Saddle Stitch"),
                        (Kind::Perfect, "Perfect Bound"),
                        (Kind::Stack, "Cut & Stack"),
                    ];
                    let current = modes.iter().find(|(k, _)| *k == self.kind).map_or("N-Up", |(_, name)| *name);
                    egui::ComboBox::from_id_salt("mode_combo")
                        .selected_text(current)
                        .width((ui.available_width() - if compact { 6.0 } else { 8.0 }).max(40.0))
                        .show_ui(ui, |ui| {
                            for (kind, name) in modes {
                                let selected = self.kind == kind;
                                if ui.selectable_label(selected, name).clicked() && !selected {
                                    self.kind = kind;
                                    self.sheet = 0;
                                    changed = true;
                                }
                            }
                        });
                });
                let saddle = self.folded();
                card(ui, 2, self.t("Kertas & ukuran", "Paper & size"), "kertas", true, |ui| {
                    let title = self.t("Kertas cetak", "Print sheet");
                    changed |= size_picker(ui, title, PAPERS, &mut self.o.width, &mut self.o.height, &mut self.custom_paper, (320.0, 450.0), self.en, "kertas", &mut self.sizes[0], &mut self.size_names[0]);
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    let title = self.t("Ukuran jadi", "Finished size");
                    changed |= size_picker(ui, title, ITEMS, &mut self.o.item_w, &mut self.o.item_h, &mut self.custom_item, (148.0, 210.0), self.en, "jadi", &mut self.sizes[1], &mut self.size_names[1]);
                    ui.horizontal(|ui| {
                        ui.label(self.t("Jumlah halaman", "Page count"));
                        let drag = egui::DragValue::new(&mut self.pages).update_while_editing(false).range(1..=2000);
                        changed |= ui.add_enabled(self.input.is_none(), drag).changed();
                    });
                    if self.input.is_some() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(self.t("Dari hal.", "From page"));
                            changed |= ui.add(egui::DragValue::new(&mut self.o.from).update_while_editing(false).range(1..=self.file_pages)).changed();
                            ui.label(self.t("sampai", "to"));
                            changed |= ui.add(egui::DragValue::new(&mut self.o.to).update_while_editing(false).range(self.o.from..=self.file_pages)).changed();
                        });
                    }
                    let mut keep = !self.o.stretch;
                    let label = self.t("Proporsional", "Keep proportions");
                    if ui.checkbox(&mut keep, label).changed() {
                        self.o.stretch = !keep;
                        changed = true;
                    }
                });
                card(ui, 3, self.t("Susunan", "Layout"), "susunan", true, |ui| {
                    if saddle {
                        ui.label(self.t("Halaman per sisi", "Pages per side"));
                        changed |= seg(ui, &mut self.o.up, &[(0, "Auto"), (2, "2-Up"), (4, "4-Up"), (8, "8-Up")]);
                        if self.kind == Kind::Perfect {
                            ui.label(self.t("Halaman per katern (2-Up)", "Pages per section (2-Up)"));
                            changed |= seg(ui, &mut self.section, &[(8, "8"), (16, "16"), (32, "32")]);
                        }
                        ui.separator();
                        let (all, body, cover) = (self.t("Semua", "All"), self.t("Isi", "Body"), "Cover");
                        ui.label(self.t("Pisahkan cover", "Separate cover"));
                        if seg(ui, &mut self.o.part, &[(0, all), (1, body), (2, cover)]) {
                            self.sheet = 0;
                            changed = true;
                        }
                        if self.o.part != 0 {
                            let (two, one) = (self.t("Bolak-balik (2+2)", "Two-sided (2+2)"), self.t("Satu muka (1+1)", "One-sided (1+1)"));
                            changed |= seg(ui, &mut self.o.cover_single, &[(false, two), (true, one)]);
                        }
                        if self.o.part == 2 && self.kind == Kind::Perfect {
                            ui.horizontal(|ui| {
                                ui.label(self.t("Tebal punggung", "Spine width"));
                                let drag = egui::DragValue::new(&mut self.spine).update_while_editing(false)
                                    .range(0.0..=100.0).speed(0.1).unit();
                                changed |= ui.add(drag).changed();
                            });
                        }
                        return;
                    }
                    let (one, two) = (self.t("1 muka", "One-sided"), self.t("Bolak-balik", "Two-sided"));
                    changed |= seg(ui, &mut self.o.duplex, &[(false, one), (true, two)]);
                    let label = self.t("Kolom/baris otomatis", "Auto columns/rows");
                    changed |= ui.checkbox(&mut self.auto_grid, label).changed();
                    if self.auto_grid {
                        if let Ok(p) = plan(self.cfg(), self.chosen().len(), self.src) {
                            let got = self.t("Dapat per lembar", "Per sheet");
                            ui.label(format!("{got}: {} × {} = {}", p.cols, p.rows, p.cols * p.rows));
                        }
                        return;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(self.t("Kolom", "Columns"));
                        changed |= ui.add(egui::DragValue::new(&mut self.cols).update_while_editing(false).range(1..=12)).changed();
                        ui.label(self.t("Baris", "Rows"));
                        changed |= ui.add(egui::DragValue::new(&mut self.rows).update_while_editing(false).range(1..=12)).changed();
                    });
                });
                card(ui, 4, "Bleed", "bleed", false, |ui| {
                    egui::Grid::new("bleed_grid").num_columns(2).show(ui, |ui| {
                        changed |= mm(ui, "Bleed", &mut self.o.bleed, 0.0, 20.0);
                    });
                    let (file, grow) = (self.t("Sudah ada di file", "Already in file"), self.t("Perbesar", "Enlarge"));
                    let mut source = if self.o.mirror { 2 } else if self.o.make_bleed { 1 } else { 0 };
                    if seg(ui, &mut source, &[(0, file), (1, grow), (2, "Mirror")]) {
                        self.o.make_bleed = source == 1;
                        self.o.mirror = source == 2;
                        changed = true;
                    }
                    if self.input.is_some() {
                        if ui.button(self.t("Deteksi bleed file", "Detect file bleed")).clicked() {
                            let item = (self.o.item_w, self.o.item_h);
                            let path = self.original_input().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                            match crate::detect_bleed(&path, item) {
                                Some(b) => {
                                    (self.o.bleed, self.o.make_bleed, self.o.mirror) = (b, false, false);
                                    self.bleed_status = format!("Bleed: {b} mm");
                                    changed = true;
                                }
                                None => {
                                    self.bleed_status = self.t("Tidak terbaca: pilih Ukuran jadi dulu",
                                        "Not found: choose a Finished size first").into();
                                }
                            }
                        }
                        if !self.bleed_status.is_empty() {
                            ui.label(&self.bleed_status);
                        }
                    }
                });
                card(ui, 5, self.t("Margin & jarak", "Margins & gaps"), "margin", false, |ui| {
                    ui.horizontal(|ui| {
                        egui::Grid::new("margin_grid").num_columns(2).show(ui, |ui| {
                            let names = [self.t("Margin atas", "Top margin"), self.t("Margin bawah", "Bottom margin"),
                                self.t("Margin kiri", "Left margin"), self.t("Margin kanan", "Right margin")];
                            for (i, label) in names.into_iter().enumerate() {
                                if mm(ui, label, &mut self.margins[i], 0.0, 50.0) {
                                    changed = true;
                                    if self.link {
                                        self.margins = [self.margins[i]; 4];
                                    }
                                }
                            }
                        });
                        ui.vertical(|ui| {
                            ui.add_space(if compact { 34.0 } else { 52.0 }); // kira-kira di tengah empat kolom
                            let icon = if self.link { "🔒" } else { "🔓" };
                            let hint = self.t("Samakan semua margin", "Link all margins");
                            if ui.selectable_label(self.link, icon).on_hover_text(hint).clicked() {
                                self.link = !self.link;
                                if self.link {
                                    self.margins = [self.margins[0]; 4];
                                    changed = true;
                                }
                            }
                        });
                    });
                    egui::Grid::new("gap_grid").num_columns(2).show(ui, |ui| {
                        if saddle {
                            let (spine, fold) = (self.t("Jarak punggung", "Spine gap"), self.t("Jarak antar lipatan", "Fold gap"));
                            changed |= mm(ui, spine, &mut self.saddle_gap, 0.0, 50.0);
                            changed |= mm(ui, fold, &mut self.o.fold_gap, 0.0, 30.0);
                        } else {
                            let label = self.t("Jarak antar item", "Item gap");
                            changed |= mm(ui, label, &mut self.gap, 0.0, 50.0);
                        }
                    });
                    ui.separator();
                    egui::Grid::new("koreksi_grid").num_columns(2).show(ui, |ui| {
                        if saddle {
                            let label = self.t("Creep per lembar", "Creep per sheet");
                            changed |= mm(ui, label, &mut self.o.creep, 0.0, 2.0);
                        }
                        let (sx, sy) = (self.t("Geser kanan", "Shift right"), self.t("Geser atas", "Shift up"));
                        changed |= mm(ui, sx, &mut self.o.shift_x, -50.0, 50.0);
                        changed |= mm(ui, sy, &mut self.o.shift_y, -50.0, 50.0);
                    });
                });
                card(ui, 6, self.t("Tanda potong", "Crop marks"), "tanda", false, |ui| {
                    let label = self.t("Tampilkan", "Show");
                    changed |= ui.checkbox(&mut self.o.marks, label).changed();
                    let label = self.t("Tanda registrasi", "Registration marks");
                    changed |= ui.checkbox(&mut self.o.reg, label).changed();
                    changed |= ui.checkbox(&mut self.o.colorbar, "Color bar").changed();
                    let label = self.t("Nama file", "File name");
                    changed |= ui.checkbox(&mut self.o.info, label).changed();
                    egui::Grid::new("tanda_grid").num_columns(2).show(ui, |ui| {
                        let (len, off) = (self.t("Panjang", "Length"), self.t("Jarak", "Offset"));
                        changed |= mm(ui, len, &mut self.o.mark_len, 0.0, 30.0);
                        changed |= mm(ui, off, &mut self.o.mark_off, 0.0, 30.0);
                        ui.label(self.t("Tebal", "Weight"));
                        let drag = egui::DragValue::new(&mut self.o.mark_w).update_while_editing(false)
                            .range(0.1..=3.0).speed(0.01).max_decimals(2).suffix(" pt");
                        changed |= ui.add(drag).changed();
                        ui.end_row();
                    });
                });
            });
        });

        self.dirty |= changed;
        if self.dirty && !self.gen_busy && !ctx.input(|i| i.pointer.any_down()) {
            self.dirty = false;
            if self.input.is_some() {
                self.refresh_src();
            }
            let total = plan(self.cfg(), self.chosen().len(), self.src).map_or(1, |p| p.sheets.len());
            self.sheet = self.sheet.min(total - 1);
            if self.input.is_some() {
                self.start_generate(ctx);
            }
        }

        let p = plan(self.cfg(), self.chosen().len(), self.src);
        let total = p.as_ref().map_or(1, |p| p.sheets.len());
        self.sheet = self.sheet.min(total - 1);

        let cp_frame = egui::Frame::none().inner_margin(egui::Margin::same(if compact { 4.0 } else { 8.0 }));
        egui::CentralPanel::default().frame(cp_frame).show(ctx, |ui| {
            let Ok(p) = p else {
                ui.centered_and_justified(|ui| {
                    ui.label(self.t("Halaman tidak muat. Perbesar kertas atau kurangi margin.",
                        "Page does not fit. Use a larger sheet or smaller margin."))
                });
                return;
            };
            if ui.rect_contains_pointer(ui.max_rect()) {
                self.pzoom = (self.pzoom * ctx.input(|i| i.zoom_delta())).clamp(1.0, 8.0);
                if self.pzoom <= 1.0 {
                    self.scroll += ctx.input(|i| i.raw_scroll_delta.y);
                    if self.scroll <= -30.0 {
                        self.sheet = (self.sheet + if self.pair() { 2 } else { 1 }).min(total - 1);
                        self.scroll = 0.0;
                    } else if self.scroll >= 30.0 {
                        self.sheet = self.sheet.saturating_sub(if self.pair() { 2 } else { 1 });
                        self.scroll = 0.0;
                    }
                }
            }
            if self.ready {
                self.render(ctx, total);
            }
            let shown = if self.pair() {
                let mut both = vec![self.sheet & !1, (self.sheet | 1).min(total - 1)];
                both.dedup();
                both
            } else {
                vec![self.sheet]
            };
            let n = shown.len() as f32;
            let avail = if compact {
                ui.available_size() - vec2(8.0 * n, if self.pair() { 26.0 } else { 8.0 })
            } else {
                ui.available_size() - vec2(16.0 * n, 44.0)
            };
            let k = (avail.x / (p.w * n)).min(avail.y / p.h).max(0.05) * self.pzoom;
            let pad = ((avail - vec2(p.w * n, p.h) * k) / 2.0).max(vec2(0.0, 0.0));
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(pad.y);
                ui.horizontal(|ui| {
                    ui.add_space(pad.x);
                    for index in shown {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            if self.pair() {
                                let name = if !self.two_sided() {
                                    format!("{} {}", self.t("Lembar", "Sheet"), index + 1)
                                } else if index % 2 == 0 {
                                    self.t("Depan", "Front").to_string()
                                } else {
                                    self.t("Belakang", "Back").to_string()
                                };
                                let label_h = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
                                let (rect, _) = ui.allocate_exact_size(vec2((p.w * k).max(1.0), label_h), egui::Sense::hover());
                                ui.painter().with_clip_rect(rect).text(
                                    rect.left_center(),
                                    egui::Align2::LEFT_CENTER,
                                    name,
                                    egui::TextStyle::Body.resolve(ui.style()),
                                    ui.visuals().text_color(),
                                );
                            }
                            self.side(ui, &p, index, k);
                        });
                    }
                });
            });
        });

        // jendela alat mengambang di atas tampilan utama
        let ct = CardTheme::from_index(self.theme);
        let sr = ctx.screen_rect();
        let est_pos = pos2(360.0_f32.min((sr.right() - 350.0).max(12.0)), 140.0);
        let tile_pos = pos2(380.0_f32.min((sr.right() - 350.0).max(12.0)), 160.0);
        let corner_preset = pos2((sr.right() - 350.0).max(12.0), 70.0);
        let corner_settings = pos2((sr.right() - 400.0).max(12.0), 70.0);
        let mut open = self.tools;
        let est_title = if self.en { "Paper estimate" } else { "Hitungan bahan" };
        tool_window(ctx, est_title, Some("jendela_bahan"), WinIcon::Estimate, ct, &mut open, 330.0, est_pos, false, |ui| {
            self.estimate(ui, ct);
        });
        self.tools = open;
        let num_w = if self.number_tab == 0 && self.input.is_some() {
            720.0_f32.min((sr.width() - 40.0).max(380.0))
        } else if self.number_tab == 1 && self.sheet_on {
            440.0_f32
        } else {
            380.0_f32
        };
        let num_pos = pos2(340.0_f32.min((sr.right() - num_w - 20.0).max(12.0)), 90.0);
        let mut open = self.number_open;
        let num_title = if self.en { "Text & numbers" } else { "Nomor & teks" };
        tool_window(ctx, num_title, Some("jendela_nomor"), WinIcon::Number, ct, &mut open, num_w, num_pos, true, |ui| {
            self.number_window(ui, ct);
        });
        self.number_open = open;
        let mut open = self.preset_open;
        tool_window(ctx, "Preset", None, WinIcon::Preset, ct, &mut open, 330.0, corner_preset, false, |ui| {
            let changed = self.preset_menu(ui, ct);
            self.dirty |= changed;
        });
        self.preset_open = open;
        let mut open = self.settings_open;
        let set_title = if self.en { "Settings" } else { "Pengaturan" };
        tool_window(ctx, set_title, Some("jendela_pengaturan"), WinIcon::Settings, ct, &mut open, 380.0, corner_settings, true, |ui| {
            self.settings_menu(ui, ctx, ct);
        });
        self.settings_open = open;
        let mut open = self.tile_open;
        tool_window(ctx, "Tile poster", None, WinIcon::Tile, ct, &mut open, 330.0, tile_pos, false, |ui| {
            self.tile_window(ui, ct);
        });
        self.tile_open = open;
    }
}

pub fn start() -> Res<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1360.0, 800.0]).with_app_id("quick-imposing")
            .with_icon(egui::IconData {
                rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
                width: 256,
                height: 256,
            }),
        ..Default::default()
    };
    eframe::run_native("Quick Imposing", options, Box::new(|cc| {
        let mut app = App::new();
        app.updater.auto_check(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(app.zoom);
        Ok(Box::new(app))
    }))
        .map_err(|e| e.to_string().into())
}
