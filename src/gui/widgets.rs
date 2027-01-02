//! Komponen UI yang dipakai berulang

use super::*;

/// Lebar panel kiri ("opsi") dan batas atas panel kanan ("film") mengikuti lebar jendela.
/// Di layar lebar (>= 1060 pt) semua ukuran tetap normal.
pub(super) fn panel_widths(screen_w: f32) -> (bool, f32, f32) {
    if screen_w >= 1060.0 {
        return (false, 280.0, 360.0);
    }
    let t = ((screen_w - 640.0) / (1060.0 - 640.0)).clamp(0.0, 1.0);
    let opsi_w = 196.0 + t * (280.0 - 196.0);
    let film_max = (screen_w * 0.105).clamp(66.0, 150.0);
    (true, opsi_w, film_max)
}

/// Lebar panel kiri: otomatis kalau belum pernah digeser (`chosen` = 0),
/// selain itu pilihan pengguna, dibatasi supaya preview tetap kebagian tempat
pub(super) fn side_width(screen_w: f32, chosen: f32) -> f32 {
    let (_, auto, _) = panel_widths(screen_w);
    if chosen <= 0.0 {
        return auto;
    }
    let min = auto.min(220.0);
    chosen.clamp(min, (screen_w * 0.4).min(440.0).max(min))
}

/// Nama keluarga huruf tebal untuk jendela alat
const TOOL_FAMILY: &str = "alat";

/// Pakai Inter Medium (lisensi OFL, lihat src/font) untuk seluruh tampilan.
/// Huruf bawaan egui tetap jadi cadangan untuk simbol.
pub(super) fn install_tool_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("inter".to_owned(), egui::FontData::from_static(include_bytes!("../font/Inter-Medium.otf")));
    let mut list = vec!["inter".to_owned()];
    list.extend(fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(egui::FontFamily::Name(TOOL_FAMILY.into()), list.clone());
    fonts.families.insert(egui::FontFamily::Proportional, list);
    ctx.set_fonts(fonts);
}

/// Huruf untuk teks yang dilukis sendiri, ikut keluarga huruf di tempat itu
fn ui_font(ui: &egui::Ui, size: f32) -> FontId {
    let family = ui.style().text_styles.get(&egui::TextStyle::Body).map_or(egui::FontFamily::Proportional, |f| f.family.clone());
    FontId::new(size, family)
}

/// Huruf tebal dan jarak rapat untuk seluruh isi jendela alat
fn dense_style(ui: &mut egui::Ui) {
    let family = egui::FontFamily::Name(TOOL_FAMILY.into());
    let sizes = [(egui::TextStyle::Heading, 14.0), (egui::TextStyle::Body, 12.0),
        (egui::TextStyle::Button, 12.0), (egui::TextStyle::Small, 10.0)];
    for (style, size) in sizes {
        ui.style_mut().text_styles.insert(style, FontId::new(size, family.clone()));
    }
    let s = ui.spacing_mut();
    s.button_padding = vec2(6.0, 2.0);
    s.interact_size = vec2(36.0, 20.0);
    s.icon_width = 14.0;
}

/// Pilihan bersegmen: semua tombol sama lebar, yang aktif berwarna aksen
pub(super) fn seg<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str)]) -> bool {
    let mut changed = false;
    let (compact, opsi_w, _) = panel_widths(ui.ctx().screen_rect().width());
    let side_gap = if compact { 4.0 } else { 8.0 };
    let pad = if compact { 2.0 } else { 3.0 };
    let gap = if compact { 2.0 } else { 3.0 };
    let btn_h = if compact { 18.0 } else { 20.0 };
    let font = if compact {
        (9.0 + 2.0 * ((opsi_w - 196.0) / 84.0).clamp(0.0, 1.0)).clamp(9.0, 11.0)
    } else {
        11.5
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
                // label terpanjang harus muat, kalau tidak tombolnya melebar dan kartunya ikut nabrak
                let widest = items.iter()
                    .map(|&(_, l)| ui.painter().layout_no_wrap(l.to_string(), FontId::proportional(font), Color32::WHITE).size().x)
                    .fold(1.0_f32, f32::max);
                let room = each - 2.0 * ui.spacing().button_padding.x - 1.0;
                let font = (font * (room / widest).min(1.0)).max(7.0);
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

/// Baris menu selebar popup. `open`: Some kalau bisa dibuka ke bawah.
pub(super) fn menu_row(ui: &mut egui::Ui, icon: WinIcon, title: &str, open: Option<bool>) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), egui::Sense::click());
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
    draw_win_icon(painter, spot, icon, accent);
    painter.text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(12.0), text);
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
pub(super) fn card(ui: &mut egui::Ui, number: usize, title: &str, id: &str, open: bool, body: impl FnOnce(&mut egui::Ui)) {
    let (compact, opsi_w, _) = panel_widths(ui.ctx().screen_rect().width());
    let s = if compact { ((opsi_w - 196.0) / 84.0).clamp(0.0, 1.0) } else { 1.0 };
    let mut frame = card_frame(ui.style());
    frame.outer_margin = egui::Margin::symmetric(0.0, 2.0);
    frame.inner_margin = egui::Margin::symmetric(if compact { 7.0 } else { 10.0 }, if compact { 3.0 } else { 4.0 });
    frame.rounding = egui::Rounding::same(10.0);
    frame.shadow = shadow(3.0, 10.0, 45);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), ui.make_persistent_id(id), open);
        let row_h = if compact { 18.0 } else { 20.0 };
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
        let badge_r = if compact { 8.0 } else { 9.0 };
        let num_font = if compact { 9.0 } else { 10.0 };
        let title_x = if compact { 22.0 } else { 26.0 };
        let title_font = if compact { 11.0 + 2.0 * s } else { 13.0 };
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
        let body_font = if compact { 9.5 + 2.0 * s } else { 12.0 };
        state.show_body_unindented(ui, |ui| {
            for style in [egui::TextStyle::Body, egui::TextStyle::Button] {
                ui.style_mut().text_styles.insert(style, FontId::proportional(body_font));
            }
            if compact {
                ui.spacing_mut().button_padding = vec2(5.0, 2.0);
                ui.spacing_mut().item_spacing = vec2(3.5, 3.5);
                ui.spacing_mut().interact_size = vec2(32.0, 20.0);
            }
            ui.add_space(2.0);
            body(ui);
            ui.add_space(2.0);
        });
    });
}

/// Gaya kolom input di dalam kartu (DragValue / TextEdit)
pub(super) fn card_input_style(ui: &mut egui::Ui, ct: CardTheme) {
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
    ui.spacing_mut().button_padding = vec2(7.0, 2.0);
    ui.spacing_mut().interact_size.y = 22.0;
}

/// Checkbox bergaya kartu dengan sudut kotak membulat dan warna aksen saat aktif
pub(super) fn card_checkbox(ui: &mut egui::Ui, ct: CardTheme, checked: &mut bool, label: &str) -> egui::Response {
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
pub(super) fn card_box(ui: &mut egui::Ui, ct: CardTheme, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(ct.card)
        .stroke(Stroke::new(1.0_f32, ct.ln))
        .rounding(10.0)
        .inner_margin(8.0)
        .shadow(shadow(4.0, 10.0, 51))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 5.0;
            body(ui);
        });
}

/// Judul bagian di dalam kartu dengan garis aksen kiri (4×16)
pub(super) fn card_h3(ui: &mut egui::Ui, ct: CardTheme, title: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (bar, _) = ui.allocate_exact_size(vec2(3.0, 13.0), egui::Sense::hover());
        ui.painter().rect_filled(bar, 2.0, ct.ac);
        ui.label(egui::RichText::new(title).size(13.0).strong().color(ct.tx));
    });
}

/// Kotak hasil aksen (.res)
pub(super) fn res_box(ui: &mut egui::Ui, ct: CardTheme, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(ct.res_bg)
        .stroke(Stroke::new(1.0_f32, ct.ac))
        .rounding(10.0)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                body(ui);
            });
        });
}

/// Baris form `.f`: label di kiri, DragValue rata kanan di dalam kolom cekung
pub(super) fn card_drag_row(ui: &mut egui::Ui, ct: CardTheme, label: &str, widget: impl egui::Widget) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(12.0).color(ct.tx));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let resp = ui.add_sized([84.0, 22.0], widget);
            paint_inset_top(ui.painter(), resp.rect, 6.0, ct.light);
        });
    });
}

/// Baris ringkasan `.f`: label di kiri, angka tebal di kanan
pub(super) fn card_kv_row(ui: &mut egui::Ui, ct: CardTheme, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(12.0).color(ct.tx));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).size(12.5).strong().color(ct.tx));
        });
    });
}

/// Tombol segmen gaya kartu; mengembalikan Some(indeks) saat pilihan berubah
pub(super) fn win_seg_idx(ui: &mut egui::Ui, ct: CardTheme, current: usize, labels: &[&str]) -> Option<usize> {
    let mut picked = None;
    let avail = ui.available_width().max(60.0);
    let n = labels.len().max(1) as f32;
    let pad = 3.0;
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
                        egui::RichText::new(label).size(12.0).strong().color(ct.on)
                    } else {
                        egui::RichText::new(label).size(12.0).color(ct.tx)
                    };
                    let sh_idx = ui.painter().add(egui::Shape::Noop);
                    let fill = if on { ct.ac } else { Color32::TRANSPARENT };
                    let btn = egui::Button::new(text).fill(fill).stroke(Stroke::NONE).rounding(8.0);
                    let resp = ui.add_sized([each, 22.0], btn);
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
pub(super) fn go_button(ui: &mut egui::Ui, ct: CardTheme, label: &str, full_width: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), ui_font(ui, 12.5), ct.on);
    let w = if full_width { ui.available_width() } else { (galley.size().x + 22.0).max(60.0) };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), egui::Sense::click());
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
pub(super) fn card_sec_button(ui: &mut egui::Ui, ct: CardTheme, label: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), ui_font(ui, 12.0), ct.tx);
    let w = (galley.size().x + 18.0).max(60.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), egui::Sense::click());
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
pub(super) fn theme_swatch(ui: &mut egui::Ui, ct: CardTheme, each: f32, bg_hex: u32, ac_hex: u32, label: &str, selected: bool) -> bool {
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
pub(super) fn tool_window(
    ctx: &egui::Context,
    title: &str,
    id: Option<&str>,
    icon: WinIcon,
    ct: CardTheme,
    open: &mut bool,
    width: f32,
    default_pos: egui::Pos2,
    body: impl FnOnce(&mut egui::Ui),
) {
    let mut win_open = *open;
    // ukuran hasil tarikan pojok (lebar, tinggi isi); tanpa itu ukuran otomatis
    let size_id = egui::Id::new(("ukuran_jendela", id.unwrap_or(title)));
    let custom: Option<egui::Vec2> = ctx.data(|d| d.get_temp(size_id));
    let screen = ctx.screen_rect().size();
    let base = width;
    let width = custom.map_or(base, |s| s.x.min(screen.x - 24.0).max(base * 0.8));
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
        .default_height(4000.0) // tanpa ini egui memotong isi di tinggi bawaannya
        .default_pos(default_pos);
    if let Some(id) = id {
        window = window.id(egui::Id::new(id));
    }
    window.show(ctx, |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        // Kepala jendela (header) berwarna gradasi aksen
        let head_h = 36.0;
        let (head_rect, _) = ui.allocate_exact_size(vec2(width, head_h), egui::Sense::hover());
        let bg_slot = ui.painter().add(egui::Shape::Noop);
        let sep_slot = ui.painter().add(egui::Shape::Noop);
        // Badge ikon aksen di kiri (30×30)
        let badge = Rect::from_min_size(pos2(head_rect.left() + 9.0, head_rect.center().y - 11.0), vec2(22.0, 22.0));
        ui.painter().add(shadow(4.0, 10.0, 68).as_shape(badge, egui::Rounding::same(9.0)));
        ui.painter().rect_filled(badge, 9.0, ct.ac);
        draw_win_icon(ui.painter(), badge.center(), icon, ct.on);
        // Judul jendela
        ui.painter().text(
            pos2(badge.right() + 8.0, head_rect.center().y),
            Align2::LEFT_CENTER,
            title,
            FontId::new(14.0, egui::FontFamily::Name(TOOL_FAMILY.into())),
            ct.tx,
        );
        // Isi jendela dalam padding 12px dengan jarak antar kartu 10px
        let max_h = (ctx.screen_rect().height() - 60.0).max(180.0);
        let render_body = |ui: &mut egui::Ui| {
            egui::Frame::none()
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.set_width((width - 16.0).max(120.0));
                    dense_style(ui);
                    ui.spacing_mut().item_spacing = vec2(5.0, 6.0);
                    body(ui);
                });
        };
        let area = egui::ScrollArea::vertical().id_salt(size_id);
        let area = match custom {
            Some(s) => {
                let h = s.y.min(max_h).max(30.0);
                area.max_height(h).min_scrolled_height(h).auto_shrink([true, false])
            }
            None => area.max_height(max_h).min_scrolled_height(max_h),
        };
        // inner_rect dihitung sebelum menyusut, jadi dibatasi tinggi isi yang benar-benar tampil
        // Jendela dikecilkan: isi dipotong di dalam bingkai, jangan sampai keluar
        let old_clip = ui.clip_rect();
        if let Some(s) = custom {
            let bottom = ui.cursor().top() + s.y.min(max_h).max(30.0) - 6.0;
            let mut clip = old_clip;
            clip.max.y = clip.max.y.min(bottom);
            ui.set_clip_rect(clip);
            ui.visuals_mut().clip_rect_margin = 0.0;
        }
        let out = area.show(ui, render_body);
        ui.set_clip_rect(old_clip);
        let shown = out.content_size.y.min(out.inner_rect.height());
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
        let close_rect = Rect::from_center_size(pos2(full_head.right() - 18.0, full_head.center().y), vec2(22.0, 22.0));
        let close_resp = ui.interact(close_rect, ui.id().with("win_close"), egui::Sense::click());
        if close_resp.hovered() {
            ui.painter().rect_filled(close_rect, 6.0, mix(ct.head_top, ct.tx, 0.12));
        }
        ui.painter().text(close_rect.center(), Align2::CENTER_CENTER, "×", FontId::proportional(17.0), ct.tx);
        if close_resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *open = false;
        }
        // Pegangan di pojok kanan bawah: tarik untuk ubah ukuran, klik dua kali kembali otomatis
        let corner = pos2(full_head.right(), ui.min_rect().bottom());
        let grip = ui.interact(Rect::from_min_max(corner - vec2(18.0, 18.0), corner), size_id.with("grip"), egui::Sense::click_and_drag());
        for d in [5.0_f32, 9.0, 13.0] {
            let line = [corner - vec2(d, 3.0), corner - vec2(3.0, d)];
            ui.painter().line_segment(line, Stroke::new(1.0_f32, if grip.hovered() { ct.ac } else { ct.ln }));
        }
        if grip.dragged() {
            let now = custom.map_or(vec2(width, shown), |s| vec2(width, s.y.min(max_h).max(30.0)));
            // hitung di luar data_mut: drag_delta mengunci Context juga, kalau di dalam jadi macet
            let size = now + grip.drag_delta();
            ctx.data_mut(|data| data.insert_temp(size_id, size));
        }
        if grip.double_clicked() {
            ctx.data_mut(|data| data.remove::<egui::Vec2>(size_id));
        }
        grip.on_hover_cursor(egui::CursorIcon::ResizeNwSe);
    });
    if !win_open {
        *open = false;
    }
}
