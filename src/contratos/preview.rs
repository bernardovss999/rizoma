//! Automação de preview do T3 (`packages/contracts/src/previewAutomation.ts`).
//! Host antigo não traz operações. Seletor inválido diz onde vai o CSS e onde vai o locator.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewHost {
    pub client_id: String,
    pub environment_id: String,
    pub supported_operations: Vec<String>,
}

pub fn decode_preview_host(value: &Value) -> Result<PreviewHost, String> {
    let client_id = value.get("clientId").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty()).ok_or("clientId")?;
    let environment_id = value.get("environmentId").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty()).ok_or("environmentId")?;
    let supported_operations = match value.get("supportedOperations") {
        None => Vec::new(),
        Some(Value::Array(items)) => items.iter().map(|item| item.as_str().map(str::trim).filter(|text| !text.is_empty()).map(str::to_owned).ok_or("supportedOperations")).collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err("supportedOperations".into()),
    };
    Ok(PreviewHost { client_id: client_id.to_owned(), environment_id: environment_id.to_owned(), supported_operations })
}

pub fn invalid_selector_message(operation: &str, selector_kind: &str, selector_length: u32) -> String {
    let guidance = if selector_kind == "locator" {
        "Use aria-ref=<ref> from the latest snapshot or a Playwright role/text selector; put CSS in selector."
    } else {
        "selector takes CSS; use locator for aria-ref=<ref>, role, or text targets."
    };
    format!("Preview automation {operation} received an invalid {selector_kind} ({selector_length} characters). {guidance}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn host_antigo_e_seletor_dizem_o_caminho() {
        let legacy = decode_preview_host(&json!({"clientId": "legacy", "environmentId": "environment-1"})).unwrap();
        assert!(legacy.supported_operations.is_empty());
        let current = decode_preview_host(&json!({"clientId": "current", "environmentId": "environment-1", "supportedOperations": ["status", "resize"]})).unwrap();
        assert_eq!(current.supported_operations, vec!["status".to_owned(), "resize".to_owned()]);

        let locator = invalid_selector_message("click", "locator", 42);
        assert!(locator.contains("aria-ref="));
        assert!(locator.contains("role"));
        assert!(locator.contains("text"));
        assert!(locator.contains("CSS") && locator.contains("selector"));

        let css = invalid_selector_message("click", "selector", 42);
        assert!(css.contains("CSS"));
        assert!(css.contains("locator"));
        assert!(css.contains("aria-ref="));
    }
}
