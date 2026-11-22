// `$100` continua preço; `$design` casa a primeira habilidade com esse nome.
use crate::contratos::habilidades_inline::{format_provider_skill_display_name, match_inline_skills};

#[test]
fn token_de_habilidade_preserva_o_deslocamento() {
    assert_eq!(format_provider_skill_display_name("gh-fix-ci", Some(" Fix CI ")), "Fix CI");
    assert_eq!(format_provider_skill_display_name("DesignSync", None), "DesignSync");
    let skills = [("design", "Design"), ("design", "Other"), ("pdf:pdf", "pdf:pdf")];
    let matches = match_inline_skills(
        "Use $design then $missing and $pdf:pdf, $pdf:pdf $design",
        &skills,
        |skill| skill.0,
    );
    let found: Vec<_> = matches.iter().map(|item| (item.start, item.end, item.skill.1, item.raw_text.as_str())).collect();
    assert_eq!(
        found,
        vec![(4, 11, "Design", "$design"), (40, 48, "pdf:pdf", "$pdf:pdf"), (49, 56, "Design", "$design")]
    );
    assert!(match_inline_skills("custa $100 hoje", &skills, |skill| skill.0).is_empty());
}
