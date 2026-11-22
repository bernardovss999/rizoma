// Anexo passava do limite (100 arquivos, 10 MiB por imagem, 80 MiB no total, 50 MiB por arquivo, arquivo vazio) sem aviso.
use crate::anexos::{self, Candidato, MAX_ANEXOS, MAX_ARQUIVO, MAX_IMAGEM, MAX_IMAGENS};

fn item(nome: &str, bytes: u64) -> Candidato {
    Candidato { nome: nome.into(), mime: String::new(), bytes, caminho: nome.into() }
}

#[test]
fn limites_recusam_com_aviso_em_portugues() {
    let imagem = item("grande.png", MAX_IMAGEM + 1);
    let arquivo = item("longo.pdf", MAX_ARQUIVO + 1);
    let vazio = item("vazio.txt", 0);
    let estranha = Candidato { nome: "raw.exr".into(), mime: "image/x-exr".into(), bytes: 32, caminho: "raw.exr".into() };
    let r = anexos::aceitar(0, 0, &[], &[imagem, arquivo, vazio, estranha]);
    assert!(r.aceitos.is_empty());
    assert!(r.avisos.iter().any(|a| a.contains("10 MiB")), "{:?}", r.avisos);
    assert!(r.avisos.iter().any(|a| a.contains("50 MiB")), "{:?}", r.avisos);
    assert!(r.avisos.iter().any(|a| a.contains("vazio")), "{:?}", r.avisos);
    assert!(r.avisos.iter().any(|a| a.contains("GIF, JPEG, PNG ou WebP")), "{:?}", r.avisos);

    let cheio = anexos::aceitar(MAX_ANEXOS, 0, &[], &[item("mais.txt", 4)]);
    assert!(cheio.aceitos.is_empty());
    assert!(cheio.avisos[0].contains("100"), "{:?}", cheio.avisos);

    let juntas = anexos::aceitar(0, MAX_IMAGENS - 1024, &[], &[item("a.png", 2048)]);
    assert!(juntas.aceitos.is_empty());
    assert!(juntas.avisos.iter().any(|a| a.contains("80 MiB")), "{:?}", juntas.avisos);
}
