//! D1: diff por commit e links de commit (docs/user/source-control.md, "Review turn changes"). Na aba "Commits"
//! do painel de diff aparecem os 100 commits mais novos da branch; clicar em um mostra o que ele mudou (um merge
//! mostra contra o primeiro pai). O campo de cima aceita um link de commit (GitHub, GitLab, Bitbucket, Forgejo,
//! Gitea, Azure DevOps) ou um sha: se o repositório da thread tem o commit, abre aqui; senão o link de pull request
//! abre o pull request e os outros abrem no navegador. A lógica está em `crate::t3::diff`; aqui fica só a janela.

use super::*;
use crate::t3::diff::{self, CommitInfo, CommitLink, FileDiff, LineKind};
use std::sync::Arc;


#[derive(Default)]
pub(super) struct Commits {
    pub open: bool,
    /// A pasta de onde a lista veio (a lista recarrega quando a thread muda de pasta).
    cwd: String,
    list: Vec<CommitInfo>,
    list_rx: Option<mpsc::Receiver<Option<Vec<CommitInfo>>>>,
    loading: bool,
    picked: Option<String>,
    diff_rx: Option<mpsc::Receiver<(String, Option<String>)>>,
    diff_for: String,
    files: Arc<Vec<FileDiff>>,
    picked_file: Option<String>,
    link: String,
    note: String,
}

/// O que fazer com o texto colado no campo "link ou sha".
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Destino {
    /// Abrir este commit aqui.
    Local(String),
    /// Abrir esta página no navegador.
    Navegador(String),
    Invalido,
}

/// Decide o destino de um link ou sha. `tem_local` diz se o repositório da thread tem o commit.
pub(super) fn destino(texto: &str, tem_local: impl Fn(&str) -> bool) -> Destino {
    let texto = texto.trim();
    if diff::is_sha(texto) {
        return if tem_local(&texto.to_ascii_lowercase()) { Destino::Local(texto.to_ascii_lowercase()) } else { Destino::Invalido };
    }
    match diff::parse_commit_link(texto) {
        Some(CommitLink::Commit { sha, .. }) if tem_local(&sha) => Destino::Local(sha),
        Some(CommitLink::PullCommit { sha, .. }) if tem_local(&sha) => Destino::Local(sha),
        Some(CommitLink::PullCommit { pr_url, .. }) => Destino::Navegador(pr_url),
        Some(CommitLink::Commit { .. }) => Destino::Navegador(texto.to_owned()),
        None => Destino::Invalido,
    }
}

fn open_in_browser(url: String) {
    std::thread::spawn(move || {
        let mut command = std::process::Command::new("rundll32");
        command.args(["url.dll,FileProtocolHandler", &url]);
        let _ = crate::local::hidden(&mut command).spawn();
    });
}

impl Desktop {
    fn commits_reload(&mut self, ctx: &egui::Context, cwd: &str) {
        let (sender, receiver) = mpsc::channel();
        let (path, wake) = (PathBuf::from(cwd), ctx.clone());
        thread::spawn(move || {
            let _ = sender.send(diff::list_commits(&path, diff::COMMIT_LIMIT));
            wake.request_repaint();
        });
        let state = &mut self.t3.commits;
        state.cwd = cwd.to_owned();
        state.list_rx = Some(receiver);
        state.loading = true;
        state.list.clear();
        state.picked = None;
        state.files = Arc::new(Vec::new());
        state.note.clear();
    }

    fn commits_pick(&mut self, ctx: &egui::Context, cwd: &str, sha: String) {
        let (sender, receiver) = mpsc::channel();
        let (path, wake, key) = (PathBuf::from(cwd), ctx.clone(), sha.clone());
        thread::spawn(move || {
            let _ = sender.send((key.clone(), diff::commit_diff(&path, &key)));
            wake.request_repaint();
        });
        let state = &mut self.t3.commits;
        state.picked = Some(sha);
        state.diff_rx = Some(receiver);
        state.files = Arc::new(Vec::new());
        state.picked_file = None;
    }

    /// Abre a aba "Commits" do painel de diff. Devolve `true` se desenhou (o painel não desenha o resto).
    pub(super) fn t3_commits_view(&mut self, ui: &mut Ui, cwd: &str) -> bool {
        if !self.t3.commits.open {
            return false;
        }
        if self.t3.commits.cwd != cwd {
            self.commits_reload(ui.ctx(), cwd);
        }
        if let Some(rx) = &self.t3.commits.list_rx
            && let Ok(answer) = rx.try_recv()
        {
            self.t3.commits.list_rx = None;
            self.t3.commits.loading = false;
            match answer {
                Some(list) => self.t3.commits.list = list,
                None => self.t3.commits.note = "Esta pasta não é um repositório git (ou ainda não tem commits).".into(),
            }
        }
        if let Some(rx) = &self.t3.commits.diff_rx
            && let Ok((sha, text)) = rx.try_recv()
        {
            self.t3.commits.diff_rx = None;
            if self.t3.commits.picked.as_deref() == Some(sha.as_str()) {
                self.t3.commits.diff_for = sha;
                self.t3.commits.files = Arc::new(text.map(|t| diff::parse_unified(&t)).unwrap_or_default());
            }
        }
        // Campo de link ou sha.
        let mut open_link = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let width = (ui.available_width() - 70.0).max(80.0);
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.t3.commits.link)
                    .hint_text("Link de commit ou sha")
                    .font(FontId::monospace(12.5))
                    .desired_width(width),
            );
            let go = ui.add_enabled(!self.t3.commits.link.trim().is_empty(), egui::Button::new("Abrir"));
            if go.clicked() || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                open_link = true;
            }
        });
        if open_link {
            let text = std::mem::take(&mut self.t3.commits.link);
            let path = PathBuf::from(cwd);
            match destino(&text, |sha| diff::commit_exists(&path, sha)) {
                Destino::Local(sha) => {
                    self.t3.commits.note.clear();
                    self.commits_pick(ui.ctx(), cwd, sha);
                }
                Destino::Navegador(url) => {
                    self.t3.commits.note = "Este commit não está no repositório da thread: abri o link no navegador.".into();
                    open_in_browser(url);
                }
                Destino::Invalido => self.t3.commits.note = "Não achei esse commit nesta pasta.".into(),
            }
        }
        ui.add_space(4.0);
        if self.t3.commits.loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Lendo os commits…").size(13.0).color(c_muted()));
            });
        }
        if !self.t3.commits.note.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.t3.commits.note).size(13.0).color(c_muted())).wrap());
        }
        let list = std::mem::take(&mut self.t3.commits.list);
        let picked = self.t3.commits.picked.clone();
        let mut choose: Option<String> = None;
        egui::ScrollArea::vertical().id_salt("t3-commits-lista").max_height((ui.available_height() * 0.34).max(90.0)).show(ui, |ui| {
            for commit in &list {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), altura::LINHA_DUPLA), Sense::click());
                let selected = picked.as_deref() == Some(commit.sha.as_str());
                let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
                if selected {
                    ui.painter().rect_filled(rect, raio::LINHA, fundo_do_commit_escolhido());
                } else if hover > 0.0 {
                    ui.painter().rect_filled(rect, raio::LINHA, camada(estado::HOVER, hover));
                }
                // Assunto em cima (14), sha e data embaixo (mono 11,5, cinza), como a linha de commit do T3.
                let clip = ui.painter().with_clip_rect(rect.shrink2(vec2(espaco::S, 0.0)));
                let assunto: String = if commit.subject.chars().count() > 70 { commit.subject.chars().take(69).collect::<String>() + "…" } else { commit.subject.clone() };
                clip.text(pos2(rect.left() + espaco::M, rect.top() + 14.0), Align2::LEFT_CENTER, assunto, font(tipo::CORPO, "dm"), c_ink());
                let sha = ui.painter().text(pos2(rect.left() + espaco::M, rect.bottom() - 13.0), Align2::LEFT_CENTER, &commit.short, FontId::monospace(tipo::META), c_muted());
                ui.painter().text(pos2(sha.right() + espaco::S, rect.bottom() - 13.0), Align2::LEFT_CENTER, &commit.date, FontId::monospace(tipo::META), c_muted());
                if response.on_hover_text(format!("{} · {}", commit.author, commit.sha)).clicked() {
                    choose = Some(commit.sha.clone());
                }
            }
            if list.is_empty() && !self.t3.commits.loading && self.t3.commits.note.is_empty() {
                ui.label(RichText::new("Nenhum commit nesta pasta.").size(13.0).color(c_muted()));
            }
        });
        self.t3.commits.list = list;
        if let Some(sha) = choose {
            self.commits_pick(ui.ctx(), cwd, sha);
        }
        ui.add_space(6.0);
        let files = self.t3.commits.files.clone();
        if self.t3.commits.picked.is_some() && files.is_empty() {
            let text = if self.t3.commits.diff_rx.is_some() { "Lendo o commit…" } else { "Este commit não mudou nenhum arquivo." };
            ui.label(RichText::new(text).size(13.0).color(c_muted()));
            return true;
        }
        if files.is_empty() {
            return true;
        }
        let file_path = self.t3.commits.picked_file.clone().filter(|p| files.iter().any(|f| f.path() == p)).unwrap_or_else(|| files[0].path().to_owned());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            for file in files.iter() {
                let name = file.path().rsplit('/').next().unwrap_or(file.path());
                if chip(ui, name, file.path() == file_path).on_hover_text(file.path()).clicked() {
                    self.t3.commits.picked_file = Some(file.path().to_owned());
                }
            }
        });
        let Some(file) = files.iter().find(|f| f.path() == file_path) else { return true };
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CONTROLE).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            cabecalho_do_arquivo(ui, file);
            linhas_do_arquivo(ui, file, ("t3-commit-linhas", &file_path), LIMITE_DE_LINHAS);
        });
        true
    }
}

/// Quantas linhas de diff o painel desenha de um arquivo (o resto fica atrás do aviso de diff longo).
pub(in crate::desktop) const LIMITE_DE_LINHAS: usize = 3000;

/// Os textos de `DiffStatLabel`: `+12` e `−3`, com a contagem compacta (999, 1,2k, 12k, 1m).
pub(in crate::desktop) fn textos_da_contagem(adicoes: u32, remocoes: u32) -> (String, String) {
    (format!("+{}", diff::compact_count(adicoes as u64)), format!("−{}", diff::compact_count(remocoes as u64)))
}

/// `+N −N` (`DiffStatLabel`, layout "inline"), na altura da linha.
/// v0.2.2: monocromático como no vídeo: `+N` na tinta, `−N` em cinza (sem verde/vermelho).
pub(in crate::desktop) fn contagem_mais_menos(ui: &mut Ui, adicoes: u32, remocoes: u32, tamanho: f32) {
    let (mais, menos) = textos_da_contagem(adicoes, remocoes);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = espaco::XS;
        ui.label(RichText::new(mais).monospace().size(tamanho).color(cor_mais()));
        ui.label(RichText::new(menos).monospace().size(tamanho).color(cor_menos()));
    });
}

/// v0.2.2: cor do `+N` e da linha somada (a tinta) e do `−N` e da linha removida (cinza).
pub(in crate::desktop) fn cor_mais() -> Color32 {
    c_ink()
}

pub(in crate::desktop) fn cor_menos() -> Color32 {
    c_muted()
}

/// v0.2.2: fundo da linha somada (branco 8 % no escuro) e da removida (um véu mais fraco), sem verde nem vermelho.
pub(in crate::desktop) fn fundo_somada() -> Color32 {
    c_ink().gamma_multiply(0.08)
}

pub(in crate::desktop) fn fundo_removida() -> Color32 {
    c_ink().gamma_multiply(0.03)
}

pub(in crate::desktop) fn largura_da_contagem(ui: &Ui, adicoes: u32, remocoes: u32) -> f32 {
    let (mais, menos) = textos_da_contagem(adicoes, remocoes);
    let fonte = FontId::monospace(tipo::SELO);
    let medir = |t: String| ui.painter().layout_no_wrap(t, fonte.clone(), c_ink()).size().x;
    medir(mais) + medir(menos) + espaco::S
}

/// A contagem de uma linha da árvore, encostada na direita (`ml-auto font-mono text-3xs tabular-nums`).
pub(in crate::desktop) fn pintar_contagem(ui: &Ui, direita: egui::Pos2, adicoes: u32, remocoes: u32) {
    let (mais, menos) = textos_da_contagem(adicoes, remocoes);
    let fonte = FontId::monospace(tipo::SELO);
    let del = ui.painter().text(direita, Align2::RIGHT_CENTER, menos, fonte.clone(), cor_menos());
    ui.painter().text(pos2(del.left() - espaco::S, direita.y), Align2::RIGHT_CENTER, mais, fonte, cor_mais());
}

/// Cabeçalho do cartão de um arquivo: ícone, caminho e a contagem do arquivo à direita.
pub(in crate::desktop) fn cabecalho_do_arquivo(ui: &mut Ui, file: &FileDiff) {
    Frame::new().inner_margin(margem(espaco::M, espaco::S)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        // Altura de uma linha: sem ela o `Align::Center` centrava o cabeçalho na altura livre e jogava o diff para o fim.
        ui.allocate_ui_with_layout(vec2(ui.available_width(), altura::CONTROLE), Layout::right_to_left(Align::Center), |ui| {
            if !(file.additions == 0 && file.deletions == 0) {
                contagem_mais_menos(ui, file.additions, file.deletions, tipo::META);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(icone::PADRAO), Sense::hover());
                icon(ui.painter(), r, Icon::File, c_muted());
                ui.add(egui::Label::new(bold(file.path(), tipo::CORPO, c_ink())).truncate());
            });
        });
    });
}

/// O cabeçalho `@@ -a,b +c,d @@ função` em duas partes: o intervalo e o trecho de código que vem depois dele.
pub(in crate::desktop) fn partes_do_cabecalho(cabecalho: &str) -> (&str, &str) {
    match cabecalho.get(2..).and_then(|resto| resto.find("@@")) {
        Some(i) => {
            let fim = i + 4;
            (cabecalho[..fim].trim_end(), cabecalho[fim..].trim())
        }
        None => (cabecalho.trim(), ""),
    }
}

/// O que o leitor de tela diz de uma linha do diff: a cor sozinha não conta qual saiu e qual entrou (T3 #40152).
pub(in crate::desktop) fn rotulo_para_leitor_de_tela(kind: LineKind, texto: &str) -> String {
    match kind {
        LineKind::Del => format!("Removida: {texto}"),
        LineKind::Add => format!("Adicionada: {texto}"),
        LineKind::Context => texto.to_owned(),
    }
}

/// Altura fixa de uma linha do diff (a virtualização depende dela). v0.2.2: 24, mais perto das linhas de 46 px de
/// vídeo (≈ 30) sem perder densidade.
const ALTURA_DA_LINHA: f32 = 24.0;
/// v0.2.2: fonte mono do diff (23 px de vídeo ≈ 15; 13 cabe no painel lateral).
const MONO_DO_DIFF: f32 = 13.0;

/// Quantas linhas de diff foram de fato desenhadas no último quadro (os testes provam que só as à vista são).
pub(in crate::desktop) static LINHAS_DESENHADAS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// As linhas de um arquivo: faixa de cabeçalho de cada trecho, número da linha, sinal e texto em fonte mono. Linhas
/// somadas e removidas ganham o fundo `diff-addition`/`diff-deletion` do T3 e a faixa do número um tom mais forte.
/// Só as linhas à vista (mais uma margem) são medidas e pintadas: as outras viram espaço de altura fixa (o `@pierre/diffs`
/// do T3 também virtualiza). Passando de `limite`, o aviso diz quantas linhas ficaram ocultas.
pub(in crate::desktop) fn linhas_do_arquivo(ui: &mut Ui, file: &FileDiff, id: impl std::hash::Hash, limite: usize) {
    if file.binary {
        ui.label(RichText::new("   Arquivo binário: sem prévia.").size(tipo::CONTROLE).color(c_muted()));
    }
    let caminho = file.path().to_owned();
    let escolhidas = linhas_escolhidas(ui.ctx(), &caminho);
    let total: usize = file.hunks.iter().map(|h| h.lines.len()).sum();
    let ocultas = total.saturating_sub(limite);
    LINHAS_DESENHADAS.store(0, std::sync::atomic::Ordering::Relaxed);
    egui::ScrollArea::both().id_salt(id).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let mono = FontId::monospace(MONO_DO_DIFF);
        // A faixa visível (com folga): o que cai fora dela só reserva a altura.
        let clip = ui.clip_rect();
        let (topo_visivel, fim_visivel) = (clip.top() - 400.0, clip.bottom() + 400.0);
        // Largura da rolagem lateral: a da linha mais longa (fonte mono: largura igual por caractere), sem medir texto.
        let largura_do_caractere = ui.fonts(|f| f.glyph_width(&mono, '0'));
        let mais_longa = file.hunks.iter().flat_map(|h| h.lines.iter()).take(limite).map(|l| l.text.chars().count()).max().unwrap_or(0);
        let largura_da_linha = (mais_longa as f32 * largura_do_caractere + 92.0).min(200_000.0).max(ui.available_width());
        let mut y = ui.cursor().top();
        let mut restante = limite;
        for hunk in &file.hunks {
            if restante == 0 {
                break;
            }
            let (intervalo, trecho) = partes_do_cabecalho(&hunk.header);
            if y + altura::PEQUENO >= topo_visivel && y <= fim_visivel {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(600.0), altura::PEQUENO), Sense::hover());
                ui.painter().rect_filled(rect, 0, camada(0.04, 1.0));
                let fim = ui.painter().text(pos2(rect.left() + espaco::M, rect.center().y), Align2::LEFT_CENTER, intervalo, FontId::monospace(tipo::META), c_muted());
                if !trecho.is_empty() {
                    ui.painter().text(pos2(fim.right() + espaco::S, rect.center().y), Align2::LEFT_CENTER, trecho, FontId::monospace(tipo::META), c_ink().gamma_multiply(0.7));
                }
            } else {
                ui.add_space(altura::PEQUENO);
            }
            y += altura::PEQUENO;
            let quantas = hunk.lines.len().min(restante);
            restante -= quantas;
            let primeira = (((topo_visivel - y) / ALTURA_DA_LINHA).floor().max(0.0) as usize).min(quantas);
            let ultima = (((fim_visivel - y) / ALTURA_DA_LINHA).ceil().max(0.0) as usize).min(quantas).max(primeira);
            if primeira > 0 {
                ui.add_space(primeira as f32 * ALTURA_DA_LINHA);
            }
            for line in &hunk.lines[primeira..ultima] {
                LINHAS_DESENHADAS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let galley = crate::desktop::pr_diff_arquivo::galeria_da_linha(ui, &line.text, &mono); // ENCAIXE paridade-c: nota de linha cortada (T3 cutLineNotes)
                let (rect, resposta) = ui.allocate_exact_size(vec2((galley.size().x + 92.0).max(largura_da_linha), ALTURA_DA_LINHA), Sense::click());
                let numero_da_linha = line.new_no.or(line.old_no).map(|n| n as usize);
                if resposta.clicked() && let Some(n) = numero_da_linha {
                    let shift = ui.input(|i| i.modifiers.shift);
                    escolher_linha(ui.ctx(), &caminho, n, shift);
                }
                // v0.2.2: o diff do vídeo (q_041): linha somada com fundo branco 8 % e `+` branco; removida com véu fraco
                // e `−` cinza; nada de verde ou vermelho.
                let (bg, sign, color) = match line.kind {
                    LineKind::Add => (fundo_somada(), "+", cor_mais()),
                    LineKind::Del => (fundo_removida(), "−", cor_menos()),
                    LineKind::Context => (Color32::TRANSPARENT, "", c_muted()),
                };
                let rotulo = rotulo_para_leitor_de_tela(line.kind, &line.text);
                resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &rotulo));
                if let (Some(n), Some((a, b))) = (numero_da_linha, escolhidas)
                    && (a..=b).contains(&n)
                {
                    ui.painter().rect_filled(rect, 0, c_muted().gamma_multiply(0.22));
                }
                if bg != Color32::TRANSPARENT {
                    ui.painter().rect_filled(rect, 0, bg);
                }
                let number = line.new_no.or(line.old_no).map(|n| n.to_string()).unwrap_or_default();
                // Número da linha em cinza escuro (`#5a5a5a` no vídeo); nas somadas, o sinal ganha a tinta.
                ui.painter().text(pos2(rect.left() + 46.0, rect.center().y), Align2::RIGHT_CENTER, number, FontId::monospace(tipo::META), mix(c_muted(), c_card(), 0.35));
                ui.painter().text(pos2(rect.left() + 64.0, rect.center().y), Align2::CENTER_CENTER, sign, mono.clone(), color);
                ui.painter().galley(pos2(rect.left() + 80.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
            }
            if quantas > ultima {
                ui.add_space((quantas - ultima) as f32 * ALTURA_DA_LINHA);
            }
            y += quantas as f32 * ALTURA_DA_LINHA;
        }
        if ocultas > 0 {
            ui.label(RichText::new(format!("   Diff longo: mostrando as primeiras {} linhas ({} ocultas).", milhares(limite), milhares(ocultas))).size(tipo::SECUNDARIO).color(c_muted()));
        }
    });
}

const ID_LINHAS_ESCOLHIDAS: &str = "t3-diff-linhas-escolhidas";

/// Clique numa linha do diff escolhe a linha para comentar; Shift+clique estende até ela (`DiffPanel` do T3).
pub(in crate::desktop) fn escolher_linha(ctx: &egui::Context, caminho: &str, n: usize, estender: bool) {
    let id = egui::Id::new(ID_LINHAS_ESCOLHIDAS);
    let atual: Option<(String, usize, usize)> = ctx.data(|d| d.get_temp::<Option<(String, usize, usize)>>(id)).flatten();
    let novo = match atual {
        Some((p, a, b)) if estender && p == caminho => (p, a.min(n), b.max(n)),
        _ => (caminho.to_owned(), n, n),
    };
    ctx.data_mut(|d| d.insert_temp(id, Some(novo)));
}

/// Faixa de linhas escolhida no diff do arquivo, se houver.
pub(in crate::desktop) fn linhas_escolhidas(ctx: &egui::Context, caminho: &str) -> Option<(usize, usize)> {
    let v: Option<Option<(String, usize, usize)>> = ctx.data(|d| d.get_temp(egui::Id::new(ID_LINHAS_ESCOLHIDAS)));
    v.flatten().filter(|(p, _, _)| p == caminho).map(|(_, a, b)| (a, b))
}

pub(in crate::desktop) fn limpar_linhas(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(ID_LINHAS_ESCOLHIDAS), None::<(String, usize, usize)>));
}

/// `3000` vira `3.000`.
fn milhares(n: usize) -> String {
    let texto = n.to_string();
    let mut saida = String::new();
    for (i, c) in texto.chars().enumerate() {
        if i > 0 && (texto.len() - i) % 3 == 0 {
            saida.push('.');
        }
        saida.push(c);
    }
    saida
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_ou_sha_decide_entre_abrir_aqui_ou_no_navegador() {
        let tem = |sha: &str| sha.starts_with("abcdef1");
        assert_eq!(destino("abcdef1234", tem), Destino::Local("abcdef1234".into()));
        assert_eq!(destino("ABCDEF1234", tem), Destino::Local("abcdef1234".into()));
        assert_eq!(destino("1234567", tem), Destino::Invalido, "sha que o repositório não tem");
        assert_eq!(destino("https://github.com/o/r/commit/abcdef1234", tem), Destino::Local("abcdef1234".into()));
        let fora = "https://gitlab.com/o/r/-/commit/9999999";
        assert_eq!(destino(fora, tem), Destino::Navegador(fora.into()));
        assert_eq!(destino("https://github.com/o/r/pull/7/commits/9999999", tem), Destino::Navegador("https://github.com/o/r/pull/7".into()), "commit de PR sem o commit local abre o PR");
        assert_eq!(destino("https://github.com/o/r/pull/7/commits/abcdef1234", tem), Destino::Local("abcdef1234".into()));
        assert_eq!(destino("qualquer coisa", tem), Destino::Invalido);
        assert_eq!(destino("--output=x", tem), Destino::Invalido);
    }
}

/// Fundo do commit escolhido na lista: a mesma camada neutra do arquivo escolhido na árvore.
pub(in crate::desktop) fn fundo_do_commit_escolhido() -> Color32 {
    camada(estado::SELECIONADO, 1.0)
}

#[cfg(test)]
#[path = "../../tests/regression/config-contagem-do-diff-sem-compactar.rs"]
mod config_contagem_do_diff_sem_compactar;
#[cfg(test)]
#[path = "../../tests/regression/config-commit-escolhido-ilegivel-no-escuro.rs"]
mod config_commit_escolhido_ilegivel_no_escuro;
