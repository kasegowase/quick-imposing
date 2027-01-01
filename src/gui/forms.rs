//! Isian ukuran kertas serta nomor dan teks

use super::*;

pub(super) const PAPERS: &[(&str, f32, f32)] = &[
    ("Otomatis", 0.0, 0.0), ("A0", 841.0, 1189.0), ("A1", 594.0, 841.0), ("A2", 420.0, 594.0),
    ("A3", 297.0, 420.0), ("A3+", 320.0, 480.0), ("A3+ (330x483)", 330.0, 483.0), ("A4", 210.0, 297.0), ("A5", 148.0, 210.0),
    ("SRA3", 320.0, 450.0), ("SRA4", 225.0, 320.0), ("B2", 500.0, 707.0), ("B3", 353.0, 500.0),
    ("B4", 250.0, 353.0), ("B5", 176.0, 250.0), ("F4 / Folio", 210.0, 330.0),
    ("Letter", 215.9, 279.4), ("Legal", 215.9, 355.6), ("Tabloid", 279.4, 431.8),
    ("12x18 inci", 304.8, 457.2), ("13x19 inci", 330.2, 482.6), ("Plano 65x100", 650.0, 1000.0),
    ("Plano 79x109", 790.0, 1090.0),
];

pub(super) const ITEMS: &[(&str, f32, f32)] = &[
    ("Ikut file", 0.0, 0.0), ("Kartu nama 90x55", 90.0, 55.0), ("ID card", 85.6, 54.0),
    ("A3", 297.0, 420.0), ("A4", 210.0, 297.0), ("A5", 148.0, 210.0), ("A6", 105.0, 148.0),
    ("B5", 176.0, 250.0), ("F4", 210.0, 330.0), ("DL flyer", 99.0, 210.0),
    ("Foto 2R", 60.0, 90.0), ("Foto 3R", 89.0, 127.0), ("Foto 4R", 102.0, 152.0),
    ("Foto 5R", 127.0, 178.0), ("Pas foto 2x3", 20.0, 30.0), ("Pas foto 3x4", 30.0, 40.0),
    ("Pas foto 4x6", 40.0, 60.0),
];

/// Pilihan template atau ukuran custom. Mengembalikan true kalau berubah.
#[allow(clippy::too_many_arguments)]
pub(super) fn size_picker(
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
pub(super) fn tr(name: &str, en: bool) -> String {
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

/// Isian nomor dan teks, dipakai tab Halaman dan Ujung kertas
pub(super) fn stick_form(ui: &mut egui::Ui, s: &mut Stick, en: bool, ct: CardTheme) {
    let t = |id: &'static str, english: &'static str| if en { english } else { id };
    let int = |ui: &mut egui::Ui, v: &mut usize, min: usize| {
        ui.add(egui::DragValue::new(v).update_while_editing(false).range(min..=9_999_999));
    };
    let head = |ui: &mut egui::Ui, text: &str| {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(text).size(12.0).strong().color(ct.note));
    };
    let gap = vec2(16.0, 9.0);

    head(ui, t("ISI", "CONTENT"));
    card_checkbox(ui, ct, &mut s.numbering, t("Pakai nomor", "Add numbers"));
    egui::Grid::new("stick_grid").num_columns(2).spacing(gap).show(ui, |ui| {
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
                    .desired_width(220.0)
                    .margin(egui::Margin::symmetric(8.0, 5.0)),
            );
            ui.end_row();
        }
    });

    head(ui, t("HURUF", "TYPE"));
    egui::Grid::new("huruf_grid").num_columns(2).spacing(gap).show(ui, |ui| {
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

    head(ui, t("POSISI", "POSITION"));
    egui::Grid::new("posisi_grid").num_columns(3).spacing(gap).show(ui, |ui| {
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
        ui.add_space(10.0);
        ui.label("Y");
        ui.add(egui::DragValue::new(&mut s.y).update_while_editing(false).range(-1000.0..=1000.0).unit());
    });

    head(ui, t("HALAMAN", "PAGES"));
    egui::Grid::new("halaman_grid").num_columns(2).spacing(gap).show(ui, |ui| {
        ui.label(t("Tiap berapa halaman", "Every N pages"));
        int(ui, &mut s.every, 1);
        ui.end_row();
        ui.label(t("Dari", "From"));
        ui.horizontal(|ui| {
            int(ui, &mut s.from, 1);
            ui.label(t("sampai (0 = akhir)", "to (0 = last)"));
            int(ui, &mut s.to, 0);
        });
        ui.end_row();
        ui.label(t("Pakai di", "Apply to"));
        ui.horizontal(|ui| {
            for (i, name) in [t("Semua", "All"), t("Ganjil", "Odd"), t("Genap", "Even")].into_iter().enumerate() {
                ui.radio_value(&mut s.parity, i, name);
            }
        });
        ui.end_row();
    });
}
