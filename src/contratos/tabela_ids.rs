//! Tabela opt-in de ids do T3 (`packages/contracts/src/orchestrationV2IdTable.ts`).
//! Com `idTable: true`, os campos `id`, `*Id` e listas `*Ids` viram índices de `ids`.
//! A decodificação consome `ids` no próprio objeto.

use serde_json::{Map, Number, Value};
use std::collections::HashMap;

/// Onde estão os registros. `Root` é o objeto inteiro (`container` nulo no T3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordContainer {
    Root,
    Key(&'static str),
    Absent,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Slot {
    Text(String),
    Int(i64),
}

fn is_id_key(key: &str) -> bool {
    key == "id" || key.ends_with("Id")
}

fn is_id_list_key(key: &str) -> bool {
    key.ends_with("Ids")
}

fn slot_of(value: &Value) -> Option<Slot> {
    match value {
        Value::String(text) => Some(Slot::Text(text.clone())),
        Value::Number(number) => number.as_i64().map(Slot::Int),
        _ => None,
    }
}

fn value_of(slot: &Slot) -> Value {
    match slot {
        Slot::Text(text) => Value::String(text.clone()),
        Slot::Int(number) => Value::Number(Number::from(*number)),
    }
}

fn remember(value: &Value, ids: &mut Vec<Slot>, index: &mut HashMap<Slot, usize>) -> Value {
    let Some(slot) = slot_of(value) else {
        return value.clone();
    };
    if let Some(position) = index.get(&slot).copied() {
        return Value::Number(Number::from(position as u64));
    }
    let position = ids.len();
    ids.push(slot.clone());
    index.insert(slot, position);
    Value::Number(Number::from(position as u64))
}

fn intern_record(record: &Map<String, Value>, ids: &mut Vec<Slot>, index: &mut HashMap<Slot, usize>) -> Map<String, Value> {
    let mut out = Map::new();
    for (key, value) in record {
        let next = if is_id_key(key) {
            remember(value, ids, index)
        } else if is_id_list_key(key) {
            match value.as_array() {
                Some(items) => Value::Array(items.iter().map(|item| remember(item, ids, index)).collect()),
                None => value.clone(),
            }
        } else if key == "item" && value.is_object() {
            Value::Object(intern_record(value.as_object().expect("item objeto"), ids, index))
        } else {
            value.clone()
        };
        out.insert(key.clone(), next);
    }
    out
}

fn intern_container(container: &Map<String, Value>, ids: &mut Vec<Slot>) -> Map<String, Value> {
    let mut index = HashMap::new();
    let mut out = Map::new();
    for (key, value) in container {
        let next = if let Some(items) = value.as_array() {
            Value::Array(
                items
                    .iter()
                    .map(|record| match record.as_object() {
                        Some(object) => Value::Object(intern_record(object, ids, &mut index)),
                        None => record.clone(),
                    })
                    .collect(),
            )
        } else if let Some(object) = value.as_object() {
            Value::Object(intern_record(object, ids, &mut index))
        } else {
            value.clone()
        };
        out.insert(key.clone(), next);
    }
    out
}

fn slots_json(ids: &[Slot]) -> Value {
    Value::Array(ids.iter().map(value_of).collect())
}

/// Compacta quando `idTable` é exatamente `true`. Sem o marcador, o valor volta igual.
pub fn encode_id_table(value: &Value, container: RecordContainer) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    if object.get("idTable").and_then(Value::as_bool) != Some(true) {
        return value.clone();
    }
    let mut rest = object.clone();
    rest.remove("idTable");
    match container {
        RecordContainer::Absent => Value::Object(rest),
        RecordContainer::Root => {
            let mut ids = Vec::new();
            let mut interned = intern_container(&rest, &mut ids);
            interned.insert("ids".to_owned(), slots_json(&ids));
            Value::Object(interned)
        }
        RecordContainer::Key(key) => {
            let Some(target) = rest.get(key).and_then(Value::as_object).cloned() else {
                return Value::Object(rest);
            };
            let mut ids = Vec::new();
            let interned = intern_container(&target, &mut ids);
            rest.insert(key.to_owned(), Value::Object(interned));
            rest.insert("ids".to_owned(), slots_json(&ids));
            Value::Object(rest)
        }
    }
}

fn lookup(ids: &[Value], value: &Value, key: &str) -> Result<Value, String> {
    let Some(number) = value.as_i64() else {
        return Err(format!("{key}: índice fora da tabela"));
    };
    if number < 0 {
        return Err(format!("{key}: índice fora da tabela"));
    }
    let index = usize::try_from(number).map_err(|_| format!("{key}: índice fora da tabela"))?;
    ids.get(index).cloned().ok_or_else(|| format!("{key}: índice fora da tabela"))
}

fn expand_record(record: &mut Map<String, Value>, ids: &[Value]) -> Result<(), String> {
    let keys: Vec<String> = record.keys().cloned().collect();
    for key in keys {
        if is_id_key(&key) {
            let current = record.get(&key).cloned().unwrap_or(Value::Null);
            if current.is_number() {
                let restored = lookup(ids, &current, &key)?;
                record.insert(key, restored);
            }
        } else if is_id_list_key(&key) {
            let Some(items) = record.get(&key).and_then(Value::as_array).cloned() else {
                continue;
            };
            let mut next = Vec::with_capacity(items.len());
            for entry in items {
                if entry.is_number() {
                    next.push(lookup(ids, &entry, &key)?);
                } else {
                    next.push(entry);
                }
            }
            record.insert(key, Value::Array(next));
        } else if key == "item" && record.get(&key).is_some_and(Value::is_object) {
            let mut item = record.get_mut(&key).map(|value| std::mem::replace(value, Value::Null)).unwrap_or(Value::Null);
            if let Some(object) = item.as_object_mut() {
                expand_record(object, ids)?;
            }
            record.insert(key, item);
        }
    }
    Ok(())
}

fn expand_container(container: &mut Value, ids: &[Value]) -> Result<(), String> {
    let keys: Vec<String> = match container.as_object() {
        Some(map) => map.keys().cloned().collect(),
        None => return Ok(()),
    };
    for key in keys {
        let mut child = container
            .as_object_mut()
            .and_then(|map| map.get_mut(&key).map(|value| std::mem::replace(value, Value::Null)))
            .unwrap_or(Value::Null);
        if let Some(items) = child.as_array_mut() {
            for record in items {
                if let Some(object) = record.as_object_mut() {
                    expand_record(object, ids)?;
                }
            }
        } else if let Some(object) = child.as_object_mut() {
            expand_record(object, ids)?;
        }
        if let Some(map) = container.as_object_mut() {
            map.insert(key, child);
        }
    }
    Ok(())
}

/// Restaura os ids. Sem a lista `ids`, não mexe no valor (a segunda leitura do mesmo objeto é estável).
pub fn decode_id_table(value: &mut Value, container: RecordContainer) -> Result<(), String> {
    let Some(object) = value.as_object() else {
        return Ok(());
    };
    if !object.get("ids").is_some_and(Value::is_array) {
        return Ok(());
    }
    let ids = value.as_object_mut().and_then(|object| object.remove("ids")).and_then(|ids| ids.as_array().cloned()).unwrap_or_default();
    match container {
        RecordContainer::Absent => Ok(()),
        RecordContainer::Root => expand_container(value, &ids),
        RecordContainer::Key(key) => {
            if !value.get(key).is_some_and(Value::is_object) {
                return Ok(());
            }
            let mut target = value.get_mut(key).map(|item| std::mem::replace(item, Value::Null)).unwrap_or(Value::Null);
            expand_container(&mut target, &ids)?;
            if let Some(object) = value.as_object_mut() {
                object.insert(key.to_owned(), target);
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn page() -> Value {
        json!({
            "rows": [
                {"id": "row:a", "count": 7, "parentIds": ["row:b"], "item": {"ownerId": "row:b", "legacyId": 3}},
                {"id": "row:b", "count": 3, "parentIds": [], "item": {"ownerId": null, "legacyId": 0}}
            ]
        })
    }

    #[test]
    fn interna_restaura_e_rejeita_indice_fora() {
        let mut marked = page();
        marked.as_object_mut().unwrap().insert("idTable".to_owned(), Value::Bool(true));
        let mut wire = encode_id_table(&marked, RecordContainer::Root);
        // O mapa do serde_json ordena as chaves. O T3 percorre na ordem de inserção.
        // Os índices mudam; o valor restaurado tem de ser o mesmo, e o fio do T3 também lê.
        decode_id_table(&mut wire, RecordContainer::Root).unwrap();
        assert_eq!(wire, page());
        decode_id_table(&mut wire, RecordContainer::Root).unwrap();
        assert_eq!(wire, page());

        let mut t3_wire = json!({
            "rows": [
                {"id": 0, "count": 7, "parentIds": [1], "item": {"ownerId": 1, "legacyId": 2}},
                {"id": 1, "count": 3, "parentIds": [], "item": {"ownerId": null, "legacyId": 3}}
            ],
            "ids": ["row:a", "row:b", 3, 0]
        });
        decode_id_table(&mut t3_wire, RecordContainer::Root).unwrap();
        assert_eq!(t3_wire, page());
        decode_id_table(&mut t3_wire, RecordContainer::Root).unwrap();
        assert_eq!(t3_wire, page());

        let mut broken = json!({
            "rows": [{"id": 0, "count": 1, "parentIds": [], "mergedId": 5, "item": {"ownerId": null, "legacyId": 0}}],
            "ids": ["row:a"]
        });
        let err = decode_id_table(&mut broken, RecordContainer::Root).unwrap_err();
        assert!(err.contains("mergedId"), "{err}");

        let plain = page();
        assert_eq!(encode_id_table(&plain, RecordContainer::Root), plain);
        let mut round = plain.clone();
        decode_id_table(&mut round, RecordContainer::Root).unwrap();
        assert_eq!(round, plain);
    }
}
