//! `parseUrl` do T3 (`packages/shared/src/url.ts`): devolve a URL analisada ou `None`, sem lançar.
//! Cobre URLs absolutas com esquema e a resolução relativa contra uma base.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub protocolo: String,
    pub host: String,
    pub porta: Option<u16>,
    pub caminho: String,
    pub busca: String,
    pub fragmento: String,
}

impl Url {
    pub fn href(&self) -> String {
        let mut s = format!("{}:", self.protocolo);
        if !self.host.is_empty() || especial(&self.protocolo) {
            s.push_str("//");
            s.push_str(&self.host);
            if let Some(p) = self.porta {
                s.push_str(&format!(":{p}"));
            }
        }
        s.push_str(&self.caminho);
        s.push_str(&self.busca);
        s.push_str(&self.fragmento);
        s
    }
}

fn especial(esquema: &str) -> bool {
    matches!(esquema, "http" | "https" | "ws" | "wss" | "ftp" | "file")
}

fn porta_padrao(esquema: &str) -> Option<u16> {
    match esquema {
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        "ftp" => Some(21),
        _ => None,
    }
}

fn separa_cauda(resto: &str) -> (&str, String, String) {
    let (antes_frag, frag) = match resto.find('#') {
        Some(i) => (&resto[..i], resto[i..].to_string()),
        None => (resto, String::new()),
    };
    let (caminho, busca) = match antes_frag.find('?') {
        Some(i) => (&antes_frag[..i], antes_frag[i..].to_string()),
        None => (antes_frag, String::new()),
    };
    let busca = if busca == "?" { String::new() } else { busca };
    let frag = if frag == "#" { String::new() } else { frag };
    (caminho, busca, frag)
}

fn normaliza_caminho(caminho: &str) -> String {
    let mut saida: Vec<&str> = Vec::new();
    let segs: Vec<&str> = caminho.split('/').skip(1).collect();
    let n = segs.len();
    for (i, seg) in segs.into_iter().enumerate() {
        match seg {
            "." | "%2e" | "%2E" => {
                if i == n - 1 {
                    saida.push("");
                }
            }
            ".." | ".%2e" | "%2e." | "%2e%2e" => {
                saida.pop();
                if i == n - 1 {
                    saida.push("");
                }
            }
            s => saida.push(s),
        }
    }
    format!("/{}", saida.join("/"))
}

fn analisa_absoluta(valor: &str) -> Option<Url> {
    let dois_pontos = valor.find(':')?;
    let esquema = &valor[..dois_pontos];
    let mut letras = esquema.chars();
    if !letras.next()?.is_ascii_alphabetic()
        || !letras.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }
    let esquema = esquema.to_ascii_lowercase();
    let resto = &valor[dois_pontos + 1..];
    let resto = if especial(&esquema) { resto.replace('\\', "/") } else { resto.to_string() };
    let com_autoridade = if especial(&esquema) && esquema != "file" {
        Some(resto.trim_start_matches('/').to_string())
    } else {
        resto.strip_prefix("//").map(str::to_string)
    };
    if let Some(sem_barras) = com_autoridade {
        let fim = sem_barras.find(['/', '?', '#']).unwrap_or(sem_barras.len());
        let autoridade = &sem_barras[..fim];
        let host_porta = autoridade.rsplit_once('@').map(|(_, h)| h).unwrap_or(autoridade);
        let (host, porta) = match host_porta.rfind(':') {
            Some(i) if !host_porta.ends_with(']') => {
                let p = &host_porta[i + 1..];
                let porta = if p.is_empty() { None } else { Some(p.parse::<u16>().ok()?) };
                (&host_porta[..i], porta)
            }
            _ => (host_porta, None),
        };
        if host.is_empty() && especial(&esquema) && esquema != "file" {
            return None;
        }
        if host.chars().any(|c| c.is_whitespace() || matches!(c, '<' | '>' | '^' | '|' | '%')) {
            return None;
        }
        let porta = if porta == porta_padrao(&esquema) { None } else { porta };
        let (caminho, busca, fragmento) = separa_cauda(&sem_barras[fim..]);
        let caminho = if caminho.is_empty() && especial(&esquema) {
            "/".to_string()
        } else if caminho.starts_with('/') {
            normaliza_caminho(caminho)
        } else {
            caminho.to_string()
        };
        return Some(Url { protocolo: esquema, host: host.to_ascii_lowercase(), porta, caminho, busca, fragmento });
    }
    let (caminho, busca, fragmento) = separa_cauda(&resto);
    Some(Url { protocolo: esquema, host: String::new(), porta: None, caminho: caminho.to_string(), busca, fragmento })
}

/// `new URL(value, base)`, sem lançar: `None` quando o texto não forma uma URL.
pub fn parse_url(valor: &str, base: Option<&str>) -> Option<Url> {
    let valor: String = valor.trim_matches(|c: char| c <= ' ').chars().filter(|c| !matches!(c, '\n' | '\t' | '\r')).collect();
    if let Some(u) = analisa_absoluta(&valor) {
        return Some(u);
    }
    let base = analisa_absoluta(base?)?;
    if !base.caminho.starts_with('/') {
        return None;
    }
    let valor = if especial(&base.protocolo) { valor.replace('\\', "/") } else { valor };
    if let Some(r) = valor.strip_prefix("//") {
        return analisa_absoluta(&format!("{}://{}", base.protocolo, r));
    }
    let (caminho, busca, fragmento) = separa_cauda(&valor);
    let mut u = base.clone();
    u.fragmento = fragmento;
    if caminho.is_empty() {
        if valor.starts_with('?') {
            u.busca = busca;
        }
        return Some(u);
    }
    u.busca = busca;
    u.caminho = if caminho.starts_with('/') {
        normaliza_caminho(caminho)
    } else {
        let dir = &base.caminho[..base.caminho.rfind('/').unwrap_or(0) + 1];
        normaliza_caminho(&format!("{dir}{caminho}"))
    };
    Some(u)
}
