// Imagem relativa resolve no projeto; caminho de rede fora do share fica bloqueado.
use crate::contratos::imagens_markdown::{classify_markdown_image_source, markdown_image_source_fragment, MarkdownImageSource};

#[test]
fn imagem_relativa_e_file_url_viram_arquivo_do_projeto() {
    let casos = [
        ("images/result.png", Some("/workspace/project"), "/workspace/project/images/result.png", true),
        ("images\\result.png", Some("C:\\Users\\dara\\project"), "C:\\Users\\dara\\project\\images\\result.png", true),
        ("file:///workspace/project/image%20one.png", None, "/workspace/project/image one.png", false),
        ("file://server/share/image.png", Some("\\\\server\\share"), "\\\\server\\share\\image.png", false),
    ];
    for (source, root, path, relative) in casos {
        assert_eq!(
            classify_markdown_image_source(Some(source), root),
            MarkdownImageSource::WorkspaceFile { path: path.into(), relative }
        );
    }
}

#[test]
fn origem_solta_ou_de_rede_nao_carrega() {
    for source in ["image.png", "javascript:alert(1)", "file://%"] {
        assert_eq!(classify_markdown_image_source(Some(source), None), MarkdownImageSource::Blocked);
    }
    let root = Some("\\\\server\\share\\project");
    for source in [
        "file://attacker.test/share/cat.jpg",
        "\\\\attacker.test\\share\\cat.jpg",
        "/\\attacker.test\\share\\cat.jpg",
        "file:/%5Cattacker.test%5Cshare%5Ccat.jpg",
        "\\\\server\\other\\cat.jpg",
    ] {
        assert_eq!(classify_markdown_image_source(Some(source), root), MarkdownImageSource::Blocked, "{source}");
    }
    assert_eq!(markdown_image_source_fragment("docs/shot.png#recorte"), "#recorte");
    assert_eq!(
        classify_markdown_image_source(Some("https://cdn.example/a.png"), None),
        MarkdownImageSource::Direct { uri: "https://cdn.example/a.png".into() }
    );
}
