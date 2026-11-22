// O preview consome só o prefixo combinado e cancela o fluxo que não acaba.
use crate::contratos::leitura_preview::{read_file_preview_response, PreviewBody, PREVIEW_CANCELLED, PREVIEW_LOAD_ERROR};
use crate::contratos::preview_arquivo::FILE_TEXT_PREVIEW_MAX_BYTES;

#[test]
fn leitura_cancela_e_trava_no_teto() {
    let pendente = read_file_preview_response(true, PreviewBody::Pending, true);
    assert!(pendente.cancelled);
    assert_eq!(pendente.outcome.unwrap_err(), PREVIEW_CANCELLED);

    let nativo = b"native text";
    let lido = read_file_preview_response(true, PreviewBody::Chunks(&[nativo]), false);
    let texto = lido.outcome.unwrap();
    assert_eq!(texto.text, "native text");
    assert!(!texto.truncated);
    assert!(lido.cancelled);

    let sem_fim = read_file_preview_response(true, PreviewBody::Repeat { byte: b'a', len: FILE_TEXT_PREVIEW_MAX_BYTES }, false);
    let cortado = sem_fim.outcome.unwrap();
    assert_eq!(cortado.text.len(), FILE_TEXT_PREVIEW_MAX_BYTES);
    assert!(cortado.truncated);
    assert!(sem_fim.cancelled);

    let erro = read_file_preview_response(false, PreviewBody::Chunks(&[nativo]), false);
    assert!(erro.cancelled);
    assert_eq!(erro.outcome.unwrap_err(), PREVIEW_LOAD_ERROR);
}
