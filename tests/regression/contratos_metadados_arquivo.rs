// Cache de metadados dos chips de arquivo: ausência que expira, conversa retida, invalidação em curso, reconexão, ambientes separados, lotes de 64 e semeadura por listagem e leitura (porte de state/fileMetadata.test.ts).
use crate::contratos::metadados_arquivo::*;
use serde_json::{json, Value};
use std::collections::HashMap;

const ENV: &str = "environment-1";
const OUTRO: &str = "environment-2";

struct H {
    c: CacheMetadados,
    values: HashMap<String, Value>,
    negado: bool,
    agora: i64,
}

impl H {
    fn novo() -> Self {
        Self { c: CacheMetadados::novo(), values: HashMap::new(), negado: false, agora: 1_000 }
    }

    fn set(&mut self, p: &str, v: Value) {
        self.values.insert(p.into(), v);
    }

    fn ler_muitos(&mut self, leituras: &[Leitura]) -> Vec<Result<Option<Value>, String>> {
        let values = self.values.clone();
        let negado = self.negado;
        self.c.ler(leituras, self.agora, &mut |_, paths| {
            if negado {
                return Err("EnvironmentAuthorizationError".into());
            }
            Ok(paths.iter().map(|p| values.get(p).cloned()).collect())
        })
    }

    fn ler(&mut self, p: &str, env: &str, thread: Option<&str>) -> Result<Option<Value>, String> {
        self.ler_muitos(&[Leitura::nova(env, p, thread)]).remove(0)
    }

    fn semear(&mut self, rel: &str, pasta: bool) {
        self.c.lembrar_entradas(ENV, "/workspace", &[(rel.into(), pasta)], self.agora);
    }
}

#[test]
fn ausencia_montada_expira_e_entrada_conhecida_fica_na_conversa() {
    let mut h = H::novo();
    let t = Some("new-directory-thread");
    h.c.reter_conversa(ENV, "new-directory-thread");
    let path = "/home/user/games/hl1";
    h.set("/workspace/known", json!({"kind": "file", "byteLength": 5}));
    assert_eq!(h.ler(path, ENV, t), Ok(None));
    h.ler("/workspace/known", ENV, t).unwrap();
    h.set(path, json!({"kind": "directory"}));
    // Dentro dos 60 s a ausência retida ainda vale.
    assert_eq!(h.ler(path, ENV, t), Ok(None));
    h.negado = true;
    h.agora += 60_001;
    assert!(h.ler(path, ENV, t).is_err());
    h.negado = false;
    h.agora += 60_001;
    assert_eq!(h.ler(path, ENV, t), Ok(Some(json!({"kind": "directory"}))));
    assert_eq!(h.ler("/workspace/known", ENV, t), Ok(Some(json!({"kind": "file", "byteLength": 5}))));
    h.agora += 60_001;
    assert_eq!(h.c.lotes, vec![vec![path.to_string()], vec!["/workspace/known".into()], vec![path.into()], vec![path.into()]]);
}

#[test]
fn nome_com_sufixo_numerico_nao_semeia_outro_caminho() {
    let mut h = H::novo();
    h.semear("report:123", true);
    h.set("/workspace/report", json!({"kind": "file", "byteLength": 5}));
    assert_eq!(h.ler("/workspace/report", ENV, None), Ok(Some(json!({"kind": "file", "byteLength": 5}))));
    assert_eq!(h.ler("/workspace/report:123", ENV, None), Ok(Some(json!({"kind": "directory"}))));
    h.c.lembrar_arquivo(ENV, "/workspace", "/workspace/read:12:3", 100, h.agora);
    assert_eq!(h.ler("/workspace/read:12:3", ENV, None), Ok(Some(json!({"kind": "file", "byteLength": 100}))));
    assert_eq!(h.ler("/workspace/read", ENV, None), Ok(None));
    assert_eq!(h.c.lotes, vec![vec!["/workspace/report".to_string()], vec!["/workspace/read".into()]]);
}

#[test]
fn so_o_caminho_invalidado_durante_a_resposta_e_lido_de_novo() {
    let mut h = H::novo();
    h.c.reter_conversa(ENV, "in-flight-thread");
    let t = Some("in-flight-thread");
    let leituras = [Leitura::nova(ENV, "/workspace/file", t), Leitura::nova(ENV, "/workspace/unchanged", None)];
    let (prontos, mut lotes) = h.c.pedir(&leituras, h.agora);
    assert!(prontos.iter().all(Option::is_none));
    assert_eq!(lotes.len(), 1);
    // Com o pedido em curso, o arquivo muda e é invalidado.
    h.c.invalidar(ENV, "/workspace/file");
    let (feitos, repetir) = h.c.concluir(lotes.remove(0), Ok(vec![Some(json!({"kind": "file", "byteLength": 5})), Some(json!({"kind": "directory"}))]), h.agora);
    assert_eq!(feitos, vec![(1, Ok(Some(json!({"kind": "directory"}))))]);
    let repetir = repetir.expect("o caminho invalidado volta");
    assert_eq!(repetir.paths, ["/workspace/file"]);
    let (feitos, nada) = h.c.concluir(repetir, Ok(vec![Some(json!({"kind": "file", "byteLength": 10}))]), h.agora);
    assert_eq!(feitos, vec![(0, Ok(Some(json!({"kind": "file", "byteLength": 10}))))]);
    assert!(nada.is_none());
    assert_eq!(h.c.lotes, vec![vec!["/workspace/file".to_string(), "/workspace/unchanged".into()], vec!["/workspace/file".into()]]);
    assert_eq!(h.ler("/workspace/file", ENV, t), Ok(Some(json!({"kind": "file", "byteLength": 10}))));
    assert_eq!(h.c.lotes.len(), 2);
}

#[test]
fn invalidacao_fora_da_tela_espera_a_proxima_leitura() {
    let mut h = H::novo();
    h.c.reter_conversa(ENV, "offscreen-thread");
    let t = Some("offscreen-thread");
    h.ler("/workspace/file", ENV, t).unwrap();
    h.c.invalidar(ENV, "/workspace/file");
    assert_eq!(h.c.atualizar_caminho(ENV, "/workspace/file"), 1);
    assert_eq!(h.c.lotes.len(), 1);
    h.set("/workspace/file", json!({"kind": "directory"}));
    assert_eq!(h.ler("/workspace/file", ENV, t), Ok(Some(json!({"kind": "directory"}))));
    assert_eq!(h.c.lotes.len(), 2);
}

#[test]
fn invalida_o_caminho_mudado_sem_reler_os_outros() {
    let mut h = H::novo();
    h.c.reter_conversa(ENV, "changing-thread");
    let t = Some("changing-thread");
    h.set("/workspace/file", json!({"kind": "file", "byteLength": 5}));
    h.ler("/workspace/file", ENV, t).unwrap();
    h.ler("/workspace/unchanged", ENV, t).unwrap();
    let antes = h.c.lotes.len();
    h.set("/workspace/file", json!({"kind": "file", "byteLength": 10}));
    h.c.invalidar(ENV, "/workspace/file");
    assert_eq!(h.ler("/workspace/file", ENV, t), Ok(Some(json!({"kind": "file", "byteLength": 10}))));
    h.ler("/workspace/unchanged", ENV, t).unwrap();
    assert_eq!(h.c.lotes[antes..].to_vec(), vec![vec!["/workspace/file".to_string()]]);
}

#[test]
fn reconexao_descarta_o_que_a_sessao_anterior_guardou() {
    let mut h = H::novo();
    h.c.reter_conversa(ENV, "reconnected-thread");
    let t = Some("reconnected-thread");
    h.set("/workspace/file", json!({"kind": "file"}));
    h.ler("/workspace/file", ENV, t).unwrap();
    h.set("/workspace/file", json!({"kind": "directory"}));
    h.c.reconectar(ENV);
    assert_eq!(h.ler("/workspace/file", ENV, t), Ok(Some(json!({"kind": "directory"}))));
    assert_eq!(h.c.lotes.len(), 2);
}

#[test]
fn lotes_e_cache_separados_por_ambiente() {
    let mut h = H::novo();
    h.semear("known", true);
    assert_eq!(h.ler("/workspace/known", OUTRO, None), Ok(None));
    assert_eq!(h.c.lotes, vec![vec!["/workspace/known".to_string()]]);
    h.ler_muitos(&[Leitura::nova(ENV, "/workspace/new", None), Leitura::nova(OUTRO, "/workspace/new", None)]);
    assert_eq!(h.c.lotes[1..].to_vec(), vec![vec!["/workspace/new".to_string()], vec!["/workspace/new".into()]]);
}

#[test]
fn lote_que_falha_assenta_e_repete_depois_do_acesso() {
    let mut h = H::novo();
    h.negado = true;
    let r = h.ler_muitos(&[Leitura::nova(ENV, "/workspace/a", None), Leitura::nova(ENV, "/workspace/b", None)]);
    assert!(r.iter().all(|x| x.as_ref().is_err_and(|e| e == "EnvironmentAuthorizationError")));
    h.negado = false;
    h.set("/workspace/a", json!({"kind": "directory"}));
    assert_eq!(h.ler("/workspace/a", ENV, None), Ok(Some(json!({"kind": "directory"}))));
}

#[test]
fn reusa_tamanho_lido_e_normaliza_chave_do_windows() {
    let mut h = H::novo();
    h.c.lembrar_arquivo(ENV, "C:\\Workspace", "file", 100, h.agora);
    assert_eq!(h.ler("c:/workspace/file/", ENV, None), Ok(Some(json!({"kind": "file", "byteLength": 100}))));
    assert!(h.c.lotes.is_empty());
}

#[test]
fn agrupa_caminhos_e_nao_repete_chips_iguais() {
    let mut h = H::novo();
    h.set("/workspace/file", json!({"kind": "file", "byteLength": 5}));
    h.set("/workspace/folder.ts", json!({"kind": "directory"}));
    let r = h.ler_muitos(&[Leitura::nova(ENV, "/workspace/file", None), Leitura::nova(ENV, "/workspace/folder.ts", None), Leitura::nova(ENV, "/workspace/file", None)]);
    assert_eq!(h.c.lotes, vec![vec!["/workspace/file".to_string(), "/workspace/folder.ts".into()]]);
    assert_eq!(r, vec![Ok(Some(json!({"kind": "file", "byteLength": 5}))), Ok(Some(json!({"kind": "directory"}))), Ok(Some(json!({"kind": "file", "byteLength": 5})))]);
    h.ler("/workspace/file", ENV, None).unwrap();
    assert_eq!(h.c.lotes.len(), 1);
}

#[test]
fn tipo_de_pasta_da_busca_vale_mas_arquivo_achado_ainda_e_lido() {
    let mut h = H::novo();
    h.semear("folder.ts", true);
    assert_eq!(h.ler("/workspace/folder.ts", ENV, None), Ok(Some(json!({"kind": "directory"}))));
    assert!(h.c.lotes.is_empty());
    h.set("/workspace/notes.md", json!({"kind": "file", "byteLength": 2048}));
    h.semear("notes.md", false);
    assert_eq!(h.ler("/workspace/notes.md", ENV, None), Ok(Some(json!({"kind": "file", "byteLength": 2048}))));
}

#[test]
fn arquivo_listado_que_troca_pasta_ou_ausencia_e_lido_e_tamanho_conhecido_fica() {
    let mut h = H::novo();
    h.c.reter_conversa(ENV, "listed-file-thread");
    let t = Some("listed-file-thread");
    let (dir, faltando, arquivo) = ("/workspace/was-directory", "/workspace/was-missing", "/workspace/known-file");
    h.semear("was-directory", true);
    assert_eq!(h.ler(faltando, ENV, t), Ok(None));
    h.set(arquivo, json!({"kind": "file", "byteLength": 100}));
    h.ler(arquivo, ENV, t).unwrap();
    h.set(dir, json!({"kind": "file", "byteLength": 2048}));
    h.set(faltando, json!({"kind": "file", "byteLength": 4096}));
    h.semear("was-directory", false);
    h.semear("was-missing", false);
    h.semear("known-file", false);
    assert_eq!(h.ler(dir, ENV, None), Ok(Some(json!({"kind": "file", "byteLength": 2048}))));
    assert_eq!(h.ler(faltando, ENV, t), Ok(Some(json!({"kind": "file", "byteLength": 4096}))));
    assert_eq!(h.ler(arquivo, ENV, t), Ok(Some(json!({"kind": "file", "byteLength": 100}))));
    assert_eq!(h.c.lotes.concat(), vec![faltando.to_string(), arquivo.into(), dir.into(), faltando.into()]);
}

#[test]
fn divide_montagens_grandes_em_lotes_limitados_e_guarda_ausencias() {
    let mut h = H::novo();
    let leituras: Vec<Leitura> = (0..130).map(|i| Leitura::nova(ENV, &format!("/workspace/{i}"), None)).collect();
    h.ler_muitos(&leituras);
    assert_eq!(h.c.lotes.concat().len(), 130);
    assert_eq!(h.c.lotes.iter().map(Vec::len).collect::<Vec<_>>(), [64, 64, 2]);
    let n = h.c.lotes.len();
    h.ler("/workspace/0", ENV, None).unwrap();
    assert_eq!(h.c.lotes.len(), n);
}

#[test]
fn semeadura_depois_da_leitura_so_vale_sem_invalidacao_no_meio() {
    let mut h = H::novo();
    let antes = h.c.versao(ENV);
    assert!(h.c.ainda_vale(ENV, antes));
    h.c.invalidar(ENV, "/workspace/x");
    assert!(!h.c.ainda_vale(ENV, antes));
    let antes = h.c.versao(ENV);
    h.c.reconectar(ENV);
    assert!(!h.c.ainda_vale(ENV, antes));
}

#[test]
fn leitor_do_disco_le_arquivo_pasta_e_ausencia_reais() {
    let dir = std::env::temp_dir().join(format!("rz-meta-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("pasta")).unwrap();
    std::fs::write(dir.join("a.txt"), b"12345").unwrap();
    let p = |n: &str| dir.join(n).to_string_lossy().to_string();
    let r = ler_do_disco(&[p("a.txt"), p("pasta"), p("nada")]).unwrap();
    assert_eq!(r, vec![Some(json!({"kind": "file", "byteLength": 5})), Some(json!({"kind": "directory"})), None]);
    let mut c = CacheMetadados::novo();
    let v = c.ler(&[Leitura::nova(ENV, &p("a.txt"), None)], 0, &mut |_, paths| ler_do_disco(paths));
    assert_eq!(v, vec![Ok(Some(json!({"kind": "file", "byteLength": 5})))]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn alvo_do_chip_resolve_relativo_tira_posicao_e_recusa_rede() {
    assert_eq!(caminho_do_chip("src/a.ts:12:3", Some("/repo")).as_deref(), Some("/repo/src/a.ts"));
    assert_eq!(caminho_do_chip("/abs/b.md", None).as_deref(), Some("/abs/b.md"));
    assert_eq!(caminho_do_chip("file:///tmp/a%20b.txt", None).as_deref(), Some("/tmp/a b.txt"));
    assert_eq!(caminho_do_chip("relativo.ts", None), None);
    assert_eq!(caminho_do_chip("//servidor/share/x", None), None);
    assert_eq!(caminho_do_chip(&format!("/{}", "a".repeat(600)), None), None);
    assert_eq!(caminho_do_chip(r"C:\Repo\x.ts", None).as_deref(), Some(r"c:\repo\x.ts"));
}
