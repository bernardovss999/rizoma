//! Memória: o vault do Obsidian e o AI Memory numa tela só, pensada para quem abre pela primeira vez.
//!
//! De cima para baixo: uma caixa de busca única; o estado de cada fonte em uma linha; os resultados das duas fontes
//! juntos, cada um com o selo da origem; e, ao clicar, a nota lida ao lado com as ações (anexar à conversa, abrir no
//! Obsidian, guardar no AI Memory). Sem busca, a tela explica o que é cada fonte, mostra as notas recentes e deixa
//! explorar o vault por pasta, tag e data. Nada aqui lê o Google Drive na thread da janela: o índice de relevância
//! vive na memória e a leitura das notas passa por `Desktop::read` (segundo plano).

use super::*;
mod busca;
mod resultados;
mod explorar;
mod nota_aberta;
use crate::acervo::{area_name, counts, grouped, human_size, kind_name};
use crate::busca::{Located, Origin};
use super::visual;

fn group_label(group: Group, key: &str) -> String {
    match group {
        Group::Folder => {
            let (top, rest) = key.split_once('/').unwrap_or((key, ""));
            if rest.is_empty() { area_name(top).to_owned() } else { format!("{} / {rest}", area_name(top)) }
        }
        Group::Kind => kind_name(key).to_owned(),
        Group::Type | Group::Tag => key.to_owned(),
        Group::Month => {
            let months = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
            match key.split_once('-') {
                Some((y, m)) => m.parse::<usize>().ok().and_then(|m| months.get(m.wrapping_sub(1))).map(|m| format!("{m} de {y}")).unwrap_or(key.to_owned()),
                None => key.to_owned(),
            }
        }
    }
}

/// Uma linha da lista de resultados: de qual fonte veio, qual nota, e um trecho quando há.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    pub origin: Origin,
    /// Projeto do AI Memory (identificador), quando a fonte é o AI Memory.
    pub project: Option<String>,
    /// Caminho dentro da fonte: no vault, o da nota; no AI Memory, `notes/x.md`.
    pub path: String,
    pub title: String,
    pub snippet: String,
    /// v0.2.2: a relevância de 0 a 1 (nota do índice local dividida pela melhor da busca), para a barra do vídeo.
    /// `None` quando a nota veio só da busca no texto completo, que não dá nota.
    pub relevancia: Option<f32>,
}

/// Junta o ranking por relevância (índice local, melhor primeiro) com os achados da busca no texto completo, sem
/// repetir a mesma nota, respeitando a fonte escolhida (0 tudo, 1 Obsidian, 2 AI Memory).
pub(super) fn build_rows(found: &[Located], hits: &[(Source, Hit)], scope: u8, limit: usize) -> Vec<Row> {
    let wanted = |origin: Origin| match scope {
        1 => origin == Origin::Obsidian,
        2 => origin == Origin::Memory,
        _ => true,
    };
    let mut rows: Vec<Row> = Vec::new();
    // Cada fonte entra com no máximo `PER_SOURCE` notas: sem isso os registros do vault, que são milhares, empurram
    // todas as memórias do AI Memory para fora da lista.
    let (mut vault, mut memory) = (0usize, 0usize);
    let melhor = found.iter().filter(|l| wanted(l.found.origin)).map(|l| l.found.score).fold(0.0_f64, f64::max);
    for l in found.iter().filter(|l| wanted(l.found.origin)) {
        let count = if l.found.origin == Origin::Obsidian { &mut vault } else { &mut memory };
        *count += 1;
        if *count > PER_SOURCE {
            continue;
        }
        let f = &l.found;
        let snippet = if f.matched > 1 { format!("Tem {} palavras da busca.", f.matched) } else { String::new() };
        let relevancia = (melhor > 0.0).then(|| (f.score / melhor).clamp(0.0, 1.0) as f32);
        rows.push(Row { origin: f.origin, project: l.project.clone(), path: l.note_path.clone(), title: f.title.clone(), snippet, relevancia });
    }
    for (source, hit) in hits {
        let (origin, project) = match source {
            Source::Vault => (Origin::Obsidian, None),
            Source::Memory(p) => (Origin::Memory, Some(p.clone())),
        };
        if !wanted(origin) {
            continue;
        }
        let snippet = clean_snippet(&hit.text);
        if let Some(row) = rows.iter_mut().find(|r| r.origin == origin && r.path == hit.path && (r.project == project || r.project.is_none())) {
            if !snippet.is_empty() {
                row.snippet = snippet;
            }
            if row.project.is_none() {
                row.project = project;
            }
            continue;
        }
        let title = if hit.title.is_empty() { hit.path.clone() } else { hit.title.clone() };
        rows.push(Row { origin, project, path: hit.path.clone(), title, snippet, relevancia: None });
    }
    rows.truncate(limit);
    rows
}

/// Um trecho de uma linha só, sem marcação de busca nem quebras.
fn clean_snippet(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ").replace(['[', ']'], "");
    let mut out: String = flat.chars().take(220).collect();
    if flat.chars().count() > 220 {
        out.push('…');
    }
    out
}

/// O texto da nota sem o cabeçalho de propriedades (`--- … ---`), que só atrapalha a leitura.
pub(super) fn strip_frontmatter(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n")) else { return text };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        offset += line.len();
        if line.trim_end() == "---" {
            return rest[offset..].trim_start_matches(['\r', '\n']);
        }
    }
    text
}

fn ficha() -> Hit {
    Hit { title: "Ficha do projeto".into(), path: "notes/projeto.md".into(), kind: String::new(), start: None, end: None, text: String::new() }
}

/// Quantas notas de cada fonte a lista mostra no máximo.
const PER_SOURCE: usize = 15;


/// Com largura de sobra a nota lida fica ao lado da lista; na janela estreita ocupa o lugar dela (com "Voltar").
pub(super) fn preview_beside(content_width: f32) -> bool {
    content_width >= 940.0
}

impl Desktop {
    pub(super) fn memoria_page(&mut self, ui: &mut Ui) {
        masthead_placa(ui, "Memória", "Obsidian + AI Memory", "Procure uma nota, leia aqui e leve para a conversa.", gravuras::Placa::Moldura);
        // Só nas capturas de tela: busca pronta (RIZOMA_PREVIEW_QUERY) e primeira nota aberta (RIZOMA_PREVIEW_OPEN).
        #[cfg(feature = "preview")]
        {
            if self.query.is_empty() && let Ok(q) = std::env::var("RIZOMA_PREVIEW_QUERY") {
                self.query = q;
            }
            if self.selected.is_none() && self.pending.is_none() && std::env::var_os("RIZOMA_PREVIEW_OPEN").is_some() && !self.query.is_empty() {
                let query = self.query.trim().to_owned();
                if let Some(found) = self.live_found(&query) {
                    let rows = build_rows(&found, &[], self.mem_scope, 2 * PER_SOURCE);
                    let pick = std::env::var("RIZOMA_PREVIEW_OPEN").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                    if let Some(row) = rows.get(pick) {
                        self.open_row(ui.ctx(), row);
                    }
                }
            }
        }
        content(ui, |ui| {
            let docs = self.acervo.clone().unwrap_or_default();
            let query = self.query.trim().to_owned();
            self.memoria_sources(ui, docs.len(), query.is_empty() && self.selected.is_none());
            ui.add_space(12.0);
            let width = ui.available_width();
            match self.selected.clone() {
                Some(selected) if !preview_beside(width) => {
                    // Na janela estreita a nota ocupa o lugar da lista; o campo de busca continua em cima.
                    visual::cartao_com(ui, vec2(26.0, 24.0), |ui| self.memoria_search(ui, None));
                    ui.add_space(12.0);
                    self.memoria_preview(ui, selected, true)
                }
                Some(selected) => {
                    let right = (width * 0.40).clamp(380.0, 520.0);
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(width - right - 20.0);
                            self.memoria_body(ui, &query, &docs);
                        });
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.set_width(right);
                            self.memoria_preview(ui, selected, false);
                        });
                    });
                }
                None => self.memoria_body(ui, &query, &docs),
            }
        });
    }

}

/// De qual memória veio: Obsidian ou AI Memory.
fn origin_tag(ui: &mut Ui, source: &Source) {
    // v0.2.2: selo neutro (contorno e texto cinza), sem as cores das fontes.
    match source {
        Source::Vault => visual::selo(ui, "Obsidian", false),
        Source::Memory(_) => visual::selo(ui, "AI Memory", false),
    };
}

#[cfg(test)]
#[path = "../../tests/regression/memoria_busca_cortada_em_860.rs"]
mod memoria_busca_cortada_em_860;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomes_dos_grupos_em_portugues() {
        assert_eq!(group_label(Group::Folder, "05-conhecimento/conceitos"), "Conhecimento / conceitos");
        assert_eq!(group_label(Group::Folder, "00-inbox"), "Entrada");
        assert_eq!(group_label(Group::Kind, "fonte-importada"), "Fontes importadas");
        assert_eq!(group_label(Group::Month, "2026-11"), "novembro de 2026");
        assert_eq!(group_label(Group::Tag, "rizoma"), "rizoma");
    }

    /// A busca única junta as duas memórias sem uma esconder a outra.
    #[test]
    fn resultados_das_duas_memorias_se_alternam() {
        let hit = |title: &str| Hit { title: title.into(), path: format!("{title}.md"), kind: String::new(), start: None, end: None, text: String::new() };
        let merged = merge_hits(vec![
            (Source::Vault, hit("v1")),
            (Source::Vault, hit("v2")),
            (Source::Vault, hit("v3")),
            (Source::Memory("rizoma".into()), hit("m1")),
        ]);
        let titles: Vec<&str> = merged.iter().map(|(_, h)| h.title.as_str()).collect();
        assert_eq!(titles, ["m1", "v1", "v2", "v3"], "a memória entra no topo e a ordem de cada fonte se mantém");
        assert!(merge_hits(Vec::new()).is_empty());
    }

    fn found(origin: Origin, project: Option<&str>, path: &str, title: &str, matched: usize) -> Located {
        let found = crate::busca::Found { origin, rel: path.into(), path: path.into(), title: title.into(), score: 1.0, matched };
        Located { found, project: project.map(str::to_owned), note_path: path.into() }
    }

    fn hit(title: &str, path: &str, text: &str) -> Hit {
        Hit { title: title.into(), path: path.into(), kind: String::new(), start: None, end: None, text: text.into() }
    }

    #[test]
    fn linhas_juntam_as_duas_fontes_sem_repetir_a_mesma_nota() {
        let list = [found(Origin::Obsidian, None, "a/padaria.md", "Padaria", 3), found(Origin::Memory, Some("rizoma"), "notes/x.md", "Decisão", 1)];
        let hits = vec![
            (Source::Vault, hit("Padaria", "a/padaria.md", "site da [padaria]\ncom cardápio")),
            (Source::Vault, hit("Oficina", "b/oficina.md", "")),
            (Source::Memory("rizoma".into()), hit("Decisão", "notes/x.md", "")),
        ];
        let rows = build_rows(&list, &hits, 0, 30);
        let titles: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["Padaria", "Decisão", "Oficina"], "a nota achada pelas duas buscas aparece uma vez");
        assert_eq!(rows[0].snippet, "site da padaria com cardápio", "o trecho da busca no texto entra, sem marcação nem quebra de linha");
        assert_eq!(build_rows(&list, &hits, 1, 30).iter().filter(|r| r.origin == Origin::Memory).count(), 0, "só Obsidian");
        assert!(build_rows(&list, &hits, 2, 30).iter().all(|r| r.origin == Origin::Memory), "só AI Memory");
        assert_eq!(build_rows(&list, &hits, 0, 2).len(), 2, "respeita o limite");
    }

    /// Os registros do vault (milhares) enchiam a lista e o AI Memory nunca aparecia.
    #[test]
    fn lista_nao_deixa_uma_fonte_esconder_a_outra() {
        let mut list: Vec<Located> = (0..40).map(|i| found(Origin::Obsidian, None, &format!("r/{i}.md"), "Registro", 2)).collect();
        list.push(found(Origin::Memory, Some("rizoma"), "notes/decisao.md", "Decisão", 2));
        let rows = build_rows(&list, &[], 0, 2 * PER_SOURCE);
        assert!(rows.iter().any(|r| r.origin == Origin::Memory), "a memória do AI Memory aparece mesmo atrás de 40 notas do vault");
        assert_eq!(rows.iter().filter(|r| r.origin == Origin::Obsidian).count(), PER_SOURCE);
    }

    /// v0.2.2: a barra de relevância do vídeo sai da nota do índice, relativa à melhor da busca; quem veio só do texto
    /// completo fica sem barra (não há nota para mostrar).
    #[test]
    fn relevancia_e_relativa_a_melhor_nota_da_busca() {
        let mut a = found(Origin::Obsidian, None, "a.md", "A", 2);
        a.found.score = 8.0;
        let mut b = found(Origin::Obsidian, None, "b.md", "B", 1);
        b.found.score = 2.0;
        let rows = build_rows(&[a, b], &[(Source::Vault, hit("C", "c.md", "trecho"))], 0, 10);
        assert_eq!(rows[0].relevancia, Some(1.0));
        assert_eq!(rows[1].relevancia, Some(0.25));
        assert_eq!(rows[2].relevancia, None);
    }

    #[test]
    fn nota_mostra_o_texto_sem_o_cabecalho_de_propriedades() {
        assert_eq!(strip_frontmatter("---\ntitle: A\ntags: [x]\n---\n\n# Corpo\nTexto"), "# Corpo\nTexto");
        assert_eq!(strip_frontmatter("---\r\ntitle: A\r\n---\r\nCorpo"), "Corpo");
        assert_eq!(strip_frontmatter("# Sem cabeçalho"), "# Sem cabeçalho");
        assert_eq!(strip_frontmatter("---\nnunca fecha"), "---\nnunca fecha", "cabeçalho sem fim não apaga a nota");
    }

    #[test]
    fn nota_ao_lado_so_com_largura_de_sobra() {
        assert!(preview_beside(1200.0));
        assert!(!preview_beside(796.0), "em 860 de janela a nota ocupa o lugar da lista");
    }
}
