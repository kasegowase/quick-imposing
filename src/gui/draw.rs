//! Gambar vektor: gradasi, ikon, bintang

use super::*;

#[derive(Clone, Copy)]
pub(super) enum WinIcon {
    Settings,
    Preset,
    Tile,
    Estimate,
    Number,
    Data,
    Pages,
}

/// Titik sudut poligon kotak dengan sudut membulat (hanya atas atau keempat sudut)
pub(super) fn rounded_pts(r: Rect, rad: f32, all_corners: bool) -> Vec<egui::Pos2> {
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
pub(super) fn vgrad_shape(r: Rect, rad: f32, all_corners: bool, top: Color32, bot: Color32) -> egui::Shape {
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
pub(super) fn paint_vgrad(painter: &egui::Painter, r: Rect, rad: f32, all_corners: bool, top: Color32, bot: Color32) {
    painter.add(vgrad_shape(r, rad, all_corners, top, bot));
}

/// Potong poligon konveks dengan setengah-bidang f(p) <= 0 (Sutherland-Hodgman)
pub(super) fn clip_halfplane(poly: &[egui::Pos2], f: impl Fn(egui::Pos2) -> f32) -> Vec<egui::Pos2> {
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
pub(super) fn paint_star(painter: &egui::Painter, c: egui::Pos2, outer: f32, inner: f32, color: Color32) {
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
pub(super) fn draw_win_icon(painter: &egui::Painter, c: egui::Pos2, icon: WinIcon, color: Color32) {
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
        WinIcon::Data => {
            // tabel: data dari CSV
            let st = Stroke::new(1.6_f32, color);
            painter.rect_filled(Rect::from_min_size(c + vec2(-7.0, -6.5), vec2(14.0, 4.0)), 1.0, color);
            painter.rect_stroke(Rect::from_min_size(c + vec2(-7.0, -6.5), vec2(14.0, 13.0)), 1.5, st);
            painter.line_segment([c + vec2(-7.0, 2.0), c + vec2(7.0, 2.0)], st);
            painter.line_segment([c + vec2(-1.5, -2.5), c + vec2(-1.5, 6.5)], st);
        }
        WinIcon::Pages => {
            // dua lembar bertumpuk
            let st = Stroke::new(1.6_f32, color);
            painter.line_segment([c + vec2(-6.5, -7.0), c + vec2(2.5, -7.0)], st);
            painter.line_segment([c + vec2(-6.5, -7.0), c + vec2(-6.5, 3.5)], st);
            painter.rect_stroke(Rect::from_min_size(c + vec2(-3.0, -3.5), vec2(9.5, 11.0)), 1.5, st);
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
pub(super) fn paint_inset_top(painter: &egui::Painter, rect: Rect, inset_x: f32, light: bool) {
    let alpha = if light { 24 } else { 70 };
    painter.line_segment(
        [pos2(rect.left() + inset_x, rect.top() + 1.0), pos2(rect.right() - inset_x, rect.top() + 1.0)],
        Stroke::new(1.0_f32, Color32::from_black_alpha(alpha)),
    );
}
