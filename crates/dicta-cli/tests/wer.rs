//! Pruebas del error de palabras y del armado de los audios del corpus (RNF-02).

use dicta_cli::corpus::{Clip, join_clips, spread};
use dicta_cli::wer::{WerCount, WerRule, count_errors, words};

fn dictation(text: &str) -> String {
    words(text, WerRule::Dictation).join(" ")
}

fn strict(text: &str) -> String {
    words(text, WerRule::Strict).join(" ")
}

#[test]
fn rnf02_counts_changed_missing_and_extra_words() {
    let reference = "la casa de mi abuela";
    let count = |result| count_errors(reference, result, WerRule::Strict);

    assert_eq!(
        count("la casa de mi abuela"),
        WerCount {
            errors: 0,
            words: 5
        }
    );
    assert_eq!(count("la cosa de mi abuela").errors, 1);
    assert_eq!(count("la casa de abuela").errors, 1);
    assert_eq!(count("la casa grande de mi abuela").errors, 1);
    assert_eq!(count("una casa mi abuela querida").errors, 3);
    assert_eq!(count("").errors, 5);
    assert_eq!(
        count_errors("", "hola", WerRule::Strict),
        WerCount {
            errors: 1,
            words: 0
        }
    );

    // El total divide todos los errores entre todas las palabras: no promedia audios.
    let total: WerCount = [
        WerCount {
            errors: 17,
            words: 50,
        },
        WerCount {
            errors: 0,
            words: 50,
        },
    ]
    .into_iter()
    .sum();
    assert_eq!(total.rate(), 0.17);
    assert!(total.passes());
    assert!(
        !WerCount {
            errors: 171,
            words: 1_000
        }
        .passes()
    );
}

#[test]
fn rnf02_ignores_case_and_punctuation_but_not_accents() {
    for rule in [WerRule::Strict, WerRule::Dictation] {
        assert_eq!(words("¿Qué sería?", rule), ["qué", "sería"]);
        assert_eq!(
            count_errors("qué sería de mí", "¡Qué sería, de mí!", rule).errors,
            0
        );
        assert_eq!(count_errors("qué sería", "que seria", rule).errors, 2);
    }
}

#[test]
fn rnf02_dictation_rule_ignores_fillers_repeats_and_digits() {
    assert_eq!(dictation("um las nubes este"), "las nubes");
    assert_eq!(dictation("son son son"), "son");
    assert_eq!(dictation("hay 3 personas"), "hay tres personas");
    // Las muletillas se quitan antes de juntar las repetidas.
    assert_eq!(dictation("una eh una casa"), "una casa");
    assert_eq!(
        count_errors(
            "eh hay hay tres este personas",
            "Hay 3 personas.",
            WerRule::Dictation
        ),
        WerCount {
            errors: 0,
            words: 3
        }
    );
}

#[test]
fn rnf02_strict_rule_counts_fillers() {
    assert_eq!(strict("Um, las nubes, este"), "um las nubes este");
    assert_eq!(strict("son son 3"), "son son 3");
    assert_eq!(
        count_errors("um las nubes este", "Las nubes.", WerRule::Strict),
        WerCount {
            errors: 2,
            words: 4
        }
    );
}

#[test]
fn rnf02_converts_integers_to_spanish_words() {
    for (digits, spelled) in [
        ("0", "cero"),
        ("1", "uno"),
        ("16", "dieciséis"),
        ("22", "veintidós"),
        ("30", "treinta"),
        ("31", "treinta y uno"),
        ("100", "cien"),
        ("101", "ciento uno"),
        ("555", "quinientos cincuenta y cinco"),
        ("1,000", "mil"),
        ("1.000", "mil"),
        ("1985", "mil novecientos ochenta y cinco"),
        ("21000", "veintiún mil"),
        ("31,001", "treinta y un mil uno"),
        ("101000", "ciento un mil"),
        (
            "999,999",
            "novecientos noventa y nueve mil novecientos noventa y nueve",
        ),
    ] {
        assert_eq!(dictation(digits), spelled, "{digits}");
    }
    // Fuera de rango, con decimales o mezclado con letras no es un entero.
    assert_eq!(dictation("1,000,000"), "1000000");
    assert_eq!(dictation("3.5"), "tres cinco");
    assert_eq!(dictation("mp3"), "mp3");
}

/// Fragmento de `seconds` segundos con todas sus muestras en 0.5.
fn clip(id: &str, speaker: &str, seconds: f32) -> Clip {
    Clip {
        id: id.to_owned(),
        speaker: speaker.to_owned(),
        text: format!("texto {id}"),
        samples: vec![0.5; (seconds * 16_000.0) as usize],
    }
}

#[test]
fn rnf02_joins_clips_of_one_speaker_up_to_24_seconds() {
    let audios = join_clips(vec![
        clip("b_1", "b", 2.0),
        clip("a_3", "a", 0.1),
        clip("a_1", "a", 10.0),
        // 10 + 0.4 + 13.6 = 24 s exactos: todavía cabe.
        clip("a_2", "a", 13.6),
        clip("c_1", "c", 30.0),
        clip("c_2", "c", 1.0),
    ]);

    let ids: Vec<&str> = audios.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["a_1", "a_3", "b_1", "c_1", "c_2"]);
    assert_eq!(audios[0].text, "texto a_1 texto a_2");

    let samples = &audios[0].audio.samples;
    assert_eq!(samples.len(), 24 * 16_000);
    assert!(samples[160_000..166_400].iter().all(|s| *s == 0.0));
    assert_eq!((samples[159_999], samples[166_400]), (0.5, 0.5));
}

#[test]
fn rnf02_limit_spreads_over_the_corpus() {
    let items: Vec<usize> = (0..10).collect();

    assert_eq!(spread(items.clone(), 5), [0, 2, 4, 6, 8]);
    assert_eq!(spread(items.clone(), 3), [0, 3, 6]);
    assert_eq!(spread(items.clone(), 1), [0]);
    assert_eq!(spread(items.clone(), 10), items);
    assert_eq!(spread(items.clone(), 40), items);
}
