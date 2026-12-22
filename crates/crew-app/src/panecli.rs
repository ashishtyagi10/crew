//! `crew pane ls|send|keys|capture|run|wait|events|status|resume|focus|label|close`:
//! drive a pane from a script or an agent (docs/plan/pane-control.md, Part 1).
//! Each call sends one request to the running crew and exits:
//! 0 ok, 1 the act failed, 2 bad command line, 3 no such pane (or more than
//! one), 4 crew not running or older than this command. `wait` and
//! `run --wait` exit with the command's own code instead ([`crate::panecli_run`]).
use crate::paneops::{CaptureWhat, Place};

pub(crate) use crate::panecli_out::{no_pane_text, outcome, USAGE};

/// The parsed command line.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Line {
    pub verb: String,
    pub pane: Option<String>,
    pub instance: Option<String>,
    pub json: bool,
    pub submit: bool,
    pub what: Option<CaptureWhat>,
    pub lines: Option<usize>,
    pub words: Vec<String>,
    /// `run`'s options.
    pub run: crate::paneops::RunSpec,
    pub wait: bool,
    pub for_ms: Option<u64>,
    /// `events`: focus moves too.
    pub all: bool,
    /// `--help`, `-h`, or `help` as the verb: print the usage, exit 0.
    pub help: bool,
    /// `label --clear`.
    pub clear: bool,
    /// `capture --unwrap`: soft-wrapped rows joined (done by the crew).
    pub unwrap: bool,
    /// `capture --trim`: blank lines at the start dropped too (done here).
    pub trim: bool,
    pub off: bool,
}

/// Parse `args` (after `pane`), or say what is wrong.
pub(crate) fn parse(args: &[String]) -> Result<Line, String> {
    let mut l = Line::default();
    let mut it = args.iter();
    l.verb = it.next().cloned().ok_or("no verb")?;
    l.help = matches!(l.verb.as_str(), "help" | "--help" | "-h");
    while let Some(a) = it.next() {
        let mut value = || it.next().cloned().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "-p" | "--pane" => l.pane = Some(value()?),
            "--instance" => l.instance = Some(value()?),
            "--lines" => l.lines = Some(value()?.parse().map_err(|_| "--lines takes a number")?),
            "--json" => l.json = true,
            "--all" => l.all = true,
            "--clear" => l.clear = true,
            "--unwrap" => l.unwrap = true,
            "--trim" => l.trim = true,
            "--off" => l.off = true,
            "-h" | "--help" => l.help = true,
            "--submit" => l.submit = true,
            "--scrollback" => l.what = Some(CaptureWhat::Scrollback),
            "--last-command" => l.what = Some(CaptureWhat::LastCommand),
            "--label" => l.run.label = Some(value()?),
            "--cwd" => l.run.cwd = Some(value()?),
            "--here" => l.run.place = Place::Here,
            "--tab" => l.run.place = Place::Tab,
            "--hidden" => l.run.place = Place::Hidden,
            "--focus" => l.run.focus = true,
            "--close" => l.run.close = true,
            "--shell" => match value()?.as_str() {
                "none" => l.run.direct = true,
                _ => return Err("--shell takes only `none`".into()),
            },
            "--wait" => l.wait = true,
            "--for" => l.for_ms = Some(crate::panecli_run::duration_ms(&value()?)?),
            "--" => l.words.extend(it.by_ref().cloned()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ => {
                l.words.push(a.clone());
                // A command's own options are its, not ours.
                if l.verb == "run" {
                    l.words.extend(it.by_ref().cloned());
                }
            }
        }
    }
    Ok(l)
}

/// The pane a line acts on: `-p`, else `$CREW_PANE` (this crew only), else
/// `None`, the focused pane.
pub(crate) fn target(l: &Line, crew_pane: Option<String>) -> Option<String> {
    l.pane.clone().or_else(|| match l.instance {
        Some(_) => None,
        None => crew_pane.filter(|p| !p.is_empty()),
    })
}

/// `crew pane …`. The exit code.
pub(crate) fn run(args: &[String]) -> i32 {
    let l = match parse(args) {
        Ok(l) => l,
        Err(why) => return usage(&why),
    };
    if l.help {
        println!("{USAGE}");
        return 0;
    }
    if l.verb == "events" {
        return crate::panecli_events::run(&l);
    }
    let req = match crate::panecli_req::request(&l) {
        Ok(r) => r,
        Err(why) => return usage(&why),
    };
    let path = socket_for(l.instance.as_deref(), std::env::var("CREW_INSTANCE").ok());
    let got = crate::ipcwire::call(&path, &req);
    if l.verb == "wait" || (l.verb == "run" && l.wait) {
        return crate::panecli_run::follow(&path, got, &l);
    }
    let (out, code) = outcome(got, &l);
    match code {
        0 => print!("{out}"),
        _ => eprintln!("{out}"),
    }
    code
}

/// The socket to dial: `--instance`, else this crew's own (`$CREW_INSTANCE`,
/// which every pane of a named crew has), else the default crew's. Ignoring
/// the env would send a named crew's `pane:7` to the default crew.
pub(crate) fn socket_for(instance: Option<&str>, env: Option<String>) -> std::path::PathBuf {
    crate::ipc::socket_path_for(instance.or(env.as_deref()))
}

pub(crate) fn usage(why: &str) -> i32 {
    eprintln!("crew pane: {why}\n{USAGE}");
    2
}

#[cfg(test)]
#[path = "panecli_tests.rs"]
mod tests;
