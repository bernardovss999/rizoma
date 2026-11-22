// Arrastar e Ctrl+V não anexavam: texto de caminho, arquivo do Explorer e imagem da área de transferência.
use crate::anexos::{self, DecisaoColar};

fn existe(caminho: &str) -> bool {
    caminho == "C:/tmp/nota.txt" || caminho == "C:\\tmp\\nota.txt" || caminho == "C:/tmp/foto.png"
}

#[test]
fn colar_caminho_aspas_explorer_e_imagem() {
    assert_eq!(anexos::decidir_colar("só um pedido", &[], false, existe), DecisaoColar::Texto);
    assert_eq!(
        anexos::decidir_colar("\"C:/tmp/nota.txt\"", &[], false, existe),
        DecisaoColar::Caminhos(vec!["C:/tmp/nota.txt".into()])
    );
    assert_eq!(
        anexos::decidir_colar("C:/tmp/nota.txt\nC:/tmp/foto.png", &[], true, existe),
        DecisaoColar::Caminhos(vec!["C:/tmp/nota.txt".into(), "C:/tmp/foto.png".into()])
    );
    assert_eq!(
        anexos::decidir_colar("legenda da foto", &["C:/tmp/foto.png".into()], true, existe),
        DecisaoColar::Caminhos(vec!["C:/tmp/foto.png".into()])
    );
    assert_eq!(anexos::decidir_colar("legenda da foto", &[], true, existe), DecisaoColar::Imagem);
    assert_eq!(
        anexos::decidir_colar("file:///C:/tmp/nota.txt", &[], false, existe),
        DecisaoColar::Caminhos(vec!["C:\\tmp\\nota.txt".into()])
    );
}

#[test]
fn soltar_varios_arquivos_entra_junto() {
    let itens = [
        anexos::Candidato { nome: "nota.txt".into(), mime: String::new(), bytes: 20, caminho: "C:/tmp/nota.txt".into() },
        anexos::Candidato { nome: "foto.png".into(), mime: "image/png".into(), bytes: 40, caminho: "C:/tmp/foto.png".into() },
        anexos::Candidato { nome: "tabela.csv".into(), mime: String::new(), bytes: 15, caminho: "C:/tmp/tabela.csv".into() },
    ];
    let r = anexos::aceitar(0, 0, &[], &itens);
    assert_eq!(r.avisos, Vec::<String>::new());
    assert_eq!(r.aceitos.len(), 3);
    assert!(r.aceitos.iter().any(|a| a.classe == anexos::Classe::Imagem && a.nome == "foto.png"));
    assert!(r.aceitos.iter().any(|a| a.nome == "tabela.csv"));
}
