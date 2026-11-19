use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};

macro_rules! string_id {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn parse(value: &str) -> Result<Self, &'static str> {
                let value = value.trim();
                if value.is_empty() {
                    return Err("o identificador não pode ficar vazio");
                }
                Ok(Self(value.to_owned()))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let raw = String::deserialize(deserializer)?;
                Self::parse(&raw).map_err(D::Error::custom)
            }
        }
    };
}

string_id!(ThreadId);
string_id!(ProjectId);
string_id!(CommandId);
string_id!(EventId);
string_id!(MessageId);
string_id!(ProviderInstanceId);
string_id!(RunId);
string_id!(NodeId);
string_id!(RuntimeRequestId);
string_id!(ProviderSessionId);
string_id!(CheckpointId);
string_id!(CheckpointScopeId);

/// Texto que o T3 decodifica com `TrimmedNonEmptyString`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct TrimmedNonEmptyString(String);

impl TrimmedNonEmptyString {
    pub fn parse(value: &str) -> Result<Self, &'static str> {
        let value = value.trim();
        if value.is_empty() {
            return Err("o texto não pode ficar vazio");
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for TrimmedNonEmptyString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(D::Error::custom)
    }
}

/// Atualização de campo: ausente preserva, `null` limpa e valor substitui.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Patch<T> {
    #[default]
    Absent,
    Null,
    Value(T),
}

impl<T> Patch<T> {
    pub fn is_absent(&self) -> bool {
        matches!(self, Self::Absent)
    }
}

impl<T: Serialize> Serialize for Patch<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Absent | Self::Null => serializer.serialize_none(),
            Self::Value(value) => value.serialize(serializer),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Patch<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(match Option::<T>::deserialize(deserializer)? {
            Some(value) => Self::Value(value),
            None => Self::Null,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForwardCompatibleUnion<T> {
    Known(T),
    Unknown { tag: String, value: String },
}

/// Decodifica união etiquetada: tags futuras são preservadas como desconhecidas; tags conhecidas
/// com payload inválido continuam sendo erro.
pub fn decode_forward_compatible_union<T: for<'de> Deserialize<'de>>(
    value: serde_json::Value,
    tag_key: &str,
    known_tags: &[&str],
) -> Result<ForwardCompatibleUnion<T>, serde_json::Error> {
    let tag = value
        .get(tag_key)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| serde_json::Error::custom(format!("tag {tag_key} ausente ou inválida")))?;
    if !known_tags.contains(&tag) {
        return Ok(ForwardCompatibleUnion::Unknown {
            tag: tag_key.to_owned(),
            value: tag.to_owned(),
        });
    }
    serde_json::from_value(value).map(ForwardCompatibleUnion::Known)
}

/// Equivalente a `ForwardCompatibleArray`: itens que este cliente não decodifica são descartados.
pub fn decode_forward_compatible_array<T: for<'de> Deserialize<'de>>(
    value: serde_json::Value,
) -> Result<Vec<T>, serde_json::Error> {
    let values = value
        .as_array()
        .ok_or_else(|| serde_json::Error::custom("esperada uma lista"))?;
    Ok(values
        .iter()
        .filter_map(|value| serde_json::from_value(value.clone()).ok())
        .collect())
}

/// Descarta tags futuras, mas falha se um membro conhecido estiver malformado.
pub fn decode_forward_compatible_union_array<T: for<'de> Deserialize<'de>>(
    value: serde_json::Value,
    tag_key: &str,
    known_tags: &[&str],
) -> Result<Vec<T>, serde_json::Error> {
    let values = value
        .as_array()
        .ok_or_else(|| serde_json::Error::custom("esperada uma lista"))?;
    let mut decoded = Vec::new();
    for value in values {
        let tag = value
            .get(tag_key)
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| serde_json::Error::custom(format!("tag {tag_key} ausente ou inválida")))?;
        if known_tags.contains(&tag) {
            decoded.push(serde_json::from_value(value.clone())?);
        }
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAGS: &[&str] = &["circle", "square"];

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "kind", rename_all_fields = "camelCase")]
    enum Shape {
        #[serde(rename = "circle")]
        Circle { radius: f64, at: String },
        #[serde(rename = "square")]
        Square { side: f64 },
    }

    #[derive(Debug, PartialEq, Deserialize)]
    struct Named {
        name: String,
    }

    #[test]
    fn id_e_texto_aparam_igual_ao_schema_do_t3() {
        let id: ThreadId = serde_json::from_str(r#"" thread-1 ""#).unwrap();
        assert_eq!(id.as_str(), "thread-1");
        let text: TrimmedNonEmptyString = serde_json::from_str(r#"" pergunta ""#).unwrap();
        assert_eq!(text.as_str(), "pergunta");
        assert!(serde_json::from_str::<ThreadId>(r#""   ""#).is_err());
        assert!(serde_json::from_str::<TrimmedNonEmptyString>(r#""   ""#).is_err());
        assert!(serde_json::from_str::<u64>("-1").is_err());
    }

    #[test]
    fn array_simples_descarta_itens_que_nao_decodifica() {
        let values = serde_json::json!([
            {"name":"a"}, null, {"name":5}, {"name":"b"}
        ]);
        let decoded: Vec<Named> = decode_forward_compatible_array(values).unwrap();
        assert_eq!(
            decoded,
            vec![Named { name: "a".into() }, Named { name: "b".into() }]
        );
    }

    #[test]
    fn uniao_preserva_tag_futura_e_rejeita_payload_conhecido_invalido() {
        let unknown = decode_forward_compatible_union::<Shape>(
            serde_json::json!({"kind":"triangle","corners":3}), "kind", TAGS,
        ).unwrap();
        assert_eq!(unknown, ForwardCompatibleUnion::Unknown { tag: "kind".into(), value: "triangle".into() });

        let known = decode_forward_compatible_union::<Shape>(
            serde_json::json!({"kind":"circle","radius":1.0,"at":"2026-10-05T00:00:00.000Z"}), "kind", TAGS,
        ).unwrap();
        assert_eq!(known, ForwardCompatibleUnion::Known(Shape::Circle { radius: 1.0, at: "2026-10-05T00:00:00.000Z".into() }));
        assert!(decode_forward_compatible_union::<Shape>(
            serde_json::json!({"kind":"square","side":"wide"}), "kind", TAGS,
        ).is_err());
    }

    #[test]
    fn array_de_uniao_descarta_tags_futuras_e_falha_em_tag_conhecida_quebrada() {
        let values = serde_json::json!([
            {"kind":"triangle"},
            {"kind":"circle","radius":1.0,"at":"2026-10-05T00:00:00.000Z"},
            {"kind":"square","side":2.0,"_unknown":true}
        ]);
        let decoded = decode_forward_compatible_union_array::<Shape>(values, "kind", TAGS).unwrap();
        assert_eq!(decoded.len(), 2);
        assert!(decode_forward_compatible_union_array::<Shape>(
            serde_json::json!([{"kind":"square","side":"wide"}]), "kind", TAGS,
        ).is_err());
    }

    #[test]
    fn patch_distingue_ausente_null_e_valor() {
        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Update {
            #[serde(default, skip_serializing_if = "Patch::is_absent")]
            title: Patch<String>,
        }
        let absent: Update = serde_json::from_str("{}").unwrap();
        let clear: Update = serde_json::from_str(r#"{"title":null}"#).unwrap();
        let set: Update = serde_json::from_str(r#"{"title":"New"}"#).unwrap();
        assert_eq!(absent.title, Patch::Absent);
        assert_eq!(clear.title, Patch::Null);
        assert_eq!(set.title, Patch::Value("New".into()));
        assert_eq!(serde_json::to_string(&absent).unwrap(), "{}");
        assert_eq!(serde_json::to_string(&clear).unwrap(), r#"{"title":null}"#);
    }
}
