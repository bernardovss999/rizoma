//! Node no PATH e como o processo se reinvoca (`nodeRuntime.ts`).

pub const NODE_FEATURES: &[&str] = &["Local device support", "Device automation", "Antigravity", "Antigravity sign-in"];

pub fn node_runtime_unavailable_message(feature: &str) -> String {
    format!("{feature} requires Node.js. Install Node.js and make sure node is on PATH, then retry.")
}

pub struct SelfInvocation {
    pub command: String,
    pub entrypoint: Option<String>,
}

pub fn resolve_self_invocation(command: &str, is_executable: bool, argv: &[String], make_absolute: impl Fn(&str) -> String) -> SelfInvocation {
    if is_executable {
        return SelfInvocation { command: command.to_owned(), entrypoint: None };
    }
    SelfInvocation {
        command: command.to_owned(),
        entrypoint: argv.get(1).map(|entry| make_absolute(entry)),
    }
}

pub fn self_invocation_args(invocation: &SelfInvocation, args: &[String]) -> Vec<String> {
    match &invocation.entrypoint {
        None => args.to_vec(),
        Some(entry) => {
            let mut out = Vec::with_capacity(args.len() + 1);
            out.push(entry.clone());
            out.extend(args.iter().cloned());
            out
        }
    }
}

pub struct NodeProbe {
    pub host_executable: String,
    pub packaged: bool,
    pub resolved_node: Option<String>,
    pub node_real: Option<String>,
    pub host_dev: Option<u64>,
    pub host_ino: Option<u64>,
    pub node_dev: Option<u64>,
    pub node_ino: Option<u64>,
}

pub fn resolve_node_executable(feature: &str, probe: &NodeProbe) -> Result<String, String> {
    if !probe.packaged {
        return Ok(probe.host_executable.clone());
    }
    let Some(node_path) = probe.resolved_node.clone() else {
        return Err(node_runtime_unavailable_message(feature));
    };
    let Some(real) = probe.node_real.as_deref() else {
        return Err(node_runtime_unavailable_message(feature));
    };
    if real == probe.host_executable {
        return Err(node_runtime_unavailable_message(feature));
    }
    if let (Some(host_dev), Some(node_dev), Some(host_ino), Some(node_ino)) = (probe.host_dev, probe.node_dev, probe.host_ino, probe.node_ino) {
        if host_dev == node_dev && host_ino > 0 && host_ino == node_ino {
            return Err(node_runtime_unavailable_message(feature));
        }
    }
    Ok(node_path)
}
