//! Pedidos de app MCP e a frase de cada recusa (`mcpApps.ts`).

pub const MCP_APP_REASONS: &[&str] = &[
    "not-an-app",
    "provider-unsupported",
    "session-stopped",
    "tool-not-callable",
    "unsupported-content",
    "request-failed",
];

pub fn mcp_app_request_message(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "not-an-app" => "This tool call has no MCP app.",
        "provider-unsupported" => "This thread's provider cannot run MCP app requests.",
        "session-stopped" => "The app's thread is not running. Send a message in the thread that created it to use the app again.",
        "tool-not-callable" => "This app cannot call that tool.",
        "unsupported-content" => "Only text and structured content are supported.",
        "request-failed" => "The app's MCP server request failed.",
        _ => return None,
    })
}

fn trimmed_id(value: &serde_json::Value) -> Option<String> {
    let text = value.as_str()?.trim();
    if text.is_empty() { None } else { Some(text.to_owned()) }
}

pub struct McpAppCall {
    pub thread_id: String,
    pub item_id: String,
    pub name: String,
    pub arguments: serde_json::Map<String, serde_json::Value>,
}

pub fn decode_mcp_app_call(value: &serde_json::Value) -> Option<McpAppCall> {
    let object = value.as_object()?;
    Some(McpAppCall {
        thread_id: trimmed_id(object.get("threadId")?)?,
        item_id: trimmed_id(object.get("itemId")?)?,
        name: trimmed_id(object.get("name")?)?,
        arguments: object.get("arguments")?.as_object()?.clone(),
    })
}
