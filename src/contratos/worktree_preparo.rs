//! Preparo da worktree antes do agente.
//! Espelha `packages/contracts/src/worktreeSetup.ts`.
//! A ordem das etapas é fixa. Texto livre é cortado antes de publicar.

pub const STAGE_ORDER: &[&str] = &["fetch", "checkout", "submodules", "setup-script", "agent"];
pub const DETAIL_MAX: usize = 200;
pub const TAIL_LINE_MAX: usize = 400;
pub const ERROR_MAX: usize = 1000;

pub fn worktree_setup_stage_label(id: &str) -> Option<&'static str> {
    Some(match id {
        "fetch" => "Fetch base branch",
        "checkout" => "Check out files",
        "submodules" => "Init submodules",
        "setup-script" => "Run setup script",
        "agent" => "Start agent",
        _ => return None,
    })
}

fn clamp_utf16(value: &str, max: usize) -> String {
    let units: Vec<u16> = value.encode_utf16().take(max).collect();
    let mut end = units.len();
    if end == max && end > 0 && (0xD800..=0xDBFF).contains(&units[end - 1]) {
        end -= 1;
    }
    String::from_utf16_lossy(&units[..end])
}

pub fn clamp_worktree_detail(value: &str) -> String {
    clamp_utf16(value, DETAIL_MAX)
}

pub fn clamp_worktree_tail_line(value: &str) -> String {
    clamp_utf16(value, TAIL_LINE_MAX)
}

pub fn clamp_worktree_error(value: &str) -> String {
    clamp_utf16(value, ERROR_MAX)
}
