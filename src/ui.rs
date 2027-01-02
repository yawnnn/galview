use eframe::egui;
use egui::{
    Align, CentralPanel, Color32, Event, Image, Key, Label, Modifiers,
    Response, RichText, ScrollArea, Ui, Vec2,
};
use std::{
    ops::{Mul, Sub},
    path::Path,
};

#[allow(unused)]
use crate::*;
use crate::{
    App,
    app::{Dialog, Mode},
    common::*,
};

pub trait UiExt {
    fn keys_pressed(&self) -> Vec<(Key, Modifiers)>;
}

impl UiExt for Ui {
    fn keys_pressed(&self) -> Vec<(Key, Modifiers)> {
        let mut keys = Vec::new();
        self.input(|i| {
            keys.extend(i.events.iter().filter_map(|e| match e {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            }));
        });
        keys
    }
}

fn bottom_label_size(ui: &Ui) -> (f32, f32) {
    let label_size = ui.text_style_height(&egui::TextStyle::Body);
    // window_margin is a smidgeon too much, ui.spacing().item_spacing.y is too little
    let label_tot =
        label_size + ui.style().spacing.window_margin.bottom as f32 - 1.;
    (label_size, label_tot)
}

const BASE_COLS: usize = 5;
const BASE_ROWS: usize = 3;

#[allow(unused)]
#[derive(Clone, Copy, Default, Debug)]
struct GridLayout {
    size: Vec2,
    img_size: Vec2,
    label_size: f32,
}

impl GridLayout {
    fn new(ui: &Ui, cells: usize) -> GridLayout {
        let zoom = ui.ctx().zoom_factor();
        let max_cols = ((BASE_COLS as f32) / zoom).round().max(1.0) as usize;
        let max_rows = ((BASE_ROWS as f32) / zoom).round().max(1.0) as usize;
        let cells = cells.min(max_cols * max_rows);
        if cells == 0 {
            return GridLayout::default();
        }
        let cols = cells.min(max_cols); // prioritize laying out columns
        let rows = cells.div_ceil(cols);
        let grid = Vec2::new(cols as f32, rows as f32);
        let available = ui.available_size();
        let item_spacing = ui.spacing().item_spacing;
        let mut cell_size = item_spacing * grid.sub(Vec2::ONE);
        let (label_size, label_tot) = bottom_label_size(ui);
        cell_size.y += label_tot * grid.y;
        let img_size = ((available - cell_size) / grid).max(Vec2::ZERO);

        GridLayout {
            size: grid,
            img_size,
            label_size,
        }
    }

    fn cols(&self) -> usize {
        self.size.x as usize
    }

    #[allow(unused)]
    fn rows(&self) -> usize {
        self.size.y as usize
    }
}

impl App {
    fn draw_image(&self, ui: &mut Ui, path: &Path, size: Vec2) -> Response {
        let img = Image::from_uri(path.to_uri()).fit_to_exact_size(size);
        ui.add(img)
    }

    fn draw_entry(
        &self,
        ui: &mut Ui,
        entry: &Path,
        thumb: &Path,
        grid: &GridLayout,
        hovered: bool,
        scroll_to_me_align: Option<Option<Align>>,
    ) {
        ui.set_width(grid.img_size.x);

        let img_rect =
            egui::Rect::from_min_size(ui.cursor().min, grid.img_size);
        let resp = if ui.is_rect_visible(img_rect) {
            self.draw_image(ui, thumb, grid.img_size)
        } else {
            ui.allocate_response(grid.img_size, egui::Sense::hover())
        };

        let hover_text = thumb
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy();
        let resp = resp.on_hover_text_at_pointer(hover_text);

        if hovered {
            ui.painter().rect_stroke(
                resp.rect,
                0.,
                egui::Stroke::new(3.0f32, egui::Color32::from_rgb(255, 200, 0)),
                egui::StrokeKind::Outside,
            );
        }

        if let Some(align) = scroll_to_me_align {
            resp.scroll_to_me(align);
        }

        let label = entry.file_name().unwrap().to_string_lossy();
        ui.add(Label::new(
            RichText::new(label)
                .size(grid.label_size)
                .color(Color32::GRAY)
                .strong(),
        ));
    }

    fn draw_grid(&mut self, ui: &mut Ui) {
        let grid = GridLayout::new(ui, self.entries.len());

        self.dim_x = grid.size.x as usize;
        self.dim_y = grid.size.y as usize;
        let mut prev_cursor = self.prev_frame_cursor;

        egui::Grid::new("thumb_grid")
            .num_columns(grid.cols())
            .show(ui, |ui| {
                for (i, entry) in self.entries.iter().enumerate() {
                    ui.vertical_centered(|ui| {
                        let thumb = self.find_thumbnail(entry);
                        let hovered = self.cursor == i;
                        // calling scroll_to_me every time, causes a weird glitch
                        let scroll_to_me =
                            hovered && self.cursor != self.prev_frame_cursor;
                        let scroll_to_me_align = scroll_to_me.then(|| {
                            prev_cursor = self.cursor;
                            // aligning to center causes weird glitches
                            if self.prev_frame_cursor == usize::MAX {
                                Some(egui::Align::Center)
                            } else {
                                None
                            }
                        });
                        self.draw_entry(
                            ui,
                            entry,
                            &thumb,
                            &grid,
                            hovered,
                            scroll_to_me_align,
                        );
                    });

                    if (i + 1) % grid.cols() == 0 {
                        ui.end_row();
                    }
                }
            });

        self.prev_frame_cursor = prev_cursor;
    }

    fn draw_dirs(&mut self, ui: &mut Ui) {
        ScrollArea::both().show(ui, |ui| {
            self.draw_grid(ui);
        });
    }

    fn draw_files(&mut self, ui: &mut Ui) {
        let num_entries = self.entries.len();
        let zoom = ui.ctx().zoom_factor();
        let available = ui.available_size();
        let (label_size, label_tot) = bottom_label_size(ui);
        let img_size =
            Vec2::new(available.x, available.y - label_tot).mul(zoom);

        ScrollArea::both().show(ui, |ui| {
            if self.vertical_scroll != 0 {
                let scroll_amt = available.y * 0.25; // 25% of visible height
                let delta_y = -self.vertical_scroll as f32 * scroll_amt;
                ui.scroll_with_delta(Vec2::new(0., delta_y));
                self.vertical_scroll = 0;
            }

            ui.vertical_centered(|ui| {
                self.draw_image(ui, self.entry_curr().unwrap(), img_size);
                ui.add(Label::new(
                    RichText::new(format!(
                        "{} of {num_entries}",
                        self.cursor + 1
                    ))
                    .size(label_size)
                    .color(Color32::GRAY)
                    .strong(),
                ));
            });
        });

        // preload neighboring entries, forget the others
        for (i, p) in self.entries.iter().enumerate() {
            let uri = p.to_uri();
            match self.cursor.abs_diff(i) {
                1..=3 => {
                    let _ = Image::from_uri(uri)
                        .fit_to_exact_size(img_size)
                        .load_for_size(ui.ctx(), available);
                }
                4.. => ui.forget_image(&uri),
                _ => (),
            }
        }
    }

    fn draw_dialog(&mut self, ui: &mut Ui) {
        // window overlays, drawn on top
        match &mut self.dialog {
            Dialog::Filter(dialog) => {
                if dialog.draw(ui) {
                    let text = dialog.text.clone();
                    self.filter_update(text);
                }
            }
            Dialog::Delete(dialog) => dialog.draw(ui),
            Dialog::Rename(dialog) => {
                dialog.draw(ui);
            }
            _ => (),
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        CentralPanel::default().show(ui, |ui| {
            match self.mode {
                Mode::Dirs => self.draw_dirs(ui),
                Mode::Files => self.draw_files(ui),
            };
        });
        self.draw_dialog(ui);

        if let Some(toast) = self.toasts.first()
            && !toast.draw(ui)
        {
            self.toasts.remove(0);
        }
    }
}
