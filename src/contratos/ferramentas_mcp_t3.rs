//! Apresentação das ferramentas MCP do T3 (T3 `packages/shared/src/t3McpToolPresentation.ts` e
//! `t3McpToolPresentationCopy.ts`): reconhece o nome da ferramenta com os prefixos de cada
//! provedor (`mcp__t3-code__`, `t3code.`, `T3 Code `, `t3-code · `, servidor por conversa do
//! OpenCode 2...), tira o sufixo "completed", resolve ferramentas de ação pelo `action` da entrada,
//! dá os quatro rótulos (ação, andamento, concluído, detalhe), o ícone, a ação de resumo e o nome
//! de exibição (traduzível; em pt-BR pela tabela abaixo).

use serde_json::Value;

/// (nome, [ação, andamento, concluído, detalhe], ícone, ação de resumo, nome de exibição)
type Linha = (&'static str, [&'static str; 4], &'static str, &'static str, &'static str);

const TOOLS: &[Linha] = &[
    ("link_pull_request", ["Link", "Linking", "Linked", "a pull request"], "pull-request", "link-pr", "Link a pull request"),
    ("link_pull_requests", ["Link", "Linking", "Linked", "pull requests"], "pull-request", "link-pr", "Link pull requests"),
    ("unlink_pull_request", ["Unlink", "Unlinking", "Unlinked", "a pull request"], "pull-request", "unlink-pr", "Unlink a pull request"),
    ("unlink_pull_requests", ["Unlink", "Unlinking", "Unlinked", "pull requests by state"], "pull-request", "unlink-pr", "Unlink pull requests by state"),
    ("list_thread_pull_requests", ["Check", "Checking", "Checked", "linked pull requests"], "pull-request", "list-prs", "Check linked pull requests"),
    ("watch_pull_request", ["Watch", "Watching", "Watching", "a pull request"], "pull-request", "watch-pr", "Watch a pull request"),
    ("unwatch_pull_request", ["Stop watching", "Unwatching", "Stopped watching", "a pull request"], "pull-request", "unwatch-pr", "Stop watching a pull request"),
    ("write_pull_request_guides", ["Write", "Writing", "Started writing", "review guides"], "pull-request", "write-pr-guides", "Write review guides"),
    ("read_pull_request_guide", ["Read", "Reading", "Read", "a review guide"], "pull-request", "read-pr-guide", "Read a review guide"),
    ("list_issues", ["List", "Listing", "Listed", "issues"], "t3-code", "list-issues", "List issues"),
    ("read_issue", ["Read", "Reading", "Read", "an issue"], "t3-code", "read-issue", "Read an issue"),
    ("create_issue", ["File", "Filing", "Filed", "an issue"], "t3-code", "create-issue", "File an issue"),
    ("comment_on_issue", ["Comment on", "Commenting on", "Commented on", "an issue"], "t3-code", "comment-issue", "Comment on an issue"),
    ("set_issue_state", ["Change", "Changing", "Changed", "an issue's state"], "t3-code", "set-issue-state", "Change an issue's state"),
    ("link_issue", ["Link", "Linking", "Linked", "an issue"], "t3-code", "link-issue", "Link an issue"),
    ("unlink_issue", ["Unlink", "Unlinking", "Unlinked", "an issue"], "t3-code", "unlink-issue", "Unlink an issue"),
    ("list_thread_issues", ["Check", "Checking", "Checked", "linked issues"], "t3-code", "list-thread-issues", "Check linked issues"),
    ("pull_request_read", ["Read", "Reading", "Read", "a pull request"], "pull-request", "read-pr", "Read a pull request"),
    ("pull_request_list", ["List", "Listing", "Listed", "pull requests"], "pull-request", "list-repo-prs", "List pull requests"),
    ("pull_request_create", ["Open", "Opening", "Opened", "a pull request"], "pull-request", "create-pr", "Open a pull request"),
    ("pull_request_update", ["Update", "Updating", "Updated", "a pull request"], "pull-request", "update-pr", "Update a pull request"),
    ("pull_request_respond", ["Respond", "Responding", "Responded", "on a pull request"], "pull-request", "respond-pr", "Respond on a pull request"),
    ("pull_request_review", ["Review", "Reviewing", "Reviewed", "a pull request"], "pull-request", "review-pr", "Review a pull request"),
    ("ci_logs", ["Read", "Reading", "Read", "CI logs"], "pull-request", "ci-logs", "Read CI logs"),
    ("ci_rerun", ["Re-run", "Re-running", "Re-ran", "CI"], "pull-request", "ci-rerun", "Re-run CI"),
    ("pull_request_merge", ["Merge", "Merging", "Merged", "a pull request"], "pull-request", "merge-pr", "Merge a pull request"),
    ("orchestrator_capabilities", ["Get", "Getting", "Got", "orchestration capabilities"], "t3-code", "capabilities", "Get orchestration capabilities"),
    ("delegate_task", ["Delegate", "Delegating", "Delegated", "a child task"], "t3-code", "delegate", "Delegate a child task"),
    ("task_status", ["Get", "Getting", "Got", "delegated task status"], "t3-code", "task-status", "Get delegated task status"),
    ("task_cancel", ["Cancel", "Canceling", "Requested cancellation of", "a delegated task"], "t3-code", "task-cancel", "Cancel a delegated task"),
    ("schedule_task", ["Schedule", "Scheduling", "Scheduled", "a task"], "t3-code", "schedule-create", "Schedule a task"),
    ("list_scheduled_tasks", ["List", "Listing", "Listed", "scheduled tasks"], "t3-code", "schedule-list", "List scheduled tasks"),
    ("update_scheduled_task", ["Update", "Updating", "Updated", "a scheduled task"], "t3-code", "schedule-update", "Update a scheduled task"),
    ("delete_scheduled_task", ["Delete", "Deleting", "Requested deletion of", "a scheduled task"], "t3-code", "schedule-delete", "Delete a scheduled task"),
    ("request_secret", ["Ask for", "Asking for", "Asked for", "a secret"], "t3-code", "secret-request", "Ask for a secret"),
    ("create_threads", ["Create", "Creating", "Created", "T3 threads"], "t3-code", "thread-create", "Create T3 threads"),
    ("t3_thread_start", ["Start", "Starting", "Started", "a T3 thread"], "t3-code", "thread-create", "Start a T3 thread"),
    ("t3_thread_list", ["List", "Listing", "Listed", "T3 threads"], "t3-code", "thread-list", "List T3 threads"),
    ("t3_thread_read", ["Read", "Reading", "Read", "a T3 thread"], "t3-code", "thread-read", "Read a T3 thread"),
    ("t3_thread_send", ["Send", "Sending", "Sent", "to a T3 thread"], "t3-code", "thread-send", "Send to a T3 thread"),
    ("t3_thread_wait", ["Wait", "Waiting", "Waited", "for a T3 thread"], "t3-code", "thread-wait", "Wait for a T3 thread"),
    ("t3_workflow_stop", ["Stop", "Stopping", "Requested a stop for", "a workflow"], "t3-code", "workflow-stop", "Stop a workflow"),
    ("t3_background_wait", ["Update", "Updating", "Updated", "background waits"], "t3-code", "background-wait", "Update background waits"),
    ("t3_thread_interrupt", ["Interrupt", "Interrupting", "Requested an interrupt of", "a T3 thread"], "t3-code", "thread-interrupt", "Interrupt a T3 thread"),
    ("t3_worktree_handoff", ["Hand off", "Handing off", "Handed off", "thread to a git worktree"], "t3-code", "worktree-handoff", "Hand off thread to a git worktree"),
    ("t3_worktree_status", ["Get", "Getting", "Got", "thread worktree status"], "t3-code", "worktree-status", "Get thread worktree status"),
    ("preview_status", ["Get", "Getting", "Got", "preview browser status"], "browser", "browser", "Get preview browser status"),
    ("preview_open", ["Open", "Opening", "Opened", "a page in the preview browser"], "browser", "browser", "Open a page in the preview browser"),
    ("preview_navigate", ["Navigate", "Navigating", "Navigated", "the preview browser"], "browser", "browser", "Navigate the preview browser"),
    ("preview_dialog", ["Respond", "Responding", "Responded", "to a preview browser dialog"], "browser", "browser", "Respond to a preview browser dialog"),
    ("preview_snapshot", ["Take a snapshot of", "Taking a snapshot of", "Took a snapshot of", "the preview page"], "browser", "browser", "Snapshot the preview page"),
    ("preview_act", ["Use", "Using", "Used", "the preview browser"], "browser", "browser", "Use the preview browser"),
    ("preview_click", ["Click", "Clicking", "Clicked", "in the preview browser"], "browser", "browser", "Click in the preview browser"),
    ("preview_press", ["Press", "Pressing", "Pressed", "a key in the preview browser"], "browser", "browser", "Press a key in the preview browser"),
    ("preview_type", ["Type", "Typing", "Typed", "in the preview browser"], "browser", "browser", "Type in the preview browser"),
    ("preview_hover", ["Hover", "Hovering", "Hovered", "in the preview browser"], "browser", "browser", "Hover in the preview browser"),
    ("preview_select", ["Choose", "Choosing", "Chose", "an option in the preview browser"], "browser", "browser", "Choose an option in the preview browser"),
    ("preview_drag", ["Drag", "Dragging", "Dragged", "in the preview browser"], "browser", "browser", "Drag in the preview browser"),
    ("preview_upload", ["Upload", "Uploading", "Uploaded", "files to the preview browser"], "browser", "browser", "Upload files to the preview browser"),
    ("preview_scroll", ["Scroll", "Scrolling", "Scrolled", "the preview browser"], "browser", "browser", "Scroll the preview browser"),
    ("preview_resize", ["Resize", "Resizing", "Resized", "the preview browser"], "browser", "browser", "Resize the preview browser"),
    ("preview_evaluate", ["Evaluate", "Evaluating", "Evaluated", "script in the preview browser"], "browser", "browser", "Evaluate script in the preview browser"),
    ("preview_wait_for", ["Wait", "Waiting", "Waited", "for the preview page"], "browser", "browser", "Wait for the preview page"),
    ("preview_set_appearance", ["Set", "Setting", "Set", "preview browser appearance"], "browser", "browser", "Set preview browser appearance"),
    ("preview_recording_start", ["Start", "Starting", "Started", "recording the preview browser"], "browser", "browser", "Start recording the preview browser"),
    ("preview_recording_stop", ["Stop", "Stopping", "Stopped", "recording the preview browser"], "browser", "browser", "Stop recording the preview browser"),
    ("device_list", ["List", "Listing", "Listed", "simulators and emulators"], "device", "device", "List simulators and emulators"),
    ("device_open", ["Open", "Opening", "Opened", "a device in the Device panel"], "device", "device", "Open a device in the Device panel"),
    ("device_screenshot", ["Take a screenshot of", "Taking a screenshot of", "Took a screenshot of", "the device"], "device", "device", "Take a screenshot of the device"),
    ("device_close", ["Close", "Closing", "Closed", "a device"], "device", "device", "Close a device"),
    ("run_scheduled_task_now", ["Run", "Running", "Requested a run of", "a scheduled task"], "t3-code", "schedule-run", "Run a scheduled task"),
    ("t3_queue", ["Manage", "Managing", "Managed", "queued messages"], "t3-code", "queue-edit", "Manage queued messages"),
    ("t3_pending_request", ["Handle", "Handling", "Handled", "pending questions"], "t3-code", "question-respond", "Handle pending questions"),
    ("t3_queue_list", ["List", "Listing", "Listed", "queued messages"], "t3-code", "queue-list", "List queued messages"),
    ("t3_queue_read", ["Read", "Reading", "Read", "a queued message"], "t3-code", "queue-read", "Read a queued message"),
    ("t3_queue_edit", ["Edit", "Editing", "Edited", "a queued message"], "t3-code", "queue-edit", "Edit a queued message"),
    ("t3_queue_cancel", ["Cancel", "Canceling", "Requested cancellation of", "a queued run"], "t3-code", "queue-cancel", "Cancel a queued run"),
    ("t3_queue_reorder", ["Reorder", "Reordering", "Reordered", "a queued run"], "t3-code", "queue-reorder", "Reorder a queued run"),
    ("t3_queue_promote_to_steer", ["Steer with", "Steering with", "Requested steering with", "a queued message"], "t3-code", "queue-steer", "Steer with a queued message"),
    ("t3_pending_request_list", ["List", "Listing", "Listed", "pending questions"], "t3-code", "question-list", "List pending questions"),
    ("t3_pending_request_read", ["Read", "Reading", "Read", "pending questions"], "t3-code", "question-read", "Read pending questions"),
    ("t3_pending_request_respond", ["Answer", "Answering", "Answered", "pending questions"], "t3-code", "question-respond", "Answer pending questions"),
    ("t3_thread_configuration", ["Read", "Reading", "Read", "thread configuration"], "t3-code", "thread-configuration", "Read thread configuration"),
    ("t3_thread_configure", ["Use", "Using", "Used", "thread model settings"], "t3-code", "thread-configure", "Use thread model settings"),
    ("t3_thread_transfer", ["Use", "Using", "Used", "thread transfers"], "t3-code", "thread-fork", "Use thread transfers"),
    ("t3_thread_fork", ["Fork", "Forking", "Requested a fork of", "this thread"], "t3-code", "thread-fork", "Fork this thread"),
    ("t3_thread_merge_back", ["Merge", "Merging", "Requested a merge of", "thread context"], "t3-code", "thread-merge", "Merge thread context"),
    ("t3_thread_search", ["Search", "Searching", "Searched", "thread content"], "t3-code", "thread-search", "Search thread content"),
    ("t3_thread_transfers", ["Read", "Reading", "Read", "thread transfers"], "t3-code", "thread-transfers", "Read thread transfers"),
    ("t3_thread_organize", ["Organize", "Organizing", "Organized", "a thread"], "t3-code", "thread-organize", "Organize a thread"),
    ("t3_thread_update", ["Update", "Updating", "Updated", "T3 thread metadata"], "t3-code", "thread-update", "Update T3 thread metadata"),
    ("t3_worktree_list", ["List", "Listing", "Listed", "workspace branches"], "t3-code", "worktree-list", "List workspace branches"),
    ("t3_preview_list", ["List", "Listing", "Listed", "preview tabs"], "browser", "browser", "List preview tabs"),
    ("t3_preview_close", ["Close", "Closing", "Closed", "a preview tab"], "browser", "browser", "Close a preview tab"),
    ("t3_environment_read", ["Read", "Reading", "Read", "environment preferences"], "t3-code", "environment-read", "Read environment preferences"),
    ("t3_environment_links", ["List", "Listing", "Listed", "linked environments"], "t3-code", "environment-links", "List linked environments"),
    ("t3_environment_link", ["Ask to link", "Asking to link", "Asked to link", "an environment"], "t3-code", "environment-link", "Ask to link an environment"),
    ("t3_environment_unlink", ["Forget", "Forgetting", "Forgot", "a linked environment"], "t3-code", "environment-unlink", "Forget a linked environment"),
    ("t3_environment_preferences_update", ["Update", "Updating", "Updated", "environment preferences"], "t3-code", "environment-update", "Update environment preferences"),
    ("t3_theme_read", ["Read", "Reading", "Read", "themes"], "t3-code", "theme-read", "Read themes"),
    ("t3_theme_set", ["Set", "Setting", "Set", "the theme"], "t3-code", "theme-set", "Set the theme"),
    ("t3_thread_launch", ["Launch", "Launching", "Launched", "a project thread"], "t3-code", "thread-create", "Launch a project thread"),
    ("t3_project_list", ["List", "Listing", "Listed", "projects"], "t3-code", "project-list", "List projects"),
    ("t3_project_read", ["Read", "Reading", "Read", "a project"], "t3-code", "project-read", "Read a project"),
    ("t3_project_create", ["Register", "Registering", "Registered", "a project"], "t3-code", "project-create", "Register a project"),
    ("t3_project_update", ["Update", "Updating", "Updated", "a project"], "t3-code", "project-update", "Update a project"),
    ("t3_project_delete", ["Delete", "Deleting", "Deleted", "a project"], "t3-code", "project-delete", "Delete a project"),
    ("t3_project_clone", ["Clone", "Cloning", "Cloned", "a repository"], "t3-code", "project-clone", "Clone a repository"),
    ("t3_attachment_prepare_upload", ["Prepare", "Preparing", "Prepared", "an attachment upload"], "t3-code", "attachment-prepare", "Prepare an attachment upload"),
    ("t3_attachment_discard", ["Discard", "Discarding", "Discarded", "a pending attachment"], "t3-code", "attachment-discard", "Discard a pending attachment"),
    ("t3_thread_send_attachments", ["Send", "Sending", "Sent", "attachments"], "t3-code", "attachment-send", "Send attachments"),
    ("html_preview", ["Preview", "Previewing", "Previewed", "an HTML page"], "t3-code", "html-preview", "Preview an HTML page"),
    ("html_render", ["Render", "Rendering", "Rendered", "an HTML page"], "t3-code", "html-render", "Render an HTML page"),
    ("send_to_user", ["Send", "Sending", "Sent", "a message"], "t3-code", "send-to-user", "Send a message"),
];

/// Nome de exibição em inglês → pt-BR (o `resolve` do Copy em pt-BR).
const PT_BR: &[(&str, &str)] = &[
    ("Link a pull request", "Vincular um pull request"),
    ("Link pull requests", "Vincular pull requests"),
    ("Unlink a pull request", "Desvincular um pull request"),
    ("Unlink pull requests by state", "Desvincular pull requests por estado"),
    ("Check linked pull requests", "Conferir pull requests vinculados"),
    ("Watch a pull request", "Acompanhar um pull request"),
    ("Stop watching a pull request", "Parar de acompanhar um pull request"),
    ("Write review guides", "Escrever guias de revisão"),
    ("Read a review guide", "Ler um guia de revisão"),
    ("List issues", "Listar issues"),
    ("Read an issue", "Ler uma issue"),
    ("File an issue", "Abrir uma issue"),
    ("Comment on an issue", "Comentar uma issue"),
    ("Change an issue's state", "Mudar o estado de uma issue"),
    ("Link an issue", "Vincular uma issue"),
    ("Unlink an issue", "Desvincular uma issue"),
    ("Check linked issues", "Conferir issues vinculadas"),
    ("Read a pull request", "Ler um pull request"),
    ("List pull requests", "Listar pull requests"),
    ("Open a pull request", "Abrir um pull request"),
    ("Update a pull request", "Atualizar um pull request"),
    ("Respond on a pull request", "Responder em um pull request"),
    ("Review a pull request", "Revisar um pull request"),
    ("Read CI logs", "Ler logs de CI"),
    ("Re-run CI", "Rodar a CI de novo"),
    ("Merge a pull request", "Mesclar um pull request"),
    ("Get orchestration capabilities", "Obter recursos de orquestração"),
    ("Delegate a child task", "Delegar uma tarefa filha"),
    ("Get delegated task status", "Obter o estado da tarefa delegada"),
    ("Cancel a delegated task", "Cancelar uma tarefa delegada"),
    ("Schedule a task", "Agendar uma tarefa"),
    ("List scheduled tasks", "Listar tarefas agendadas"),
    ("Update a scheduled task", "Atualizar uma tarefa agendada"),
    ("Delete a scheduled task", "Excluir uma tarefa agendada"),
    ("Ask for a secret", "Pedir um segredo"),
    ("Create T3 threads", "Criar conversas"),
    ("Start a T3 thread", "Iniciar uma conversa"),
    ("List T3 threads", "Listar conversas"),
    ("Read a T3 thread", "Ler uma conversa"),
    ("Send to a T3 thread", "Enviar a uma conversa"),
    ("Wait for a T3 thread", "Esperar uma conversa"),
    ("Stop a workflow", "Parar um fluxo"),
    ("Update background waits", "Atualizar esperas em segundo plano"),
    ("Interrupt a T3 thread", "Interromper uma conversa"),
    ("Hand off thread to a git worktree", "Passar a conversa para uma worktree git"),
    ("Get thread worktree status", "Obter o estado da worktree da conversa"),
    ("Get preview browser status", "Obter o estado do navegador de prévia"),
    ("Open a page in the preview browser", "Abrir uma página no navegador de prévia"),
    ("Navigate the preview browser", "Navegar no navegador de prévia"),
    ("Respond to a preview browser dialog", "Responder a um diálogo do navegador de prévia"),
    ("Snapshot the preview page", "Capturar a página de prévia"),
    ("Use the preview browser", "Usar o navegador de prévia"),
    ("Click in the preview browser", "Clicar no navegador de prévia"),
    ("Press a key in the preview browser", "Apertar uma tecla no navegador de prévia"),
    ("Type in the preview browser", "Digitar no navegador de prévia"),
    ("Hover in the preview browser", "Passar o ponteiro no navegador de prévia"),
    ("Choose an option in the preview browser", "Escolher uma opção no navegador de prévia"),
    ("Drag in the preview browser", "Arrastar no navegador de prévia"),
    ("Upload files to the preview browser", "Enviar arquivos ao navegador de prévia"),
    ("Scroll the preview browser", "Rolar o navegador de prévia"),
    ("Resize the preview browser", "Redimensionar o navegador de prévia"),
    ("Evaluate script in the preview browser", "Executar script no navegador de prévia"),
    ("Wait for the preview page", "Esperar a página de prévia"),
    ("Set preview browser appearance", "Definir a aparência do navegador de prévia"),
    ("Start recording the preview browser", "Começar a gravar o navegador de prévia"),
    ("Stop recording the preview browser", "Parar de gravar o navegador de prévia"),
    ("List simulators and emulators", "Listar simuladores e emuladores"),
    ("Open a device in the Device panel", "Abrir um dispositivo no painel Dispositivo"),
    ("Take a screenshot of the device", "Capturar a tela do dispositivo"),
    ("Close a device", "Fechar um dispositivo"),
    ("Run a scheduled task", "Rodar uma tarefa agendada"),
    ("Manage queued messages", "Gerenciar mensagens na fila"),
    ("Handle pending questions", "Tratar perguntas pendentes"),
    ("List queued messages", "Listar mensagens na fila"),
    ("Read a queued message", "Ler uma mensagem da fila"),
    ("Edit a queued message", "Editar uma mensagem da fila"),
    ("Cancel a queued run", "Cancelar uma execução da fila"),
    ("Reorder a queued run", "Reordenar uma execução da fila"),
    ("Steer with a queued message", "Direcionar com uma mensagem da fila"),
    ("List pending questions", "Listar perguntas pendentes"),
    ("Read pending questions", "Ler perguntas pendentes"),
    ("Answer pending questions", "Responder perguntas pendentes"),
    ("Read thread configuration", "Ler a configuração da conversa"),
    ("Use thread model settings", "Usar o modelo da conversa"),
    ("Use thread transfers", "Usar transferências de conversa"),
    ("Fork this thread", "Ramificar esta conversa"),
    ("Merge thread context", "Mesclar o contexto da conversa"),
    ("Search thread content", "Buscar no conteúdo das conversas"),
    ("Read thread transfers", "Ler transferências de conversa"),
    ("Organize a thread", "Organizar uma conversa"),
    ("Update T3 thread metadata", "Atualizar os dados da conversa"),
    ("List workspace branches", "Listar ramos do espaço de trabalho"),
    ("List preview tabs", "Listar abas de prévia"),
    ("Close a preview tab", "Fechar uma aba de prévia"),
    ("Read environment preferences", "Ler preferências do ambiente"),
    ("List linked environments", "Listar ambientes ligados"),
    ("Ask to link an environment", "Pedir para ligar um ambiente"),
    ("Forget a linked environment", "Esquecer um ambiente ligado"),
    ("Update environment preferences", "Atualizar preferências do ambiente"),
    ("Read themes", "Ler temas"),
    ("Set the theme", "Definir o tema"),
    ("Launch a project thread", "Lançar uma conversa de projeto"),
    ("List projects", "Listar projetos"),
    ("Read a project", "Ler um projeto"),
    ("Register a project", "Registrar um projeto"),
    ("Update a project", "Atualizar um projeto"),
    ("Delete a project", "Excluir um projeto"),
    ("Clone a repository", "Clonar um repositório"),
    ("Prepare an attachment upload", "Preparar o envio de um anexo"),
    ("Discard a pending attachment", "Descartar um anexo pendente"),
    ("Send attachments", "Enviar anexos"),
    ("Preview an HTML page", "Pré-visualizar uma página HTML"),
    ("Render an HTML page", "Renderizar uma página HTML"),
    ("Send a message", "Enviar uma mensagem"),
];

// Codex registra "t3-code-direct" para as ferramentas do T3 mantidas fora do Code Mode.
const SERVER_ALIASES: &[&str] = &["t3-code", "t3_code", "t3code", "t3-code-direct", "t3_code_direct"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct T3McpToolDefinition {
    pub display_name: &'static str,
    pub labels: [&'static str; 4],
    pub icon: &'static str,
    pub summary_action: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct T3McpToolPresentation {
    pub display_name: String,
    pub logo: &'static str,
}

fn find(name: &str) -> Option<T3McpToolDefinition> {
    TOOLS.iter().find(|t| t.0 == name).map(|t| T3McpToolDefinition { display_name: t.4, labels: t.1, icon: t.2, summary_action: t.3 })
}

/// Todos os nomes de ferramenta do T3 (T3 `T3_MCP_TOOL_NAMES`).
pub fn t3_mcp_tool_names() -> impl Iterator<Item = &'static str> {
    TOOLS.iter().map(|t| t.0)
}

/// Tira o sufixo " complete"/" completed" (com espaço antes) e apara.
fn normalize_label(value: &str) -> String {
    let t = value.trim_end();
    let lower = t.to_ascii_lowercase();
    for suf in ["completed", "complete"] {
        if lower.ends_with(suf) {
            let antes = &t[..t.len() - suf.len()];
            if antes.ends_with(char::is_whitespace) {
                return antes.trim().to_string();
            }
        }
    }
    value.trim().to_string()
}

/// `^mcp__(?<server>.+?)__(?<tool>.+)$` (sem diferenciar maiúsculas).
fn mcp_match(label: &str) -> Option<(&str, &str)> {
    if !label.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("mcp__")) {
        return None;
    }
    let rest = &label[5..];
    let mut start = 1.min(rest.len());
    while start <= rest.len() {
        let off = rest[start..].find("__")?;
        let at = start + off;
        let tool = &rest[at + 2..];
        if at >= 1 && !tool.is_empty() {
            return Some((&rest[..at], tool));
        }
        start = at + 1;
    }
    None
}

fn is_sep_namespace(c: char) -> bool {
    c == '.' || c == ':' || c == '/'
}

/// `^(t3[-_]code[-_]direct|t3-code|t3_code|t3code)(?:[.:/]|\s*·\s*)(?<tool>.+)$`
fn namespace_match(label: &str) -> Option<&str> {
    let lower = label.to_ascii_lowercase();
    let mut servidores: Vec<usize> = Vec::new();
    let b = lower.as_bytes();
    if b.len() >= 14 && lower.starts_with("t3") && matches!(b[2], b'-' | b'_') && &b[3..7] == b"code" && matches!(b[7], b'-' | b'_') && &b[8..14] == b"direct" {
        servidores.push(14);
    }
    for s in ["t3-code", "t3_code", "t3code"] {
        if lower.starts_with(s) {
            servidores.push(s.len());
        }
    }
    for n in servidores {
        let rest = &label[n..];
        if let Some(c) = rest.chars().next() {
            if is_sep_namespace(c) {
                let tool = &rest[1..];
                if !tool.is_empty() {
                    return Some(tool);
                }
                continue;
            }
        }
        let sem_espaco = rest.trim_start();
        if let Some(depois) = sem_espaco.strip_prefix('·') {
            // `\s*` guloso e depois `.+`: o resto sem espaços à esquerda, ou com eles se só sobrar espaço.
            let tool = depois.trim_start();
            if !tool.is_empty() {
                return Some(tool);
            }
            if !depois.is_empty() {
                let ultimo = depois.char_indices().last().map(|(i, _)| i).unwrap_or(0);
                return Some(&depois[ultimo..]);
            }
        }
    }
    None
}

/// `^(?:mcp[-_]{1,2})?t3[-_ ]?code(?:__|[-_.:/ ])(?<tool>.+)$`
fn prefixed_match(label: &str) -> Option<&str> {
    let lower = label.to_ascii_lowercase();
    let mut inicios: Vec<usize> = Vec::new();
    if lower.starts_with("mcp") {
        let b = lower.as_bytes();
        let um = b.get(3).is_some_and(|c| matches!(c, b'-' | b'_'));
        let dois = um && b.get(4).is_some_and(|c| matches!(c, b'-' | b'_'));
        if dois {
            inicios.push(5);
        }
        if um {
            inicios.push(4);
        }
    }
    inicios.push(0);
    for i in inicios {
        let s = &lower[i..];
        if !s.starts_with("t3") {
            continue;
        }
        let mut meios: Vec<usize> = Vec::new();
        if s.as_bytes().get(2).is_some_and(|c| matches!(c, b'-' | b'_' | b' ')) {
            meios.push(3);
        }
        meios.push(2);
        for m in meios {
            if !s[m..].starts_with("code") {
                continue;
            }
            let p = i + m + 4;
            let rest = &label[p..];
            if rest.starts_with("__") && rest.len() > 2 {
                return Some(&rest[2..]);
            }
            if let Some(c) = rest.chars().next() {
                if matches!(c, '-' | '_' | '.' | ':' | '/' | ' ') && rest.len() > 1 {
                    return Some(&rest[1..]);
                }
            }
        }
    }
    None
}

/// Os prefixos de ferramenta do ACP variam: casa frouxo, mas exige um nome conhecido.
fn parse_tool_name(value: &str) -> Option<String> {
    let label = normalize_label(value);
    if let Some((server, tool)) = mcp_match(&label) {
        let server = server.to_ascii_lowercase();
        return SERVER_ALIASES.contains(&server.as_str()).then(|| tool.to_string());
    }
    if let Some(tool) = namespace_match(&label) {
        return Some(tool.to_string());
    }
    let candidate = prefixed_match(&label).unwrap_or(&label);
    if find(candidate).is_some() {
        return Some(candidate.to_string());
    }
    // Servidores por conversa do OpenCode 2 têm `_` no id: vale o maior sufixo conhecido.
    if !label.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("t3-code-")) {
        return None;
    }
    let mut longest: Option<&str> = None;
    for t in t3_mcp_tool_names() {
        if label.ends_with(&format!("_{t}")) && t.len() > longest.map_or(0, str::len) {
            longest = Some(t);
        }
    }
    longest.map(str::to_string)
}

pub fn resolve_t3_mcp_tool_id(tool_name: Option<&str>) -> Option<String> {
    let name = parse_tool_name(tool_name?)?;
    find(&name).map(|_| name)
}

/// Ferramentas de ação aparecem como a ferramenta única que a ação substituiu.
fn action_tool(name: &str, action: &str) -> Option<String> {
    match name {
        "preview_act" => Some(format!("preview_{action}")),
        "t3_queue" => Some(format!("t3_queue_{action}")),
        "t3_pending_request" => Some(format!("t3_pending_request_{action}")),
        "t3_thread_transfer" => match action {
            "fork" => Some("t3_thread_fork".into()),
            "merge_back" => Some("t3_thread_merge_back".into()),
            "status" => Some("t3_thread_transfers".into()),
            _ => None,
        },
        _ => None,
    }
}

/// Passe a entrada da chamada para que a ferramenta de ação resolva os rótulos da ação.
pub fn resolve_t3_mcp_tool_definition(tool_name: Option<&str>, input: Option<&Value>) -> Option<T3McpToolDefinition> {
    let name = parse_tool_name(tool_name?)?;
    let base = find(&name)?;
    let action = input.and_then(|i| i.as_object()).and_then(|o| o.get("action")).and_then(Value::as_str);
    if let Some(def) = action.and_then(|a| action_tool(&name, a)).and_then(|t| find(&t)) {
        return Some(def);
    }
    Some(base)
}

/// A ação de resumo; algumas ferramentas dependem dos campos que a chamada preenche.
pub fn resolve_t3_mcp_summary_action(tool_name: Option<&str>, input: Option<&Value>) -> Option<&'static str> {
    let def = resolve_t3_mcp_tool_definition(tool_name, input)?;
    let name = parse_tool_name(tool_name?).unwrap_or_default();
    if let Some(fields) = input.and_then(Value::as_object) {
        match name.as_str() {
            "t3_thread_configure" => return Some(if fields.contains_key("modelSelection") { "thread-configure" } else { "thread-configuration" }),
            "schedule_task" => return Some(if fields.contains_key("scheduledTaskId") { "schedule-update" } else { "schedule-create" }),
            _ => {}
        }
    }
    Some(def.summary_action)
}

/// Nome de exibição em inglês (o `mFallback`).
pub fn resolve_t3_mcp_tool_presentation(tool_name: Option<&str>, input: Option<&Value>) -> Option<T3McpToolPresentation> {
    let def = resolve_t3_mcp_tool_definition(tool_name, input)?;
    Some(T3McpToolPresentation { display_name: def.display_name.to_string(), logo: "t3-code" })
}

/// O nome de exibição traduzido para pt-BR (`t3McpToolPresentationCopy`); nome sem tradução fica
/// como escrito.
pub fn resolve_t3_mcp_tool_presentation_pt_br(tool_name: Option<&str>, input: Option<&Value>) -> Option<T3McpToolPresentation> {
    let def = resolve_t3_mcp_tool_definition(tool_name, input)?;
    let nome = PT_BR.iter().find(|(en, _)| *en == def.display_name).map(|(_, pt)| *pt).unwrap_or(def.display_name);
    Some(T3McpToolPresentation { display_name: nome.to_string(), logo: "t3-code" })
}
