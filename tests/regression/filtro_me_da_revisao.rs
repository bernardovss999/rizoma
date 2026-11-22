// `me` no filtro de autor da revisão é a conta do host; sem conta, o texto fica literal.
use crate::contratos::revisao::resolve_pull_request_author_filter;

#[test]
fn filtro_me_da_revisao() {
    assert_eq!(resolve_pull_request_author_filter("me", Some("bilal")), "bilal");
    assert_eq!(resolve_pull_request_author_filter(" @Me ", Some("bilal")), "bilal");
    assert_eq!(resolve_pull_request_author_filter("me", None), "me");
    assert_eq!(resolve_pull_request_author_filter("@me", Some(" ")), "@me");
    assert_eq!(resolve_pull_request_author_filter(" ana ", Some("bilal")), "ana");
    assert_eq!(resolve_pull_request_author_filter("meredith", Some("bilal")), "meredith");
}
