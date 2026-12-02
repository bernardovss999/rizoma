//! Pontos de restauração por turno, no git, sem tocar no índice nem nos commits da pessoa.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem: `apps/server/src/orchestration-v2/CheckpointService.ts` (refs próprias que o `gc` não apaga) e
//! `apps/server/src/vcs/GitVcsDriver.ts` (captura com um `GIT_INDEX_FILE` temporário: `read-tree HEAD`, `add -A`,
//! `write-tree`, `commit-tree`, `update-ref`; a restauração volta a pasta à árvore do ponto e tira o que surgiu depois).
//!
//! Diferença do t3code: a restauração aqui não usa `--staged` nem `git clean -fd` na pasta inteira. Ela volta os
//! arquivos do ponto e apaga só os arquivos novos que **não** estavam no ponto, então o índice da pessoa fica como
//! estava e um arquivo ignorado pelo `.gitignore` nunca é apagado.
//!
//! Outra diferença (v0.2.4): o índice temporário parte do índice do último ponto deste repositório, guardado fora da
//! pasta, e não de um `read-tree` sem datas. Assim o `git add -A` só relê o arquivo cuja data ou tamanho mudou. Antes,
//! cada turno relia a pasta inteira; no vault do Drive (8.823 arquivos fora do git) o turno do modo Criar não começava.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

const REF_PREFIX: &str = "refs/rizoma/checkpoints";

fn git(cwd: &Path, args: &[&str], index: Option<&Path>) -> Result<String, String> {
    git_output(cwd, args, index).map(|output| output.trim().to_owned())
}

fn git_output(cwd: &Path, args: &[&str], index: Option<&Path>) -> Result<String, String> {
    git_com_prazo(cwd, args, index, None)
}

fn git_com_prazo(cwd: &Path, args: &[&str], index: Option<&Path>, prazo_fixo: Option<Duration>) -> Result<String, String> {
    let mut command = Command::new("git");
    command.args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // identidade fixa: o commit do ponto não pode falhar numa máquina sem user.name
    for (k, v) in [("GIT_AUTHOR_NAME", "Rizoma"), ("GIT_AUTHOR_EMAIL", "rizoma@local"), ("GIT_COMMITTER_NAME", "Rizoma"), ("GIT_COMMITTER_EMAIL", "rizoma@local")] {
        command.env(k, v);
    }
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    let prazo = prazo_fixo.unwrap_or_else(|| prazo_de(args));
    let (codigo, output, error) = crate::gitops::rodar_com_prazo(command, "git", None, prazo)?;
    if codigo == 0 {
        Ok(output)
    } else {
        Err([error.trim(), output.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"))
    }
}

/// `git add -A` numa pasta do Drive pode não voltar: sem prazo o turno Criar fica mudo. Escrever a pasta de volta
/// (desfazer) ganha o prazo longo, para não parar no meio.
fn prazo_de(args: &[&str]) -> Duration {
    match args.first() {
        Some(&"checkout-index") => crate::gitops::PRAZO_LONGO,
        Some(&("add" | "diff")) => crate::gitops::PRAZO_PADRAO,
        _ => Duration::from_secs(30),
    }
}

fn temp_index() -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    std::env::temp_dir().join(format!("rizoma-index-{}-{nanos}", std::process::id()))
}

/// Onde fica o índice do último ponto do repositório `top`: fora da pasta (que pode estar no Drive), na pasta local do
/// Rizoma. Nos testes, dentro do `.git` do repositório de teste, que some com ele.
fn indice_guardado(top: &Path) -> Option<PathBuf> {
    if cfg!(test) {
        return Some(top.join(".git").join("rizoma-ponto.index"));
    }
    let raiz = match std::env::var_os("RIZOMA_LOCAL_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Rizoma").join("desktop"),
    };
    let chave = top.to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    Some(raiz.join("pontos").join(format!("{chave:016x}.index")))
}

/// Copia o índice mantendo a data de modificação: o git compara a data do índice com a dos arquivos para saber quais
/// reler mesmo com a mesma data ("racy git"). Uma cópia com data nova faria ele confiar num arquivo que mudou.
fn copiar_indice(de: &Path, para: &Path) -> std::io::Result<()> {
    let data = std::fs::metadata(de)?.modified()?;
    std::fs::copy(de, para)?;
    std::fs::File::options().write(true).open(para)?.set_modified(data)
}

/// Guarda o índice do ponto que deu certo. Troca o arquivo de uma vez: o executor do turno, em outro processo, nunca
/// lê um índice pela metade.
fn guardar_indice(index: &Path, guardado: &Path) {
    if let Some(pasta) = guardado.parent() {
        let _ = std::fs::create_dir_all(pasta);
    }
    if std::fs::rename(index, guardado).is_ok() {
        return;
    }
    let parcial = guardado.with_extension(format!("parcial-{}", std::process::id()));
    if copiar_indice(index, &parcial).and_then(|()| std::fs::rename(&parcial, guardado)).is_err() {
        let _ = std::fs::remove_file(&parcial);
    }
}

/// Um ponto por vez em cada repositório: o segundo envio (Várias IAs, outra conversa) espera o primeiro e aproveita o
/// índice que ele guardou, em vez de reler a pasta do Drive ao mesmo tempo.
fn vez_do_repositorio(top: &Path) -> Arc<Mutex<()>> {
    static VEZES: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let mut vezes = VEZES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    vezes.entry(top.to_path_buf()).or_default().clone()
}

fn esperar_a_vez(vez: &Mutex<()>, espera: Duration) -> Option<std::sync::MutexGuard<'_, ()>> {
    let limite = std::time::Instant::now() + espera;
    loop {
        match vez.try_lock() {
            Ok(guarda) => return Some(guarda),
            Err(std::sync::TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) if std::time::Instant::now() < limite => std::thread::sleep(Duration::from_millis(50)),
            Err(std::sync::TryLockError::WouldBlock) => return None,
        }
    }
}

/// O nome da ref do ponto: `refs/rizoma/checkpoints/<thread>/<turno>`, só com letras, números e `-`.
pub fn ref_name(thread: &str, turn: usize) -> String {
    let clean: String = thread.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    format!("{REF_PREFIX}/{clean}/{turn}")
}

/// Guarda a pasta como está (arquivos rastreados e novos não ignorados) e devolve o commit do ponto. `None` quando a
/// pasta não é um repositório git.
pub fn capture(cwd: &Path, reference: &str) -> Result<Option<String>, String> {
    capturar(cwd, reference, None)
}

/// `capture` com um prazo próprio para a primeira pergunta ao git (os testes usam um prazo curto).
pub(crate) fn capturar(cwd: &Path, reference: &str, prazo: Option<Duration>) -> Result<Option<String>, String> {
    capturar_com(cwd, reference, prazo, ESPERA_DA_VEZ)
}

/// Quanto um ponto espera o outro ponto da mesma pasta terminar. Depois disso o turno segue sem ponto: o outro pode ser
/// o primeiro ponto de uma pasta do Drive, que leva minutos, e os gits não podem se enfileirar atrás dele.
const ESPERA_DA_VEZ: Duration = Duration::from_secs(3);

pub(crate) fn capturar_com(cwd: &Path, reference: &str, prazo: Option<Duration>, espera_da_vez: Duration) -> Result<Option<String>, String> {
    match git_com_prazo(cwd, &["rev-parse", "--is-inside-work-tree"], None, prazo) {
        Ok(dentro) if dentro.trim() == "true" => {}
        // O git que não respondeu não é o mesmo que uma pasta sem git: a conversa precisa dizer.
        Err(error) if error.contains("demorou demais") => return Err(error),
        _ => return Ok(None),
    }
    let top = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"], None)?);
    let vez = vez_do_repositorio(&top);
    let _vez = esperar_a_vez(&vez, espera_da_vez).ok_or("o ponto anterior desta pasta ainda está sendo guardado (pasta grande ou no Google Drive).")?;
    let head = git(&top, &["rev-parse", "--verify", "-q", "HEAD"], None).ok().filter(|h| !h.is_empty());
    // O turno não espera este git além de alguns segundos (`ESPERA_DO_PONTO`); o prazo longo deixa o primeiro ponto
    // de uma pasta grande terminar em segundo plano e guardar o índice para os próximos.
    with_working_index(&top, head.as_deref(), crate::gitops::PRAZO_LONGO, |index| {
        let tree = git(&top, &["write-tree"], Some(index))?;
        let mut args = vec!["commit-tree", tree.as_str(), "-m", "Rizoma: ponto antes do turno"];
        if let Some(h) = &head {
            args.extend(["-p", h.as_str()]);
        }
        let commit = git(&top, &args, None)?;
        git(&top, &["update-ref", reference, &commit], None)?;
        Ok(Some(commit))
    })
}

/// Monta num índice temporário a pasta como está (`baseline` + `add -A`) e roda `action` nele. Parte do índice guardado
/// do último ponto quando há um; se ele não serve (repositório refeito no mesmo caminho, objeto apagado pelo `gc`),
/// recomeça do `read-tree` e relê tudo uma vez.
fn with_working_index<T>(
    top: &Path,
    baseline: Option<&str>,
    prazo_do_add: Duration,
    action: impl Fn(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let base = baseline.unwrap_or("--empty");
    let guardado = indice_guardado(top);
    if let Some(guardado) = guardado.as_deref().filter(|g| g.is_file()) {
        let index = temp_index();
        let result = copiar_indice(guardado, &index).map_err(|e| e.to_string()).and_then(|()| {
            adicionar_tudo(top, &index, prazo_do_add)?;
            igualar_a_base(top, base, &index)?;
            action(&index)
        });
        match result {
            // Prazo estourado ou arquivo em uso: relendo do zero seria pior.
            Err(error) if !error.contains("demorou demais") && !error.contains(LEITURA_PARCIAL) => {
                let _ = std::fs::remove_file(&index);
                let _ = std::fs::remove_file(guardado);
            }
            result => return terminar(result, &index, Some(guardado)),
        }
    }
    let index = temp_index();
    let result = git(top, &["read-tree", base], Some(&index)).and_then(|_| {
        adicionar_tudo(top, &index, prazo_do_add)?;
        action(&index)
    });
    terminar(result, &index, guardado.as_deref())
}

/// Guarda o índice quando o ponto saiu e também quando só alguns arquivos não puderam ser lidos: o resto já está
/// pronto para o próximo ponto. Um git que estourou o prazo não gravou índice nenhum.
fn terminar<T>(result: Result<T, String>, index: &Path, guardado: Option<&Path>) -> Result<T, String> {
    let guardar = match &result {
        Ok(_) => true,
        Err(error) => error.contains(LEITURA_PARCIAL),
    };
    if guardar
        && let Some(guardado) = guardado
        && index.is_file()
    {
        guardar_indice(index, guardado);
    }
    let _ = std::fs::remove_file(index);
    result
}

/// Início do erro de um `add` que leu a pasta mas pulou arquivos (abertos por outro programa, apagados no meio).
const LEITURA_PARCIAL: &str = "o git não conseguiu ler";

/// `git add -A` no índice temporário. `trustctime=false`: a data de criação que pastas do Drive e de rede informam não
/// é estável, e com ela o git releria arquivos que não mudaram. `safecrlf=false`: sem um aviso de CRLF por arquivo (no
/// vault, milhares). `--ignore-errors`: um arquivo em uso (o Hermes gravando um registro) não joga fora a leitura dos
/// outros; o índice parcial fica guardado e o ponto deste turno não sai.
fn adicionar_tudo(top: &Path, index: &Path, prazo: Duration) -> Result<String, String> {
    let args = ["-c", "core.trustctime=false", "-c", "core.safecrlf=false", "add", "-A", "--ignore-errors", "--", "."];
    git_com_prazo(top, &args, Some(index), Some(prazo)).map_err(|error| {
        let ilegiveis: Vec<&str> = error.lines().filter_map(|l| l.trim().strip_prefix("error: unable to index file ")).collect();
        if ilegiveis.is_empty() {
            return error;
        }
        let nomes = ilegiveis.iter().take(3).copied().collect::<Vec<_>>().join(", ");
        let resto = if ilegiveis.len() > 3 { format!(" e mais {}", ilegiveis.len() - 3) } else { String::new() };
        format!("{LEITURA_PARCIAL} {} arquivo(s), talvez abertos por outro programa: {nomes}{resto}", ilegiveis.len())
    })
}

/// Com o índice guardado como ponto de partida, deixa o índice igual ao que `read-tree <base>` + `add -A` daria: tira o
/// que o guardado trazia e hoje o `.gitignore` ignora (fora da base) e põe de volta o que a base tem e só ficou de fora
/// por ser ignorado. Sem isso, desfazer o turno mexeria num arquivo ignorado ou apagaria um rastreado.
fn igualar_a_base(top: &Path, base: &str, index: &Path) -> Result<(), String> {
    let ignorados = git_output(top, &["ls-files", "-z", "-c", "-i", "--exclude-standard"], Some(index))?;
    let ignorados: Vec<&str> = ignorados.split('\0').filter(|p| !p.is_empty()).collect();
    if !ignorados.is_empty() {
        let na_base = if base == "--empty" { String::new() } else { git_output(top, &["ls-tree", "-r", "-z", "--name-only", base], None)? };
        let na_base: HashSet<&str> = na_base.split('\0').filter(|p| !p.is_empty()).collect();
        let sobram: Vec<&str> = ignorados.into_iter().filter(|p| !na_base.contains(p)).collect();
        if !sobram.is_empty() {
            com_lista(top, index, &["rm", "-q", "-f", "--cached", "--ignore-unmatch"], &sobram)?;
        }
    }
    if base != "--empty" {
        let faltam = git_output(top, &["diff-index", "--cached", "-z", "--name-only", "--diff-filter=D", base], Some(index))?;
        let voltam: Vec<&str> = faltam.split('\0').filter(|p| !p.is_empty() && top.join(p).exists()).collect();
        if !voltam.is_empty() {
            com_lista(top, index, &["add", "-f"], &voltam)?;
        }
    }
    Ok(())
}

/// Roda `git <args>` com os caminhos por arquivo (podem ser milhares), sem curinga: `*` e `[` num nome são letras.
fn com_lista(top: &Path, index: &Path, args: &[&str], caminhos: &[&str]) -> Result<String, String> {
    let lista = temp_index().with_extension("caminhos");
    let mut conteudo = caminhos.join("\0");
    conteudo.push('\0');
    std::fs::write(&lista, conteudo).map_err(|e| e.to_string())?;
    let arquivo = format!("--pathspec-from-file={}", lista.to_string_lossy());
    let mut todos = vec!["--literal-pathspecs"];
    todos.extend_from_slice(args);
    todos.extend([arquivo.as_str(), "--pathspec-file-nul"]);
    let result = git_com_prazo(top, &todos, Some(index), Some(crate::gitops::PRAZO_PADRAO));
    let _ = std::fs::remove_file(&lista);
    result
}

/// Compara a pasta com o ponto anterior ao turno e preserva o índice real.
#[cfg(test)]
pub(crate) fn diff_since(cwd: &Path, checkpoint: &str) -> Option<String> {
    let top = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"], None).ok()?);
    with_working_index(&top, Some(checkpoint), crate::gitops::PRAZO_PADRAO, |index| {
        git_output(&top, &["diff", "--cached", "--no-color", "--no-ext-diff", "--no-textconv", checkpoint, "--"], Some(index))
    }).ok().map(crate::sessions::limit_diff)
}

/// Produz o diff e, se necessário, verifica conflitos e espaços no mesmo índice privado.
pub(crate) fn inspect_since(cwd: &Path, checkpoint: &str, check: bool) -> Result<(String, Option<Result<(), String>>), String> {
    let top = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"], None)?);
    with_working_index(&top, Some(checkpoint), crate::gitops::PRAZO_PADRAO, |index| {
        let diff = git_output(&top, &["diff", "--cached", "--no-color", "--no-ext-diff", "--no-textconv", checkpoint, "--"], Some(index))?;
        let status = check.then(|| git_output(&top, &["diff", "--cached", "--check", "--no-ext-diff", "--no-textconv", checkpoint, "--"], Some(index)).map(|_| ()));
        Ok((crate::sessions::limit_diff(diff), status))
    })
}

/// Volta a pasta ao ponto: os arquivos do ponto voltam como eram e os arquivos novos que não estavam no ponto saem.
/// Devolve quantos arquivos novos foram apagados. Arquivos ignorados pelo `.gitignore` não são tocados.
pub fn restore(cwd: &Path, commit: &str) -> Result<usize, String> {
    let top = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"], None)?);
    git(&top, &["cat-file", "-e", &format!("{commit}^{{commit}}")], None).map_err(|_| "O ponto de restauração não existe mais neste repositório.".to_string())?;
    let in_point: std::collections::HashSet<String> = git(&top, &["ls-tree", "-r", "--name-only", commit], None)?.lines().map(str::to_string).collect();
    let untracked = git(&top, &["ls-files", "--others", "--exclude-standard"], None)?;
    let mut removed = 0;
    for file in untracked.lines().filter(|f| !f.is_empty() && !in_point.contains(*f)) {
        if std::fs::remove_file(top.join(file)).is_ok() {
            removed += 1;
        }
    }
    // Arquivos rastreados que não estavam no ponto (o agente rodou `git add`) também saem do disco.
    let tracked = git(&top, &["ls-files"], None)?;
    for file in tracked.lines().filter(|f| !f.is_empty() && !in_point.contains(*f)) {
        if std::fs::remove_file(top.join(file)).is_ok() {
            removed += 1;
        }
    }
    // Escreve cada arquivo do ponto na pasta, sem passar pelo índice da pessoa.
    let index = temp_index();
    let result = (|| {
        git(&top, &["read-tree", commit], Some(&index))?;
        git(&top, &["checkout-index", "-a", "-f"], Some(&index))?;
        Ok(removed)
    })();
    let _ = std::fs::remove_file(&index);
    result
}

#[cfg(test)]
#[path = "../../tests/regression/ponto_de_restauracao_sem_resposta_do_git.rs"]
mod ponto_de_restauracao_sem_resposta_do_git;

#[cfg(test)]
#[path = "../../tests/regression/ponto_de_restauracao_rele_a_pasta_inteira.rs"]
mod ponto_de_restauracao_rele_a_pasta_inteira;

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("rizoma-ponto-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"], None).unwrap();
        std::fs::write(dir.join("a.txt"), "original\n").unwrap();
        std::fs::write(dir.join(".gitignore"), "ignorado.log\n").unwrap();
        git(&dir, &["add", "."], None).unwrap();
        git(&dir, &["commit", "-q", "-m", "base"], None).unwrap();
        dir
    }

    #[test]
    fn desfazer_o_turno_volta_a_pasta_sem_mexer_no_indice_da_pessoa() {
        let dir = repo();
        std::fs::write(dir.join("rascunho.txt"), "da pessoa, não rastreado\n").unwrap();
        std::fs::write(dir.join("ignorado.log"), "log\n").unwrap();
        std::fs::write(dir.join("a.txt"), "original\nmudança da pessoa já em stage\n").unwrap();
        git(&dir, &["add", "a.txt"], None).unwrap();
        let staged_before = git(&dir, &["diff", "--cached", "--stat"], None).unwrap();

        let point = capture(&dir, &ref_name("t20261118-0", 1)).unwrap().expect("é repositório");
        assert_eq!(git(&dir, &["rev-parse", &ref_name("t20261118-0", 1)], None).unwrap(), point, "a ref guarda o ponto");
        assert_eq!(git(&dir, &["diff", "--cached", "--stat"], None).unwrap(), staged_before, "capturar não muda o índice");

        // o turno do agente
        std::fs::write(dir.join("a.txt"), "o agente reescreveu\n").unwrap();
        std::fs::write(dir.join("novo.rs"), "fn main() {}\n").unwrap();
        std::fs::remove_file(dir.join("rascunho.txt")).unwrap();
        std::fs::write(dir.join("ignorado.log"), "log novo\n").unwrap();

        let removed = restore(&dir, &point).unwrap();
        assert_eq!(removed, 1, "só o arquivo novo do agente sai");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap().replace("\r\n", "\n"), "original\nmudança da pessoa já em stage\n");
        assert!(!dir.join("novo.rs").exists());
        assert_eq!(std::fs::read_to_string(dir.join("rascunho.txt")).unwrap().replace("\r\n", "\n"), "da pessoa, não rastreado\n", "o arquivo da pessoa volta");
        assert_eq!(std::fs::read_to_string(dir.join("ignorado.log")).unwrap(), "log novo\n", "ignorado não é tocado");
        assert_eq!(git(&dir, &["diff", "--cached", "--stat"], None).unwrap(), staged_before, "restaurar não muda o índice");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pasta_sem_git_nao_tem_ponto_e_ponto_inexistente_avisa() {
        let dir = std::env::temp_dir().join(format!("rizoma-sem-git-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // pode estar dentro de outro repositório em alguma máquina; aqui o temp não está
        if git(&dir, &["rev-parse", "--is-inside-work-tree"], None).is_err() {
            assert_eq!(capture(&dir, &ref_name("x", 1)).unwrap(), None);
        }
        let repo = repo();
        assert!(restore(&repo, "0123456789abcdef0123456789abcdef01234567").is_err());
        let _ = std::fs::remove_dir_all(&repo);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repositorio_sem_commit_tambem_tem_ponto() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("rizoma-ponto-vazio-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"], None).unwrap();
        std::fs::write(dir.join("x.txt"), "1").unwrap();
        let point = capture(&dir, &ref_name("t", 1)).unwrap().unwrap();
        std::fs::write(dir.join("x.txt"), "2").unwrap();
        std::fs::write(dir.join("y.txt"), "novo").unwrap();
        restore(&dir, &point).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("x.txt")).unwrap(), "1");
        assert!(!dir.join("y.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn envelhecer(arquivo: &Path) {
        let f = std::fs::File::options().write(true).open(arquivo).unwrap();
        f.set_modified(std::time::SystemTime::now() - Duration::from_secs(3600)).unwrap();
    }

    /// O índice guardado de um ponto anterior não muda o que o ponto novo guarda: o que passou a ser ignorado sai, e o
    /// ignorado que entrou no HEAD à força entra. Desfazer, então, não mexe no ignorado nem apaga o rastreado.
    #[test]
    fn indice_guardado_segue_o_gitignore_e_o_head_de_agora() {
        let dir = repo();
        std::fs::create_dir_all(dir.join("logs")).unwrap();
        std::fs::write(dir.join("logs").join("a.txt"), "registro\n").unwrap();
        let primeiro = capture(&dir, &ref_name("ign", 1)).unwrap().unwrap();
        let entrou = git(&dir, &["cat-file", "-e", &format!("{primeiro}:logs/a.txt")], None).is_ok();
        std::fs::write(dir.join(".gitignore"), "ignorado.log\nlogs/\n").unwrap();
        std::fs::write(dir.join("ignorado.log"), "forçado\n").unwrap();
        git(&dir, &["add", "-f", "ignorado.log", ".gitignore"], None).unwrap();
        git(&dir, &["commit", "-q", "-m", "forçado"], None).unwrap();
        let segundo = capture(&dir, &ref_name("ign", 2)).unwrap().unwrap();
        let arquivos = git(&dir, &["ls-tree", "-r", "--name-only", &segundo], None).unwrap();
        std::fs::write(dir.join("logs").join("a.txt"), "registro novo\n").unwrap();
        restore(&dir, &segundo).unwrap();
        let log = std::fs::read_to_string(dir.join("logs").join("a.txt")).unwrap();
        let forcado = dir.join("ignorado.log").exists();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(entrou, "fora do git e não ignorado: o primeiro ponto guarda");
        assert!(!arquivos.lines().any(|l| l == "logs/a.txt"), "o ignorado de agora ficou no ponto: {arquivos}");
        assert!(arquivos.lines().any(|l| l == "ignorado.log"), "o rastreado à força ficou fora do ponto: {arquivos}");
        assert_eq!(log, "registro novo\n", "desfazer mexeu num arquivo ignorado");
        assert!(forcado, "desfazer apagou um arquivo rastreado");
    }

    /// O `gc` apagou o objeto que o índice guardado cita: o ponto recomeça do zero em vez de falhar.
    #[test]
    fn indice_guardado_com_objeto_apagado_pelo_gc_nao_derruba_o_ponto() {
        let dir = repo();
        std::fs::write(dir.join("solto.txt"), "só no ponto\n").unwrap();
        for nome in ["a.txt", ".gitignore", "solto.txt"] {
            envelhecer(&dir.join(nome));
        }
        let primeiro = capture(&dir, &ref_name("gc", 1)).unwrap().unwrap();
        git(&dir, &["update-ref", "-d", &ref_name("gc", 1)], None).unwrap();
        git(&dir, &["gc", "-q", "--prune=now"], None).unwrap();
        let sumiu = git(&dir, &["cat-file", "-e", &format!("{primeiro}^{{commit}}")], None).is_err();
        let solto_sumiu = git(&dir, &["cat-file", "-e", "--", &git(&dir, &["hash-object", "solto.txt"], None).unwrap()], None).is_err();
        let ponto = capture(&dir, &ref_name("gc", 2)).unwrap().expect("é repositório");
        let solto = git(&dir, &["show", &format!("{ponto}:solto.txt")], None);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(sumiu && solto_sumiu, "o gc devia ter apagado o primeiro ponto e o arquivo solto");
        assert_eq!(solto.as_deref(), Ok("só no ponto"));
    }

    /// Com o ponto de outra conversa ainda lendo a pasta (o primeiro ponto do Drive leva minutos), o novo não entra
    /// na fila atrás dele: desiste depois da espera e o turno segue.
    #[test]
    fn ponto_com_outro_em_andamento_na_pasta_nao_fica_na_fila() {
        let dir = repo();
        let top = PathBuf::from(git(&dir, &["rev-parse", "--show-toplevel"], None).unwrap());
        let vez = vez_do_repositorio(&top);
        let ocupada = vez.lock().unwrap();
        let inicio = std::time::Instant::now();
        let enquanto_ocupada = capturar_com(&dir, &ref_name("vez", 1), None, Duration::from_millis(200));
        let levou = inicio.elapsed();
        drop(ocupada);
        let depois = capture(&dir, &ref_name("vez", 2));
        let _ = std::fs::remove_dir_all(&dir);
        let erro = enquanto_ocupada.expect_err("a pasta estava ocupada");
        assert!(erro.contains("ainda está sendo guardado"), "{erro}");
        assert!(levou < Duration::from_secs(10), "esperou {levou:?}");
        assert!(depois.unwrap().is_some(), "livre, o ponto sai");
    }

    /// Um arquivo aberto por outro programa (sem compartilhar leitura) não derruba a leitura do resto: o índice parcial
    /// fica guardado, a conversa recebe o nome do arquivo e o próximo ponto sai.
    #[cfg(windows)]
    #[test]
    fn arquivo_em_uso_nao_joga_fora_a_leitura_da_pasta() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = repo();
        for i in 0..4 {
            std::fs::write(dir.join(format!("solto-{i}.txt")), format!("solto {i}\n")).unwrap();
        }
        let preso = std::fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("solto-0.txt")).unwrap();
        let com_arquivo_preso = capture(&dir, &ref_name("uso", 1));
        drop(preso);
        let top = PathBuf::from(git(&dir, &["rev-parse", "--show-toplevel"], None).unwrap());
        let guardou = indice_guardado(&top).is_some_and(|g| g.is_file());
        let ponto = capture(&dir, &ref_name("uso", 2)).unwrap().expect("é repositório");
        let arquivos = git(&dir, &["ls-tree", "-r", "--name-only", &ponto], None).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let erro = com_arquivo_preso.expect_err("com um arquivo ilegível o ponto não está completo");
        assert!(erro.contains("solto-0.txt") && erro.contains("outro programa"), "{erro}");
        assert!(guardou, "a leitura dos outros arquivos foi jogada fora");
        for i in 0..4 {
            assert!(arquivos.lines().any(|l| l == format!("solto-{i}.txt")), "{arquivos}");
        }
    }
}
