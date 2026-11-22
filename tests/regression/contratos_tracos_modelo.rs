// Traços do modelo no compositor: raciocínio, Ultrathink pelo texto, troca de opção e rótulo "Alto Fast · Ultracode".
use crate::contratos::tracos_modelo::*;

fn op(id: &str, label: &str, padrao: bool) -> OpcaoSelect {
    OpcaoSelect { id: id.into(), label: label.into(), padrao }
}

fn esforco(atual: Option<&str>) -> Descritor {
    Descritor {
        id: "effort".into(),
        label: "Esforço".into(),
        tipo: TipoDescritor::Select {
            opcoes: vec![op("low", "Baixo", false), op("high", "Alto", true), op("ultrathink", "Ultrathink", false)],
            atual: atual.map(Into::into),
            papel_raciocinio: false,
            injetados_no_texto: vec!["ultrathink".into()],
        },
    }
}

fn booleano(id: &str, label: &str, v: Option<bool>) -> Descritor {
    Descritor { id: id.into(), label: label.into(), tipo: TipoDescritor::Boolean { atual: v } }
}

#[test]
fn valor_e_rotulo_correntes() {
    let d = esforco(None);
    assert_eq!(current_value(&d, None), Some(ValorOpcao::Texto("high".into())), "sem atual, a padrão");
    assert_eq!(current_label(&esforco(Some("low")), None).as_deref(), Some("Baixo"));
    assert_eq!(current_label(&d, Some(&ValorOpcao::Texto("default".into()))).as_deref(), Some("Default"));
    assert!(is_reasoning_select(&d));
    assert!(!is_reasoning_select(&booleano("thinking", "Pensar", Some(true))));
    assert!(is_reasoning_control(&booleano("thinking", "Pensar", Some(true))));
    assert_eq!(selectable_provider_option_choices(&d).len(), 2, "ultrathink vem do texto");
    assert_eq!(current_label(&booleano("x", "X", Some(false)), None).as_deref(), Some("Off"));
}

#[test]
fn ultrathink_pelo_texto() {
    let ds = vec![esforco(Some("low"))];
    assert!(is_claude_ultrathink_prompt("Por favor ULTRATHINK nisso"));
    assert!(!is_claude_ultrathink_prompt("ultrathinking"));
    let t = get_prompt_controlled_traits(&ds, "Ultrathink: corrija", true);
    assert!(t.ultrathink_pelo_texto && !t.ultrathink_no_corpo);
    // Trocar o esforço tira o prefixo "Ultrathink:".
    let (texto, novos) = get_trait_select_change(&t, &ds, &ds[0], "Ultrathink: corrija", "high").unwrap();
    assert_eq!(texto, "corrija");
    assert_eq!(current_value(&novos[0], None), Some(ValorOpcao::Texto("high".into())));
    // Com "ultrathink" no corpo, o esforço fica travado.
    let t2 = get_prompt_controlled_traits(&ds, "pense: ultrathink", true);
    assert!(t2.ultrathink_no_corpo);
    assert_eq!(get_trait_select_change(&t2, &ds, &ds[0], "pense: ultrathink", "high"), None);
    assert_eq!(get_trait_select_change(&t, &ds, &ds[0], "x", "ultrathink"), None);
    assert!(!get_prompt_controlled_traits(&ds, "ultrathink", false).ultrathink_pelo_texto);
}

#[test]
fn rotulo_do_botao_de_tracos() {
    let ds = vec![esforco(Some("high")), booleano("fastMode", "Rápido", Some(true)), booleano("ultracode", "Ultracode", Some(true))];
    let r = build_traits_trigger_display(&ds, Some("effort"), false);
    assert_eq!(r, RotuloTracos { rotulo: "Alto Fast · Ultracode".into(), velocidade: Some("Fast".into()), ultracode: true });
    let r = build_traits_trigger_display(&ds, Some("effort"), true);
    assert_eq!(r.rotulo, "Ultrathink Fast · Ultracode");
    let so_rapido = vec![booleano("fastMode", "Rápido", Some(false))];
    assert_eq!(build_traits_trigger_display(&so_rapido, None, false).rotulo, "Normal");
    let tier = Descritor {
        id: "serviceTier".into(),
        label: "Tier".into(),
        tipo: TipoDescritor::Select { opcoes: vec![op("default", "Normal", true), op("priority", "Ultrafast", false)], atual: Some("priority".into()), papel_raciocinio: false, injetados_no_texto: vec![] },
    };
    let r = build_traits_trigger_display(&[tier, booleano("web", "Web", Some(false))], None, false);
    assert_eq!((r.rotulo.as_str(), r.velocidade.as_deref()), ("Web Off · Ultrafast", Some("Ultrafast")));
}
