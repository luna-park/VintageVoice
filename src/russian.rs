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
    let syllable = match text {
        "привет" | "луна" | "проверка" | "игрушка" | "тебя" | "меня" | "сейчас" | "один"
        | "начать" | "звучит" | "пока" | "ещё" => 1,
        "дискотека" | "повтори" | "говорит" | "хорошо" | "молоко" | "говорящая" => {
            2
        }
        "робот" | "слышу" | "связи" | "восемь" | "голос" | "первый" => {
            0
        }
        _ => vowels.len().saturating_sub(2),
    };
    let stress = marked
        .or_else(|| letters.iter().position(|&c| c == 'ё'))
        .or_else(|| vowels.get(syllable).copied());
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

pub(crate) fn parse(text: &str) -> Result<Vec<Phone>, String> {
    let mut out: Vec<Phone> = Vec::new();
    let mut buf = String::new();
    for c in text.to_lowercase().chars().chain([' ']) {
        if matches!(c, 'а'..='я' | 'ё' | '\u{301}') {
            buf.push(c);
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
                return Err(format!(
                    "Неподдерживаемый символ {c}. Используйте русские слова."
                ));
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
        return Err("Нет текста для синтеза".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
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
        for bad in ["", "123", "hello", "...", "а\u{301}\u{301}"] {
            assert!(parse(bad).is_err());
        }
    }
}
