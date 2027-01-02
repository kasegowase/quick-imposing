//! Baris atas: logo, tombol file, nama file, Tools

use super::*;

impl App {
    pub(super) fn header(&mut self, ctx: &egui::Context) {
        let (_, bg, _, _, _, accent) = THEMES[self.theme];
        let on = rgb(if self.theme == 0 { 0xffffff } else { bg });
        let mut head = card_frame(&ctx.style());
        head.inner_margin = egui::Margin::symmetric(8.0, 3.0);
        head.outer_margin = egui::Margin::same(4.0);
        egui::TopBottomPanel::top("header").show_separator_line(false).frame(head).show(ctx, |ui| {
            if ctx.zoom_factor() != self.zoom {
                self.zoom = ctx.zoom_factor();
                self.save_config();
            }
            // tiap bagian ditaruh di kotak sendiri supaya tepat di tengah baris
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), egui::Sense::hover());
            let middle = row.center().y;

            let uri = format!("bytes://logo{}.svg", self.theme);
            ctx.include_bytes(uri.clone(), self.logos[self.theme].clone());
            let size = vec2(133.0, 24.0);
            let px = size * ctx.pixels_per_point() * 2.0;
            let hint = egui::load::SizeHint::Size(px.x.round() as u32, px.y.round() as u32);
            if let Ok(egui::load::TexturePoll::Ready { texture }) =
                ctx.try_load_texture(&uri, egui::TextureOptions::LINEAR, hint)
            {
                let logo = Rect::from_min_size(pos2(row.left(), middle - size.y / 2.0), size);
                ui.put(logo, egui::Image::new(texture).fit_to_exact_size(size));
            }

            let right_left = (row.left() + size.x + 12.0).min(row.right());
            let right = Rect::from_min_max(pos2(right_left, middle - 12.0), pos2(row.right(), middle + 12.0));
            let mut side = ui.new_child(egui::UiBuilder::new().max_rect(right)
                .layout(egui::Layout::right_to_left(egui::Align::Center)));
            side.spacing_mut().interact_size.y = 23.0;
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
                    self.edited_from = None;
                    if self.input.is_some() {
                        self.manual_clear();
                    }
                    self.load_file(f);
                }
            }
            if let Some(path) = self.original_input().cloned() {
                if ui.button(self.t("Tutup file", "Close file")).clicked() {
                    self.close_file();
                }
                if ui.button(self.t("Muat ulang", "Reload")).clicked() {
                    // muat ulang = baca file asli lagi, hasil Page tools dibuang
                    if self.edited_from.take().is_some() {
                        self.manual_clear();
                    }
                    self.load_file(path.clone());
                }
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let label = if self.edited_from.is_some() {
                    format!("{name} ({})", self.t("halaman diubah", "pages edited"))
                } else if self.numbered_from.is_some() {
                    format!("{name} ({})", self.t("bernomor", "numbered"))
                } else {
                    name
                };
                ui.add(egui::Label::new(label).truncate());
            }
        });
    }
}
