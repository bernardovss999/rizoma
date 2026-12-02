//! O motor de movimento do Rizoma (v0.1.6): o pedido do Bernardo é que "a animação e os elementos sejam o mais fluidos
//! possível". Tudo o que se mexe no app passa por aqui, num módulo só, para o resto do código mudar pouco.
//!
//! - `curvas`: a mola com leve passada do campo de chat de referência (`cubic-bezier(0.175, 0.885, 0.32, 1.275)`), o
//!   ease-out, o ease-in-out e a gaveta do t3code; a transição interrompível e a mola física de solução exata.
//! - `animador`: um animador por id guardado no `egui::Context` (valor alvo → valor suavizado), que só pede quadro
//!   enquanto se mexe.
//! - `rolagem`: rolagem inercial estilo Lenis (`1 - exp(-k·dt)`, igual em qualquer taxa de quadros) nas áreas de
//!   rolagem principais, inclusive o deslize atrás do fim enquanto a resposta chega.
//! - `gaveta`: barra lateral, diff e terminal que deslizam com o conteúdo à vista; a região que cresce em altura (o
//!   compositor).
//! - `folha`: virar a página entre telas (a mesma folha, outro capítulo da `HISTORIA.md`).
//! - `texto`: texto em escala sem tamanho de fonte novo (a abertura e o zoom do rótulo que troca) e o `MorphingText`.
//! - `toque`: aperto de botões e pílulas (0,98 e volta em mola), o orbe vivo de "pensando", o brilho sem quina, a
//!   pílula do Início que respira ao assentar e o olhar que segue o ponteiro.
//!
//! **Repouso.** Nada aqui pede quadro parado: cada animador pede o próximo só enquanto se mexe, e os sinais vivos (orbe,
//! brilho) só enquanto estão na tela, a 30 fps. Parado, o app fica no relógio de 5 s de sempre (~0 % de CPU).
//!
//! **Movimento reduzido.** Configurações › Aparência › "Reduzir movimento", `RIZOMA_SEM_ANIMACAO=1` ou o Windows com
//! "Efeitos de animação" desligado: tudo vai direto ao alvo, nada pede quadro e a abertura não roda. A decisão é feita
//! uma vez por quadro (`preferencia`) e chega a todo o app por `motion::Motion::on`.

mod animador;
mod curvas;
mod folha;
mod gaveta;
mod rolagem;
mod texto;
mod toque;

#[allow(unused_imports)]
pub(in crate::desktop) use animador::{animar, animar_mola, em_movimento, empurrar, pular_mola, pular_para, valor_de};
#[allow(unused_imports)]
pub(in crate::desktop) use curvas::{Curva, Mola, Transicao, entra_sai, mola, sai};
#[allow(unused_imports)]
pub(in crate::desktop) use folha::{Folha, capitulo, deslocar, folha, folha_por_chave, virar};
#[allow(unused_imports)]
pub(in crate::desktop) use gaveta::{Lado, altura_animada, gaveta_de_baixo, gaveta_lateral};
#[allow(unused_imports)]
pub(in crate::desktop) use rolagem::{Inercia, K_RODA, K_SEGUIR, RolagemSuave, Suave, deslize_do_meio};
#[allow(unused_imports)]
pub(in crate::desktop) use texto::{GaleriaEscalavel, escalar_galeria, largura_que_troca, texto_que_troca};
#[allow(unused_imports)]
pub(in crate::desktop) use toque::{APERTO, QUADRO_VIVO, apertar, apertar_ate, aperto, brilho, brilho_vivo, escalar, olhar, onda, orbe, respiro};

use eframe::egui::Context;

/// Movimento reduzido neste quadro? (o `Motion::on` que o quadro guardou; sem quadro guardado, reduzido.)
pub(in crate::desktop) fn reduzido(ctx: &Context) -> bool {
    !crate::motion::get(ctx).on
}

/// De onde vem a decisão de mexer ou não.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::desktop) struct Preferencia {
    /// `RIZOMA_SEM_ANIMACAO=1` (ou os testes, que desligam o movimento do app).
    pub sem_animacao: bool,
    /// Windows › Acessibilidade › Efeitos visuais › "Efeitos de animação" desligado.
    pub sistema: bool,
    /// Configurações › Aparência › "Reduzir movimento".
    pub usuario: bool,
}

impl Preferencia {
    pub fn reduzido(self) -> bool {
        self.sem_animacao || self.sistema || self.usuario
    }
}

/// O Windows pede menos movimento? Lido uma vez por processo (nos testes, nunca: o resultado não pode depender da
/// máquina).
fn sistema_pede_menos_movimento() -> bool {
    static LIDO: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LIDO.get_or_init(|| !cfg!(test) && super::entrada::sistema_pede_menos_movimento())
}

/// Tempo das animações do próprio egui (menus, recolhíveis): o `duration-200` do t3code, ou zero.
const TEMPO_DO_EGUI: f32 = 0.2;

/// A cada quadro, antes de guardar o `Motion`: o movimento está ligado? `ligado` é o do app (variável de ambiente,
/// testes) e `usuario` a chave "Reduzir movimento". Quando muda, acerta também o tempo das animações do egui.
pub(in crate::desktop) fn preferencia(ctx: &Context, ligado: bool, usuario: bool) -> bool {
    let p = Preferencia { sem_animacao: !ligado, sistema: sistema_pede_menos_movimento(), usuario };
    let mexe = !p.reduzido();
    let tempo = if mexe { TEMPO_DO_EGUI } else { 0.0 };
    if (ctx.style().animation_time - tempo).abs() > 1e-6 {
        ctx.style_mut(|s| s.animation_time = tempo);
    }
    mexe
}

#[cfg(test)]
#[path = "../../tests/regression/movimento-curvas-nos-extremos.rs"]
mod curvas_nos_extremos;

#[cfg(test)]
#[path = "../../tests/regression/movimento-animador-converge-e-para-de-repintar.rs"]
mod animador_converge_e_para_de_repintar;

#[cfg(test)]
#[path = "../../tests/regression/movimento-rolagem-inercial-independe-da-taxa-de-quadros.rs"]
mod rolagem_inercial_independe_da_taxa_de_quadros;

#[cfg(test)]
#[path = "../../tests/regression/movimento-reduzido-vai-direto-ao-alvo.rs"]
mod reduzido_vai_direto_ao_alvo;

#[cfg(test)]
#[path = "../../tests/regression/movimento-tempo-por-quadro-dos-animadores.rs"]
mod tempo_por_quadro_dos_animadores;

#[cfg(test)]
#[path = "../../tests/regression/movimento-texto-em-escala-sem-fonte-nova.rs"]
mod texto_em_escala_sem_fonte_nova;

#[cfg(test)]
#[path = "../../tests/regression/inicio-parado-repinta-20-vezes-por-segundo.rs"]
mod inicio_parado_repinta_20_vezes_por_segundo;

#[cfg(test)]
#[path = "../../tests/regression/arquivo-vigiado-mantem-o-app-repintando.rs"]
mod arquivo_vigiado_mantem_o_app_repintando;

#[cfg(test)]
#[path = "../../tests/regression/gaveta-lateral-abre-vazia.rs"]
mod gaveta_lateral_abre_vazia;

#[cfg(test)]
#[path = "../../tests/regression/compositor-cresce-em-altura-na-mola.rs"]
mod compositor_cresce_em_altura_na_mola;

#[cfg(test)]
#[path = "../../tests/regression/rolagem-do-botao-do-meio-depende-da-taxa-de-quadros.rs"]
mod rolagem_do_botao_do_meio_depende_da_taxa_de_quadros;

#[cfg(test)]
#[path = "../../tests/regression/brilho-de-pensando-com-quina.rs"]
mod brilho_de_pensando_com_quina;

#[cfg(test)]
#[path = "../../tests/regression/folha-vira-na-direcao-do-capitulo.rs"]
mod folha_vira_na_direcao_do_capitulo;

#[cfg(test)]
#[path = "../../tests/regression/botao-apertado-encolhe-e-volta-em-mola.rs"]
mod botao_apertado_encolhe_e_volta_em_mola;

#[cfg(test)]
#[path = "../../tests/regression/rotulo-do-seletor-troca-com-largura-animada.rs"]
mod rotulo_do_seletor_troca_com_largura_animada;

#[cfg(test)]
#[path = "../../tests/regression/rolagem-ao-fim-com-deslocamento-infinito-derruba-o-hit-test.rs"]
mod rolagem_ao_fim_com_deslocamento_infinito_derruba_o_hit_test;
