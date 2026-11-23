// Aba Scripts do painel direito lista os scripts do t3.json da pasta (useT3ProjectFileScripts), antes dos de package.json; t3.json inválido não lista nada.
use crate::desktop::paineis::scripts_do_projeto;

#[test]
fn scripts_do_t3_json_vem_antes_dos_do_package_json() {
    let dir = std::env::temp_dir().join(format!("rz-t3json-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t3.json"), "{ // equipe
 \"scripts\": [{ \"name\": \"Dev\", \"command\": \"pnpm dev\", },] }").unwrap();
    std::fs::write(dir.join("package.json"), r#"{"scripts":{"build":"tsc"}}"#).unwrap();
    let nomes: Vec<(String, String)> = scripts_do_projeto(&dir).into_iter().map(|s| (s.nome, s.comando)).collect();
    assert_eq!(nomes, [("Dev".to_string(), "pnpm dev".to_string()), ("build".to_string(), "npm run build".to_string())]);
    std::fs::write(dir.join("t3.json"), "{ nada").unwrap();
    assert_eq!(scripts_do_projeto(&dir).len(), 1, "t3.json inválido não lista nada");
    let _ = std::fs::remove_dir_all(&dir);
}
