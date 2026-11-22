// JPEG com EXIF deitado troca largura e altura; a busca de PR põe o número exato e o link na frente.
use crate::contratos::dimensao_imagem::{read_image_dimensions, ImageDimensions};
use crate::contratos::orquestrador_mcp::{decode_delegate_task_input, decode_delegate_task_result, decode_thread_wait_result};
use crate::contratos::pr_compositor::{composer_pull_requests_from_links, filter_composer_pull_request_matches, with_linked_composer_pull_requests_first, ComposerPullRequest, PullRequestLink};

fn be32(n: u32) -> [u8; 4] { n.to_be_bytes() }
fn be16(n: u16) -> [u8; 2] { n.to_be_bytes() }
fn le16(n: u16) -> [u8; 2] { n.to_le_bytes() }

fn entry(number: i64, updated_at: &str) -> ComposerPullRequest {
    ComposerPullRequest { project_id: "p1".into(), host: "github.com".into(), repository: "owner/repo".into(), number, url: String::new(), title: String::new(), head_branch: "feature".into(), base_branch: "main".into(), state: "open".into(), is_draft: false, updated_at: updated_at.into() }
}

fn link(repository: &str, number: i64, host: &str, title: &str) -> PullRequestLink {
    PullRequestLink { host: host.into(), repository: repository.into(), number, url: format!("https://{host}/{repository}/pull/{number}"), source: "agent".into(), linked_at: "2026-01-01T00:00:00.000Z".into(), title: Some(title.into()), head_branch: Some("feature".into()), base_branch: Some("main".into()), state: Some("open".into()), is_draft: Some(false), snapshot_updated_at: Some("2026-01-02T00:00:00.000Z".into()), has_snapshot: true }
}

#[test]
fn formatos_e_exif() {
    let mut png = vec![0x89];
    png.extend_from_slice(b"PNG");
    png.extend_from_slice(&[0x0d, 0x0a, 0x1a, 0x0a]);
    png.extend_from_slice(&be32(13));
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&be32(1600));
    png.extend_from_slice(&be32(900));
    assert_eq!(read_image_dimensions(&png), Some(ImageDimensions { width: 1600, height: 900 }));
    let mut gif = b"GIF89a".to_vec();
    gif.extend_from_slice(&le16(320));
    gif.extend_from_slice(&le16(240));
    assert_eq!(read_image_dimensions(&gif), Some(ImageDimensions { width: 320, height: 240 }));
    let tiff = [0x4du8, 0x4d, 0x00, 0x2a, 0x00, 0x00, 0x00, 0x08, 0x00, 0x01, 0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let mut app = vec![0xff, 0xe1];
    app.extend_from_slice(&be16(2 + 6 + tiff.len() as u16));
    app.extend_from_slice(b"Exif\0\0");
    app.extend_from_slice(&tiff);
    let mut sof = vec![0xff, 0xc0];
    sof.extend_from_slice(&be16(17));
    sof.push(8);
    sof.extend_from_slice(&be16(3024));
    sof.extend_from_slice(&be16(4032));
    let mut jpeg = vec![0xff, 0xd8];
    jpeg.extend_from_slice(&app);
    jpeg.extend_from_slice(&sof);
    assert_eq!(read_image_dimensions(&jpeg), Some(ImageDimensions { width: 3024, height: 4032 }));
    assert!(read_image_dimensions(b"<svg/>").is_none());
    let packed: u32 = (800 - 1) | ((600 - 1) << 14);
    let mut webp = b"RIFF".to_vec();
    webp.extend_from_slice(&be32(0));
    webp.extend_from_slice(b"WEBPVP8L");
    webp.extend_from_slice(&be32(5));
    webp.push(0x2f);
    webp.extend_from_slice(&packed.to_le_bytes());
    assert_eq!(read_image_dimensions(&webp), Some(ImageDimensions { width: 800, height: 600 }));
}

#[test]
fn numero_exato_e_link_na_frente() {
    let ranked = filter_composer_pull_request_matches(&[entry(1234, "2026-01-03"), entry(123, "2026-01-01"), entry(1230, "2026-01-02")], &[], "p1", "owner/repo", "123", 10);
    assert_eq!(ranked.iter().map(|item| item.number).collect::<Vec<_>>(), vec![123, 1234, 1230]);
    let offsets = filter_composer_pull_request_matches(&[entry(401, "2026-10-25T02:50:00+02:00"), entry(499, "2026-10-25T02:10:00+01:00")], &[], "p1", "owner/repo", "4", 1);
    assert_eq!(offsets[0].number, 499);
    let linked = composer_pull_requests_from_links(&[link("owner/repo-b", 4, "github.com", "owner/repo-b 4")], "p1");
    let mixed = filter_composer_pull_request_matches(&[entry(4, "2026-01-03")], &linked, "p1", "owner/repo", "4", 10);
    assert_eq!(mixed.iter().map(|item| format!("{}#{}", item.repository, item.number)).collect::<Vec<_>>(), vec!["owner/repo-b#4".to_owned(), "owner/repo#4".to_owned()]);
    let text = composer_pull_requests_from_links(&[link("owner/repo", 7, "github.com", "Fix login"), link("owner/repo", 8, "github.com", "owner/repo 8"), link("owner/repo", 8, "gitlab.com", "Fix CI")], "p1");
    let searching = with_linked_composer_pull_requests_first(&[], &text, "fix", 10);
    assert_eq!(searching.iter().map(|item| item.number).collect::<Vec<_>>(), vec![7, 8]);
}

#[test]
fn aprovacao_perde_o_comando_e_aceita_o_next_de_outra_versao() {
    let request = serde_json::json!({"task":"Inspect the workspace and report the result.","target":{"providerInstanceId":"claudeAgent","model":"claude-sonnet-4-6"},"mode":"wait","timeoutMs":5000,"clientRequestId":"delegate-1","runtimeMode":"inherit","interactionMode":"inherit"});
    let decoded = decode_delegate_task_input(&request).unwrap();
    assert_eq!(decoded.target_provider.as_deref(), Some("claudeAgent"));
    let string_target = serde_json::json!({"task":"go","target":"{\"providerInstanceId\":\"codex\",\"model\":\"gpt\"}"});
    assert_eq!(decode_delegate_task_input(&string_target).unwrap().target_provider.as_deref(), Some("codex"));
    let result = serde_json::json!({"taskId":"node-task-1","childThreadId":"thread-child-1","childRunId":"run-child-1","childNodeId":"node-task-1","status":"completed","workState":"result_available","hasPendingChildRuns":false,"providerInstanceId":"claudeAgent","model":"claude-sonnet-4-6","summary":"Workspace inspected.","resultContextTransferId":"context-transfer-result-1","latestTerminalRunId":"run-child-1","latestTerminalStatus":"completed","latestTerminalSummary":"Workspace inspected.","latestTerminalResultContextTransferId":"context-transfer-result-1","hasPendingQuestion":false,"pendingApproval":null,"waitTimedOut":false});
    assert_eq!(decode_delegate_task_result(&result).unwrap().summary.as_deref(), Some("Workspace inspected."));
    let mut with_input = result.clone();
    with_input["pendingApproval"] = serde_json::json!({"requestId":"request-approval-1","kind":"command","runId":"run-child-1","input":{"command":"private command"}});
    let approval = decode_delegate_task_result(&with_input).unwrap().pending_approval.unwrap();
    assert_eq!(approval.kind, "command");
    assert_eq!(approval.request_id, "request-approval-1");
    let mut bad = result.clone();
    bad["pendingApproval"] = serde_json::json!({"requestId":"request-approval-1","kind":"user_input","runId":"run-child-1"});
    assert!(decode_delegate_task_result(&bad).is_none());
    let next = "Completion wakes this thread, so end your turn. Do not wait on it or poll it.";
    let wait = decode_thread_wait_result(&serde_json::json!({"threadId":"thread-child-1","runId":"run-child-1","status":"running","timedOut":true,"next":next})).unwrap();
    assert_eq!(wait.next.as_deref(), Some(next));
}
