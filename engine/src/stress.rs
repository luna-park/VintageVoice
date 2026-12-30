//! Minimal acyclic dictionary from scripts/compile_stress.py. No heap, no file I/O.
const TABLE: &[u8] = include_bytes!("../data/stress/ru.bin");

/// One-based vowel position from the right, or None for the regular fallback.
pub(super) fn from_end(word: &str) -> Option<usize> {
    let mut node = u32::from_le_bytes(TABLE[..4].try_into().unwrap()) as usize;
    'letter: for c in word.chars() {
        let key = (c as u32).checked_sub('а' as u32)?;
        if key >= 32 {
            return None;
        }
        let mut edge = node + 2;
        for _ in 0..TABLE[node + 1] {
            let tag = TABLE[edge];
            let letter = u32::from(tag & 31);
            if letter > key {
                return None;
            }
            let width = usize::from(tag >> 5);
            edge += 1;
            if letter == key {
                let mut bytes = [0u8; 4];
                bytes[..width].copy_from_slice(&TABLE[edge..edge + width]);
                node = u32::from_le_bytes(bytes) as usize;
                continue 'letter;
            }
            edge += width;
        }
        return None;
    }
    let distance = usize::from(TABLE[node]);
    (distance != 0).then_some(distance)
}

#[cfg(test)]
mod tests {
    use crate::{
        Voice,
        russian::{Skipped, parse},
    };

    #[test]
    fn dictionary_stress_and_overrides() {
        for expected in [
            "звони́т",
            "догово́р",
            "краси́вее",
            "катало́г",
            "позвони́т",
            "пришла́",
            "ме́неджер",
            "включи́ть",
            "сообщи́ть",
            "помо́щник",
            "аэропо́рты",
        ] {
            let plain = expected.replace('\u{301}', "");
            let phones = |text: &str| parse(text, &mut Skipped::default()).unwrap();
            assert_eq!(phones(&plain), phones(expected), "{expected}");
        }
        let v = Voice::default();
        let audio = |s| v.synthesize(s).unwrap();
        assert!(audio("ЗВОНИТ") == audio("звони́т"));
        assert!(audio("зво́нит") != audio("звони́т"));
        assert!(audio("везёт") == audio("везё́т"));
        assert!(audio("за́мок") != audio("замо́к"));
        assert!(audio("зикумбра") == audio("зику́мбра"));
    }
}
