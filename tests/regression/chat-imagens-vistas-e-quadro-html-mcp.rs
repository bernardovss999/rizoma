// Imagens que o agente abriu, página HTML e app MCP na timeline.
use super::{TipoQuadro, e_imagem, imagens_vistas, quadros, rotulo_quadro};

#[test]
fn imagens_vistas_saem_das_leituras_sem_repetir() {
    let paths = imagens_vistas(&[
        "Read · src/capa.png".into(),
        "Read · src/main.rs".into(),
        "Read · src/capa.png".into(),
        "view_image · fotos/logo.WEBP".into(),
        "Bash · cat foto.png".into(),
    ]);
    assert_eq!(paths, vec!["src/capa.png".to_owned(), "fotos/logo.WEBP".to_owned()]);
    assert!(e_imagem("a.jpeg"));
    assert!(!e_imagem("a.png\n..\\segredo"));
    assert!(!e_imagem("notas.md"));
}

#[test]
fn html_e_app_mcp_viram_quadro() {
    let texto = "Antes\n```html\n<!DOCTYPE html><html><body>Gráfico</body></html>\n```\nDepois\n```rust\nfn main() {}\n```\n";
    let quadros = quadros(texto, &["mcp__figma__abrir · ui://figma/app".into()]);
    assert_eq!(quadros.len(), 2);
    assert_eq!(quadros[0].tipo, TipoQuadro::Html);
    assert!(quadros[0].corpo.contains("Gráfico"));
    assert_eq!(rotulo_quadro(quadros[0].tipo), "Página HTML");
    assert_eq!(quadros[1].tipo, TipoQuadro::Mcp);
    assert_eq!(quadros[1].uri, "ui://figma/app");
    assert_eq!(rotulo_quadro(quadros[1].tipo), "App MCP");
    assert!(super::quadros("```html\n<div>solto</div>\n```", &[]).is_empty());
}
