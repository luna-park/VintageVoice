#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Phone {
    pub sound: char,
    pub soft: bool,
    pub stressed: bool,
    pub ms: u32,
    pub rise: bool,
}

fn vowel(c: char) -> bool {
    "аеиоуыэюяё".contains(c)
}

fn word(text: &str, out: &mut Vec<Phone>) -> Result<(), String> {
    let mut letters = Vec::new();
    let mut marked = None;
    for c in text.chars() {
        if c == '\u{301}' {
            if !letters.last().copied().is_some_and(vowel)
                || marked.replace(letters.len() - 1).is_some()
            {
                return Err(format!("Проверьте ударение в слове {text}"));
            }
        } else {
            letters.push(c);
        }
    }
    let vowels: Vec<_> = letters
        .iter()
        .enumerate()
        .filter(|(_, c)| vowel(**c))
        .map(|(i, _)| i)
        .collect();
    let stress = marked
        .or_else(|| letters.iter().position(|&c| c == 'ё'))
        .or_else(|| {
            #[cfg(feature = "stress")]
            if vowels.len() > 1
                && let Some(n) = crate::stress::from_end(text)
            {
                return vowels.len().checked_sub(n).map(|i| vowels[i]);
            }
            let syllable = match text {
                "привет" | "луна" | "тебя" | "меня" | "сейчас" | "один" | "начать" | "звучит"
                | "пока" => 1,
                "дискотека" | "повтори" | "говорит" | "хорошо" | "молоко" | "говорящая" => {
                    2
                }
                _ => vowels.len().saturating_sub(2),
            };
            vowels.get(syllable).copied()
        });
    for (i, &c) in letters.iter().enumerate() {
        let next = letters.get(i + 1).copied().unwrap_or(' ');
        let prev = i.checked_sub(1).map(|j| letters[j]).unwrap_or(' ');
        let stressed = stress == Some(i);
        let mut push = |sound, soft, ms| {
            out.push(Phone {
                sound,
                soft,
                ms,
                stressed,
                rise: false,
            })
        };
        if vowel(c) {
            if "еяёю".contains(c) && (i == 0 || vowel(prev) || "ъь".contains(prev)) {
                push('й', true, 50);
            }
            let sound = match c {
                'я' => 'а',
                'ё' => 'о',
                'ю' => 'у',
                'е' if !stressed => 'и',
                'е' => 'э',
                'о' if !stressed => 'а',
                'и' if "жшц".contains(prev) => 'ы',
                _ => c,
            };
            push(sound, false, if stressed { 148 } else { 86 });
        } else if !"ьъ".contains(c) {
            let soft = "чщй".contains(c) || (!"шжц".contains(c) && "еёияюь".contains(next));
            let sound = if " пфктсшхцчщ".contains(next) || (next == 'ь' && i + 2 == letters.len())
            {
                match c {
                    'б' => 'п',
                    'в' => 'ф',
                    'г' => 'к',
                    'д' => 'т',
                    'ж' => 'ш',
                    'з' => 'с',
                    _ => c,
                }
            } else {
                c
            };
            let ms = match sound {
                'щ' => 140,
                'ч' | 'ц' => 112,
                'ш' | 'ж' | 'с' | 'з' | 'х' | 'ф' => 99,
                'й' => 48,
                _ => 73,
            };
            push(sound, soft, ms);
        }
    }
    Ok(())
}

#[derive(Default)]
pub(crate) struct Skipped {
    count: usize,
    examples: Vec<char>,
}

impl Skipped {
    fn record(&mut self, c: char) {
        self.count += 1;
        if self.examples.len() < 5 && !self.examples.contains(&c) {
            self.examples.push(c);
        }
    }
    pub fn warning(&self) -> Option<String> {
        if self.count == 0 {
            return None;
        }
        let examples = self
            .examples
            .iter()
            .map(|c| c.escape_debug().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        Some(format!("Пропущено символов: {} ({examples}).", self.count))
    }
}

pub(crate) fn parse(text: &str, skipped: &mut Skipped) -> Result<Vec<Phone>, String> {
    let mut out: Vec<Phone> = Vec::new();
    let mut buf = String::new();
    for c in crate::normalize::expand(text).chars().chain([' ']) {
        if matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё' | '\u{301}') {
            buf.extend(c.to_lowercase());
            continue;
        }
        if !buf.is_empty() {
            word(&buf, &mut out)?;
            buf.clear();
        }
        let ms = match c {
            '?' | '!' | '.' | '…' => 280,
            ',' | ':' | ';' | '\n' => 150,
            '-' | '–' | '—' => 75,
            '"' | '«' | '»' | '(' | ')' => 0,
            _ if c.is_whitespace() => 42,
            _ => {
                // A skipped symbol still separates adjacent words.
                skipped.record(c);
                42
            }
        };
        if c == '?' {
            for p in out
                .iter_mut()
                .rev()
                .skip_while(|p| p.sound == ' ')
                .take_while(|p| p.sound != ' ')
            {
                p.rise = true;
            }
        }
        if let Some(last) = out.last_mut() {
            if last.sound == ' ' {
                last.ms = last.ms.max(ms);
            } else if ms > 0 {
                out.push(Phone {
                    sound: ' ',
                    ms,
                    soft: false,
                    stressed: false,
                    rise: false,
                });
            }
        }
    }
    if out.is_empty() {
        return Err(match skipped.warning() {
            Some(warning) => format!("Нет текста для синтеза. {warning}"),
            None => "Нет текста для синтеза".into(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(text: &str) -> Result<Vec<Phone>, String> {
        super::parse(text, &mut Skipped::default())
    }

    #[test]
    fn latin_alphabet_and_abbreviations() {
        for (input, spoken) in [
            (
                "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
                "эй би си ди и эф джи эйч ай джей кей эл эм эн оу пи кью ар эс ти ю ви дабл ю икс уа́й зи",
            ),
            ("A B C", "эй би си"),
            ("2 - 1 = 1", "два ми́нус оди́н равно́ оди́н"),
            ("5 − 3", "пять ми́нус три"),
            ("Файл-2", "файл-два"),
            ("USB CPU DJ VIP", "ю эс би си пи ю ди джей ви ай пи"),
            ("Сохрани WAV или MiDi?", "Сохрани вэйв или миди?"),
            ("ДоUSBпосле", "До ю эс би после"),
            ("Hello world", "хэло́у уо́рлд"),
            ("Game over!", "гэ́йм о́увэр!"),
            ("VintageVoice", "ви́нтидж во́йс"),
            ("Luna Park Discoteque", "лу́на па́рк дискотэ́к"),
            ("До123после", "до сто два́дцать три после"),
            (
                "-3.14 + 2 = 50%",
                "ми́нус три то́чка четы́рнадцать плюс два равно́ пятьдеся́т проце́нтов",
            ),
            ("2,05. 12 %", "два запята́я ноль пять. двена́дцать проце́нтов"),
            ("WAVS", "дабл ю эй ви эс"),
        ] {
            let expected = parse(spoken).unwrap();
            for text in [input.to_owned(), input.to_lowercase()] {
                let mut skipped = Skipped::default();
                assert_eq!(
                    super::parse(&text, &mut skipped).unwrap(),
                    expected,
                    "{text}"
                );
                assert!(skipped.warning().is_none());
            }
        }
    }

    #[test]
    fn unknown_symbols_are_separators() {
        let mut skipped = Skipped::default();
        let p = super::parse("★начало★🚀конец!", &mut skipped).unwrap();
        assert_eq!(p, parse("начало конец!").unwrap());
        assert_eq!(skipped.count, 3);
        assert_eq!(skipped.examples, vec!['★', '🚀']);
    }

    #[test]
    fn russian_rules() {
        let p = parse("Ёж, мяч, съём, дуб?").unwrap();
        assert_eq!(
            p.iter().map(|p| p.sound).collect::<String>(),
            "йош мач сйом дуп "
        );
        assert!(p[4].soft);
        assert!(p[p.len() - 2].rise);
        assert_eq!(
            parse("замо\u{301}к")
                .unwrap()
                .iter()
                .find(|p| p.stressed)
                .unwrap()
                .sound,
            'о'
        );
        for bad in ["", "💬", "★", "...", "а\u{301}\u{301}"] {
            assert!(parse(bad).is_err());
        }
    }
}
