//! A geometria da linha de conversa da barra lateral: onde o título e a linha de metadados (estado · idade · IA)
//! podem chegar sem passar dos botões de fixar e arquivar (que aparecem no hover) nem da bolinha de estado.

use eframe::egui::{Rect, Vec2, pos2};

/// Reserva à direita da linha de metadados: a bolinha de estado (centro a 12 px da borda, raio de até 5).
pub(super) const RESERVA_META: f32 = 24.0;
/// Reserva à direita do título com os botões do hover (fixar a 50 px da borda, mais 4 de respiro).
const RESERVA_TITULO_HOVER: f32 = 54.0;
/// O alfinete de "fixada" (fora do hover) e o respiro até o título.
const RESERVA_TITULO_FIXADA: f32 = 24.0 + 16.0;
const RESERVA_TITULO: f32 = 24.0;
/// Recuo do texto na linha.
pub(super) const RECUO_TEXTO: f32 = 32.0;

pub(super) struct Geometria {
    pub texto_x: f32,
    pub titulo_max: f32,
    pub meta_max: f32,
    pub fixar: Rect,
    pub arquivar: Rect,
}

pub(super) fn geometria(rect: Rect, fixada: bool, hover: bool) -> Geometria {
    let texto_x = rect.left() + RECUO_TEXTO;
    let reserva = if hover { RESERVA_TITULO_HOVER } else if fixada { RESERVA_TITULO_FIXADA } else { RESERVA_TITULO };
    let botao = Vec2::splat(20.0);
    Geometria {
        texto_x,
        titulo_max: (rect.right() - texto_x - reserva).max(1.0),
        meta_max: (rect.right() - texto_x - RESERVA_META).max(1.0),
        fixar: Rect::from_center_size(pos2(rect.right() - 40.0, rect.top() + 17.0), botao),
        arquivar: Rect::from_center_size(pos2(rect.right() - 16.0, rect.top() + 17.0), botao),
    }
}

/// Um pedaço da linha de metadados já posto: o texto (elidido se preciso), onde começa e a largura.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Peca {
    pub texto: String,
    pub x: f32,
    pub largura: f32,
    /// Onde começa o "·" que separa esta peça da anterior.
    pub separador_x: Option<f32>,
}

/// O texto cortado com "…" até caber em `max` (vazio se nem as reticências cabem).
pub(super) fn elidir(medir: &dyn Fn(&str) -> f32, texto: &str, max: f32) -> String {
    if medir(texto) <= max {
        return texto.to_owned();
    }
    let mut letras: Vec<char> = texto.chars().collect();
    while !letras.is_empty() {
        letras.pop();
        let tentativa: String = letras.iter().collect::<String>().trim_end().to_owned() + "…";
        if medir(&tentativa) <= max {
            return tentativa;
        }
    }
    String::new()
}

/// Põe os pedaços "estado · idade · IA" a partir de `x0` sem passar de `x0 + largura`: o que não cabe é elidido e o
/// que vem depois some (nunca invade a área reservada).
pub(super) fn dispor_meta(medir: &dyn Fn(&str) -> f32, partes: &[&str], x0: f32, largura: f32) -> Vec<Peca> {
    let limite = x0 + largura;
    let separador = medir("·") + 10.0;
    let minimo = medir("…") + 1.0;
    let mut x = x0;
    let mut postas = Vec::new();
    for (i, parte) in partes.iter().enumerate() {
        let (separador_x, inicio) = if i > 0 { (Some(x + 5.0), x + separador) } else { (None, x) };
        let resta = limite - inicio;
        if resta < minimo {
            break;
        }
        let texto = elidir(medir, parte, resta);
        if texto.is_empty() {
            break;
        }
        let largura_do_texto = medir(&texto);
        x = inicio + largura_do_texto;
        let cortado = texto != *parte;
        postas.push(Peca { texto, x: inicio, largura: largura_do_texto, separador_x });
        if cortado {
            break;
        }
    }
    postas
}
