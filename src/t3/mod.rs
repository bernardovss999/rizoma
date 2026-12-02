//! Lógica do Início no estilo do t3code (https://github.com/pingdotgg/t3code), portada para Rust sem interface.
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Cada arquivo lista as origens.
// Parte da lógica portada só é exercida pelos testes (a janela usa um subconjunto): fora dos testes o aviso de código
// sem uso fica desligado neste módulo; na compilação de testes ele vale e pega o que não é usado nem testado.
#![cfg_attr(not(test), allow(dead_code))]

pub mod boas_vindas;
pub mod captura_janela;
pub mod checkpoint;
pub mod atalhos;
pub mod composer;
pub mod editor_rico;
pub mod busca_conversa;
pub mod estado_conversa;

pub mod selecao;
pub mod conversa_extras;
pub mod pedido_chips;
pub mod diff;
pub mod editar;
pub mod formulas;
pub mod keys;
pub mod limits;
pub mod markdown;
pub mod markdown_blocos;
pub mod markdown_ancoras;
pub mod markdown_notas;

pub mod markdown_conversa;
pub mod realce;
pub mod arquivos_alterados;
pub mod paineis;
pub mod atividade;
pub mod atividade_blocos;
pub mod html_render;
pub mod models;
pub mod navegacao;
pub mod pergunta;
pub mod polimento;
pub mod prompt_links;
pub mod rascunho;
pub mod scratch;
pub mod subagentes;
pub mod eventos_da_conversa;
pub mod triage;
pub mod varias_ias;
pub mod timeline;
pub mod voz;
pub mod ordem_manual; // ENCAIXE paineis: ordem manual das threads
pub mod migracao;
pub mod paridade_b; // ENCAIXE paridade-b
pub mod seletor_arquivos; // ENCAIXE paridade v0.1.9
pub mod resposta_saindo; // ENCAIXE paridade v0.1.9
pub mod posicao_de_leitura; // ENCAIXE paridade v0.1.9

#[cfg(test)]
mod regressao_chat {
    #[path = "../../../tests/regression/chat-codigo-sem-realce-e-sem-colapso.rs"]
    mod codigo;
    #[path = "../../../tests/regression/chat-alerta-do-github-aparecia-como-citacao.rs"]
    mod alerta;
    #[path = "../../../tests/regression/chat-tabela-sem-copiar-e-cartao-de-arquivos-plano.rs"]
    mod tabela_e_arquivos;
    #[path = "../../../tests/regression/chat-erro-da-thread-virava-paragrafo.rs"]
    mod erro_da_thread;
    #[path = "../../../tests/regression/chat-busca-na-conversa-e-orientacao.rs"]
    mod busca_e_orientacao;
    #[path = "../../../tests/regression/chat-details-aparecia-como-texto-cru.rs"]
    mod details;
    #[path = "../../../tests/regression/chat-imagem-e-mencoes-no-pedido-eram-texto-cru.rs"]
    mod imagem_e_mencoes;
    #[path = "../../../tests/regression/chat-notas-de-rodape-apareciam-literais.rs"]
    mod notas_de_rodape;
    #[path = "../../../tests/regression/chat-ancora-de-titulo-abria-link-vazio.rs"]
    mod ancora_de_titulo;

    #[path = "../../../tests/regression/chat-markdown-chip-titulo-cerca-e-midia.rs"]
    mod markdown_chip_titulo_cerca_e_midia;
}
