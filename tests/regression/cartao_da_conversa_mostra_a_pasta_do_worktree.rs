// A linha da conversa não mostra o ramo; a pasta do worktree aparece no cartão ao parar o mouse (T3 #40736, worktreeCleanup.test.ts).
use crate::t3::paridade_b::worktree_rotulo::{linha_do_cartao, nome_do_worktree};

#[test]
fn nome_da_pasta_do_worktree() {
    assert_eq!(nome_do_worktree("/Users/julius/.t3/worktrees/t3code-mvp/t3code-4e609bb8"), "t3code-4e609bb8");
    assert_eq!(nome_do_worktree("C:/Users/ana/.rizoma/worktrees/app-12ab/"), "app-12ab");
    assert_eq!(nome_do_worktree("   "), "   ");
}

#[test]
fn so_conversa_em_worktree_ganha_a_linha() {
    assert_eq!(linha_do_cartao("C:/w/app-1", "C:/proj/app"), Some("app-1".into()));
    assert_eq!(linha_do_cartao("C:/proj/app", ""), None);
}
