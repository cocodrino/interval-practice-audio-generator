use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use eframe::egui::{self, Color32, CornerRadius, Stroke};

use intervalos::{
    Direction, Instrument, Interval, Language, Settings, Text, ThemeChoice, generate_mp3, songs,
    text, write_preview,
};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 760.0])
            .with_min_inner_size([900.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Intervalos",
        options,
        Box::new(|_cc| Ok(Box::new(IntervalosApp::new()))),
    )
}

struct IntervalosApp {
    settings: Settings,
    busy: bool,
    last_error: Option<String>,
    last_path: Option<PathBuf>,
    preview_name: Option<String>,
    job: Option<Receiver<Result<PathBuf, String>>>,
    playback: Option<Child>,
    fitted: bool,
}

struct Palette {
    paper: Color32,
    ink: Color32,
    mute: Color32,
    line: Color32,
    stroke: Color32,
    surface: Color32,
    danger: Color32,
}

impl Palette {
    fn new(theme: ThemeChoice) -> Self {
        match theme {
            ThemeChoice::Dark => Self {
                paper: Color32::BLACK,
                ink: Color32::WHITE,
                mute: Color32::from_rgb(138, 138, 138),
                line: Color32::from_rgb(46, 46, 46),
                stroke: Color32::from_rgb(92, 92, 92),
                surface: Color32::from_rgb(16, 16, 16),
                danger: Color32::from_rgb(255, 90, 82),
            },
            ThemeChoice::Light => Self {
                paper: Color32::from_rgb(242, 242, 240),
                ink: Color32::BLACK,
                mute: Color32::from_rgb(110, 110, 108),
                line: Color32::from_rgb(196, 196, 192),
                stroke: Color32::from_rgb(150, 150, 146),
                surface: Color32::WHITE,
                danger: Color32::from_rgb(176, 24, 24),
            },
        }
    }
}

impl IntervalosApp {
    fn new() -> Self {
        Self {
            settings: Settings::load_or_default(),
            busy: false,
            last_error: None,
            last_path: None,
            preview_name: None,
            job: None,
            playback: None,
            fitted: false,
        }
    }

    fn stop_playback(&mut self) {
        if let Some(child) = self.playback.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.playback = None;
        self.preview_name = None;
    }

    fn preview(&mut self, interval: Interval, choice: u8) {
        if self.busy {
            return;
        }
        self.stop_playback();
        let language = self.settings.language;
        let name = songs(interval)
            .get(usize::from(choice))
            .map(|song| song.name(language))
            .unwrap_or("")
            .to_string();
        let path = std::env::temp_dir().join(format!(
            "intervalos-preview-{}-{}.wav",
            interval as u8, choice
        ));
        match write_preview(interval, choice, self.settings.instrument, &path) {
            Ok(()) => match Command::new("/usr/bin/afplay").arg(&path).spawn() {
                Ok(child) => {
                    self.playback = Some(child);
                    self.preview_name = Some(name);
                    self.last_error = None;
                }
                Err(err) => self.last_error = Some(err.to_string()),
            },
            Err(err) => self.last_error = Some(err),
        }
    }

    fn poll(&mut self) {
        let finished = self.job.as_ref().and_then(|job| job.try_recv().ok());
        if finished.is_some() {
            self.job = None;
            self.busy = false;
        }
        if let Some(result) = finished {
            match result {
                Ok(path) => {
                    self.stop_playback();
                    match Command::new("/usr/bin/afplay").arg(&path).spawn() {
                        Ok(child) => self.playback = Some(child),
                        Err(err) => self.last_error = Some(err.to_string()),
                    }
                    self.last_path = Some(path);
                }
                Err(err) => self.last_error = Some(err),
            }
        }
        if let Some(child) = self.playback.as_mut() {
            if matches!(child.try_wait(), Ok(Some(_))) {
                self.playback = None;
            }
        }
    }

    fn generate(&mut self) {
        if self.busy || !self.settings.any_selected() {
            return;
        }
        let language = self.settings.language;
        let Some(path) = rfd::FileDialog::new()
            .set_title(text(language, Text::SaveTitle))
            .set_file_name("intervalos.mp3")
            .add_filter("MP3", &["mp3"])
            .save_file()
        else {
            return;
        };
        let path = mp3_path(path);
        let settings = self.settings.clone();
        let (tx, rx) = mpsc::channel();
        self.busy = true;
        self.last_error = None;
        self.job = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(generate_mp3(&settings, &path).map(|()| path));
        });
    }
}

impl Drop for IntervalosApp {
    fn drop(&mut self) {
        self.stop_playback();
    }
}

impl eframe::App for IntervalosApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll();
        if self.busy || self.playback.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let language = self.settings.language;
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(
            text(language, Text::Title).into(),
        ));
        if !self.fitted {
            self.fitted = true;
            if ui.available_width() < 1000.0 {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1080.0, 760.0)));
            }
        }
        apply_theme(&ctx, self.settings.theme);
        let palette = Palette::new(self.settings.theme);

        let before = self.settings.clone();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(palette.paper)
                    .inner_margin(egui::Margin::symmetric(32, 24)),
            )
            .show(ui, |ui| {
                self.header(ui, &palette);
                ui.add_space(16.0);
                rule(ui, palette.line);
                ui.add_space(18.0);
                self.columns(ui, &palette);
            });

        if self.settings != before {
            if let Err(err) = self.settings.save() {
                self.last_error = Some(err);
            }
        }
    }
}

impl IntervalosApp {
    fn header(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let language = self.settings.language;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            dot_mark(ui, palette.ink);
            ui.label(
                egui::RichText::new(text(language, Text::Title).to_uppercase())
                    .size(22.0)
                    .extra_letter_spacing(2.2)
                    .color(palette.ink),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if chip(
                    ui,
                    text(language, Text::Dark),
                    self.settings.theme == ThemeChoice::Dark,
                    palette,
                )
                .clicked()
                {
                    self.settings.theme = ThemeChoice::Dark;
                }
                if chip(
                    ui,
                    text(language, Text::Light),
                    self.settings.theme == ThemeChoice::Light,
                    palette,
                )
                .clicked()
                {
                    self.settings.theme = ThemeChoice::Light;
                }
            });
        });
    }

    fn columns(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let height = ui.available_height();
        let gap = 28.0;
        let right_w = 312.0;
        let left_w = (ui.available_width() - right_w - gap).max(220.0);
        let top = ui.cursor().min.y;
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| self.intervals(ui, palette),
            );
            let x = ui.cursor().min.x + gap * 0.5;
            ui.painter().line_segment(
                [egui::pos2(x, top + 2.0), egui::pos2(x, top + height - 2.0)],
                Stroke::new(1.0, palette.line),
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| self.session(ui, palette),
            );
        });
    }

    fn intervals(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let language = self.settings.language;
        let chosen = self.settings.selected.iter().filter(|on| **on).count();
        let caption = if chosen == 0 {
            text(language, Text::PickOne).to_string()
        } else {
            selected_caption(language, chosen)
        };
        let caption_color = if chosen == 0 {
            palette.danger
        } else {
            palette.mute
        };
        ui.label(egui::RichText::new(caption).size(13.0).color(caption_color));
        ui.add_space(14.0);
        egui::ScrollArea::vertical()
            .id_salt("intervals")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, interval) in Interval::ALL.into_iter().enumerate() {
                    if index > 0 {
                        ui.add_space(12.0);
                        rule(ui, palette.line);
                        ui.add_space(12.0);
                    }
                    self.interval_row(ui, palette, index, interval);
                }
            });
    }

    fn interval_row(
        &mut self,
        ui: &mut egui::Ui,
        palette: &Palette,
        index: usize,
        interval: Interval,
    ) {
        let language = self.settings.language;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.label(
                egui::RichText::new(format!("{index:02}"))
                    .monospace()
                    .size(12.0)
                    .color(palette.mute),
            );
            let name = ui.add(
                egui::Label::new(
                    egui::RichText::new(interval.name(language))
                        .size(16.0)
                        .color(palette.ink),
                )
                .sense(egui::Sense::click()),
            );
            if name.clicked() {
                self.settings.selected[index] = !self.settings.selected[index];
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if mark_box(ui, self.settings.selected[index], palette).clicked() {
                    self.settings.selected[index] = !self.settings.selected[index];
                }
            });
        });
        ui.add_space(8.0);
        let width = ui.available_width();
        ui.horizontal(|ui| {
            ui.add_space(32.0);
            ui.vertical(|ui| {
                ui.set_max_width((width - 32.0).max(40.0));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for (choice, song) in songs(interval).iter().enumerate() {
                        let on = self.settings.song_choice[index] == choice as u8;
                        let label = format!("{}-{}", choice + 1, song.name(language));
                        if chip(ui, &label, on, palette).clicked() {
                            self.settings.song_choice[index] = choice as u8;
                            self.preview(interval, choice as u8);
                        }
                    }
                });
            });
        });
    }

    fn session(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let language = self.settings.language;
        let playing = self.playback.is_some();
        let footer = if playing { 156.0 } else { 108.0 };
        let body_h = (ui.available_height() - footer).max(80.0);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), body_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("session")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.session_controls(ui, palette));
            },
        );
        ui.add_space(12.0);
        self.actions(ui, palette, language);
    }

    fn session_controls(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let language = self.settings.language;
        section_head(ui, text(language, Text::Session), palette);
        field_combo(
            ui,
            "direction",
            text(language, Text::Direction),
            &mut self.settings.direction,
            &Direction::ALL,
            |direction| direction.label(language),
            palette,
        );
        field_combo(
            ui,
            "language",
            text(language, Text::Language),
            &mut self.settings.language,
            &Language::ALL,
            |item| item.label(),
            palette,
        );
        field_combo(
            ui,
            "instrument",
            text(language, Text::Instrument),
            &mut self.settings.instrument,
            &Instrument::ALL,
            |instrument| instrument.label(language),
            palette,
        );
        ui.label(
            egui::RichText::new(text(language, Text::VoiceOrder))
                .size(12.0)
                .extra_letter_spacing(0.4)
                .color(palette.mute),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let width = (ui.available_width() - 8.0) / 2.0;
            if block(
                ui,
                width,
                34.0,
                text(language, Text::VoiceFirst),
                self.settings.voice_first,
                palette,
            )
            .clicked()
            {
                self.settings.voice_first = true;
            }
            if block(
                ui,
                width,
                34.0,
                text(language, Text::VoiceAfter),
                !self.settings.voice_first,
                palette,
            )
            .clicked()
            {
                self.settings.voice_first = false;
            }
        });

        ui.add_space(22.0);
        section_head(ui, text(language, Text::Timing), palette);
        let caption = format!("{} s", self.settings.gap_voice_secs);
        metric(
            ui,
            text(language, Text::GapVoice),
            &caption,
            palette,
            &mut self.settings.gap_voice_secs,
            1..=10,
        );
        let caption = format!("{} s", self.settings.gap_between_secs);
        metric(
            ui,
            text(language, Text::GapBetween),
            &caption,
            palette,
            &mut self.settings.gap_between_secs,
            1..=10,
        );
        let caption = format!("{} s", self.settings.gap_song_secs);
        metric(
            ui,
            text(language, Text::GapSong),
            &caption,
            palette,
            &mut self.settings.gap_song_secs,
            0..=10,
        );
        let caption = self.settings.passes_per_block.to_string();
        metric(
            ui,
            text(language, Text::Passes),
            &caption,
            palette,
            &mut self.settings.passes_per_block,
            1..=10,
        );
        let caption = format!("{:.1} s", f32::from(self.settings.note_tenths) / 10.0);
        metric(
            ui,
            text(language, Text::NoteDuration),
            &caption,
            palette,
            &mut self.settings.note_tenths,
            3..=10,
        );
    }

    fn actions(&mut self, ui: &mut egui::Ui, palette: &Palette, language: Language) {
        let label = if self.busy {
            text(language, Text::Generating)
        } else {
            text(language, Text::Generate)
        };
        let can_generate = self.settings.any_selected() && !self.busy;
        if fill_button(ui, label, can_generate, palette).clicked() && can_generate {
            self.generate();
        }
        if self.playback.is_some() {
            ui.add_space(8.0);
            if block(
                ui,
                ui.available_width(),
                36.0,
                text(language, Text::Stop),
                false,
                palette,
            )
            .clicked()
            {
                self.stop_playback();
            }
        }
        ui.add_space(10.0);
        self.status(ui, palette, language);
    }

    fn status(&self, ui: &mut egui::Ui, palette: &Palette, language: Language) {
        let (message, color) = if let Some(err) = &self.last_error {
            (err.clone(), palette.danger)
        } else if self.busy {
            (text(language, Text::Generating).to_string(), palette.mute)
        } else if self.playback.is_some() {
            let detail = self
                .preview_name
                .clone()
                .or_else(|| {
                    self.last_path
                        .as_ref()
                        .map(|path| path.display().to_string())
                })
                .unwrap_or_default();
            (
                format!("{} {detail}", text(language, Text::Playing)),
                palette.mute,
            )
        } else if let Some(path) = &self.last_path {
            (
                format!("{} {}", text(language, Text::Saved), path.display()),
                palette.mute,
            )
        } else {
            return;
        };
        ui.add(egui::Label::new(egui::RichText::new(message).size(12.0).color(color)).wrap());
    }
}

fn apply_theme(ctx: &egui::Context, theme: ThemeChoice) {
    let dark = theme == ThemeChoice::Dark;
    ctx.set_visuals_of(egui::Theme::Light, nothing_visuals(false));
    ctx.set_visuals_of(egui::Theme::Dark, nothing_visuals(true));
    ctx.set_theme(if dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.style_mut_of(theme, |style| {
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(12.0, 8.0);
            style.spacing.slider_rail_height = 2.0;
            style.spacing.interact_size.y = 18.0;
            style.spacing.window_margin = egui::Margin::same(0);
            style.spacing.menu_margin = egui::Margin::same(8);
        });
    }
}

fn nothing_visuals(dark: bool) -> egui::Visuals {
    let palette = Palette::new(if dark {
        ThemeChoice::Dark
    } else {
        ThemeChoice::Light
    });
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.dark_mode = dark;
    visuals.panel_fill = palette.paper;
    visuals.window_fill = palette.surface;
    visuals.extreme_bg_color = palette.surface;
    visuals.faint_bg_color = palette.paper;
    visuals.window_stroke = Stroke::new(1.0, palette.line);
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.popup_shadow = egui::Shadow::NONE;
    visuals.window_corner_radius = CornerRadius::same(2);
    visuals.menu_corner_radius = CornerRadius::same(2);
    visuals.hyperlink_color = palette.ink;
    visuals.selection.bg_fill = palette.ink;
    visuals.selection.stroke = Stroke::new(1.0, palette.paper);
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.45 };
    visuals.warn_fg_color = palette.danger;
    visuals.error_fg_color = palette.danger;
    visuals.window_highlight_topmost = false;

    let radius = CornerRadius::same(2);
    let stroke = Stroke::new(1.0, palette.stroke);
    let ink = Stroke::new(1.0, palette.ink);
    visuals.widgets.noninteractive.bg_fill = palette.paper;
    visuals.widgets.noninteractive.weak_bg_fill = palette.paper;
    visuals.widgets.noninteractive.bg_stroke = stroke;
    visuals.widgets.noninteractive.fg_stroke = ink;
    visuals.widgets.noninteractive.corner_radius = radius;
    visuals.widgets.inactive.bg_fill = palette.stroke;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = stroke;
    visuals.widgets.inactive.fg_stroke = ink;
    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.hovered.bg_fill = palette.stroke;
    visuals.widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.hovered.bg_stroke = ink;
    visuals.widgets.hovered.fg_stroke = ink;
    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.active.bg_fill = palette.ink;
    visuals.widgets.active.weak_bg_fill = palette.ink;
    visuals.widgets.active.bg_stroke = ink;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.paper);
    visuals.widgets.active.corner_radius = radius;
    visuals.widgets.open.bg_fill = palette.surface;
    visuals.widgets.open.weak_bg_fill = palette.surface;
    visuals.widgets.open.bg_stroke = ink;
    visuals.widgets.open.fg_stroke = ink;
    visuals.widgets.open.corner_radius = radius;
    visuals
}

fn section_head(ui: &mut egui::Ui, title: &str, palette: &Palette) {
    ui.label(
        egui::RichText::new(title.to_uppercase())
            .size(11.0)
            .extra_letter_spacing(1.6)
            .color(palette.mute),
    );
    ui.add_space(6.0);
    rule(ui, palette.line);
    ui.add_space(12.0);
}

fn rule(ui: &mut egui::Ui, color: Color32) {
    let rect = ui.available_rect_before_wrap();
    let y = ui.cursor().min.y;
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0, color),
    );
    ui.add_space(1.0);
}

fn dot_mark(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
    let dot = 2.0;
    let gap = 2.0;
    let cells = 3.0;
    let span = cells * dot + (cells - 1.0) * gap;
    let origin = rect.center() - egui::vec2(span, span) * 0.5;
    for row in 0..3 {
        for col in 0..3 {
            let pos = origin + egui::vec2(col as f32 * (dot + gap), row as f32 * (dot + gap));
            ui.painter().rect_filled(
                egui::Rect::from_min_size(pos, egui::vec2(dot, dot)),
                CornerRadius::ZERO,
                color,
            );
        }
    }
}

fn chip(ui: &mut egui::Ui, label: &str, on: bool, palette: &Palette) -> egui::Response {
    let color = if on { palette.paper } else { palette.ink };
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), egui::FontId::proportional(13.0), color);
    let pad = egui::vec2(12.0, 7.0);
    let (rect, response) = ui.allocate_exact_size(galley.size() + pad * 2.0, egui::Sense::click());
    paint_choice(ui, rect, on, response.hovered(), palette);
    ui.painter().galley(rect.min + pad, galley, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn block(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    label: &str,
    on: bool,
    palette: &Palette,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    paint_choice(ui, rect, on, response.hovered(), palette);
    let color = if on { palette.paper } else { palette.ink };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(13.0),
        color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn fill_button(ui: &mut egui::Ui, label: &str, enabled: bool, palette: &Palette) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 44.0), egui::Sense::click());
    let fill = if enabled { palette.ink } else { palette.line };
    let color = if enabled { palette.paper } else { palette.mute };
    ui.painter().rect_filled(rect, CornerRadius::same(2), fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label.to_uppercase(),
        egui::FontId::proportional(13.0),
        color,
    );
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

fn paint_choice(ui: &egui::Ui, rect: egui::Rect, on: bool, hovered: bool, palette: &Palette) {
    if on {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(2), palette.ink);
    } else {
        let color = if hovered { palette.ink } else { palette.stroke };
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(2),
            Stroke::new(1.0, color),
            egui::StrokeKind::Inside,
        );
    }
}

fn mark_box(ui: &mut egui::Ui, on: bool, palette: &Palette) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
    paint_choice(ui, rect, on, response.hovered(), palette);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn metric_row(ui: &mut egui::Ui, label: &str, value: &str, palette: &Palette) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(13.0).color(palette.mute));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(value)
                    .monospace()
                    .size(13.0)
                    .color(palette.ink),
            );
        });
    });
}

fn field_combo<T>(
    ui: &mut egui::Ui,
    id: &str,
    caption: &str,
    value: &mut T,
    options: &[T],
    label: impl Fn(T) -> &'static str,
    palette: &Palette,
) where
    T: PartialEq + Copy,
{
    ui.label(
        egui::RichText::new(caption)
            .size(12.0)
            .extra_letter_spacing(0.4)
            .color(palette.mute),
    );
    ui.add_space(4.0);
    egui::ComboBox::from_id_salt(id)
        .selected_text(label(*value))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for option in options {
                ui.selectable_value(value, *option, label(*option));
            }
        });
    ui.add_space(12.0);
}

fn metric(
    ui: &mut egui::Ui,
    label: &str,
    caption: &str,
    palette: &Palette,
    value: &mut u8,
    range: std::ops::RangeInclusive<u8>,
) {
    metric_row(ui, label, caption, palette);
    ui.spacing_mut().slider_width = ui.available_width();
    ui.add(
        egui::Slider::new(value, range)
            .show_value(false)
            .trailing_fill(true),
    );
    ui.add_space(12.0);
}

fn selected_caption(language: Language, count: usize) -> String {
    match (language, count) {
        (Language::Spanish, 1) => "1 seleccionado".into(),
        (Language::Spanish, count) => format!("{count} seleccionados"),
        (Language::English, count) => format!("{count} selected"),
    }
}

fn mp3_path(mut path: PathBuf) -> PathBuf {
    let is_mp3 = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp3"));
    if !is_mp3 {
        path.set_extension("mp3");
    }
    path
}
