//! Edição das esteiras: rotinas dos bots e ligações bot→bot.
//!
//! A API local do OpenBot não altera rotinas, e o Rizoma nunca grava no `openbot.db`. Quem altera são as
//! ferramentas oficiais dos próprios bots (`openbot.update_routine`, `openbot.connect_routine_agents`,
//! `openbot.disconnect_routine_agents`). Por isso cada edição feita na tela vira um pedido exato, com os ids e
//! os valores novos, enviado ao bot coordenador pela API local; o Rizoma acompanha a entrega até a resposta e a
//! tela se atualiza sozinha quando o banco muda.

use crate::fontes::{Routine, describe_schedule};
use serde_json::{Value, json};

/// Os tipos de agenda que o formulário edita. Uma agenda “avançada” ou personalizada é mantida como está.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    Interval,
    Once,
    Keep,
}

pub const KINDS: [(Kind, &str); 7] = [
    (Kind::Daily, "Todo dia"),
    (Kind::Weekdays, "Dias úteis"),
    (Kind::Weekly, "Toda semana"),
    (Kind::Monthly, "Todo mês"),
    (Kind::Interval, "A cada N horas"),
    (Kind::Once, "Uma vez"),
    (Kind::Keep, "Manter a agenda atual"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleForm {
    pub kind: Kind,
    pub time: String,
    /// 0 domingo … 6 sábado.
    pub weekday: u8,
    pub day: u8,
    pub hours: u32,
    /// `aaaa-mm-dd`.
    pub date: String,
}

impl ScheduleForm {
    /// Preenche o formulário com a agenda salva. O que ele não sabe editar fica em `Keep`.
    pub fn from_value(value: &Value) -> Self {
        let time = value["time"].as_str().unwrap_or("09:00").to_owned();
        let mut form = Self {
            kind: Kind::Keep,
            time,
            weekday: 1,
            day: 1,
            hours: 4,
            date: String::new(),
        };
        match value["kind"].as_str() {
            Some("daily") => form.kind = Kind::Daily,
            Some("weekdays") => form.kind = Kind::Weekdays,
            Some("weekly") => {
                form.kind = Kind::Weekly;
                form.weekday = value["weekday"].as_u64().unwrap_or(1).min(6) as u8;
            }
            Some("monthly") => {
                form.kind = Kind::Monthly;
                form.day = value["day"].as_u64().unwrap_or(1).clamp(1, 31) as u8;
            }
            Some("interval") if value["unit"].as_str() == Some("hours") => {
                form.kind = Kind::Interval;
                form.hours = value["amount"].as_u64().unwrap_or(4).max(1) as u32;
            }
            Some("once") => {
                form.kind = Kind::Once;
                form.date = value["date"].as_str().unwrap_or_default().to_owned();
            }
            _ => {
                if let Some(at) = value["time"]["time"].as_str() {
                    form.time = at.to_owned();
                }
            }
        }
        form
    }

    /// A agenda no formato das ferramentas do OpenBot, ou o motivo de não ser válida.
    /// `None` com `Ok` quer dizer “manter a agenda atual”.
    pub fn to_value(&self, anchor: &str) -> Result<Option<Value>, String> {
        let time = || -> Result<String, String> {
            let ok = self.time.len() == 5
                && self.time.as_bytes()[2] == b':'
                && self.time[..2].parse::<u8>().is_ok_and(|h| h < 24)
                && self.time[3..].parse::<u8>().is_ok_and(|m| m < 60);
            if ok { Ok(self.time.clone()) } else { Err("Escreva a hora como HH:MM, por exemplo 09:30.".into()) }
        };
        Ok(Some(match self.kind {
            Kind::Keep => return Ok(None),
            Kind::Daily => json!({"kind": "daily", "time": time()?}),
            Kind::Weekdays => json!({"kind": "weekdays", "time": time()?}),
            Kind::Weekly => json!({"kind": "weekly", "weekday": self.weekday.min(6), "time": time()?}),
            Kind::Monthly => {
                if !(1..=31).contains(&self.day) {
                    return Err("O dia do mês vai de 1 a 31.".into());
                }
                json!({"kind": "monthly", "day": self.day, "time": time()?})
            }
            Kind::Interval => {
                if self.hours == 0 {
                    return Err("O intervalo precisa ser de pelo menos 1 hora.".into());
                }
                json!({"kind": "interval", "amount": self.hours, "unit": "hours", "anchorAt": anchor})
            }
            Kind::Once => {
                let parts: Vec<&str> = self.date.split('-').collect();
                let ok = parts.len() == 3
                    && parts[0].len() == 4
                    && parts.iter().all(|p| p.parse::<u32>().is_ok());
                if !ok {
                    return Err("Escreva a data como AAAA-MM-DD, por exemplo 2026-11-25.".into());
                }
                json!({"kind": "once", "date": self.date, "time": time()?})
            }
        }))
    }
}

/// Uma alteração de rotina pedida na tela. Campos `None` ficam como estão.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoutineEdit {
    pub agent_id: String,
    pub agent_name: String,
    pub routine_id: String,
    pub routine_name: String,
    pub name: Option<String>,
    pub schedule: Option<Value>,
    pub active: Option<bool>,
    pub instruction: Option<String>,
}

impl RoutineEdit {
    pub fn is_empty(&self) -> bool {
        self.name.is_none() && self.schedule.is_none() && self.active.is_none() && self.instruction.is_none()
    }

    /// Compara com a rotina salva e guarda só o que mudou.
    pub fn from_form(
        routine: &Routine,
        agent_name: &str,
        name: &str,
        schedule: Option<Value>,
        active: bool,
        instruction: &str,
    ) -> Self {
        let name = name.trim();
        let instruction = instruction.trim();
        Self {
            agent_id: routine.agent_id.clone(),
            agent_name: agent_name.to_owned(),
            routine_id: routine.id.clone(),
            routine_name: routine.name.clone(),
            name: (!name.is_empty() && name != routine.name).then(|| name.to_owned()),
            schedule: schedule.filter(|s| *s != routine.schedule),
            active: (active != routine.active).then_some(active),
            instruction: (!instruction.is_empty() && instruction != routine.instruction.trim())
                .then(|| instruction.to_owned()),
        }
    }

    /// O resumo legível do que muda, para a prévia antes de enviar.
    pub fn summary(&self, routine: &Routine) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(name) = &self.name {
            lines.push(format!("Nome: “{}” → “{name}”", routine.name));
        }
        if let Some(schedule) = &self.schedule {
            lines.push(format!(
                "Agenda: {} → {}",
                describe_schedule(&routine.schedule),
                describe_schedule(schedule)
            ));
        }
        if let Some(active) = self.active {
            lines.push(if active { "Retomar a rotina".into() } else { "Pausar a rotina".into() });
        }
        if self.instruction.is_some() {
            lines.push("Instrução nova (texto completo abaixo)".into());
        }
        lines
    }

    /// O pedido exato ao bot coordenador. Leva os ids e só os campos que mudam.
    pub fn request(&self) -> String {
        let mut args = serde_json::Map::new();
        args.insert("agentId".into(), json!(self.agent_id));
        args.insert("routineId".into(), json!(self.routine_id));
        if let Some(name) = &self.name {
            args.insert("name".into(), json!(name));
        }
        if let Some(schedule) = &self.schedule {
            args.insert("schedule".into(), schedule.clone());
        }
        if let Some(active) = self.active {
            args.insert("active".into(), json!(active));
        }
        if let Some(instruction) = &self.instruction {
            args.insert("instruction".into(), json!(instruction));
        }
        format!(
            "Pedido do Rizoma Desktop, feito pelo Bernardo na tela Automações. Altere a rotina “{}” do bot {} \
             chamando openbot.update_routine exatamente com os argumentos abaixo, sem mudar mais nada e sem outra ação. \
             Depois responda em uma linha com o nome, a agenda e se a rotina está ativa, como ficaram salvos, ou com o erro.\n\n\
             ```json\n{}\n```",
            self.routine_name,
            self.agent_name,
            serde_json::to_string_pretty(&Value::Object(args)).unwrap_or_default()
        )
    }
}

/// Pedido para ligar a resposta de um bot numa rotina a outro bot.
pub fn link_request(routine: &Routine, from: (&str, &str), to: (&str, &str), instruction: &str) -> String {
    let mut args = json!({"routineId": routine.id, "fromAgentId": from.0, "toAgentId": to.0});
    if !instruction.trim().is_empty() {
        args["instruction"] = json!(instruction.trim());
    }
    format!(
        "Pedido do Rizoma Desktop, feito pelo Bernardo na tela Automações. Na rotina “{}”, faça a resposta de {} seguir para {}. \
         Leia antes o fluxo com openbot.list_routine_flows (agentId {}) e mantenha as ligações que já existem. \
         Chame openbot.connect_routine_agents exatamente com os argumentos abaixo, sem outra ação, e responda em uma linha com o fluxo como ficou, ou com o erro.\n\n\
         ```json\n{}\n```",
        routine.name,
        from.1,
        to.1,
        routine.agent_id,
        serde_json::to_string_pretty(&args).unwrap_or_default()
    )
}

/// Pedido para desfazer uma ligação de uma rotina.
pub fn unlink_request(routine_name: &str, link_id: &str, from: &str, to: &str) -> String {
    format!(
        "Pedido do Rizoma Desktop, feito pelo Bernardo na tela Automações. Na rotina “{routine_name}”, desfaça a ligação \
         de {from} para {to} chamando openbot.disconnect_routine_agents com linkId \"{link_id}\", sem outra ação, \
         e responda em uma linha com o fluxo como ficou, ou com o erro."
    )
}

/// Pedido para criar uma rotina nova num bot.
pub fn create_request(agent: (&str, &str), name: &str, schedule: &Value, instruction: &str) -> String {
    let args = json!({"agentId": agent.0, "name": name.trim(), "instruction": instruction.trim(), "schedule": schedule,
        "timezone": "America/Sao_Paulo"});
    format!(
        "Pedido do Rizoma Desktop, feito pelo Bernardo na tela Automações. Crie uma rotina nova para o bot {} \
         chamando openbot.create_routine exatamente com os argumentos abaixo, sem outra ação. Antes, confira com openbot.list_routines \
         que o bot não tem rotina com este nome; se tiver, não crie e avise. Responda em uma linha com o nome, a agenda e a próxima execução, ou com o erro.\n\n\
         ```json\n{}\n```",
        agent.1,
        serde_json::to_string_pretty(&args).unwrap_or_default()
    )
}

/// Um bot no mapa de esteiras: a faixa vertical que ele ocupa e quanto enviou e recebeu.
#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub id: String,
    pub y0: f32,
    pub y1: f32,
    pub sent: u32,
    pub received: u32,
}

/// Uma fita do mapa: do trecho `left` da faixa de quem envia ao trecho `right` da faixa de quem recebe.
#[derive(Clone, Debug, PartialEq)]
pub struct Ribbon {
    pub from: usize,
    pub to: usize,
    pub count: u32,
    pub left: (f32, f32),
    pub right: (f32, f32),
}

/// O mapa de esteiras organizado em duas colunas, como um diagrama de fluxo: à esquerda quem entrega, à
/// direita quem recebe, os mesmos bots na mesma ordem (o que mais movimenta em cima). Cada bot ocupa uma faixa
/// de altura proporcional ao movimento, e as fitas de cada bot ficam empilhadas dentro da faixa dele, na ordem
/// do destino, sem se sobrepor. Substitui o círculo de setas cruzadas da v0.0.4.
pub fn flow_map(chains: &[(String, String, u32)], top: f32, height: f32, gap: f32, min_lane: f32) -> (Vec<Lane>, Vec<Ribbon>) {
    let mut ids: Vec<String> = Vec::new();
    for (from, to, _) in chains {
        for id in [from, to] {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
    }
    let volume = |id: &str| -> (u32, u32) {
        chains.iter().fold((0, 0), |(s, r), (from, to, n)| {
            (s + if from == id { *n } else { 0 }, r + if to == id { *n } else { 0 })
        })
    };
    ids.sort_by(|a, b| {
        let (va, vb) = (volume(a), volume(b));
        (vb.0 + vb.1).cmp(&(va.0 + va.1)).then_with(|| a.cmp(b))
    });
    let n = ids.len();
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    let weights: Vec<f32> = ids
        .iter()
        .map(|id| {
            let v = volume(id);
            v.0.max(v.1) as f32
        })
        .collect();
    let total: f32 = weights.iter().sum::<f32>().max(1.0);
    let spare = (height - gap * (n as f32 - 1.0) - min_lane * n as f32).max(0.0);
    let mut lanes = Vec::new();
    let mut y = top;
    for (id, weight) in ids.iter().zip(&weights) {
        let h = min_lane + spare * weight / total;
        let (sent, received) = volume(id);
        lanes.push(Lane { id: id.clone(), y0: y, y1: y + h, sent, received });
        y += h + gap;
    }
    let index = |id: &str| ids.iter().position(|x| x == id).unwrap_or(0);
    let mut ribbons: Vec<Ribbon> = chains
        .iter()
        .filter(|(_, _, count)| *count > 0)
        .map(|(from, to, count)| Ribbon { from: index(from), to: index(to), count: *count, left: (0.0, 0.0), right: (0.0, 0.0) })
        .collect();
    // Dentro da faixa de quem envia, as fitas seguem a ordem do destino; na de quem recebe, a ordem da origem.
    let mut order: Vec<usize> = (0..ribbons.len()).collect();
    order.sort_by_key(|&i| (ribbons[i].from, ribbons[i].to));
    let mut used = vec![0.0_f32; n];
    for &i in &order {
        let lane = &lanes[ribbons[i].from];
        let h = (lane.y1 - lane.y0) * ribbons[i].count as f32 / lane.sent.max(1) as f32;
        let start = lane.y0 + used[ribbons[i].from];
        ribbons[i].left = (start, start + h);
        used[ribbons[i].from] += h;
    }
    order.sort_by_key(|&i| (ribbons[i].to, ribbons[i].from));
    let mut used = vec![0.0_f32; n];
    for &i in &order {
        let lane = &lanes[ribbons[i].to];
        let h = (lane.y1 - lane.y0) * ribbons[i].count as f32 / lane.received.max(1) as f32;
        let start = lane.y0 + used[ribbons[i].to];
        ribbons[i].right = (start, start + h);
        used[ribbons[i].to] += h;
    }
    (lanes, ribbons)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn routine() -> Routine {
        Routine {
            id: "r1".into(),
            agent_id: "agent-seo".into(),
            name: "Fechamento semanal SEO".into(),
            active: true,
            schedule: json!({"kind": "weekly", "weekday": 5, "time": "17:00"}),
            instruction: "Feche a semana.".into(),
            ..Default::default()
        }
    }

    #[test]
    fn formulario_le_e_escreve_cada_tipo_de_agenda() {
        for value in [
            json!({"kind": "daily", "time": "10:00"}),
            json!({"kind": "weekdays", "time": "09:00"}),
            json!({"kind": "weekly", "weekday": 5, "time": "17:00"}),
            json!({"kind": "monthly", "day": 27, "time": "16:00"}),
            json!({"kind": "once", "date": "2026-11-25", "time": "08:30"}),
        ] {
            let form = ScheduleForm::from_value(&value);
            assert_eq!(form.to_value("x").unwrap(), Some(value.clone()), "ida e volta de {value}");
        }
        let interval = ScheduleForm::from_value(&json!({"kind": "interval", "amount": 4, "unit": "hours", "anchorAt": "a"}));
        assert_eq!(interval.kind, Kind::Interval);
        assert_eq!(interval.to_value("2026-11-18T09:00:00-03:00").unwrap().unwrap()["amount"], 4);
        let advanced = ScheduleForm::from_value(&json!({"kind": "advanced", "time": {"kind": "at-time", "time": "12:00"}}));
        assert_eq!(advanced.kind, Kind::Keep, "agenda avançada fica como está");
        assert_eq!(advanced.time, "12:00");
        assert_eq!(advanced.to_value("x").unwrap(), None);
    }

    #[test]
    fn formulario_recusa_hora_dia_e_data_invalidos() {
        let mut form = ScheduleForm::from_value(&json!({"kind": "daily", "time": "9h"}));
        assert!(form.to_value("x").is_err());
        form.time = "24:00".into();
        assert!(form.to_value("x").is_err());
        form.time = "23:59".into();
        assert!(form.to_value("x").is_ok());
        form.kind = Kind::Monthly;
        form.day = 0;
        assert!(form.to_value("x").is_err());
        form.kind = Kind::Once;
        form.date = "25/11/2026".into();
        assert!(form.to_value("x").is_err());
        form.kind = Kind::Interval;
        form.hours = 0;
        assert!(form.to_value("x").is_err());
    }

    #[test]
    fn edicao_guarda_so_o_que_mudou() {
        let r = routine();
        let same = RoutineEdit::from_form(&r, "Sett SEO", "Fechamento semanal SEO", Some(r.schedule.clone()), true, "Feche a semana.");
        assert!(same.is_empty(), "nada mudou");
        let edit = RoutineEdit::from_form(
            &r,
            "Sett SEO",
            "Fechamento semanal SEO",
            Some(json!({"kind": "weekly", "weekday": 5, "time": "18:00"})),
            false,
            "  Feche a semana.  ",
        );
        assert_eq!((edit.name.is_none(), edit.instruction.is_none()), (true, true));
        assert_eq!(edit.active, Some(false));
        let summary = edit.summary(&r);
        assert_eq!(summary, vec!["Agenda: Toda sexta às 17:00 → Toda sexta às 18:00", "Pausar a rotina"]);
    }

    #[test]
    fn pedido_ao_coordenador_leva_ids_e_so_os_campos_novos() {
        let r = routine();
        let edit = RoutineEdit::from_form(&r, "Sett SEO", "Fechamento SEO", None, true, "Feche a semana \"agora\".");
        let text = edit.request();
        assert!(text.contains("openbot.update_routine"));
        let start = text.find("```json\n").unwrap() + 8;
        let end = text.rfind("\n```").unwrap();
        let args: Value = serde_json::from_str(&text[start..end]).unwrap();
        assert_eq!(args["agentId"], "agent-seo");
        assert_eq!(args["routineId"], "r1");
        assert_eq!(args["name"], "Fechamento SEO");
        assert_eq!(args["instruction"], "Feche a semana \"agora\".");
        assert!(args.get("schedule").is_none() && args.get("active").is_none(), "o que não mudou não vai");
    }

    #[test]
    fn pedidos_de_ligar_e_desligar_bots() {
        let r = routine();
        let text = link_request(&r, ("agent-seo", "Sett SEO"), ("agent-texto", "Sett TEXTO"), " Revise o texto ");
        assert!(text.contains("openbot.connect_routine_agents") && text.contains("list_routine_flows"));
        let start = text.find("```json\n").unwrap() + 8;
        let args: Value = serde_json::from_str(&text[start..text.rfind("\n```").unwrap()]).unwrap();
        assert_eq!(args, json!({"routineId": "r1", "fromAgentId": "agent-seo", "toAgentId": "agent-texto", "instruction": "Revise o texto"}));
        let off = unlink_request("Fechamento", "link-9", "Sett SEO", "Sett TEXTO");
        assert!(off.contains("disconnect_routine_agents") && off.contains("\"link-9\""));
    }
    #[test]
    fn pedido_de_rotina_nova_leva_bot_agenda_e_instrucao() {
        let text = create_request(("agent-seo", "Sett SEO"), " Resumo diário ", &json!({"kind": "daily", "time": "08:00"}), "Resuma o dia.");
        assert!(text.contains("openbot.create_routine") && text.contains("list_routines"));
        let start = text.find("```json\n").unwrap() + 8;
        let args: Value = serde_json::from_str(&text[start..text.rfind("\n```").unwrap()]).unwrap();
        assert_eq!(args["agentId"], "agent-seo");
        assert_eq!(args["name"], "Resumo diário");
        assert_eq!(args["schedule"]["time"], "08:00");
    }

    /// Bug da v0.0.4: o mapa de esteiras era um círculo de setas cruzadas, ilegível. No mapa em duas colunas
    /// as faixas não se sobrepõem e as fitas de cada bot ficam empilhadas dentro da faixa dele.
    #[test]
    fn mapa_de_esteiras_fica_organizado_em_faixas() {
        let c = |a: &str, b: &str, n: u32| (a.to_owned(), b.to_owned(), n);
        let chains = vec![c("seo", "conteudo", 19), c("conteudo", "seo", 22), c("sett", "seo", 6), c("seo", "sett", 6), c("sett", "leads", 2), c("x", "f360", 1)];
        let (lanes, ribbons) = flow_map(&chains, 10.0, 400.0, 8.0, 30.0);
        assert_eq!(lanes[0].id, "seo", "quem mais movimenta fica em cima");
        assert_eq!((lanes[0].sent, lanes[0].received), (25, 28));
        for pair in lanes.windows(2) {
            assert!(pair[0].y1 <= pair[1].y0, "faixas não se sobrepõem");
            assert!(pair[0].y1 - pair[0].y0 >= 30.0);
        }
        assert!(lanes.last().unwrap().y1 <= 410.5, "tudo cabe na altura");
        for left_side in [true, false] {
            for lane in 0..lanes.len() {
                let mut spans: Vec<(f32, f32)> = ribbons
                    .iter()
                    .filter(|r| if left_side { r.from == lane } else { r.to == lane })
                    .map(|r| if left_side { r.left } else { r.right })
                    .collect();
                spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                for s in &spans {
                    assert!(s.0 >= lanes[lane].y0 - 0.01 && s.1 <= lanes[lane].y1 + 0.01, "fita dentro da faixa do bot");
                }
                for pair in spans.windows(2) {
                    assert!(pair[0].1 <= pair[1].0 + 0.01, "fitas do mesmo bot não se sobrepõem");
                }
            }
        }
        assert_eq!(flow_map(&[], 0.0, 100.0, 4.0, 20.0), (Vec::new(), Vec::new()));
    }
}
