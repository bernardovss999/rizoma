//! Ditado › controlador: rascunhos e inserção, começar/parar/cancelar e os efeitos do controlador.

use super::*;

impl Desktop {
    // ----------------------------------------------------------------------------------------------------------------
    // Rascunhos e inserção
    // ----------------------------------------------------------------------------------------------------------------

    pub(super) fn rascunho_do(&self, ctx: &egui::Context, dono: &str) -> Option<Rascunho> {
        if dono == DONO_COMPOSITOR {
            let n = self.composer.chars().count();
            let selecao = egui::TextEdit::load_state(ctx, Id::new(super::agentico::COMPOSER_ID))
                .and_then(|s| s.cursor.char_range())
                .map(|r| (r.primary.index.min(r.secondary.index).min(n), r.primary.index.max(r.secondary.index).min(n)))
                .unwrap_or((n, n));
            return Some(Rascunho { dono: dono.into(), texto: self.composer.clone(), selecao });
        }
        self.ag.ditado.campos.get(dono).cloned()
    }

    pub(super) fn inserir(&mut self, ctx: &egui::Context, dono: &str, texto: String, selecao: (usize, usize)) {
        if dono == DONO_COMPOSITOR {
            self.composer = texto;
            let id = Id::new(super::agentico::COMPOSER_ID);
            let mut estado = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
            estado.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(selecao.0), egui::text::CCursor::new(selecao.1))));
            estado.store(ctx, id);
            self.t3.focus_composer = true;
        } else {
            self.ag.ditado.pendentes.insert(dono.to_owned(), (texto, selecao));
        }
        if std::mem::take(&mut self.ag.ditado.enviar_depois) && dono == DONO_COMPOSITOR {
            // "Ditar e enviar": o texto entrou no rascunho; agora envia como o botão Enviar.
            // T3 #40553 (ENCAIXE paridade-b): se a pessoa trocou de conversa, envia na conversa onde o ditado começou.
            let origem: Option<Option<String>> = ctx.data_mut(|d| d.remove_temp(Id::new(crate::t3::paridade_b::ditado_origem::CHAVE_ORIGEM)));
            let desvio = crate::t3::paridade_b::ditado_origem::desviar_envio(origem, self.current.as_deref(), |id| self.threads.iter().any(|t| t.id == id));
            let aberta = desvio.as_ref().map(|_| self.current.clone());
            if let Some(destino) = desvio {
                self.current = destino;
            }
            if self.apply_edit(ctx) && !self.send_many(ctx) {
                self.send(ctx);
            }
            if let Some(aberta) = aberta {
                self.current = aberta;
            }
            self.t3.focus_composer = true;
        }
    }

    // ----------------------------------------------------------------------------------------------------------------
    // Começar, parar, cancelar
    // ----------------------------------------------------------------------------------------------------------------

    /// Ctrl+Shift+D (ou o microfone): começa; de novo, conclui. No modo segurar, soltar a tecla conclui.
    pub(in crate::desktop) fn alternar_ditado(&mut self, ctx: &egui::Context) {
        let fase = self.ag.ditado.controle.estado().fase;
        let tecla = ctx.input(|i| i.key_down(egui::Key::D) && i.modifiers.command && i.modifiers.shift);
        match fase {
            Fase::Gravando => {
                self.ag.ditado.atalho = None;
                self.parar_ditado(ctx);
            }
            Fase::Parado | Fase::Erro => {
                let modo = self.prefs_voz().modo_atalho;
                self.ag.ditado.atalho = tecla.then(|| Pressionado { desde: Instant::now(), modo });
                let alvo = self.alvo_do_atalho();
                self.comecar_ditado_em(ctx, alvo);
            }
            _ => {}
        }
    }

    /// O atalho vale para o campo que está gravando, senão o campo com foco, senão o compositor.
    pub(super) fn alvo_do_atalho(&self) -> Alvo {
        if let Some(a) = &self.ag.ditado.alvo {
            return a.clone();
        }
        Alvo { dono: DONO_COMPOSITOR.into(), rotulo: self.rotulo_do_compositor() }
    }

    pub(super) fn rotulo_do_compositor(&self) -> String {
        self.current.as_deref().and_then(|id| self.threads.iter().find(|t| t.id == id)).map(|t| t.title.clone()).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "Conversa nova".into())
    }

    pub(super) fn comecar_ditado_em(&mut self, ctx: &egui::Context, alvo: Alvo) {
        // Um microfone só: outra gravação em andamento deixa este campo sem ditado até acabar.
        if let Some(atual) = &self.ag.ditado.alvo
            && atual.dono != alvo.dono
            && controle::bloqueia_envio(self.ag.ditado.controle.estado())
        {
            return;
        }
        let prefs = self.prefs_voz();
        match prefs.escolha {
            Escolha::Desligado => {
                self.notice("O ditado está desligado em Configurações › Voz.", false);
                self.abrir_secao_voz();
                return;
            }
            Escolha::Nenhuma => {
                self.abrir_assistente(ctx, alvo);
                return;
            }
            Escolha::Local { .. } => {}
        }
        if self.modelo_ativo().is_none() {
            self.abrir_assistente(ctx, alvo);
            return;
        }
        let rascunho = self.rascunho_do(ctx, &alvo.dono);
        self.ag.ditado.alvo = Some(alvo);
        self.ag.ditado.concessao = prefs.escolha.id().map(str::to_owned);
        self.ag.ditado.niveis.clear();
        let e = self.ag.ditado.controle.comecar(rascunho);
        self.executar(ctx, e);
    }

    pub(in crate::desktop) fn parar_ditado(&mut self, ctx: &egui::Context) {
        let e = self.ag.ditado.controle.parar();
        self.executar(ctx, e);
    }

    pub(in crate::desktop) fn cancelar_ditado(&mut self, ctx: &egui::Context) {
        self.ag.ditado.enviar_depois = false;
        self.ag.ditado.atalho = None;
        let e = self.ag.ditado.controle.cancelar();
        self.executar(ctx, e);
        if self.ag.ditado.controle.estado().fase == Fase::Parado {
            self.ag.ditado.alvo = None;
        }
    }

    pub(super) fn pular_limpeza(&mut self, ctx: &egui::Context) {
        let dono = self.ag.ditado.controle.dono().map(str::to_owned);
        let atual = dono.and_then(|d| self.rascunho_do(ctx, &d));
        let e = self.ag.ditado.controle.pular_limpeza(atual);
        self.executar(ctx, e);
    }

    /// Para os testes de interface e os ENCAIXES: o ditado segura o envio agora.
    pub(in crate::desktop) fn ditado_bloqueia_envio(&self) -> bool {
        controle::bloqueia_envio(self.ag.ditado.controle.estado())
    }

    /// O campo do compositor fica congelado enquanto o ditado trabalha (`freezesEditor`).
    pub(in crate::desktop) fn ditado_congela_editor(&self) -> bool {
        self.ag.ditado.alvo.as_ref().is_some_and(|a| a.dono == DONO_COMPOSITOR) && self.ditado_bloqueia_envio()
    }

    /// Enviar durante o ditado: para, espera o texto entrar e envia (`submitAfterDictation`). `true` = o envio ficou
    /// para depois do ditado.
    pub(in crate::desktop) fn ditado_enviar_depois(&mut self, ctx: &egui::Context) -> bool {
        if !self.ditado_bloqueia_envio() || self.ag.ditado.alvo.as_ref().is_some_and(|a| a.dono != DONO_COMPOSITOR) {
            return false;
        }
        if self.ag.ditado.controle.estado().fase == Fase::Preparando {
            return true;
        }
        self.ag.ditado.enviar_depois = true;
        ctx.data_mut(|d| d.insert_temp(Id::new(crate::t3::paridade_b::ditado_origem::CHAVE_ORIGEM), self.current.clone())); // ENCAIXE paridade-b: T3 #40553
        if self.ag.ditado.controle.estado().fase == Fase::Gravando {
            self.parar_ditado(ctx);
        }
        true
    }

    // ----------------------------------------------------------------------------------------------------------------
    // Efeitos do controlador
    // ----------------------------------------------------------------------------------------------------------------

    pub(super) fn executar_sem_ctx(&mut self, efeitos: Vec<Efeito>) {
        for e in efeitos {
            match e {
                Efeito::Liberar => self.liberar_captura(),
                Efeito::Apagar(p) => {
                    std::thread::spawn(move || {
                        let _ = std::fs::remove_file(p);
                    });
                }
                _ => {}
            }
        }
    }

    pub(super) fn liberar_captura(&mut self) {
        self.ag.ditado.ao_vivo = None;
        if let Some(c) = self.ag.ditado.captura.take() {
            std::thread::spawn(move || drop(c));
        }
        self.ag.ditado.gravando_desde = None;
    }

    pub(super) fn opcoes_da_gravacao(&mut self) -> Opcoes {
        let prefs = self.prefs_voz();
        let idioma = self.padroes().voice_language;
        let vocab = self.vocabulario_da_gravacao(&prefs);
        let dica = limpeza::dica_para_o_modelo(&vocab);
        Opcoes { idioma: if idioma == "auto" { String::new() } else { idioma }, traduzir: prefs.traduzir, filtrar_silencio: prefs.filtrar_silencio, prompt: dica.clone(), hotwords: dica, palavras: false }
    }

    /// O vocabulário de uma gravação (`resolveSpeechVocabulary`): a frase de correção e o nome do projeto como dicas,
    /// o dicionário do projeto e o pessoal.
    pub(super) fn vocabulario_da_gravacao(&self, prefs: &PrefsVoz) -> Vec<limpeza::Termo> {
        let projeto = self.projects.iter().find(|p| p.id == self.project).map(|p| p.title.clone()).unwrap_or_default();
        let do_projeto = prefs.dicionarios_de_projeto.get(&self.project).cloned().unwrap_or_default();
        let mut dicas: Vec<&str> = Vec::new();
        if !prefs.frase_correcao.trim().is_empty() {
            dicas.push(&prefs.frase_correcao);
        }
        if !projeto.trim().is_empty() {
            dicas.push(&projeto);
        }
        limpeza::vocabulario(&prefs.dicionario, &do_projeto, &dicas)
    }

    pub(super) fn pasta_do_ditado() -> PathBuf {
        std::env::temp_dir().join("rizoma-ditado")
    }

    pub(super) fn executar(&mut self, ctx: &egui::Context, efeitos: Vec<Efeito>) {
        for e in efeitos {
            match e {
                Efeito::Preparar { op } => self.efeito_preparar(ctx, op),
                Efeito::AbrirMicrofone { op } => self.efeito_abrir(ctx, op),
                Efeito::Transcrever { op, gravacao } => self.efeito_transcrever(ctx, op, gravacao),
                Efeito::Limpar { op, texto } => {
                    let prefs = self.prefs_voz();
                    let idioma = self.padroes().voice_language;
                    let limpo = limpeza::arrumar(&texto, &prefs.frase_correcao, &idioma);
                    let dono = self.ag.ditado.controle.dono().map(str::to_owned);
                    let atual = dono.and_then(|d| self.rascunho_do(ctx, &d));
                    let mais = self.ag.ditado.controle.limpo(op, Ok(limpo), atual);
                    self.executar(ctx, mais);
                }
                Efeito::Inserir { dono, texto, selecao } => {
                    self.inserir(ctx, &dono, texto, selecao);
                    self.ag.ditado.alvo = None;
                    self.descarregar_se_preciso(ctx, false);
                }
                Efeito::Liberar => {
                    self.liberar_captura();
                    if self.ag.ditado.controle.estado().fase != Fase::Gravando {
                        self.ag.ditado.parcial = None;
                    }
                    self.descarregar_se_preciso(ctx, false);
                }
                Efeito::Apagar(p) => {
                    std::thread::spawn(move || {
                        let _ = std::fs::remove_file(p);
                    });
                }
                Efeito::AvisarLimpezaFalhou => self.notice(controle::mensagens::LIMPEZA_FALHOU, true),
            }
        }
        if !self.ditado_bloqueia_envio() {
            self.ag.ditado.parcial = None;
            if self.ag.ditado.controle.estado().fase == Fase::Parado {
                self.ag.ditado.alvo = None;
            }
        }
        ctx.request_repaint();
    }

    pub(super) fn efeito_preparar(&mut self, ctx: &egui::Context, op: u64) {
        let Some((_, pasta_modelo)) = self.modelo_ativo() else {
            let e = self.ag.ditado.controle.preparado(op, Err(Falha::de_configuracao(voz::SEM_MODELO, controle::CodigoErro::Indisponivel)));
            self.executar(ctx, e);
            return;
        };
        let python = self.python_do_ditado();
        let candidatos = self.candidatos_python();
        let sabe = self.ag.ditado.diagnostico.as_ref().is_some_and(|d| d.faster_whisper.is_some());
        let aceleracao = self.prefs_voz().aceleracao.argumento().to_owned();
        let idioma = self.padroes().voice_language;
        let motor = self.ag.ditado.motor.clone();
        let c2 = ctx.clone();
        self.background(
            ctx,
            move || -> std::result::Result<String, Falha> {
                let modelo = pasta_modelo.display().to_string();
                let mut guarda = super::carga_bg::trava(&motor);
                let serve = guarda.as_mut().is_some_and(|m| m.modelo == modelo && m.aceleracao == aceleracao && m.vivo());
                if !serve {
                    if let Some(velho) = guarda.take() {
                        velho.fechar();
                    }
                    let python = if sabe { python } else { voz::diagnosticar_candidatos(&candidatos).python_exe.unwrap_or(python) };
                    let config = voz::preparar(&python, Some(pasta_modelo)).map_err(|e| Falha::de_configuracao(e, controle::CodigoErro::Indisponivel))?;
                    let m = Motor::abrir(&config.python, &config.modelo, &aceleracao, &Self::pasta_do_ditado()).map_err(|e| Falha::nova(e, controle::CodigoErro::NaoComecou))?;
                    *guarda = Some(m);
                }
                Ok(if idioma.is_empty() { "auto".into() } else { idioma })
            },
            move |d, r| {
                let e = d.ag.ditado.controle.preparado(op, r);
                d.executar(&c2, e);
            },
        );
    }

    pub(super) fn efeito_abrir(&mut self, ctx: &egui::Context, op: u64) {
        let ordem = microfones::ordem(&self.prefs_voz().microfones, "");
        let redesenhar = ctx.clone();
        let c2 = ctx.clone();
        let pedido = novo_pedido_de_microfones(ctx);
        self.background(
            ctx,
            move || {
                let vistos = captura::listar();
                let ordem = microfones::lembrar(&ordem, &vistos);
                let id = microfones::id_preferido(&ordem, &vistos);
                (captura::iniciar(captura::Fonte::Microfone(id), false, move || redesenhar.request_repaint_after(Duration::from_millis(40))), ordem, vistos)
            },
            move |d, (r, ordem, vistos)| {
                let mut p = d.prefs_voz();
                if p.microfones != ordem {
                    p.microfones = ordem;
                    d.salvar_prefs_voz(p);
                }
                if pedido_de_microfones_vale(&c2, pedido) {
                    d.ag.ditado.dispositivos = Some(vistos);
                }
                let ctx = c2;
                let dono = d.ag.ditado.controle.dono().map(str::to_owned);
                let atual = dono.and_then(|x| d.rascunho_do(&ctx, &x));
                let arquivo = Self::pasta_do_ditado().join(format!("ditado-{op}-{}.wav", crate::threads::now_ms()));
                let (resultado, captura) = match r {
                    Ok(c) => (Ok(Some(arquivo.clone())), Some(c)),
                    Err(f) => (Err(f), None),
                };
                let e = d.ag.ditado.controle.microfone_aberto(op, resultado, atual);
                if d.ag.ditado.controle.estado().fase == Fase::Gravando
                    && let Some(c) = captura
                {
                    d.ag.ditado.arquivo = Some(arquivo);
                    d.ag.ditado.gravando_desde = Some(c.desde);
                    if d.prefs_voz().ao_vivo {
                        let mut opcoes = d.opcoes_da_gravacao();
                        opcoes.filtrar_silencio = true;
                        let vivo = ao_vivo::iniciar(c.audio.clone(), d.ag.ditado.motor.clone(), opcoes, {
                            let ctx = ctx.clone();
                            move || ctx.request_repaint()
                        });
                        d.ag.ditado.parcial = Some(vivo.parcial());
                        d.ag.ditado.ao_vivo = Some(vivo);
                    }
                    d.ag.ditado.captura = Some(c);
                } else if let Some(c) = captura {
                    std::thread::spawn(move || drop(c));
                }
                d.executar(&ctx, e);
            },
        );
    }

    pub(super) fn efeito_transcrever(&mut self, ctx: &egui::Context, op: u64, gravacao: Option<PathBuf>) {
        let opcoes = self.opcoes_da_gravacao();
        let prefs = self.prefs_voz();
        // T3 #39884: as dicas (nome do projeto, frase de correção) só ajudam o reconhecimento; o corretor usa só os
        // dicionários, para não trocar a caixa de palavras comuns iguais ao nome do projeto.
        let vocab = limpeza::vocabulario_para_corrigir(&prefs.dicionario, &prefs.dicionarios_de_projeto.get(&self.project).cloned().unwrap_or_default());
        let idioma = self.padroes().voice_language;
        let motor = self.ag.ditado.motor.clone();
        // O microfone é liberado antes de transcrever.
        let captura = self.ag.ditado.captura.take();
        let ao_vivo = self.ag.ditado.ao_vivo.take();
        self.ag.ditado.gravando_desde = None;
        let arquivo = gravacao.clone().or_else(|| self.ag.ditado.arquivo.clone());
        let c2 = ctx.clone();
        self.background(
            ctx,
            move || -> std::result::Result<String, Falha> {
                let falha = |e: String| Falha::nova(e, controle::CodigoErro::TranscricaoFalhou);
                let audio = match (&gravacao, captura) {
                    (Some(wav), _) => audio::carregar_16k(wav).map_err(falha)?,
                    (None, Some(c)) => c.parar(),
                    (None, None) => return Err(Falha::nova(controle::mensagens::NAO_TERMINOU, controle::CodigoErro::NaoTerminou)),
                };
                if gravacao.is_none()
                    && let Some(a) = &arquivo
                {
                    let _ = std::fs::create_dir_all(Self::pasta_do_ditado());
                    let _ = std::fs::write(a, audio::wav_16k(&audio));
                }
                let vivo = ao_vivo.map(AoVivo::terminar).and_then(|r| r.ok()).filter(|t| !t.trim().is_empty());
                let bruto = match vivo {
                    Some(t) => t,
                    None => {
                        let mut guarda = super::carga_bg::trava(&motor);
                        let m = guarda.as_mut().ok_or_else(|| falha("O motor de voz fechou.".into()))?;
                        m.transcrever(&audio, &opcoes).map_err(falha)?.texto
                    }
                };
                let mut texto = bruto;
                if prefs.remover_preenchimento {
                    texto = limpeza::remover_preenchimento(&texto, &idioma, &prefs.frase_correcao);
                }
                Ok(limpeza::corrigir(&texto, &vocab))
            },
            move |d, r| {
                let ctx = c2;
                let limpar = d.prefs_voz().limpar;
                let dono = d.ag.ditado.controle.dono().map(str::to_owned);
                let atual = dono.and_then(|x| d.rascunho_do(&ctx, &x));
                let falhou = r.is_err();
                let e = d.ag.ditado.controle.transcrito(op, r, limpar, atual);
                if !falhou || !d.ag.ditado.controle.tem_retida() {
                    d.ag.ditado.arquivo = None;
                }
                if falhou {
                    d.ag.ditado.enviar_depois = false;
                }
                d.executar(&ctx, e);
            },
        );
    }

    /// "Logo depois de cada ditado" fecha o motor ao terminar; os outros prazos são vigiados em `ditado_quadro`.
    pub(super) fn descarregar_se_preciso(&mut self, ctx: &egui::Context, por_tempo: bool) {
        if self.ditado_bloqueia_envio() || self.ag.ditado.descarregando {
            return;
        }
        let limite = self.prefs_voz().descarregar.segundos();
        // No quadro: se um trabalho em segundo plano segura o motor (abrindo o modelo, transcrevendo), tenta no próximo.
        let Some(guarda) = super::carga_bg::tentar(&self.ag.ditado.motor) else { return };
        let usado = guarda.as_ref().map(|m| m.usado.elapsed().as_secs());
        drop(guarda);
        let Some(usado) = usado else { return };
        let agora = if por_tempo { crate::t3::voz::motor::hora_de_descarregar(usado, limite) } else { limite == Some(0) };
        if agora {
            self.ag.ditado.descarregando = true;
            let motor = self.ag.ditado.motor.clone();
            self.background(
                ctx,
                move || {
                    if let Some(m) = super::carga_bg::trava(&motor).take() {
                        m.fechar();
                    }
                },
                |d, _| d.ag.ditado.descarregando = false,
            );
        }
    }
}
