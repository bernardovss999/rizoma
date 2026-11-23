//! Frases inteiras de cada linha de ferramenta MCP do T3 no log de trabalho ("Linked a pull
//! request", "Failed to link PR #12"), pelo rótulo da ferramenta e pelo estado do item.
//!
//! Portions adapted from t3code (`packages/client-runtime/src/work-log/t3ToolSentences.ts`),
//! Copyright (c) 2026 T3 Tools Inc., MIT. A tabela é gerada do arquivo do T3
//! (`cache/contratos-ferramentas/gera_frases.py`); as mensagens são ICU `select`, resolvidas aqui.

/// `T3ToolSentence`: a frase do item e, quando há, a frase com o pedido de mudança e o número.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FraseFerramenta {
    pub detail: &'static str,
    pub change_request: Option<&'static str>,
}

/// `t3ToolSentence`: pelos quatro rótulos da ferramenta (`t3McpToolPresentation`).
pub fn t3_tool_sentence(labels: &[&str]) -> Option<FraseFerramenta> {
    let chave = labels.join("\n");
    FRASES.iter().find(|(k, _, _)| *k == chave).map(|(_, d, c)| FraseFerramenta { detail: d, change_request: *c })
}

/// Resolve uma mensagem ICU com `{status, select, ...}` e marcadores `{nome}`.
pub fn resolve_icu(mensagem: &str, status: &str, vars: &[(&str, &str)]) -> String {
    let escolhido = escolhe_select(mensagem, status).unwrap_or_else(|| mensagem.to_string());
    let mut out = String::new();
    let c: Vec<char> = escolhido.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '{' {
            if let Some(f) = c[i + 1..].iter().position(|x| *x == '}') {
                let nome: String = c[i + 1..i + 1 + f].iter().collect();
                if let Some((_, v)) = vars.iter().find(|(k, _)| *k == nome) {
                    out.push_str(v);
                    i += f + 2;
                    continue;
                }
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

fn escolhe_select(m: &str, status: &str) -> Option<String> {
    let resto = m.strip_prefix("{status, select,")?.strip_suffix('}')?;
    let c: Vec<char> = resto.chars().collect();
    let mut i = 0;
    let mut casos: Vec<(String, String)> = vec![];
    while i < c.len() {
        while i < c.len() && c[i].is_whitespace() {
            i += 1;
        }
        let ini = i;
        while i < c.len() && c[i] != '{' && !c[i].is_whitespace() {
            i += 1;
        }
        let chave: String = c[ini..i].iter().collect();
        while i < c.len() && c[i] != '{' {
            i += 1;
        }
        if i >= c.len() {
            break;
        }
        let abre = i;
        let mut nivel = 0;
        while i < c.len() {
            if c[i] == '{' {
                nivel += 1;
            } else if c[i] == '}' {
                nivel -= 1;
                if nivel == 0 {
                    break;
                }
            }
            i += 1;
        }
        casos.push((chave, c[abre + 1..i.min(c.len())].iter().collect()));
        i += 1;
    }
    casos.iter().find(|(k, _)| k == status).or_else(|| casos.iter().find(|(k, _)| k == "other")).map(|(_, t)| t.clone())
}

/// A frase do item no estado dado; com `pedido` (`PR`, `MR`) e número, a frase com o pedido.
pub fn frase_do_item(labels: &[&str], status: &str, pedido: Option<(&str, u64)>) -> Option<String> {
    let f = t3_tool_sentence(labels)?;
    Some(match (pedido, f.change_request) {
        (Some((termo, n)), Some(m)) => resolve_icu(m, status, &[("changeRequest", termo), ("number", &n.to_string())]),
        _ => resolve_icu(f.detail, status, &[]),
    })
}

#[rustfmt::skip]
const FRASES: &[(&str, &str, Option<&str>)] = &[
    (r#"Link
Linking
Linked
a pull request"#, r#"{status, select, inProgress {Linking a pull request} completed {Linked a pull request} failed {Failed to link a pull request} declined {Declined to link a pull request} stopped {Stopped linking a pull request} other {Linking a pull request}}"#, Some(r#"{status, select, inProgress {Linking {changeRequest} #{number}} completed {Linked {changeRequest} #{number}} failed {Failed to link {changeRequest} #{number}} declined {Declined to link {changeRequest} #{number}} stopped {Stopped linking {changeRequest} #{number}} other {Linking {changeRequest} #{number}}}"#)),
    (r#"Link
Linking
Linked
pull requests"#, r#"{status, select, inProgress {Linking pull requests} completed {Linked pull requests} failed {Failed to link pull requests} declined {Declined to link pull requests} stopped {Stopped linking pull requests} other {Linking pull requests}}"#, Some(r#"{status, select, inProgress {Linking {changeRequest} #{number}} completed {Linked {changeRequest} #{number}} failed {Failed to link {changeRequest} #{number}} declined {Declined to link {changeRequest} #{number}} stopped {Stopped linking {changeRequest} #{number}} other {Linking {changeRequest} #{number}}}"#)),
    (r#"Unlink
Unlinking
Unlinked
a pull request"#, r#"{status, select, inProgress {Unlinking a pull request} completed {Unlinked a pull request} failed {Failed to unlink a pull request} declined {Declined to unlink a pull request} stopped {Stopped unlinking a pull request} other {Unlinking a pull request}}"#, Some(r#"{status, select, inProgress {Unlinking {changeRequest} #{number}} completed {Unlinked {changeRequest} #{number}} failed {Failed to unlink {changeRequest} #{number}} declined {Declined to unlink {changeRequest} #{number}} stopped {Stopped unlinking {changeRequest} #{number}} other {Unlinking {changeRequest} #{number}}}"#)),
    (r#"Unlink
Unlinking
Unlinked
pull requests by state"#, r#"{status, select, inProgress {Unlinking pull requests by state} completed {Unlinked pull requests by state} failed {Failed to unlink pull requests by state} declined {Declined to unlink pull requests by state} stopped {Stopped unlinking pull requests by state} other {Unlinking pull requests by state}}"#, Some(r#"{status, select, inProgress {Unlinking {changeRequest} #{number}} completed {Unlinked {changeRequest} #{number}} failed {Failed to unlink {changeRequest} #{number}} declined {Declined to unlink {changeRequest} #{number}} stopped {Stopped unlinking {changeRequest} #{number}} other {Unlinking {changeRequest} #{number}}}"#)),
    (r#"Check
Checking
Checked
linked pull requests"#, r#"{status, select, inProgress {Checking linked pull requests} completed {Checked linked pull requests} failed {Failed to check linked pull requests} declined {Declined to check linked pull requests} stopped {Stopped checking linked pull requests} other {Checking linked pull requests}}"#, None),
    (r#"Watch
Watching
Watching
a pull request"#, r#"{status, select, inProgress {Watching a pull request} completed {Watching a pull request} failed {Failed to watch a pull request} declined {Declined to watch a pull request} stopped {Stopped watching a pull request} other {Watching a pull request}}"#, Some(r#"{status, select, inProgress {Watching {changeRequest} #{number}} completed {Watching {changeRequest} #{number}} failed {Failed to watch {changeRequest} #{number}} declined {Declined to watch {changeRequest} #{number}} stopped {Stopped watching {changeRequest} #{number}} other {Watching {changeRequest} #{number}}}"#)),
    (r#"Stop watching
Unwatching
Stopped watching
a pull request"#, r#"{status, select, inProgress {Unwatching a pull request} completed {Stopped watching a pull request} failed {Failed to stop watching a pull request} declined {Declined to stop watching a pull request} stopped {Stopped unwatching a pull request} other {Unwatching a pull request}}"#, Some(r#"{status, select, inProgress {Unwatching {changeRequest} #{number}} completed {Stopped watching {changeRequest} #{number}} failed {Failed to stop watching {changeRequest} #{number}} declined {Declined to stop watching {changeRequest} #{number}} stopped {Stopped unwatching {changeRequest} #{number}} other {Unwatching {changeRequest} #{number}}}"#)),
    (r#"Write
Writing
Started writing
review guides"#, r#"{status, select, inProgress {Writing review guides} completed {Started writing review guides} failed {Failed to write review guides} declined {Declined to write review guides} stopped {Stopped writing review guides} other {Writing review guides}}"#, None),
    (r#"Read
Reading
Read
a review guide"#, r#"{status, select, inProgress {Reading a review guide} completed {Read a review guide} failed {Failed to read a review guide} declined {Declined to read a review guide} stopped {Stopped reading a review guide} other {Reading a review guide}}"#, None),
    (r#"List
Listing
Listed
issues"#, r#"{status, select, inProgress {Listing issues} completed {Listed issues} failed {Failed to list issues} declined {Declined to list issues} stopped {Stopped listing issues} other {Listing issues}}"#, None),
    (r#"Read
Reading
Read
an issue"#, r#"{status, select, inProgress {Reading an issue} completed {Read an issue} failed {Failed to read an issue} declined {Declined to read an issue} stopped {Stopped reading an issue} other {Reading an issue}}"#, None),
    (r#"File
Filing
Filed
an issue"#, r#"{status, select, inProgress {Filing an issue} completed {Filed an issue} failed {Failed to file an issue} declined {Declined to file an issue} stopped {Stopped filing an issue} other {Filing an issue}}"#, None),
    (r#"Comment on
Commenting on
Commented on
an issue"#, r#"{status, select, inProgress {Commenting on an issue} completed {Commented on an issue} failed {Failed to comment on an issue} declined {Declined to comment on an issue} stopped {Stopped commenting on an issue} other {Commenting on an issue}}"#, None),
    (r#"Change
Changing
Changed
an issue's state"#, r#"{status, select, inProgress {Changing an issue's state} completed {Changed an issue's state} failed {Failed to change an issue's state} declined {Declined to change an issue's state} stopped {Stopped changing an issue's state} other {Changing an issue's state}}"#, None),
    (r#"Link
Linking
Linked
an issue"#, r#"{status, select, inProgress {Linking an issue} completed {Linked an issue} failed {Failed to link an issue} declined {Declined to link an issue} stopped {Stopped linking an issue} other {Linking an issue}}"#, None),
    (r#"Unlink
Unlinking
Unlinked
an issue"#, r#"{status, select, inProgress {Unlinking an issue} completed {Unlinked an issue} failed {Failed to unlink an issue} declined {Declined to unlink an issue} stopped {Stopped unlinking an issue} other {Unlinking an issue}}"#, None),
    (r#"Check
Checking
Checked
linked issues"#, r#"{status, select, inProgress {Checking linked issues} completed {Checked linked issues} failed {Failed to check linked issues} declined {Declined to check linked issues} stopped {Stopped checking linked issues} other {Checking linked issues}}"#, None),
    (r#"Get
Getting
Got
orchestration capabilities"#, r#"{status, select, inProgress {Getting orchestration capabilities} completed {Got orchestration capabilities} failed {Failed to get orchestration capabilities} declined {Declined to get orchestration capabilities} stopped {Stopped getting orchestration capabilities} other {Getting orchestration capabilities}}"#, None),
    (r#"Delegate
Delegating
Delegated
a child task"#, r#"{status, select, inProgress {Delegating a child task} completed {Delegated a child task} failed {Failed to delegate a child task} declined {Declined to delegate a child task} stopped {Stopped delegating a child task} other {Delegating a child task}}"#, None),
    (r#"Get
Getting
Got
delegated task status"#, r#"{status, select, inProgress {Getting delegated task status} completed {Got delegated task status} failed {Failed to get delegated task status} declined {Declined to get delegated task status} stopped {Stopped getting delegated task status} other {Getting delegated task status}}"#, None),
    (r#"Cancel
Canceling
Requested cancellation of
a delegated task"#, r#"{status, select, inProgress {Canceling a delegated task} completed {Requested cancellation of a delegated task} failed {Failed to cancel a delegated task} declined {Declined to cancel a delegated task} stopped {Stopped canceling a delegated task} other {Canceling a delegated task}}"#, None),
    (r#"Schedule
Scheduling
Scheduled
a task"#, r#"{status, select, inProgress {Scheduling a task} completed {Scheduled a task} failed {Failed to schedule a task} declined {Declined to schedule a task} stopped {Stopped scheduling a task} other {Scheduling a task}}"#, None),
    (r#"List
Listing
Listed
scheduled tasks"#, r#"{status, select, inProgress {Listing scheduled tasks} completed {Listed scheduled tasks} failed {Failed to list scheduled tasks} declined {Declined to list scheduled tasks} stopped {Stopped listing scheduled tasks} other {Listing scheduled tasks}}"#, None),
    (r#"Update
Updating
Updated
a scheduled task"#, r#"{status, select, inProgress {Updating a scheduled task} completed {Updated a scheduled task} failed {Failed to update a scheduled task} declined {Declined to update a scheduled task} stopped {Stopped updating a scheduled task} other {Updating a scheduled task}}"#, None),
    (r#"Delete
Deleting
Requested deletion of
a scheduled task"#, r#"{status, select, inProgress {Deleting a scheduled task} completed {Requested deletion of a scheduled task} failed {Failed to delete a scheduled task} declined {Declined to delete a scheduled task} stopped {Stopped deleting a scheduled task} other {Deleting a scheduled task}}"#, None),
    (r#"Ask for
Asking for
Asked for
a secret"#, r#"{status, select, inProgress {Asking for a secret} completed {Asked for a secret} failed {Failed to ask for a secret} declined {Declined to ask for a secret} stopped {Stopped asking for a secret} other {Asking for a secret}}"#, None),
    (r#"Create
Creating
Created
T3 threads"#, r#"{status, select, inProgress {Creating T3 threads} completed {Created T3 threads} failed {Failed to create T3 threads} declined {Declined to create T3 threads} stopped {Stopped creating T3 threads} other {Creating T3 threads}}"#, None),
    (r#"Start
Starting
Started
a T3 thread"#, r#"{status, select, inProgress {Starting a T3 thread} completed {Started a T3 thread} failed {Failed to start a T3 thread} declined {Declined to start a T3 thread} stopped {Stopped starting a T3 thread} other {Starting a T3 thread}}"#, None),
    (r#"List
Listing
Listed
T3 threads"#, r#"{status, select, inProgress {Listing T3 threads} completed {Listed T3 threads} failed {Failed to list T3 threads} declined {Declined to list T3 threads} stopped {Stopped listing T3 threads} other {Listing T3 threads}}"#, None),
    (r#"Read
Reading
Read
a T3 thread"#, r#"{status, select, inProgress {Reading a T3 thread} completed {Read a T3 thread} failed {Failed to read a T3 thread} declined {Declined to read a T3 thread} stopped {Stopped reading a T3 thread} other {Reading a T3 thread}}"#, None),
    (r#"Send
Sending
Sent
to a T3 thread"#, r#"{status, select, inProgress {Sending to a T3 thread} completed {Sent to a T3 thread} failed {Failed to send to a T3 thread} declined {Declined to send to a T3 thread} stopped {Stopped sending to a T3 thread} other {Sending to a T3 thread}}"#, None),
    (r#"Wait
Waiting
Waited
for a T3 thread"#, r#"{status, select, inProgress {Waiting for a T3 thread} completed {Waited for a T3 thread} failed {Failed to wait for a T3 thread} declined {Declined to wait for a T3 thread} stopped {Stopped waiting for a T3 thread} other {Waiting for a T3 thread}}"#, None),
    (r#"Stop
Stopping
Requested a stop for
a workflow"#, r#"{status, select, inProgress {Stopping a workflow} completed {Requested a stop for a workflow} failed {Failed to stop a workflow} declined {Declined to stop a workflow} stopped {Stopped stopping a workflow} other {Stopping a workflow}}"#, None),
    (r#"Update
Updating
Updated
background waits"#, r#"{status, select, inProgress {Updating background waits} completed {Updated background waits} failed {Failed to update background waits} declined {Declined to update background waits} stopped {Stopped updating background waits} other {Updating background waits}}"#, None),
    (r#"Interrupt
Interrupting
Requested an interrupt of
a T3 thread"#, r#"{status, select, inProgress {Interrupting a T3 thread} completed {Requested an interrupt of a T3 thread} failed {Failed to interrupt a T3 thread} declined {Declined to interrupt a T3 thread} stopped {Stopped interrupting a T3 thread} other {Interrupting a T3 thread}}"#, None),
    (r#"Hand off
Handing off
Handed off
thread to a git worktree"#, r#"{status, select, inProgress {Handing off thread to a git worktree} completed {Handed off thread to a git worktree} failed {Failed to hand off thread to a git worktree} declined {Declined to hand off thread to a git worktree} stopped {Stopped handing off thread to a git worktree} other {Handing off thread to a git worktree}}"#, None),
    (r#"Get
Getting
Got
thread worktree status"#, r#"{status, select, inProgress {Getting thread worktree status} completed {Got thread worktree status} failed {Failed to get thread worktree status} declined {Declined to get thread worktree status} stopped {Stopped getting thread worktree status} other {Getting thread worktree status}}"#, None),
    (r#"Get
Getting
Got
preview browser status"#, r#"{status, select, inProgress {Getting preview browser status} completed {Got preview browser status} failed {Failed to get preview browser status} declined {Declined to get preview browser status} stopped {Stopped getting preview browser status} other {Getting preview browser status}}"#, None),
    (r#"Open
Opening
Opened
a page in the preview browser"#, r#"{status, select, inProgress {Opening a page in the preview browser} completed {Opened a page in the preview browser} failed {Failed to open a page in the preview browser} declined {Declined to open a page in the preview browser} stopped {Stopped opening a page in the preview browser} other {Opening a page in the preview browser}}"#, None),
    (r#"Navigate
Navigating
Navigated
the preview browser"#, r#"{status, select, inProgress {Navigating the preview browser} completed {Navigated the preview browser} failed {Failed to navigate the preview browser} declined {Declined to navigate the preview browser} stopped {Stopped navigating the preview browser} other {Navigating the preview browser}}"#, None),
    (r#"Respond
Responding
Responded
to a preview browser dialog"#, r#"{status, select, inProgress {Responding to a preview browser dialog} completed {Responded to a preview browser dialog} failed {Failed to respond to a preview browser dialog} declined {Declined to respond to a preview browser dialog} stopped {Stopped responding to a preview browser dialog} other {Responding to a preview browser dialog}}"#, None),
    (r#"Take a snapshot of
Taking a snapshot of
Took a snapshot of
the preview page"#, r#"{status, select, inProgress {Taking a snapshot of the preview page} completed {Took a snapshot of the preview page} failed {Failed to take a snapshot of the preview page} declined {Declined to take a snapshot of the preview page} stopped {Stopped taking a snapshot of the preview page} other {Taking a snapshot of the preview page}}"#, None),
    (r#"Use
Using
Used
the preview browser"#, r#"{status, select, inProgress {Using the preview browser} completed {Used the preview browser} failed {Failed to use the preview browser} declined {Declined to use the preview browser} stopped {Stopped using the preview browser} other {Using the preview browser}}"#, None),
    (r#"Click
Clicking
Clicked
in the preview browser"#, r#"{status, select, inProgress {Clicking in the preview browser} completed {Clicked in the preview browser} failed {Failed to click in the preview browser} declined {Declined to click in the preview browser} stopped {Stopped clicking in the preview browser} other {Clicking in the preview browser}}"#, None),
    (r#"Press
Pressing
Pressed
a key in the preview browser"#, r#"{status, select, inProgress {Pressing a key in the preview browser} completed {Pressed a key in the preview browser} failed {Failed to press a key in the preview browser} declined {Declined to press a key in the preview browser} stopped {Stopped pressing a key in the preview browser} other {Pressing a key in the preview browser}}"#, None),
    (r#"Type
Typing
Typed
in the preview browser"#, r#"{status, select, inProgress {Typing in the preview browser} completed {Typed in the preview browser} failed {Failed to type in the preview browser} declined {Declined to type in the preview browser} stopped {Stopped typing in the preview browser} other {Typing in the preview browser}}"#, None),
    (r#"Hover
Hovering
Hovered
in the preview browser"#, r#"{status, select, inProgress {Hovering in the preview browser} completed {Hovered in the preview browser} failed {Failed to hover in the preview browser} declined {Declined to hover in the preview browser} stopped {Stopped hovering in the preview browser} other {Hovering in the preview browser}}"#, None),
    (r#"Choose
Choosing
Chose
an option in the preview browser"#, r#"{status, select, inProgress {Choosing an option in the preview browser} completed {Chose an option in the preview browser} failed {Failed to choose an option in the preview browser} declined {Declined to choose an option in the preview browser} stopped {Stopped choosing an option in the preview browser} other {Choosing an option in the preview browser}}"#, None),
    (r#"Drag
Dragging
Dragged
in the preview browser"#, r#"{status, select, inProgress {Dragging in the preview browser} completed {Dragged in the preview browser} failed {Failed to drag in the preview browser} declined {Declined to drag in the preview browser} stopped {Stopped dragging in the preview browser} other {Dragging in the preview browser}}"#, None),
    (r#"Upload
Uploading
Uploaded
files to the preview browser"#, r#"{status, select, inProgress {Uploading files to the preview browser} completed {Uploaded files to the preview browser} failed {Failed to upload files to the preview browser} declined {Declined to upload files to the preview browser} stopped {Stopped uploading files to the preview browser} other {Uploading files to the preview browser}}"#, None),
    (r#"Scroll
Scrolling
Scrolled
the preview browser"#, r#"{status, select, inProgress {Scrolling the preview browser} completed {Scrolled the preview browser} failed {Failed to scroll the preview browser} declined {Declined to scroll the preview browser} stopped {Stopped scrolling the preview browser} other {Scrolling the preview browser}}"#, None),
    (r#"Resize
Resizing
Resized
the preview browser"#, r#"{status, select, inProgress {Resizing the preview browser} completed {Resized the preview browser} failed {Failed to resize the preview browser} declined {Declined to resize the preview browser} stopped {Stopped resizing the preview browser} other {Resizing the preview browser}}"#, None),
    (r#"Evaluate
Evaluating
Evaluated
script in the preview browser"#, r#"{status, select, inProgress {Evaluating script in the preview browser} completed {Evaluated script in the preview browser} failed {Failed to evaluate script in the preview browser} declined {Declined to evaluate script in the preview browser} stopped {Stopped evaluating script in the preview browser} other {Evaluating script in the preview browser}}"#, None),
    (r#"Wait
Waiting
Waited
for the preview page"#, r#"{status, select, inProgress {Waiting for the preview page} completed {Waited for the preview page} failed {Failed to wait for the preview page} declined {Declined to wait for the preview page} stopped {Stopped waiting for the preview page} other {Waiting for the preview page}}"#, None),
    (r#"Set
Setting
Set
preview browser appearance"#, r#"{status, select, inProgress {Setting preview browser appearance} completed {Set preview browser appearance} failed {Failed to set preview browser appearance} declined {Declined to set preview browser appearance} stopped {Stopped setting preview browser appearance} other {Setting preview browser appearance}}"#, None),
    (r#"Start
Starting
Started
recording the preview browser"#, r#"{status, select, inProgress {Starting recording the preview browser} completed {Started recording the preview browser} failed {Failed to start recording the preview browser} declined {Declined to start recording the preview browser} stopped {Stopped starting recording the preview browser} other {Starting recording the preview browser}}"#, None),
    (r#"Stop
Stopping
Stopped
recording the preview browser"#, r#"{status, select, inProgress {Stopping recording the preview browser} completed {Stopped recording the preview browser} failed {Failed to stop recording the preview browser} declined {Declined to stop recording the preview browser} stopped {Stopped stopping recording the preview browser} other {Stopping recording the preview browser}}"#, None),
    (r#"List
Listing
Listed
simulators and emulators"#, r#"{status, select, inProgress {Listing simulators and emulators} completed {Listed simulators and emulators} failed {Failed to list simulators and emulators} declined {Declined to list simulators and emulators} stopped {Stopped listing simulators and emulators} other {Listing simulators and emulators}}"#, None),
    (r#"Open
Opening
Opened
a device in the Device panel"#, r#"{status, select, inProgress {Opening a device in the Device panel} completed {Opened a device in the Device panel} failed {Failed to open a device in the Device panel} declined {Declined to open a device in the Device panel} stopped {Stopped opening a device in the Device panel} other {Opening a device in the Device panel}}"#, None),
    (r#"Take a screenshot of
Taking a screenshot of
Took a screenshot of
the device"#, r#"{status, select, inProgress {Taking a screenshot of the device} completed {Took a screenshot of the device} failed {Failed to take a screenshot of the device} declined {Declined to take a screenshot of the device} stopped {Stopped taking a screenshot of the device} other {Taking a screenshot of the device}}"#, None),
    (r#"Close
Closing
Closed
a device"#, r#"{status, select, inProgress {Closing a device} completed {Closed a device} failed {Failed to close a device} declined {Declined to close a device} stopped {Stopped closing a device} other {Closing a device}}"#, None),
    (r#"Run
Running
Requested a run of
a scheduled task"#, r#"{status, select, inProgress {Running a scheduled task} completed {Requested a run of a scheduled task} failed {Failed to run a scheduled task} declined {Declined to run a scheduled task} stopped {Stopped running a scheduled task} other {Running a scheduled task}}"#, None),
    (r#"Manage
Managing
Managed
queued messages"#, r#"{status, select, inProgress {Managing queued messages} completed {Managed queued messages} failed {Failed to manage queued messages} declined {Declined to manage queued messages} stopped {Stopped managing queued messages} other {Managing queued messages}}"#, None),
    (r#"Handle
Handling
Handled
pending questions"#, r#"{status, select, inProgress {Handling pending questions} completed {Handled pending questions} failed {Failed to handle pending questions} declined {Declined to handle pending questions} stopped {Stopped handling pending questions} other {Handling pending questions}}"#, None),
    (r#"List
Listing
Listed
queued messages"#, r#"{status, select, inProgress {Listing queued messages} completed {Listed queued messages} failed {Failed to list queued messages} declined {Declined to list queued messages} stopped {Stopped listing queued messages} other {Listing queued messages}}"#, None),
    (r#"Read
Reading
Read
a queued message"#, r#"{status, select, inProgress {Reading a queued message} completed {Read a queued message} failed {Failed to read a queued message} declined {Declined to read a queued message} stopped {Stopped reading a queued message} other {Reading a queued message}}"#, None),
    (r#"Edit
Editing
Edited
a queued message"#, r#"{status, select, inProgress {Editing a queued message} completed {Edited a queued message} failed {Failed to edit a queued message} declined {Declined to edit a queued message} stopped {Stopped editing a queued message} other {Editing a queued message}}"#, None),
    (r#"Cancel
Canceling
Requested cancellation of
a queued run"#, r#"{status, select, inProgress {Canceling a queued run} completed {Requested cancellation of a queued run} failed {Failed to cancel a queued run} declined {Declined to cancel a queued run} stopped {Stopped canceling a queued run} other {Canceling a queued run}}"#, None),
    (r#"Reorder
Reordering
Reordered
a queued run"#, r#"{status, select, inProgress {Reordering a queued run} completed {Reordered a queued run} failed {Failed to reorder a queued run} declined {Declined to reorder a queued run} stopped {Stopped reordering a queued run} other {Reordering a queued run}}"#, None),
    (r#"Steer with
Steering with
Requested steering with
a queued message"#, r#"{status, select, inProgress {Steering with a queued message} completed {Requested steering with a queued message} failed {Failed to steer with a queued message} declined {Declined to steer with a queued message} stopped {Stopped steering with a queued message} other {Steering with a queued message}}"#, None),
    (r#"List
Listing
Listed
pending questions"#, r#"{status, select, inProgress {Listing pending questions} completed {Listed pending questions} failed {Failed to list pending questions} declined {Declined to list pending questions} stopped {Stopped listing pending questions} other {Listing pending questions}}"#, None),
    (r#"Read
Reading
Read
pending questions"#, r#"{status, select, inProgress {Reading pending questions} completed {Read pending questions} failed {Failed to read pending questions} declined {Declined to read pending questions} stopped {Stopped reading pending questions} other {Reading pending questions}}"#, None),
    (r#"Answer
Answering
Answered
pending questions"#, r#"{status, select, inProgress {Answering pending questions} completed {Answered pending questions} failed {Failed to answer pending questions} declined {Declined to answer pending questions} stopped {Stopped answering pending questions} other {Answering pending questions}}"#, None),
    (r#"Read
Reading
Read
thread configuration"#, r#"{status, select, inProgress {Reading thread configuration} completed {Read thread configuration} failed {Failed to read thread configuration} declined {Declined to read thread configuration} stopped {Stopped reading thread configuration} other {Reading thread configuration}}"#, None),
    (r#"Use
Using
Used
thread model settings"#, r#"{status, select, inProgress {Using thread model settings} completed {Used thread model settings} failed {Failed to use thread model settings} declined {Declined to use thread model settings} stopped {Stopped using thread model settings} other {Using thread model settings}}"#, None),
    (r#"Use
Using
Used
thread transfers"#, r#"{status, select, inProgress {Using thread transfers} completed {Used thread transfers} failed {Failed to use thread transfers} declined {Declined to use thread transfers} stopped {Stopped using thread transfers} other {Using thread transfers}}"#, None),
    (r#"Fork
Forking
Requested a fork of
this thread"#, r#"{status, select, inProgress {Forking this thread} completed {Requested a fork of this thread} failed {Failed to fork this thread} declined {Declined to fork this thread} stopped {Stopped forking this thread} other {Forking this thread}}"#, None),
    (r#"Merge
Merging
Requested a merge of
thread context"#, r#"{status, select, inProgress {Merging thread context} completed {Requested a merge of thread context} failed {Failed to merge thread context} declined {Declined to merge thread context} stopped {Stopped merging thread context} other {Merging thread context}}"#, None),
    (r#"Search
Searching
Searched
thread content"#, r#"{status, select, inProgress {Searching thread content} completed {Searched thread content} failed {Failed to search thread content} declined {Declined to search thread content} stopped {Stopped searching thread content} other {Searching thread content}}"#, None),
    (r#"Read
Reading
Read
thread transfers"#, r#"{status, select, inProgress {Reading thread transfers} completed {Read thread transfers} failed {Failed to read thread transfers} declined {Declined to read thread transfers} stopped {Stopped reading thread transfers} other {Reading thread transfers}}"#, None),
    (r#"Organize
Organizing
Organized
a thread"#, r#"{status, select, inProgress {Organizing a thread} completed {Organized a thread} failed {Failed to organize a thread} declined {Declined to organize a thread} stopped {Stopped organizing a thread} other {Organizing a thread}}"#, None),
    (r#"Update
Updating
Updated
T3 thread metadata"#, r#"{status, select, inProgress {Updating T3 thread metadata} completed {Updated T3 thread metadata} failed {Failed to update T3 thread metadata} declined {Declined to update T3 thread metadata} stopped {Stopped updating T3 thread metadata} other {Updating T3 thread metadata}}"#, None),
    (r#"List
Listing
Listed
workspace branches"#, r#"{status, select, inProgress {Listing workspace branches} completed {Listed workspace branches} failed {Failed to list workspace branches} declined {Declined to list workspace branches} stopped {Stopped listing workspace branches} other {Listing workspace branches}}"#, None),
    (r#"List
Listing
Listed
preview tabs"#, r#"{status, select, inProgress {Listing preview tabs} completed {Listed preview tabs} failed {Failed to list preview tabs} declined {Declined to list preview tabs} stopped {Stopped listing preview tabs} other {Listing preview tabs}}"#, None),
    (r#"Close
Closing
Closed
a preview tab"#, r#"{status, select, inProgress {Closing a preview tab} completed {Closed a preview tab} failed {Failed to close a preview tab} declined {Declined to close a preview tab} stopped {Stopped closing a preview tab} other {Closing a preview tab}}"#, None),
    (r#"Read
Reading
Read
environment preferences"#, r#"{status, select, inProgress {Reading environment preferences} completed {Read environment preferences} failed {Failed to read environment preferences} declined {Declined to read environment preferences} stopped {Stopped reading environment preferences} other {Reading environment preferences}}"#, None),
    (r#"List
Listing
Listed
linked environments"#, r#"{status, select, inProgress {Listing linked environments} completed {Listed linked environments} failed {Failed to list linked environments} declined {Declined to list linked environments} stopped {Stopped listing linked environments} other {Listing linked environments}}"#, None),
    (r#"Ask to link
Asking to link
Asked to link
an environment"#, r#"{status, select, inProgress {Asking to link an environment} completed {Asked to link an environment} failed {Failed to ask to link an environment} declined {Declined to ask to link an environment} stopped {Stopped asking to link an environment} other {Asking to link an environment}}"#, None),
    (r#"Forget
Forgetting
Forgot
a linked environment"#, r#"{status, select, inProgress {Forgetting a linked environment} completed {Forgot a linked environment} failed {Failed to forget a linked environment} declined {Declined to forget a linked environment} stopped {Stopped forgetting a linked environment} other {Forgetting a linked environment}}"#, None),
    (r#"Update
Updating
Updated
environment preferences"#, r#"{status, select, inProgress {Updating environment preferences} completed {Updated environment preferences} failed {Failed to update environment preferences} declined {Declined to update environment preferences} stopped {Stopped updating environment preferences} other {Updating environment preferences}}"#, None),
    (r#"Read
Reading
Read
themes"#, r#"{status, select, inProgress {Reading themes} completed {Read themes} failed {Failed to read themes} declined {Declined to read themes} stopped {Stopped reading themes} other {Reading themes}}"#, None),
    (r#"Set
Setting
Set
the theme"#, r#"{status, select, inProgress {Setting the theme} completed {Set the theme} failed {Failed to set the theme} declined {Declined to set the theme} stopped {Stopped setting the theme} other {Setting the theme}}"#, None),
    (r#"Launch
Launching
Launched
a project thread"#, r#"{status, select, inProgress {Launching a project thread} completed {Launched a project thread} failed {Failed to launch a project thread} declined {Declined to launch a project thread} stopped {Stopped launching a project thread} other {Launching a project thread}}"#, None),
    (r#"List
Listing
Listed
projects"#, r#"{status, select, inProgress {Listing projects} completed {Listed projects} failed {Failed to list projects} declined {Declined to list projects} stopped {Stopped listing projects} other {Listing projects}}"#, None),
    (r#"Read
Reading
Read
a project"#, r#"{status, select, inProgress {Reading a project} completed {Read a project} failed {Failed to read a project} declined {Declined to read a project} stopped {Stopped reading a project} other {Reading a project}}"#, None),
    (r#"Register
Registering
Registered
a project"#, r#"{status, select, inProgress {Registering a project} completed {Registered a project} failed {Failed to register a project} declined {Declined to register a project} stopped {Stopped registering a project} other {Registering a project}}"#, None),
    (r#"Update
Updating
Updated
a project"#, r#"{status, select, inProgress {Updating a project} completed {Updated a project} failed {Failed to update a project} declined {Declined to update a project} stopped {Stopped updating a project} other {Updating a project}}"#, None),
    (r#"Delete
Deleting
Deleted
a project"#, r#"{status, select, inProgress {Deleting a project} completed {Deleted a project} failed {Failed to delete a project} declined {Declined to delete a project} stopped {Stopped deleting a project} other {Deleting a project}}"#, None),
    (r#"Clone
Cloning
Cloned
a repository"#, r#"{status, select, inProgress {Cloning a repository} completed {Cloned a repository} failed {Failed to clone a repository} declined {Declined to clone a repository} stopped {Stopped cloning a repository} other {Cloning a repository}}"#, None),
    (r#"Prepare
Preparing
Prepared
an attachment upload"#, r#"{status, select, inProgress {Preparing an attachment upload} completed {Prepared an attachment upload} failed {Failed to prepare an attachment upload} declined {Declined to prepare an attachment upload} stopped {Stopped preparing an attachment upload} other {Preparing an attachment upload}}"#, None),
    (r#"Discard
Discarding
Discarded
a pending attachment"#, r#"{status, select, inProgress {Discarding a pending attachment} completed {Discarded a pending attachment} failed {Failed to discard a pending attachment} declined {Declined to discard a pending attachment} stopped {Stopped discarding a pending attachment} other {Discarding a pending attachment}}"#, None),
    (r#"Send
Sending
Sent
attachments"#, r#"{status, select, inProgress {Sending attachments} completed {Sent attachments} failed {Failed to send attachments} declined {Declined to send attachments} stopped {Stopped sending attachments} other {Sending attachments}}"#, None),
    (r#"Preview
Previewing
Previewed
an HTML page"#, r#"{status, select, inProgress {Previewing an HTML page} completed {Previewed an HTML page} failed {Failed to preview an HTML page} declined {Declined to preview an HTML page} stopped {Stopped previewing an HTML page} other {Previewing an HTML page}}"#, None),
    (r#"Render
Rendering
Rendered
an HTML page"#, r#"{status, select, inProgress {Rendering an HTML page} completed {Rendered an HTML page} failed {Failed to render an HTML page} declined {Declined to render an HTML page} stopped {Stopped rendering an HTML page} other {Rendering an HTML page}}"#, None),
    (r#"Send
Sending
Sent
a message"#, r#"{status, select, inProgress {Sending a message} completed {Sent a message} failed {Failed to send a message} declined {Declined to send a message} stopped {Stopped sending a message} other {Sending a message}}"#, None),
];
