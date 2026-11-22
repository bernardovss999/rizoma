// Perfil com id embutido não substitui o padrão, e um anônimo da pessoa vira persistente.
use crate::contratos::navegador::{
    built_in_browser_profiles, resolve_browser_profiles, BrowserProfile, DEFAULT_BROWSER_PROFILE_ID,
    INCOGNITO_BROWSER_PROFILE_ID,
};

#[test]
fn perfil_anonimo_customizado_vira_persistente() {
    let work = BrowserProfile {
        id: "profile-work".into(),
        name: "Work".into(),
        kind: "persistent".into(),
    };
    let resolved = resolve_browser_profiles(&[
        BrowserProfile {
            id: DEFAULT_BROWSER_PROFILE_ID.into(),
            name: "Hijacked".into(),
            kind: "persistent".into(),
        },
        BrowserProfile {
            id: INCOGNITO_BROWSER_PROFILE_ID.into(),
            name: "Not incognito".into(),
            kind: "persistent".into(),
        },
        work.clone(),
    ]);
    let mut expected = built_in_browser_profiles();
    expected.push(work);
    assert_eq!(resolved, expected);

    let custom = resolve_browser_profiles(&[BrowserProfile {
        id: "throwaway".into(),
        name: "Throwaway".into(),
        kind: "incognito".into(),
    }]);
    assert_eq!(custom.iter().find(|profile| profile.id == "throwaway").map(|profile| profile.kind.as_str()), Some("persistent"));
}
