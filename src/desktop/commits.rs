//! D1: diff por commit e links de commit (docs/user/source-control.md, "Review turn changes"). Na aba "Commits"
//! do painel de diff aparecem os 100 commits mais novos da branch; clicar em um mostra o que ele mudou (um merge
//! mostra contra o primeiro pai). O campo de cima aceita um link de commit (GitHub, GitLab, Bitbucket, Forgejo,
//! Gitea, Azure DevOps) ou um sha: se o repositório da thread tem o commit, abre aqui; senão o link de pull request
//! abre o pull request e os outros abrem no navegador. A lógica está em `crate::t3::diff`; aqui fica só a janela.

use super::*;
use crate::t3::diff::{self, CommitInfo, CommitLink, FileDiff, LineKind};
use std::sync::Arc;

const ADD_FG: Color32 = Color32::from_rgb(4, 120, 87);
const DEL_FG: Color32 = Color32::from_rgb(185, 50, 36);
const ADD_BG: Color32 = Color32::from_rgb(214, 245, 229);
const DEL_BG: Color32 = Color32::from_rgb(252, 225, 219);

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
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
                let selected = picked.as_deref() == Some(commit.sha.as_str());
                if selected {
                    ui.painter().rect_filled(rect, 8, MINT.gamma_multiply(0.45));
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, 8, c_ink().gamma_multiply(0.05));
                }
                let sha = ui.painter().text(pos2(rect.left() + 8.0, rect.top() + 11.0), Align2::LEFT_CENTER, &commit.short, FontId::monospace(11.5), TEAL);
                ui.painter().text(pos2(sha.right() + 8.0, rect.top() + 11.0), Align2::LEFT_CENTER, &commit.date, FontId::monospace(11.0), c_muted());
                let subject: String = if commit.subject.chars().count() > 70 { commit.subject.chars().take(69).collect::<String>() + "…" } else { commit.subject.clone() };
                let clip = ui.painter().with_clip_rect(rect.shrink2(vec2(8.0, 0.0)));
                clip.text(pos2(rect.left() + 8.0, rect.bottom() - 11.0), Align2::LEFT_CENTER, subject, FontId::proportional(13.0), c_ink());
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
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(12).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if file.binary {
                ui.label(RichText::new("   Arquivo binário: sem prévia.").size(13.0).color(c_muted()));
            }
            egui::ScrollArea::both().id_salt(("t3-commit-linhas", &file_path)).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let mono = FontId::monospace(12.5);
                let mut shown = 0;
                for hunk in &file.hunks {
                    ui.label(RichText::new(&hunk.header).monospace().size(11.5).color(c_muted()));
                    for line in &hunk.lines {
                        shown += 1;
                        if shown > 2000 {
                            break;
                        }
                        let galley = ui.painter().layout_no_wrap(line.text.clone(), mono.clone(), c_ink());
                        let (rect, _) = ui.allocate_exact_size(vec2((galley.size().x + 60.0).max(ui.available_width()), 20.0), Sense::hover());
                        let (bg, sign, color) = match line.kind {
                            LineKind::Add => (ADD_BG, "+", ADD_FG),
                            LineKind::Del => (DEL_BG, "−", DEL_FG),
                            LineKind::Context => (Color32::TRANSPARENT, "", c_muted()),
                        };
                        if bg != Color32::TRANSPARENT {
                            ui.painter().rect_filled(rect, 0, bg);
                        }
                        ui.painter().text(pos2(rect.left() + 14.0, rect.center().y), Align2::CENTER_CENTER, sign, mono.clone(), color);
                        ui.painter().galley(pos2(rect.left() + 28.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
                    }
                }
                if shown > 2000 {
                    ui.label(RichText::new("   Diff longo: mostrando as primeiras 2.000 linhas.").size(12.5).color(c_muted()));
                }
            });
        });
        true
    }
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
