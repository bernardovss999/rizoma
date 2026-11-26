//! Ícones de linha do conjunto Lucide, o mesmo que o t3code usa (`lucide-react`). Os caminhos SVG originais (grade de
//! 24 por 24, traço 2, pontas redondas) foram portados para cá e são desenhados pelo próprio app com traço fino, sem
//! fonte de ícones. As marcas do Claude e da OpenAI vêm cheias, sem caixa branca, como no seletor do t3code.
//!
//! Lucide: ISC License. Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT).
//! All other copyright (c) for Lucide are held by Lucide Contributors 2022. Texto da licença em `LICENSE-LUCIDE`.
//! Marcas `ClaudeAI` e `OpenAI`: caminhos de apps/web/src/components/Icons.tsx do t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use eframe::egui::{self, Color32, ColorImage, Id, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Search,
    Plus,
    Folder,
    Chat,
    ChevronDown,
    ChevronRight,
    Bars,
    Gear,
    Branch,
    Terminal,
    External,
    Clip,
    Send,
    Stop,
    Copy,
    Check,
    Close,
    File,
    Pencil,
    Eye,
    Globe,
    Wrench,
    #[allow(dead_code)]
    Bolt,
    Refresh,
    Memory,
    Sidebar,
    Lock,
    Calendar,
    Play,
    More,
    Pin,
    Archive,
    Sort,
    Mic,
    User,
    Plug,
    Cpu,
    LockOpen,
    Shield,
    ListChecks,
    SquarePen,
    Bot,
    FolderOpen,
    ArrowUp,
    /// `arrow-down` (mover na lista de microfones).
    ArrowDown,
    /// `circle-alert` (pílula de erro do ditado).
    Alert,
    /// `pause` (teste de microfone).
    Pause,
    /// `grip-vertical` (arrastar para reordenar).
    Grip,
    /// git-pull-request
    PullRequest,
    /// app-window (navegador)
    Browser,
    /// smartphone
    Device,
    /// monitor
    Computer,
    /// code
    Code,
    /// undo-2 (redefinir um ajuste; ENCAIXE paridade-c, T3 #30925)
    Undo2,
    /// v0.2.2 (vídeo): `gauge` (Uso, Modo rápido).
    Gauge,
    /// v0.2.2 (vídeo): `layers` (Várias IAs).
    Layers,
    /// v0.2.2 (vídeo): `users` (subagentes).
    Users,
    /// v0.2.2 (vídeo): `circle-dot` (issue).
    CircleDot,
    /// v0.2.2 (vídeo): `arrow-up-right` (levar para o Início).
    ArrowUpRight,
    /// v0.2.2 (vídeo): `keyboard` (atalhos).
    Keyboard,
    /// v0.2.2 (vídeo): `sliders-vertical` (ajustes).
    Sliders,
    /// v0.2.2: `chevron-left` (mês anterior no calendário; pedido do Opus C).
    ChevronLeft,
}

impl Icon {
    /// O nome do botão que só tem este ícone (acessibilidade e testes de clique).
    pub fn name(self) -> &'static str {
        match self {
            Icon::Send | Icon::ArrowUp => "Enviar",
            Icon::Stop => "Parar",
            Icon::Clip => "Anexar contexto",
            Icon::Close => "Fechar",
            Icon::Search => "Buscar",
            Icon::Plus => "Adicionar",
            Icon::Copy => "Copiar",
            Icon::Refresh => "Atualizar",
            Icon::Sidebar => "Barra lateral",
            Icon::More => "Mais opções",
            Icon::Play => "Rodar",
            Icon::Pin => "Fixar",
            Icon::Archive => "Arquivar",
            Icon::Sort => "Ordenar",
            Icon::Mic => "Ditar",
            Icon::SquarePen => "Nova conversa",
            _ => "Botão",
        }
    }
}

/// Uma peça de um ícone Lucide: caminho SVG, círculo, retângulo arredondado ou ponto cheio.
enum El {
    P(&'static str),
    C(f32, f32, f32),
    R(f32, f32, f32, f32, f32),
    Dot(f32, f32),
    /// Retângulo cheio (o quadrado do Parar).
    Fill(f32, f32, f32, f32, f32),
}

use El::{C, Dot, Fill, P, R};

/// Os caminhos do Lucide para cada ícone (nomes do Lucide nos comentários).
fn lucide(icon: Icon) -> &'static [El] {
    match icon {
        // search
        Icon::Search => &[C(11.0, 11.0, 8.0), P("m21 21-4.34-4.34")],
        // plus
        Icon::Plus => &[P("M5 12h14"), P("M12 5v14")],
        // folder
        Icon::Folder => &[P("M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z")],
        // message-square
        Icon::Chat => &[P("M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z")],
        // chevron-down / chevron-right
        Icon::ChevronDown => &[P("m6 9 6 6 6-6")],
        Icon::ChevronRight => &[P("m9 18 6-6-6-6")],
        Icon::ChevronLeft => &[P("m15 18-6-6 6-6")],
        // chart-no-axes-column
        Icon::Bars => &[P("M18 20V10"), P("M12 20V4"), P("M6 20v-6")],
        // settings
        Icon::Gear => &[
            P("M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"),
            C(12.0, 12.0, 3.0),
        ],
        // git-branch
        Icon::Branch => &[P("M6 3v12"), C(18.0, 6.0, 3.0), C(6.0, 18.0, 3.0), P("M18 9a9 9 0 0 1-9 9")],
        // terminal
        Icon::Terminal => &[P("M12 19h8"), P("m4 17 6-6-6-6")],
        // external-link
        Icon::External => &[P("M15 3h6v6"), P("M10 14 21 3"), P("M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6")],
        // paperclip
        Icon::Clip => &[P("m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48")],
        // send
        Icon::Send => &[
            P("M14.536 21.686a.5.5 0 0 0 .937-.024l6.5-19a.496.496 0 0 0-.635-.635l-19 6.5a.5.5 0 0 0-.024.937l7.93 3.18a2 2 0 0 1 1.112 1.11z"),
            P("m21.854 2.147-10.94 10.939"),
        ],
        // square (cheio)
        Icon::Stop => &[Fill(5.0, 5.0, 14.0, 14.0, 2.5)],
        // copy
        Icon::Copy => &[R(8.0, 8.0, 14.0, 14.0, 2.0), P("M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2")],
        // check
        Icon::Check => &[P("M20 6 9 17l-5-5")],
        // x
        Icon::Close => &[P("M18 6 6 18"), P("m6 6 12 12")],
        // file
        Icon::File => &[P("M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"), P("M14 2v4a2 2 0 0 0 2 2h4")],
        // pencil
        Icon::Pencil => &[
            P("M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"),
            P("m15 5 4 4"),
        ],
        // eye
        Icon::Eye => &[P("M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"), C(12.0, 12.0, 3.0)],
        // globe
        Icon::Globe => &[C(12.0, 12.0, 10.0), P("M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"), P("M2 12h20")],
        // wrench
        Icon::Wrench => &[P("M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z")],
        // zap
        Icon::Bolt => &[P("M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z")],
        // refresh-cw
        Icon::Refresh => &[
            P("M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"),
            P("M21 3v5h-5"),
            P("M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"),
            P("M8 16H3v5"),
        ],
        // book-open
        Icon::Memory => &[P("M12 7v14"), P("M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z")],
        // panel-left
        Icon::Sidebar => &[R(3.0, 3.0, 18.0, 18.0, 2.0), P("M9 3v18")],
        // lock
        Icon::Lock => &[R(3.0, 11.0, 18.0, 11.0, 2.0), P("M7 11V7a5 5 0 0 1 10 0v4")],
        // calendar
        Icon::Calendar => &[P("M8 2v4"), P("M16 2v4"), R(3.0, 4.0, 18.0, 18.0, 2.0), P("M3 10h18")],
        // play
        Icon::Play => &[P("M6 3 20 12 6 21Z")],
        // ellipsis
        Icon::More => &[Dot(12.0, 12.0), Dot(19.0, 12.0), Dot(5.0, 12.0)],
        // pin
        Icon::Pin => &[
            P("M12 17v5"),
            P("M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"),
        ],
        // archive
        Icon::Archive => &[R(2.0, 3.0, 20.0, 5.0, 1.0), P("M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8"), P("M10 12h4")],
        // arrow-up-down
        Icon::Sort => &[P("m21 16-4 4-4-4"), P("M17 20V4"), P("m3 8 4-4 4 4"), P("M7 4v16")],
        // mic
        Icon::Mic => &[P("M12 19v3"), P("M19 10v2a7 7 0 0 1-14 0v-2"), R(9.0, 2.0, 6.0, 13.0, 3.0)],
        // arrow-down
        Icon::ArrowDown => &[P("M12 5v14"), P("m19 12-7 7-7-7")],
        // circle-alert
        Icon::Alert => &[C(12.0, 12.0, 10.0), P("M12 8v4"), P("M12 16h.01")],
        // pause
        Icon::Pause => &[R(14.0, 4.0, 4.0, 16.0, 1.0), R(6.0, 4.0, 4.0, 16.0, 1.0)],
        // grip-vertical
        Icon::Grip => &[Dot(9.0, 12.0), Dot(9.0, 5.0), Dot(9.0, 19.0), Dot(15.0, 12.0), Dot(15.0, 5.0), Dot(15.0, 19.0)],
        // user
        Icon::User => &[P("M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"), C(12.0, 7.0, 4.0)],
        // plug
        Icon::Plug => &[P("M12 22v-5"), P("M9 8V2"), P("M15 8V2"), P("M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z")],
        // cpu
        Icon::Cpu => &[
            R(4.0, 4.0, 16.0, 16.0, 2.0),
            R(9.0, 9.0, 6.0, 6.0, 1.0),
            P("M15 2v2"),
            P("M15 20v2"),
            P("M2 15h2"),
            P("M2 9h2"),
            P("M20 15h2"),
            P("M20 9h2"),
            P("M9 2v2"),
            P("M9 20v2"),
        ],
        // lock-open
        Icon::LockOpen => &[R(3.0, 11.0, 18.0, 11.0, 2.0), P("M7 11V7a5 5 0 0 1 9.9-1")],
        // shield-check
        Icon::Shield => &[
            P("M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"),
            P("m9 12 2 2 4-4"),
        ],
        // list-checks
        Icon::ListChecks => &[P("m3 17 2 2 4-4"), P("m3 7 2 2 4-4"), P("M13 6h8"), P("M13 12h8"), P("M13 18h8")],
        // square-pen
        Icon::SquarePen => &[
            P("M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"),
            P("M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z"),
        ],
        // bot
        Icon::Bot => &[P("M12 8V4H8"), R(4.0, 8.0, 16.0, 12.0, 2.0), P("M2 14h2"), P("M20 14h2"), P("M15 13v2"), P("M9 13v2")],
        // folder-open
        Icon::FolderOpen => &[P("m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2")],
        // arrow-up
        Icon::ArrowUp => &[P("m5 12 7-7 7 7"), P("M12 19V5")],
        // git-pull-request
        Icon::PullRequest => &[C(18.0, 18.0, 3.0), C(6.0, 6.0, 3.0), P("M13 6h3a2 2 0 0 1 2 2v7"), P("M6 9v12")],
        // app-window
        Icon::Browser => &[R(2.0, 4.0, 20.0, 16.0, 2.0), P("M10 4v4"), P("M2 8h20"), P("M6 4v4")],
        // smartphone
        Icon::Device => &[R(5.0, 2.0, 14.0, 20.0, 2.0), Dot(12.0, 18.0)],
        // monitor
        Icon::Computer => &[R(2.0, 3.0, 20.0, 14.0, 2.0), P("M8 21h8"), P("M12 17v4")],
        // code
        Icon::Code => &[P("m16 18 6-6-6-6"), P("m8 6-6 6 6 6")],
        Icon::Undo2 => &[P("M9 14 4 9l5-5"), P("M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11")],
        // gauge
        Icon::Gauge => &[P("m12 14 4-4"), P("M3.34 19a10 10 0 1 1 17.32 0")],
        // layers
        Icon::Layers => &[
            P("M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z"),
            P("M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12"),
            P("M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17"),
        ],
        // users
        Icon::Users => &[P("M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"), C(9.0, 7.0, 4.0), P("M22 21v-2a4 4 0 0 0-3-3.87"), P("M16 3.13a4 4 0 0 1 0 7.75")],
        // circle-dot
        Icon::CircleDot => &[C(12.0, 12.0, 10.0), C(12.0, 12.0, 1.0)],
        // arrow-up-right
        Icon::ArrowUpRight => &[P("M7 7h10v10"), P("M7 17 17 7")],
        // keyboard
        Icon::Keyboard => &[P("M10 8h.01"), P("M12 12h.01"), P("M14 8h.01"), P("M16 12h.01"), P("M18 8h.01"), P("M6 8h.01"), P("M7 16h10"), P("M8 12h.01"), R(2.0, 4.0, 20.0, 16.0, 2.0)],
        // sliders-vertical
        Icon::Sliders => &[P("M10 8h4"), P("M12 21v-9"), P("M12 8V3"), P("M17 16h4"), P("M19 12V3"), P("M19 21v-5"), P("M3 14h4"), P("M5 10V3"), P("M5 21v-7")],
    }
}

/// Desenha `icon` dentro de `rect` (quadrado), na cor dada, com o traço fino do Lucide no tamanho do t3code
/// (`size-4`: traço 2 numa grade de 24 vira 1,33 px num ícone de 16 px).
pub fn icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    let s = side / 24.0;
    let origin = rect.center() - vec2(12.0, 12.0) * s;
    let at = |x: f32, y: f32| -> Pos2 { origin + vec2(x, y) * s };
    let stroke = Stroke::new((2.0 * s).clamp(1.15, 2.2), color);
    for el in lucide(icon) {
        match el {
            P(d) => {
                for (points, closed) in path(d, 6) {
                    let points: Vec<Pos2> = points.iter().map(|p| at(p.x, p.y)).collect();
                    if points.len() < 2 {
                        continue;
                    }
                    if closed {
                        painter.add(Shape::closed_line(points, stroke));
                    } else {
                        painter.add(Shape::line(points, stroke));
                    }
                }
            }
            C(x, y, r) => {
                painter.circle_stroke(at(*x, *y), r * s, stroke);
            }
            R(x, y, w, h, r) => {
                painter.rect_stroke(Rect::from_min_size(at(*x, *y), vec2(*w, *h) * s), r * s, stroke, StrokeKind::Middle);
            }
            Dot(x, y) => {
                painter.circle_filled(at(*x, *y), (1.6 * s).max(1.1), color);
            }
            Fill(x, y, w, h, r) => {
                painter.rect_filled(Rect::from_min_size(at(*x, *y), vec2(*w, *h) * s), r * s, color);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------
// Caminhos SVG: leitor mínimo (M L H V C S Q T A Z, absolutos e relativos) que achata curvas em linhas.
// ------------------------------------------------------------------------------------------------------------------

struct Lex<'a> {
    s: &'a [u8],
    i: usize,
}

impl Lex<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len() && (self.s[self.i].is_ascii_whitespace() || self.s[self.i] == b',') {
            self.i += 1;
        }
    }

    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.s.get(self.i)?;
        if c.is_ascii_alphabetic() {
            self.i += 1;
            Some(c)
        } else {
            None
        }
    }

    fn has_number(&mut self) -> bool {
        self.skip();
        matches!(self.s.get(self.i), Some(c) if c.is_ascii_digit() || *c == b'-' || *c == b'+' || *c == b'.')
    }

    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.i;
        let s = self.s;
        if matches!(s.get(self.i), Some(b'-' | b'+')) {
            self.i += 1;
        }
        let mut dot = false;
        while let Some(&c) = s.get(self.i) {
            if c.is_ascii_digit() {
                self.i += 1;
            } else if c == b'.' && !dot {
                dot = true;
                self.i += 1;
            } else if (c == b'e' || c == b'E') && self.i > start {
                self.i += 1;
                if matches!(s.get(self.i), Some(b'-' | b'+')) {
                    self.i += 1;
                }
            } else {
                break;
            }
        }
        std::str::from_utf8(&s[start..self.i]).ok()?.parse().ok()
    }

    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.s.get(self.i)?;
        self.i += 1;
        match c {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
}

fn cubic(out: &mut Vec<Pos2>, p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, steps: usize) {
    for k in 1..=steps {
        let t = k as f32 / steps as f32;
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        out.push(pos2(
            p0.x * w[0] + p1.x * w[1] + p2.x * w[2] + p3.x * w[3],
            p0.y * w[0] + p1.y * w[1] + p2.y * w[2] + p3.y * w[3],
        ));
    }
}

/// Arco elíptico do SVG (parametrização por extremos, apêndice F.6.5 da especificação) achatado em linhas.
#[allow(clippy::too_many_arguments)]
fn arc(out: &mut Vec<Pos2>, p0: Pos2, rx: f32, ry: f32, phi: f32, large: bool, sweep: bool, p1: Pos2) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 || p0 == p1 {
        out.push(p1);
        return;
    }
    let (sin, cos) = phi.to_radians().sin_cos();
    let (dx2, dy2) = ((p0.x - p1.x) / 2.0, (p0.y - p1.y) / 2.0);
    let x1p = cos * dx2 + sin * dy2;
    let y1p = -sin * dx2 + cos * dy2;
    let lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let coef = if den > 0.0 { (num / den).max(0.0).sqrt() } else { 0.0 } * if large == sweep { -1.0 } else { 1.0 };
    let cxp = coef * rx * y1p / ry;
    let cyp = -coef * ry * x1p / rx;
    let cx = cos * cxp - sin * cyp + (p0.x + p1.x) / 2.0;
    let cy = sin * cxp + cos * cyp + (p0.y + p1.y) / 2.0;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let (ux, uy) = ((x1p - cxp) / rx, (y1p - cyp) / ry);
    let (vx, vy) = ((-x1p - cxp) / rx, (-y1p - cyp) / ry);
    let th1 = angle(1.0, 0.0, ux, uy);
    let mut dth = angle(ux, uy, vx, vy);
    if !sweep && dth > 0.0 {
        dth -= std::f32::consts::TAU;
    } else if sweep && dth < 0.0 {
        dth += std::f32::consts::TAU;
    }
    let n = ((dth.abs() / (std::f32::consts::PI / 12.0)).ceil() as usize).max(2);
    for k in 1..=n {
        let t = th1 + dth * k as f32 / n as f32;
        let (st, ct) = t.sin_cos();
        out.push(pos2(cx + rx * ct * cos - ry * st * sin, cy + rx * ct * sin + ry * st * cos));
    }
    if let Some(last) = out.last_mut() {
        *last = p1;
    }
}

/// Lê um `d` de SVG e devolve os subcaminhos achatados, cada um com a marca de fechado (`Z`).
fn path(d: &str, steps: usize) -> Vec<(Vec<Pos2>, bool)> {
    let mut lex = Lex { s: d.as_bytes(), i: 0 };
    let mut out: Vec<(Vec<Pos2>, bool)> = Vec::new();
    let mut cur = Vec::<Pos2>::new();
    let mut pen = pos2(0.0, 0.0);
    let mut start = pen;
    let mut last_ctrl: Option<Pos2> = None;
    let mut last_quad: Option<Pos2> = None;
    let mut cmd = b'M';
    loop {
        if let Some(c) = lex.command() {
            cmd = c;
            if c == b'Z' || c == b'z' {
                if !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), true));
                }
                pen = start;
                last_ctrl = None;
                last_quad = None;
                continue;
            }
        } else if !lex.has_number() {
            break;
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { pen } else { pos2(0.0, 0.0) };
        let pt = |lex: &mut Lex| -> Option<Pos2> { Some(pos2(base.x + lex.number()?, base.y + lex.number()?)) };
        let mut ctrl = None;
        let mut quad = None;
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let Some(p) = pt(&mut lex) else { break };
                if cur.len() > 1 {
                    out.push((std::mem::take(&mut cur), false));
                }
                cur.clear();
                cur.push(p);
                pen = p;
                start = p;
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                let Some(p) = pt(&mut lex) else { break };
                if cur.is_empty() {
                    cur.push(pen);
                }
                cur.push(p);
                pen = p;
            }
            b'H' => {
                let Some(x) = lex.number() else { break };
                pen = pos2(if rel { pen.x + x } else { x }, pen.y);
                cur.push(pen);
            }
            b'V' => {
                let Some(y) = lex.number() else { break };
                pen = pos2(pen.x, if rel { pen.y + y } else { y });
                cur.push(pen);
            }
            b'C' => {
                let (Some(a), Some(b), Some(p)) = (pt(&mut lex), pt(&mut lex), pt(&mut lex)) else { break };
                cubic(&mut cur, pen, a, b, p, steps);
                ctrl = Some(b);
                pen = p;
            }
            b'S' => {
                let (Some(b), Some(p)) = (pt(&mut lex), pt(&mut lex)) else { break };
                let a = last_ctrl.map(|c| pos2(2.0 * pen.x - c.x, 2.0 * pen.y - c.y)).unwrap_or(pen);
                cubic(&mut cur, pen, a, b, p, steps);
                ctrl = Some(b);
                pen = p;
            }
            b'Q' | b'T' => {
                let q = if cmd.to_ascii_uppercase() == b'Q' {
                    let Some(q) = pt(&mut lex) else { break };
                    q
                } else {
                    last_quad.map(|c| pos2(2.0 * pen.x - c.x, 2.0 * pen.y - c.y)).unwrap_or(pen)
                };
                let Some(p) = pt(&mut lex) else { break };
                let a = pen + (q - pen) * (2.0 / 3.0);
                let b = p + (q - p) * (2.0 / 3.0);
                cubic(&mut cur, pen, a, b, p, steps);
                quad = Some(q);
                pen = p;
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(phi), Some(large), Some(sweep)) = (lex.number(), lex.number(), lex.number(), lex.flag(), lex.flag()) else { break };
                let Some(p) = pt(&mut lex) else { break };
                if cur.is_empty() {
                    cur.push(pen);
                }
                arc(&mut cur, pen, rx, ry, phi, large, sweep, p);
                pen = p;
            }
            _ => break,
        }
        if cur.is_empty() {
            cur.push(pen);
        }
        last_ctrl = ctrl;
        last_quad = quad;
    }
    if cur.len() > 1 {
        out.push((cur, false));
    }
    out
}

// ------------------------------------------------------------------------------------------------------------------
// Marcas cheias (Claude e OpenAI): rasterizadas uma vez numa textura, com cobertura por superamostragem.
// ------------------------------------------------------------------------------------------------------------------

/// O laranja da marca do Claude (`#d97757`, `fill-[#d97757]` no t3code). É cor da marca, não do tema.
const CLAUDE_LARANJA: Color32 = Color32::from_rgb(0xD9, 0x77, 0x57);

const CLAUDE_D: &str = "m50.228 170.321 50.357-28.257.843-2.463-.843-1.361h-2.462l-8.426-.518-28.775-.778-24.952-1.037-24.175-1.296-6.092-1.297L0 125.796l.583-3.759 5.12-3.434 7.324.648 16.202 1.101 24.304 1.685 17.629 1.037 26.118 2.722h4.148l.583-1.685-1.426-1.037-1.101-1.037-25.147-17.045-27.22-18.017-14.258-10.37-7.713-5.25-3.888-4.925-1.685-10.758 7-7.713 9.397.649 2.398.648 9.527 7.323 20.35 15.75L94.817 91.9l3.889 3.24 1.555-1.102.195-.777-1.75-2.917-14.453-26.118-15.425-26.572-6.87-11.018-1.814-6.61c-.648-2.723-1.102-4.991-1.102-7.778l7.972-10.823L71.42 0 82.05 1.426l4.472 3.888 6.61 15.101 10.694 23.786 16.591 32.34 4.861 9.592 2.592 8.879.973 2.722h1.685v-1.556l1.36-18.211 2.528-22.36 2.463-28.776.843-8.1 4.018-9.722 7.971-5.25 6.222 2.981 5.12 7.324-.713 4.73-3.046 19.768-5.962 30.98-3.889 20.739h2.268l2.593-2.593 10.499-13.934 17.628-22.036 7.778-8.749 9.073-9.657 5.833-4.601h11.018l8.1 12.055-3.628 12.443-11.342 14.388-9.398 12.184-13.48 18.147-8.426 14.518.778 1.166 2.01-.194 30.46-6.481 16.462-2.982 19.637-3.37 8.88 4.148.971 4.213-3.5 8.62-20.998 5.184-24.628 4.926-36.682 8.685-.454.324.519.648 16.526 1.555 7.065.389h17.304l32.21 2.398 8.426 5.574 5.055 6.805-.843 5.184-12.962 6.611-17.498-4.148-40.83-9.721-14-3.5h-1.944v1.167l11.666 11.406 21.387 19.314 26.767 24.887 1.36 6.157-3.434 4.86-3.63-.518-23.526-17.693-9.073-7.972-20.545-17.304h-1.36v1.814l4.73 6.935 25.017 37.59 1.296 11.536-1.814 3.76-6.481 2.268-7.13-1.297-14.647-20.544-15.1-23.138-12.185-20.739-1.49.843-7.194 77.448-3.37 3.953-7.778 2.981-6.48-4.925-3.436-7.972 3.435-15.749 4.148-20.544 3.37-16.333 3.046-20.285 1.815-6.74-.13-.454-1.49.194-15.295 20.999-23.267 31.433-18.406 19.702-4.407 1.75-7.648-3.954.713-7.064 4.277-6.286 25.47-32.405 15.36-20.092 9.917-11.6-.065-1.686h-.583L44.07 198.125l-12.055 1.555-5.185-4.86.648-7.972 2.463-2.593 20.35-13.999-.064.065Z";

const OPENAI_D: &str = "M252.794 108.802C289.191 99.0484 326.265 110.305 351.148 135.135C385.113 126.072 422.85 134.862 449.492 161.505C476.136 188.149 484.925 225.888 475.862 259.85V259.854C500.696 284.735 511.95 321.81 502.198 358.207C492.447 394.602 464.161 421.084 430.215 430.217C421.083 464.162 394.603 492.448 358.206 502.199C321.812 511.951 284.734 500.693 259.852 475.864C225.887 484.927 188.15 476.137 161.507 449.495C134.864 422.851 126.073 385.111 135.136 351.149C110.304 326.266 99.0496 289.192 108.801 252.795C118.552 216.4 146.84 189.918 180.784 180.785C189.917 146.841 216.396 118.553 252.794 108.802ZM374.292 407.145C374.292 411.271 372.092 415.086 368.517 417.148L283.723 466.102C302.487 480.585 327.555 486.459 352.217 479.852C386.997 470.532 410.068 439.312 410.555 405.006V317.717C410.555 315.08 409.125 312.621 406.843 311.303L374.292 292.509V407.145ZM251.868 415.897C248.296 417.959 243.893 417.959 240.317 415.897L155.526 366.942C152.366 390.436 159.811 415.08 177.866 433.136H177.863C203.325 458.594 241.896 462.962 271.85 446.232L347.449 402.586C349.735 401.268 351.148 398.8 351.148 396.163V358.579L251.868 415.897ZM368.602 220.628C366.319 219.309 363.474 219.318 361.191 220.637L328.641 239.431L427.921 296.749C431.496 298.811 433.697 302.627 433.697 306.752V404.661C455.622 395.654 473.244 376.881 479.851 352.218C489.169 317.442 473.668 281.85 444.201 264.274L368.602 220.628ZM177.303 206.34C155.377 215.348 137.756 234.122 131.148 258.783C121.832 293.561 137.331 329.153 166.799 346.727L242.398 390.373C244.68 391.692 247.525 391.684 249.807 390.366L282.357 371.572L183.078 314.253C179.504 312.189 177.303 308.375 177.303 304.251V206.34ZM259.849 279.145V331.858L305.5 358.213L351.15 331.858V279.145L305.5 252.789L259.849 279.145ZM327.276 144.9C308.512 130.418 283.445 124.543 258.782 131.15C224.002 140.471 200.931 171.691 200.445 205.995V293.286C200.445 295.923 201.875 298.381 204.158 299.7L236.707 318.493V203.856C236.707 199.731 238.909 195.916 242.483 193.853L327.276 144.9ZM433.137 177.867C407.675 152.407 369.103 148.038 339.149 164.769L263.55 208.415C261.265 209.734 259.852 212.202 259.852 214.838V252.423L359.132 195.105C362.703 193.041 367.108 193.041 370.682 195.105L455.473 244.06C458.635 220.567 451.189 195.922 433.135 177.867H433.137Z";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Marca {
    Claude,
    OpenAi,
}

impl Marca {
    fn data(self) -> (&'static str, Rect, bool) {
        match self {
            Marca::Claude => (CLAUDE_D, Rect::from_min_size(pos2(0.0, 0.0), vec2(256.0, 257.0)), false),
            Marca::OpenAi => (OPENAI_D, Rect::from_min_size(pos2(100.0, 100.0), vec2(411.0, 411.0)), true),
        }
    }
}

/// A cobertura (0 a 255) de um caminho cheio numa imagem `size` × `size`, com regra não-zero ou par-ímpar.
fn rasterize(d: &str, view: Rect, evenodd: bool, size: usize) -> Vec<u8> {
    const SS: usize = 4;
    let scale = size as f32 / view.width().max(view.height());
    let offset = vec2(
        (size as f32 - view.width() * scale) / 2.0 - view.min.x * scale,
        (size as f32 - view.height() * scale) / 2.0 - view.min.y * scale,
    );
    let mut edges: Vec<(Pos2, Pos2)> = Vec::new();
    for (points, _) in path(d, 16) {
        let points: Vec<Pos2> = points.iter().map(|p| pos2(p.x * scale + offset.x, p.y * scale + offset.y)).collect();
        for k in 0..points.len() {
            let (a, b) = (points[k], points[(k + 1) % points.len()]);
            if (a.y - b.y).abs() > 1e-6 {
                edges.push((a, b));
            }
        }
    }
    let mut cover = vec![0u16; size * size];
    let mut hits: Vec<(f32, i32)> = Vec::new();
    for row in 0..size * SS {
        let y = (row as f32 + 0.5) / SS as f32;
        hits.clear();
        for (a, b) in &edges {
            let (lo, hi) = if a.y < b.y { (a, b) } else { (b, a) };
            if y >= lo.y && y < hi.y {
                let x = lo.x + (y - lo.y) * (hi.x - lo.x) / (hi.y - lo.y);
                hits.push((x, if b.y > a.y { 1 } else { -1 }));
            }
        }
        hits.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut wind = 0;
        for k in 0..hits.len().saturating_sub(1) {
            wind += hits[k].1;
            let inside = if evenodd { (k + 1) % 2 == 1 } else { wind != 0 };
            if !inside {
                continue;
            }
            let from = ((hits[k].0 * SS as f32 - 0.5).ceil().max(0.0)) as usize;
            let to = ((hits[k + 1].0 * SS as f32 - 0.5).ceil().max(0.0) as usize).min(size * SS);
            for c in from..to {
                cover[(row / SS) * size + c / SS] += 1;
            }
        }
    }
    cover.iter().map(|&c| ((c as u32 * 255) / (SS * SS) as u32).min(255) as u8).collect()
}

fn textura(ctx: &egui::Context, marca: Marca) -> TextureHandle {
    let id = Id::new(("rizoma-marca", marca));
    if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return tex;
    }
    const SIZE: usize = 128;
    let (d, view, evenodd) = marca.data();
    let pixels = rasterize(d, view, evenodd, SIZE).into_iter().map(|a| Color32::from_rgba_premultiplied(a, a, a, a)).collect();
    let tex = ctx.load_texture(format!("marca-{marca:?}"), ColorImage::new([SIZE, SIZE], pixels), TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR });
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    tex
}

/// Desenha a marca cheia, sem caixa, na cor da marca (Claude) ou do texto (OpenAI, `fill-current`).
pub fn marca(painter: &Painter, rect: Rect, marca: Marca, alpha: f32) {
    let color = match marca {
        Marca::Claude => CLAUDE_LARANJA,
        Marca::OpenAi => crate::tema::c_ink(),
    };
    let tex = textura(painter.ctx(), marca);
    let side = rect.width().min(rect.height());
    let rect = Rect::from_center_size(rect.center(), vec2(side, side));
    painter.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color.gamma_multiply(alpha));
}

/// O logo de um agente ou modelo: as marcas do Claude e da OpenAI cheias e limpas; os outros pela imagem de sempre.
pub fn logo(painter: &Painter, logos: &crate::ecosystem::Logos, logo: crate::ecosystem::Logo, rect: Rect, alpha: f32) {
    match logo {
        crate::ecosystem::Logo::Claude => marca(painter, rect, Marca::Claude, alpha),
        crate::ecosystem::Logo::OpenAi => marca(painter, rect, Marca::OpenAi, alpha),
        other => crate::ecosystem::draw_logo(painter, logos, other, rect, alpha),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, pos2};

    const TODOS: [Icon; 63] = [
        Icon::Search, Icon::Plus, Icon::Folder, Icon::Chat, Icon::ChevronDown, Icon::ChevronRight, Icon::Bars, Icon::Gear,
        Icon::Branch, Icon::Terminal, Icon::External, Icon::Clip, Icon::Send, Icon::Stop, Icon::Copy, Icon::Check,
        Icon::Close, Icon::File, Icon::Pencil, Icon::Eye, Icon::Globe, Icon::Wrench, Icon::Bolt,
        Icon::Refresh, Icon::Memory, Icon::Sidebar, Icon::Lock, Icon::Calendar, Icon::Play, Icon::More,
        Icon::Pin, Icon::Archive, Icon::Sort, Icon::Mic, Icon::User, Icon::Plug, Icon::Cpu, Icon::LockOpen,
        Icon::Shield, Icon::ListChecks, Icon::SquarePen, Icon::Bot, Icon::FolderOpen, Icon::ArrowUp, Icon::Clip, Icon::ArrowDown, Icon::Alert, Icon::Pause, Icon::Grip,
        Icon::PullRequest, Icon::Browser, Icon::Device, Icon::Computer, Icon::Code, Icon::Undo2,
        // v0.2.2: os ícones novos do vídeo.
        Icon::Gauge, Icon::Layers, Icon::Users, Icon::CircleDot, Icon::ArrowUpRight, Icon::Keyboard, Icon::Sliders,
        Icon::ChevronLeft,
    ];

    /// Todo ícone desenha alguma coisa e fica dentro do quadrado pedido (com a folga do traço).
    #[test]
    fn icones_desenham_dentro_do_quadrado() {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for (index, which) in TODOS.iter().enumerate() {
                    let rect = Rect::from_min_size(pos2(40.0 + index as f32 * 30.0, 40.0), vec2(20.0, 20.0));
                    let before = ui.painter().add(Shape::Noop);
                    icon(ui.painter(), rect, *which, Color32::WHITE);
                    let after = ui.painter().add(Shape::Noop);
                    assert!(after.0 > before.0, "{which:?} não desenhou nada");
                }
            });
        });
        // Os pontos achatados de todos os caminhos ficam na grade de 24 (o Lucide desenha entre 2 e 22).
        for which in TODOS {
            for el in lucide(which) {
                if let P(d) = el {
                    let parts = path(d, 6);
                    assert!(!parts.is_empty(), "{which:?}: caminho vazio: {d}");
                    for (points, _) in parts {
                        for p in points {
                            assert!((-0.5..=24.5).contains(&p.x) && (-0.5..=24.5).contains(&p.y), "{which:?} saiu da grade: {p:?} em {d}");
                        }
                    }
                }
            }
        }
    }

    /// Pedido do Bernardo (20/11): o anexo é um clipe de papel (o `Paperclip` do Lucide), não o desenho antigo.
    #[test]
    fn anexo_e_o_clipe_do_lucide() {
        let [P(d)] = lucide(Icon::Clip) else { panic!("o clipe é um caminho só") };
        assert!(d.starts_with("m21.44 11.05"), "o clipe tem de ser o Paperclip do Lucide");
        let parts = path(d, 8);
        assert_eq!(parts.len(), 1);
        assert!(parts[0].0.len() > 20, "as curvas do clipe foram achatadas");
    }

    /// O leitor de caminhos entende relativos, arcos e o `Z` que volta ao começo.
    #[test]
    fn leitor_de_caminho_svg() {
        let parts = path("M5 12h14", 6);
        assert_eq!(parts, vec![(vec![pos2(5.0, 12.0), pos2(19.0, 12.0)], false)]);
        let parts = path("m6 9 6 6 6-6", 6);
        assert_eq!(parts[0].0, vec![pos2(6.0, 9.0), pos2(12.0, 15.0), pos2(18.0, 9.0)]);
        // Meio círculo de raio 5 de (2,12) a (12,12): o ponto do meio passa por y = 7 (sweep 1, sentido horário).
        let parts = path("M2 12a5 5 0 0 1 10 0", 6);
        let ys: Vec<f32> = parts[0].0.iter().map(|p| p.y).collect();
        assert!(ys.iter().cloned().fold(f32::MAX, f32::min) < 7.2, "{ys:?}");
        assert_eq!(*parts[0].0.last().unwrap(), pos2(12.0, 12.0));
        let parts = path("M3 3h4v4z", 6);
        assert!(parts[0].1, "Z fecha o subcaminho");
    }

    /// Bug da captura image-10: o Claude aparecia como uma estrela laranja dentro de um quadrado branco. A marca nova é
    /// cheia e sem caixa: o centro do asterisco é tinta, os cantos do quadrado ficam transparentes.
    #[test]
    fn marca_do_claude_sem_caixa_branca() {
        let size = 64;
        let (d, view, evenodd) = Marca::Claude.data();
        let a = rasterize(d, view, evenodd, size);
        let at = |x: usize, y: usize| a[y * size + x];
        assert!(at(size / 2, size / 2) > 200, "o miolo do asterisco é cheio");
        for (x, y) in [(1, 1), (size - 2, 1), (1, size - 2), (size - 2, size - 2)] {
            assert_eq!(at(x, y), 0, "canto ({x},{y}) tem de ser transparente, sem caixa");
        }
        let cheio = a.iter().filter(|&&v| v > 128).count() as f32 / (size * size) as f32;
        assert!((0.15..0.6).contains(&cheio), "a marca ocupa uma parte do quadrado, não ele todo ({cheio})");
    }

    /// A marca da OpenAI usa par-ímpar: o hexágono do meio é vazado.
    #[test]
    fn marca_da_openai_vazada_no_meio() {
        let size = 64;
        let (d, view, evenodd) = Marca::OpenAi.data();
        let a = rasterize(d, view, evenodd, size);
        assert_eq!(a[(size / 2) * size + size / 2], 0, "o centro é vazado");
        assert!(a.iter().filter(|&&v| v > 128).count() > size * size / 6, "a marca tem corpo");
        assert_eq!(a[size + 1], 0, "sem caixa no canto");
    }
}
