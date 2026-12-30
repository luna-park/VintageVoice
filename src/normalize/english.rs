//! Map dictionary pronunciations onto the Russian synthesizer's available sounds.
use std::{collections::HashMap, sync::LazyLock};

// Only the first reading is used. Numbered alternatives like "read(2)" are separate keys.
static WORDS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    include_str!("../../vendor/cmudict/cmudict.dict")
        .lines()
        .filter_map(|line| line.split('#').next()?.split_once(' '))
        .filter(|(word, _)| word.bytes().all(|c| c.is_ascii_alphabetic() || c == b'\''))
        .collect()
});

fn transcribe(phones: &str) -> String {
    let mut result = String::new();
    let mut marked = false;
    for phone in phones.split_ascii_whitespace() {
        let sound = match phone.trim_end_matches(['0', '1', '2']) {
            "AA" | "AH" => "а",
            "AE" | "EH" => "э",
            "AO" => "о",
            "AW" => "ау",
            "AY" => "ай",
            "ER" => "эр",
            "EY" => "эй",
            "IH" | "IY" => "и",
            "OW" => "оу",
            "OY" => "ой",
            "UH" | "UW" => "у",
            "B" => "б",
            "CH" => "ч",
            "D" => "д",
            "DH" => "з",
            "F" => "ф",
            "G" => "г",
            "HH" => "х",
            "JH" => "дж",
            "K" => "к",
            "L" => "л",
            "M" => "м",
            "N" | "NG" => "н",
            "P" => "п",
            "R" => "р",
            "S" | "TH" => "с",
            "SH" => "ш",
            "T" => "т",
            "V" => "в",
            "W" => "у",
            "Y" => "й",
            "Z" => "з",
            "ZH" => "ж",
            _ => unreachable!("unknown CMUdict phone {phone}"),
        };
        let mut chars = sound.chars();
        result.push(chars.next().unwrap());
        if !marked && phone.ends_with('1') {
            result.push('\u{301}');
            marked = true;
        }
        result.extend(chars);
    }
    result
}

pub(super) fn pronounce(token: &str) -> String {
    let key = token.to_ascii_lowercase();
    match key.as_str() {
        "wav" => return "вэйв".into(),
        "midi" => return "миди".into(),
        "usb" | "cpu" | "dj" | "vip" | "abc" | "gpu" | "gui" | "pc" | "id" | "ai" | "api"
        | "ui" | "url" | "html" | "http" | "https" | "lcd" | "led" | "dvd" | "cd" | "tv" | "fm"
        | "mp" | "pdf" => return spell(&key),
        _ => (),
    }
    if token.len() == 1 || token.bytes().all(|b| b.is_ascii_uppercase()) {
        return spell(&key);
    }
    match key.as_str() {
        "vintagevoice" => "ви́нтидж во́йс".into(),
        "hello" => "хэло́у".into(),
        "world" => "уо́рлд".into(),
        "discoteque" | "discotheque" => "дискотэ́к".into(),
        "luna" => "лу́на".into(),
        "the" => "зэ".into(),
        _ => WORDS
            .get(key.as_str())
            .map_or_else(|| spell(&key), |phones| transcribe(phones)),
    }
}

fn spell(key: &str) -> String {
    key.bytes()
        .filter(u8::is_ascii_lowercase)
        .map(|c| LETTERS[(c - b'a') as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

const LETTERS: [&str; 26] = [
    "эй",
    "би",
    "си",
    "ди",
    "и",
    "эф",
    "джи",
    "эйч",
    "ай",
    "джей",
    "кей",
    "эл",
    "эм",
    "эн",
    "оу",
    "пи",
    "кью",
    "ар",
    "эс",
    "ти",
    "ю",
    "ви",
    "дабл ю",
    "икс",
    "уа́й",
    "зи",
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dictionary_is_complete_and_stress_is_unambiguous() {
        assert!(WORDS.len() > 117_000);
        for (&word, &pronunciation) in WORDS.iter() {
            let spoken = transcribe(pronunciation);
            assert!(
                !spoken.is_empty() && spoken.matches('\u{301}').count() <= 1,
                "{word}"
            );
        }
    }

    #[test]
    fn words_and_initials() {
        for (text, expected) in [
            ("Game", "гэ́йм"),
            ("over", "о́увэр"),
            ("Night", "на́йт"),
            ("don't", "до́унт"),
            ("English", "и́нглиш"),
            ("USB", "ю эс би"),
            ("vip", "ви ай пи"),
            ("XYZ", "икс уа́й зи"),
            ("zxqv", "зи икс кью ви"),
            ("Voice", "во́йс"),
        ] {
            assert_eq!(pronounce(text), expected, "{text}");
        }
    }
}
