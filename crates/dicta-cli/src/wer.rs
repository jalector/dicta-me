//! Error de palabras (WER) del modelo preciso (RNF-02, ADR 0027).
//!
//! Funciones puras: comparan el texto de referencia del corpus con el transcrito.

use std::iter::Sum;

/// Puerta de precisión: 15 % de error o menos con la regla [`WerRule::Dictation`].
pub const WER_GATE: f64 = 0.15;

/// Qué diferencias cuentan como error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WerRule {
    /// Solo quita mayúsculas y signos.
    Strict,
    /// La que decide RNF-02. Además pasa los enteros a palabras, quita las muletillas
    /// y junta las palabras repetidas: al dictar, quitarlas es una mejora.
    Dictation,
}

/// Errores y palabras de la referencia. Se suman para obtener el total del corpus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WerCount {
    /// Palabras cambiadas, faltantes o sobrantes.
    pub errors: usize,
    /// Palabras de la referencia.
    pub words: usize,
}

impl WerCount {
    /// Errores entre palabras: 0.15 es 15 %. Puede pasar de 1 si sobran palabras.
    pub fn rate(&self) -> f64 {
        self.errors as f64 / self.words.max(1) as f64
    }

    /// `true` si el error es de 15 % o menos.
    pub fn passes(&self) -> bool {
        self.rate() <= WER_GATE
    }
}

impl Sum for WerCount {
    fn sum<I: Iterator<Item = WerCount>>(counts: I) -> Self {
        counts.fold(WerCount::default(), |total, count| WerCount {
            errors: total.errors + count.errors,
            words: total.words + count.words,
        })
    }
}

/// Sonidos y palabras de relleno que no cuentan con [`WerRule::Dictation`].
const FILLERS: &[&str] = &[
    "e", "eh", "em", "eem", "ehm", "um", "uhm", "hm", "m", "mm", "mmm", "om", "am", "ah", "este",
];

/// Divide el texto en las palabras que se comparan con la regla `rule`.
pub fn words(text: &str, rule: WerRule) -> Vec<String> {
    let plain = plain_words(text);
    match rule {
        WerRule::Strict => plain,
        WerRule::Dictation => {
            let mut words: Vec<String> = plain
                .iter()
                .flat_map(|word| integer_to_words(word))
                .filter(|word| !FILLERS.contains(&word.as_str()))
                .collect();
            words.dedup();
            words
        }
    }
}

/// Cuenta los errores de `result` contra `reference`: la distancia de edición entre
/// las dos listas de palabras.
pub fn count_errors(reference: &str, result: &str, rule: WerRule) -> WerCount {
    let reference = words(reference, rule);
    let result = words(result, rule);

    // `row[j]`: errores entre las palabras de la referencia ya vistas y las primeras
    // `j` del resultado.
    let mut row: Vec<usize> = (0..=result.len()).collect();
    for (i, expected) in reference.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, actual) in result.iter().enumerate() {
            let changed = diagonal + usize::from(expected != actual);
            diagonal = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(diagonal + 1);
        }
    }
    WerCount {
        errors: row[result.len()],
        words: reference.len(),
    }
}

/// Minúsculas y sin signos. Los acentos se conservan.
fn plain_words(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.to_lowercase().chars().collect();
    let mut plain = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        if c.is_alphanumeric() {
            plain.push(c);
        } else if !is_thousands_separator(&chars, i) {
            plain.push(' ');
        }
    }
    plain.split_whitespace().map(str::to_owned).collect()
}

/// `true` para la coma de `1,000` y el punto de `1.000`: van después de una cifra y
/// antes de tres exactas.
fn is_thousands_separator(chars: &[char], i: usize) -> bool {
    let is_digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    matches!(chars[i], ',' | '.')
        && i > 0
        && is_digit(i - 1)
        && (1..=3).all(|offset| is_digit(i + offset))
        && !is_digit(i + 4)
}

/// Pasa a palabras un entero de 0 a 999 999. Cualquier otra palabra queda igual.
fn integer_to_words(word: &str) -> Vec<String> {
    let is_integer = word.len() <= 6 && word.bytes().all(|b| b.is_ascii_digit());
    match word.parse::<usize>() {
        Ok(number) if is_integer => spell(number).split(' ').map(str::to_owned).collect(),
        _ => vec![word.to_owned()],
    }
}

fn spell(number: usize) -> String {
    let (thousands, rest) = (number / 1_000, number % 1_000);
    let prefix = match thousands {
        0 => return spell_below_thousand(rest),
        1 => "mil".to_owned(),
        _ => format!("{} mil", shorten_one(spell_below_thousand(thousands))),
    };
    if rest == 0 {
        prefix
    } else {
        format!("{prefix} {}", spell_below_thousand(rest))
    }
}

/// Antes de «mil», «uno» pierde la o: `veintiún mil`, `treinta y un mil`.
fn shorten_one(number: String) -> String {
    if let Some(start) = number.strip_suffix("veintiuno") {
        format!("{start}veintiún")
    } else if let Some(start) = number.strip_suffix("uno") {
        format!("{start}un")
    } else {
        number
    }
}

fn spell_below_thousand(number: usize) -> String {
    const HUNDREDS: [&str; 10] = [
        "",
        "ciento",
        "doscientos",
        "trescientos",
        "cuatrocientos",
        "quinientos",
        "seiscientos",
        "setecientos",
        "ochocientos",
        "novecientos",
    ];
    match (number / 100, number % 100) {
        (0, rest) => spell_below_hundred(rest),
        (1, 0) => "cien".to_owned(),
        (hundreds, 0) => HUNDREDS[hundreds].to_owned(),
        (hundreds, rest) => format!("{} {}", HUNDREDS[hundreds], spell_below_hundred(rest)),
    }
}

fn spell_below_hundred(number: usize) -> String {
    const BELOW_THIRTY: [&str; 30] = [
        "cero",
        "uno",
        "dos",
        "tres",
        "cuatro",
        "cinco",
        "seis",
        "siete",
        "ocho",
        "nueve",
        "diez",
        "once",
        "doce",
        "trece",
        "catorce",
        "quince",
        "dieciséis",
        "diecisiete",
        "dieciocho",
        "diecinueve",
        "veinte",
        "veintiuno",
        "veintidós",
        "veintitrés",
        "veinticuatro",
        "veinticinco",
        "veintiséis",
        "veintisiete",
        "veintiocho",
        "veintinueve",
    ];
    const TENS: [&str; 7] = [
        "treinta",
        "cuarenta",
        "cincuenta",
        "sesenta",
        "setenta",
        "ochenta",
        "noventa",
    ];
    if let Some(word) = BELOW_THIRTY.get(number) {
        return (*word).to_owned();
    }
    let tens = TENS[number / 10 - 3];
    match number % 10 {
        0 => tens.to_owned(),
        unit => format!("{tens} y {}", BELOW_THIRTY[unit]),
    }
}
