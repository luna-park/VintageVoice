use crate::studio82;
use eframe::egui::{self, vec2};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use vintagevoice::Voice;

pub(super) const PRESETS: [(&str, f32, f32, f32); 7] = [
    ("Deep Core", 75., 0.84, 0.80),
    ("Classic Toy", 90., 0.91, 0.88),
    ("Terminal", 105., 1., 1.),
    ("VintageVoice", 140., 1., 1.),
    ("Luna", 185., 1.10, 1.07),
    ("Alice", 210., 1.16, 1.12),
    ("Pixel", 235., 1.21, 1.16),
];

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
struct Saved {
    name: String,
    voice: Voice,
}

fn validate_name(s: &str) -> Result<(), String> {
    if s.is_empty() || s != s.trim() || s.chars().count() > 40 || s.chars().any(char::is_control) {
        return Err("Введите имя от 1 до 40 символов без переносов строк.".into());
    }
    if PRESETS
        .iter()
        .any(|(name, ..)| name.eq_ignore_ascii_case(s))
    {
        return Err("Это имя встроенного голоса. Выберите другое.".into());
    }
    Ok(())
}

#[derive(Default)]
struct Library {
    path: PathBuf,
    items: Vec<Saved>,
}
impl Library {
    fn load(path: PathBuf) -> Result<Self, String> {
        let items: Vec<Saved> = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(e.to_string()),
        };
        let mut names = std::collections::HashSet::new();
        for entry in &items {
            validate_name(&entry.name)?;
            entry.voice.validate()?;
            if !names.insert(entry.name.to_lowercase()) {
                return Err(format!("Повтор имени {}", entry.name));
            }
        }
        Ok(Self { path, items })
    }

    fn find(&self, name: &str) -> Option<usize> {
        let key = name.to_lowercase();
        self.items.iter().position(|v| v.name.to_lowercase() == key)
    }

    fn commit(
        &mut self,
        action: Action,
        name: &str,
        voice: Voice,
    ) -> Result<Option<usize>, String> {
        let mut next = self.items.clone();
        let name = name.trim();
        if !matches!(action, Action::Delete(_)) {
            validate_name(name)?;
        }
        let selected = match action {
            Action::Save => {
                if self.find(name).is_some() {
                    return Err("Имя уже занято.".into());
                }
                voice.validate()?;
                next.push(Saved {
                    name: name.into(),
                    voice,
                });
                Some(next.len() - 1)
            }
            Action::Rename(i) => {
                if self.find(name).is_some_and(|j| j != i) {
                    return Err("Имя уже занято.".into());
                }
                next[i].name = name.into();
                Some(i)
            }
            Action::Replace(i) => {
                voice.validate()?;
                next[i].voice = voice;
                Some(i)
            }
            Action::Delete(i) => {
                next.remove(i);
                None
            }
        };
        self.write(&next)
            .map_err(|e| format!("{} - {e}", self.path.display()))?;
        self.items = next;
        Ok(selected)
    }

    fn write(&self, next: &[Saved]) -> Result<(), Box<dyn std::error::Error>> {
        let dir = self.path.parent().ok_or("Не задан каталог пресетов")?;
        fs::create_dir_all(dir)?;
        // Serialize writers from multiple windows and reject stale edits.
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("presets.lock"))?;
        lock.try_lock()?;
        if Self::load(self.path.clone())?.items != self.items {
            return Err("Голоса изменены в другом окне. Перезапустите VintageVoice.".into());
        }
        replace_json(&self.path, next)
    }
}

fn replace_json(
    path: &Path,
    value: &(impl serde::Serialize + ?Sized),
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = path.parent().ok_or("Не задан каталог настроек")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&serde_json::to_vec_pretty(value)?)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

#[derive(Default, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Settings {
    voice: Voice,
    selected: Option<String>,
}
impl Settings {
    fn read(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let settings: Self = match fs::read(path) {
            Ok(data) => serde_json::from_slice(&data)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e.into()),
        };
        settings.voice.validate()?;
        Ok(settings)
    }

    fn write(&self, path: &Path, previous: &Self) -> Result<(), Box<dyn std::error::Error>> {
        self.voice.validate()?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path.with_extension("lock"))?;
        lock.try_lock()?;
        if Self::read(path)? != *previous {
            return Err("Настройки изменились в другом окне. Перезапустите VintageVoice.".into());
        }
        replace_json(path, self)
    }
}

#[derive(Clone, Copy)]
enum Action {
    Save,
    Rename(usize),
    Replace(usize),
    Delete(usize),
}
struct Dialog {
    action: Action,
    name: String,
    error: String,
    focus: bool,
}

#[derive(Default)]
pub(super) struct Presets {
    library: Library,
    selected: Option<usize>,
    dialog: Option<Dialog>,
    pub(super) load_error: Option<String>,
    settings_path: Option<PathBuf>,
    previous: Option<Settings>,
    pub(super) settings_error: Option<String>,
}

impl Presets {
    pub fn open(dir: &Path) -> Self {
        let path = dir.join("presets.json");
        let mut presets = match Library::load(path.clone()) {
            Ok(library) => Self {
                library,
                ..Self::default()
            },
            Err(e) => Self {
                load_error: Some(format!("{} - {e}", path.display())),
                ..Self::default()
            },
        };
        presets.settings_path = Some(dir.join("settings.json"));
        presets
    }

    pub fn restore(&mut self, voice: &mut Voice) {
        let Some(path) = self.settings_path.as_ref() else {
            return;
        };
        match Settings::read(path) {
            Ok(settings) => {
                *voice = settings.voice;
                self.selected = settings
                    .selected
                    .as_deref()
                    .and_then(|name| self.library.find(name));
                self.previous = Some(settings);
            }
            Err(e) => self.settings_error = Some(format!("{} - {e}", path.display())),
        }
    }

    pub fn remember(&mut self, voice: Voice) {
        let (Some(path), Some(previous)) = (&self.settings_path, &self.previous) else {
            return;
        };
        let selected = self.selected.map(|i| self.library.items[i].name.as_str());
        if previous.voice == voice && previous.selected.as_deref() == selected {
            return;
        }
        let current = Settings {
            voice,
            selected: selected.map(str::to_owned),
        };
        match current.write(path, previous) {
            Ok(()) => self.previous = Some(current),
            Err(e) => {
                // Keep using the voice without retrying a failed write on every frame.
                self.previous = None;
                self.settings_error = Some(format!("{} - {e}", path.display()));
            }
        }
    }

    pub fn editing(&self) -> bool {
        self.dialog.is_some()
    }

    fn start(&mut self, action: Action) {
        let name = self
            .selected
            .map(|i| self.library.items[i].name.clone())
            .unwrap_or_default();
        self.dialog = Some(Dialog {
            action,
            name,
            error: String::new(),
            focus: true,
        });
    }

    pub fn display_name(&self, voice: Voice) -> String {
        if let Some(i) = self.selected {
            let entry = &self.library.items[i];
            return format!(
                "{}{}",
                entry.name,
                if entry.voice != voice { " *" } else { "" }
            );
        }
        PRESETS
            .iter()
            .find(|(_, pitch, mouth, throat)| {
                (*pitch, *mouth, *throat) == (voice.pitch, voice.mouth, voice.throat)
            })
            .map_or_else(|| "Своя настройка".into(), |(name, ..)| name.to_uppercase())
    }

    pub fn controls(&mut self, ui: &mut egui::Ui, voice: &mut Voice) -> bool {
        let before = *voice;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            let width = (ui.available_width() - 30.) / PRESETS.len() as f32;
            for (name, pitch, mouth, throat) in PRESETS {
                let selected = self.selected.is_none()
                    && (voice.pitch, voice.mouth, voice.throat) == (pitch, mouth, throat);
                if studio82::key(
                    ui,
                    &format!("{name}\n{pitch} Гц"),
                    vec2(width, 51.),
                    studio82::Key::Preset(selected),
                )
                .clicked()
                {
                    voice.pitch = pitch;
                    voice.mouth = mouth;
                    voice.throat = throat;
                    self.selected = None;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 30.;
            let width = ui.available_width();
            ui.add_enabled_ui(self.load_error.is_none(), |ui| {
                let title = if let Some(i) = self.selected {
                    let entry = &self.library.items[i];
                    format!(
                        "{}{}",
                        entry.name,
                        if entry.voice != *voice { " *" } else { "" }
                    )
                } else {
                    "Мои голоса".into()
                };
                egui::ComboBox::from_id_salt("saved-voices")
                    .width(width - 388.)
                    .truncate()
                    .selected_text(title)
                    .show_ui(ui, |ui| {
                        if self.library.items.is_empty() {
                            ui.label("Пока нет сохранённых голосов");
                        }
                        for (i, item) in self.library.items.iter().enumerate() {
                            if ui
                                .selectable_label(self.selected == Some(i), &item.name)
                                .clicked()
                            {
                                self.selected = Some(i);
                                *voice = item.voice;
                            }
                        }
                    });
                if ui.button("Сохранить как…").clicked() {
                    self.start(Action::Save);
                }
                let selected = self.selected;
                if ui
                    .add_enabled(selected.is_some(), egui::Button::new("Переименовать"))
                    .clicked()
                {
                    self.start(Action::Rename(selected.unwrap()));
                }
                if ui
                    .add_enabled(selected.is_some(), egui::Button::new("Удалить"))
                    .clicked()
                {
                    self.start(Action::Delete(selected.unwrap()));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Сбросить").clicked() {
                    *voice = Voice::default();
                    self.selected = None;
                }
            });
        });
        *voice != before
    }

    pub fn show_dialog(&mut self, ctx: &egui::Context, voice: Voice) {
        let Some(mut d) = self.dialog.take() else {
            return;
        };
        let (heading, button) = match d.action {
            Action::Save => ("Сохранить голос", "Сохранить"),
            Action::Rename(_) => ("Переименовать голос", "Применить"),
            Action::Replace(_) => ("Заменить настройки голоса?", "Заменить"),
            Action::Delete(_) => ("Удалить голос?", "Да, удалить"),
        };
        let mut submit = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("preset-dialog")).show(ctx, |ui| {
            ui.set_width(340.);
            ui.spacing_mut().item_spacing = vec2(8., 10.);
            ui.heading(heading);
            if matches!(d.action, Action::Save | Action::Rename(_)) {
                let input = ui.add(
                    egui::TextEdit::singleline(&mut d.name)
                        .hint_text("Название голоса")
                        .desired_width(f32::INFINITY),
                );
                if d.focus {
                    input.request_focus();
                    d.focus = false;
                }
                if input.changed() {
                    d.error.clear();
                }
                submit = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            } else {
                ui.label(&d.name);
            }
            if !d.error.is_empty() {
                ui.colored_label(studio82::ERROR, &d.error);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 30.;
                submit |= ui.button(button).clicked();
                cancel = ui.button("Отмена").clicked();
            });
        });
        if cancel || modal.should_close() {
            return;
        }
        if submit {
            if matches!(d.action, Action::Save)
                && let Some(i) = self.library.find(d.name.trim())
            {
                d.action = Action::Replace(i);
                d.name = self.library.items[i].name.clone();
                d.error.clear();
            } else {
                match self.library.commit(d.action, &d.name, voice) {
                    Ok(selected) => {
                        self.selected = selected;
                        return;
                    }
                    Err(e) => d.error = e,
                }
            }
        }
        self.dialog = Some(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protected_names_conflicts_and_broken_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("presets.json");
        let mut a = Library::load(file.clone()).unwrap();
        let v = Voice::default();
        for bad in ["", "  ", "cLAssic Toy", "  ALICE ", "ab\ncd"] {
            assert!(a.commit(Action::Save, bad, v).is_err());
        }
        assert!(!file.exists());
        a.commit(Action::Save, "  Сова  ", v).unwrap();
        let mut b = Library::load(file.clone()).unwrap();
        assert_eq!(b.items[0].name, "Сова");
        a.commit(Action::Save, "Сова 2", v).unwrap();
        let saved = fs::read(&file).unwrap();
        assert!(b.commit(Action::Delete(0), "", v).is_err());
        assert_eq!(b.items.len(), 1);
        assert!(a.commit(Action::Rename(1), "сОВА", v).is_err());
        assert!(a.commit(Action::Rename(0), "Pixel", v).is_err());
        assert!(
            a.commit(Action::Replace(0), "", Voice { pitch: 1., ..v })
                .is_err()
        );
        assert_eq!(fs::read(&file).unwrap(), saved);
        fs::write(&file, b"[broken").unwrap();
        assert!(Presets::open(dir.path()).load_error.is_some());
        assert!(a.commit(Action::Save, "Кот", v).is_err());
        assert_eq!(fs::read(file).unwrap(), b"[broken");
    }
}
