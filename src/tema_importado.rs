//! Tema importado do VS Code. Só produz valores (nome, aparência e papéis). Não altera `tema.rs`:
//! o preto, o branco e o cinza padrão continuam sendo a paleta do Rizoma até outra parte ligar estes valores.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemaImportado {
    pub nome: String,
    pub aparencia: String,
    pub papel: Cor,
    pub tinta: Cor,
    pub mudo: Cor,
    pub destaque: Cor,
    pub cartao: Cor,
}

pub fn importar_json(bruto: &str) -> Result<TemaImportado, String> {
    let valor: serde_json::Value = serde_json::from_str(bruto).map_err(|_| "Esse arquivo de tema não é um JSON válido.".to_owned())?;
    let obj = valor.as_object().ok_or_else(|| "O tema precisa ser um objeto JSON.".to_owned())?;
    if obj.get("version").and_then(|v| v.as_str()) == Some("rizoma-1") {
        return Err("Esse JSON já é um tema do Rizoma, não um tema do VS Code.".into());
    }
    let cores = obj.get("colors").and_then(|v| v.as_object());
    let papel = cor_de(cores, &["editor.background", "editorPane.background"])
        .ok_or_else(|| "Esse tema do VS Code não tem a cor editor.background.".to_owned())?;
    let tinta = cor_de(cores, &["editor.foreground", "foreground"]).unwrap_or(if luminoso(&papel) { Cor { r: 26, g: 44, b: 53 } } else { Cor { r: 237, g: 239, b: 238 } });
    let cartao = cor_de(cores, &["editorWidget.background", "dropdown.background", "sideBar.background"]).unwrap_or(papel);
    let mudo = cor_de(cores, &["editorLineNumber.foreground", "descriptionForeground"]).unwrap_or(mistura(tinta, papel, 0.45));
    let destaque = cor_de(cores, &["focusBorder", "button.background", "textLink.foreground", "activityBarBadge.background"]).unwrap_or(if luminoso(&papel) {
        Cor { r: 26, g: 44, b: 53 }
    } else {
        Cor { r: 210, g: 210, b: 210 }
    });
    let tipo = obj.get("type").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
    let aparencia = if tipo == "light" || tipo == "hc-light" {
        "light"
    } else if tipo == "dark" || tipo == "hc-black" {
        "dark"
    } else if luminoso(&papel) {
        "light"
    } else {
        "dark"
    };
    Ok(TemaImportado {
        nome: nome_de(obj),
        aparencia: aparencia.into(),
        papel,
        tinta,
        mudo,
        destaque,
        cartao,
    })
}

fn nome_de(obj: &serde_json::Map<String, serde_json::Value>) -> String {
    for chave in ["displayName", "name"] {
        if let Some(nome) = obj.get(chave).and_then(|v| v.as_str()) {
            let humano = humanizar(nome);
            if !humano.is_empty() {
                return humano.chars().take(48).collect();
            }
        }
    }
    "Tema do VS Code".into()
}

fn humanizar(bruto: &str) -> String {
    let nome = bruto.trim();
    if nome.is_empty() {
        return String::new();
    }
    if nome.contains(' ') || !nome.contains(['-', '_', '.']) {
        return nome.to_owned();
    }
    nome.split(['-', '_', '.'])
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn cor_de(cores: Option<&serde_json::Map<String, serde_json::Value>>, chaves: &[&str]) -> Option<Cor> {
    let cores = cores?;
    chaves.iter().find_map(|chave| cores.get(*chave).and_then(|v| v.as_str()).and_then(parse_cor))
}

fn parse_cor(bruto: &str) -> Option<Cor> {
    let s = bruto.trim().trim_start_matches('#');
    if s.len() != 6 && s.len() != 8 {
        return None;
    }
    Some(Cor {
        r: u8::from_str_radix(&s[0..2], 16).ok()?,
        g: u8::from_str_radix(&s[2..4], 16).ok()?,
        b: u8::from_str_radix(&s[4..6], 16).ok()?,
    })
}

fn luminoso(cor: &Cor) -> bool {
    let y = 0.2126 * cor.r as f32 + 0.7152 * cor.g as f32 + 0.0722 * cor.b as f32;
    y > 160.0
}

fn mistura(a: Cor, b: Cor, t: f32) -> Cor {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Cor { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b) }
}

#[cfg(test)]
pub fn hex(cor: Cor) -> String {
    format!("#{:02X}{:02X}{:02X}", cor.r, cor.g, cor.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn importa_tema_escuro_do_vs_code_sem_mexer_na_paleta_padrao() {
        let antes = (crate::tema::PADRAO, crate::tema::ESCURA.ink, crate::tema::ESCURA.paper, crate::tema::CLARA.paper);
        let json = r##"{
            "name": "quiet-night",
            "type": "dark",
            "colors": {
                "editor.background": "#1E1E1E",
                "editor.foreground": "#D4D4D4",
                "editorWidget.background": "#252526",
                "focusBorder": "#007ACC"
            }
        }"##;
        let tema = importar_json(json).unwrap();
        assert_eq!(tema.nome, "Quiet Night");
        assert_eq!(tema.aparencia, "dark");
        assert_eq!(hex(tema.papel), "#1E1E1E");
        assert_eq!(hex(tema.tinta), "#D4D4D4");
        assert_eq!(hex(tema.destaque), "#007ACC");
        assert_eq!((crate::tema::PADRAO, crate::tema::ESCURA.ink, crate::tema::ESCURA.paper, crate::tema::CLARA.paper), antes);
    }

    #[test]
    fn rejeita_json_sem_fundo_do_editor() {
        assert!(importar_json("[]").is_err());
        assert!(importar_json(r##"{"colors":{"editor.foreground":"#fff"}}"##).is_err());
        assert!(importar_json("{").is_err());
    }
}
