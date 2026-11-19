//! Ditado por voz no compositor (Ctrl+Shift+D, como o `mod+shift+d` do T3). A lógica e o que roda fora da janela
//! (`ffmpeg`, `faster-whisper`) estão em `t3::voz`; aqui o estado da gravação e o indicador sobre o compositor.

use super::*;
use crate::t3::voz::{self, Config, Gravacao};
use std::time::Duration;

#[derive(Default)]
pub(super) enum Fase {
    #[default]
    Parado,
    Preparando,
    Gravando(Gravacao),
    Transcrevendo,
}

#[derive(Default)]
pub(super) struct Ditado {
    pub fase: Fase,
    config: Option<Config>,
}

impl Desktop {
    /// Ctrl+Shift+D: começa a gravar; de novo, para e põe o texto transcrito no fim do rascunho.
    pub(super) fn alternar_ditado(&mut self, ctx: &egui::Context) {
        match std::mem::take(&mut self.ag.ditado.fase) {
            Fase::Parado => self.comecar_ditado(ctx),
            Fase::Gravando(gravacao) => self.parar_ditado(ctx, gravacao),
            ocupado => {
                self.ag.ditado.fase = ocupado;
                self.notice("O ditado ainda está terminando.", false);
            }
        }
    }

    fn comecar_ditado(&mut self, ctx: &egui::Context) {
        self.ag.ditado.fase = Fase::Preparando;
        let python = self.local.as_ref().map(|l| l.python().to_path_buf()).unwrap_or_else(|| "python".into());
        let conhecida = self.ag.ditado.config.clone();
        let pasta = std::env::temp_dir().join("rizoma-ditado");
        self.background(
            ctx,
            move || {
                let config = match conhecida {
                    Some(c) => c,
                    None => voz::preparar(&python)?,
                };
                let wav = pasta.join(format!("ditado-{}.wav", crate::threads::now_ms()));
                voz::iniciar(&config, &wav).map(|g| (config, g))
            },
            |d, resultado| match resultado {
                Ok((config, gravacao)) => {
                    d.ag.ditado.config = Some(config);
                    d.ag.ditado.fase = Fase::Gravando(gravacao);
                    d.notice("Gravando… aperte Ctrl+Shift+D de novo para parar.", false);
                }
                Err(erro) => {
                    d.ag.ditado.fase = Fase::Parado;
                    d.notice(erro, true);
                }
            },
        );
    }

    fn parar_ditado(&mut self, ctx: &egui::Context, gravacao: Gravacao) {
        let Some(config) = self.ag.ditado.config.clone() else {
            self.ag.ditado.fase = Fase::Parado;
            return;
        };
        self.ag.ditado.fase = Fase::Transcrevendo;
        self.background(
            ctx,
            move || {
                let wav = gravacao.parar()?;
                let texto = voz::transcrever(&config, &wav, "pt");
                let _ = std::fs::remove_file(&wav);
                texto
            },
            |d, resultado| {
                d.ag.ditado.fase = Fase::Parado;
                match resultado {
                    Ok(texto) if texto.is_empty() => d.notice("Não ouvi nada para transcrever.", false),
                    Ok(texto) => {
                        d.composer = voz::inserir_no_rascunho(&d.composer, &texto);
                        d.t3.focus_composer = true;
                    }
                    Err(erro) => d.notice(erro, true),
                }
            },
        );
    }

    /// A faixa sobre o compositor enquanto o ditado trabalha, com o botão para parar.
    pub(super) fn ditado_indicador(&mut self, ui: &mut Ui) {
        let (texto, parar) = match &self.ag.ditado.fase {
            Fase::Parado => return,
            Fase::Preparando => ("Preparando o ditado…".to_owned(), false),
            Fase::Gravando(g) => {
                let s = g.desde.elapsed().as_secs();
                (format!("● Gravando {}:{:02}", s / 60, s % 60), true)
            }
            Fase::Transcrevendo => ("Transcrevendo…".to_owned(), false),
        };
        let mut clicou = false;
        ui.horizontal(|ui| {
            ui.label(bold(texto, 13.0, Color32::from_rgb(255, 120, 100)));
            if parar && ui.button("Parar e transcrever").clicked() {
                clicou = true;
            }
        });
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        if clicou {
            let ctx = ui.ctx().clone();
            self.alternar_ditado(&ctx);
        }
    }
}
