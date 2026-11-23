// "Ditar e enviar": a transcrição que chega depois de trocar de conversa vai para a conversa onde o ditado começou (T3 #40553).
use crate::t3::paridade_b::ditado_origem::desviar_envio;

fn existe(id: &str) -> bool {
    matches!(id, "a" | "b")
}

#[test]
fn troca_de_conversa_desvia_o_envio_para_a_origem() {
    assert_eq!(desviar_envio(Some(Some("a".into())), Some("b"), existe), Some(Some("a".into())));
    assert_eq!(desviar_envio(Some(None), Some("b"), existe), Some(None), "começou na conversa nova");
}

#[test]
fn sem_troca_ou_origem_apagada_envia_na_aberta() {
    assert_eq!(desviar_envio(Some(Some("a".into())), Some("a"), existe), None);
    assert_eq!(desviar_envio(Some(Some("apagada".into())), Some("b"), existe), None);
    assert_eq!(desviar_envio(None, Some("b"), existe), None);
}
