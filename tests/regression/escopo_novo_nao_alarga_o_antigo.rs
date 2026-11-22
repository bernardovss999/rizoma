// Permissão nova não vira escopo antigo, e review:write não entra em concessão nova.
use crate::contratos::acesso::{
    auth_scope_required, auth_scope_response, decode_environment_scopes, decode_grant_scopes,
    decode_session_permissions, session_grants_scope, SessionGrant, ENVIRONMENT_SCOPES, STANDARD_CLIENT_SCOPES,
};

#[test]
fn review_write_decodifica_credencial_e_nao_entra_em_concessao() {
    assert!(decode_environment_scopes(&["review:write"]).is_ok());
    assert!(decode_grant_scopes(&["review:write"]).is_err());
    assert!(!STANDARD_CLIENT_SCOPES.contains(&"review:write"));
}

#[test]
fn escopo_novo_continua_legivel_pelo_cliente_antigo() {
    for scope in ENVIRONMENT_SCOPES {
        let (required, permission) = auth_scope_required(scope).unwrap();
        assert_eq!(permission, *scope);
        assert!(matches!(
            required,
            "orchestration:read"
                | "orchestration:operate"
                | "terminal:operate"
                | "review:write"
                | "access:read"
                | "access:write"
                | "relay:read"
                | "relay:write"
        ));
    }
    let (scopes, permissions) = auth_scope_response(STANDARD_CLIENT_SCOPES);
    assert_eq!(permissions, STANDARD_CLIENT_SCOPES.iter().map(|scope| (*scope).to_owned()).collect::<Vec<_>>());
    assert!(!scopes.iter().any(|scope| scope == "filesystem:read"));
    assert!(scopes.iter().all(|scope| {
        matches!(
            scope.as_str(),
            "orchestration:read"
                | "orchestration:operate"
                | "terminal:operate"
                | "review:write"
                | "access:read"
                | "access:write"
                | "relay:read"
                | "relay:write"
        )
    }));
}

#[test]
fn permissao_desconhecida_nao_alarga_o_escopo() {
    assert!(decode_session_permissions(&["future:permission"]).is_empty());
    let session = SessionGrant {
        authenticated: true,
        scopes: &["orchestration:operate"],
        permissions: Some(&[]),
        server_update_scope: None,
    };
    assert!(!session_grants_scope(&session, "orchestration:operate"));
    assert!(!session_grants_scope(&session, "settings:write"));
}

#[test]
fn sessao_so_empresta_o_pai_quando_o_servidor_e_antigo() {
    let cases = [
        (true, &["orchestration:operate"][..], None, None, "settings:write", false),
        (true, &[][..], Some(&["filesystem:read"][..]), None, "filesystem:read", true),
        (true, &["orchestration:operate"][..], None, None, "settings:write", true),
        (true, &["orchestration:operate"][..], None, Some("environment:maintain"), "settings:write", false),
        (true, &["settings:write"][..], None, None, "settings:write", true),
        (false, &["orchestration:operate"][..], None, None, "settings:write", false),
        (true, &["orchestration:operate"][..], None, None, "access:write", false),
    ];
    let permissions_exact: &[&str] = &["filesystem:read"];
    let permissions_cases = [Some(permissions_exact), Some(permissions_exact), None, None, None, None, None];
    let flags = [false, true, true, false, true, false, false];
    for (index, (authenticated, scopes, _permissions, server, scope, _)) in cases.iter().enumerate() {
        let session = SessionGrant {
            authenticated: *authenticated,
            scopes,
            permissions: permissions_cases[index],
            server_update_scope: *server,
        };
        assert_eq!(session_grants_scope(&session, scope), flags[index], "{scope}");
    }
}
