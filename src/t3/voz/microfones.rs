//! A ordem dos microfones: o ditado usa o primeiro da lista que estiver conectado, e "Padrão do sistema" sempre está.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT. Origem: `apps/web/src/speech/microphoneOrder.ts`
//! (ordem salva com exatamente um Padrão do sistema, microfones novos entram logo abaixo dele, mover, preferir,
//! esquecer) e `browserMicrophones.ts`. No navegador o id é o `deviceId`; aqui é o id do ponto de áudio do Windows
//! (estável entre reinícios), e o nome vem do driver.

use serde::{Deserialize, Serialize};

/// Um microfone visto agora (`BrowserMicrophone`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispositivo {
    pub id: String,
    pub nome: String,
}

/// Uma linha da ordem salva (`VoiceMicrophoneEntry`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Entrada {
    /// O dispositivo de gravação padrão do Windows.
    Default,
    Device {
        #[serde(rename = "deviceId")]
        id: String,
        #[serde(default)]
        label: String,
    },
}

pub const PADRAO: Entrada = Entrada::Default;

impl Entrada {
    /// A chave estável da linha (`microphoneEntryKey`).
    pub fn chave(&self) -> String {
        match self {
            Entrada::Default => "default".into(),
            Entrada::Device { id, .. } => format!("device:{id}"),
        }
    }
}

/// Ids que representam o padrão (o do Chromium e o vazio de antes da permissão).
pub fn id_do_padrao(id: &str) -> bool {
    matches!(id, "" | "default" | "communications")
}

/// A ordem salva com exatamente uma linha de Padrão do sistema; vazia, começa da escolha antiga (`legado`).
pub fn ordem(salva: &[Entrada], legado: &str) -> Vec<Entrada> {
    if salva.is_empty() {
        return if legado.is_empty() { vec![PADRAO] } else { vec![Entrada::Device { id: legado.into(), label: String::new() }, PADRAO] };
    }
    let mut vistas = std::collections::HashSet::new();
    let mut lista: Vec<Entrada> = salva.iter().filter(|e| vistas.insert(e.chave())).cloned().collect();
    if !vistas.contains("default") {
        lista.push(PADRAO);
    }
    lista
}

/// Microfones com nome vistos pela primeira vez entram logo abaixo do Padrão do sistema; os nomes são atualizados.
pub fn lembrar(ordem: &[Entrada], dispositivos: &[Dispositivo]) -> Vec<Entrada> {
    let mut lista = ordem.to_vec();
    let mut inserir_em = lista.iter().position(|e| *e == PADRAO).map(|i| i + 1).unwrap_or(0);
    for d in dispositivos {
        if d.nome.is_empty() || id_do_padrao(&d.id) {
            continue;
        }
        match lista.iter().position(|e| matches!(e, Entrada::Device { id, .. } if *id == d.id)) {
            Some(i) => {
                if let Entrada::Device { label, .. } = &mut lista[i]
                    && *label != d.nome
                {
                    *label = d.nome.clone();
                }
            }
            None => {
                lista.insert(inserir_em, Entrada::Device { id: d.id.clone(), label: d.nome.clone() });
                inserir_em += 1;
            }
        }
    }
    lista
}

/// A primeira linha conectada agora; o Padrão do sistema sempre está. Sem ids (antes da permissão), vale a primeira.
pub fn preferido(ordem: &[Entrada], dispositivos: &[Dispositivo]) -> Entrada {
    if dispositivos.iter().all(|d| d.id.is_empty()) {
        return ordem.first().cloned().unwrap_or(PADRAO);
    }
    ordem
        .iter()
        .find(|e| match e {
            Entrada::Default => true,
            Entrada::Device { id, .. } => dispositivos.iter().any(|d| d.id == *id),
        })
        .cloned()
        .unwrap_or(PADRAO)
}

/// O id para gravar, ou vazio para o Padrão do sistema.
pub fn id_preferido(ordem: &[Entrada], dispositivos: &[Dispositivo]) -> String {
    match preferido(ordem, dispositivos) {
        Entrada::Device { id, .. } => id,
        Entrada::Default => String::new(),
    }
}

/// Move a linha `chave` `passos` posições (negativo sobe).
pub fn mover(ordem: &[Entrada], chave: &str, passos: i32) -> Vec<Entrada> {
    let Some(de) = ordem.iter().position(|e| e.chave() == chave) else { return ordem.to_vec() };
    let para = (de as i32 + passos).clamp(0, ordem.len() as i32 - 1) as usize;
    let mut lista = ordem.to_vec();
    if de != para {
        let e = lista.remove(de);
        lista.insert(para, e);
    }
    lista
}

/// Leva a linha para o topo, acrescentando se ainda não está na lista.
pub fn preferir(ordem: &[Entrada], entrada: &Entrada) -> Vec<Entrada> {
    let chave = entrada.chave();
    let existente = ordem.iter().find(|e| e.chave() == chave).cloned().unwrap_or_else(|| entrada.clone());
    std::iter::once(existente).chain(ordem.iter().filter(|e| e.chave() != chave).cloned()).collect()
}

/// Esquece um microfone com nome; o Padrão do sistema fica.
pub fn esquecer(ordem: &[Entrada], chave: &str) -> Vec<Entrada> {
    if chave == "default" {
        return ordem.to_vec();
    }
    ordem.iter().filter(|e| e.chave() != chave).cloned().collect()
}

/// O nome de uma linha para a tela.
pub fn nome(entrada: &Entrada, dispositivos: &[Dispositivo]) -> String {
    match entrada {
        Entrada::Default => "Padrão do sistema".into(),
        Entrada::Device { id, label } => {
            if !label.is_empty() {
                label.clone()
            } else {
                dispositivos.iter().find(|d| d.id == *id).map(|d| d.nome.clone()).unwrap_or_else(|| "Microfone salvo".into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str, nome: &str) -> Dispositivo {
        Dispositivo { id: id.into(), nome: nome.into() }
    }

    fn device(id: &str, label: &str) -> Entrada {
        Entrada::Device { id: id.into(), label: label.into() }
    }

    #[test]
    fn ordem_tem_um_so_padrao_e_comeca_da_escolha_antiga() {
        assert_eq!(ordem(&[], ""), vec![PADRAO]);
        assert_eq!(ordem(&[], "mic-1"), vec![device("mic-1", ""), PADRAO]);
        assert_eq!(ordem(&[device("a", "A"), device("a", "A"), PADRAO, PADRAO], ""), vec![device("a", "A"), PADRAO]);
        assert_eq!(ordem(&[device("a", "A")], ""), vec![device("a", "A"), PADRAO], "sem padrão salvo, ele vai para o fim");
    }

    #[test]
    fn microfones_novos_entram_abaixo_do_padrao_e_nomes_se_atualizam() {
        let base = vec![device("usb", "USB"), PADRAO, device("velho", "Velho")];
        let lista = lembrar(&base, &[dev("default", "Padrão"), dev("", "sem id"), dev("novo1", "Novo 1"), dev("novo2", "Novo 2"), dev("usb", "USB (renomeado)"), dev("x", "")]);
        assert_eq!(lista, vec![device("usb", "USB (renomeado)"), PADRAO, device("novo1", "Novo 1"), device("novo2", "Novo 2"), device("velho", "Velho")]);
        assert_eq!(lembrar(&lista, &[dev("novo1", "Novo 1")]), lista, "nada novo, nada muda");
    }

    #[test]
    fn preferido_e_o_primeiro_conectado_e_o_padrao_sempre_esta() {
        let o = vec![device("usb", "USB"), device("hdmi", "HDMI"), PADRAO];
        assert_eq!(id_preferido(&o, &[dev("hdmi", "HDMI"), dev("usb", "USB")]), "usb");
        assert_eq!(id_preferido(&o, &[dev("hdmi", "HDMI")]), "hdmi", "o USB foi desligado");
        assert_eq!(id_preferido(&o, &[dev("outro", "Outro")]), "", "nenhum salvo conectado: padrão do sistema");
        assert_eq!(preferido(&o, &[dev("", "Microfone 1")]), device("usb", "USB"), "sem ids, vale a primeira linha salva");
        assert_eq!(preferido(&[PADRAO, device("usb", "USB")], &[dev("usb", "USB")]), PADRAO);
    }

    #[test]
    fn mover_preferir_e_esquecer() {
        let o = vec![device("a", "A"), PADRAO, device("b", "B")];
        assert_eq!(mover(&o, "device:b", -1), vec![device("a", "A"), device("b", "B"), PADRAO]);
        assert_eq!(mover(&o, "device:a", -5), o, "no topo não sobe mais");
        assert_eq!(mover(&o, "device:a", 9), vec![PADRAO, device("b", "B"), device("a", "A")]);
        assert_eq!(mover(&o, "device:zzz", 1), o);
        assert_eq!(preferir(&o, &device("b", "B")), vec![device("b", "B"), device("a", "A"), PADRAO]);
        assert_eq!(preferir(&o, &device("c", "C")), vec![device("c", "C"), device("a", "A"), PADRAO, device("b", "B")]);
        assert_eq!(esquecer(&o, "default"), o, "o padrão do sistema não sai");
        assert_eq!(esquecer(&o, "device:a"), vec![PADRAO, device("b", "B")]);
    }

    #[test]
    fn gravado_como_o_t3_grava() {
        let json = serde_json::to_string(&vec![PADRAO, device("{0.0.1}.{abc}", "Microfone (USB)")]).unwrap();
        assert_eq!(json, r#"[{"kind":"default"},{"kind":"device","deviceId":"{0.0.1}.{abc}","label":"Microfone (USB)"}]"#);
        let lido: Vec<Entrada> = serde_json::from_str(r#"[{"kind":"device","deviceId":"x"}]"#).unwrap();
        assert_eq!(lido, vec![device("x", "")]);
        assert_eq!(nome(&lido[0], &[dev("x", "Do driver")]), "Do driver");
        assert_eq!(nome(&PADRAO, &[]), "Padrão do sistema");
        assert_eq!(nome(&device("y", ""), &[]), "Microfone salvo");
    }
}
