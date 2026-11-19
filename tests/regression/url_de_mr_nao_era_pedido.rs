// O endereço de um merge request do GitLab era descartado porque `pr_url` só aceitava `/pull/`.
#[test]
fn url_de_mr_do_gitlab_conta_como_pedido() {
    let url = "https://gitlab.com/grupo/projeto/-/merge_requests/42";
    assert_eq!(crate::gitops::pr_url(url).as_deref(), Some(url));
    assert_eq!(
        crate::gitops::pr_url("https://dev.azure.com/o/p/_git/r/pullrequest/9").as_deref(),
        Some("https://dev.azure.com/o/p/_git/r/pullrequest/9"),
    );
}
