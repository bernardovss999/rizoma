//! As Configurações eram uma coluna só e não tinham as páginas do T3 (idioma, modelos, tema do VS Code, provedores).
use crate::desktop::ajustes::nucleo;
use crate::tema_importado;

#[test]
fn paginas_locais_do_t3_estao_na_navegacao() {
    for id in ["geral", "aparencia", "provedores", "modelos", "atalhos", "mcp", "uso", "editor", "notificacoes", "fonte", "avancado"] {
        assert!(nucleo::pagina_valida(id), "falta a página {id}");
        assert!(nucleo::GRUPOS.iter().any(|(_, ids)| ids.contains(&id)));
    }
    assert!(nucleo::buscar("vscode").iter().any(|item| item.id == "theme-import"));
    assert!(nucleo::buscar("idioma").iter().any(|item| item.pagina == "geral"));
}

#[test]
fn tema_importado_nao_troca_o_preto_branco_e_cinza() {
    let antes = (crate::tema::PADRAO, crate::tema::ESCURA.ink, crate::tema::ESCURA.paper);
    let tema = tema_importado::importar_json(r##"{"name":"outro","type":"dark","colors":{"editor.background":"#111111","editor.foreground":"#eeeeee","focusBorder":"#ff00aa"}}"##).unwrap();
    assert_eq!(tema_importado::hex(tema.destaque), "#FF00AA");
    assert_eq!((crate::tema::PADRAO, crate::tema::ESCURA.ink, crate::tema::ESCURA.paper), antes);
    let p = crate::padroes::Padroes::default().normalized();
    assert!(!p.extras.usar_tema_importado);
    assert_eq!(p.extras.idioma, "system");
    assert_eq!(p.theme, "dark");
}
