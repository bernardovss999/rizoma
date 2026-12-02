//! v0.2.7: o "Quando" do editor de rotina em linguagem comum. São cinco opções (todo dia, dias úteis, toda semana,
//! a cada X horas, só uma vez) e uma frase de uma linha com o que vai acontecer. Nada aqui muda o formato salvo: as
//! opções são lidas do mesmo `Form` (`Kind`, dias, intervalo) e escrevem nele os mesmos campos de antes. O que não
//! cabe nas cinco (cron, minutos, dias soltos, manual, ao abrir) aparece como "Personalizada" e se edita em "Opções
//! avançadas".

use super::*;
use crate::automacoes::fuso;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Quando {
    TodoDia,
    DiasUteis,
    /// Toda semana num dia (0 = domingo).
    Semana(u8),
    Horas,
    UmaVez,
    /// O que as cinco não dizem (cron, minutos, dias soltos, manual, ao abrir o app).
    Outra,
}

impl Quando {
    fn grupo(self) -> u8 {
        match self {
            Quando::TodoDia => 0,
            Quando::DiasUteis => 1,
            Quando::Semana(_) => 2,
            Quando::Horas => 3,
            Quando::UmaVez => 4,
            Quando::Outra => 5,
        }
    }

    pub(super) fn mesmo_grupo(self, outro: Quando) -> bool {
        self.grupo() == outro.grupo()
    }

    /// Tem hora do dia ("às 09:00").
    pub(super) fn tem_hora(self) -> bool {
        matches!(self, Quando::TodoDia | Quando::DiasUteis | Quando::Semana(_))
    }
}

/// As opções à vista, na ordem da tela.
pub(super) const OPCOES: [(Quando, &str); 5] = [
    (Quando::TodoDia, "Todo dia"),
    (Quando::DiasUteis, "Dias úteis"),
    (Quando::Semana(1), "Toda semana"),
    (Quando::Horas, "A cada X horas"),
    (Quando::UmaVez, "Só uma vez"),
];

/// Os dias da semana do "Toda semana", de segunda a domingo: (número, rótulo curto, "toda segunda").
pub(super) const DIAS: [(u8, &str, &str); 7] = [
    (1, "Seg", "toda segunda"),
    (2, "Ter", "toda terça"),
    (3, "Qua", "toda quarta"),
    (4, "Qui", "toda quinta"),
    (5, "Sex", "toda sexta"),
    (6, "Sáb", "todo sábado"),
    (0, "Dom", "todo domingo"),
];

const HORA_PADRAO: &str = "09:00";

/// Qual das opções o formulário está dizendo agora.
pub(super) fn classificar(form: &Form) -> Quando {
    match form.kind {
        Kind::Diaria => Quando::TodoDia,
        Kind::Semanal => {
            let mut dias: Vec<u8> = form.item.weekdays.iter().copied().filter(|d| *d < 7).collect();
            dias.sort_unstable();
            dias.dedup();
            match dias.as_slice() {
                [0, 1, 2, 3, 4, 5, 6] => Quando::TodoDia,
                [1, 2, 3, 4, 5] => Quando::DiasUteis,
                [d] => Quando::Semana(*d),
                _ => Quando::Outra,
            }
        }
        Kind::Intervalo => match rascunho::intervalo_do_campo(&form.interval) {
            // Só horas inteiras: o que for em minutos é "Personalizada".
            Ok(ms) if ms % 3_600_000 == 0 => Quando::Horas,
            Ok(_) => Quando::Outra,
            // Campo vazio ou ainda sendo digitado: continua em "A cada X horas".
            Err(_) => Quando::Horas,
        },
        Kind::Data => Quando::UmaVez,
        Kind::Cron | Kind::Proprio => Quando::Outra,
    }
}

/// As horas inteiras de um campo de minutos ("120" → "2"); vazio quando não são horas cheias.
pub(super) fn horas_do_intervalo(minutos: &str) -> String {
    match rascunho::intervalo_do_campo(minutos) {
        Ok(ms) if ms % 3_600_000 == 0 => (ms / 3_600_000).to_string(),
        _ => "1".to_owned(),
    }
}

/// O campo "horas" mudou: escreve os minutos que a agenda guarda (0 quando não vale, para a validação avisar).
pub(super) fn gravar_horas(form: &mut Form) {
    form.horas.retain(|c| c.is_ascii_digit());
    form.interval = match form.horas.parse::<u32>() {
        Ok(h) if h >= 1 => (h as u64 * 60).to_string(),
        _ => "0".to_owned(),
    };
}

fn garantir_hora(form: &mut Form) {
    if rascunho::hora_do_campo(&form.time).is_none() && parse_time(&form.time).is_none() {
        form.time = HORA_PADRAO.into();
    }
}

/// Escolhe uma das opções: escreve no formulário os mesmos campos que o editor completo escreveria.
pub(super) fn escolher(form: &mut Form, quando: Quando, agora_ms: i64) {
    match quando {
        Quando::TodoDia => {
            garantir_hora(form);
            form.kind = Kind::Diaria;
            form.item.weekdays = (0..7).collect();
        }
        Quando::DiasUteis => {
            garantir_hora(form);
            form.kind = Kind::Semanal;
            form.item.weekdays = vec![1, 2, 3, 4, 5];
        }
        Quando::Semana(dia) => {
            garantir_hora(form);
            form.kind = Kind::Semanal;
            form.item.weekdays = vec![dia];
        }
        Quando::Horas => {
            form.kind = Kind::Intervalo;
            if !matches!(rascunho::intervalo_do_campo(&form.interval), Ok(ms) if ms % 3_600_000 == 0) {
                form.interval = "60".into();
            }
            form.horas = horas_do_intervalo(&form.interval);
        }
        Quando::UmaVez => {
            form.kind = Kind::Data;
            if form.date.is_empty() {
                // A próxima hora cheia (com o instante, para uma hora que se repete continuar exata).
                let sugestao = rascunho::proxima_hora_cheia(agora_ms);
                (form.date, form.time) = rascunho::campos_da_data(sugestao, &fuso::offset_at);
                form.saved_once = Some(sugestao);
            }
        }
        Quando::Outra => {}
    }
}

/// A hora do formulário como "09:00" (a que se vê na frase); `None` se não vale.
fn hora_da_frase(form: &Form) -> Option<String> {
    let (h, m) = parse_time(&form.time)?;
    Some(format!("{h:02}:{m:02}"))
}

/// O que está errado na agenda (e só nela), em português simples. `None` quando a agenda vale.
pub(super) fn problema(form: &Form, agora_ms: i64) -> Option<String> {
    // O pedido e o projeto são conferidos em outro lugar: aqui só a agenda.
    let mut teste = form.clone();
    if teste.item.prompt.trim().is_empty() {
        teste.item.prompt = "x".into();
    }
    if teste.item.thread.is_empty() && teste.item.project.is_empty() {
        teste.item.project = "x".into();
    }
    match teste.build_no_fuso(agora_ms, &fuso::offset_at) {
        Ok(_) => None,
        Err(e) => Some(match classificar(form) {
            Quando::Horas => "Diga de quantas em quantas horas (um número, como 2).".to_owned(),
            Quando::TodoDia | Quando::DiasUteis | Quando::Semana(_) => "Escolha um horário no formato 09:00.".to_owned(),
            Quando::UmaVez if e.contains("passaram") => "Essa data e hora já passaram. Escolha um horário no futuro.".to_owned(),
            Quando::UmaVez => "Escolha a data (dd/mm/aaaa) e a hora (09:00).".to_owned(),
            Quando::Outra => e,
        }),
    }
}

/// A frase de uma linha com o que vai acontecer ("Roda todo dia às 08:00").
pub(super) fn frase(form: &Form, zona: &str) -> String {
    let hora = hora_da_frase(form).unwrap_or_default();
    match classificar(form) {
        Quando::TodoDia => format!("Roda todo dia às {hora} ({zona})."),
        Quando::DiasUteis => format!("Roda de segunda a sexta, às {hora} ({zona})."),
        Quando::Semana(d) => {
            let nome = DIAS.iter().find(|(n, _, _)| *n == d).map(|(_, _, n)| *n).unwrap_or("toda semana");
            format!("Roda {nome}, às {hora} ({zona}).")
        }
        Quando::Horas => match form.horas.parse::<u32>() {
            Ok(1) => "Roda a cada hora.".to_owned(),
            Ok(h) if h > 1 => format!("Roda a cada {h} horas."),
            _ => "Roda de tantas em tantas horas.".to_owned(),
        },
        Quando::UmaVez => format!("Roda uma vez, em {} às {} ({zona}).", form.date.trim(), form.time.trim()),
        Quando::Outra => match form.kind {
            Kind::Proprio => if form.item.on_open { "Roda ao abrir o Rizoma.".to_owned() } else { "Só roda quando você pedir.".to_owned() },
            _ => {
                let mut teste = form.clone();
                teste.item.prompt = "x".into();
                match teste.build_no_fuso(0, &fuso::offset_at) {
                    Ok(a) => format!("Roda: {}.", crate::automacoes::rotulos::agenda(&a, "24-hour", None).to_lowercase()),
                    Err(_) => "Agenda personalizada: ajuste em Opções avançadas.".to_owned(),
                }
            }
        },
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nova() -> Form {
        Form::nova("p".into())
    }

    #[test]
    fn a_rotina_nova_comeca_em_dias_uteis_as_nove() {
        let f = nova();
        assert_eq!(classificar(&f), Quando::DiasUteis);
        assert_eq!(frase(&f, "UTC-3"), "Roda de segunda a sexta, às 09:00 (UTC-3).");
        assert!(!f.avancado, "as opções avançadas começam recolhidas");
    }

    #[test]
    fn cada_opcao_escreve_os_campos_de_sempre() {
        let mut f = nova();
        escolher(&mut f, Quando::TodoDia, 0);
        assert_eq!((f.kind, f.item.weekdays.len()), (Kind::Diaria, 7));
        escolher(&mut f, Quando::Semana(3), 0);
        assert_eq!((f.kind, f.item.weekdays.clone()), (Kind::Semanal, vec![3]));
        assert_eq!(frase(&f, "UTC-3"), "Roda toda quarta, às 09:00 (UTC-3).");
        escolher(&mut f, Quando::Horas, 0);
        assert_eq!((f.kind, f.interval.as_str(), f.horas.as_str()), (Kind::Intervalo, "60", "1"));
        assert_eq!(frase(&f, ""), "Roda a cada hora.");
        f.horas = "3".into();
        gravar_horas(&mut f);
        assert_eq!(f.interval, "180");
        assert_eq!(frase(&f, ""), "Roda a cada 3 horas.");
        let agora = 1_800_000_000_000;
        escolher(&mut f, Quando::UmaVez, agora);
        assert_eq!(f.kind, Kind::Data);
        assert!(!f.date.is_empty() && f.saved_once.is_some());
    }

    #[test]
    fn o_que_nao_cabe_nas_cinco_e_personalizada() {
        let mut f = nova();
        f.kind = Kind::Cron;
        f.cron = "0 9 * * 1,3".into();
        assert_eq!(classificar(&f), Quando::Outra);
        let mut f = nova();
        f.kind = Kind::Intervalo;
        f.interval = "15".into();
        assert_eq!(classificar(&f), Quando::Outra);
        f.interval = "90".into();
        assert_eq!(classificar(&f), Quando::Outra, "só horas inteiras");
        f.interval = "120".into();
        assert_eq!(classificar(&f), Quando::Horas);
        let mut f = nova();
        f.item.weekdays = vec![1, 3];
        assert_eq!(classificar(&f), Quando::Outra);
    }

    #[test]
    fn horas_invalidas_e_hora_invalida_avisam_em_portugues_simples() {
        let mut f = nova();
        f.time = "abc".into();
        assert_eq!(problema(&f, 0).as_deref(), Some("Escolha um horário no formato 09:00."));
        f.time = "7h30".into();
        assert_eq!(problema(&f, 0), None);
        escolher(&mut f, Quando::Horas, 0);
        f.horas = "".into();
        gravar_horas(&mut f);
        assert!(problema(&f, 0).unwrap().contains("quantas em quantas horas"));
    }
}
