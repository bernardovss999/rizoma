//! Anexos das mensagens do T3 Code: onde ficam, nome seguro e cópia para a pasta do Rizoma.

use super::*;

/// Onde o T3 guarda os anexos: a pasta `attachments` ao lado do banco `statev2.sqlite`.
pub fn pasta_de_anexos_do_t3(banco: &Path) -> std::path::PathBuf {
    banco.parent().unwrap_or_else(|| Path::new(".")).join("attachments")
}

pub(super) fn nome_seguro(texto: &str) -> String {
    let limpo: String = texto
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' })
        .collect();
    let limpo = limpo.trim_matches('.').to_owned();
    if limpo.is_empty() { "anexo".to_owned() } else { limpo.chars().take(120).collect() }
}

/// Acha o arquivo de um anexo na pasta do T3 (`<id><extensão>`, como `attachmentStore.ts`). O id nunca pode sair da pasta.
pub(super) fn resolver_anexo_t3(pasta: &Path, anexo: &Value) -> Option<std::path::PathBuf> {
    let id = anexo.get("id")?.as_str()?.trim();
    if id.is_empty() || id.contains(['/', '\\', '\0']) || id.contains("..") {
        return None;
    }
    let nome = anexo.get("name").and_then(Value::as_str).unwrap_or_default();
    let mut candidatos = Vec::new();
    if let Some(ext) = Path::new(nome).extension().and_then(|e| e.to_str()) {
        candidatos.push(format!("{id}.{}", ext.to_ascii_lowercase()));
    }
    for ext in ["png", "jpg", "jpeg", "webp", "gif", "bmp", "svg", "avif", "heic", "bin"] {
        candidatos.push(format!("{id}.{ext}"));
    }
    candidatos.push(id.to_owned());
    candidatos.into_iter().map(|c| pasta.join(c)).find(|p| p.is_file())
}

/// Copia os anexos de uma mensagem para a pasta de anexos do Rizoma e anota o resultado nos metadados.
pub(super) fn copiar_anexos_da_mensagem(
    mensagem: &mut Message,
    thread_id: &str,
    pasta_t3: &Path,
    pasta_rizoma: &Path,
    resumo: &mut Resumo,
) {
    let Some(meta) = mensagem.import_metadata.as_mut() else { return };
    let lista = meta
        .get("attachments")
        .or_else(|| meta.get("payload").and_then(|p| p.get("attachments")))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if lista.is_empty() {
        return;
    }
    let destino_dir = pasta_rizoma.join(nome_seguro(thread_id));
    let mut copiados = Vec::new();
    let mut ausentes = Vec::new();
    for anexo in &lista {
        let id = anexo.get("id").and_then(Value::as_str).unwrap_or_default();
        let nome = anexo.get("name").and_then(Value::as_str).unwrap_or("anexo");
        let copiado = resolver_anexo_t3(pasta_t3, anexo).and_then(|origem| {
            fs::create_dir_all(&destino_dir).ok()?;
            let destino = destino_dir.join(format!("{}-{}", nome_seguro(id), nome_seguro(nome)));
            fs::copy(&origem, &destino).ok()?;
            Some(destino)
        });
        match copiado {
            Some(destino) => {
                resumo.anexos_copiados += 1;
                copiados.push(json!({"id":id, "name":nome, "destino":destino.to_string_lossy()}));
            }
            None => {
                resumo.anexos_ausentes += 1;
                ausentes.push(json!({"id":id, "name":nome}));
            }
        }
    }
    if let Some(objeto) = meta.as_object_mut() {
        objeto.insert("anexosCopiados".into(), Value::Array(copiados));
        if !ausentes.is_empty() {
            objeto.insert("anexosAusentes".into(), Value::Array(ausentes));
        }
    }
}
