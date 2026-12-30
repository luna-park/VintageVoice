//! Independent Russian source-filter speech synthesizer.
mod normalize;
mod russian;
#[cfg(feature = "stress")]
mod stress;
use russian::Phone;
use std::f32::consts::TAU;

pub const RATE: u32 = 24000;
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Voice {
    pub pitch: f32,
    pub speed: f32,
    pub mouth: f32,
    pub throat: f32,
    pub sing: bool,
}
impl Default for Voice {
    fn default() -> Self {
        Self {
            pitch: 140.,
            speed: 1.,
            mouth: 1.,
            throat: 1.,
            sing: false,
        }
    }
}

// First three resonance targets in Hz. The fourth adds a fixed bright edge.
fn targets(p: Phone) -> [f32; 3] {
    let mut f = match p.sound {
        'а' => [750., 1230., 2600.],
        'о' => [510., 890., 2450.],
        'у' => [320., 740., 2250.],
        'и' | 'й' => [280., 2300., 3100.],
        'э' => [510., 1860., 2550.],
        'ы' => [380., 1480., 2300.],
        'м' => [260., 950., 2200.],
        'н' => [290., 1580., 2700.],
        'л' => [380., 940., 2750.],
        'р' => [450., 1380., 2250.],
        'п' | 'б' | 'ф' | 'в' => [320., 820., 2300.],
        'к' | 'г' | 'х' => [360., 1720., 2150.],
        _ => [350., 1670., 2850.],
    };
    if p.soft {
        f[1] = 2150.;
        f[2] = 2950.;
    }
    f
}

#[derive(Default, Clone, Copy)]
struct Resonator {
    re: f32,
    im: f32,
}
impl Resonator {
    fn tick(&mut self, source: f32, hz: f32, decay: f32) -> f32 {
        let (s, c) = (TAU * hz / RATE as f32).sin_cos();
        (self.re, self.im) = (
            source + decay * (c * self.re - s * self.im),
            decay * (s * self.re + c * self.im),
        );
        self.im
    }
}

#[derive(Default)]
struct Synth {
    phase: f32,
    seed: u32,
    filters: [Resonator; 5],
}

impl Synth {
    fn segment(&mut self, voice: Voice, p: Phone, before: Phone, after: Phone, out: &mut Vec<i16>) {
        let n = (p.ms as f32 * 24. / voice.speed).round() as usize;
        let c = p.sound;
        if c == ' ' {
            out.resize(out.len() + n, 0);
            self.filters = Default::default();
            return;
        }
        let stop = "пбтдкгцч".contains(c);
        let vowel = "аоуиэы".contains(c);
        let voiced = vowel || "мнлрйвзжбдг".contains(c);
        let noise_hz = match c {
            'с' | 'з' | 'ц' => 6400.,
            'ж' | 'ш' => 2650.,
            'щ' | 'ч' => 3950.,
            'х' => 1450.,
            'ф' | 'в' => 4800.,
            'т' | 'д' => 5200.,
            'к' | 'г' => 2100.,
            _ => 1250.,
        };
        let f = targets(p);
        let left = targets(before);
        let right = targets(after);
        for i in 0..n {
            let t = i as f32 / n as f32;
            let seconds = i as f32 / RATE as f32;
            let mut pitch = voice.pitch;
            if !voice.sing {
                if p.stressed {
                    pitch *= 1.08 - 0.09 * t;
                }
                if p.rise {
                    pitch *= 1. + 0.26 * t;
                } else if after.sound == ' ' && after.ms >= 150 {
                    pitch *= 1. - 0.13 * t;
                }
            }
            self.phase += pitch / RATE as f32;
            let pulse = if self.phase >= 1. {
                self.phase -= 1.;
                1.
            } else {
                0.
            };
            let level = match c {
                'м' | 'н' => 0.42,
                'л' | 'й' => 0.64,
                'р' => 0.41 + 0.38 * (TAU * 26. * seconds).cos(),
                _ if stop => 0.14,
                _ if !vowel => 0.35,
                _ if p.stressed => 1.,
                _ => 0.82,
            };
            let excitation = if voiced { pulse * level } else { 0. };
            let mut sum = 0.;
            for k in 0..3 {
                // Approach the adjacent consonant's place of articulation at vowel edges.
                let mut hz = f[k];
                if vowel && before.sound != ' ' {
                    hz += (left[k] - f[k]) * (0.62 - 2.6 * t).max(0.);
                }
                if vowel && after.sound != ' ' {
                    hz += (right[k] - f[k]) * (0.55 - 2.5 * (1. - t)).max(0.);
                }
                hz *= if k == 0 { voice.throat } else { voice.mouth };
                let gain = if "мн".contains(c) {
                    [1., 0.17, 0.12]
                } else {
                    [1., 0.64, 0.37]
                };
                sum += gain[k] * self.filters[k].tick(excitation, hz, [0.990, 0.985, 0.979][k]);
            }
            sum += 0.21 * self.filters[3].tick(excitation, 3650. * voice.mouth, 0.97);
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let white = self.seed as f32 / u32::MAX as f32 - 0.5;
            let noise_level = match c {
                'ц' | 'ч' => {
                    if t > 0.38 {
                        0.33
                    } else {
                        0.
                    }
                }
                _ if stop => {
                    if t > 0.58 {
                        0.62 * (-8. * (t - 0.58)).exp()
                    } else {
                        0.
                    }
                }
                'ш' | 'щ' | 'с' => 0.32,
                'ф' | 'х' => 0.21,
                'ж' | 'з' => 0.23,
                'в' => 0.1,
                _ => 0.,
            };
            let noise = white * noise_level;
            sum += noise * 0.55 + self.filters[4].tick(noise, noise_hz, 0.90);
            let edge = (i.min(n - 1 - i) as f32 / 72.).min(1.);
            out.push(((sum * 0.84).tanh() * edge * 30000.) as i16);
        }
    }
}

/// Synthesized mono PCM and a non-fatal warning for skipped symbols.
pub struct Speech {
    pub pcm: Vec<i16>,
    pub warning: Option<String>,
}

pub const PRESETS: [(&str, f32, f32, f32); 7] = [
    ("Deep Core", 75., 0.84, 0.80),
    ("Classic Toy", 90., 0.91, 0.88),
    ("Terminal", 105., 1., 1.),
    ("VintageVoice", 140., 1., 1.),
    ("Luna", 185., 1.10, 1.07),
    ("Alice", 210., 1.16, 1.12),
    ("Pixel", 235., 1.21, 1.16),
];

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
impl Voice {
    pub fn preset(index: usize) -> Option<Self> {
        let &(_, pitch, mouth, throat) = PRESETS.get(index)?;
        Some(Self {
            pitch,
            mouth,
            throat,
            ..Self::default()
        })
    }

    pub fn validate(self) -> Result<(), String> {
        for (name, value, min, max) in [
            ("pitch", self.pitch, 70., 320.),
            ("speed", self.speed, 0.5, 2.),
            ("mouth", self.mouth, 0.7, 1.4),
            ("throat", self.throat, 0.7, 1.4),
        ] {
            if !(min..=max).contains(&value) {
                return Err(format!("{name} вне диапазона {min}..{max}"));
            }
        }
        Ok(())
    }
    pub fn synthesize(self, text: &str) -> Result<Vec<i16>, String> {
        self.synthesize_with_report(text).map(|speech| speech.pcm)
    }

    pub fn synthesize_with_report(self, text: &str) -> Result<Speech, String> {
        self.validate()?;
        if text.chars().count() > 4096 {
            return Err("Предел одной фразы - 4096 символов".into());
        }
        let mut skipped = russian::Skipped::default();
        let phones = russian::parse(text, &mut skipped)?;
        let mut synth = Synth::default();
        let mut out = Vec::new();
        let pause = *phones.last().unwrap();
        for (i, &p) in phones.iter().enumerate() {
            let prev = if i == 0 { pause } else { phones[i - 1] };
            let next = phones.get(i + 1).copied().unwrap_or(pause);
            synth.segment(self, p, prev, next, &mut out);
        }
        Ok(Speech {
            pcm: out,
            warning: skipped.warning(),
        })
    }
}

/// Encode mono PCM into an empty output file.
pub fn write_wav(file: &mut std::fs::File, pcm: &[i16]) -> Result<(), hound::Error> {
    use std::io::BufWriter;
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::new(BufWriter::new(file), spec)?;
    for &s in pcm {
        wav.write_sample(s)?;
    }
    wav.finalize()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limit_applies_before_spelling_and_warnings_are_bounded() {
        let voice = Voice::default();
        let text = format!("{}W", " ".repeat(4095));
        assert!(voice.synthesize(&text).unwrap() == voice.synthesize("дабл ю").unwrap());
        assert!(
            voice
                .synthesize(&(text + "A"))
                .unwrap_err()
                .contains("4096")
        );
        let speech = voice.synthesize_with_report("@#$^&*|~_/ DJ").unwrap();
        assert_eq!(
            speech.warning.as_deref(),
            Some("Пропущено символов: 10 (@, #, $, ^, &).")
        );
        assert!(speech.pcm == voice.synthesize("ди джей").unwrap());
    }

    #[test]
    fn repeatable_and_tunable() {
        let v = Voice::default();
        let render = |voice: Voice| voice.synthesize("Привет, мир!").unwrap();
        let a = render(v);
        assert!(a.iter().any(|x| x.abs() > 5000));
        assert_eq!(a, render(v));
        assert!(a.ends_with(&[0; 1000]));
        assert!(render(Voice { speed: 1.5, ..v }).len() < a.len());
        for other in [
            Voice { pitch: 180., ..v },
            Voice { mouth: 1.2, ..v },
            Voice { throat: 0.8, ..v },
            Voice { sing: true, ..v },
        ] {
            assert_ne!(a, render(other));
        }
        assert!(
            Voice {
                pitch: f32::NAN,
                ..v
            }
            .synthesize("О")
            .is_err()
        );
    }
}
