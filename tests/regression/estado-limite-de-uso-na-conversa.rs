//! O limite de uso na conversa não oferecia retomar no reset, soneca nem cancelar.
use super::{aplicar_limite, banner_limite, deve_retomar, reset_no_texto, soneca_desta, AcaoLimite, Recuperacao};

fn rec(auto: bool, soneca: bool) -> Recuperacao {
    Recuperacao { turno: "r1".into(), reset_ms: 5_000, auto, soneca }
}

#[test]
fn retomar_soneca_e_cancelar_no_banner() {
    assert!(banner_limite(false, Some(5_000), 0, 1_000, false, None, false).is_none());
    let sem_hora = banner_limite(true, None, 0, 1_000, false, None, false).unwrap();
    assert_eq!(sem_hora.titulo, "Limite de uso atingido");
    assert!(sem_hora.descricao.contains("indisponível"));
    assert!(sem_hora.retomar.is_none());
    let aberto = banner_limite(true, Some(5_000), 1_000, 2_000, false, None, false).unwrap();
    assert_eq!(aberto.retomar, Some("Retomar no reset"));
    assert_eq!(aberto.soneca, Some("Soneca até o reset"));
    let mut g = rec(false, false);
    aplicar_limite(&mut g, AcaoLimite::AlternarRetomada, 2_000).unwrap();
    assert!(g.auto);
    let ligado = banner_limite(true, Some(5_000), 1_000, 2_000, false, Some(&g), false).unwrap();
    assert_eq!(ligado.retomar, Some("Cancelar retomada"));
    assert!(ligado.descricao.starts_with("Retoma"));
    aplicar_limite(&mut g, AcaoLimite::AlternarRetomada, 2_000).unwrap();
    assert!(!g.auto);
    aplicar_limite(&mut g, AcaoLimite::AlternarSoneca, 2_000).unwrap();
    assert!(soneca_desta(Some(&g), "r1", 5_000));
    assert!(!soneca_desta(Some(&g), "r1", 9_000));
    let dormindo = banner_limite(true, Some(5_000), 1_000, 2_000, false, Some(&g), false).unwrap();
    assert_eq!(dormindo.soneca, Some("Acordar agora"));
    assert!(aplicar_limite(&mut g, AcaoLimite::AlternarSoneca, 5_000).is_ok());
    g.soneca = false;
    assert!(aplicar_limite(&mut g, AcaoLimite::AlternarSoneca, 5_000).is_err());
    assert!(!g.soneca);
    let ocupado = banner_limite(true, Some(5_000), 1_000, 2_000, true, None, false).unwrap();
    assert!(ocupado.retomar.is_none(), "pergunta ou aprovação pendente não deixa agendar");
    g.auto = true;
    g.soneca = false;
    assert!(!deve_retomar(Some(&g), 4_999, false));
    assert!(deve_retomar(Some(&g), 5_000, false));
    assert!(!deve_retomar(Some(&g), 5_000, true));
    g.soneca = true;
    assert!(!deve_retomar(Some(&g), 6_000, false));
    assert_eq!(reset_no_texto("Rate limit: try again in 5 minutes", 1_000), Some(1_000 + 5 * 60_000));
    assert!(reset_no_texto("usage limit reached", 1_000).is_none());
}
