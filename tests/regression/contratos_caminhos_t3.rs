// Ajudantes de caminho: compartilhamento do WSL, dois-pontos literais no nome, raiz de unidade nua, nome de pasta de projeto novo (porte do path.test.ts).
use crate::contratos::caminhos::*;

#[test]
fn reconhece_compartilhamentos_do_wsl_e_nada_mais() {
    assert!(is_wsl_share_path(r"\\wsl.localhost\Ubuntu\home"));
    assert!(is_wsl_share_path(r"\\wsl$\Ubuntu"));
    assert!(is_wsl_share_path(" //WSL.LOCALHOST/Ubuntu/home"));
    assert!(is_wsl_share_path(r"\\?\UNC\wsl.localhost\Ubuntu\repo"));
    assert!(is_wsl_share_path(r"\\.\UNC\wsl$\Ubuntu\repo"));
    assert!(!is_wsl_share_path(r"\\?\C:\work\repo"));
    assert!(!is_wsl_share_path(r"\\wslserver\share"));
    assert!(!is_wsl_share_path(r"\\fileserver\wsl.localhost"));
    assert!(!is_wsl_share_path(r"C:\work\repo"));
}

#[test]
fn dois_pontos_literais_ficam_no_nome() {
    assert_eq!(resolve_workspace_file_path("report:123", "/workspace"), "/workspace/report:123");
    assert_eq!(resolve_workspace_file_path("src/file", r"C:\Workspace\"), r"C:\Workspace\src\file");
    assert_eq!(resolve_workspace_file_path("~/report:123", "/workspace"), "~/report:123");
}

#[test]
fn raiz_de_unidade_nua_e_igual_a_com_barra() {
    assert_eq!(normalize_project_path_for_dispatch("C:"), r"C:\");
    assert_eq!(normalize_project_path_for_comparison("C:"), r"c:\");
    assert_eq!(normalize_project_path_for_comparison("C:"), normalize_project_path_for_comparison(r"C:\"));
    assert_eq!(normalize_project_path_for_comparison("C:"), normalize_project_path_for_comparison("C:/"));
    assert_eq!(normalize_project_path_for_dispatch(r"C:\repo\"), r"C:\repo");
}

#[test]
fn nome_da_pasta_de_projeto_novo() {
    assert_eq!(new_project_folder_name("Pinball Stats"), "pinball-stats");
    assert_eq!(new_project_folder_name("  Café & Crème!  "), "cafe-creme");
    assert_eq!(new_project_folder_name("Đặt tên dự án"), "dat-ten-du-an");
    assert_eq!(new_project_folder_name("Straßenbahn GROẞ"), "strassenbahn-gross");
    assert_eq!(new_project_folder_name("Łódź sklep"), "lodz-sklep");
    assert_eq!(new_project_folder_name("Øl på Þingvellir ı"), "ol-pa-thingvellir-i");
    assert_eq!(new_project_folder_name("Aŉa"), "ana");
    assert_eq!(new_project_folder_name("../../etc"), "etc");
    assert_eq!(new_project_folder_name("🎱🎱"), "project");
    assert_eq!(new_project_folder_name(&format!("{} b", "a".repeat(63))), "a".repeat(63));
    assert_eq!(new_project_folder_name("Con"), "con-project");
    assert_eq!(new_project_folder_name("LPT1"), "lpt1-project");
    assert_eq!(new_project_folder_name("console"), "console");
}

#[test]
fn caminho_relativo_ao_workspace_compara_caixa_so_no_windows() {
    assert_eq!(workspace_relative_file_path("/Repo/Project/src/main.ts", Some("/repo/project")), None);
    assert_eq!(workspace_relative_file_path("C:/USERS/mike/t3code/main.ts", Some("c:/users/MIKE/t3code")).as_deref(), Some("main.ts"));
}
