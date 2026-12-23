use dicta_core::dictionary::{apply, initial_prompt};
use dicta_core::model::Replacement;

fn dictionary(pairs: &[(&str, &str)]) -> Vec<Replacement> {
    pairs
        .iter()
        .map(|(from, to)| Replacement {
            from: (*from).to_string(),
            to: (*to).to_string(),
        })
        .collect()
}

#[test]
fn rf11_replaces_whole_phrase_ignoring_case() {
    let dictionary = dictionary(&[("punto y aparte", "\n"), ("dicta mi", "dicta-me")]);

    assert_eq!(
        apply("Instala Dicta mi, punto y aparte", &dictionary),
        "Instala dicta-me\n"
    );
    assert_eq!(
        apply("PUNTO Y APARTE Hola. Punto Y Aparte", &dictionary),
        "\nHola.\n"
    );
}

#[test]
fn rf11_matches_accented_phrases_ignoring_case() {
    let dictionary = dictionary(&[("ñandú rápido", "Ñandú Rápido")]);

    assert_eq!(
        apply(
            "ÁÑ: el ÑANDÚ RÁPIDO corre y el ñandú rápido salta",
            &dictionary
        ),
        "ÁÑ: el Ñandú Rápido corre y el Ñandú Rápido salta"
    );
}

#[test]
fn rf11_does_not_replace_inside_other_words() {
    let dictionary = dictionary(&[("mi", "MI"), ("dos", "2")]);

    assert_eq!(
        apply("mira mi camino, amigo mi", &dictionary),
        "mira MI camino, amigo MI"
    );
    assert_eq!(apply("dos2 dos ados", &dictionary), "dos2 2 ados");
}

#[test]
fn rf11_applies_replacements_in_list_order() {
    let forward = dictionary(&[("uno", "dos"), ("dos", "tres")]);
    let backward = dictionary(&[("dos", "tres"), ("uno", "dos")]);

    assert_eq!(apply("uno, uno", &forward), "tres, tres");
    assert_eq!(apply("uno, uno", &backward), "dos, dos");
}

#[test]
fn rf11_line_break_removes_attached_punctuation() {
    let dictionary = dictionary(&[("punto y aparte", "\n")]);
    let rows = [
        // El punto cierra la frase anterior y se conserva.
        ("Hola. Punto y aparte. Adiós", "Hola.\nAdiós"),
        // La coma la puso Whisper porque creyó que la frase continuaba.
        ("Hola, punto y aparte, adiós", "Hola\nadiós"),
        ("¿Vienes? Punto y aparte. Avisa", "¿Vienes?\nAvisa"),
        ("Hola. Punto y aparte.", "Hola.\n"),
    ];

    for (text, expected) in rows {
        assert_eq!(apply(text, &dictionary), expected, "{text}");
    }
}

#[test]
fn rf11_consecutive_line_breaks_are_kept() {
    let single = dictionary(&[("punto y aparte", "\n")]);
    let double = dictionary(&[("párrafo nuevo", "\n\n")]);

    assert_eq!(
        apply("Hola. Punto y aparte, punto y aparte. Adiós", &single),
        "Hola.\n\nAdiós"
    );
    assert_eq!(
        apply("Hola. Párrafo nuevo. Adiós", &double),
        "Hola.\n\nAdiós"
    );
}

#[test]
fn rf11_other_replacements_keep_punctuation() {
    let dictionary = dictionary(&[
        ("dicta mi", "dicta-me"),
        ("coma", ","),
        // Lleva un salto, pero no es solo un salto: se pone tal cual.
        ("firma", "Saludos,\nAna"),
    ]);

    assert_eq!(
        apply("Abre, dicta mi, por favor.", &dictionary),
        "Abre, dicta-me, por favor."
    );
    assert_eq!(apply("Uno, coma, dos", &dictionary), "Uno, ,, dos");
    assert_eq!(
        apply("Gracias. Firma.", &dictionary),
        "Gracias. Saludos,\nAna."
    );
}

#[test]
fn rf11_ignores_empty_phrases() {
    let dictionary = dictionary(&[("", "x"), ("hola", "adiós")]);

    assert_eq!(apply("hola mundo", &dictionary), "adiós mundo");
    assert_eq!(apply("", &dictionary), "");
}

#[test]
fn rf11_builds_initial_prompt_from_terms_with_letters() {
    let spec_example = dictionary(&[("punto y aparte", "\n"), ("dicta mi", "dicta-me")]);
    let repeated = dictionary(&[
        ("coma", ","),
        ("dicta mi", "dicta-me"),
        ("tauri dos", "Tauri 2"),
        ("dicta me", "dicta-me"),
        ("cuarenta y dos", "42"),
    ]);

    assert_eq!(initial_prompt(&spec_example), Some("dicta-me".to_string()));
    assert_eq!(
        initial_prompt(&repeated),
        Some("dicta-me, Tauri 2".to_string())
    );
}

#[test]
fn rf11_returns_no_prompt_for_empty_dictionary() {
    let without_letters = dictionary(&[("punto y aparte", "\n"), ("coma", ",")]);

    assert_eq!(initial_prompt(&[]), None);
    assert_eq!(initial_prompt(&without_letters), None);
}
