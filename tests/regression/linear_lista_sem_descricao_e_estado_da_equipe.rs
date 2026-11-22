// Porte de LinearIssueTracker.test.ts do T3: a lista do Linear filtra equipe/estado/responsável sem pedir descrição, a chave vai como está e fora da linha de comando, limite de uso devolve o reinício e mover de estado só usa estado da própria equipe.
use crate::contratos::issues::Category;
use crate::contratos::linear_api::*;
use serde_json::json;

fn estado_no(nome: &str, tipo: &str, pos: f64) -> serde_json::Value {
    json!({ "id": format!("st_{}", nome.to_lowercase()), "name": nome, "type": tipo, "position": pos })
}

#[test]
fn filtro_da_lista_junta_atribuidas_a_mim_responsavel_e_etiquetas() {
    let f = filtro_lista("ENG", EstadoLista::Abertas, Some("julius"), &["Bug".into()], Some("theo"));
    assert_eq!(
        f,
        json!({
            "team": { "key": { "eq": "ENG" } },
            "state": { "type": { "nin": ["completed", "canceled", "duplicate"] } },
            "assignee": { "displayName": { "eq": "julius" } },
            "and": [
                { "assignee": { "displayName": { "eq": "theo" } } },
                { "labels": { "some": { "name": { "eq": "Bug" } } } }
            ]
        })
    );
    assert!(!doc_issues().contains("description"), "a lista não pede o corpo");
    assert!(doc_issue().contains("description"));
    assert_eq!(filtro_lista("ENG", EstadoLista::Todas, None, &[], None), json!({ "team": { "key": { "eq": "ENG" } } }));
}

#[test]
fn chave_vai_como_esta_pela_entrada_padrao() {
    let corpo = corpo(&doc_viewer(), json!({}));
    let cfg = config_curl(" lin_api_stored ", API_URL, &corpo);
    assert!(cfg.contains("header = \"Authorization: lin_api_stored\""), "sem Bearer");
    assert!(cfg.contains("url = \"https://api.linear.app/graphql\""));
    assert!(cfg.contains("data-binary = \"{\\\"query\\\":"), "o corpo vai escapado no arquivo de opções");
    assert!(matches!(pedir(None, &corpo), Err(ErroLinear::SemAutorizacao(_))), "sem chave nem tenta a rede");
}

#[test]
fn resposta_com_limite_erro_de_autorizacao_e_dados() {
    let limite = "HTTP/2 429\r\ncontent-type: application/json\r\nx-ratelimit-requests-reset: 4102444800000\r\n\r\n{\"errors\":[{\"message\":\"Rate limited\"}]}";
    assert_eq!(ler_resposta(limite), Err(ErroLinear::Limite { tentar_em: Some(4_102_444_800_000) }));
    let negado = "HTTP/2 400\r\n\r\n{\"errors\":[{\"message\":\"Authentication required\",\"extensions\":{\"code\":\"AUTHENTICATION_ERROR\"}}]}";
    assert!(matches!(ler_resposta(negado), Err(ErroLinear::SemAutorizacao(_))));
    let ok = "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\n\r\n{\"data\":{\"viewer\":{\"name\":\"julius\"}}}";
    assert_eq!(ler_resposta(ok).unwrap()["viewer"]["name"], "julius");
    assert!(matches!(ler_resposta("HTTP/2 502\r\n\r\n<html>"), Err(ErroLinear::Falhou(_))));
}

#[test]
fn pagina_vira_fichas_com_estado_e_cursor() {
    let dados = json!({ "issues": {
        "nodes": [
            { "identifier": "ENG-2", "title": "Feito", "url": "https://linear.app/acme/issue/ENG-2/feito", "state": { "name": "Done", "type": "completed" }, "team": { "key": "ENG" }, "createdAt": "2026-07-01T00:00:00.000Z", "updatedAt": "2026-07-03T00:00:00.000Z" },
            { "identifier": "ENG-1", "title": "Andando", "url": "https://linear.app/acme/issue/ENG-1", "state": { "name": "In Progress", "type": "started" }, "team": { "key": "ENG" } },
            { "identifier": "ENG-3", "title": "Largado", "url": "https://linear.app/acme/issue/ENG-3", "state": { "name": "Won't fix", "type": "canceled" }, "team": { "key": "ENG" } }
        ],
        "pageInfo": { "hasNextPage": true, "endCursor": "cur_2" }
    }});
    let (fichas, cursor) = pagina(&dados);
    assert_eq!(cursor.as_deref(), Some("cur_2"));
    let resumo: Vec<(&str, Category, &str)> = fichas.iter().map(|f| (f.key.as_str(), f.category, f.state.as_str())).collect();
    assert_eq!(resumo, [("ENG-2", Category::Closed, "Done"), ("ENG-1", Category::Open, "In Progress"), ("ENG-3", Category::Closed, "Won't fix (cancelada)")]);
    assert_eq!((fichas[0].tracker.as_str(), fichas[0].scope.as_str(), fichas[0].workspace.as_str()), ("linear", "ENG", "acme"));
    assert_eq!(fichas[0].updated_ms, 1_783_036_800_000);
    let mut lista = vec![fichas[1].clone()];
    lista[0].title = "Antigo".into();
    assert_eq!(importar(&mut lista, fichas), 2);
    assert_eq!(lista[0].title, "Andando");
}

#[test]
fn mover_de_estado_so_com_estado_da_equipe() {
    let estados = [estado_no("Canceled", "canceled", 3.0), estado_no("Done", "completed", 2.0), estado_no("Todo", "unstarted", 1.0)];
    assert!(escolher_estado("ENG", &estados, "OPS-3", "Done").unwrap_err().contains("OPS"));
    assert_eq!(escolher_estado("ENG", &estados, "ENG-1", "Canceled").unwrap(), "st_canceled");
    assert_eq!(escolher_estado("ENG", &estados, "ENG-1", "todo").unwrap(), "st_todo");
    assert!(escolher_estado("ENG", &estados, "ENG-1", "closed").unwrap_err().contains("não tem estado \"closed\""));
    assert_eq!(estado_concluido(&estados, "completed").as_deref(), Some("Done"));
}

#[test]
fn cofre_passa_a_chave_pela_entrada_e_usa_a_dpapi_do_usuario() {
    assert!(script_cofre(true).contains("Protect($b,$null,'CurrentUser')"));
    assert!(script_cofre(true).contains("[Console]::In.ReadToEnd()"));
    assert!(script_cofre(false).contains("Unprotect"));
    let pasta = std::env::temp_dir().join(format!("rizoma-linear-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    assert!(!esquecer_chave(&pasta), "nada guardado");
    assert_eq!(arquivo_do_cofre(&pasta).file_name().unwrap(), "linear-chave.dpapi");
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn escrita_no_linear_usa_a_mutacao_e_o_estado_certo() {
    use crate::contratos::issues_servico::OperacaoGh;
    let estados = [estado_no("Canceled", "canceled", 3.0), estado_no("Done", "completed", 2.0), estado_no("Todo", "unstarted", 1.0)];
    let (doc, vars) = pedido_de_escrita("ENG", "ENG-1", &OperacaoGh::Fechar, &estados).unwrap();
    assert_eq!((doc, vars), (DOC_ATUALIZAR, json!({ "id": "ENG-1", "input": { "stateId": "st_done" } })));
    assert_eq!(pedido_de_escrita("ENG", "ENG-1", &OperacaoGh::FecharNaoPlanejada, &estados).unwrap().1["input"]["stateId"], "st_canceled");
    assert_eq!(pedido_de_escrita("ENG", "ENG-1", &OperacaoGh::Reabrir, &estados).unwrap().1["input"]["stateId"], "st_todo");
    assert!(pedido_de_escrita("ENG", "OPS-1", &OperacaoGh::Fechar, &estados).unwrap_err().contains("OPS"));
    let (doc, vars) = pedido_de_escrita("ENG", "ENG-1", &OperacaoGh::Comentar(" Reproduzi ".into()), &[]).unwrap();
    assert_eq!((doc, vars), (DOC_COMENTAR, json!({ "input": { "issueId": "ENG-1", "body": "Reproduzi" } })));
    assert!(pedido_de_escrita("ENG", "ENG-1", &OperacaoGh::Editar { title: " ".into(), body: String::new() }, &[]).is_err());
    assert!(matches!(escrever(None, "ENG-1", &OperacaoGh::Comentar("x".into())), Err(ErroLinear::SemAutorizacao(_))));
}
