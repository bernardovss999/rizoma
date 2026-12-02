//! Rotinas › filtros, gatilho e cron (frase humana), calendário do mês e os sinais de estado de execução.

use super::*;

/// Largura da lista (`md:w-72`, um pouco mais por causa da fonte de 14 px).
pub(super) const LISTA: f32 = 304.0;
/// Largura da coluna de rótulos do cartão da rotina ("Gatilho"), 130 px de vídeo.
pub(super) const ROTULO: f32 = 88.0;

/// Qual parte da lista aparece.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::desktop) enum Filtro {
    Ativas,
    Pausadas,
    Todas,
}

pub(super) const FILTROS: [(Filtro, &str); 3] = [(Filtro::Ativas, "Ativas"), (Filtro::Pausadas, "Pausadas"), (Filtro::Todas, "Todas")];

/// As opções do segmentado Gatilho. O vídeo mostra Manual / Ao abrir o app / Cron; "Horário" junta o que o app faz a
/// mais (todo dia, a cada intervalo, uma vez) e abre o editor.
pub(super) const GATILHOS: [&str; 4] = ["Manual", "Ao abrir o app", "Horário", "Cron"];
/// O cron que entra quando se escolhe Cron sem ter um horário para converter.
pub(super) const CRON_PADRAO: &str = "0 9 * * 1-5";

/// As rotinas que o filtro mostra, na ordem da lista: as que rodam primeiro, depois a próxima a vencer, depois o nome.
pub(in crate::desktop) fn filtrar(rotinas: &[Rotina], filtro: Filtro, rodando: &[String], proxima: &dyn Fn(&str) -> Option<i64>) -> Vec<Rotina> {
    let mut lista: Vec<Rotina> = rotinas
        .iter()
        .filter(|r| match filtro {
            Filtro::Ativas => r.ativa,
            Filtro::Pausadas => !r.ativa,
            Filtro::Todas => true,
        })
        .cloned()
        .collect();
    lista.sort_by(|a, b| {
        let ra = rodando.contains(&a.id);
        let rb = rodando.contains(&b.id);
        rb.cmp(&ra)
            .then_with(|| match (proxima(&a.id), proxima(&b.id)) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
            .then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase()))
    });
    lista
}

/// O filtro que abre: Ativas quando há alguma; senão Todas (para a lista nunca abrir vazia com rotina pausada).
pub(in crate::desktop) fn filtro_inicial(rotinas: &[Rotina]) -> Filtro {
    if rotinas.iter().any(|r| r.ativa) { Filtro::Ativas } else { Filtro::Todas }
}

/// Qual opção do segmentado Gatilho vale para um gatilho.
pub(in crate::desktop) fn tipo_do_gatilho(g: &Gatilho) -> usize {
    match g {
        Gatilho::Manual => 0,
        Gatilho::AoAbrirApp => 1,
        Gatilho::Intervalo { .. } | Gatilho::Diario { .. } | Gatilho::Unica { .. } => 2,
        Gatilho::Cron { .. } => 3,
    }
}

/// O gatilho novo quando se escolhe a opção `tipo` partindo de `atual`. Um horário diário vira o cron equivalente (e
/// volta); sem nada para converter, Horário é "dias úteis às 9h" e Cron é `0 9 * * 1-5`.
pub(in crate::desktop) fn gatilho_para(tipo: usize, atual: &Gatilho) -> Gatilho {
    match tipo {
        0 => Gatilho::Manual,
        1 => Gatilho::AoAbrirApp,
        2 => match atual {
            Gatilho::Intervalo { .. } | Gatilho::Diario { .. } | Gatilho::Unica { .. } => atual.clone(),
            Gatilho::Cron { expressao } => diario_do_cron(expressao).unwrap_or(Gatilho::Diario { hora: 9, minuto: 0, dias: std::array::from_fn(|d| (1..=5).contains(&d)) }),
            _ => Gatilho::Diario { hora: 9, minuto: 0, dias: std::array::from_fn(|d| (1..=5).contains(&d)) },
        },
        _ => match atual {
            Gatilho::Cron { .. } => atual.clone(),
            Gatilho::Diario { hora, minuto, dias } => Gatilho::Cron { expressao: cron_do_diario(*hora, *minuto, dias) },
            _ => Gatilho::Cron { expressao: CRON_PADRAO.into() },
        },
    }
}

/// `0 9 * * 1-5` a partir de "dias úteis às 09:00".
pub(super) fn cron_do_diario(hora: u8, minuto: u8, dias: &[bool; 7]) -> String {
    let marcados: Vec<usize> = (0..7).filter(|d| dias[*d]).collect();
    let campo = match marcados.as_slice() {
        m if m.len() == 7 || m.is_empty() => "*".to_owned(),
        [1, 2, 3, 4, 5] => "1-5".to_owned(),
        m => m.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(","),
    };
    format!("{minuto} {hora} * * {campo}")
}

/// O horário diário de um cron simples (`m h * * dias`), para voltar de Cron para Horário sem perder a hora.
pub(super) fn diario_do_cron(expressao: &str) -> Option<Gatilho> {
    let (minuto, hora, dias) = campos_simples(expressao)?;
    Some(Gatilho::Diario { hora, minuto, dias })
}

/// `m h * * dias` com minuto e hora fixos: (minuto, hora, dias de domingo a sábado).
pub(super) fn campos_simples(expressao: &str) -> Option<(u8, u8, [bool; 7])> {
    let campos: Vec<&str> = expressao.split_whitespace().collect();
    let [m, h, "*", "*", dias] = campos.as_slice() else { return None };
    let minuto: u8 = m.parse().ok().filter(|m| *m < 60)?;
    let hora: u8 = h.parse().ok().filter(|h| *h < 24)?;
    let mut marcados = [false; 7];
    if *dias == "*" {
        marcados = [true; 7];
    } else {
        for parte in dias.split(',') {
            match parte.split_once('-') {
                Some((a, b)) => {
                    let (a, b): (usize, usize) = (a.parse().ok()?, b.parse().ok()?);
                    if a > b || b > 7 {
                        return None;
                    }
                    for d in a..=b {
                        marcados[d % 7] = true;
                    }
                }
                None => marcados[parte.parse::<usize>().ok().filter(|d| *d <= 7)? % 7] = true,
            }
        }
    }
    Some((minuto, hora, marcados))
}

/// "9h", "9h30".
pub(super) fn hora_curta(hora: u8, minuto: u8) -> String {
    if minuto == 0 { format!("{hora}h") } else { format!("{hora}h{minuto:02}") }
}

/// A frase humana de um cron, como no vídeo ("Dias úteis às 9h"). `None` quando a expressão não é das simples (a tela
/// mostra a forma canônica) ou é inválida.
pub(in crate::desktop) fn frase_do_cron(expressao: &str) -> Option<String> {
    rotinas::cron::Cron::parse(expressao).ok()?;
    if let Some((minuto, hora, dias)) = campos_simples(expressao) {
        let as_ = format!("às {}", hora_curta(hora, minuto));
        const NOMES: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];
        let marcados: Vec<usize> = (0..7).filter(|d| dias[*d]).collect();
        return Some(match marcados.as_slice() {
            m if m.len() == 7 => format!("Todo dia {as_}"),
            [1, 2, 3, 4, 5] => format!("Dias úteis {as_}"),
            [0, 6] => format!("Fins de semana {as_}"),
            [d] => format!("{} {as_}", if *d == 0 || *d == 6 { format!("Todo {}", NOMES[*d]) } else { format!("Toda {}", NOMES[*d]) }),
            m => {
                let nomes: Vec<&str> = m.iter().map(|d| NOMES[*d]).collect();
                let (ultimo, antes) = nomes.split_last()?;
                let lista = format!("{} e {ultimo}", antes.join(", "));
                let mut c = lista.chars();
                let primeira: String = c.next().into_iter().flat_map(char::to_uppercase).collect();
                format!("{primeira}{} {as_}", c.as_str())
            }
        });
    }
    let campos: Vec<&str> = expressao.split_whitespace().collect();
    match campos.as_slice() {
        [m, "*", "*", "*", "*"] if m.starts_with("*/") => Some(format!("A cada {} min", &m[2..])),
        ["*", "*", "*", "*", "*"] => Some("A cada minuto".into()),
        [m, h, "*", "*", "*"] if h.starts_with("*/") && m.parse::<u8>().is_ok() => Some(format!("A cada {} h", &h[2..])),
        [m, "*", "*", "*", "*"] if m.parse::<u8>().is_ok() => Some(format!("Toda hora, no minuto {m}")),
        _ => None,
    }
}

/// "amanhã, 09:00" a partir do "amanhã 09:00" da agenda (a vírgula do vídeo antes da hora).
pub(in crate::desktop) fn com_virgula(quando: &str) -> String {
    match quando.rsplit_once(' ') {
        Some((dia, hora)) if hora.len() == 5 && hora.as_bytes()[2] == b':' => format!("{dia}, {hora}"),
        _ => quando.to_owned(),
    }
}

/// O começo da instrução numa linha só, para o subtítulo do cartão ("cargo test"): a primeira frase, cortada numa
/// palavra inteira se passar de 40 letras.
pub(in crate::desktop) fn resumo_da_instrucao(texto: &str) -> String {
    let linha = texto.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let frase = linha.split_once(". ").map_or(linha, |(a, _)| a).trim_end_matches('.');
    if frase.chars().count() <= 40 {
        return frase.to_owned();
    }
    let mut curto = String::new();
    for palavra in frase.split_whitespace() {
        if curto.chars().count() + palavra.chars().count() + 1 > 40 {
            break;
        }
        if !curto.is_empty() {
            curto.push(' ');
        }
        curto.push_str(palavra);
    }
    curto.trim_end_matches([',', ';', ':']).to_owned() + "…"
}

/// O mês do calendário: quantas casas vazias antes do dia 1 (domingo = 0) e quantos dias.
pub(in crate::desktop) fn grade_do_mes(ano: i64, mes: u32) -> (usize, u32) {
    let primeiro = rotinas::calendario::days_from_civil(ano, mes, 1);
    let (a2, m2) = if mes == 12 { (ano + 1, 1) } else { (ano, mes + 1) };
    let dias = (rotinas::calendario::days_from_civil(a2, m2, 1) - primeiro) as u32;
    // 1º de janeiro de 1970 foi uma quinta-feira.
    ((primeiro + 4).rem_euclid(7) as usize, dias)
}

/// As execuções de um mês por dia local, na ordem em que começaram.
pub(in crate::desktop) fn execucoes_do_mes<'a>(execucoes: &'a [Execucao], ano: i64, mes: u32, fuso: &dyn Fn(i64) -> i64) -> BTreeMap<u32, Vec<&'a Execucao>> {
    let mut dias: BTreeMap<u32, Vec<&Execucao>> = BTreeMap::new();
    for e in execucoes {
        let (a, m, d, ..) = rotinas::calendario::civil(e.inicio_ms + fuso(e.inicio_ms) * 1000);
        if a == ano && m == mes {
            dias.entry(d).or_default().push(e);
        }
    }
    for lista in dias.values_mut() {
        lista.sort_by_key(|e| e.inicio_ms);
    }
    dias
}

/// "janeiro" … "dezembro".
pub(super) fn nome_do_mes(mes: u32) -> &'static str {
    ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"][(mes.clamp(1, 12) - 1) as usize]
}

/// "há 3 min", "há 2 h", "ontem", ou a data.
pub(super) fn quando_foi(ms: i64, agora: i64) -> String {
    let s = ((agora - ms) / 1000).max(0);
    match s {
        0..=59 => "agora".into(),
        60..=3599 => format!("há {} min", s / 60),
        3600..=86_399 => format!("há {} h", s / 3600),
        86_400..=172_799 => "ontem".into(),
        _ => format!("há {} dias", s / 86_400),
    }
}

/// "2 min 10 s", "1 h 5 min".
pub(super) fn duracao(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min {} s", s / 60, s % 60)
    } else {
        format!("{} h {} min", s / 3600, s % 3600 / 60)
    }
}

/// O sinal de um estado de execução, pela forma (o vídeo é só preto e branco): concluída = ponto branco, rodando ou na
/// fila = giro, falhou/perdida = anel com ✕, cancelada = anel vazio.
pub(super) fn sinal_do_estado(pintor: &egui::Painter, centro: egui::Pos2, raio: f32, e: EstadoExecucao) {
    let v = c_visual();
    match e {
        EstadoExecucao::Concluida => {
            pintor.circle_filled(centro, raio, v.texto);
        }
        EstadoExecucao::Rodando | EstadoExecucao::NaFila => visual::giro(pintor, centro, raio + 0.5, v.texto),
        EstadoExecucao::Falhou | EstadoExecucao::Perdida => {
            pintor.circle_stroke(centro, raio, Stroke::new(1.3_f32, v.texto_2));
            let d = raio * 0.45;
            let s = Stroke::new(1.2_f32, v.texto_2);
            pintor.line_segment([centro + vec2(-d, -d), centro + vec2(d, d)], s);
            pintor.line_segment([centro + vec2(-d, d), centro + vec2(d, -d)], s);
        }
        EstadoExecucao::Cancelada => {
            pintor.circle_stroke(centro, raio, Stroke::new(1.3_f32, v.texto_3));
        }
    }
}

pub(super) fn chave_escolhida() -> egui::Id {
    egui::Id::new("rotina-escolhida")
}
pub(super) fn chave_filtro() -> egui::Id {
    egui::Id::new("rotinas-filtro")
}
