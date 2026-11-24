//! Tela "Configurações" (as settings do T3 Code, `apps/web` settings, adaptadas): aparência com tema escuro (padrão),
//! claro ou do sistema, a voz (modelos locais do ditado, em `ditado.rs`), os padrões das conversas novas (modo, acesso, esforço, modelo por CLI) e os atalhos.
//! Tudo grava em arquivos locais do Rizoma (`padroes.json`, `atalhos.json`), sem servidor nem conta.

use super::*;

#[path = "ajustes/nucleo.rs"]
pub(crate) mod nucleo;
#[path = "ajustes/paginas.rs"]
mod paginas;
#[path = "ajustes/redefinir.rs"]
pub(in crate::desktop) mod redefinir; // ENCAIXE paridade-c: botão de redefinir por ajuste (T3 #30925)
#[path = "ajustes/adiar.rs"]
pub(in crate::desktop) mod adiar; // ENCAIXE paridade-c: opções de adiar editáveis (T3 #33279)

pub(super) const EFFORTS: [(&str, &str); 5] = [("low", "Baixo"), ("medium", "Médio"), ("high", "Alto"), ("xhigh", "Muito alto"), ("max", "Máximo")];

fn mode_label(id: &str) -> &'static str {
    match id {
        "talk" => "Conversar",
        "plan" => "Planejar",
        _ => "Criar",
    }
}

fn access_label(id: &str) -> &'static str {
    match id {
        "read" => "Só leitura",
        "edit" => "Editar",
        "approve" => "Pedir aprovação",
        _ => "Acesso total",
    }
}

/// Texto de exemplo de um campo vazio, em cinza. Sem cor própria, o `override_text_color` do tema pintava a dica com a
/// tinta do texto e ela parecia um valor já preenchido (no escuro, branco).
fn dica(texto: &str) -> RichText {
    RichText::new(texto).color(c_muted())
}

/// Contador de linhas de um [`grupo`]: da segunda em diante cada linha abre com um fio.
pub(super) struct Linhas(usize);

/// Grupo de ajustes (`SettingsGroup` do T3): um cartão de borda fina, raio de 12 px e sem folga própria; as linhas
/// ([`linha_controle`], [`linha_pilha`], [`linha_chave`]) levam a folga de 16 × 12 e são separadas por um fio.
pub(super) fn grupo(ui: &mut Ui, add: impl FnOnce(&mut Ui, &mut Linhas)) {
    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(raio::CARTAO).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui, &mut Linhas(0));
    });
    ui.add_space(espaco::S);
}

/// O corpo de uma linha (`SettingsRow`): fio em cima (menos na primeira) e folga de `px-4 py-3`.
fn linha_corpo<R>(ui: &mut Ui, linhas: &mut Linhas, add: impl FnOnce(&mut Ui) -> R) -> R {
    if linhas.0 > 0 {
        let topo = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), topo, Stroke::new(1.0_f32, c_line().gamma_multiply(0.8)));
    }
    linhas.0 += 1;
    Frame::new()
        .inner_margin(margem(espaco::L, espaco::M))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = espaco::XS;
            add(ui)
        })
        .inner
}

/// Título (14, negrito) e descrição (12,5, cinza) de uma linha.
fn titulo_e_descricao(ui: &mut Ui, titulo: &str, descricao: &str) {
    ui.add(egui::Label::new(bold(titulo, tipo::CORPO, c_ink())).wrap());
    if !descricao.is_empty() {
        ui.add(egui::Label::new(RichText::new(descricao).size(tipo::SECUNDARIO).color(c_muted())).wrap());
    }
}

/// Texto desenhado direto no pintor, sem nó de acessibilidade: o rótulo de uma chave é o da própria chave.
fn texto_mudo(ui: &mut Ui, texto: &str, fonte: FontId, cor: Color32, largura: f32) {
    let galley = ui.painter().layout(texto.to_owned(), fonte, cor, largura);
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, cor);
}

/// Janela estreita demais para texto e controle lado a lado: o controle desce para baixo do texto (como o T3 abaixo
/// de 32 rem).
const LARGURA_LADO_A_LADO: f32 = 460.0;

/// Linha com o texto à esquerda e um controle de `largura` px à direita, centrado na vertical.
pub(super) fn linha_controle(ui: &mut Ui, linhas: &mut Linhas, titulo: &str, descricao: &str, largura: f32, controle: impl FnOnce(&mut Ui)) {
    linha_corpo(ui, linhas, |ui| {
        let total = ui.available_width();
        if total < LARGURA_LADO_A_LADO {
            titulo_e_descricao(ui, titulo, descricao);
            ui.add_space(espaco::XS);
            ui.horizontal(controle);
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::XXL;
            ui.vertical(|ui| {
                ui.set_width((total - largura - espaco::XXL).max(120.0));
                ui.spacing_mut().item_spacing.y = espaco::XS;
                titulo_e_descricao(ui, titulo, descricao);
            });
            ui.allocate_ui_with_layout(vec2(largura, altura::CONTROLE), Layout::right_to_left(Align::Center), controle);
        });
    });
}

/// Linha com o texto em cima e o controle (seletores, campos) embaixo, na largura toda.
pub(super) fn linha_pilha(ui: &mut Ui, linhas: &mut Linhas, titulo: &str, descricao: &str, controle: impl FnOnce(&mut Ui)) {
    linha_corpo(ui, linhas, |ui| {
        titulo_e_descricao(ui, titulo, descricao);
        ui.add_space(espaco::XS);
        controle(ui);
    });
}

/// Linha de uma chave (`Switch` do T3). O rótulo de acessibilidade é `rotulo`, o que os testes de interface procuram.
pub(super) fn linha_chave(ui: &mut Ui, linhas: &mut Linhas, titulo: &str, descricao: &str, rotulo: &str, valor: &mut bool) {
    linha_corpo(ui, linhas, |ui| {
        let total = ui.available_width();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = espaco::XXL;
            let texto = (total - CHAVE.x - espaco::XXL).max(120.0);
            ui.vertical(|ui| {
                ui.set_width(texto);
                ui.spacing_mut().item_spacing.y = espaco::XS;
                texto_mudo(ui, titulo, font(tipo::CORPO, "dm-bold"), c_ink(), texto);
                if !descricao.is_empty() {
                    texto_mudo(ui, descricao, font(tipo::SECUNDARIO, "dm"), c_muted(), texto);
                }
            });
            ui.allocate_ui_with_layout(vec2(CHAVE.x, altura::CONTROLE), Layout::right_to_left(Align::Center), |ui| {
                chave(ui, valor, rotulo);
            });
        });
    });
}

/// Tamanho da chave: o `Switch` do T3 em `sm:` (polegar de 16 px, trilho de 30 × 18 px).
pub(super) const CHAVE: Vec2 = vec2(30.0, 18.0);

/// A chave liga/desliga: trilho menta quando ligada, neutro quando desligada, polegar que desliza.
pub(super) fn chave(ui: &mut Ui, valor: &mut bool, rotulo: &str) -> egui::Response {
    let (rect, mut resposta) = ui.allocate_exact_size(CHAVE, Sense::click());
    if resposta.clicked() {
        *valor = !*valor;
        resposta.mark_changed();
    }
    let ligada = *valor;
    resposta.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, ligada, rotulo));
    let t = motion::toggle(ui.ctx(), resposta.id.with("chave"), ligada, 0.2);
    let hover = motion::toggle(ui.ctx(), resposta.id.with("chave-h"), resposta.hovered(), estado::TRANSICAO);
    let desligada = mix(c_line(), c_ink(), 0.12 + 0.08 * hover);
    ui.painter().rect_filled(rect, 255, mix(desligada, c_destaque(), t));
    if resposta.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), 255, Stroke::new(2.0_f32, c_foco()), egui::StrokeKind::Outside);
    }
    let polegar = CHAVE.y - 4.0;
    let x = egui::lerp(rect.left() + 2.0 + polegar / 2.0..=rect.right() - 2.0 - polegar / 2.0, t);
    let cor = if ligada || !crate::tema::escuro() { c_paper() } else { c_muted() };
    ui.painter().circle_filled(pos2(x, rect.center().y), polegar / 2.0, cor);
    resposta
}

impl Desktop {
    pub(super) fn settings_page(&mut self, ui: &mut Ui) {
        masthead_em(
            ui,
            largura::PAGINA,
            "Configurações",
            "",
            "Geral, aparência, provedores, modelos, atalhos, MCP, uso, editor, notificações e código-fonte. Tudo fica neste computador.",
            Some(gravuras::Placa::Busto),
        );
        paginas::desenhar(self, ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_in_settings(w: f32, h: f32) -> egui_kittest::Harness<'static, Desktop> {
        let mut harness = egui_kittest::Harness::builder().with_size(vec2(w, h)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.page = Page::Settings;
            app
        });
        harness.run_steps(6);
        harness
    }

    #[test]
    fn configuracoes_mostram_tema_e_padroes_e_trocam_o_tema() {
        use egui_kittest::kittest::Queryable;
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        crate::tema::definir_escuro(false);
        let mut h = app_in_settings(1280.0, 4000.0);
        h.get_by_label("Aparência").click();
        h.run_steps(4);
        for label in ["Claro", "Escuro", "Sistema"] {
            assert!(h.query_all_by_label(label).next().is_some(), "falta “{label}”");
        }
        h.get_by_label("Conversas").click();
        h.run_steps(4);
        for label in ["Conversar", "Planejar", "Criar", "Só leitura", "Acesso total", "Médio"] {
            assert!(h.query_all_by_label(label).next().is_some(), "falta “{label}”");
        }
        h.get_by_label("Aparência").click();
        h.run_steps(4);
        h.get_by_label("Escuro").click();
        h.run_steps(4);
        assert_eq!(h.state_mut().theme_mode(), "dark");
        assert!(crate::tema::escuro(), "escolher Escuro aplica a paleta escura");
        h.get_by_label("Claro").click();
        h.run_steps(4);
        assert!(!crate::tema::escuro());
        h.get_by_label("Conversas").click();
        h.run_steps(4);
        h.get_by_label("Planejar").click();
        h.run_steps(3);
        assert_eq!(h.state_mut().padroes().mode, "plan");
        crate::tema::definir_escuro(false);
    }

    // Bug original: a dica dos campos vazios saía na cor do texto (branca no escuro) e parecia um caminho preenchido.
    #[test]
    fn dica_de_campo_vazio_sai_em_cinza() {
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        crate::tema::definir_escuro(true);
        let ctx = egui::Context::default();
        let style = ctx.style();
        let job = egui::WidgetText::from(dica("caminho do executável")).into_layout_job(&style, egui::FontSelection::Default, Align::LEFT);
        assert_eq!(job.sections[0].format.color, crate::tema::ESCURA.muted);
        crate::tema::definir_escuro(false);
    }

    // Bug original: com `override_text_color`, a dica de todo campo vazio do app (paleta, buscas, caminhos) saía branca
    // no escuro, como se o campo estivesse preenchido.
    #[test]
    fn dicas_de_todos_os_campos_saem_cinza_nos_dois_temas() {
        for (escuro, paleta) in [(true, crate::tema::ESCURA), (false, crate::tema::CLARA)] {
            let visuals = super::super::visuals_for(escuro);
            let ctx = egui::Context::default();
            ctx.set_visuals(visuals.clone());
            let job = egui::WidgetText::from("Buscar comandos…").into_layout_job(&ctx.style(), egui::FontSelection::Default, Align::LEFT);
            assert_eq!(job.sections[0].format.color, Color32::PLACEHOLDER, "a dica pega a cor de dica do TextEdit");
            assert_eq!(visuals.weak_text_color(), paleta.muted);
            assert_eq!(visuals.text_color(), paleta.ink, "o texto comum continua na tinta do tema");
            assert_eq!(visuals.widgets.inactive.text_color(), paleta.ink);
        }
    }

    #[test]
    fn configuracoes_cabem_na_janela_pequena() {
        use egui_kittest::kittest::Queryable;
        for (w, hgt) in [(1280.0_f32, 850.0_f32), (860.0, 620.0)] {
            let mut h = app_in_settings(w, hgt);
            h.get_by_label("Conversas").click();
            h.run_steps(4);
            let rects: Vec<_> = h.get_all_by_label_contains("Acesso").map(|n| n.rect()).collect();
            assert!(!rects.is_empty() && rects.iter().all(|r| r.max.x <= w + 0.5), "fora da janela {w}: {rects:?}");
        }
    }
}

#[cfg(test)]
mod tests_uso {
    use crate::ledger::{Prices, Tokens};
    use crate::padroes::{Padroes, is_hidden};

    #[test]
    fn preco_personalizado_vale_sobre_a_tabela() {
        let mut prices = Prices::from_litellm(r#"{"modelo-x":{"input_cost_per_token":0.000003,"output_cost_per_token":0.000015}}"#);
        let tokens = Tokens { uncached: 1_000_000, output: 1_000_000, ..Default::default() };
        assert!((prices.cost("modelo-x", &tokens).unwrap() - 18.0).abs() < 1e-9);
        prices.set_custom("modelo-x", 1.0, 2.0);
        assert!((prices.cost("modelo-x", &tokens).unwrap() - 3.0).abs() < 1e-9);
        prices.set_custom("so-meu", 5.0, 10.0);
        assert!(prices.cost("so-meu", &tokens).is_some(), "modelo fora da tabela passa a ter preço");
    }

    #[test]
    fn precos_e_modelos_escondidos_sobrevivem_ao_arquivo_e_lixo_e_descartado() {
        let raw = r#"{"prices":{"a":[1.0,2.0],"":[1.0,1.0],"b":[-1.0,2.0]},"hidden_models":["x","x"," ","y"]}"#;
        let p: Padroes = serde_json::from_str(raw).unwrap();
        let p = p.normalized();
        assert_eq!(p.prices.len(), 1);
        assert_eq!(p.hidden_models, ["x", "y"]);
        assert_eq!(p.theme, "dark", "v0.1.3: sem tema gravado, o padrão é o escuro");
        assert!(is_hidden(&p.hidden_models, "x", "z"));
        assert!(!is_hidden(&p.hidden_models, "x", "x"), "o modelo da conversa nunca some");
        assert!(!is_hidden(&p.hidden_models, "w", "z"));
    }
}

#[cfg(test)]
mod tests_provedores {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn caminho_escolhido_a_mao_troca_o_achado_e_cria_o_que_faltava() {
        let dir = std::env::temp_dir().join(format!("rizoma-provedores-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("meu-gemini.exe");
        std::fs::write(&exe, "x").unwrap();
        let achado = harness::Harness { label: "Claude Code".into(), delivery: harness::Delivery::Cli { exe: "C:/antigo/claude.exe".into(), style: harness::Style::Claude } };
        let mut list = vec![achado];
        let mut overrides = BTreeMap::new();
        overrides.insert("Gemini CLI".to_owned(), exe.display().to_string());
        overrides.insert("Claude Code".to_owned(), exe.display().to_string());
        overrides.insert("Grok CLI".to_owned(), dir.join("nao-existe.exe").display().to_string());
        overrides.insert("Programa Qualquer".to_owned(), exe.display().to_string());
        harness::apply_overrides(&mut list, &overrides);
        let exe_of = |label: &str| list.iter().find(|h| h.label == label).and_then(|h| match &h.delivery {
            harness::Delivery::Cli { exe, .. } => Some(exe.clone()),
            _ => None,
        });
        assert_eq!(exe_of("Claude Code"), Some(exe.clone()), "o caminho escolhido vale sobre o achado");
        assert_eq!(exe_of("Gemini CLI"), Some(exe.clone()), "CLI não achado passa a existir");
        assert_eq!(exe_of("Grok CLI"), None, "arquivo que não existe é ignorado");
        assert!(list.iter().all(|h| h.label != "Programa Qualquer"), "rótulo desconhecido é ignorado");
        assert_eq!(harness::version_of(&dir.join("nao-existe.exe")), "");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn configuracoes_tem_notificacoes_provedores_e_destino_e_as_chaves_gravam() {
        use egui_kittest::kittest::Queryable;
        let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        crate::tema::definir_escuro(false);
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1280.0, 4000.0)).build_eframe(|cc| {
            let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
            app.motion_on = false;
            app.page = Page::Settings;
            app
        });
        h.run_steps(8);
        h.get_by_label("Notificações").click();
        h.run_steps(4);
        assert!(h.query_all_by_label("Quando um turno terminar").next().is_some(), "falta a chave de turno terminado");
        h.get_by_label("Provedores").click();
        h.run_steps(4);
        for label in ["Claude Code", "Codex CLI", "Grok CLI", "OpenCode CLI", "Hermes Agent", "Cursor CLI", "Gemini CLI"] {
            assert!(h.query_all_by_label(label).next().is_some(), "falta “{label}”");
        }
        h.get_by_label("Projetos").click();
        h.run_steps(3);
        assert!(h.query_all_by_label("Conversa nova").next().is_some(), "falta o destino padrão");
        h.get_by_label("Notificações").click();
        h.run_steps(4);
        assert!(h.state_mut().padroes().notify.terminou);
        h.get_by_label("Quando um turno terminar").click();
        h.run_steps(4);
        assert!(!h.state_mut().padroes().notify.terminou, "a chave desliga o aviso de turno terminado");
        assert!(h.state_mut().padroes().notify.falhou, "as outras chaves ficam como estavam");
    }
}

#[cfg(test)]
#[path = "../../tests/regression/config-chave-de-ajuste-nao-grava.rs"]
mod config_chave_de_ajuste_nao_grava;
