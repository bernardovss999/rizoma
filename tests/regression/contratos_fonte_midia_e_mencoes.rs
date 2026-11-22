// Fonte de mídia (direta, workspace, indisponível), menções de modelo no compositor e texto traduzível de erro.
// Porte de mediaSource.test.ts, composerModelMentions.test.ts e errors/translatable.
use crate::contratos::busca_modelos::ModeloBuscavel;
use crate::contratos::edicao_pr_e_midia::RefMidia;
use crate::contratos::fonte_midia_e_mencoes::*;
use serde_json::json;

#[test]
fn fonte_de_midia() {
    let f = resolve_media_source("https://x.com/v/meu%20clipe.mp4?a=1", Some("t1"), None, None, false).unwrap();
    assert_eq!((f.tipo, f.mime.as_str(), f.nome.as_str()), ("video", "video/mp4", "meu clipe.mp4"));
    assert_eq!(f.acesso, AcessoMidia::Direto("https://x.com/v/meu%20clipe.mp4?a=1".into()));
    assert!(resolve_media_source("https://x.com/sem-extensao", Some("t1"), None, None, false).is_none());
    assert_eq!(resolve_media_source("https://x.com/sem-extensao", Some("t1"), None, None, true).unwrap().mime, "image/*");
    assert!(resolve_media_source("/tmp/som.mp3", Some("t1"), None, None, true).is_none(), "áudio não vira mídia");
    let f = resolve_media_source("/repo/img/a.png", Some("t1"), Some("/repo"), None, false).unwrap();
    assert_eq!(f.referencia, Some(RefMidia::Arquivo { caminho: "/repo/img/a.png".into(), relativo: Some("img/a.png".into()) }));
    assert_eq!(f.acesso, AcessoMidia::Ambiente { conversa: "t1".into(), caminho: "/repo/img/a.png".into(), so_host: false });
    let f = resolve_media_source("qualquer", Some("t1"), Some("/repo"), Some("/repo/b.webm"), false).unwrap();
    assert_eq!((f.tipo, f.nome.as_str()), ("video", "b.webm"));
    let f = resolve_media_source("/tmp/clip.mp4", None, None, None, false).unwrap();
    assert_eq!(f.acesso, AcessoMidia::Indisponivel);
    let f = resolve_media_source("/tmp/clip.mp4#t=2", Some("t1"), None, None, false).unwrap();
    assert_eq!(f.fragmento, "#t=2");
}

fn modelo(driver: &str, nome: &str) -> ModeloBuscavel {
    ModeloBuscavel { driver_kind: driver.into(), provider_display_name: driver.into(), name: nome.into(), short_name: None, sub_provider: None, is_favorite: false }
}

#[test]
fn mencoes_de_modelo() {
    let cands = [("traex", "gpt"), ("opencode", "traex-gpt"), ("claude", "opus")];
    let rank = |q: &str| {
        let mut r: Vec<String> = rank_composer_model_mentions(&cands, q, |(d, n)| modelo(d, &format!("{n} 6.1"))).into_iter().map(|(d, n)| format!("{d}:{n}")).collect();
        r.sort();
        r
    };
    assert!(rank("").is_empty() && rank("g").is_empty(), "@ sozinho ou uma letra não casa");
    assert_eq!(rank("gpt"), ["opencode:traex-gpt", "traex:gpt"]);
    assert_eq!(rank("opencode:traex"), ["opencode:traex-gpt"]);
    assert_eq!(rank("opencode/gpt"), ["opencode:traex-gpt"]);
    assert_eq!(rank("opencode-gpt"), ["opencode:traex-gpt"]);
    assert_eq!(rank("zzz"), Vec::<String>::new());
    assert_eq!(format_composer_model_mention("codex", "gpt-5"), "model:codex/gpt-5");
    let texto = "use (model:codex/gpt-5.1). e model:claude_2/opus[1m]] mas xmodel:a/b não";
    let m = collect_composer_model_mentions(texto);
    assert_eq!(m.iter().map(|m| format!("{}/{}", m.instancia, m.modelo)).collect::<Vec<_>>(), ["codex/gpt-5.1", "claude_2/opus[1m]"]);
    assert_eq!(&texto[m[0].inicio..m[0].fim], "model:codex/gpt-5.1");
    assert_eq!(m[0].fonte, "model:codex/gpt-5.1");
    assert!(collect_composer_model_mentions("sem menção").is_empty());
    assert!(collect_composer_model_mentions("model:1abc/x").is_empty());
}

#[test]
fn texto_traduzivel_do_erro() {
    let e = json!({"message": "Failed", "i18nMessage": ["Falhou.", "Tente de novo."]});
    assert_eq!(error_display_message(&e).as_deref(), Some("Falhou. Tente de novo."));
    assert_eq!(error_display_message(&json!({"message": "  "})), None);
    assert_eq!(error_display_message(&json!({"message": "só isso"})).as_deref(), Some("só isso"));
    assert_eq!(error_display_message(&json!("texto")), None);
    assert_eq!(thrown_error_message(&json!({"message": ""})).as_deref(), Some(""));
    assert_eq!(thrown_error_message(&json!(1)), None);
    assert_eq!(error_i18n_message(&json!({"i18nMessage": ["a", 2]})), None);
    assert_eq!(detail_from_error(&e), ("Failed".to_string(), Some(vec!["Falhou.".to_string(), "Tente de novo.".to_string()])));
}
