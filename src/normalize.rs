//! Expand mixed text before applying Russian phonetics.
mod english;
mod numbers;

pub(super) fn expand(text: &str) -> String {
    let mut expanded = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut previous = None;
    let mut percent = "проце́нтов";
    while let Some(c) = chars.next() {
        if c.is_ascii_alphabetic() {
            let mut word = String::from(c);
            while let Some(&next) = chars.peek() {
                if next.is_ascii_alphabetic() {
                    word.push(next);
                } else if matches!(next, '\'' | '’')
                    && chars
                        .clone()
                        .nth(1)
                        .is_some_and(|c| c.is_ascii_alphabetic())
                {
                    word.push('\'');
                } else {
                    break;
                }
                chars.next();
            }
            expanded.push(' ');
            expanded.push_str(&english::pronounce(&word));
            expanded.push(' ');
            percent = "проце́нтов";
        } else if c.is_ascii_digit() {
            let mut digits = String::from(c);
            while let Some(digit) = chars.next_if(char::is_ascii_digit) {
                digits.push(digit);
            }
            expanded.push(' ');
            expanded.push_str(&numbers::cardinal(&digits));
            expanded.push(' ');
            percent = numbers::percent(&digits);
        } else {
            let numeric = previous.is_some_and(|p: char| p.is_ascii_digit())
                && chars.peek().is_some_and(char::is_ascii_digit);
            match c {
                '.' if numeric => expanded.push_str(" то́чка "),
                ',' if numeric => expanded.push_str(" запята́я "),
                '−' => expanded.push_str(" ми́нус "),
                '-' if !previous.is_some_and(|p| p.is_alphabetic())
                    && chars
                        .clone()
                        .find(|c| !c.is_whitespace())
                        .is_some_and(|c| c.is_ascii_digit()) =>
                {
                    expanded.push_str(" ми́нус ")
                }
                '+' => expanded.push_str(" плюс "),
                '=' => expanded.push_str(" равно́ "),
                '%' => {
                    expanded.push(' ');
                    expanded.push_str(percent);
                    expanded.push(' ');
                }
                _ => expanded.push(c),
            }
            if !c.is_whitespace() {
                percent = "проце́нтов";
            }
        }
        previous = Some(c);
    }
    expanded
}
