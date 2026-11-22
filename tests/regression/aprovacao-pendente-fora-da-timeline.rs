//! A aprovação pendente não tinha linha na timeline nem a ação "Sempre nesta sessão" por tipo.
use super::*;

#[test]
fn cada_tipo_tem_rotulo_acao_e_a_decisao_da_sessao() {
    assert_eq!(rotulo_aprovacao(tipo_aprovacao("Bash")), "Aprovar comando");
    assert_eq!(acao_aprovacao(tipo_aprovacao("Bash")), "Autorizar o comando");
    assert_eq!(rotulo_aprovacao(tipo_aprovacao("Read")), "Aprovar leitura");
    assert_eq!(acao_aprovacao(tipo_aprovacao("Edit")), "Autorizar a edição");
    assert_eq!(rotulo_aprovacao(tipo_aprovacao("mcp_tool")), "Aprovar acesso do aplicativo");
    assert_eq!(rotulo_aprovacao(tipo_aprovacao("ferramenta")), "Aprovar permissão");
    assert_eq!(SEMPRE_NA_SESSAO, "Sempre nesta sessão");
    assert_eq!(decisao_da_sessao(), "acceptForSession");
}
