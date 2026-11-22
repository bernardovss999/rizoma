// `20` é maior que `9`, e o pré-lançamento fica atrás da versão estável.
use crate::contratos::semver::{compare_semver_versions, normalize_semver_version, parse_semver, satisfies_semver_range};

#[test]
fn faixa_e_pre_lancamento() {
    let range = "^22.16 || ^23.11 || >=24.10";
    assert!(satisfies_semver_range("22.16.0", range));
    assert!(satisfies_semver_range("23.11.1", range));
    assert!(satisfies_semver_range("24.10.0", range));
    assert!(!satisfies_semver_range("22.15.9", range));
    assert!(!satisfies_semver_range("23.10.9", range));
    assert!(!satisfies_semver_range("24.9.9", range));
    assert_eq!(normalize_semver_version("20"), "20.0.0");
    assert_eq!(normalize_semver_version("v18"), "v18.0.0");
    assert_eq!(normalize_semver_version("20-rc.1"), "20.0.0-rc.1");
    let parsed = parse_semver("20").unwrap();
    assert_eq!((parsed.major, parsed.minor, parsed.patch, parsed.prerelease.len()), (20, 0, 0, 0));
    assert!(compare_semver_versions("20", "9") > 0);
    assert_eq!(compare_semver_versions("18", "18.0.0"), 0);
    assert!(compare_semver_versions("1.0.0-Z", "1.0.0-a") < 0);
    assert!(compare_semver_versions("1.0.0-alpha-1", "1.0.0-alpha1") < 0);
    assert!(compare_semver_versions("1.0.0-9007199254740992", "1.0.0-9007199254740993") < 0);
    assert!(compare_semver_versions("2.1.111-beta.1", "2.1.111") < 0);
    assert_eq!(parse_semver("1.2.3-alpha-1.2").unwrap().prerelease, vec!["alpha-1", "2"]);
    assert_eq!(parse_semver("1.2.3-x-y-z.--").unwrap().prerelease, vec!["x-y-z", "--"]);
    assert!(compare_semver_versions("1.2.3-alpha-1.2", "1.2.3-alpha-1.10") < 0);
    assert_eq!(compare_semver_versions("1.2.3-alpha.1+build-2", "1.2.3-alpha.1+build-3"), 0);
    assert!(satisfies_semver_range("24.9.0", ">=24.0 <24.10"));
    assert!(!satisfies_semver_range("24.10.0", ">=24.0 <24.10"));
    for gap in [" ", "\t", "\n"] {
        assert!(satisfies_semver_range("24.9.0", &format!(">={gap}24.0 <{gap}24.10")));
        assert!(satisfies_semver_range("22.16.0", &format!("^{gap}22.16 || >={gap}24.10")));
    }
    assert!(satisfies_semver_range("0.5.0", "^0"));
    assert!(satisfies_semver_range("0.0.4", "^0.0"));
    assert!(!satisfies_semver_range("1.0.0", "^0"));
    assert!(!satisfies_semver_range("0.1.0", "^0.0"));
    assert!(satisfies_semver_range("0.2.9", "^0.2.3"));
    assert!(!satisfies_semver_range("0.3.0", "^0.2.3"));
    assert!(satisfies_semver_range("0.0.3", "^0.0.3"));
    assert!(!satisfies_semver_range("0.0.4", "^0.0.3"));
    assert!(satisfies_semver_range("0.0.0", "^0.0.0"));
    assert!(!satisfies_semver_range("0.0.1", "^0.0.0"));
}
