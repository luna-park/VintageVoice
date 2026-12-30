#![windows_subsystem = "windows"]
use eframe::egui::{self, Color32 as Color, RichText, vec2};
use rodio::{OutputStream, OutputStreamBuilder, Sink, buffer::SamplesBuffer};
use std::{
    path::Path,
    thread::JoinHandle,
    time::{Duration, Instant},
};
use vintagevoice::{RATE, Voice};

mod studio82;
use studio82::{AMBER, CASE, ERROR, GLASS, GRID, INK, MUTED, PANEL};
mod presets;
use presets::Presets;

fn export(path: &Path, pcm: &[i16]) -> Result<(), Box<dyn std::error::Error>> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    vintagevoice::write_wav(tmp.as_file_mut(), pcm)?;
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

const TYPING_DELAY: Duration = Duration::from_secs(2);
const VOICE_DELAY: Duration = Duration::from_millis(110);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Playback,
    Save,
}

struct Studio {
    presets: Presets,
    text: String,
    voice: Voice,
    pcm: Vec<i16>,
    // The preview stays visible during edits. Only pcm may be played or saved.
    peaks: Vec<f32>,
    preview_len: usize,
    requested: Option<Action>,
    due: Option<Instant>,
    worker: Option<JoinHandle<Result<vintagevoice::Speech, String>>>,
    player: Option<Playback>,
    warning: Option<String>,
    message: String,
    error: bool,
    #[cfg(test)]
    slider: Option<egui::Rect>,
    #[cfg(test)]
    save_to: Option<std::path::PathBuf>,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            presets: Presets::default(),
            text: "Привет! Это мой голос. Ты меня слышишь?".into(),
            voice: Voice::default(),
            pcm: vec![],
            peaks: vec![],
            preview_len: 0,
            requested: None,
            due: Some(Instant::now()),
            worker: None,
            player: None,
            warning: None,
            message: String::new(),
            error: false,
            #[cfg(test)]
            slider: None,
            #[cfg(test)]
            save_to: None,
        }
    }
}
impl Studio {
    fn portable(dir: &Path) -> Self {
        let mut studio = Self {
            presets: Presets::open(dir),
            ..Self::default()
        };
        studio.presets.restore(&mut studio.voice);
        studio
    }
    fn invalidate(&mut self, delay: Duration) {
        self.player = None;
        self.pcm.clear();
        self.warning = None;
        self.requested = None;
        if self.text.trim().is_empty() {
            self.clear_preview();
        }
        self.error = false;
        self.message.clear();
        self.due = Some(Instant::now() + delay);
    }
    fn clear_preview(&mut self) {
        self.peaks.clear();
        self.preview_len = 0;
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
                    Ok(speech) => {
                        self.warning = speech.warning;
                        let samples = speech.pcm;
                        self.peaks = samples
                            .chunks(samples.len().div_ceil(480).max(1))
                            .map(|chunk| {
                                chunk.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) as f32
                                    / 32768.
                            })
                            .collect();
                        self.preview_len = samples.len();
                        self.pcm = samples;
                    }
                    Err(e) => {
                        self.clear_preview();
                        self.requested = None;
                        self.fail(e);
                    }
                }
            }
        }
        if self.worker.is_none() && self.due.is_some_and(|t| Instant::now() >= t) {
            self.due = None;
            let text = self.text.clone();
            let voice = self.voice;
            self.worker = Some(std::thread::spawn(move || {
                voice.synthesize_with_report(&text)
            }));
        }
        if self.player.is_some() || self.worker.is_some() {
            ctx.request_repaint_after(Duration::from_millis(25));
        } else if let Some(due) = self.due {
            ctx.request_repaint_after(due.saturating_duration_since(Instant::now()));
        }
    }
    fn fail(&mut self, message: String) {
        self.error = true;
        self.message = message;
    }
    fn request(&mut self, action: Action) {
        self.requested = Some(action);
        // A click ends the typing delay, but never bypasses synthesis.
        if self.due.is_some() {
            self.due = Some(Instant::now());
        }
    }

    fn perform_requested(&mut self) {
        match self.requested.take() {
            Some(Action::Playback) => self.transport(),
            Some(Action::Save) => self.save(),
            None => (),
        }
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
        let path = self.save_to.take().expect("Unexpected native dialog");
        export(&path, &self.pcm).unwrap();
    }

    #[cfg(not(test))]
    fn save(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Сохранить запись")
            .add_filter("WAV", &["wav"])
            .set_file_name(format!("VintageVoice-{}.wav", self.voice.pitch))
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
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.), egui::Sense::hover());
        let p = ui.painter();

        let progress = self.player.as_ref().map_or(0., |v| {
            v.sink.get_pos().as_secs_f32() * RATE as f32 / self.pcm.len() as f32
        });
        for i in 0..=22 {
            p.vline(
                r.left() + r.width() * i as f32 / 22.,
                r.y_range(),
                (1., GRID),
            );
        }
        for i in 0..=4 {
            p.hline(
                r.x_range(),
                egui::lerp(r.top()..=r.bottom(), i as f32 / 4.),
                (1., GRID),
            );
        }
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
                    (
                        2.,
                        if fraction < progress {
                            studio82::ORANGE
                        } else {
                            AMBER
                        },
                    ),
                );
            }
        }
    }
    fn content(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        let shortcut = !self.presets.editing()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(CASE).inner_margin(26))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(8., 11.);
                studio82::header(ui, self.voice.pitch);
                let mut changed = false;
                egui::Frame::new()
                    .fill(GLASS)
                    .stroke((2., Color::from_gray(15)))
                    .corner_radius(6)
                    .inner_margin(14)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 6.;
                        ui.visuals_mut().override_text_color = Some(AMBER);
                        ui.visuals_mut().selection.bg_fill = Color::from_rgb(105, 60, 24);
                        ui.visuals_mut().selection.stroke.color = AMBER;
                        ui.visuals_mut().text_cursor.stroke.color = AMBER;
                        egui::ScrollArea::vertical().max_height(45.).show(ui, |ui| {
                            changed |= ui
                                .add(
                                    egui::TextEdit::multiline(&mut self.text)
                                        .frame(egui::Frame::NONE)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(2)
                                        .font(egui::FontId::monospace(17.))
                                        .text_color(AMBER)
                                        .hint_text(
                                            RichText::new("Введите текст, число или аббревиатуру")
                                                .color(AMBER),
                                        ),
                                )
                                .changed();
                        });
                        self.waveform(ui);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(self.presets.display_name(self.voice))
                                        .monospace()
                                        .color(AMBER),
                                )
                                .truncate(),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let status = if self.requested.is_some() {
                                        "Синтез…".into()
                                    } else if self.preview_len != 0 {
                                        format!(
                                            "{:.2} с   /   24 кГц",
                                            self.preview_len as f32 / RATE as f32
                                        )
                                    } else if self.error {
                                        "—".into()
                                    } else {
                                        "Синтез…".into()
                                    };
                                    ui.label(RichText::new(status).monospace().color(AMBER));
                                },
                            );
                        });
                    });
                let text_changed = changed;
                changed |= self.presets.controls(ui, &mut self.voice);
                egui::Frame::new()
                    .fill(PANEL)
                    .corner_radius(8)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.spacing_mut().slider_width = ui.available_width() - 212.;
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
                                        ui.label(RichText::new(label).strong().color(INK))
                                            .on_hover_text(tip);
                                    },
                                );
                                let response = studio82::fader(ui, value, range, digits);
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
                    self.invalidate(if text_changed {
                        TYPING_DELAY
                    } else {
                        VOICE_DELAY
                    });
                    ctx.request_repaint();
                }
                let pending = self.due.is_some() || self.worker.is_some();
                let can_request = !self.pcm.is_empty() || (pending && !self.text.trim().is_empty());
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 36.;
                    let label = if self.player.is_some() {
                        "Стоп"
                    } else {
                        "Прослушать"
                    };
                    ui.add_enabled_ui(can_request, |ui| {
                        if studio82::key(
                            ui,
                            label,
                            vec2(150., 40.),
                            studio82::Key::Transport(self.player.is_some()),
                        )
                        .on_hover_text("Ctrl+Enter")
                        .clicked()
                            || (shortcut && can_request)
                        {
                            self.request(Action::Playback);
                            ctx.request_repaint();
                        }
                        if studio82::key(ui, "Сохранить WAV", vec2(156., 40.), studio82::Key::Save)
                            .clicked()
                        {
                            self.request(Action::Save);
                            ctx.request_repaint();
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(concat!(
                                "VINTAGEVOICE   /   ",
                                env!("CARGO_PKG_VERSION")
                            ))
                            .monospace()
                            .color(INK),
                        );
                    });
                });
                let message = if let Some(err) = &self.presets.load_error
                    && self.message.is_empty()
                {
                    err.as_str()
                } else if self.message.is_empty() {
                    "Ctrl+Enter для прослушивания и остановки"
                } else {
                    &self.message
                };
                egui::ScrollArea::vertical()
                    .id_salt("status")
                    .max_height(48.)
                    .show(ui, |ui| {
                        if let Some(warning) = &self.warning {
                            ui.colored_label(INK, warning);
                        }
                        if let Some(error) = &self.presets.settings_error {
                            ui.colored_label(ERROR, error);
                        }
                        ui.label(RichText::new(message).color(
                            if self.error
                                || (self.message.is_empty() && self.presets.load_error.is_some())
                            {
                                ERROR
                            } else {
                                MUTED
                            },
                        ));
                    });
            });
        // Process all edits first, even if a worker finished on this frame.
        if self.presets.editing() {
            self.requested = None;
        } else if self.requested.is_some() && !self.pcm.is_empty() {
            self.perform_requested();
            ctx.request_repaint();
        }
        self.presets.show_dialog(&ctx, self.voice);
        if !ctx.input(|i| i.pointer.any_down()) {
            self.presets.remember(self.voice);
        }
    }
}

const WINDOW_SIZE: [f32; 2] = [736., 688.];

// winit rebuilds the native styles when it shows the window. Apply the
// compact caption to the live HWND and keep the normal taskbar entry.
#[cfg(windows)]
fn compact_caption(frame: &eframe::Frame) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::RECT,
        UI::{
            HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow},
            WindowsAndMessaging::{
                GWL_EXSTYLE, GWL_STYLE, GetWindowLongW, SWP_FRAMECHANGED, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOZORDER, SetWindowLongW, SetWindowPos, WS_EX_APPWINDOW,
                WS_EX_TOOLWINDOW,
            },
        },
    };
    let Ok(handle) = frame.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win) = handle.as_raw() else {
        return;
    };
    let hwnd = win.hwnd.get() as *mut _;
    // SAFETY: eframe owns this window for the entire call on its UI thread.
    unsafe {
        let old = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let new = old | WS_EX_TOOLWINDOW | WS_EX_APPWINDOW;
        if old == new {
            return;
        }
        let dpi = GetDpiForWindow(hwnd);
        let px = |points: f32| (points * dpi as f32 / 96.).round() as i32;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: px(WINDOW_SIZE[0]),
            bottom: px(WINDOW_SIZE[1]),
        };
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        if dpi != 0 && AdjustWindowRectExForDpi(&mut rect, style, 0, new, dpi) != 0 {
            SetWindowLongW(hwnd, GWL_EXSTYLE, new as i32);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }
    }
}

impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(windows)]
        compact_caption(_frame);
        self.content(ui);
    }
}

#[cfg(not(test))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(concat!("VintageVoice ", env!("CARGO_PKG_VERSION")))
            .with_inner_size(WINDOW_SIZE)
            .with_resizable(false)
            .with_minimize_button(false)
            .with_maximize_button(false)
            .with_close_button(true),
        ..Default::default()
    };
    eframe::run_native(
        "VintageVoice",
        options,
        Box::new(|cc| {
            studio82::install(&cc.egui_ctx);
            let exe = std::env::current_exe()?;
            let dir = exe.parent().ok_or("Не найден каталог VintageVoice")?;
            Ok(Box::new(Studio::portable(dir)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Pos2};
    fn frame(s: &mut Studio, ctx: &Context, events: Vec<Event>) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(668., 672.))),
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| s.content(ui))
    }
    fn click(s: &mut Studio, ctx: &Context, pos: Pos2) {
        assert!(pos.x < 668. && pos.y < 672.);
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
    fn typing_keeps_both_keys_stable() {
        let ctx = Context::default();
        studio82::install(&ctx);
        let mut s = Studio::default();
        settle(&mut s, &ctx);
        frame(&mut s, &ctx, vec![]);
        let phrase = s.text.clone();
        press(&mut s, &ctx, &phrase);
        let keys = |frame: egui::FullOutput| {
            let faces = frame
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(r)
                        if r.rect.width() >= 149.
                            && r.rect.width() <= 157.
                            && r.rect.height() > 34.
                            && r.rect.height() < 40. =>
                    {
                        Some((r.rect, r.fill))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(faces.len(), 2);
            faces
        };
        let baseline = keys(frame(&mut s, &ctx, vec![]));
        for letter in ["а", "б", "в"] {
            let previous = s.text.clone();
            let previous_peaks = s.peaks.clone();
            let typed = Instant::now();
            let edited = frame(&mut s, &ctx, vec![Event::Text(letter.into())]);
            assert_ne!(s.text, previous);
            assert_eq!(keys(edited), baseline);
            assert!(s.pcm.is_empty());
            assert_eq!(s.peaks, previous_peaks);
            assert!(s.due.unwrap() >= typed + Duration::from_secs(2));
            assert!(s.worker.is_none());
            // Advance just the deadline. The synthesis and GUI events are real.
            s.due = Some(Instant::now());
            settle(&mut s, &ctx);
            assert_eq!(keys(frame(&mut s, &ctx, vec![])), baseline);
        }
    }

    #[test]
    fn early_save_uses_latest_text_and_never_opens_after_a_new_edit() {
        let ctx = Context::default();
        studio82::install(&ctx);
        let mut s = Studio::default();
        settle(&mut s, &ctx);
        frame(&mut s, &ctx, vec![]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("новая.wav");
        s.text = "Новая запись".into();
        s.invalidate(TYPING_DELAY);
        s.save_to = Some(path.clone());
        press(&mut s, &ctx, "Сохранить WAV");
        assert_eq!(s.requested, Some(Action::Save));
        assert!(s.due.unwrap() <= Instant::now());
        assert!(!path.exists());
        settle(&mut s, &ctx);
        frame(&mut s, &ctx, vec![]);
        let saved = hound::WavReader::open(&path)
            .unwrap()
            .into_samples::<i16>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(saved == s.voice.synthesize(&s.text).unwrap());
        assert!(s.requested.is_none());

        // The user edits again while the old job is running.
        s.text.push('а');
        s.invalidate(TYPING_DELAY);
        press(&mut s, &ctx, "Сохранить WAV");
        s.tick(&ctx);
        assert!(s.worker.is_some());
        s.text.push('б');
        s.invalidate(Duration::ZERO);
        settle(&mut s, &ctx);
        frame(&mut s, &ctx, vec![]);
        assert!(s.requested.is_none());
        assert!(s.pcm == s.voice.synthesize(&s.text).unwrap());

        s.text = "★★★".into();
        s.invalidate(TYPING_DELAY);
        press(&mut s, &ctx, "Сохранить WAV");
        settle(&mut s, &ctx);
        frame(&mut s, &ctx, vec![]);
        assert!(s.requested.is_none() && s.pcm.is_empty() && s.peaks.is_empty() && s.error);
        s.text.clear();
        s.invalidate(TYPING_DELAY);
        press(&mut s, &ctx, "Сохранить WAV");
        assert!(s.requested.is_none());
    }

    #[test]
    fn typed_words_and_numbers_export_together() {
        let ctx = Context::default();
        studio82::install(&ctx);
        let mut s = Studio::default();
        settle(&mut s, &ctx);
        frame(&mut s, &ctx, vec![]);
        let original = s.text.clone();
        press(&mut s, &ctx, &original);
        frame(
            &mut s,
            &ctx,
            vec![Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
        );
        let text = "Hello world! VintageVoice. 123. 50%.";
        frame(&mut s, &ctx, vec![Event::Text(text.into())]);
        assert_eq!(s.text, text);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("английский.wav");
        s.save_to = Some(path.clone());
        press(&mut s, &ctx, "Сохранить WAV");
        settle(&mut s, &ctx);
        frame(&mut s, &ctx, vec![]);
        assert!(s.warning.is_none() && !s.error);
        let pcm = hound::WavReader::open(path)
            .unwrap()
            .into_samples::<i16>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(
            pcm == s
                .voice
                .synthesize("Хэло́у уо́рлд! Ви́нтидж во́йс. Сто два́дцать три. Пятьдеся́т проце́нтов.")
                .unwrap()
        );
    }

    #[test]
    fn latin_warning_survives_export_and_clears_on_edit() {
        let ctx = Context::default();
        studio82::install(&ctx);
        let mut s = Studio {
            text: "До. USB★MIDI. После.".into(),
            ..Studio::default()
        };
        settle(&mut s, &ctx);
        let output = frame(&mut s, &ctx, vec![]);
        assert!(!s.error);
        assert!(output.shapes.iter().any(|item| matches!(&item.shape,egui::Shape::Text(t) if t.galley.text().contains("Пропущено символов: 1 (★)"))));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("голос.wav");
        s.save_to = Some(path.clone());
        press(&mut s, &ctx, "Сохранить WAV");
        let saved = hound::WavReader::open(path)
            .unwrap()
            .into_samples::<i16>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(saved == s.voice.synthesize("До. Ю эс би миди. После.").unwrap());
        assert!(s.warning.is_some());
        s.text = "CPU".into();
        s.invalidate(Duration::ZERO);
        assert!(s.warning.is_none());
        settle(&mut s, &ctx);
        assert!(s.warning.is_none() && !s.error && !s.pcm.is_empty());
    }

    #[test]
    fn shortcut_skips_delay_even_after_empty_input() {
        let ctx = Context::default();
        studio82::install(&ctx);
        let mut s = Studio {
            text: "Фраза".into(),
            ..Studio::default()
        };
        s.invalidate(TYPING_DELAY);
        frame(&mut s, &ctx, vec![]);
        frame(
            &mut s,
            &ctx,
            vec![Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
        );
        assert_eq!(s.requested, Some(Action::Playback));
        assert!(s.due.unwrap() <= Instant::now());
    }

    #[test]
    fn presets_controls_and_wav() {
        let ctx = Context::default();
        studio82::install(&ctx);
        let mut s = Studio::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("голос.wav");
        frame(&mut s, &ctx, vec![]);
        for (label, pitch, mouth, throat) in presets::PRESETS {
            press(&mut s, &ctx, &format!("{label}\n{pitch} Гц"));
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
        s.text = "★★★".into();
        s.invalidate(Duration::ZERO);
        settle(&mut s, &ctx);
        assert!(s.error && s.pcm.is_empty());
    }

    #[test]
    fn manage_saved_voices_across_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("presets.json");
        let open = || Studio {
            presets: Presets::open(dir.path()),
            ..Default::default()
        };
        let ctx = Context::default();
        studio82::install(&ctx);
        let mut s = open();
        frame(&mut s, &ctx, vec![]);
        s.voice = Voice {
            pitch: 91.,
            speed: 1.28,
            mouth: 0.91,
            throat: 0.89,
            sing: true,
        };
        let custom = s.voice;
        press(&mut s, &ctx, "Сохранить как…");
        frame(&mut s, &ctx, vec![]);
        frame(&mut s, &ctx, vec![Event::Text("Луна 2".into())]);
        press(&mut s, &ctx, "Сохранить");
        assert!(!s.presets.editing());
        let original = std::fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&original).contains(&s.text));
        let ctx = Context::default();
        studio82::install(&ctx);
        let mut s = open();
        frame(&mut s, &ctx, vec![]);
        press(&mut s, &ctx, "Мои голоса");
        frame(&mut s, &ctx, vec![]);
        press(&mut s, &ctx, "Луна 2");
        assert_eq!(s.voice, custom);
        press(&mut s, &ctx, "Монотонный голос");
        assert!(!s.voice.sing);
        for action in ["Отмена", "Заменить"] {
            press(&mut s, &ctx, "Сохранить как…");
            frame(&mut s, &ctx, vec![]);
            press(&mut s, &ctx, "Сохранить");
            frame(&mut s, &ctx, vec![]);
            press(&mut s, &ctx, action);
            if action == "Отмена" {
                assert_eq!(std::fs::read(&path).unwrap(), original);
            }
        }
        assert_ne!(std::fs::read(&path).unwrap(), original);
        press(&mut s, &ctx, "Переименовать");
        frame(&mut s, &ctx, vec![]);
        frame(&mut s, &ctx, vec![Event::Text("яя".into())]);
        press(&mut s, &ctx, "Применить");
        let renamed = std::fs::read_to_string(&path).unwrap();
        assert!(renamed.contains("яя"));
        for action in ["Отмена", "Да, удалить"] {
            press(&mut s, &ctx, "Удалить");
            frame(&mut s, &ctx, vec![]);
            press(&mut s, &ctx, action);
            if action == "Отмена" {
                assert_eq!(std::fs::read_to_string(&path).unwrap(), renamed);
            }
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[]");
    }

    #[test]
    fn reference_voices() {
        #[derive(serde::Deserialize)]
        struct Reference {
            name: String,
            pitch: u32,
            mouth: f32,
            throat: f32,
            sha256: String,
        }
        #[derive(serde::Deserialize)]
        struct Examples {
            text: String,
            voices: Vec<Reference>,
        }
        let examples: Examples =
            serde_json::from_str(include_str!("../tests/voices.json")).unwrap();
        assert_eq!(examples.voices.len(), 7);
        assert_eq!(examples.voices.len(), presets::PRESETS.len());
        let ctx = Context::default();
        studio82::install(&ctx);
        let mut s = Studio {
            text: examples.text,
            ..Default::default()
        };
        frame(&mut s, &ctx, vec![]);
        for reference in examples.voices {
            let name = &reference.name;
            let pitch = reference.pitch;
            press(&mut s, &ctx, &format!("{name}\n{pitch} Гц"));
            settle(&mut s, &ctx);
            assert_eq!(
                s.voice,
                Voice {
                    pitch: pitch as f32,
                    mouth: reference.mouth,
                    throat: reference.throat,
                    ..Voice::default()
                },
                "{name}"
            );
            assert_eq!(s.pcm.len(), 91056, "{name}");
            // PCM bytes are platform-sensitive. These references were approved on Windows x64.
            if cfg!(all(
                target_os = "windows",
                target_arch = "x86_64",
                target_env = "msvc"
            )) {
                use sha2::{Digest, Sha256};
                let bytes = s
                    .pcm
                    .iter()
                    .flat_map(|v| v.to_le_bytes())
                    .collect::<Vec<_>>();
                assert_eq!(
                    format!("{:x}", Sha256::digest(bytes)),
                    reference.sha256,
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn studio_keys_fit_fixed_window_and_smaller_test_area() {
        for size in [vec2(668., 672.), WINDOW_SIZE.into()] {
            let ctx = Context::default();
            studio82::install(&ctx);
            let mut s = Studio::default();
            settle(&mut s, &ctx);
            let screen = egui::Rect::from_min_size(Pos2::ZERO, size);
            let mut render = || {
                ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ui| s.content(ui),
                )
            };
            let _ = render();
            let output = render();
            let bounds = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(t) if t.galley.text() == label => {
                            Some(t.visual_bounding_rect())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing: {label}"))
            };
            let menu = bounds("Сохранить как…");
            let mut end = 0.;
            for (name, pitch, ..) in presets::PRESETS {
                let key = bounds(&format!("{name}\n{pitch} Гц"));
                assert!(screen.contains_rect(key) && key.left() > end && key.bottom() < menu.top());
                end = key.right();
            }
            let play = bounds("Прослушать");
            let save = bounds("Сохранить WAV");
            assert!(screen.contains_rect(save) && play.right() < save.left());
            assert!(bounds("Монотонный голос").bottom() < play.top());
        }
    }

    #[test]
    #[ignore = "needs a Windows playback device"]
    fn playback_and_stop() {
        let ctx = Context::default();
        studio82::install(&ctx);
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

#[cfg(test)]
mod portable_tests {
    use super::*;
    #[test]
    fn move_folder_restore_and_protect_settings() {
        let root = tempfile::tempdir().unwrap();
        let a = root.path().join("Original");
        let b = root.path().join("Новая папка");
        std::fs::create_dir(&a).unwrap();
        let mut s = Studio::portable(&a);
        let mut stale = Studio::portable(&a);
        let voice = Voice {
            pitch: 90.,
            mouth: 0.91,
            throat: 0.88,
            speed: 1.15,
            sing: true,
        };
        s.presets.remember(voice);
        assert!(s.presets.settings_error.is_none());
        stale.presets.remember(Voice {
            pitch: 105.,
            ..voice
        });
        assert!(stale.presets.settings_error.is_some());
        std::fs::rename(&a, &b).unwrap();
        let mut s = Studio::portable(&b);
        assert_eq!(s.voice, voice);
        s.presets.remember(Voice::default());
        assert_eq!(Studio::portable(&b).voice, Voice::default());
        let file = b.join("settings.json");
        std::fs::write(&file, b"broken").unwrap();
        let mut s = Studio::portable(&b);
        assert!(s.presets.settings_error.is_some());
        s.presets.remember(voice);
        assert_eq!(std::fs::read(file).unwrap(), b"broken");
    }
}
