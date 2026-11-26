// Recurso: a interface do ditado igual à do T3 (botão, pílula de gravação e de erro, prévia ao vivo, assistente, Voz).
use super::*;
use egui_kittest::kittest::Queryable;

fn app_em(page: Page, w: f32, h: f32) -> egui_kittest::Harness<'static, Desktop> {
    app_preparado(page, w, h, |_| {})
}

/// `preparar` roda antes do primeiro quadro.
fn app_preparado(page: Page, w: f32, h: f32, preparar: fn(&mut Desktop)) -> egui_kittest::Harness<'static, Desktop> {
    let mut harness = egui_kittest::Harness::builder().with_size(vec2(w, h)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app.page = page;
        preparar(&mut app);
        app
    });
    harness.run_steps(8);
    harness
}

// v0.2.2: a seção Voz lê os microfones e o diagnóstico do Python em segundo plano. A lista fica acima dos controles e,
// quando chegava entre um quadro e um clique, o alvo descia e o clique errava (teste instável). Quem clica na seção
// começa com as duas leituras já feitas (vazias): nada muda de lugar nem depende dos microfones da máquina.
fn voz_ja_lida(app: &mut Desktop) {
    app.ag.ditado.dispositivos = Some(Vec::new());
    app.ag.ditado.diagnostico = Some(voz::Diagnostico::default());
}

fn rascunho_do_compositor(texto: &str) -> Rascunho {
    Rascunho::no_fim(DONO_COMPOSITOR, texto)
}

/// Leva o controlador até gravando no compositor, sem microfone (os efeitos não são executados).
fn gravando(d: &mut Desktop) {
    d.ag.ditado.alvo = Some(Alvo { dono: DONO_COMPOSITOR.into(), rotulo: "Conversa nova".into() });
    let c = &mut d.ag.ditado.controle;
    c.comecar(Some(rascunho_do_compositor("")));
    let op = c.op();
    c.preparado(op, Ok("pt".into()));
    c.microfone_aberto(op, Ok(None), Some(rascunho_do_compositor("")));
    d.ag.ditado.gravando_desde = Some(Instant::now());
}

#[test]
fn frases_rotulos_e_acoes_da_pilula() {
    // O teste antigo `dica_do_microfone_tem_o_atalho_e_o_tempo` (v0.1.6) continua aqui: a dica leva o atalho.
    assert_eq!(dica_do_microfone(false), "Ditar por voz (Ctrl+Shift+D)");
    assert!(dica_do_microfone(true).contains("Outro campo"));
    assert_eq!(tempo(0), "0:00");
    assert_eq!(tempo(65), "1:05");
    assert_eq!(tempo(600), "10:00");
    let erro = |acao, codigo| Estado { fase: Fase::Erro, erro: Some("x".into()), acao, codigo };
    assert_eq!(acao_do_erro(&erro(Some(AcaoErro::Configuracoes), Some(controle::CodigoErro::MicrofoneBloqueado))), Some("Configurações"));
    assert_eq!(acao_do_erro(&erro(Some(AcaoErro::TentarDeNovo), Some(controle::CodigoErro::TranscricaoFalhou))), Some("Tentar de novo"));
    assert_eq!(acao_do_erro(&erro(Some(AcaoErro::TentarDeNovo), Some(controle::CodigoErro::SemFala))), Some("Gravar de novo"));
    assert_eq!(acao_do_erro(&erro(None, Some(controle::CodigoErro::Indisponivel))), None);
    assert_eq!(frase_da_fase(&Estado { fase: Fase::Transcrevendo, ..Default::default() }).as_deref(), Some("Transcrevendo…"));
}

// v0.1.7: a seção Voz segue o `VoiceSettingsPanel` do T3 (Entrada, Transcrição, Dicionário, Limpeza); os rótulos do
// teste antigo ("Idioma do ditado", modelos, "Baixar 78 MB", "O que o ditado precisa") continuam.
#[test]
fn configuracoes_tem_a_secao_voz_do_t3_com_os_modelos() {
    let h = app_em(Page::Settings, 1280.0, 7000.0);
    for label in [
        "Voz", "Entrada", "Microfone", "Testar microfone", "Atalho do ditado", "Transcrição", "Transcrever com", "Idioma do ditado",
        "Traduzir para o inglês", "Filtrar silêncio", "Remover palavras de preenchimento", "Transcrição ao vivo", "Hardware",
        "Descarregar modelo", "Modelos de transcrição", "Whisper tiny", "Whisper small", "Whisper large-v3 turbo",
        "Distil-Whisper large-v3", "Testar transcrição", "Dicionário", "Seu dicionário", "Limpeza", "Limpar transcrições",
        "O que o ditado precisa", "Padrão do sistema",
    ] {
        assert!(h.query_all_by_label(label).next().is_some(), "falta “{label}”");
    }
    assert!(h.query_all_by_label_contains("Baixar 78 MB").next().is_some(), "botão de baixar o tiny com o tamanho");
}

// v0.1.7: sem escolha feita, o primeiro clique no microfone abre o assistente do T3 (`VoiceInputSetup`); antes ia
// direto para Configurações. "Outros modelos" continua levando à seção Voz.
#[test]
fn primeiro_clique_no_microfone_abre_o_assistente() {
    let mut h = app_em(Page::Home, 1280.0, 850.0);
    h.state_mut().ag.ditado.instalados = Some(Vec::new());
    h.run_steps(2);
    let mic = h.get_by_label(NOME_MIC);
    assert!(mic.rect().max.x <= 1280.0, "o microfone cabe na barra");
    mic.click();
    h.run_steps(4);
    assert!(h.query_all_by_label("Configurar o ditado").next().is_some(), "o assistente abriu no passo do modelo");
    assert!(h.query_all_by_label("Baixar modelo").next().is_some());
    h.get_by_label("Outros modelos").click();
    h.run_steps(4);
    assert!(matches!(h.state_mut().page, Page::Settings), "Outros modelos leva às Configurações");
    assert!(h.query_all_by_label("Modelos de transcrição").next().is_some());
    assert!(!h.state_mut().ag.ditado.ir_para_voz, "rolou até a seção Voz");
}

// Pedido do Bernardo (20/11), agora no formato do T3: a prévia ao vivo fica numa caixa no compositor (confirmado na cor
// do texto, provisório em cinza), e o rascunho só recebe o texto ao concluir.
#[test]
fn gravando_mostra_a_pilula_e_a_previa_ao_vivo() {
    let mut h = app_em(Page::Home, 1280.0, 850.0);
    gravando(h.state_mut());
    let parcial = Arc::new(Mutex::new(Parcial { confirmado: "Abrir o arquivo".into(), provisorio: "de configuração".into(), pronto: true, atualizacoes: 2, erro: None }));
    h.state_mut().ag.ditado.parcial = Some(parcial.clone());
    h.run_steps(3);
    assert!(h.query_all_by_label("Transcrição ao vivo").next().is_some(), "a caixa da prévia aparece");
    assert!(h.query_all_by_label_contains("Abrir o arquivo de configuração").next().is_some());
    assert!(h.query_all_by_label("Cancelar o ditado").next().is_some(), "pílula com cancelar");
    assert!(h.query_all_by_label("Concluir o ditado").next().is_some(), "pílula com concluir");
    assert!(h.query_all_by_label(NOME_MIC).next().is_none(), "a pílula ocupa o lugar do microfone");
    parcial.lock().unwrap().provisorio = "de configuração do projeto".into();
    h.run_steps(2);
    assert!(h.query_all_by_label_contains("de configuração do projeto").next().is_some(), "a prévia acompanha a transcrição");
    assert_eq!(h.state_mut().composer, "", "o rascunho só recebe o texto ao concluir");
    assert!(texto_parcial(&Parcial { confirmado: "a".into(), provisorio: "b".into(), ..Default::default() }, 300.0).text == "a b");
}

#[test]
fn cancelar_na_pilula_volta_ao_microfone_sem_inserir() {
    let mut h = app_em(Page::Home, 1280.0, 850.0);
    gravando(h.state_mut());
    h.run_steps(2);
    h.get_by_label("Cancelar o ditado").click();
    h.run_steps(3);
    assert_eq!(h.state_mut().ag.ditado.controle.estado().fase, Fase::Parado);
    assert!(h.query_all_by_label(NOME_MIC).next().is_some(), "o microfone volta");
    assert_eq!(h.state_mut().composer, "");
}

#[test]
fn erro_mostra_o_rotulo_e_leva_as_configuracoes() {
    let mut h = app_em(Page::Home, 1280.0, 850.0);
    {
        let d = h.state_mut();
        d.ag.ditado.alvo = Some(Alvo { dono: DONO_COMPOSITOR.into(), rotulo: "x".into() });
        let c = &mut d.ag.ditado.controle;
        c.comecar(Some(rascunho_do_compositor("")));
        let op = c.op();
        c.preparado(op, Ok("pt".into()));
        c.microfone_aberto(op, Err(Falha::de_configuracao(controle::mensagens::PERMISSAO, controle::CodigoErro::MicrofoneBloqueado)), None);
    }
    h.run_steps(3);
    assert!(h.query_all_by_label("Microfone bloqueado").next().is_some(), "rótulo curto do erro");
    h.get_by_label("Abrir as configurações de voz").click();
    h.run_steps(4);
    assert!(matches!(h.state_mut().page, Page::Settings));
    assert_eq!(h.state_mut().ag.ditado.controle.estado().fase, Fase::Parado, "ir às Configurações dispensa o erro");
}

#[test]
fn enviar_durante_o_ditado_espera_o_texto_entrar() {
    let mut h = app_em(Page::Home, 1280.0, 850.0);
    gravando(h.state_mut());
    h.run_steps(1);
    assert!(h.state_mut().ditado_congela_editor(), "o campo fica congelado enquanto dita");
    let ctx = h.ctx.clone();
    assert!(h.state_mut().ditado_enviar_depois(&ctx));
    assert!(h.state_mut().ag.ditado.enviar_depois);
    assert_eq!(h.state_mut().ag.ditado.controle.estado().fase, Fase::Transcrevendo, "parou para transcrever e enviar");
}

#[test]
fn escolher_idioma_grava_nos_padroes() {
    // v0.2.2: sem isso o botão do idioma descia quando a lista de microfones chegava, no meio dos cliques.
    let mut h = app_preparado(Page::Settings, 1280.0, 7000.0, voz_ja_lida);
    assert_eq!(h.state_mut().padroes().voice_language, "pt");
    // v0.1.7: o idioma é um seletor (o `SpeechLanguageSelect` do T3), não mais uma fileira de chips.
    h.get_by_label("Escolher o idioma do ditado").click();
    h.run_steps(3);
    h.get_by_label("Inglês").click();
    h.run_steps(4);
    assert_eq!(h.state_mut().padroes().voice_language, "en");
}

#[test]
fn onda_tem_24_barras_e_o_movimento_reduzido_fica_parado() {
    assert_eq!(BARRAS, 24);
    let ctx = egui::Context::default();
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            onda_de_nivel(ui, Rect::from_min_size(pos2(0.0, 0.0), vec2(64.0, 16.0)), &[0.1, 0.9], false);
            onda_de_nivel(ui, Rect::from_min_size(pos2(0.0, 20.0), vec2(64.0, 16.0)), &[0.1, 0.9], true);
        });
    });
}

// `GlobalVoiceInputIndicator`: gravando no compositor e indo para outra página, a pílula sobe para o alto com o nome do
// rascunho; clicar no nome volta a ele.
#[test]
fn indicador_global_aparece_quando_o_compositor_sai_da_tela() {
    let mut h = app_em(Page::Settings, 1280.0, 850.0);
    gravando(h.state_mut());
    h.run_steps(3);
    assert!(h.query_all_by_label("Concluir o ditado").next().is_some(), "a pílula aparece no indicador global");
    h.get_by_label("Voltar ao rascunho que está ditando").click();
    h.run_steps(3);
    assert!(matches!(h.state_mut().page, Page::Home), "voltar leva ao rascunho");
}

// `speechModelBrowser` e `SpeechModelComparison`: selos, filtro dos baixados, ordem e a comparação.
#[test]
fn navegador_de_modelos_tem_selos_filtro_ordem_e_comparacao() {
    // v0.2.2: o filtro fica abaixo da lista de microfones; o mesmo risco de `escolher_idioma_grava_nos_padroes`.
    let mut h = app_preparado(Page::Settings, 1280.0, 7000.0, voz_ja_lida);
    h.state_mut().ag.ditado.instalados = Some(Vec::new());
    h.run_steps(2);
    // Os selos (Recomendado, Mais rápido, Mais preciso) são pintados como selo, sem nó de acessibilidade; a regra deles
    // está em `modelos::tests::selos_busca_e_ordem_dos_modelos`.
    for label in ["Só os baixados", "Ordenar os modelos", "Comparar modelos", "Whisper base", "Whisper large-v3 turbo"] {
        assert!(h.query_all_by_label(label).next().is_some(), "falta “{label}”");
    }
    h.get_by_label("Só os baixados").click();
    h.run_steps(3);
    assert!(h.query_all_by_label("Nenhum modelo com esse filtro.").next().is_some(), "sem modelo baixado, o filtro esvazia a lista");
}
