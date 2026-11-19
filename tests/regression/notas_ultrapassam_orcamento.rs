use crate::threads::{Context, prompt_with};

// Seis notas longas ultrapassavam o limite total de contexto com a cota m?nima por nota.
#[test]
fn somar_notas_respeita_o_orcamento() {
    let marker = '\u{1F701}';
    let contexts = (1..=12)
        .map(|i| Context {
            title: format!("Nota {i}"),
            source: format!("notas/{i}.md"),
            text: marker.to_string().repeat(4_000),
        })
        .collect::<Vec<_>>();
    let prompt = prompt_with("Compare os pontos", &contexts, &[], "piloto");
    assert_eq!(prompt.matches(marker).count(), 7_500);
    for context in contexts {
        assert!(prompt.contains(&context.source));
    }
}

#[test]
fn devolve_o_espaco_de_nota_curta_sem_reduzir_a_longa_sem_necessidade() {
    let notes = [
        Context { title: "Curta".into(), source: "curta.md".into(), text: "abcdef".into() },
        Context { title: "Longa".into(), source: "longa.md".into(), text: "🜁".repeat(8_000) },
    ];
    let text = prompt_with("Leia", &notes, &[], "teste");
    assert!(text.contains("abcdef"));
    assert_eq!(text.matches('🜁').count(), 7_494);
}
