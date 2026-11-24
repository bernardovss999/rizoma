use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};

macro_rules! string_id {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {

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
