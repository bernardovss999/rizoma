// Política gerida na máquina: perfil do macOS (com e sem invólucro Forced), arquivo, valor Policy do registro, modelo da Política de Grupo, duas fontes recusadas e leitor real do registro do Windows (porte de managedPolicyFile.test.ts).
use crate::contratos::politica_arquivo::*;
use serde_json::{json, Value};
use std::collections::HashMap;

const POLICY: &str = r#"{"schemaVersion":1,"organization":"Example Corp"}"#;

struct Falso {
    chaves: Result<HashMap<String, ChaveRegistro>, ErroRegistro>,
}

impl RegistroWindows for Falso {
    fn read_machine_key(&self, subkey: &str) -> Result<Option<ChaveRegistro>, ErroRegistro> {
        let resto = subkey.get(WINDOWS_POLICY_SUBKEY.len() + 1..).unwrap_or("");
        match &self.chaves {
            Err(e) => Err(e.clone()),
            Ok(m) => Ok(m.get(resto).cloned()),
        }
    }
}

struct M {
    files: HashMap<String, String>,
    plutil: Option<(String, i32)>,
    reg: Falso,
}

impl Maquina for M {
    fn existe(&self, path: &str) -> Result<bool, String> {
        Ok(self.files.contains_key(path))
    }
    fn ler_texto(&self, path: &str) -> Result<String, String> {
        Ok(self.files.get(path).cloned().unwrap_or_default())
    }
    fn plutil(&self, _: &str) -> Result<(String, i32), String> {
        Ok(self.plutil.clone().unwrap_or((String::new(), 127)))
    }
    fn registro(&self) -> &dyn RegistroWindows {
        &self.reg
    }
}

fn maquina(files: &[(&str, &str)], plutil: Option<(&str, i32)>, reg: Result<HashMap<String, ChaveRegistro>, ErroRegistro>) -> M {
    M { files: files.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), plutil: plutil.map(|(s, c)| (s.to_string(), c)), reg: Falso { chaves: reg } }
}

fn read(m: &M, platform: &str) -> Option<String> {
    match read_managed_policy(m, platform, &[]) {
        Ok(found) => found.map(|(source, _)| source),
        Err(e) => Some(format!("error: {}", e.reason)),
    }
}

fn texto(n: &str, d: &str) -> ValorRegistro {
    ValorRegistro::Texto { name: n.into(), data: d.into() }
}

fn dword(n: &str, d: u32) -> ValorRegistro {
    ValorRegistro::Dword { name: n.into(), data: d }
}

fn policy_key(values: Vec<ValorRegistro>, subkeys: &[(&str, &[(&str, u32)])]) -> HashMap<String, ChaveRegistro> {
    let mut m = HashMap::new();
    m.insert(String::new(), ChaveRegistro { values, subkeys: subkeys.iter().map(|(n, _)| n.to_string()).collect() });
    for (n, caixas) in subkeys {
        m.insert(n.to_string(), ChaveRegistro { values: caixas.iter().map(|(b, d)| dword(b, *d)).collect(), subkeys: vec![] });
    }
    m
}

#[test]
fn le_perfil_do_macos_e_recusa_um_ao_lado_do_arquivo() {
    let profile = [(MACOS_MANAGED_PREFERENCES_PATH, "<binary plist>")];
    let ok = |saida: &str| maquina(&profile, Some((saida, 0)), Ok(HashMap::new()));
    assert_eq!(read(&ok(POLICY), "darwin").as_deref(), Some(MACOS_MANAGED_PREFERENCES_PATH));
    let settings: Value = serde_json::from_str(POLICY).unwrap();
    let mut manual = settings.clone();
    manual["PayloadUUID"] = json!("e8c7f49b");
    manual["_manualProfile"] = json!(true);
    assert_eq!(read(&ok(&manual.to_string()), "darwin").as_deref(), Some(MACOS_MANAGED_PREFERENCES_PATH));
    assert_eq!(read(&ok(&json!({"Forced": [{"mcx_preference_settings": settings}]}).to_string()), "darwin").as_deref(), Some(MACOS_MANAGED_PREFERENCES_PATH));
    for ambiguo in [
        json!({"Forced": [{"mcx_preference_settings": settings}], "limits": {"telemetry": false}}),
        json!({"Forced": [{"mcx_preference_settings": settings}, {"mcx_preference_settings": settings}]}),
    ] {
        assert!(read(&ok(&ambiguo.to_string()), "darwin").unwrap().contains("does not match the policy schema"));
    }
    let file = maquina(&[(managed_policy_path("darwin"), POLICY)], None, Ok(HashMap::new()));
    assert_eq!(read(&file, "darwin").as_deref(), Some(managed_policy_path("darwin")));
    let typo = json!({"schemaVersion": 1, "organization": "Example Corp", "limits": {"maxRuntimeMod": "auto"}}).to_string();
    let m = maquina(&[(managed_policy_path("darwin"), &typo)], None, Ok(HashMap::new()));
    assert!(read(&m, "darwin").unwrap().contains(r#"["limits"]["maxRuntimeMod"]"#));
    assert_eq!(read(&maquina(&[], None, Ok(HashMap::new())), "darwin"), None);
    let ambos = maquina(&[profile[0], (managed_policy_path("darwin"), POLICY)], Some((POLICY, 0)), Ok(HashMap::new()));
    assert!(read(&ambos, "darwin").unwrap().contains("deploy the policy one way"));
    // Um perfil que o plutil não converte falha fechado, não vira "sem política".
    assert!(read(&maquina(&profile, Some(("", 1)), Ok(HashMap::new())), "darwin").unwrap().contains("cannot be read"));
}

#[test]
fn valor_policy_do_registro_e_so_chave_ausente_e_sem_politica() {
    let file = [(managed_policy_path("win32"), POLICY)];
    let win = |files: &[(&str, &str)], reg: Result<HashMap<String, ChaveRegistro>, ErroRegistro>| read(&maquina(files, None, reg), "win32");
    let json_key = || Ok(policy_key(vec![texto("Policy", POLICY)], &[]));
    assert_eq!(win(&[], json_key()).as_deref(), Some(WINDOWS_POLICY_KEY));
    assert_eq!(win(&[], Ok(HashMap::new())), None);
    assert_eq!(win(&file, Ok(HashMap::new())).as_deref(), Some(managed_policy_path("win32")));
    assert!(win(&file, json_key()).unwrap().contains("deploy the policy one way"));
    for files in [&[][..], &file[..]] {
        assert!(win(files, Err(ErroRegistro { code: Some(5) })).unwrap().contains("the registry cannot be read (Windows error 5)"));
    }
    assert!(win(&[], Err(ErroRegistro { code: None })).unwrap().contains("cannot load its registry reader; reinstall T3 Code"));
    assert!(win(&[], Ok(policy_key(vec![ValorRegistro::Outro { name: "Policy".into() }], &[]))).unwrap().contains("its Policy value is not a string (REG_SZ)"));
    assert!(win(&[], Ok(policy_key(vec![texto("Policy", "{ not json")], &[]))).unwrap().contains("does not match the policy schema"));
    for ambos in [policy_key(vec![texto("Policy", POLICY), texto("Organization", "Example")], &[]), policy_key(vec![texto("Policy", POLICY)], &[("Clients", &[("desktop", 1)])])] {
        assert!(win(&[], Ok(ambos)).unwrap().contains("both a Policy value and Group Policy settings"));
    }
    // "Não configurado" deixa a subchave vazia para trás.
    assert_eq!(win(&[], Ok(policy_key(vec![texto("Policy", POLICY)], &[("Clients", &[])]))).as_deref(), Some(WINDOWS_POLICY_KEY));
}

fn documento(reg: HashMap<String, ChaveRegistro>) -> Value {
    match read_managed_policy(&maquina(&[], None, Ok(reg)), "win32", &["codex", "claudeAgent"]) {
        Ok(found) => found.map(|(_, d)| d).unwrap_or(Value::Null),
        Err(e) => json!(format!("error: {}", e.reason)),
    }
}

#[test]
fn monta_a_politica_dos_valores_do_modelo_da_politica_de_grupo() {
    let org = || texto("Organization", "Société 日本 ✓");
    assert_eq!(
        documento(policy_key(
            vec![
                org(),
                texto("SupportUrl", ""),
                texto("maxRuntimeMode", "auto-accept-edits"),
                dword("Telemetry", 0),
                texto("Settings", r#"{"enableAgentBrowserAccess": {"value": false, "locked": true}}"#),
                texto("UpdatesMode", "off"),
                dword("AllowNightly", 1),
                dword("Updates", 1),
                dword("Clients", 1),
                dword("AllowedDrivers", 1),
            ],
            &[("clients", &[("Desktop", 1), ("LOCAL-BROWSER", 1), ("REMOTE", 1)]), ("AllowedDrivers", &[("Codex", 1), ("CLAUDEAGENT", 1), ("UnknownDriver", 1)])],
        )),
        json!({
            "schemaVersion": 1,
            "organization": "Société 日本 ✓",
            "settings": {"enableAgentBrowserAccess": {"value": false, "locked": true}},
            "limits": {
                "maxRuntimeMode": "auto-accept-edits",
                "telemetry": false,
                "updates": {"mode": "off", "allowNightly": true},
                "clients": ["desktop", "local-browser", "remote"],
                "providers": {"allowedDrivers": ["codex", "claudeAgent", "UnknownDriver"]}
            }
        })
    );
    let desativados: &[(&str, &[(&str, u32)])] = &[("Clients", &[("desktop", 0), ("local-browser", 0), ("remote", 0)]), ("AllowedDrivers", &[("codex", 0), ("claudeAgent", 0)])];
    assert_eq!(
        documento(policy_key(vec![org(), dword("Clients", 0), dword("AllowedDrivers", 0), dword("Updates", 0), dword("AllowNightly", 0), dword("Telemetry", 0)], desativados)),
        json!({"schemaVersion": 1, "organization": "Société 日本 ✓", "limits": {"telemetry": false}})
    );
    assert_eq!(documento(policy_key(vec![dword("AllowedDrivers", 0)], &[desativados[1]])), Value::Null);
    assert_eq!(documento(policy_key(vec![], &[])), Value::Null);

    let mut aninhado = policy_key(vec![org(), dword("Clients", 1)], &[("Clients", &[("desktop", 1)])]);
    aninhado.insert("Clients".into(), ChaveRegistro { values: vec![dword("desktop", 1)], subkeys: vec!["Nested".into()] });
    let casos: Vec<(HashMap<String, ChaveRegistro>, &str)> = vec![
        (policy_key(vec![org(), dword("Telemetry", 2)], &[]), "DWORD of 0 or 1"),
        (policy_key(vec![org(), texto("MaxMode", "auto")], &[]), "not a T3 Code policy value"),
        (policy_key(vec![org()], &[("Other", &[("x", 1)])]), "Other is not a T3 Code policy key"),
        (aninhado, r"Clients\Nested is not a T3 Code policy key"),
        (policy_key(vec![org(), texto("Settings", "{")], &[]), "not valid JSON"),
        (policy_key(vec![org(), dword("Clients", 2)], &[]), "DWORD of 0 or 1"),
        (policy_key(vec![org(), dword("Clients", 1)], &[("Clients", &[("UnknownClient", 1)])]), "does not match the policy schema"),
        (policy_key(vec![org(), dword("Clients", 1)], &[("Clients", &[("desktop", 0)])]), "does not match the policy schema"),
        (policy_key(vec![dword("Organization", 1)], &[]), "Organization must be a string"),
        (policy_key(vec![ValorRegistro::Outro { name: "Organization".into() }], &[]), "Organization must be a string"),
        (policy_key(vec![texto("MaxRuntimeMode", "auto-accept-edits")], &[]), "set the Organization policy whenever another T3 Code policy is set"),
    ];
    for (reg, motivo) in casos {
        let d = documento(reg);
        assert!(d.as_str().is_some_and(|s| s.contains(motivo)), "{motivo}: {d}");
    }
}

#[test]
fn mensagem_e_caminhos_por_plataforma() {
    assert_eq!(managed_policy_path("linux"), "/etc/t3code/policy.json");
    assert_eq!(managed_policy_path("win32"), r"C:\Program Files\T3Code\policy.json");
    let e = read_managed_policy(&maquina(&[("/etc/t3code/policy.json", "{")], None, Ok(HashMap::new())), "linux", &[]).unwrap_err();
    assert_eq!(e.message(), "T3 Code cannot use the managed policy at /etc/t3code/policy.json: it is not valid JSON or does not match the policy schema. It will not start until an administrator fixes this.");
}

#[test]
fn le_a_saida_do_reg_query() {
    let saida = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\X\r\n    Name    REG_SZ    Valor com espaço\r\n    Count    REG_DWORD    0xa\r\n    Path    REG_EXPAND_SZ    %ProgramFiles%\r\n\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\X\\Sub\r\n";
    let c = ler_saida_reg("SOFTWARE\\X", saida);
    assert_eq!(c.values, vec![texto("Name", "Valor com espaço"), dword("Count", 10), ValorRegistro::Outro { name: "Path".into() }]);
    assert_eq!(c.subkeys, ["Sub"]);
}

#[cfg(windows)]
#[test]
fn lista_valores_e_subchaves_do_registro_real() {
    let r = RegistroReg;
    let versao = r.read_machine_key(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").unwrap().unwrap();
    let valor = |n: &str| versao.values.iter().find(|v| v.name() == n).cloned();
    assert!(matches!(valor("ProductName"), Some(ValorRegistro::Texto { data, .. }) if data.contains("Windows")));
    assert!(matches!(valor("CurrentMajorVersionNumber"), Some(ValorRegistro::Dword { .. })));
    assert_eq!(r.read_machine_key(r"SOFTWARE\T3CodeNoSuchKey"), Ok(None));
    let windows = r.read_machine_key(r"SOFTWARE\Microsoft\Windows\CurrentVersion").unwrap().unwrap();
    assert!(matches!(windows.values.iter().find(|v| v.name() == "ProgramFilesPath"), Some(ValorRegistro::Outro { .. })));
    let pai = r.read_machine_key(r"SOFTWARE\Microsoft\Windows NT").unwrap().unwrap();
    assert!(pai.subkeys.iter().any(|s| s == "CurrentVersion"));
    // Sem política instalada, a máquina real não tem política nenhuma.
    let m = MaquinaLocal { registro: RegistroReg };
    assert_eq!(read_managed_policy(&m, "win32", &[]).ok().flatten().map(|(s, _)| s), None);
}

// Bug: qualquer falha do reg.exe virava "chave ausente"; com a máquina carregada a chave real sumia.
#[test]
fn falha_do_reg_so_e_ausencia_quando_o_reg_diz() {
    assert_eq!(classificar_falha_reg("ERROR: The system was unable to find the specified registry key or value."), FalhaReg::Ausente);
    assert_eq!(classificar_falha_reg("ERRO: o sistema não conseguiu localizar a chave ou o valor do Registro especificado."), FalhaReg::Ausente);
    assert_eq!(classificar_falha_reg("ERROR: Access is denied."), FalhaReg::Negado);
    assert_eq!(classificar_falha_reg("ERRO: Acesso negado."), FalhaReg::Negado);
    assert_eq!(classificar_falha_reg(""), FalhaReg::Desconhecida);
}
