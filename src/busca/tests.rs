//! Testes de `busca`.

use super::*;

#[test]
fn termos_sem_acento_sem_palavras_comuns_e_com_radical() {
    assert_eq!(terms("As integrações com o WhatsApp não funcionam"), vec!["integracao", "whatsapp", "funcionam"]);
    assert_eq!(terms("Padarias, cafés e PÃES"), vec!["padaria", "cafe", "paes"]);
    assert_eq!(stem("lojas"), "loja");
    assert_eq!(stem("visualmente"), "visual");
    assert!(terms("de o a 2026 e").is_empty());
}

fn sample() -> (PathBuf, Index) {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("rizoma-busca-{}-{}-{n}", std::process::id(), crate::threads::now_ms()));
    let vault = root.join("vault");
    let mem = root.join("mem");
    fs::create_dir_all(vault.join("clientes")).unwrap();
    fs::create_dir_all(mem.join("p").join("notes")).unwrap();
    fs::create_dir_all(vault.join(".obsidian")).unwrap();
    fs::write(vault.join("clientes/padaria.md"), "---\ntitle: Padaria Sabor\n---\nSite da padaria com cardápio e pedidos pelo WhatsApp. Integração com WhatsApp Business.").unwrap();
    fs::write(vault.join("clientes/oficina.md"), "# Oficina do Zé\nAgendamento de revisões e orçamento de peças.").unwrap();
    fs::write(vault.join("receitas.md"), "Pão de fermentação natural, farinha e água. Padaria caseira.").unwrap();
    fs::write(vault.join(".obsidian/ignorar.md"), "WhatsApp WhatsApp WhatsApp").unwrap();
    fs::write(mem.join("p").join("_meta.md"), "WhatsApp").unwrap();
    fs::write(mem.join("p/notes/decisao.md"), "# Decisão: atendimento\nAtendimento pelo WhatsApp com IA para padarias e lojas locais.").unwrap();
    let roots = vec![(Origin::Obsidian, vault), (Origin::Memory, mem)];
    let index = Index::build(None, &roots, &mut |_, _| {});
    (root, index)
}

#[test]
fn bm25_ranqueia_sem_exigir_todas_as_palavras() {
    let (root, index) = sample();
    assert_eq!(index.len(), 4, "ignora .obsidian e _meta.md");
    let found = index.search("integrações whatsapp da padaria", 5);
    assert_eq!(found[0].title, "Padaria Sabor");
    assert_eq!(found[0].rel, "clientes/padaria.md");
    assert!(found.iter().any(|f| f.origin == Origin::Memory && f.title == "Decisão: atendimento"), "AI Memory entra junto");
    assert!(found.iter().all(|f| f.title != "Oficina do Zé"), "nota sem nenhum termo não aparece");
    assert!(index.search("palavrasquenaoexistem", 5).is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn notas_relacionadas_so_com_relevancia_suficiente() {
    let (root, index) = sample();
    assert!(index.related("oi tudo bem", 3).is_empty(), "texto curto não sugere");
    let r = index.related("Vamos melhorar a integração do WhatsApp no site da padaria", 3);
    assert_eq!(r.first().map(|f| f.title.as_str()), Some("Padaria Sabor"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cache_reaproveita_notas_iguais_e_rele_as_que_mudaram() {
    let (root, index) = sample();
    let cache = root.join("indice.json");
    index.save(&cache).unwrap();
    let note = root.join("vault/clientes/oficina.md");
    fs::write(&note, "# Oficina do Zé\nAgora também faz pintura automotiva e funilaria.").unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    fs::File::options().write(true).open(&note).unwrap().set_modified(later).unwrap();
    let roots = vec![(Origin::Obsidian, root.join("vault")), (Origin::Memory, root.join("mem"))];
    let again = Index::build(Index::load(&cache), &roots, &mut |_, _| {});
    again.save(&cache).unwrap();
    assert_eq!(again.len(), 4);
    assert_eq!(again.search("funilaria pintura", 3)[0].title, "Oficina do Zé", "a nota mudada foi relida");
    assert_eq!(again.search("integração whatsapp padaria", 3)[0].title, "Padaria Sabor", "as iguais vieram do cache com os termos certos");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn nota_do_ai_memory_diz_o_projeto_e_o_caminho_dentro_dele() {
    let root = std::env::temp_dir().join(format!("rizoma-busca-proj-{}-{}", std::process::id(), crate::threads::now_ms()));
    let project = root.join("mem/ws-1/proj-9");
    fs::create_dir_all(project.join("notes")).unwrap();
    fs::write(project.join("_meta.md"), "---
project: sabor-na-brasa
type: Scope Manifest
---
").unwrap();
    fs::write(project.join("notes/decisao.md"), "# Decisão do cardápio
Usar brasa de carvão.").unwrap();
    let roots = vec![(Origin::Memory, root.join("mem"))];
    let index = Index::build(None, &roots, &mut |_, _| {});
    let found = index.search_located("cardápio carvão", 3, None);
    assert_eq!(found[0].project.as_deref(), Some("sabor-na-brasa"));
    assert_eq!(found[0].note_path, "notes/decisao.md");
    let _ = fs::remove_dir_all(&root);
}
