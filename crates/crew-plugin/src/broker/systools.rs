//! Built-in `sys` tools: shell + file access every agent gets with zero
//! config, on the same `@tool` surface as MCP (`@tool sys:run {"cmd": …}`).
//! Bounded (timeout, 64 KB captures, paged reads), non-interactive, visible as hops.
//! `CREW_SYS_TOOLS=0` disables; so does the mock provider, keeping scripted
//! broker tests deterministic. Relative paths resolve against the broker cwd
//! — a convention by default; `CREW_SYS_MODE=workspace` confines built-in file tools.
use std::sync::atomic::AtomicBool;

use crate::mcp::McpTool;

/// Capture cap per `sys:run` stream. File reads page instead (`sysread::PAGE`).
/// Only the unix `sysrun` drains pipes; Windows builds with `-D warnings`.
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) const CAP: usize = 64 * 1024;

/// Whether the `sys` surface is on (env wrapper over [`enabled_from`]).
pub(crate) fn enabled() -> bool {
    enabled_from(
        std::env::var("CREW_SYS_TOOLS").ok().as_deref(),
        std::env::var("CREW_BROKER_MOCK_REPLY").is_ok(),
    )
}

/// Pure gate: on unless `CREW_SYS_TOOLS=0` or the mock provider is active.
pub(crate) fn enabled_from(sys_tools: Option<&str>, mock: bool) -> bool {
    !mock && sys_tools != Some("0")
}

/// Whether the `sys` tools are in read-only mode (CREW_SYS_MODE in {readonly, ro}).
pub(crate) fn read_only() -> bool {
    read_only_from(std::env::var("CREW_SYS_MODE").ok().as_deref())
}

/// Pure gate for read-only mode.
pub(crate) fn read_only_from(v: Option<&str>) -> bool {
    matches!(v, Some("readonly") | Some("ro"))
}

pub(crate) fn workspace_only() -> bool {
    workspace_only_from(std::env::var("CREW_SYS_MODE").ok().as_deref())
}

pub(crate) fn workspace_only_from(mode: Option<&str>) -> bool {
    mode == Some("workspace")
}

/// The block message when a MUTATING tool is used in read-only mode, else None.
pub(super) fn read_only_block(tool: &str, read_only: bool) -> Option<String> {
    if read_only && super::tier::blocked_by_read_only(tool) {
        Some(format!(
            "sys:{tool} blocked \u{2014} CREW_SYS_MODE=readonly (set CREW_SYS_MODE=full to enable)"
        ))
    } else {
        None
    }
}

/// Human label for the current sys mode.
pub(crate) fn mode_label() -> &'static str {
    mode_label_from(std::env::var("CREW_SYS_MODE").ok().as_deref())
}

pub(crate) fn mode_label_from(mode: Option<&str>) -> &'static str {
    if workspace_only_from(mode) {
        if cfg!(target_os = "macos") {
            "workspace-only file tools and shell writes"
        } else {
            "workspace-only file tools (shell is not sandboxed)"
        }
    } else if read_only_from(mode) {
        "read-only"
    } else {
        "full"
    }
}

/// The `sys` tool descriptors: prose for the text hint, JSON Schema for
/// native tool-use.
///
/// The descriptions keep their inline `{"cmd": …}` examples even though the
/// schema now says the same thing formally. They are what the TEXT convention
/// has to work from — a provider without tool support sees only this line —
/// and a model reading both is not harmed by the agreement.
///
/// Every schema names its required arguments. `sys:run` with no `cmd` used to
/// come back as "missing string argument", one wasted round; the provider now
/// refuses to emit the call at all.
pub(crate) fn tools() -> Vec<McpTool> {
    let mk = |name: &str, desc: &str, schema: serde_json::Value| McpTool {
        server: "sys".into(),
        name: name.into(),
        description: desc.into(),
        input_schema: schema,
    };
    let mut all = vec![
        mk(
            "run",
            "run a shell command, non-interactive: {\"cmd\": \"zip -r out.zip docs/\"}",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "cmd": {
                        "type": "string",
                        "description": "the shell command, run non-interactively with a 120s deadline; a long output comes back as its start and its end",
                    },
                },
                "required": ["cmd"],
            }),
        ),
        mk(
            "read_file",
            "read a text file, ~5 KB a page; start at a grep hit's path:line with {\"path\": \"a.rs\", \"line\": 412}, and add \"lines\": 20 to see only those",
            super::sysreadline::schema(),
        ),
        mk(
            "write_file",
            "create a file, or replace ALL of one: {\"path\": …, \"content\": …} \u{2014} to change part of a file that already exists, use sys:edit instead",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "content": {"type": "string", "description": "the WHOLE file; it is overwritten, not appended"},
                },
                "required": ["path", "content"],
            }),
        ),
        mk(
            "edit",
            "change PART of a file, leaving the rest alone: {\"path\": …, \"old\": \"the exact text to replace\", \"new\": …}, or several at once with {\"path\": …, \"edits\": [{\"old\": …, \"new\": …}, …]}; add \"all\": true to replace every occurrence (a rename), or \"line\": N to pick one of several \u{2014} prefer this to write_file on a file that already exists; the result shows the edited lines, numbered",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "old": {
                        "type": "string",
                        "description": "the exact text to replace, copied from the file including its indentation; it must appear EXACTLY ONCE, so include surrounding lines if it would not, or pass `line`",
                    },
                    "line": {"type": "integer", "description": "when `old` appears more than once: the number of a line inside the one to change, as the file read before this call"},
                    "new": {"type": "string", "description": "what to put in its place"},
                    "all": {
                        "type": "boolean",
                        "description": "true replaces EVERY occurrence of `old` (a rename) instead of requiring exactly one",
                    },
                    "edits": {
                        "type": "array",
                        "description": "several replacements in one call, applied in order; if ANY of them does not match exactly once the file is left untouched",
                        "items": {
                            "type": "object",
                            "properties": {
                                "old": {"type": "string"},
                                "new": {"type": "string"},
                                "all": {"type": "boolean"},
                                "line": {"type": "integer"},
                            },
                            "required": ["old", "new"],
                        },
                    },
                },
                "required": ["path"],
            }),
        ),
        mk(
            "find_tools",
            "search every connected tool by name or description, for when the ones listed              above are not the one you need: {\"q\": \"calendar\"}",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "q": {
                        "type": "string",
                        "description": "words to match against tool names and descriptions",
                    },
                },
                "required": ["q"],
            }),
        ),
        mk(
            "search",
            "find pages on the web: {\"q\": \"rust lifetime elision rules\"} \u{2014} returns ranked titles, URLs and snippets to fetch and cite",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "q": {
                        "type": "string",
                        "description": "what to look for, as you would type it into a search box",
                    },
                },
                "required": ["q"],
            }),
        ),
        mk(
            "fetch",
            "read a web page as text: {\"url\": \"https://doc.rust-lang.org/std/\"}",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "an http(s) URL; the page is fetched with GET and returned as readable text",
                    },
                },
                "required": ["url"],
            }),
        ),
        mk(
            "grep",
            "search the project's files for a regex, before reading any of them: {\"pattern\": \"fn draw_box\", \"glob\": \"*.rs\"} \u{2014} matching lines as path:line: text",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "pattern": {"type": "string", "description": "a regular expression, matched per line"},
                    "path": {"type": "string", "description": "file or directory to search (default .)"},
                    "glob": {"type": "string", "description": "only files whose name matches, e.g. *.rs or src/**/*.ts"},
                    "ignore_case": {"type": "boolean"},
                    "context": {"type": "integer", "description": "lines shown before and after each hit, 0 to 5 (default 0)"},
                },
                "required": ["pattern"],
            }),
        ),
        mk(
            "glob",
            "find files by name: {\"pattern\": \"*checkbox*\"} or by path: {\"pattern\": \"crates/**/mod.rs\"}",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "pattern": {"type": "string", "description": "* and ? match within a name; ** spans directories"},
                    "path": {"type": "string", "description": "directory to search (default .)"},
                },
                "required": ["pattern"],
            }),
        ),
        mk(
            "outline",
            "a file's definitions and their line numbers, then sys:read_file with \"line\": {\"path\": \"src/lib.rs\"}",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "one source file (Rust, Python, JS/TS, Go) or Markdown file: its functions, types, impls, classes and methods, or its headings, each with the line to read it at",
                    },
                },
                "required": ["path"],
            }),
        ),
        mk(
            "git",
            "git status, diff, log, show or blame, needing no approval: {\"cmd\": \"log\", \"args\": [\"-n\", \"5\"]}",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "cmd": {
                        "type": "string",
                        "enum": ["status", "diff", "log", "show", "blame"],
                        "description": "status (short, with the branch); diff (unstaged changes under a --stat; add \"HEAD\" for staged too); log (--oneline -n 20 unless you say otherwise); show (a commit and its --stat); blame (who last changed each line)",
                    },
                    "args": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "one argument per item: revisions, paths after \"--\", -n 5, --stat, --name-only, --since=2.weeks, --author=NAME, -L 10,20:path for log, -L 10,20 for blame",
                    },
                },
                "required": ["cmd"],
            }),
        ),
        // The description is the whole of what a text-mode agent sees of it
        // (the hint clips at 100 chars), so the shape rides in it; the enum and
        // the limits are in the schema for the native path.
        mk(
            "todo",
            "for work with 3+ steps: keep a checklist, whole each time: {\"items\":[{\"text\":\u{2026},\"status\":\"pending\"}]}",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "items": {
                        "type": "array",
                        "maxItems": crew_hive::tools::todo::MAX_ITEMS,
                        "description": "the WHOLE list, in order: it replaces the last one, so send every item each time, ticked or not",
                        "items": {
                            "type": "object",
                            "properties": {
                                "text": {"type": "string", "maxLength": crew_hive::tools::todo::MAX_TEXT, "description": "one step, in a few words"},
                                "status": {
                                    "type": "string",
                                    "enum": ["pending", "in_progress", "done"],
                                    "description": "at most ONE item in_progress: the one you are on now",
                                },
                            },
                            "required": ["text", "status"],
                        },
                    },
                },
                "required": ["items"],
            }),
        ),
        mk(
            "list_dir",
            "list a directory (default .): {\"path\": \"src\"}",
            serde_json::json!({
                "type": "object",
                "properties": {"path": {"type": "string", "default": "."}},
            }),
        ),
    ];
    all.extend([super::sysexplore::tool(), super::decide::tool::tool()]);
    all.push(super::recall::known::know::tool::tool());
    all.extend(super::sysbgtools::tools());
    all
}

/// [`call_until`] for a caller with no task to stop.
pub(crate) fn call(tool: &str, args: &str) -> Result<String, String> {
    call_until(tool, args, &AtomicBool::new(false))
}

/// Dispatch one `sys` call. Errors return to the agent as `ERROR: …`. `stop` is the task's flag: a
/// `run` still going when it is set is killed.
pub(crate) fn call_until(tool: &str, args: &str, stop: &AtomicBool) -> Result<String, String> {
    if let Some(blocked) = read_only_block(tool, read_only()) {
        return Err(blocked);
    }
    let args = args.trim();
    let v: serde_json::Value = if args.is_empty() {
        serde_json::json!({})
    } else {
        serde_json::from_str(args).map_err(|e| format!("arguments are not valid JSON: {e}"))?
    };
    match tool {
        "run" => super::sysrun::run_until(str_arg(&v, "cmd")?, stop),
        "read_file" => {
            let path = super::sysworkspace::checked(str_arg(&v, "path")?, tool)?;
            if let Some(shot) = super::sysimage::read(&path) {
                return shot;
            }
            super::sysreadline::read(&path, &v)
        }
        "write_file" => {
            let path = super::sysworkspace::checked(str_arg(&v, "path")?, tool)?;
            super::syswrite::write_file(&path, str_arg(&v, "content")?)
        }
        "edit" => {
            let path = super::sysworkspace::checked(str_arg(&v, "path")?, tool)?;
            let mut args = v;
            args["path"] = serde_json::Value::String(path);
            super::editargs::edit(&args)
        }
        "list_dir" => {
            let path = super::sysworkspace::checked(
                v.get("path").and_then(|p| p.as_str()).unwrap_or("."),
                tool,
            )?;
            list_dir(&path)
        }
        "grep" | "glob" => {
            let path = super::sysworkspace::checked(
                v.get("path").and_then(|p| p.as_str()).unwrap_or("."),
                tool,
            )?;
            let mut args = v;
            args["path"] = serde_json::Value::String(path);
            if tool == "grep" {
                super::sysgrep::grep(&args)
            } else {
                super::sysgrep::glob(&args)
            }
        }
        "git" if workspace_only() => Err(
            "sys:git is disabled in CREW_SYS_MODE=workspace because its path arguments can reach outside the working directory".into(),
        ),
        "git" => super::sysgit::git(&v),
        "outline" => {
            let path = super::sysworkspace::checked(str_arg(&v, "path")?, tool)?;
            super::sysoutline::outline(&path)
        }
        "fetch" => super::sysfetch::fetch(str_arg(&v, "url")?),
        "search" => super::syssearch::search(str_arg(&v, "q")?),
        // The list is the task's, so the task's surface answers it
        // (`SessionTools::call`); here there is no task to keep it for.
        "explore" => Err("sys:explore runs inside a task, and this call is not in one".into()),
        "todo" => Err("sys:todo keeps a checklist for a task, and this call is not in one".into()),
        other => Err(format!(
            "unknown sys tool \u{201c}{other}\u{201d} \u{2014} available: run, read_file, write_file, edit, list_dir, grep, glob, outline, git, fetch, search, find_tools, todo, explore, decide, know, spawn, logs, kill"
        )),
    }
}

/// A required string argument, with an agent-readable error.
pub(super) fn str_arg<'a>(v: &'a serde_json::Value, key: &str) -> Result<&'a str, String> {
    v.get(key)
        .and_then(|s| s.as_str())
        .ok_or_else(|| format!("missing string argument \u{201c}{key}\u{201d}"))
}

/// Entries at most, so a huge directory can't flood the prompt.
const MAX_ENTRIES: usize = 500;

fn list_dir(path: &str) -> Result<String, String> {
    list_dir_with_mode(path, workspace_only())
}

fn list_dir_with_mode(path: &str, workspace: bool) -> Result<String, String> {
    let rd = std::fs::read_dir(path).map_err(|e| super::syspath::with_hint("list", path, e))?;
    let mut lines: Vec<String> = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Do not follow directory-entry symlinks in workspace mode; a broken
        // symlink or permissions error should not fail the whole listing.
        let metadata = if workspace {
            std::fs::symlink_metadata(entry.path())
        } else {
            std::fs::metadata(entry.path())
        };
        lines.push(match metadata {
            Ok(meta) if workspace && meta.file_type().is_symlink() => {
                format!("{name} (symlink)")
            }
            Ok(meta) if meta.is_dir() => format!("{name}/"),
            Ok(meta) => format!("{name} ({} B)", meta.len()),
            Err(_) => format!("{name} (?)"),
        });
    }
    lines.sort();
    let n = lines.len();
    lines.truncate(MAX_ENTRIES);
    if n > MAX_ENTRIES {
        lines.push(format!("\u{2026} {} more entries", n - MAX_ENTRIES));
    }
    Ok(lines.join("\n"))
}

#[cfg(test)]
#[path = "systools_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "syseditall_tests.rs"]
mod all_tests;
