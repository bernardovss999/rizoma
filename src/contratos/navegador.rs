//! Perfis de navegador. Espelha `packages/contracts/src/browserProfile.ts`.

pub const DEFAULT_BROWSER_PROFILE_ID: &str = "default";
pub const INCOGNITO_BROWSER_PROFILE_ID: &str = "incognito";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserProfile {
    pub id: String,
    pub name: String,
    pub kind: String,
}

pub fn built_in_browser_profiles() -> Vec<BrowserProfile> {
    vec![
        BrowserProfile {
            id: DEFAULT_BROWSER_PROFILE_ID.into(),
            name: "Default".into(),
            kind: "persistent".into(),
        },
        BrowserProfile {
            id: INCOGNITO_BROWSER_PROFILE_ID.into(),
            name: "Incognito".into(),
            kind: "incognito".into(),
        },
    ]
}

/// Só o id embutido `incognito` fica efêmero. Um perfil da pessoa com o mesmo id é descartado.
pub fn resolve_browser_profiles(user_profiles: &[BrowserProfile]) -> Vec<BrowserProfile> {
    let mut resolved = built_in_browser_profiles();
    let mut seen: Vec<String> = resolved.iter().map(|profile| profile.id.clone()).collect();
    for profile in user_profiles {
        if seen.iter().any(|id| id == &profile.id) {
            continue;
        }
        seen.push(profile.id.clone());
        let mut profile = profile.clone();
        if profile.kind != "persistent" {
            profile.kind = "persistent".into();
        }
        resolved.push(profile);
    }
    resolved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_embutido_nao_e_substituido_e_anonimo_customizado_vira_persistente() {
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
        assert_eq!(
            custom.iter().find(|profile| profile.id == "throwaway"),
            Some(&BrowserProfile {
                id: "throwaway".into(),
                name: "Throwaway".into(),
                kind: "persistent".into(),
            })
        );
    }
}
