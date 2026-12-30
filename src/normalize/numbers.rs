//! Russian cardinal numbers and the units used in numeric expressions.
const SMALL: [&str; 20] = [
    "ноль",
    "оди́н",
    "два",
    "три",
    "четы́ре",
    "пять",
    "шесть",
    "семь",
    "во́семь",
    "де́вять",
    "де́сять",
    "оди́ннадцать",
    "двена́дцать",
    "трина́дцать",
    "четы́рнадцать",
    "пятна́дцать",
    "шестна́дцать",
    "семна́дцать",
    "восемна́дцать",
    "девятна́дцать",
];
const TENS: [&str; 10] = [
    "",
    "",
    "два́дцать",
    "три́дцать",
    "со́рок",
    "пятьдеся́т",
    "шестьдеся́т",
    "се́мьдесят",
    "во́семьдесят",
    "девяно́сто",
];
const HUNDREDS: [&str; 10] = [
    "",
    "сто",
    "две́сти",
    "три́ста",
    "четы́реста",
    "пятьсо́т",
    "шестьсо́т",
    "семьсо́т",
    "восемьсо́т",
    "девятьсо́т",
];
const GROUPS: [[&str; 3]; 4] = [
    ["", "", ""],
    ["ты́сяча", "ты́сячи", "ты́сяч"],
    ["миллио́н", "миллио́на", "миллио́нов"],
    ["миллиа́рд", "миллиа́рда", "миллиа́рдов"],
];

fn form(n: usize) -> usize {
    match (n % 100, n % 10) {
        (11..=14, _) => 2,
        (_, 1) => 0,
        (_, 2..=4) => 1,
        _ => 2,
    }
}

pub(super) fn percent(digits: &str) -> &'static str {
    let n = digits[digits.len().saturating_sub(2)..].parse().unwrap();
    ["проце́нт", "проце́нта", "проце́нтов"][form(n)]
}

pub(super) fn cardinal(digits: &str) -> String {
    // Do not discard zeroes in codes or overflow on long strings.
    if digits.starts_with('0') || digits.len() > 12 {
        return digits
            .bytes()
            .map(|b| SMALL[(b - b'0') as usize])
            .collect::<Vec<_>>()
            .join(" ");
    }
    let mut words = vec![];
    for (group, chunk) in digits.as_bytes().rchunks(3).enumerate().rev() {
        let n = chunk
            .iter()
            .fold(0usize, |acc, &b| acc * 10 + (b - b'0') as usize);
        if n == 0 {
            continue;
        }
        if n >= 100 {
            words.push(HUNDREDS[n / 100]);
        }
        let mut rest = n % 100;
        if rest >= 20 {
            words.push(TENS[rest / 10]);
            rest %= 10;
        }
        if rest != 0 {
            words.push(match (group, rest) {
                (1, 1) => "одна́",
                (1, 2) => "две",
                _ => SMALL[rest],
            });
        }
        if group != 0 {
            words.push(GROUPS[group][form(n)]);
        }
    }
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups_and_endings() {
        for (digits, spoken) in [
            ("0", "ноль"),
            ("007", "ноль ноль семь"),
            ("123", "сто два́дцать три"),
            ("11000", "оди́ннадцать ты́сяч"),
            ("21002", "два́дцать одна́ ты́сяча два"),
            ("1002003004", "оди́н миллиа́рд два миллио́на три ты́сячи четы́ре"),
            (
                "1000000000000",
                "оди́н ноль ноль ноль ноль ноль ноль ноль ноль ноль ноль ноль ноль",
            ),
        ] {
            assert_eq!(cardinal(digits), spoken);
        }
        assert_eq!(percent("111"), "проце́нтов");
        assert_eq!(percent("21"), "проце́нт");
        assert_eq!(percent("42"), "проце́нта");
    }
}
