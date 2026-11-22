//! Segue o alvo de um link sem trocar o link por um rename (`symlink.ts`).

pub const MAX_SYMLINK_HOPS: usize = 40;

pub enum LinkRead {
    NotLink,
    Target(String),
    Failed,
}

pub fn follow_symlink(start: &str, read_link: impl Fn(&str) -> LinkRead, real_dir: impl Fn(&str) -> String) -> Option<String> {
    let mut current = start.to_owned();
    for _ in 0..=MAX_SYMLINK_HOPS {
        match read_link(&current) {
            LinkRead::NotLink => return Some(current),
            LinkRead::Failed => return None,
            LinkRead::Target(target) => {
                let parent = parent_of(&current);
                let directory = real_dir(&parent);
                current = join_resolved(&directory, &target);
            }
        }
    }
    None
}

fn parent_of(path: &str) -> String {
    let slash = path.rfind(['/', '\\']).unwrap_or(0);
    if slash == 0 {
        return if path.starts_with(['/', '\\']) { path[..1].to_owned() } else { String::new() };
    }
    path[..slash].to_owned()
}

fn join_resolved(directory: &str, target: &str) -> String {
    if target.starts_with('/') || target.starts_with('\\') || (target.len() >= 3 && target.as_bytes()[1] == b':') {
        return target.replace('\\', "/");
    }
    let directory = directory.replace('\\', "/");
    let target = target.replace('\\', "/");
    let mut parts: Vec<&str> = directory.split('/').filter(|part| !part.is_empty()).collect();
    for part in target.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            parts.pop();
        } else {
            parts.push(part);
        }
    }
    let joined = parts.join("/");
    if directory.starts_with('/') { format!("/{joined}") } else { joined }
}
