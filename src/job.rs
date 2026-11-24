//! Job Object do Windows para os CLIs filhos (Claude, Codex…).
//!
//! Todo CLI aberto pelo Rizoma entra num job com `KILL_ON_JOB_CLOSE`: se o processo que o abriu (o app ou o executor
//! do turno) morrer por qualquer motivo, o Windows encerra o CLI e os filhos dele (servidores MCP, `npm run dev`).
//! Sem isto, matar o executor deixava o `claude.exe` editando arquivos sem ninguém olhando.
//!
//! Também guarda o horário de criação do processo (`criacao`): o pid sozinho pode ser reaproveitado pelo Windows, e o
//! app só mata um CLI órfão (pelo `cli.pid` da pasta do turno) quando pid e horário ainda batem.

use std::process::Child;

/// Coloca o processo no job do Rizoma. Falha em silêncio (o job é uma segurança a mais, não uma exigência).
pub fn adotar(child: &Child) -> bool {
    #[cfg(windows)]
    {
        win::adotar(child)
    }
    #[cfg(not(windows))]
    {
        let _ = child;
        false
    }
}

/// Horário de criação do processo (FILETIME), ou `None` se o processo não existe mais.
pub fn criacao(pid: u32) -> Option<u64> {
    #[cfg(windows)]
    {
        win::criacao(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// O texto gravado em `cli.pid`: `<pid> <criação>`.
pub fn registro(pid: u32) -> String {
    format!("{pid} {}", criacao(pid).unwrap_or(0))
}

/// Lê o `cli.pid` e confere se ainda é o mesmo processo (mesmo pid e mesmo horário de criação).
pub fn ainda_e_o_mesmo(registro: &str) -> Option<u32> {
    let mut partes = registro.split_whitespace();
    let pid: u32 = partes.next()?.parse().ok()?;
    let criado: u64 = partes.next()?.parse().ok()?;
    if criado == 0 {
        return None;
    }
    (criacao(pid)? == criado).then_some(pid)
}

#[cfg(windows)]
mod win {
    use std::{
        ffi::c_void,
        os::windows::io::AsRawHandle,
        process::Child,
        sync::OnceLock,
    };

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimit {
        per_process_user_time: i64,
        per_job_user_time: i64,
        flags: u32,
        min_working_set: usize,
        max_working_set: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        contagens: [u64; 6],
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimit {
        basic: BasicLimit,
        io: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory: usize,
        peak_job_memory: usize,
    }

    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *mut c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(job: *mut c_void, class: i32, info: *mut c_void, len: u32) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetProcessTimes(process: *mut c_void, creation: *mut u64, exit: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    /// O handle do job (guardado como número): fica aberto até o fim do processo, que é quando o Windows o fecha e
    /// encerra os CLIs.
    static JOB: OnceLock<usize> = OnceLock::new();

    fn job() -> Option<*mut c_void> {
        let handle = *JOB.get_or_init(|| {
            // SAFETY: chamadas diretas da API do Windows; a estrutura tem o layout de JOBOBJECT_EXTENDED_LIMIT_INFORMATION.
            unsafe {
                let job = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
                if job.is_null() {
                    return 0;
                }
                let mut info = ExtendedLimit::default();
                info.basic.flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    job,
                    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                    (&raw mut info).cast(),
                    std::mem::size_of::<ExtendedLimit>() as u32,
                );
                if ok == 0 {
                    CloseHandle(job);
                    return 0;
                }
                job as usize
            }
        });
        (handle != 0).then_some(handle as *mut c_void)
    }

    pub fn adotar(child: &Child) -> bool {
        let Some(job) = job() else { return false };
        // SAFETY: o handle do filho é válido enquanto `child` existe.
        unsafe { AssignProcessToJobObject(job, child.as_raw_handle()) != 0 }
    }

    pub fn criacao(pid: u32) -> Option<u64> {
        // SAFETY: o handle aberto é sempre fechado; as saídas são inteiros locais.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let (mut criado, mut fim, mut kernel, mut usuario) = (0u64, 0u64, 0u64, 0u64);
            let ok = GetProcessTimes(handle, &mut criado, &mut fim, &mut kernel, &mut usuario);
            CloseHandle(handle);
            // Um processo que já saiu ainda abre, mas com o horário de saída preenchido.
            (ok != 0 && fim == 0).then_some(criado)
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn registro_de_processo_que_nao_existe_nao_vale() {
        assert_eq!(ainda_e_o_mesmo("4000000000 123"), None);
        assert_eq!(ainda_e_o_mesmo("lixo"), None);
        assert_eq!(ainda_e_o_mesmo("12 0"), None);
    }

    #[cfg(windows)]
    #[test]
    fn registro_do_proprio_processo_confere() {
        let texto = registro(std::process::id());
        assert_eq!(ainda_e_o_mesmo(&texto), Some(std::process::id()));
        // Mesmo pid com outro horário de criação: o pid foi reaproveitado, não é o mesmo processo.
        assert_eq!(ainda_e_o_mesmo(&format!("{} 1", std::process::id())), None);
    }

    #[cfg(windows)]
    #[test]
    fn filho_encerra_quando_o_job_fecha() {
        // O job vive até o fim do processo de teste, então só conferimos que o filho entra nele.
        let mut filho = std::process::Command::new("cmd").args(["/C", "ping -n 30 127.0.0.1 > NUL"]).spawn().unwrap();
        assert!(adotar(&filho));
        let _ = filho.kill();
        let _ = filho.wait();
    }
}
