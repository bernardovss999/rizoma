//! Sugestão do próximo pedido (Laboratório): depois de um turno concluído do Claude, o campo vazio mostra o pedido
//! que o provedor prevê; Tab ou o botão "⇥ Tab" o põem no campo, Esc dispensa.
//! Origens no T3: `apps/web/src/components/chat/usePromptSuggestion.ts` (#28047, #33706, #39488),
//! `composerCommandKey.ts` (Tab/Esc), `ChatComposer.tsx` (condições e botão), `ComposerPromptEditorTiptap.tsx`
//! (#40654, #40841) e `apps/server/src/orchestration-v2/Adapters/ClaudeAdapterV2.ts` (`prompt_suggestion`).
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::sessions::{Provider, Request};

/// Título do ajuste no Laboratório (T3 "Suggest next prompt").
pub const TITULO: &str = "Sugerir o próximo pedido";
/// Descrição do ajuste (T3 `PromptSuggestionsRow`, adaptada: o Rizoma só tem a sugestão do Claude).
pub const DESCRICAO: &str = "Mostra uma próxima mensagem prevista no campo vazio depois de um turno do Claude. Tab a usa. \
Cada uma é um pedido extra, com cache, no seu plano. Vale para os próximos turnos.";
/// Rótulo de acessibilidade do botão "⇥ Tab" (T3 "Use suggested prompt", pt-BR do Rizoma).
pub const ROTULO_BOTAO: &str = "Usar pedido sugerido";
/// Quanto o turno concluído espera o processo do Claude sair com a sugestão antes de encerrá-lo (o `recolher` dá o mesmo).
pub const ESPERA: Duration = Duration::from_secs(5);

/// A sugestão guardada por conversa, ligada ao turno que a produziu (`mensagens` = tamanho da conversa naquele fim).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sugestao {
    pub texto: String,
    pub mensagens: usize,
    pub dispensada: bool,
}

fn guardadas() -> std::sync::MutexGuard<'static, HashMap<String, Sugestao>> {
    // Compartilhado por todo compositor montado, como o `dismissedKeys` do T3; os ids de conversa são únicos.
    static MAPA: std::sync::OnceLock<Mutex<HashMap<String, Sugestao>>> = std::sync::OnceLock::new();
    MAPA.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(|e| e.into_inner())
}

/// O turno da conversa `thread` terminou com esta sugestão. Uma sugestão vazia não substitui nada.
pub fn guardar(thread: &str, texto: &str, mensagens: usize) {
    let texto = texto.trim();
    if texto.is_empty() {
        return;
    }
    guardadas().insert(thread.to_owned(), Sugestao { texto: texto.to_owned(), mensagens, dispensada: false });
}

/// Um turno novo começou: a sugestão do anterior não vale mais.
pub fn esquecer(thread: &str) {
    guardadas().remove(thread);
}

/// Esc: a sugestão deste turno some (e o Tab volta a ser só Tab) até o próximo turno.
pub fn dispensar(thread: &str) {
    if let Some(s) = guardadas().get_mut(thread) {
        s.dispensada = true;
    }
}

/// A sugestão enquanto o turno que a produziu é o último concluído da conversa e não foi dispensada
/// (`offeredPromptSuggestion` + `usePromptSuggestion`).
pub fn do_turno(thread: &str, mensagens: usize) -> Option<String> {
    guardadas().get(thread).filter(|s| !s.dispensada && s.mensagens == mensagens).map(|s| s.texto.clone())
}

/// O que impede oferecer a sugestão no campo, como no `ChatComposer` do T3: só onde a dica padrão apareceria.
#[derive(Clone, Copy, Debug, Default)]
pub struct Campo {
    pub ligada: bool,
    pub rodando: bool,
    pub ditado_congela: bool,
    pub fichas: usize,
    pub pergunta_pendente: bool,
    /// A próxima mensagem abre sessão nova (sem `resume`), que não vê a que a sugestão se refere (`freshSessionArmed`).
    pub sessao_nova: bool,
    pub ultima_do_agente_ok: bool,
}

pub fn oferecida(campo: Campo, sugestao: Option<String>) -> Option<String> {
    let livre = campo.ligada
        && !campo.rodando
        && !campo.ditado_congela
        && campo.fichas == 0
        && !campo.pergunta_pendente
        && !campo.sessao_nova
        && campo.ultima_do_agente_ok;
    sugestao.filter(|_| livre)
}

/// O que Tab ou o botão inserem: só com o rascunho vazio, para um aceite tardio não prefixar um rascunho que já tem
/// texto (`promptSuggestionToAccept`, T3 #39488).
pub fn para_aceitar(sugestao: Option<&str>, rascunho: &str) -> Option<String> {
    sugestao.filter(|_| rascunho.is_empty()).map(str::to_owned)
}

/// Linhas que o campo pede para caber a dica quebrada: a dica não pode passar por cima da barra de controles (T3 #40654,
/// o placeholder passou a ocupar a mesma célula da grade que o editor).
pub fn linhas_para_dica(altura_dica: f32, altura_linha: f32, minimo: usize) -> usize {
    if altura_linha <= 0.0 || !altura_dica.is_finite() {
        return minimo;
    }
    ((altura_dica / altura_linha - 0.01).ceil().max(0.0) as usize).max(minimo)
}

/// O processo deste turno deve continuar lido depois do `result`: Claude ao vivo com a sugestão ligada.
pub fn espera_no_plano(live: Option<(Provider, &Request)>) -> bool {
    live.is_some_and(|(p, r)| p == Provider::ClaudeCode && r.prompt_suggestions)
}

/// Encerra o processo se ele não sair sozinho em `ESPERA` depois do `result` (servidor MCP filho segurando o canal).
pub fn vigiar(pid: u32, pronto: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let limite = Instant::now() + ESPERA;
        while Instant::now() < limite {
            if pronto.load(Ordering::Acquire) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        if !pronto.load(Ordering::Acquire) {
            crate::sessions::kill_tree(pid);
        }
    });
}
