//! A resposta inteira era citada mesmo com um trecho escolhido, a bolha não dizia quem falou,
//! o steer não usava o rótulo do T3 e o anexo do pedido não tinha prévia nem download.

use crate::t3::selecao::*;
use std::path::Path;

fn legado() -> Citacao {
    Citacao {
        ambiente: "a".into(),
        thread: "b".into(),
        mensagem: "c".into(),
        texto: "A quote & a newline.\n".into(),
        comentario: None,
        inicio: 0,
        fim: 21,
        prefixo: String::new(),
        sufixo: " Next.".into(),
    }
}

#[test]
fn href_legado_vai_e_volta_sem_comentario() {
    let href = "t3-citation://v1/a/b/c?text=A+quote+%26+a+newline.%0A&start=0&end=21&prefix=&suffix=+Next.";
    assert_eq!(analisar_href(href), Some(legado()));
    assert_eq!(href_da_citacao(&legado()), href);
    assert_eq!(serializar(&legado()), format!("[Assistant quote]({href})"));
}

#[test]
fn comentario_vai_e_volta_e_href_invalido_fica_de_fora() {
    let mut c = legado();
    c.comentario = Some("veja isto".into());
    let href = href_da_citacao(&c);
    assert!(href.contains("&comment=veja+isto"));
    assert_eq!(analisar_href(&href), Some(c));
    assert!(analisar_href("t3-citation://v2/a/b/c?text=quote&start=0&end=5&prefix=&suffix=").is_none());
    assert!(analisar_href("t3-citation://v1/a/b/c?text=quote&start=5&end=0&prefix=&suffix=").is_none());
    assert!(analisar_href("t3-citation://v1/a/b/c?text=quote&start=0&end=5&prefix=&suffix=&unknown=1").is_none());
    assert!(analisar_href("t3-citation://v1/a/b/c?text=a&start=0&end=1&prefix=&suffix=&text=b").is_none());
}

#[test]
fn expansao_marca_o_trecho_e_separa_o_comentario() {
    let c = citacao_da_selecao("local", "t", "t#1", "antes DEPOIS", 6, 12).unwrap();
    assert_eq!(c.texto, "DEPOIS");
    let marca = serializar(&c);
    let prompt = format!("Olhe {marca} agora");
    let exp = expandir_para_provedor(&prompt);
    assert!(exp.contains("[assistant-quote-1]"));
    assert!(!exp.contains("[Assistant quote]"));
    assert!(exp.contains("<assistant_citations>"));
    let comentada = com_comentario(c, "  revise  ").unwrap();
    assert_eq!(comentada.comentario.as_deref(), Some("revise"));
    let exp = expandir_para_provedor(&serializar(&comentada));
    assert!(exp.contains("user-authored request"));
    assert!(com_comentario(comentada, &"x".repeat(MAX_COMENTARIO + 1)).is_none());
}

#[test]
fn rotulo_corta_em_64_e_trecho_repetido_sem_contexto_nao_escolhe() {
    let mut c = legado();
    c.texto = "a".repeat(70);
    c.comentario = None;
    let rotulo = rotulo_citacao(&c);
    assert_eq!(rotulo.chars().count(), 65);
    assert!(rotulo.ends_with('…'));
    assert!(achar_trecho("abc abc", "abc", 0, 3, "", "").is_none());
    assert_eq!(achar_trecho("só esta frase única", "frase única", 0, 0, "", ""), Some((achar_inicio(), achar_inicio() + "frase única".encode_utf16().count())));
}

fn achar_inicio() -> usize {
    "só esta ".encode_utf16().count()
}

#[test]
fn responder_com_trecho_nao_leva_o_resto_da_resposta() {
    let resposta = "A primeira frase.\nA frase citada fica no meio.\nA última frase.";
    let so_trecho = texto_ao_responder("", resposta, Some("A frase citada fica no meio."));
    assert!(so_trecho.contains("A frase citada fica no meio."));
    assert!(!so_trecho.contains("A última frase."));
    assert!(!so_trecho.contains("A primeira frase."));
    let inteira = texto_ao_responder("", resposta, None);
    assert!(inteira.contains("A última frase."));
    let ini = resposta.find("A frase citada").unwrap();
    let fim = ini + "A frase citada fica no meio.".len();
    let citacao = citacao_da_selecao("local", "t", "t#3", resposta, ini, fim).unwrap();
    let marcada = responder_com_citacao("", resposta, Some(&citacao));
    assert!(marcada.contains("t3-citation://v1/"));
    assert!(!marcada.contains("A última frase."));
    assert!(texto_da_bolha(&marcada).is_empty());
}

#[test]
fn link_do_pedido_origem_steer_e_envio() {
    let link = link_do_pedido("Corrija o botão").unwrap();
    assert!(link.starts_with("rizoma://novo?prompt=Corrija%20o%20bot"));
    assert!(link_do_pedido("").is_none());
    assert!(link_do_pedido(&"a".repeat(8_001)).is_none());
    assert_eq!(rotulo_de_origem(crate::threads::Role::User, None).as_deref(), Some("Você"));
    assert_eq!(rotulo_de_origem(crate::threads::Role::Agent, None).as_deref(), Some("Agente"));
    let auto = serde_json::json!({"origem": "automacao"});
    assert_eq!(rotulo_de_origem(crate::threads::Role::User, Some(&auto)).as_deref(), Some("Automação"));
    let conv = serde_json::json!({"origem": "convidado", "convidado": "Ana"});
    assert_eq!(rotulo_de_origem(crate::threads::Role::User, Some(&conv)).as_deref(), Some("Ana (convidado)"));
    assert_eq!(rotulo_steer(false), "Steer · aguardando leitura");
    assert_eq!(rotulo_steer(true), "Conduziu o turno");
    let mut agente = crate::threads::Message { role: crate::threads::Role::Agent, text: String::new(), ok: None, ..Default::default() };
    assert!(pedido_enviando(Some(&agente)));
    agente.text = "já escreveu".into();
    assert!(!pedido_enviando(Some(&agente)));
    assert_eq!(ROTULO_PENDENTE, "Pendente");
    assert_eq!(ROTULO_ENVIANDO, "Enviando…");
}

#[test]
fn dispensa_do_comentario_e_ancora_da_barra() {
    assert!(matches!(dispensar_comentario("escape", Some("oi"), None), Dispensa::Fechar));
    assert!(matches!(dispensar_comentario("salvar", Some("  igual "), Some("igual")), Dispensa::Fechar));
    assert!(matches!(dispensar_comentario("salvar", Some(&"z".repeat(MAX_COMENTARIO + 1)), None), Dispensa::Manter));
    assert!(matches!(dispensar_comentario("salvar", Some("novo"), Some("antigo")), Dispensa::Gravar(_)));
    let (x, y) = ancora_da_barra(Caixa { x: 0.0, y: 4.0, w: 20.0, h: 10.0 }, Caixa { x: 0.0, y: 0.0, w: 200.0, h: 100.0 }, 40.0, 16.0);
    assert!(y >= 0.0 && x >= 0.0);
    let (x2, _) = ancora_da_barra(Caixa { x: 180.0, y: 40.0, w: 10.0, h: 10.0 }, Caixa { x: 0.0, y: 0.0, w: 200.0, h: 100.0 }, 40.0, 16.0);
    assert!(x2 + 40.0 <= 200.0);
    let faixas = caixa_da_selecao(Caixa { x: 10.0, y: 0.0, w: 1.0, h: 8.0 }, Caixa { x: 4.0, y: 20.0, w: 1.0, h: 8.0 }, 0.0, 100.0);
    assert!(faixas.len() >= 2);
}

#[test]
fn anexo_sai_do_texto_tem_previa_e_copia() {
    let (prosa, anexos) = separar_anexos("Olha isto\n\n[Imagem: C:/fotos/capa.png]\n\npronto");
    assert!(prosa.contains("Olha isto"));
    assert!(prosa.contains("pronto"));
    assert!(!prosa.contains("[Imagem:"));
    assert_eq!(anexos.len(), 1);
    assert_eq!(anexos[0].nome, "capa.png");
    assert!(anexos[0].imagem);
    let dir = std::env::temp_dir().join(format!("rizoma-anexo-{}", std::process::id()));
    let origem = dir.join("nota.txt");
    let destino_dir = dir.join("baixados");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&origem, "linha da prévia").unwrap();
    assert_eq!(previa_de_arquivo(&origem), "linha da prévia");
    let copiado = copiar_anexo(&origem, &destino_dir).unwrap();
    assert_eq!(std::fs::read_to_string(&copiado).unwrap(), "linha da prévia");
    assert!(copiar_anexo(Path::new("C:/nao-existe-rizoma.txt"), &destino_dir).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bolha_mostra_origem_steer_anexo_link_e_responder() {
    use crate::desktop::Desktop;
    use eframe::egui::vec2;
    use egui_kittest::{Harness, kittest::Queryable};

    let raw = serde_json::json!({
        "id": "t-selecao", "title": "Seleção", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "Roteiro diário.", "ok": true, "import_metadata": {"origem": "automacao"}},
            {"role": "user", "text": "Confira o botão.\n\n[Imagem: C:/nao/capa.png]", "ok": true},
            {"role": "agent", "text": "Feito.", "ok": true, "orientations": ["mude o título"], "pending_orientation": "espera"},
            {"role": "user", "text": "ainda vai", "ok": true, "import_metadata": {"origem": "convidado", "convidado": "Ana"}},
            {"role": "agent", "text": ""}
        ],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let mut h = Harness::builder().with_size(vec2(1100.0, 1800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-selecao");
    h.run_steps(8);
    // v0.1.7 (integração com a-estado): turnos antigos ficam recolhidos como no T3; abre a dobra antes de conferir.
    let tem_dobra = match h.query_all_by_label_contains("antigo").next() {
        Some(dobra) => { dobra.click(); true }
        None => false,
    };
    if tem_dobra {
        h.run_steps(8);
    }
    let tem = |texto: &str| h.query_all_by_label_contains(texto).next().is_some();
    assert!(tem("Você"), "a bolha da pessoa leva o rótulo Você");
    assert!(tem("Automação"));
    assert!(tem("Ana (convidado)"));
    assert!(tem("Agente"));
    assert!(tem("Copiar link do prompt"));
    assert!(tem("Baixar capa.png"));
    assert!(tem("Pré-visualizar capa.png"));
    assert!(tem("Steer · aguardando leitura"));
    assert!(tem("Conduziu o turno"));
    assert!(tem("Enviando…"));
    assert!(tem("Responder a esta resposta"));
    assert!(tem("Selecione um trecho"), "a camada de seleção fica na resposta");
}
