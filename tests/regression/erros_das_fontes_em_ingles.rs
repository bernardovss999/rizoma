//! Regressão v0.1.5: "Fontes que não li agora", na página Uso, mostrava a exceção crua do Python, em inglês
//! ("OpenCode: OperationalError: unable to open database file").

use super::erro_de_fonte;

#[test]
fn regressao_v015_erros_das_fontes_saem_em_portugues() {
    let casos = [
        ("OpenCode: OperationalError: unable to open database file", "OpenCode: não consegui abrir o banco de dados"),
        (
            "Claude Code: FileNotFoundError: [Errno 2] No such file or directory: 'C:\\\\Users\\\\x\\\\.claude.json'",
            "Claude Code: arquivo não encontrado (.claude.json)",
        ),
        ("Hermes: PermissionError: [Errno 13] Permission denied: 'C:\\\\h\\\\state.db'", "Hermes: sem permissão para ler o arquivo (state.db)"),
        ("OpenCode: OperationalError: database is locked", "OpenCode: o banco de dados estava ocupado; leio de novo na próxima volta"),
        ("Codex: JSONDecodeError: Expecting value: line 1 column 1 (char 0)", "Codex: o arquivo não é um JSON válido"),
    ];
    for (bruto, esperado) in casos {
        assert_eq!(erro_de_fonte(bruto), esperado, "para {bruto}");
    }
    // Tipo desconhecido: nada de nome de exceção nem mensagem em inglês na linha.
    let outro = erro_de_fonte("Grok: KeyError: 'plan'");
    assert_eq!(outro, "Grok: não consegui ler esta fonte");
    for (bruto, _) in casos {
        let texto = erro_de_fonte(bruto);
        assert!(!texto.contains("Error") && !texto.contains("Errno") && !texto.contains("such file"), "inglês na tela: {texto}");
    }
    assert_eq!(erro_de_fonte("sem formato"), "não consegui ler esta fonte", "texto fora do formato não vaza cru");
}
