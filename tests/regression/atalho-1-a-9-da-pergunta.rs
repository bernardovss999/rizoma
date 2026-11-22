// Atalhos 1–9 da pergunta do agente: o 1 é a primeira opção; o 0 e a 10ª opção não têm tecla.
use crate::t3::pergunta::Opcao;
use crate::t3::polimento::atalho;

fn opcao(rotulo: &str, valor: Option<&str>) -> Opcao {
    Opcao { label: rotulo.into(), description: String::new(), value: valor.map(str::to_string) }
}

#[test]
fn digitos_1_a_9_escolhem_a_opcao_e_o_valor_exato_quando_existe() {
    let opcoes = vec![opcao("Sim", None), opcao("Não", Some("nao"))];
    assert_eq!(atalho::indice('1'), Some(0));
    assert_eq!(atalho::indice('9'), Some(8));
    assert_eq!(atalho::indice('0'), None);
    assert_eq!(atalho::rotulo(0), Some('1'));
    assert_eq!(atalho::rotulo(8), Some('9'));
    assert_eq!(atalho::rotulo(9), None);
    assert_eq!(atalho::valor(&opcoes, 0).as_deref(), Some("Sim"));
    assert_eq!(atalho::valor(&opcoes, 1).as_deref(), Some("nao"));
    assert_eq!(atalho::valor(&opcoes, 2), None);
}
