//! Visualização de imagem/markdown, scripts personalizados e worktrees anteriores (T3: files/**, projectScripts, PreviousWorktreeItemContent).
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Visualizacao {
    Imagem,
    Markdown,
    Texto,
}

pub(in crate::desktop) fn tipo_de_visualizacao(caminho: &Path) -> Visualizacao {
    let ext = caminho.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" | "tif" | "tiff" => Visualizacao::Imagem,
        "md" | "markdown" | "mdx" => Visualizacao::Markdown,
        _ => Visualizacao::Texto,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Bloco {
    Titulo(u8, String),
    Item(String),
    Codigo(String),
    Paragrafo(String),
    Vazio,
}

/// Markdown simplificado: títulos, itens de lista, blocos de código e parágrafos.
pub(in crate::desktop) fn markdown_blocos(texto: &str) -> Vec<Bloco> {
    let mut saida = Vec::new();
    let mut codigo: Option<Vec<&str>> = None;
    for linha in texto.lines() {
        if linha.trim_start().starts_with("```") {
            match codigo.take() {
                Some(c) => saida.push(Bloco::Codigo(c.join("\n"))),
                None => codigo = Some(Vec::new()),
            }
            continue;
        }
        if let Some(c) = codigo.as_mut() {
            c.push(linha);
            continue;
        }
        let t = linha.trim();
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            saida.push(Bloco::Titulo(hashes as u8, t[hashes..].trim().to_owned()));
        } else if let Some(resto) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            saida.push(Bloco::Item(resto.to_owned()));
        } else if t.is_empty() {
            saida.push(Bloco::Vazio);
        } else {
            saida.push(Bloco::Paragrafo(t.to_owned()));
        }
    }
    if let Some(c) = codigo {
        saida.push(Bloco::Codigo(c.join("\n")));
    }
    saida
}

/// Decodifica um PNG de até 8 MiB em RGBA (largura, altura, bytes) para a prévia de imagem.
pub(in crate::desktop) fn ler_imagem(caminho: &Path) -> Result<(usize, usize, Vec<u8>), String> {
    let tamanho = std::fs::metadata(caminho).map_err(|e| e.to_string())?.len();
    if tamanho > 8 * 1024 * 1024 {
        return Err("Imagem grande demais para a prévia (limite 8 MiB).".into());
    }
    // TIFF: decodificador próprio (`src/t3/paineis/tiff.rs`), o crate `image` só tem PNG.
    if caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("tif") || e.eq_ignore_ascii_case("tiff")) {
        let bytes = std::fs::read(caminho).map_err(|e| e.to_string())?;
        let img = crate::t3::paineis::tiff::decodificar(&bytes).map_err(|c| crate::t3::paineis::tiff::mensagem_de_erro(c).to_string())?;
        return Ok((img.largura, img.altura, img.rgba));
    }
    let img = image::open(caminho).map_err(|e| format!("Imagem ilegível: {e}"))?.to_rgba8();
    Ok((img.width() as usize, img.height() as usize, img.into_raw()))
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(in crate::desktop) struct ScriptPersonalizado {
    pub nome: String,
    pub comando: String,
}

/// `scripts.json` do projeto: na pasta de dados do app (por hash do projeto), não em `<projeto>/.rizoma/`. O que já
/// existia no projeto é movido para lá na primeira leitura.
fn arquivo_scripts(cwd: &Path) -> PathBuf {
    super::super::estado_da_interface::arquivo_migrando(cwd, "scripts.json")
}

pub(in crate::desktop) fn scripts_personalizados(cwd: &Path) -> Vec<ScriptPersonalizado> {
    std::fs::read_to_string(arquivo_scripts(cwd)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Cria ou substitui (pelo nome) um script do projeto em `.rizoma/scripts.json`.
pub(in crate::desktop) fn salvar_script(cwd: &Path, nome: &str, comando: &str) -> Result<(), String> {
    let (nome, comando) = (nome.trim(), comando.trim());
    if nome.is_empty() || comando.is_empty() {
        return Err("Informe nome e comando.".into());
    }
    let mut lista = scripts_personalizados(cwd);
    lista.retain(|s| s.nome != nome);
    lista.push(ScriptPersonalizado { nome: nome.to_owned(), comando: comando.to_owned() });
    escrever(cwd, &lista)
}

pub(in crate::desktop) fn remover_script(cwd: &Path, nome: &str) -> Result<(), String> {
    let mut lista = scripts_personalizados(cwd);
    lista.retain(|s| s.nome != nome);
    escrever(cwd, &lista)
}

fn escrever(cwd: &Path, lista: &[ScriptPersonalizado]) -> Result<(), String> {
    let arquivo = arquivo_scripts(cwd);
    if let Some(pai) = arquivo.parent() {
        std::fs::create_dir_all(pai).map_err(|e| e.to_string())?;
    }
    std::fs::write(arquivo, serde_json::to_string_pretty(lista).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Worktrees registradas no git cuja pasta já não existe (candidatas à limpeza).
pub(in crate::desktop) fn worktrees_anteriores(lista: &[crate::gitops::Worktree]) -> Vec<&crate::gitops::Worktree> {
    lista.iter().skip(1).filter(|w| !Path::new(&w.path).exists()).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn tipo_por_extensao() {
        assert_eq!(tipo_de_visualizacao(Path::new("a/B.PNG")), Visualizacao::Imagem);
        assert_eq!(tipo_de_visualizacao(Path::new("LEIAME.md")), Visualizacao::Markdown);
        assert_eq!(tipo_de_visualizacao(Path::new("main.rs")), Visualizacao::Texto);
    }

    #[test]
    fn markdown_separa_titulo_item_codigo() {
        let b = markdown_blocos("# Oi\n\n- um\ntexto\n```rs\nlet a;\n```");
        assert_eq!(b[0], Bloco::Titulo(1, "Oi".into()));
        assert_eq!(b[1], Bloco::Vazio);
        assert_eq!(b[2], Bloco::Item("um".into()));
        assert_eq!(b[3], Bloco::Paragrafo("texto".into()));
        assert_eq!(b[4], Bloco::Codigo("let a;".into()));
        assert_eq!(markdown_blocos("#sem espaço")[0], Bloco::Paragrafo("#sem espaço".into()));
    }

    #[test]
    fn scripts_personalizados_salvam_substituem_e_removem() {
        let dir = std::env::temp_dir().join(format!("rz-scripts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(salvar_script(&dir, " ", "x").is_err());
        salvar_script(&dir, "dev", "npm run dev").unwrap();
        salvar_script(&dir, "dev", "pnpm dev").unwrap();
        salvar_script(&dir, "lint", "npm run lint").unwrap();
        let l = scripts_personalizados(&dir);
        assert_eq!(l.len(), 2);
        assert_eq!(l.iter().find(|s| s.nome == "dev").unwrap().comando, "pnpm dev");
        remover_script(&dir, "dev").unwrap();
        assert_eq!(scripts_personalizados(&dir).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn worktrees_anteriores_so_as_de_pasta_sumida() {
        let w = |p: &str| crate::gitops::Worktree { path: p.into(), branch: None, bare: false };
        let aqui = std::env::temp_dir().to_string_lossy().into_owned();
        let lista = vec![w("/nao/existe/principal"), w(&aqui), w("/nao/existe/outra")];
        let ant = worktrees_anteriores(&lista);
        assert_eq!(ant.len(), 1);
        assert_eq!(ant[0].path, "/nao/existe/outra");
    }
}
