//! A program's OSC 7501 or 7577 report that came over crew's socket instead
//! of through the pty (child module of `pty`; resume plan B3). Claude Code
//! runs its hooks with no controlling terminal, so `/dev/tty` cannot be
//! opened there; `crew hook` hands crew the sequence it would have written.
//!
//! The sequence goes through the same checks a written one does: the status
//! parser, and the 7577 token, time and owner checks. It never reaches the
//! terminal's parser, so it cannot land inside an escape sequence the
//! program is part way through writing.

use super::PtyTerm;
use crate::osc::MAX_PAYLOAD;
use crate::osc7501::{parse, Report};

impl PtyTerm {
    /// Take one whole sequence, `ESC ] 7501|7577 ; body` then `ESC \` or
    /// BEL. `Err` says why it changed nothing it could know about; a 7577
    /// report the checks ignore (a bad mac, a dead owner) is still `Ok`,
    /// exactly as when a program writes one.
    pub fn accept_report(&mut self, seq: &str) -> Result<(), String> {
        let (osc, body, term) = split(seq).ok_or("not one OSC 7501 or 7577 sequence")?;
        match osc {
            Osc::Status => match parse(body, term) {
                // The answer goes to the program's input, and here the asker
                // is not the program.
                Some(Report::Query) => return Err("a 7501 query needs a terminal".into()),
                Some(_) => self.core.status_mut().accept(body, term),
                None => return Err("a pane would ignore this 7501 report".into()),
            },
            Osc::Resume => self.check_resume(vec![body.to_vec()]),
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Osc {
    Status,
    Resume,
}

/// `(which, body, terminator length)`, or `None` when `seq` is not exactly
/// one 7501 or 7577 sequence with a printable body the sniffer would hold.
pub(crate) fn split(seq: &str) -> Option<(Osc, &[u8], usize)> {
    let rest = seq.strip_prefix("\x1b]")?;
    let (num, rest) = rest.split_once(';')?;
    let osc = match num {
        "7501" => Osc::Status,
        "7577" => Osc::Resume,
        _ => return None,
    };
    let (body, term) = match (rest.strip_suffix("\x1b\\"), rest.strip_suffix('\x07')) {
        (Some(b), _) => (b, 2),
        (None, Some(b)) => (b, 1),
        (None, None) => return None,
    };
    let printable = body.bytes().all(|b| (0x20..0x7f).contains(&b));
    (printable && body.len() < MAX_PAYLOAD).then_some((osc, body.as_bytes(), term))
}

#[cfg(test)]
#[path = "ptyreport_tests.rs"]
mod tests;
