//! Visual › aviso (toast) e o aviso do app.

use super::*;

// ------------------------------------------------------------------------------------------------------------------
// Aviso (toast)
// ------------------------------------------------------------------------------------------------------------------

/// O conteúdo de um aviso: "**Rotina concluída** · 412 testes passaram — agora".
#[derive(Clone, Debug, PartialEq)]
pub(in crate::desktop) struct Aviso {
    pub icone: Icon,
    pub titulo: String,
    /// O complemento depois do " · " (vazio = sem).
    pub complemento: String,
    /// "agora", "há 2 min"… (vazio = sem).
    pub quando: String,
}

impl Aviso {
    pub fn novo(icone: Icon, titulo: impl Into<String>, complemento: impl Into<String>) -> Self {
        Aviso { icone, titulo: titulo.into(), complemento: complemento.into(), quando: "agora".into() }
    }
}

/// A largura que o aviso pede (até `max`).
pub(in crate::desktop) fn largura_do_aviso(ctx: &egui::Context, aviso: &Aviso, max: f32) -> f32 {
    let medir = |t: &str, f: FontId| ctx.fonts(|fo| fo.layout_no_wrap(t.to_owned(), f, Color32::WHITE).size().x);
    let mut w = 17.0 + 28.0 + 12.0 + medir(&aviso.titulo, negrito(16.0));
    if !aviso.complemento.is_empty() {
        w += 7.0 + medir(&format!("· {}", aviso.complemento), normal(16.0));
    }
    if !aviso.quando.is_empty() {
        w += 28.0 + medir(&aviso.quando, normal(13.0));
    }
    (w + 23.0).min(max)
}

/// Uma linha só, cortada com "…" em `largura`.
pub(in crate::desktop) fn uma_linha(painter: &Painter, texto: &str, fonte: FontId, cor: Color32, largura: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(texto.to_owned(), fonte, cor);
    job.wrap = egui::text::TextWrapping::truncate_at_width(largura.max(10.0));
    painter.layout_job(job)
}

/// Pinta o aviso do vídeo em `rect` (pílula branca de 64, círculo preto de 28 com o ícone branco, título 16/600 preto,
/// complemento `#5a5a5a`, "agora" à direita em `#8f8f8f`). `alfa` para a entrada e a saída.
pub(in crate::desktop) fn pintar_aviso(p: &Painter, rect: Rect, aviso: &Aviso, alfa: f32) {
    let v = c_visual();
    let raio = pilula(rect.height());
    // Sombra suave para o aviso se soltar do fundo.
    p.add(Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha((90.0 * alfa) as u8) }.as_shape(rect, raio));
    p.rect_filled(rect, raio, v.principal.gamma_multiply(alfa));
    let c = pos2(rect.left() + 17.0 + 14.0, rect.center().y);
    p.circle_filled(c, 14.0, v.sobre_principal.gamma_multiply(alfa));
    icon(p, Rect::from_center_size(c, Vec2::splat(15.0)), aviso.icone, v.principal.gamma_multiply(alfa));
    let mut x = c.x + 14.0 + 12.0;
    let limite = rect.right() - 23.0;
    let mut direita = limite;
    if !aviso.quando.is_empty() {
        let g = p.layout_no_wrap(aviso.quando.clone(), normal(13.0), v.texto_3.gamma_multiply(alfa));
        direita = limite - g.size().x - 28.0;
        p.galley(pos2(limite - g.size().x, rect.center().y - g.size().y / 2.0), g, v.texto_3);
    }
    let gt = uma_linha(p, &aviso.titulo, negrito(16.0), v.sobre_principal.gamma_multiply(alfa), direita - x);
    let alto = gt.size().y;
    p.galley(pos2(x, rect.center().y - alto / 2.0), gt.clone(), v.sobre_principal);
    x += gt.size().x + 7.0;
    if !aviso.complemento.is_empty() && x < direita - 20.0 {
        let gc = p.layout_no_wrap(format!("· {}", aviso.complemento), normal(16.0), v.aviso_complemento.gamma_multiply(alfa));
        let clip = Rect::from_min_max(pos2(x, rect.top()), pos2(direita, rect.bottom()));
        p.with_clip_rect(clip.intersect(p.clip_rect())).galley(pos2(x, rect.center().y - gc.size().y / 2.0), gc, v.aviso_complemento);
    }
}

/// O aviso numa linha do `ui` (para quem o põe no fluxo).
pub(in crate::desktop) fn aviso(ui: &mut Ui, aviso: &Aviso) -> Response {
    let largura = largura_do_aviso(ui.ctx(), aviso, ui.available_width());
    let (rect, resposta) = ui.allocate_exact_size(vec2(largura, medida::AVISO), Sense::click());
    pintar_aviso(ui.painter(), rect, aviso, 1.0);
    resposta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, rotulo_do_aviso(aviso)));
    resposta
}

/// O nome do aviso para leitores de tela: o título e o complemento.
pub(super) fn rotulo_do_aviso(aviso: &Aviso) -> String {
    if aviso.complemento.is_empty() { aviso.titulo.clone() } else { format!("{} · {}", aviso.titulo, aviso.complemento) }
}

/// Quanto tempo o aviso do app fica (s): mais para erro, que a pessoa precisa ler.
pub(in crate::desktop) const AVISO_DURACAO: f64 = 4.0;
pub(in crate::desktop) const AVISO_DURACAO_ERRO: f64 = 6.0;

pub(super) fn id_do_aviso_do_app() -> Id {
    Id::new("visual-aviso-do-app")
}

/// O aviso do app: o retorno de uma ação (`Desktop::notice`) vira a pílula branca do vídeo no pé da janela. Erro leva o
/// ícone de alerta e fica mais tempo. Texto vazio não avisa.
pub(in crate::desktop) fn avisar(ctx: &egui::Context, texto: &str, erro: bool, agora: f64) {
    let texto = texto.trim();
    if texto.is_empty() {
        return;
    }
    let aviso = Aviso { icone: if erro { Icon::Alert } else { Icon::Check }, titulo: texto.to_owned(), complemento: String::new(), quando: "agora".into() };
    let duracao = if erro { AVISO_DURACAO_ERRO } else { AVISO_DURACAO };
    ctx.data_mut(|d| d.insert_temp(id_do_aviso_do_app(), (aviso, agora, duracao)));
}

/// Desenha o aviso do app enquanto ele vale (chamar uma vez por quadro).
pub(in crate::desktop) fn mostrar_aviso_do_app(ctx: &egui::Context) {
    let Some((aviso, desde, duracao)) = ctx.data(|d| d.get_temp::<(Aviso, f64, f64)>(id_do_aviso_do_app())) else { return };
    if !mostrar_aviso(ctx, "app", &aviso, desde, duracao) {
        ctx.data_mut(|d| d.remove::<(Aviso, f64, f64)>(id_do_aviso_do_app()));
    }
}

/// O aviso do app está na tela?
pub(in crate::desktop) fn aviso_do_app_na_tela(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<(Aviso, f64, f64)>(id_do_aviso_do_app())).is_some()
}

/// Quanto o aviso aparece em `agora` (0 a 1): entra em 0,28 s, fica `duracao` s e sai em 0,22 s.
pub(in crate::desktop) fn presenca_do_aviso(agora: f64, desde: f64, duracao: f64) -> f32 {
    let dt = agora - desde;
    if dt < 0.0 || dt > duracao + 0.22 {
        return 0.0;
    }
    let entra = movimento::sai((dt / 0.28).clamp(0.0, 1.0) as f32);
    let sai = 1.0 - movimento::sai(((dt - duracao) / 0.22).clamp(0.0, 1.0) as f32);
    entra.min(sai)
}

/// Mostra o aviso flutuando no alto da janela, centrado logo abaixo da barra de cima, por `duracao` segundos desde
/// `desde` (relógio do egui). Entra descendo 12 px com fade e sai em fade. Devolve `false` quando já sumiu (quem chamou
/// pode esquecê-lo). Fica no alto, e não no pé como no vídeo, para nunca cobrir o compositor; é só desenho (não segura
/// cliques nem cria rótulo de acessibilidade: quem avisa deixa o texto também num lugar fixo, como o rodapé).
pub(in crate::desktop) fn mostrar_aviso(ctx: &egui::Context, id: impl std::hash::Hash, aviso: &Aviso, desde: f64, duracao: f64) -> bool {
    let agora = ctx.input(|i| i.time);
    let reduzido = movimento::reduzido(ctx);
    let alfa = if reduzido { if agora - desde <= duracao { 1.0 } else { 0.0 } } else { presenca_do_aviso(agora, desde, duracao) };
    if alfa <= 0.0 {
        return agora - desde < 0.0;
    }
    let tela = ctx.screen_rect();
    let largura = largura_do_aviso(ctx, aviso, (tela.width() - 48.0).max(200.0));
    let dy = -12.0 * (1.0 - alfa);
    let rect = Rect::from_center_size(pos2(tela.center().x, tela.top() + altura::BARRA + 14.0 + medida::AVISO / 2.0 + dy), vec2(largura, medida::AVISO));
    // Só pintado, numa camada por cima de tudo: não registra controle nenhum (cliques e rótulos ficam com o que está
    // embaixo). O texto continua no rodapé, para leitores de tela.
    let dispensado = false;
    let pintor = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new(("visual-aviso", id))));
    pintar_aviso(&pintor, rect, aviso, alfa);
    // Só pede quadros seguidos enquanto entra ou sai; parado na tela, acorda só na hora de sair (o app parado não gasta
    // CPU por causa do aviso).
    let dt = agora - desde;
    if !reduzido && (dt < 0.3 || dt >= duracao) {
        ctx.request_repaint();
    } else {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((duracao - dt).max(0.016)));
    }
    !dispensado
}

