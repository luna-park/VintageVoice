#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32 as Color, RichText, vec2};
use retrovox::{RATE, Voice};
use rodio::{OutputStream, OutputStreamBuilder, Sink, buffer::SamplesBuffer};
use std::{
    path::Path,
    thread::JoinHandle,
    time::{Duration, Instant},
};

const INK: Color = Color::from_rgb(17, 21, 24);
const PAD: Color = Color::from_rgb(32, 39, 44);
const TEAL: Color = Color::from_rgb(96, 229, 199);
const GOLD: Color = Color::from_rgb(255, 176, 91);
const MUTED: Color = Color::from_rgb(163, 180, 189);
const PRESETS: [(&str, f32, f32, f32); 4] = [
    ("140 Гц", 140., 1., 1.),
    ("105 Гц", 105., 1., 1.),
    ("90 Гц", 90., 0.91, 0.88),
    ("75 Гц", 75., 0.84, 0.80),
];

fn export(path: &Path, pcm: &[i16]) -> Result<(), Box<dyn std::error::Error>> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    retrovox::write_wav(tmp.as_file_mut(), pcm)?;
    tmp.as_file().sync_all()?;
    // The native save dialog has confirmed the chosen path.
    tmp.persist(path)?;
    Ok(())
}

struct Playback {
    sink: Sink,
    _stream: OutputStream,
}
impl Playback {
    fn start(pcm: &[i16]) -> Result<Self, Box<dyn std::error::Error>> {
        let mut stream = OutputStreamBuilder::from_default_device()?.open_stream()?;
        stream.log_on_drop(false);
        let sink = Sink::connect_new(stream.mixer());
        #[cfg(test)]
        sink.set_volume(0.);
        let audio = pcm.iter().map(|&s| s as f32 / 32768.).collect::<Vec<_>>();
        sink.append(SamplesBuffer::new(1, RATE, audio));
        Ok(Self {
            sink,
            _stream: stream,
        })
    }
}

struct Studio {
    text: String,
    voice: Voice,
    pcm: Vec<i16>,
    peaks: Vec<f32>,
    due: Option<Instant>,
    worker: Option<JoinHandle<Result<Vec<i16>, String>>>,
    player: Option<Playback>,
    message: String,
    error: bool,
    #[cfg(test)]
    slider: Option<egui::Rect>,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            text: "Привет! Это мой голос. Ты меня слышишь?".into(),
            voice: Voice::default(),
            pcm: vec![],
            peaks: vec![],
            due: Some(Instant::now()),
            worker: None,
            player: None,
            message: String::new(),
            error: false,
            #[cfg(test)]
            slider: None,
        }
    }
}
impl Studio {
    fn invalidate(&mut self) {
        self.player = None;
        self.pcm.clear();
        self.peaks.clear();
        self.error = false;
        self.message.clear();
        self.due = Some(Instant::now() + Duration::from_millis(110));
    }
    fn tick(&mut self, ctx: &egui::Context) {
        if self.player.as_ref().is_some_and(|p| p.sink.empty()) {
            self.player = None;
        }
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            let result = self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Сбой синтеза".into()));
            // A newer edit supersedes any result still in flight.
            if self.due.is_none() {
                match result {
                    Ok(samples) => {
                        self.peaks = samples
                            .chunks(samples.len().div_ceil(480).max(1))
                            .map(|chunk| {
                                chunk.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) as f32
                                    / 32768.
                            })
                            .collect();
                        self.pcm = samples;
                    }
                    Err(e) => self.fail(e),
                }
            }
        }
        if self.worker.is_none() && self.due.is_some_and(|t| Instant::now() >= t) {
            self.due = None;
            let text = self.text.clone();
            let voice = self.voice;
            self.worker = Some(std::thread::spawn(move || voice.synthesize(&text)));
        }
        if self.player.is_some() || self.worker.is_some() || self.due.is_some() {
            ctx.request_repaint_after(Duration::from_millis(25));
        }
    }
    fn fail(&mut self, message: String) {
        self.error = true;
        self.message = message;
    }
    fn transport(&mut self) {
        if self.player.take().is_none() && !self.pcm.is_empty() {
            self.message.clear();
            self.error = false;
            match Playback::start(&self.pcm) {
                Ok(p) => self.player = Some(p),
                Err(e) => self.fail(e.to_string()),
            }
        }
    }
    #[cfg(test)]
    fn save(&mut self) {
        panic!("Unexpected native dialog")
    }

    #[cfg(not(test))]
    fn save(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Сохранить запись")
            .add_filter("WAV", &["wav"])
            .set_file_name(format!("RetroVox-{}.wav", self.voice.pitch))
            .save_file()
        {
            match export(&path, &self.pcm) {
                Ok(()) => {
                    self.error = false;
                    self.message = format!("Сохранено в {}", path.display());
                }
                Err(e) => self.fail(e.to_string()),
            }
        }
    }
    fn waveform(&self, ui: &mut egui::Ui) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 76.), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 8., Color::from_rgb(10, 15, 18));
        let r = r.shrink2(vec2(12., 6.));
        let progress = self.player.as_ref().map_or(0., |v| {
            v.sink.get_pos().as_secs_f32() * RATE as f32 / self.pcm.len() as f32
        });
        for i in 0..=16 {
            p.vline(
                r.left() + r.width() * i as f32 / 16.,
                r.y_range(),
                (1., PAD),
            );
        }
        p.hline(r.x_range(), r.center().y, (1., PAD));
        let bars = (r.width() / 3.) as usize;
        for i in 0..bars {
            let fraction = i as f32 / bars as f32;
            let x = r.left() + fraction * r.width();
            if let Some(peak) = self
                .peaks
                .get((fraction * self.peaks.len() as f32) as usize)
            {
                let h = (peak * r.height() * 0.5).max(0.65);
                p.vline(
                    x,
                    r.center().y - h..=r.center().y + h,
                    (2., if fraction < progress { GOLD } else { TEAL }),
                );
            }
        }
    }
    fn content(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        let shortcut = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(INK).inner_margin(22))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(8., 8.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    ui.label(
                        RichText::new("Retro")
                            .size(27.)
                            .strong()
                            .color(Color::WHITE),
                    );
                    ui.label(RichText::new("Vox").size(27.).strong().color(TEAL));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{:.0} Гц", self.voice.pitch))
                                .monospace()
                                .size(22.)
                                .color(GOLD),
                        );
                    });
                });
                let mut changed = false;
                egui::Frame::new()
                    .fill(PAD)
                    .corner_radius(8)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(68.).show(ui, |ui| {
                            changed |= ui
                                .add(
                                    egui::TextEdit::multiline(&mut self.text)
                                        .frame(egui::Frame::NONE)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(3)
                                        .font(egui::FontId::proportional(17.))
                                        .hint_text("Введите фразу на русском языке"),
                                )
                                .changed();
                        });
                    });
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [65., 30.],
                        egui::Label::new(RichText::new("Пресеты").color(MUTED)),
                    );
                    for (label, pitch, mouth, throat) in PRESETS {
                        let selected = (self.voice.pitch, self.voice.mouth, self.voice.throat)
                            == (pitch, mouth, throat);
                        if ui
                            .add_sized([85., 30.], egui::Button::new(label).selected(selected))
                            .clicked()
                        {
                            self.voice.pitch = pitch;
                            self.voice.mouth = mouth;
                            self.voice.throat = throat;
                            changed = true;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_sized([92., 30.], egui::Button::new("Сбросить"))
                            .clicked()
                        {
                            self.voice = Voice::default();
                            changed = true;
                        }
                    });
                });
                egui::Frame::new()
                    .fill(PAD)
                    .corner_radius(8)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.spacing_mut().slider_width = ui.available_width() - 204.;
                        for (label, value, range, digits, tip) in [
                            (
                                "Высота тона",
                                &mut self.voice.pitch,
                                70.0..=320.,
                                0,
                                "Основная частота голоса в герцах",
                            ),
                            (
                                "Темп",
                                &mut self.voice.speed,
                                0.5..=2.,
                                2,
                                "Скорость относительно исходной",
                            ),
                            (
                                "Верхние форманты",
                                &mut self.voice.mouth,
                                0.7..=1.4,
                                2,
                                "Mouth. Меняет яркость гласных",
                            ),
                            (
                                "Нижняя форманта",
                                &mut self.voice.throat,
                                0.7..=1.4,
                                2,
                                "Throat. Меняет первую резонансную частоту",
                            ),
                        ] {
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    vec2(148., 24.),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(148.);
                                        ui.label(RichText::new(label).color(Color::WHITE))
                                            .on_hover_text(tip);
                                    },
                                );
                                let response = ui.add(
                                    egui::Slider::new(value, range)
                                        .trailing_fill(true)
                                        .fixed_decimals(digits)
                                        .step_by(if digits == 0 { 1. } else { 0.01 }),
                                );
                                changed |= response.changed();
                                #[cfg(test)]
                                if digits == 0 {
                                    self.slider = Some(response.rect);
                                }
                            });
                        }
                        changed |= ui
                            .checkbox(&mut self.voice.sing, "Монотонный голос")
                            .on_hover_text(
                                "Отключить изменения высоты тона и вопросительную интонацию",
                            )
                            .changed();
                    });
                if changed {
                    self.invalidate();
                    ctx.request_repaint();
                }
                self.waveform(ui);
                let ready = !self.pcm.is_empty();
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 36.;
                    let label = if self.player.is_some() {
                        "Стоп"
                    } else {
                        "Прослушать"
                    };
                    let play = ui
                        .add_enabled(
                            ready,
                            egui::Button::new(RichText::new(label).strong().color(INK))
                                .fill(TEAL)
                                .min_size(vec2(145., 36.)),
                        )
                        .on_hover_text("Ctrl+Enter");
                    if play.clicked() || (shortcut && ready) {
                        self.transport();
                        ctx.request_repaint();
                    }
                    if ui
                        .add_enabled(ready, egui::Button::new("Сохранить WAV"))
                        .clicked()
                    {
                        self.save();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let status = if ready {
                            format!("{:.2} с   /   24 кГц", self.pcm.len() as f32 / RATE as f32)
                        } else if self.error {
                            String::new()
                        } else {
                            "Синтез…".into()
                        };
                        ui.label(RichText::new(status).monospace().color(MUTED));
                    });
                });
                let message = if self.message.is_empty() {
                    "Ctrl+Enter для прослушивания и остановки"
                } else {
                    &self.message
                };
                egui::ScrollArea::vertical()
                    .id_salt("status")
                    .max_height(48.)
                    .show(ui, |ui| {
                        ui.label(RichText::new(message).color(if self.error {
                            Color::LIGHT_RED
                        } else {
                            MUTED
                        }));
                    });
            });
    }
}
impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.content(ui);
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([680., 552.])
            .with_min_inner_size([610., 552.]),
        ..Default::default()
    };
    eframe::run_native(
        "RetroVox",
        options,
        Box::new(|cc| {
            let mut v = egui::Visuals::dark();
            v.selection.bg_fill = Color::from_rgb(24, 92, 84);
            v.selection.stroke.color = TEAL;
            v.widgets.inactive.fg_stroke.color = Color::WHITE;
            v.widgets.inactive.weak_bg_fill = Color::from_rgb(49, 60, 67);
            v.widgets.active.fg_stroke.color = TEAL;
            cc.egui_ctx.set_visuals(v);
            Ok(Box::new(Studio::default()))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Pos2};
    fn frame(s: &mut Studio, ctx: &Context, events: Vec<Event>) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(610., 552.))),
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| s.content(ui))
    }
    fn click(s: &mut Studio, ctx: &Context, pos: Pos2) {
        assert!(pos.x < 610. && pos.y < 552.);
        for pressed in [true, false] {
            frame(
                s,
                ctx,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    }
    fn press(s: &mut Studio, ctx: &Context, label: &str) {
        let output = frame(s, ctx, vec![]);
        let pos = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"));
        click(s, ctx, pos);
    }
    fn settle(s: &mut Studio, ctx: &Context) {
        let start = Instant::now();
        while s.worker.is_some() || s.due.is_some() {
            s.tick(ctx);
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn presets_controls_and_wav() {
        let ctx = Context::default();
        let mut s = Studio::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("голос.wav");
        frame(&mut s, &ctx, vec![]);
        for (label, pitch, mouth, throat) in PRESETS {
            press(&mut s, &ctx, label);
            settle(&mut s, &ctx);
            assert_eq!(
                (s.voice.pitch, s.voice.mouth, s.voice.throat),
                (pitch, mouth, throat)
            );
            assert!(!s.pcm.is_empty());
            export(&path, &s.pcm).unwrap();
            let samples = hound::WavReader::open(&path)
                .unwrap()
                .into_samples::<i16>()
                .collect::<Result<Vec<_>, _>>()
                .unwrap();
            assert!(samples == s.pcm);
        }
        let pos = s.slider.unwrap().center();
        click(&mut s, &ctx, pos);
        assert!(s.voice.pitch > 150.);
        press(&mut s, &ctx, "Монотонный голос");
        assert!(s.voice.sing);
        press(&mut s, &ctx, "Сбросить");
        assert!(!s.voice.sing);
        assert_eq!(s.voice.pitch, 140.);
        s.text = "123".into();
        s.invalidate();
        settle(&mut s, &ctx);
        assert!(s.error && s.pcm.is_empty());
    }
    #[test]
    #[ignore = "needs a Windows playback device"]
    fn playback_and_stop() {
        let ctx = Context::default();
        let mut s = Studio::default();
        settle(&mut s, &ctx);
        frame(&mut s, &ctx, vec![]);
        press(&mut s, &ctx, "Прослушать");
        assert!(s.player.is_some(), "{}", s.message);
        std::thread::sleep(Duration::from_millis(180));
        assert!(s.player.as_ref().unwrap().sink.get_pos() > Duration::ZERO);
        press(&mut s, &ctx, "Стоп");
        assert!(s.player.is_none());
    }
}
