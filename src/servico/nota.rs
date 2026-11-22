//! Rótulo do trabalho de fundo que um reinício cancelou, sem cortar um emoji ao meio.
//! Origem: `apps/server/src/orchestration-v2/RestartBackgroundNote.ts`.

pub const ROTULO_MAXIMO: usize = 160;

pub fn rotulo(texto: &str, maximo: usize) -> Option<String> {
    let texto = texto.split_whitespace().collect::<Vec<_>>().join(" ");
    if texto.is_empty() {
        return None;
    }
    if texto.chars().count() <= maximo {
        return Some(texto);
    }
    let mut chars: Vec<char> = texto.chars().collect();
    let mut fim = maximo.saturating_sub(1);
    if fim > 0 {
        let anterior = chars[fim - 1] as u32;
        if (0xD800..=0xDBFF).contains(&anterior) {
            fim = fim.saturating_sub(1);
        }
    }
    chars.truncate(fim);
    chars.push('…');
    Some(chars.into_iter().collect())
}

pub fn rotulo_com_id(nome: Option<&str>, reserva: &str, sufixo: &str) -> String {
    let orcamento = ROTULO_MAXIMO.saturating_sub(sufixo.chars().count());
    if orcamento < 2 {
        return rotulo(&format!("{reserva}{sufixo}"), ROTULO_MAXIMO).unwrap_or_else(|| reserva.to_owned());
    }
    let base = nome.and_then(|n| rotulo(n, orcamento)).or_else(|| rotulo(reserva, orcamento)).unwrap_or_else(|| reserva.to_owned());
    format!("{base}{sufixo}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoTrabalho {
    Subagente,
    Shell,
    Monitor,
    Tarefa,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trabalho {
    pub tipo: TipoTrabalho,
    pub rotulo: String,
    pub id: String,
    pub esperado: bool,
}

pub fn de_subagente(titulo: Option<&str>, pedido: &str, id: &str, id_nativo: Option<&str>, claude: bool) -> Trabalho {
    let nome = titulo.filter(|t| rotulo(t, ROTULO_MAXIMO).is_some()).or(Some(pedido));
    let sufixo = match id_nativo {
        Some(nativo) if claude => format!(" (id {nativo}; resume it with SendMessage to '{nativo}')"),
        Some(nativo) => format!(" (id {nativo})"),
        None => String::new(),
    };
    Trabalho { tipo: TipoTrabalho::Subagente, rotulo: rotulo_com_id(nome, "subagente", &sufixo), id: id.to_owned(), esperado: false }
}

pub fn de_comando(entrada: Option<&str>, titulo: Option<&str>, id: &str, monitor: bool, sempre_acorda: bool) -> Trabalho {
    Trabalho {
        tipo: if monitor { TipoTrabalho::Monitor } else { TipoTrabalho::Shell },
        rotulo: rotulo(entrada.unwrap_or(""), ROTULO_MAXIMO).or_else(|| rotulo(titulo.unwrap_or(""), ROTULO_MAXIMO)).unwrap_or_else(|| "comando em segundo plano".into()),
        id: id.to_owned(),
        esperado: sempre_acorda,
    }
}
