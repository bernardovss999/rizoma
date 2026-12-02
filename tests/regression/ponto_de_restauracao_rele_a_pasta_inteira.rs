// Bug: cada ponto de restauração passava todos os arquivos da pasta pelo git de novo (índice temporário sem nada); no
// vault do Drive, com 8.823 arquivos fora do git, o `git add -A` não voltava e o turno do modo Criar não começava.
use super::*;
use std::time::SystemTime;

/// Repositório em que cada arquivo `.dat` que o git lê passa por um filtro que anota uma linha em `contador`.
fn repo_que_conta_leituras() -> (PathBuf, PathBuf) {
    let nanos = SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("rizoma-ponto-leituras-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"], None).unwrap();
    let contador = dir.join(".git").join("leituras.txt");
    let filtro = format!("echo x >> '{}'; cat", contador.to_string_lossy().replace('\\', "/"));
    git(&dir, &["config", "filter.conta.clean", &filtro], None).unwrap();
    git(&dir, &["config", "filter.conta.required", "true"], None).unwrap();
    git(&dir, &["config", "core.hooksPath", if cfg!(windows) { "NUL" } else { "/dev/null" }], None).unwrap();
    git(&dir, &["config", "commit.gpgsign", "false"], None).unwrap();
    std::fs::write(dir.join(".gitattributes"), "*.dat filter=conta\n").unwrap();
    std::fs::write(dir.join("rastreado.dat"), "no git\n").unwrap();
    git(&dir, &["add", "."], None).unwrap();
    git(&dir, &["commit", "-q", "-m", "base"], None).unwrap();
    for i in 0..5 {
        std::fs::write(dir.join(format!("solto-{i}.dat")), format!("fora do git {i}\n")).unwrap();
    }
    // Datas no passado: nenhum arquivo fica com a mesma hora do índice (o git relê esses de propósito).
    for nome in ["rastreado.dat", ".gitattributes", "solto-0.dat", "solto-1.dat", "solto-2.dat", "solto-3.dat", "solto-4.dat"] {
        envelhecer(&dir.join(nome), 3600);
    }
    let _ = std::fs::remove_file(&contador);
    (dir, contador)
}

fn envelhecer(arquivo: &Path, segundos: u64) {
    let f = std::fs::File::options().write(true).open(arquivo).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(segundos)).unwrap();
}

fn leituras(contador: &Path) -> usize {
    let n = std::fs::read_to_string(contador).map(|s| s.lines().count()).unwrap_or(0);
    let _ = std::fs::remove_file(contador);
    n
}

#[test]
fn segundo_ponto_so_passa_pelo_git_o_arquivo_que_mudou() {
    let (dir, contador) = repo_que_conta_leituras();
    capture(&dir, &ref_name("leituras", 1)).unwrap().expect("é repositório");
    let lidos_no_primeiro = leituras(&contador);

    // O agente mudou um arquivo; o próximo ponto só precisa ler esse.
    std::fs::write(dir.join("solto-0.dat"), "o agente mudou este\n").unwrap();
    envelhecer(&dir.join("solto-0.dat"), 1800);
    let ponto = capture(&dir, &ref_name("leituras", 2)).unwrap().expect("é repositório");
    let lidos_no_ponto = leituras(&contador);

    // A conferência do fim do turno compara a pasta com o ponto: também só lê o que mudou depois dele.
    std::fs::write(dir.join("solto-1.dat"), "mudado depois do ponto\n").unwrap();
    envelhecer(&dir.join("solto-1.dat"), 900);
    let (diff, _) = inspect_since(&dir, &ponto, false).unwrap();
    let lidos_na_conferencia = leituras(&contador);

    let guardado = git(&dir, &["show", &format!("{ponto}:solto-0.dat")], None);
    let solto = git(&dir, &["show", &format!("{ponto}:solto-4.dat")], None);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(lidos_no_primeiro, 6, "o primeiro ponto lê todos os .dat");
    assert_eq!(guardado.as_deref(), Ok("o agente mudou este"), "o ponto guarda o arquivo como estava");
    assert_eq!(solto.as_deref(), Ok("fora do git 4"), "o ponto guarda os arquivos fora do git");
    assert!(diff.contains("solto-1.dat") && !diff.contains("solto-2.dat"), "{diff}");
    assert_eq!(lidos_no_ponto, 1, "o ponto releu arquivos que não mudaram");
    assert_eq!(lidos_na_conferencia, 1, "a conferência do turno releu arquivos que não mudaram");
}
