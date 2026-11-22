// Ícone do ACP Registry só vale no CDN oficial, e o id do agente não sobe de pasta.
use crate::contratos::registro_acp::{
    decode_managed_binary_uninstall, official_acp_registry_icon_url, resolve_official_acp_registry_icon_url,
};

#[test]
fn icone_do_registro_so_vem_do_cdn() {
    assert_eq!(
        official_acp_registry_icon_url(Some("antigravity-acp")).as_deref(),
        Some("https://cdn.agentclientprotocol.com/registry/v1/latest/antigravity-acp.svg")
    );
    assert!(official_acp_registry_icon_url(Some("../antigravity-acp")).is_none());
    let official = "https://cdn.agentclientprotocol.com/registry/v1/latest/pi-acp.svg";
    assert_eq!(resolve_official_acp_registry_icon_url(Some(official)).as_deref(), Some(official));
    assert!(resolve_official_acp_registry_icon_url(Some(
        "https://cdn.agentclientprotocol.com.evil/registry/v1/latest/pi-acp.svg"
    ))
    .is_none());
    assert!(resolve_official_acp_registry_icon_url(Some(
        "https://user@cdn.agentclientprotocol.com/registry/v1/latest/pi-acp.svg"
    ))
    .is_none());
}

#[test]
fn desinstalacao_apara_o_id_e_recusa_caminho() {
    assert_eq!(
        decode_managed_binary_uninstall("  example-agent  ", Some(false)).unwrap(),
        ("example-agent".into(), false)
    );
    assert!(decode_managed_binary_uninstall("../example-agent", Some(false)).is_err());
}
