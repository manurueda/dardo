//! The number of a paper that says who somebody is: with it and a name, somebody else signs for them.

use std::sync::LazyLock;

use dardo_text::pattern::{IGNORE_CASE, Pattern, group};
use dardo_text::text::digit_value;

/// The words for such a paper and for its number, in the languages that Dardo hears.
const PAPERS: &[&str] = &[
    // English
    r"passport|\bid(?:entity)? (?:card|number|document)\b|\bnational id\b|driv(?:ing|er['’]?s?) licen[cs]e",
    r"social security (?:number|no|card|is)\b|national insurance (?:number|no)\b|\btax (?:id|number)\b",
    // Spanish
    r"pasaporte|documento (?:nacional )?de identidad|carn[eé]t? de (?:identidad|conducir)|\bc[eé]dula\b",
    r"(?:permiso|licencia) de conduc|n[uú]mero (?:fiscal|de afiliaci[oó]n)",
    r"n[uú]mero de (?:la )?seguridad social|seguridad social es\b|\b(?:mi|tu|su|el|del) (?:dni|nie|nif)\b",
    // French
    r"passeport|(?:carte|pièce) (?:nationale )?d['’]identité|permis de conduire|num[ée]ro (?:fiscal|de sécu)",
    // German
    r"reisepass|passnummer|personalausweis|ausweisnummer|führerschein",
    r"steuer-?(?:nummer|id\b|identifikation)|(?:sozial|renten)versicherungsnummer",
    // Italian. In Spanish "patente" is what an invention gets.
    r"passaporto|carta d['’]identità|codice fiscale|patente di guida|\b(?:mia|sua|della) patente\b",
    // Portuguese
    r"passaporte|cart[ãa]o de cidad[ãa]o|bilhete de identidade|carteira de (?:identidade|motorista|habilitação)",
    r"carta de condução|\bcpf\b|\bcontribuinte\b|número (?:da|de) segurança social",
    // Dutch
    r"paspoort|identiteits(?:kaart|bewijs)|rijbewijs|burgerservicenummer|sofinummer|\bbsn\b|fiscaal nummer",
    // Polish
    r"paszport|dow[oó]d\w* osobist|\bpesel\b|praw(?:o|a|em) jazdy|numer podatkow",
    // Greek
    "διαβατ[ηή]ρ|ταυτ[οό]τητ|(?:δίπλωμα|άδεια) οδήγησης|αφμ|αμκα",
    // Arabic
    "جواز (?:ال)?سفر|(?:بطاقة|رقم) (?:ال)?هوية|الرقم (?:القومي|الوطني|الضريبي)|رخصة (?:ال)?قيادة|رقم الضمان الاجتماعي",
    // Japanese, Korean
    "パスポート|旅券|免許証|身分証|マイナンバー|個人番号|在留カード|保険証|年金番号",
    "여권|주민 ?등록|신분증|운전 ?면허|외국인 ?등록|납세자 ?번호|사회보장 ?번호",
    // Chinese (simplified, traditional)
    "护照|護照|身份[证證]|身分證|[驾駕]照|驾驶证|駕駛執照|[纳納][税稅]人|[税稅][号號]|社保[号號]|社[会會]保障[号號]",
    // Vietnamese
    "hộ chiếu|căn cước|chứng minh (?:nhân dân|thư)|bằng lái|giấy phép lái xe|mã số thuế|số bảo hiểm xã hội",
];
/// Short for one. In small letters some of these are words: "nie" is never in German, and "dni" are days in Polish.
const SHORT: &str = r"\b(?:DNI|NIE|NIF|SSN|CPF|CNH|CNI|NIP|NISS|NUSS|CCCD|CMND)\b";
/// The fewest digits of such a number.
const DIGITS: usize = 5;

/// Whether the number of such a paper is in it. When it runs out is no secret, nor where it lies.
pub fn holds_an_identity(text: &str) -> bool {
    has_a_spanish_one(text) || names_a_paper(text) && has_a_number(text)
}

fn names_a_paper(text: &str) -> bool {
    static NAMES: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(&PAPERS.join("|"), IGNORE_CASE));
    static IN_SHORT: LazyLock<Pattern> = LazyLock::new(|| Pattern::plain(SHORT));
    NAMES.is_in(text) || IN_SHORT.is_in(text)
}

fn has_a_number(text: &str) -> bool {
    static DATE: LazyLock<Pattern> = LazyLock::new(|| {
        let day_first = r"\d{1,2}[./ -] ?\d{1,2}[./ -] ?(?:\d{4}|\d{2})";
        let year_first = r"\d{4}[./ -]\d{1,2}[./ -]\d{1,2}";
        Pattern::plain(&format!(
            r"(?<!\d)(?<!\d[./ -])(?:{day_first}|{year_first})(?![./ -]?\d)"
        ))
    });
    static NUMBER: LazyLock<Pattern> = LazyLock::new(|| {
        let more = DIGITS - 1;
        Pattern::plain(&format!(r"\d(?:[ .\u{{a0}}-]?\d){{{more},}}"))
    });
    let text = DATE.replace(text, |_| " ".into());
    // Letters can stand between the digits: "C01X00T47".
    let has_as_many = |word: &str| word.chars().filter_map(digit_value).count() >= DIGITS;
    NUMBER.is_in(&text) || text.split_whitespace().any(has_as_many)
}

/// In Spain its last letter is a check of the others, so it needs no word beside it: "12.345.678-Z", "X1234567L".
fn has_a_spanish_one(text: &str) -> bool {
    static SHAPE: LazyLock<Pattern> = LazyLock::new(|| {
        let shape = r"(?<![a-z0-9])([xyz]?)[ .-]?([0-9](?:[ .]?[0-9]){6,7})[ .-]?([a-z])(?![a-z0-9])";
        Pattern::new(shape, IGNORE_CASE)
    });
    let without = SHAPE.replace(text, |found| {
        match is_checked(group(found, 1), group(found, 2), group(found, 3)) {
            true => String::new(),
            false => group(found, 0).into(),
        }
    });
    without != text
}

fn is_checked(before: &str, number: &str, last: &str) -> bool {
    const LETTERS: &str = "TRWAGMYFPDXBNJZSQVHLCKE";
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    // Whoever is not from there has a letter in the place of the first digit. Before eight digits it is a word: "y".
    let first = match (digits.len(), before.to_ascii_uppercase().as_str()) {
        (8, _) | (7, "X") => "",
        (7, "Y") => "1",
        (7, "Z") => "2",
        _ => return false,
    };
    let number: Option<usize> = format!("{first}{digits}").parse().ok();
    let letter = number.and_then(|number| LETTERS.chars().nth(number % LETTERS.len()));
    letter.is_some_and(|letter| last.eq_ignore_ascii_case(&letter.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_of_an_identity_document_is_a_secret() {
        for text in [
            // The letter alone says what it is.
            "12345678Z",
            "Nora 12345678z",
            "12.345.678-Z",
            "12 345 678 Z",
            "Theo y 12345678Z, los dos",
            "X1234567L",
            "x-1234567-l",
            "Y1234567X",
            "Z 1.234.567 R",
            // With the word for it, in every language that Dardo hears.
            "My passport is XDB012345",
            "Her ID card says 0123 45678",
            "Social security number: 123-45-6789",
            "Mi DNI es 1234 5678",
            "mi nie es el 1234567",
            "El pasaporte de Theo: PAA123456",
            "Mon passeport : 12AB34567",
            "Meine Ausweisnummer ist L01X00T47",
            "Mein Führerschein: B0720345612",
            "Il mio codice fiscale è RSSMRA85T10A562S",
            "O meu cartão de cidadão é 12345678",
            "Mijn rijbewijs is 5123456789",
            "Mój PESEL to 85010112345",
            "Το διαβατήριό μου είναι ΑΝ1234567",
            "رقم جواز السفر 123456789",
            "パスポートはTR1234567です",
            "여권 번호는 M12345678",
            "我的护照是 E12345678",
            "Hộ chiếu của tôi là B1234567",
        ] {
            assert!(holds_an_identity(text), "{text}");
        }
    }

    #[test]
    fn what_only_looks_like_one_is_none() {
        for text in [
            // With another letter it is something else.
            "12345678A",
            "X1234567A",
            "12345678",
            "1234567L",
            // A telephone, a postcode, an order, a time.
            "Nora: 600 111 222",
            "The studio is in 28013 Madrid",
            "Order 20314455 b",
            "The 10:45 to Riverside, platform 12",
            // Of such a paper: when it runs out, where it lies, how it ends.
            "My passport runs out on 12/05/2031",
            "Mein Reisepass läuft am 12.05.2031 ab",
            "El DNI caduca el 2031-05-12",
            "My passport runs out on 12 05 2031.",
            "El pasaporte acaba en 4417",
            "The driving licence is in the blue folder",
            // Words of another language.
            "Ruf sie nie unter 0151 234567 an",
            "Przyjeżdża na 3 dni, telefon 601 234 567",
            "",
        ] {
            assert!(!holds_an_identity(text), "{text}");
        }
    }
}
