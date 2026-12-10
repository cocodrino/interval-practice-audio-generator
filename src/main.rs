use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use eframe::egui;

use intervalos::{Direction, Instrument, Interval, Language, Settings, Text, generate_mp3, text};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([640.0, 760.0])
            .with_min_inner_size([520.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Intervalos",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            cc.egui_ctx.all_styles_mut(|style| {
                style.spacing.item_spacing = egui::vec2(10.0, 8.0);
            });
            Ok(Box::new(IntervalosApp::new()))
        }),
    )
}

struct IntervalosApp {
    settings: Settings,
    busy: bool,
    last_error: Option<String>,
    last_path: Option<PathBuf>,
    job: Option<Receiver<Result<PathBuf, String>>>,
    playback: Option<Child>,
}

impl IntervalosApp {
    fn new() -> Self {
        Self {
            settings: Settings::load_or_default(),
            busy: false,
            last_error: None,
            last_path: None,
            job: None,
            playback: None,
        }
    }

    fn stop_playback(&mut self) {
        if let Some(child) = self.playback.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.playback = None;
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

        let before = self.settings.clone();
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading(text(language, Text::Title));
                ui.group(|ui| {
                    ui.columns(2, |columns| {
                        for (index, interval) in Interval::ALL.into_iter().enumerate() {
                            columns[index % 2].checkbox(
                                &mut self.settings.selected[index],
                                interval.name(language),
                            );
                        }
                    });
                });
                if !self.settings.any_selected() {
                    ui.label(text(language, Text::PickOne));
                }

                labeled_combo(
                    ui,
                    "direction",
                    text(language, Text::Direction),
                    &mut self.settings.direction,
                    &Direction::ALL,
                    |direction| direction.label(language),
                );
                ui.horizontal(|ui| {
                    ui.label(text(language, Text::VoiceOrder));
                    ui.radio_value(
                        &mut self.settings.voice_first,
                        true,
                        text(language, Text::VoiceFirst),
                    );
                    ui.radio_value(
                        &mut self.settings.voice_first,
                        false,
                        text(language, Text::VoiceAfter),
                    );
                });
                labeled_combo(
                    ui,
                    "language",
                    text(language, Text::Language),
                    &mut self.settings.language,
                    &Language::ALL,
                    |item| item.label(),
                );
                labeled_combo(
                    ui,
                    "instrument",
                    text(language, Text::Instrument),
                    &mut self.settings.instrument,
                    &Instrument::ALL,
                    |instrument| instrument.label(language),
                );

                slider_secs(
                    ui,
                    &mut self.settings.gap_voice_secs,
                    text(language, Text::GapVoice),
                );
                slider_secs(
                    ui,
                    &mut self.settings.gap_between_secs,
                    text(language, Text::GapBetween),
                );
                ui.add(
                    egui::Slider::new(&mut self.settings.passes_per_block, 1..=10)
                        .text(text(language, Text::Passes)),
                );
                ui.add(
                    egui::Slider::new(&mut self.settings.note_tenths, 3..=10)
                        .text(text(language, Text::NoteDuration))
                        .custom_formatter(|value, _| format!("{:.1} s", value / 10.0))
                        .custom_parser(|typed| {
                            typed
                                .trim()
                                .trim_end_matches(['s', 'S'])
                                .trim()
                                .parse::<f64>()
                                .ok()
                                .map(|secs| secs * 10.0)
                        }),
                );

                ui.add_space(6.0);
                let label = if self.busy {
                    text(language, Text::Generating)
                } else {
                    text(language, Text::Generate)
                };
                let can_generate = self.settings.any_selected() && !self.busy;
                if ui
                    .add_enabled(
                        can_generate,
                        egui::Button::new(label).min_size(egui::vec2(ui.available_width(), 36.0)),
                    )
                    .clicked()
                {
                    self.generate();
                }
                if self.playback.is_some()
                    && ui
                        .add_sized(
                            [ui.available_width(), 32.0],
                            egui::Button::new(text(language, Text::Stop)),
                        )
                        .clicked()
                {
                    self.stop_playback();
                }

                if let Some(err) = &self.last_error {
                    ui.colored_label(egui::Color32::from_rgb(170, 40, 40), err);
                } else if self.busy {
                    ui.label(text(language, Text::Generating));
                } else if let Some(path) = &self.last_path {
                    let verb = if self.playback.is_some() {
                        text(language, Text::Playing)
                    } else {
                        text(language, Text::Saved)
                    };
                    ui.label(format!("{verb} {}", path.display()));
                }
            });
        });

        if self.settings != before {
            if let Err(err) = self.settings.save() {
                self.last_error = Some(err);
            }
        }
    }
}

fn labeled_combo<T>(
    ui: &mut egui::Ui,
    id: &str,
    caption: &str,
    value: &mut T,
    options: &[T],
    label: impl Fn(T) -> &'static str,
) where
    T: PartialEq + Copy,
{
    ui.horizontal(|ui| {
        ui.label(caption);
        egui::ComboBox::from_id_salt(id)
            .selected_text(label(*value))
            .show_ui(ui, |ui| {
                for option in options {
                    ui.selectable_value(value, *option, label(*option));
                }
            });
    });
}

fn slider_secs(ui: &mut egui::Ui, value: &mut u8, label: &str) {
    ui.add(egui::Slider::new(value, 1..=10).text(label).suffix(" s"));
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
