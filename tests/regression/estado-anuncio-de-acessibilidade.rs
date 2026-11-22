//! Atividade nova (aprovação, fim do turno) não era anunciada: a primeira foto falava, e a aprovação repetia.
use super::{proximo_anuncio, Atividade, EstadoTurno, Foto};

fn foto(atividade: Atividade, turno: &str, estado: EstadoTurno, pedido: Option<&str>) -> Foto {
    Foto { atividade, pedido: pedido.map(str::to_owned), turno: Some(turno.into()), estado: Some(estado) }
}

fn fala(fotos: &[Foto]) -> Vec<&'static str> {
    let mut memoria = None;
    let mut ditas = Vec::new();
    for foto in fotos {
        let (proxima, anuncio) = proximo_anuncio(memoria.as_ref(), foto);
        memoria = Some(proxima);
        if let Some(texto) = anuncio {
            ditas.push(texto);
        }
    }
    ditas
}

#[test]
fn anuncia_trabalho_fim_e_aprovacao_sem_repetir_a_abertura() {
    let ociosa = foto(Atividade::Ociosa, "r1", EstadoTurno::Concluido, None);
    let trabalha = foto(Atividade::Trabalhando, "r2", EstadoTurno::Rodando, None);
    let pronta = foto(Atividade::Ociosa, "r2", EstadoTurno::Concluido, None);
    assert_eq!(fala(&[ociosa.clone(), trabalha.clone(), trabalha.clone(), pronta]), ["Trabalhando", "Concluída"]);
    let aprovacao = foto(Atividade::Aprovacao, "r2", EstadoTurno::Esperando, Some("p1"));
    let de_novo = foto(Atividade::Aprovacao, "r2", EstadoTurno::Esperando, Some("p1"));
    let outra = foto(Atividade::Aprovacao, "r2", EstadoTurno::Esperando, Some("p2"));
    assert_eq!(fala(&[ociosa, trabalha, aprovacao, de_novo, outra]), ["Trabalhando", "Precisa de aprovação", "Precisa de aprovação"]);
    assert!(fala(&[foto(Atividade::Trabalhando, "r2", EstadoTurno::Rodando, None)]).is_empty(), "abrir no meio do turno não relê o passado");
    let entrada = foto(Atividade::Entrada, "r2", EstadoTurno::Esperando, Some("q"));
    assert_eq!(fala(&[foto(Atividade::Ociosa, "r1", EstadoTurno::Concluido, None), entrada]), ["Precisa de você"]);
    assert_eq!(
        fala(&[foto(Atividade::Ociosa, "r1", EstadoTurno::Concluido, None), foto(Atividade::Trabalhando, "r2", EstadoTurno::Rodando, None), foto(Atividade::Ociosa, "r2", EstadoTurno::Interrompido, None)]),
        ["Trabalhando", "Parada"]
    );
}
