//! Satuan tampilan. Nilai di dalam program selalu mm.
use eframe::egui::DragValue;
use std::sync::atomic::{AtomicUsize, Ordering};

/// (nama, mm per satuan, angka desimal)
pub const UNITS: [(&str, f64, usize); 3] = [("mm", 1.0, 2), ("cm", 10.0, 3), ("inch", 25.4, 4)];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn get() -> usize {
    CURRENT.load(Ordering::Relaxed).min(2)
}

pub fn set(unit: usize) {
    CURRENT.store(unit, Ordering::Relaxed);
}

pub trait Unit<'a> {
    fn unit(self) -> DragValue<'a>;
}

impl<'a> Unit<'a> for DragValue<'a> {
    fn unit(self) -> DragValue<'a> {
        let (name, mm, decimals) = UNITS[get()];
        self.suffix(format!(" {name}"))
            .speed(0.1)
            .custom_formatter(move |v, _| {
                let text = format!("{:.*}", decimals, v / mm);
                text.trim_end_matches('0').trim_end_matches('.').to_string()
            })
            .custom_parser(move |t| t.trim().replace(',', ".").parse::<f64>().ok().map(|v| v * mm))
    }
}
