//! Painel direito › aba Scripts do projeto.

use super::*;

impl Desktop {
    pub(super) fn t3_scripts(&mut self, ui: &mut Ui, cwd: &str) {
        ui.label(display("Scripts do projeto", tipo::TITULO_SECAO, c_ink()));
        // `useT3ProjectFileScripts`: os do `t3.json` vêm primeiro. As leituras (t3.json, package.json, Cargo.toml e os
        // próprios) acontecem numa thread e ficam em cache: o quadro não toca o disco.
        let c = cwd.to_owned();
        let Some(dados) = scripts_em_cache().obter_renovando(ui.ctx(), cwd.to_owned(), std::time::Duration::from_secs(15), move || Arc::new(ler_scripts(&c))) else {
            ui.label(RichText::new("Lendo os scripts…").size(tipo::SECUNDARIO).color(c_muted()));
            return;
        };
        if let Some(aviso) = dados.aviso {
            ui.label(RichText::new(aviso).size(tipo::SECUNDARIO).color(c_muted()));
        }
        let scripts: Vec<Script> = dados.scripts.clone();
        let proprios = dados.proprios.clone();
        let mut remover_proprio: Option<String> = None;
        let campo_id = Id::new("t3-script-novo");
        let (mut novo_nome, mut novo_cmd): (String, String) = ui.ctx().data(|d| d.get_temp(campo_id)).unwrap_or_default();
        let mut salvar = false;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut novo_nome).hint_text("nome").desired_width(80.0));
            ui.add(egui::TextEdit::singleline(&mut novo_cmd).hint_text("comando").desired_width(160.0));
            salvar = ui.small_button("Salvar script").clicked();
        });
        if salvar && super::super::arquivos_extra::salvar_script(Path::new(cwd), &novo_nome, &novo_cmd).is_ok() {
            novo_nome.clear();
            novo_cmd.clear();
            scripts_em_cache().envelhecer(|k| k == cwd);
        }
        ui.ctx().data_mut(|d| d.insert_temp(campo_id, (novo_nome, novo_cmd)));
        if scripts.is_empty() {
            ui.add_space(espaco::XL);
            ui.vertical_centered(|ui| ui.label(RichText::new("Nenhum script em t3.json, package.json ou Cargo.toml.").size(tipo::SECUNDARIO).color(c_muted())));
            return;
        }
        let mut rodar: Option<Script> = None;
        for script in &scripts {
            ui.horizontal(|ui| {
                if ui.button("Executar").on_hover_text(&script.comando).clicked() {
                    rodar = Some(script.clone());
                }
                ui.label(RichText::new(&script.nome).size(tipo::MONO).color(c_ink()));
                ui.label(RichText::new(&script.comando).size(tipo::META).color(c_muted()));
                if proprios.iter().any(|p| p.nome == script.nome) && ui.small_button("Excluir").clicked() {
                    remover_proprio = Some(script.nome.clone());
                }
            });
        }
        if let Some(nome) = remover_proprio {
            let _ = super::super::arquivos_extra::remover_script(Path::new(cwd), &nome);
            scripts_em_cache().envelhecer(|k| k == cwd);
        }
        if let Some(script) = rodar {
            super::super::ajuda_anuncio::anunciar(ui.ctx(), &format!("Script {} iniciado no terminal.", script.nome));
            self.t3.term_open = true;
            let id = self.t3.abas.add(cwd);
            if let Some(aba) = self.t3.abas.tabs.iter_mut().find(|t| t.id == id) {
                aba.title = script.nome.clone();
                aba.pending = Some(script.comando);
            }
        }
    }
}
