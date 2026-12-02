//! Trabalho pesado fora da thread da janela. Qualquer leitura de pasta do Google Drive, git, diálogo do Windows ou
//! início de processo roda numa thread; o resultado volta como um fecho que o `update()` aplica no `Desktop` no
//! quadro seguinte (`Desktop::poll_segundo_plano`). Assim a janela nunca espera o disco: o AppHang de 19/11/2026
//! veio de uma leitura de nota do Drive feita na thread da janela.

use super::Desktop;
use eframe::egui;
use std::sync::mpsc;

type Done = Box<dyn FnOnce(&mut Desktop) + Send>;

/// Qual diálogo nativo do Windows abrir (o PowerShell espera a pessoa escolher: nunca na thread da janela).
#[derive(Clone, Copy)]
pub(super) enum Dialog {
    Folder,
    Image,
}

/// A worktree criada para uma conversa nova.
pub(super) struct WorktreePronta {
    /// O id que a conversa vai usar.
    pub id: String,
    pub pasta: String,
    /// A pasta do projeto de onde ela saiu.
    pub origem: String,
}

/// O turno do modo Criar espera o ponto de restauração no máximo isto. No Drive o `git add` pode levar minutos.
pub(super) const ESPERA_DO_PONTO: std::time::Duration = std::time::Duration::from_secs(10);

pub(super) struct Bg {
    /// Há um diálogo aberto: evita abrir outro por cima.
    pub dialog: bool,
    /// Criando a worktree de uma conversa nova (git, em segundo plano).
    pub wt_busy: bool,
    /// Worktree pronta: o envio recomeça e a usa.
    pub wt_ready: Option<WorktreePronta>,
    /// T3 #41070: a leitura do `t3.json` do rascunho aberto (o modo de espaço de trabalho chega depois).
    pub t3_json: crate::contratos::rascunho_t3_json::Pendente,
    /// Turnos ainda abrindo (ponto de restauração e processo do CLI): conversa → número do turno. Parar tira daqui,
    /// e o que terminar depois disso não começa nem fica rodando.
    pub abrindo: std::collections::HashMap<String, u64>,
    /// Quanto o turno espera o ponto de restauração antes de começar sem ele.
    pub espera_do_ponto: std::time::Duration,
    turnos: u64,
    /// A janela, guardada no primeiro quadro, para acordar quem não recebe o contexto (`spawn_sem_contexto`).
    janela: Option<egui::Context>,
    tx: mpsc::Sender<Done>,
    rx: mpsc::Receiver<Done>,
}

impl Default for Bg {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { dialog: false, wt_busy: false, wt_ready: None, t3_json: Default::default(), abrindo: Default::default(), espera_do_ponto: ESPERA_DO_PONTO, turnos: 0, janela: None, tx, rx }
    }
}

impl Bg {
    /// Roda `work` numa thread e, quando terminar, `done` com o resultado na thread da janela. Volta na hora.
    pub(super) fn spawn<T: Send + 'static>(
        &self,
        ctx: &egui::Context,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Desktop, T) + Send + 'static,
    ) {
        let (tx, wake) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let fecho: Done = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
                Ok(value) => Box::new(move |desktop: &mut Desktop| done(desktop, value)),
                Err(_) => Box::new(Desktop::trabalho_em_segundo_plano_caiu),
            };
            let _ = tx.send(fecho);
            wake.request_repaint();
        });
    }

    /// Como `spawn`, para quem não tem o contexto à mão: acorda a janela guardada (antes do primeiro quadro, o
    /// próximo quadro aplica o resultado).
    pub(super) fn spawn_sem_contexto<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(&mut Desktop, T) + Send + 'static) {
        let (tx, wake) = (self.tx.clone(), self.janela.clone());
        std::thread::spawn(move || {
            let fecho: Done = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
                Ok(value) => Box::new(move |desktop: &mut Desktop| done(desktop, value)),
                Err(_) => Box::new(Desktop::trabalho_em_segundo_plano_caiu),
            };
            let _ = tx.send(fecho);
            if let Some(wake) = wake {
                wake.request_repaint();
            }
        });
    }

    /// A janela guardada no primeiro quadro.
    pub(super) fn janela(&self) -> Option<egui::Context> {
        self.janela.clone()
    }

    /// Anota que a conversa `id` começou um turno e devolve o número dele.
    pub(super) fn novo_turno(&mut self, id: &str) -> u64 {
        self.turnos += 1;
        self.abrindo.insert(id.to_owned(), self.turnos);
        self.turnos
    }

    /// O turno `turno` da conversa ainda é o que está abrindo (ninguém parou nem mandou outro)?
    pub(super) fn abrindo_ainda(&self, id: &str, turno: u64) -> bool {
        self.abrindo.get(id) == Some(&turno)
    }

    /// Os fechos prontos, sem esperar.
    pub(super) fn ready(&self) -> Vec<Done> {
        self.rx.try_iter().collect()
    }
}

impl Desktop {
    /// Aplica o que o trabalho em segundo plano já terminou (chamado a cada quadro, sem bloquear).
    pub(super) fn poll_segundo_plano(&mut self, ctx: &egui::Context) {
        if self.cb.bg.janela.is_none() {
            self.cb.bg.janela = Some(ctx.clone());
        }
        for done in self.cb.bg.ready() {
            done(self);
        }
    }

    /// O trabalho em segundo plano entrou em pânico (o gancho já gravou em `falhas.log`): sem o `done` ninguém soltaria
    /// as travas e a janela de escolha ficaria "aberta" para sempre.
    fn trabalho_em_segundo_plano_caiu(&mut self) {
        self.cb.bg.dialog = false;
        self.cb.bg.wt_busy = false;
        self.notice("Uma tarefa em segundo plano falhou. Tente de novo.", true);
    }

    /// Abre o diálogo de arquivo, pasta ou imagem sem travar a janela; `done` recebe o caminho escolhido (cancelar não chama).
    pub(super) fn pick_in_background(&mut self, ctx: &egui::Context, kind: Dialog, done: impl FnOnce(&mut Desktop, String) + Send + 'static) {
        if self.cb.bg.dialog {
            self.notice("Já há uma janela de escolha aberta.", false);
            return;
        }
        self.cb.bg.dialog = true;
        self.background(
            ctx,
            move || match kind {
                Dialog::Folder => crate::pick::pick_folder(),
                Dialog::Image => crate::pick::pick_image(),
            },
            move |d, path| {
                d.cb.bg.dialog = false;
                if let Some(path) = path {
                    done(d, path);
                }
            },
        );
    }

    /// Escolhe um arquivo e o lê (limite do contexto) tudo em segundo plano; anexa ao próximo pedido.
    pub(super) fn pick_file_as_context(&mut self, ctx: &egui::Context) {
        if self.cb.bg.dialog {
            self.notice("Já há uma janela de escolha aberta.", false);
            return;
        }
        self.cb.bg.dialog = true;
        self.background(
            ctx,
            || crate::pick::pick_file().map(|path| (crate::pick::context_from_file(&path), path)),
            |d, picked| {
                d.cb.bg.dialog = false;
                if let Some(((title, text), path)) = picked {
                    d.push_context(super::Context { title, source: path, text });
                }
            },
        );
    }

    /// Lê um arquivo da pasta de trabalho (pode estar no Drive) fora da thread da janela e o anexa ao pedido.
    pub(super) fn attach_file_in_background(&mut self, ctx: &egui::Context, full: String) {
        self.notice("Lendo o arquivo…", false);
        self.background(
            ctx,
            move || (crate::pick::context_from_file(&full), full),
            |d, ((title, text), full)| {
                d.push_context(super::Context { title, source: full, text });
                d.notice("", false);
            },
        );
    }

    /// Atalho: trabalho em segundo plano com resposta na janela.
    pub(super) fn background<T: Send + 'static>(
        &self,
        ctx: &egui::Context,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Desktop, T) + Send + 'static,
    ) {
        self.cb.bg.spawn(ctx, work, done);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn spawn_volta_na_hora_e_o_resultado_chega_depois() {
        let bg = Bg::default();
        let ctx = egui::Context::default();
        // O trabalho só termina quando o teste libera: se `spawn` esperasse por ele, o teste travaria no `spawn`
        // (a espera de 20 s estoura e o resultado já existiria abaixo). Sem medir tempo de parede, que oscila sob carga.
        let (liberar, espera) = std::sync::mpsc::channel::<()>();
        bg.spawn(&ctx, move || { let _ = espera.recv_timeout(Duration::from_secs(20)); 7 }, |_, _| {});
        assert!(bg.ready().is_empty(), "o resultado ainda não existe");
        liberar.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if !bg.ready().is_empty() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("o resultado nunca chegou");
    }
}
