//! `useSettings` do T3 (a fila de gravação dos ajustes do cliente) nos ajustes do painel direito: a largura e a aba
//! ativa ficam em `painel-direito.json` na pasta de dados. Nada é gravado antes de ler o salvo (o ajuste pedido antes
//! espera e entra por cima dele), leitura que falha não grava os padrões por cima, e as gravações saem uma por vez,
//! na ordem, fora da thread da janela. A lógica é a do contrato `fila_ajustes`; a fila mora na thread da janela (ela
//! guarda funções que não atravessam threads) e as threads de leitura e gravação só devolvem eventos.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/hooks/useSettings.ts).

use crate::contratos::fila_ajustes::{FilaAjustes, Leitura};
use eframe::egui;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(in crate::desktop) const ARQUIVO: &str = "painel-direito.json";

enum Evento {
    Lido(Result<Value, String>),
    Gravado,
}

type Caixa = Arc<Mutex<Vec<Evento>>>;

struct Ajustes {
    fila: FilaAjustes,
    arquivo: Option<PathBuf>,
    gravando: bool,
    /// A leitura inicial já foi pedida (depois de uma falha, só um ajuste novo tenta ler de novo).
    pediu: bool,
    /// A última leitura falhou (arquivo estragado): quem espera a leitura desiste e usa o padrão, sem laço de repaint.
    falhou: bool,
    caixa: Caixa,
}

thread_local! {
    static AJUSTES: RefCell<HashMap<u64, Ajustes>> = RefCell::new(HashMap::new());
}

/// Uma chave por contexto do egui (cada janela, cada teste).
fn chave(ctx: &egui::Context) -> u64 {
    static PROXIMA: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = egui::Id::new("t3-painel-direito-ajustes");
    ctx.data_mut(|d| {
        d.get_temp::<u64>(id).unwrap_or_else(|| {
            let nova = PROXIMA.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            d.insert_temp(id, nova);
            nova
        })
    })
}

fn com<R>(ctx: &egui::Context, arquivo: Option<PathBuf>, f: impl FnOnce(&mut Ajustes) -> R) -> R {
    let k = chave(ctx);
    AJUSTES.with(|m| {
        let mut m = m.borrow_mut();
        let a = m.entry(k).or_insert_with(|| Ajustes { fila: FilaAjustes::new(serde_json::json!({})), arquivo, gravando: false, pediu: false, falhou: false, caixa: Caixa::default() });
        f(a)
    })
}

/// Lê o salvo. Arquivo ausente = nada salvo ainda (ok); ilegível ou estragado = falha.
pub(in crate::desktop) fn ler_salvo(arquivo: Option<&Path>) -> Result<Value, String> {
    let Some(caminho) = arquivo else { return Ok(serde_json::json!({})) };
    match std::fs::read_to_string(caminho) {
        Ok(texto) => serde_json::from_str::<Value>(&texto).ok().filter(Value::is_object).ok_or_else(|| "ajustes do painel estragados".to_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(serde_json::json!({})),
        Err(e) => Err(e.to_string()),
    }
}

fn pedir_leitura(a: &Ajustes, ctx: &egui::Context) {
    let (caixa, arquivo, ctx) = (a.caixa.clone(), a.arquivo.clone(), ctx.clone());
    std::thread::spawn(move || {
        let lido = ler_salvo(arquivo.as_deref());
        caixa.lock().unwrap_or_else(|e| e.into_inner()).push(Evento::Lido(lido));
        ctx.request_repaint();
    });
}

/// Trata o que as threads devolveram e solta a próxima gravação (uma por vez). Roda a cada quadro.
fn bombear_em(a: &mut Ajustes, ctx: &egui::Context) {
    let eventos: Vec<Evento> = std::mem::take(&mut *a.caixa.lock().unwrap_or_else(|e| e.into_inner()));
    for evento in eventos {
        match evento {
            Evento::Lido(Ok(salvo)) => {
                a.falhou = false;
                a.fila.leitura_ok(salvo);
            }
            Evento::Lido(Err(_)) => {
                a.falhou = true;
                let _ = a.fila.leitura_falhou();
            }
            Evento::Gravado => {
                a.fila.gravacao_ok();
                a.gravando = false;
            }
        }
    }
    if a.gravando {
        return;
    }
    let Some(valor) = a.fila.proxima_gravacao() else { return };
    a.gravando = true;
    let (caixa, arquivo, ctx) = (a.caixa.clone(), a.arquivo.clone(), ctx.clone());
    std::thread::spawn(move || {
        if let Some(caminho) = arquivo {
            if let Some(pai) = caminho.parent() {
                let _ = std::fs::create_dir_all(pai);
            }
            let _ = std::fs::write(&caminho, valor.to_string());
        }
        caixa.lock().unwrap_or_else(|e| e.into_inner()).push(Evento::Gravado);
        ctx.request_repaint();
    });
}

/// `ensureClientSettingsHydrated` + o andamento da fila. `arquivo` vale na primeira chamada deste contexto.
pub(in crate::desktop) fn bombear(ctx: &egui::Context, arquivo: Option<PathBuf>) {
    com(ctx, arquivo, |a| {
        if !a.pediu && a.fila.leitura == Leitura::NaoLida {
            a.pediu = true;
            a.fila.hidratar();
            pedir_leitura(a, ctx);
        }
        bombear_em(a, ctx);
    });
}

/// `persistClientSettingsPatch`: aparece na hora; grava depois de ler, na ordem.
pub(in crate::desktop) fn ajustar(ctx: &egui::Context, patch: Value) {
    com(ctx, None, |a| {
        let antes = a.fila.leitura;
        a.pediu = true;
        a.fila.ajuste(patch);
        if antes == Leitura::NaoLida {
            pedir_leitura(a, ctx);
        }
        bombear_em(a, ctx);
    });
}

/// `getClientSettings`: o que a tela usa agora.
pub(in crate::desktop) fn publicado(ctx: &egui::Context) -> Value {
    com(ctx, None, |a| a.fila.publicado())
}

/// A leitura do salvo já chegou?
pub(in crate::desktop) fn lido(ctx: &egui::Context) -> bool {
    com(ctx, None, |a| a.fila.leitura == Leitura::Lida)
}

/// A leitura já terminou, bem ou mal? Com o arquivo estragado ela "terminou": a tela usa o padrão e para de esperar
/// (antes o painel direito redesenhava sem parar esperando um `lido` que nunca chegava).
pub(in crate::desktop) fn terminou_de_ler(ctx: &egui::Context) -> bool {
    com(ctx, None, |a| a.fila.leitura == Leitura::Lida || a.falhou)
}

/// A aba ativa salva, aplicada uma vez por contexto quando a leitura chega e a aba ainda é a padrão.
pub(in crate::desktop) fn aba_salva(ctx: &egui::Context, atual: super::AbaDireita) -> super::AbaDireita {
    let id = egui::Id::new("t3-painel-direito-aba-restaurada");
    if ctx.data(|d| d.get_temp::<bool>(id).unwrap_or(false)) || !lido(ctx) {
        return atual;
    }
    ctx.data_mut(|d| d.insert_temp(id, true));
    if atual != super::AbaDireita::default() {
        return atual;
    }
    let salvo = publicado(ctx);
    let rotulo = salvo.get("aba").and_then(Value::as_str).unwrap_or_default();
    super::AbaDireita::TODAS.into_iter().find(|a| a.rotulo() == rotulo).unwrap_or(atual)
}

/// Só para os testes: os ajustes deste contexto vão para `arquivo` (no app, vem da pasta local).
#[cfg(test)]
pub(in crate::desktop) fn usar_arquivo(ctx: &egui::Context, arquivo: PathBuf) {
    com(ctx, Some(arquivo), |_| ());
}

#[cfg(test)]
fn ocioso(ctx: &egui::Context) -> bool {
    com(ctx, None, |a| !a.gravando && a.caixa.lock().unwrap().is_empty())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn esperar(ctx: &egui::Context, ate: impl Fn(&egui::Context) -> bool) {
        for _ in 0..400 {
            bombear(ctx, None);
            if ate(ctx) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("tempo esgotado");
    }

    fn pasta(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rz18-pb-ajustes-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn ajuste_antes_da_leitura_entra_por_cima_do_salvo_sem_apagar_o_resto() {
        let dir = pasta("ok");
        let caminho = dir.join(ARQUIVO);
        std::fs::write(&caminho, r#"{"aba":"Git","largura":500}"#).unwrap();
        let ctx = egui::Context::default();
        com(&ctx, Some(caminho.clone()), |_| ());
        ajustar(&ctx, serde_json::json!({"largura": 610}));
        ajustar(&ctx, serde_json::json!({"largura": 620}));
        assert_eq!(std::fs::read_to_string(&caminho).unwrap(), r#"{"aba":"Git","largura":500}"#, "nada gravado antes de ler");
        esperar(&ctx, |c| lido(c) && ocioso(c) && publicado(c)["largura"] == 620);
        let salvo: Value = serde_json::from_str(&std::fs::read_to_string(&caminho).unwrap()).unwrap();
        assert_eq!(salvo["aba"], "Git", "o que estava salvo continua");
        assert_eq!(salvo["largura"], 620, "o último ajuste vence, gravado em ordem");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn leitura_estragada_nao_grava_os_padroes_por_cima() {
        let dir = pasta("ruim");
        let caminho = dir.join(ARQUIVO);
        std::fs::write(&caminho, "não é json").unwrap();
        let ctx = egui::Context::default();
        com(&ctx, Some(caminho.clone()), |_| ());
        ajustar(&ctx, serde_json::json!({"largura": 610}));
        for _ in 0..40 {
            com(&ctx, None, |a| bombear_em(a, &ctx));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!lido(&ctx));
        assert_eq!(std::fs::read_to_string(&caminho).unwrap(), "não é json", "o salvo não foi sobrescrito");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
