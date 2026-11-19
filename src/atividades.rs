//! Registro do que o Rizoma fez, um fato por linha, agrupado por dia.
//!
//! O arquivo fica na pasta de dados do app (`atividades.jsonl`). Cada linha é um JSON curto, sem o texto do pedido.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Linha {
    dia: String,
    hora: String,
    texto: String,
}

/// Acrescenta um fato. `dia` é `AAAA-MM-DD` e `hora` é `HH:MM`.
pub fn registrar(path: &Path, dia: &str, hora: &str, texto: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    let linha = Linha { dia: dia.to_string(), hora: hora.to_string(), texto: texto.trim().to_string() };
    writeln!(file, "{}", serde_json::to_string(&linha).unwrap_or_default())?;
    Ok(())
}

/// Texto para a tela, do dia mais recente para o mais antigo.
pub fn texto(path: &Path) -> String {
    let Ok(raw) = fs::read_to_string(path) else { return String::new() };
    let mut linhas: Vec<Linha> = raw.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    linhas.reverse();
    let mut out = String::new();
    let mut dia = String::new();
    for linha in linhas.into_iter().take(40) {
        if linha.dia != dia {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&linha.dia);
            out.push('\n');
            dia = linha.dia;
        }
        out.push_str(&format!("{}  {}\n", linha.hora, linha.texto));
    }
    out
}

pub fn fato_turno(ok: bool, titulo: &str, destino: &str) -> String {
    let titulo = if titulo.trim().is_empty() { "conversa sem título" } else { titulo.trim() };
    let fim = if ok { "concluída" } else { "não concluída" };
    format!("{destino}: {titulo} ({fim})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registra_por_dia_e_le_do_mais_recente() {
        let dir = std::env::temp_dir().join(format!("rizoma-atividades-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("atividades.jsonl");
        registrar(&path, "2026-11-18", "10:00", "Claude Code: ontem (concluída)").unwrap();
        registrar(&path, "2026-11-19", "09:10", &fato_turno(false, "  ", "Grok CLI")).unwrap();
        let texto = texto(&path);
        let _ = fs::remove_dir_all(&dir);
        assert!(texto.starts_with("2026-11-19\n09:10  Grok CLI: conversa sem título (não concluída)\n"));
        assert!(texto.contains("2026-11-18\n10:00  Claude Code: ontem (concluída)"));
    }
}
