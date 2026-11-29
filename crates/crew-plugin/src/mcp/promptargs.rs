//! What a person typed after `/<server>:<prompt>`, as the prompt's arguments.
//!
//! MCP prompts declare named string arguments; a typed line has words. Both
//! spellings work, and mix: `/docs:review src/lib.rs strict` fills the
//! declared arguments in order, `/docs:review file=src/lib.rs style=strict`
//! names them, and `/docs:review src/lib.rs style=strict` does both. The
//! check for missing required arguments happens here, before any `prompts/get`,
//! so a typo costs no round trip and the error can name what to type.
use serde_json::{Map, Value};

use crate::mcp::client::prompts::PromptArg;

/// Words of `rest`, split on whitespace; `"…"` keeps spaces inside one word
/// (and may start after `=`: `topic="two words"`). The quotes are dropped. A
/// quote never closed is an error, not the rest of the line as one word.
fn words(rest: &str) -> Result<Vec<String>, &'static str> {
    let (mut out, mut cur, mut quoted, mut live) = (Vec::new(), String::new(), false, false);
    for c in rest.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                live = true;
            }
            c if c.is_whitespace() && !quoted => {
                if live {
                    out.push(std::mem::take(&mut cur));
                }
                live = false;
            }
            c => {
                cur.push(c);
                live = true;
            }
        }
    }
    match quoted {
        true => Err("unclosed quote"),
        false => {
            if live {
                out.push(cur);
            }
            Ok(out)
        }
    }
}

/// `/docs:review <file> [style]`: required arguments in `<>`, optional in `[]`.
pub(super) fn usage(cmd: &str, declared: &[PromptArg]) -> String {
    let parts: Vec<String> = declared
        .iter()
        .map(|a| match a.required {
            true => format!("<{}>", a.name),
            false => format!("[{}]", a.name),
        })
        .collect();
    format!("/{cmd} {}", parts.join(" ")).trim_end().to_string()
}

/// The `arguments` object for `prompts/get`, or the one-line usage error.
///
/// A word `name=value` is a named argument only when `name` is one the prompt
/// declares; any other `=` word (a URL with a query, `a=b` in a sentence) is
/// text. Words left over once the unnamed arguments are filled join the LAST
/// of them, so `/docs:explain why is the sky blue` needs no quotes for a
/// one-argument prompt. A prompt that declares nothing takes nothing. An empty
/// value (`file=`, `""`) does not fill a REQUIRED argument.
pub(super) fn map(
    cmd: &str,
    declared: &[PromptArg],
    rest: &str,
) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    let mut loose: Vec<String> = Vec::new();
    let typed = words(rest).map_err(|e| format!("usage: {} \u{2014} {e}", usage(cmd, declared)))?;
    for w in typed {
        match w.split_once('=') {
            Some((k, v)) if declared.iter().any(|a| a.name == k) => {
                out.insert(k.to_string(), Value::String(v.to_string()));
            }
            _ => loose.push(w),
        }
    }
    let free: Vec<&PromptArg> = declared
        .iter()
        .filter(|a| !out.contains_key(&a.name))
        .collect();
    if !loose.is_empty() && free.is_empty() {
        let n = declared.len();
        let about = match n {
            0 => "takes no arguments".to_string(),
            n => format!(
                "takes {n} argument{}, all given",
                if n == 1 { "" } else { "s" }
            ),
        };
        return Err(format!(
            "usage: {} \u{2014} it {about}",
            usage(cmd, declared)
        ));
    }
    for (i, a) in free.iter().enumerate().take(loose.len()) {
        let value = match i + 1 == free.len() {
            true => loose[i..].join(" "),
            false => loose[i].clone(),
        };
        out.insert(a.name.clone(), Value::String(value));
    }
    let missing: Vec<&str> = declared
        .iter()
        .filter(|a| {
            a.required
                && out
                    .get(&a.name)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .is_empty()
        })
        .map(|a| a.name.as_str())
        .collect();
    match missing.is_empty() {
        true => Ok(out),
        false => Err(format!(
            "usage: {} \u{2014} missing {}",
            usage(cmd, declared),
            missing.join(", ")
        )),
    }
}

#[cfg(test)]
#[path = "promptargs_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "promptedge_tests.rs"]
mod edge_tests;
