//! PRs › menu de contexto do link, cópia e abertura de links de PR no sistema.

use super::*;

/// Menu de contexto de um link de PR (`pullRequestLinkContextMenu`): copiar número, copiar link e abrir.
pub(super) fn menu_do_link(ui: &mut Ui, numero: u64, url: &str) {
    if ui.button("Copiar número").clicked() {
        copiar(ui.ctx(), format!("#{numero}"));
        ui.close();
    }
    if !url.is_empty() {
        if ui.button("Copiar link").clicked() {
            copiar(ui.ctx(), url.to_owned());
            ui.close();
        }
        if ui.button("Abrir no GitHub").clicked() {
            abrir_no_sistema_url(url);
            ui.close();
        }
    }
}

/// Copia para a área de transferência e guarda o último texto copiado (para os testes).
pub(super) fn copiar(ctx: &egui::Context, texto: String) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-ultimo-copiado"), texto.clone()));
    ctx.copy_text(texto);
}

/// Link da descrição do PR: endereço da web vai ao navegador; arquivo abre na aba Arquivos, resolvido na raiz do
/// repositório do PR (`git rev-parse --show-toplevel`, fora da janela) quando ela não é a pasta da conversa.
pub(in crate::desktop) fn abrir_link_da_descricao(ctx: &egui::Context, cwd: &str, href: &str) {
    use crate::contratos::link_descricao_pr as ldp;
    if ldp::e_endereco_web(href) {
        abrir_no_sistema_url(href.trim());
        return;
    }
    let (ctx, cwd, href) = (ctx.clone(), cwd.to_owned(), href.to_owned());
    std::thread::spawn(move || {
        let raiz = crate::gitops::git_output(std::path::Path::new(&cwd), &["rev-parse", "--show-toplevel"]).unwrap_or_default();
        let destino = ldp::caminho_no_painel(&href, raiz.trim(), &cwd);
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new("t3-arquivos-abrir"), destino);
            d.insert_temp(egui::Id::new("t3-aba-direita"), super::super::painel_direito::AbaDireita::Arquivos);
        });
        ctx.request_repaint();
    });
}

pub(super) fn abrir_no_sistema_url(url: &str) {
    super::super::painel_direito::abrir_no_sistema(std::path::Path::new(url));
}
