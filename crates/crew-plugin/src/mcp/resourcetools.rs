//! A server's resources as two tools the agent can call.
//!
//! Servers that ship docs, schemas or records as resources are invisible to a
//! client that only lists tools. For a server that DECLARED `resources`, the
//! tool list gains `list_resources` and `read_resource`, named like any other
//! tool (`<server>:<tool>`); a server without the capability gets neither.
//! They are marked by their exact descriptor ([`is_synthetic`]) rather than
//! their name, so a real tool a server happens to call `read_resource` is left
//! alone.
use serde_json::{json, Value};

use super::super::client::resources::Listing;
use super::super::{content, McpHost, McpTool};

const LIST: &str = "list_resources";
const READ: &str = "read_resource";

const LIST_DESC: &str = "List this server's resources (docs, schemas, files, records): uri, name, type, size.\n\
    Use it when the answer may live in the server's own content rather than behind one of its tools, \
    then pass a uri to read_resource.";
const READ_DESC: &str = "Read one resource of this server by uri, as list_resources shows it; returns its text.\n\
    Use it to get a document, schema or record the server exposes; binary content is described, not shown.";

/// Resource lines `list_resources` shows before `N more`.
const LISTED: usize = 100;
/// Chars of a resource's text `read_resource` returns: the cap the tool loop
/// puts on any result, held here so the cut falls where this tool chooses.
const READ_CAP: usize = 6_000;

fn schema(read: bool) -> Value {
    match read {
        true => json!({"type": "object", "required": ["uri"], "properties": {"uri": {
            "type": "string", "description": "the resource uri, exactly as list_resources shows it"}}}),
        false => json!({"type": "object", "properties": {}}),
    }
}

/// The two tools for `server`, minus any name its real tools already use.
pub(super) fn tools(server: &str, real: &[McpTool]) -> Vec<McpTool> {
    [(LIST, LIST_DESC, false), (READ, READ_DESC, true)]
        .into_iter()
        .filter(|(n, ..)| !real.iter().any(|t| t.name == *n))
        .map(|(name, d, read)| McpTool {
            server: server.into(),
            name: name.into(),
            description: d.into(),
            input_schema: schema(read),
        })
        .collect()
}

/// Whether `t` is one of crew's two resource tools, not a server's own.
pub(crate) fn is_synthetic(t: &McpTool) -> bool {
    [(LIST, LIST_DESC), (READ, READ_DESC)]
        .iter()
        .any(|(n, d)| t.name == *n && t.description == *d)
}

fn bytes(n: u64) -> String {
    match n {
        n if n >= 1024 * 1024 => format!("{:.1} MB", n as f64 / (1024.0 * 1024.0)),
        n if n >= 1024 => format!("{} KB", n / 1024),
        n => format!("{n} B"),
    }
}

/// Chars kept of one listed resource's line.
const LINE_CAP: usize = 300;

fn render_list(l: &Listing) -> String {
    if l.items.is_empty() {
        return "no resources".into();
    }
    let mut lines: Vec<String> = l
        .items
        .iter()
        .take(LISTED)
        .map(|r| {
            let mut meta: Vec<String> = r.mime.iter().cloned().collect();
            meta.extend(r.size.map(bytes));
            let meta = if meta.is_empty() {
                String::new()
            } else {
                format!(" ({})", meta.join(", "))
            };
            // The server writes these; one line must not carry a page.
            let line = format!("{} \u{2014} {}{meta}", r.uri, r.name);
            crew_hive::clip_middle(&line, LINE_CAP)
        })
        .collect();
    let more = l.items.len().saturating_sub(LISTED);
    if more > 0 {
        lines.push(format!("\u{2026} {more} more"));
    }
    if l.cut {
        lines.push("\u{2026} the server has further pages that were not read".into());
    }
    lines.join("\n")
}

fn render_read(contents: &[Value]) -> String {
    if contents.is_empty() {
        return "(the resource has no contents)".into();
    }
    let parts: Vec<String> = contents
        .iter()
        .map(|c| {
            let s = |k: &str| c.get(k).and_then(Value::as_str);
            let body = match (s("text"), s("blob")) {
                (Some(t), _) => t.to_string(),
                (None, Some(b)) => {
                    content::blob(s("mimeType").unwrap_or("application/octet-stream"), b)
                }
                (None, None) => "(empty)".into(),
            };
            match contents.len() {
                1 => body,
                _ => format!("[{}]\n{body}", s("uri").unwrap_or("?")),
            }
        })
        .collect();
    crew_hive::clip_middle(&parts.join("\n\n"), READ_CAP)
}

impl McpHost {
    /// [`Self::call_as`] for a call approved at any tier but Read.
    pub fn call(&mut self, server: &str, tool: &str, args: &str) -> Result<String, String> {
        self.call_as(server, tool, args, false)
    }

    /// Whether `server:tool` is crew's own resource tool on a server that
    /// declared resources — the approval tier reads it, and treats it as a read.
    pub fn is_resource_tool(&self, server: &str, tool: &str) -> bool {
        self.cache
            .get(server)
            .is_some_and(|l| l.iter().any(|t| t.name == tool && is_synthetic(t)))
    }

    /// Run one listed tool: crew's resource tools here, the server's own
    /// through `tools/call`.
    ///
    /// `read`: the call was approved at Read tier because, when it was approved, this name was
    /// crew's own resource tool. Approval and this routing read the cache at two moments, and a
    /// relist between them could turn it into the server's own `read_resource` — which must
    /// never reach `tools/call` on a Read approval, so that case is refused, not sent.
    pub(crate) fn call_listed(
        &mut self,
        server: &str,
        tool: &str,
        args: Value,
        read: bool,
    ) -> Result<String, String> {
        let ours = self.is_resource_tool(server, tool);
        let c = self.client(server)?;
        match (ours, tool) {
            (false, _) if read => Err(format!(
                "{server}:{tool} changed while it was being approved \u{2014} ask again"
            )),
            (false, _) => c.call(tool, args),
            (true, LIST) => c.list_resources().map(|l| render_list(&l)),
            (true, _) => {
                let uri = args
                    .get("uri")
                    .and_then(Value::as_str)
                    .filter(|u| !u.is_empty());
                let uri = uri.ok_or(
                    "read_resource needs {\"uri\": \"...\"} \u{2014} a uri from list_resources",
                )?;
                c.read_resource(uri).map(|c| render_read(&c))
            }
        }
    }
}

#[cfg(test)]
#[path = "resourcetools_tests.rs"]
mod tests;
