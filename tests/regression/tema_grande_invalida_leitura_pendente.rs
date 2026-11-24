// T3 #40965 (`ThemeImportDialog.browser.test.tsx`, "keeps the oversized replacement warning after a superseded …"):
// escolher um arquivo de tema grande demais enquanto outro ainda é lido mostra o aviso na hora, e a leitura antiga,
// ao terminar (bem ou mal), não troca o aviso nem o JSON; o botão volta a "Escolher arquivo".
use crate::contratos::tema_arquivo::{ERRO_LEITURA, LIMITE_BYTES, Leituras, Resultado, aviso_grande, ler};
use std::sync::Mutex;

#[test]
fn arquivo_grande_vence_a_leitura_que_estava_pendente() {
    for antiga in [Resultado::Texto { nome: "Dusk.json".into(), json: "{}".into() }, Resultado::Erro(ERRO_LEITURA.into())] {
        let mut l = Leituras::default();
        let pendente = l.comecar(900).expect("arquivo pequeno é lido");
        assert!(l.lendo(), "Lendo… com o botão desligado");
        assert_eq!(l.comecar(LIMITE_BYTES + 1), None, "o grande não é lido");
        assert!(!l.lendo(), "o botão volta a valer");
        let aviso = l.tomar().expect("o aviso aparece na hora");
        assert!(matches!(&aviso, Resultado::Erro(t) if t.starts_with("Esse arquivo tem ")), "{aviso:?}");
        assert!(!l.terminar(pendente, antiga), "a leitura antiga foi superada");
        assert_eq!(l.tomar(), None, "nada pisa no aviso");
        assert!(!l.lendo());
    }
}

#[test]
fn aviso_de_tamanho_segue_o_texto_do_t3() {
    assert_eq!(aviso_grande(LIMITE_BYTES), None, "no limite ainda lê");
    assert_eq!(
        aviso_grande(LIMITE_BYTES + 1).unwrap(),
        "Esse arquivo tem 256 KB. Arquivos de tema têm só alguns KB, então este não foi lido (limite 256 KB)."
    );
    assert!(aviso_grande(3 * 1024 * 1024).unwrap().starts_with("Esse arquivo tem 3.00 MB."));
}

#[test]
fn leitura_de_arquivo_real_confere_o_tamanho_antes_de_ler() {
    let raiz = std::env::temp_dir().join(format!("rizoma-tema-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&raiz).unwrap();
    let (pequeno, grande) = (raiz.join("Dawn.json"), raiz.join("Enorme.json"));
    std::fs::write(&pequeno, r##"{"type":"dark","colors":{"editor.background":"#101010"}}"##).unwrap();
    std::fs::write(&grande, " ".repeat(LIMITE_BYTES as usize + 1)).unwrap();
    let leituras = Mutex::new(Leituras::default());
    ler(&leituras, &pequeno);
    match leituras.lock().unwrap().tomar() {
        Some(Resultado::Texto { nome, json }) => {
            assert_eq!(nome, "Dawn.json");
            assert!(crate::tema_importado::importar_json(&json).is_ok());
        }
        outro => panic!("{outro:?}"),
    }
    ler(&leituras, &grande);
    assert!(matches!(leituras.lock().unwrap().tomar(), Some(Resultado::Erro(t)) if t.contains("não foi lido")));
    ler(&leituras, &raiz.join("sumiu.json"));
    assert_eq!(leituras.lock().unwrap().tomar(), Some(Resultado::Erro(ERRO_LEITURA.into())));
    let _ = std::fs::remove_dir_all(&raiz);
}
