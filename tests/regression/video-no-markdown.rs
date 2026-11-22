// Vídeo no markdown: extensão conhecida vira cartão, imagem continua imagem.
use crate::t3::markdown::{parse, Block, Inline};
use crate::t3::polimento::video;

#[test]
fn extensao_de_video_no_markdown_e_reconhecida() {
    assert!(video::eh("https://cdn.example/clipe.mp4"));
    assert!(video::eh("gravacao.MOV?x=1"));
    assert!(video::eh("pasta/filme.webm#t=2"));
    assert!(!video::eh("foto.png"));
    assert!(!video::eh("clamp.ts"));
    let blocos = parse("![clipe](https://cdn.example/a.mp4)");
    assert!(matches!(blocos.as_slice(), [Block::Image { url, .. }] if video::eh(url)));
    let solto = parse("https://cdn.example/b.webm");
    match solto.as_slice() {
        [Block::Paragraph(t)] => assert!(video::do_paragrafo(t).is_some()),
        outro => panic!("{outro:?}"),
    }
    assert!(video::do_paragrafo(&[Inline::Link { text: "foto".into(), url: "a.png".into() }]).is_none());
}
