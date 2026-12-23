//! Diccionario personal (RF-11): reemplazos sobre el texto dictado y prompt inicial
//! para el motor de voz.

use crate::model::Replacement;

/// Lo que se quita antes de una frase que se reemplaza por un salto de línea. No
/// incluye `.` `?` `!` ni `…`, porque cierran la frase anterior (ADR 0021).
const BEFORE_LINE_BREAK: [char; 4] = [' ', ',', ';', ':'];

/// Lo que se quita después de una frase que se reemplaza por un salto de línea.
const AFTER_LINE_BREAK: [char; 6] = [' ', '.', ',', ';', ':', '…'];

/// Aplica los reemplazos del diccionario al texto.
///
/// - Busca cada `from` sin distinguir mayúsculas.
/// - Solo reemplaza la palabra o frase completa: el carácter anterior y el
///   siguiente no son letras ni números.
/// - Aplica los reemplazos en el orden de la lista, cada uno a todas sus
///   apariciones, y pone `to` tal cual.
/// - Si `to` es solo un salto de línea, o varios, quita también la puntuación y los
///   espacios que el motor de voz dejó pegados a la frase (ADR 0021).
/// - Ignora las entradas con `from` vacío.
pub fn apply(text: &str, dictionary: &[Replacement]) -> String {
    dictionary
        .iter()
        .filter(|replacement| !replacement.from.is_empty())
        .fold(text.to_string(), |text, replacement| {
            replace_phrase(&text, &replacement.from, &replacement.to)
        })
}

/// Términos del diccionario para el prompt inicial del motor de voz.
///
/// Une con `", "` los `to` que tienen al menos una letra, sin repetir y en el orden
/// de la lista. Devuelve `None` si no queda ningún término.
pub fn initial_prompt(dictionary: &[Replacement]) -> Option<String> {
    let mut terms: Vec<&str> = Vec::new();
    for replacement in dictionary {
        let term = replacement.to.as_str();
        if term.chars().any(char::is_alphabetic) && !terms.contains(&term) {
            terms.push(term);
        }
    }
    (!terms.is_empty()).then(|| terms.join(", "))
}

/// Reemplaza todas las apariciones completas de `from` en `text`.
///
/// Compara carácter por carácter sobre el texto original. Pasar todo el texto a
/// minúsculas cambiaría la longitud en bytes de algunos caracteres y desplazaría
/// los índices.
fn replace_phrase(text: &str, from: &str, to: &str) -> String {
    let line_break = is_line_break(to);
    let chars: Vec<char> = text.chars().collect();
    let pattern: Vec<char> = from.chars().collect();
    let mut result = String::with_capacity(text.len());
    let mut i = 0;

    while i < chars.len() {
        if matches_whole_at(&chars, i, &pattern) {
            if line_break {
                let kept = result.trim_end_matches(BEFORE_LINE_BREAK).len();
                result.truncate(kept);
            }
            result.push_str(to);
            i += pattern.len();
            while line_break && i < chars.len() && AFTER_LINE_BREAK.contains(&chars[i]) {
                i += 1;
            }
        } else {
            result.push(chars[i]);
            i += 1;
        }
    }
    result
}

/// Indica si el reemplazo es solo saltos de línea, como el de "punto y aparte".
fn is_line_break(to: &str) -> bool {
    !to.is_empty() && to.chars().all(|c| c == '\n')
}

/// Indica si `pattern` aparece en `chars` desde `start` como palabra o frase completa.
fn matches_whole_at(chars: &[char], start: usize, pattern: &[char]) -> bool {
    let end = start + pattern.len();
    if end > chars.len() {
        return false;
    }
    let same_text = chars[start..end]
        .iter()
        .zip(pattern)
        .all(|(&a, &b)| same_ignoring_case(a, b));
    let starts_word = start == 0 || !chars[start - 1].is_alphanumeric();
    let ends_word = end == chars.len() || !chars[end].is_alphanumeric();
    same_text && starts_word && ends_word
}

fn same_ignoring_case(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}
