//! Lógica da aba Prévia: endereço digitado, histórico (voltar/avançar), recentes, servidores locais e acesso.
//! Origem: `components/preview/**` do T3 (PreviewChromeRow, PreviewEmptyState, useDiscoveredLocalServers, PreviewUnreachable).
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// Portas onde servidores de desenvolvimento costumam ficar.
pub const PORTAS_COMUNS: [u16; 12] = [3000, 3001, 4173, 4200, 5000, 5173, 5174, 8000, 8080, 8081, 8888, 9000];
pub const MAXIMO_RECENTES: usize = 8;
pub const ZOOMS: [u32; 9] = [50, 67, 75, 80, 90, 100, 110, 125, 150];

/// Transforma o que o usuário digitou num endereço: `3000` e `localhost:3000` viram `http://localhost:3000`.
pub fn normalizar_url(entrada: &str) -> Result<String, String> {
    let t = entrada.trim();
    if t.is_empty() {
        return Err("Digite um endereço.".into());
    }
    if t.chars().all(|c| c.is_ascii_digit()) {
        return match t.parse::<u16>() {
            Ok(p) if p > 0 => Ok(format!("http://localhost:{p}")),
            _ => Err("Porta inválida.".into()),
        };
    }
    let minusculo = t.to_ascii_lowercase();
    if minusculo.starts_with("http://") || minusculo.starts_with("https://") || minusculo.starts_with("file:///") {
        return Ok(t.to_owned());
    }
    if t.contains("://") || t.contains(' ') {
        return Err("Só endereços http, https ou file.".into());
    }
    let local = minusculo.starts_with("localhost") || minusculo.starts_with("127.") || minusculo.starts_with("[::1]");
    Ok(format!("{}://{t}", if local { "http" } else { "https" }))
}

/// Máquina e porta de um endereço http(s), para testar se alguém atende.
pub fn host_e_porta(url: &str) -> Option<(String, u16)> {
    let (esquema, resto) = url.split_once("://")?;
    let autoridade = resto.split(['/', '?', '#']).next()?;
    let autoridade = autoridade.rsplit('@').next()?;
    let padrao = match esquema.to_ascii_lowercase().as_str() {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    let (host, porta) = if let Some(fim) = autoridade.find("]:") {
        (&autoridade[..=fim], autoridade[fim + 2..].parse().ok()?)
    } else if autoridade.starts_with('[') {
        (autoridade, padrao)
    } else if let Some((h, p)) = autoridade.rsplit_once(':') {
        (h, p.parse().ok()?)
    } else {
        (autoridade, padrao)
    };
    Some((host.trim_matches(['[', ']']).to_owned(), porta))
}

/// `true` se alguém atende no endereço (arquivo local conta como acessível quando existe).
pub fn acessivel(url: &str, espera: Duration) -> bool {
    if let Some(caminho) = url.strip_prefix("file:///") {
        return std::path::Path::new(&caminho.replace("%20", " ")).exists();
    }
    let Some((host, porta)) = host_e_porta(url) else { return false };
    let host = if host == "localhost" { "127.0.0.1".to_owned() } else { host };
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return TcpStream::connect_timeout(&SocketAddr::new(ip, porta), espera).is_ok();
    }
    use std::net::ToSocketAddrs;
    (host.as_str(), porta).to_socket_addrs().ok().and_then(|mut a| a.next()).is_some_and(|a| TcpStream::connect_timeout(&a, espera).is_ok())
}

/// Portas da lista em que há um servidor atendendo em 127.0.0.1.
pub fn servidores_locais(portas: &[u16], espera: Duration) -> Vec<u16> {
    portas.iter().copied().filter(|p| TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], *p)), espera).is_ok()).collect()
}

/// Mantém os endereços visitados mais novos primeiro, sem repetir.
pub fn lembrar(recentes: &mut Vec<String>, url: &str) {
    recentes.retain(|u| u != url);
    recentes.insert(0, url.to_owned());
    recentes.truncate(MAXIMO_RECENTES);
}

/// Histórico de navegação da prévia (voltar e avançar).
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Historico {
    paginas: Vec<String>,
    atual: usize,
}

impl Historico {
    pub fn ir_para(&mut self, url: &str) {
        if self.paginas.get(self.atual).is_some_and(|u| u == url) {
            return;
        }
        if !self.paginas.is_empty() {
            self.paginas.truncate(self.atual + 1);
        }
        self.paginas.push(url.to_owned());
        self.atual = self.paginas.len() - 1;
    }
    pub fn atual(&self) -> Option<&str> {
        self.paginas.get(self.atual).map(String::as_str)
    }
    pub fn pode_voltar(&self) -> bool {
        self.atual > 0
    }
    pub fn pode_avancar(&self) -> bool {
        self.atual + 1 < self.paginas.len()
    }
    pub fn voltar(&mut self) -> Option<&str> {
        if self.pode_voltar() {
            self.atual -= 1;
        }
        self.atual()
    }
    pub fn avancar(&mut self) -> Option<&str> {
        if self.pode_avancar() {
            self.atual += 1;
        }
        self.atual()
    }
}

/// Próximo zoom da lista do T3 (em %): `mais` sobe, senão desce; nas pontas fica onde está.
pub fn zoom(atual: u32, mais: bool) -> u32 {
    let i = ZOOMS.iter().position(|z| *z >= atual).unwrap_or(ZOOMS.len() - 1);
    let i = if mais {
        if ZOOMS[i] > atual { i } else { (i + 1).min(ZOOMS.len() - 1) }
    } else {
        i.saturating_sub(1)
    };
    ZOOMS[i]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn normaliza_porta_host_e_recusa_esquema_estranho() {
        assert_eq!(normalizar_url("3000").unwrap(), "http://localhost:3000");
        assert_eq!(normalizar_url(" localhost:5173/app ").unwrap(), "http://localhost:5173/app");
        assert_eq!(normalizar_url("exemplo.com").unwrap(), "https://exemplo.com");
        assert_eq!(normalizar_url("HTTP://A.com").unwrap(), "HTTP://A.com");
        assert!(normalizar_url("ftp://x").is_err());
        assert!(normalizar_url("a b").is_err());
        assert!(normalizar_url("  ").is_err());
        assert!(normalizar_url("70000").is_err());
    }

    #[test]
    fn host_e_porta_leem_o_endereco() {
        assert_eq!(host_e_porta("http://localhost:3000/x?y=1"), Some(("localhost".into(), 3000)));
        assert_eq!(host_e_porta("https://a.com"), Some(("a.com".into(), 443)));
        assert_eq!(host_e_porta("http://u:p@a.com:81/"), Some(("a.com".into(), 81)));
        assert_eq!(host_e_porta("http://[::1]:8080/"), Some(("::1".into(), 8080)));
        assert_eq!(host_e_porta("file:///c/x"), None);
    }

    // Servidor real num soquete temporário: é descoberto e acessível; fechado, vira "inacessível".
    #[test]
    fn descobre_servidor_real_e_detecta_inacessivel() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = l.local_addr().unwrap().port();
        let espera = Duration::from_millis(300);
        assert_eq!(servidores_locais(&[porta], espera), vec![porta]);
        assert!(acessivel(&format!("http://localhost:{porta}"), espera));
        drop(l);
        assert!(servidores_locais(&[porta], espera).is_empty());
        assert!(!acessivel(&format!("http://127.0.0.1:{porta}"), espera));
    }

    #[test]
    fn recentes_sem_repetir_e_limitados() {
        let mut r = Vec::new();
        for i in 0..12 {
            lembrar(&mut r, &format!("http://localhost:{i}"));
        }
        lembrar(&mut r, "http://localhost:10");
        assert_eq!(r.len(), MAXIMO_RECENTES);
        assert_eq!(r[0], "http://localhost:10");
        assert_eq!(r.iter().filter(|u| *u == "http://localhost:10").count(), 1);
    }

    #[test]
    fn historico_volta_avanca_e_descarta_o_futuro() {
        let mut h = Historico::default();
        h.ir_para("a");
        h.ir_para("b");
        h.ir_para("c");
        assert_eq!(h.voltar(), Some("b"));
        assert!(h.pode_avancar());
        h.ir_para("d");
        assert!(!h.pode_avancar());
        assert_eq!(h.voltar(), Some("b"));
        assert_eq!(h.voltar(), Some("a"));
        assert_eq!(h.voltar(), Some("a"));
        assert_eq!(h.avancar(), Some("b"));
    }

    #[test]
    fn zoom_anda_pela_lista_do_t3() {
        assert_eq!(zoom(100, true), 110);
        assert_eq!(zoom(100, false), 90);
        assert_eq!(zoom(150, true), 150);
        assert_eq!(zoom(50, false), 50);
        assert_eq!(zoom(95, false), 90);
        assert_eq!(zoom(95, true), 100);
    }
}
