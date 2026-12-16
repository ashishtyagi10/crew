//! Reading and writing the files `crew skill setup` touches: the skill
//! folder, the settings file, and a write that a reader never sees half of.

use std::path::Path;

use crate::skilljson::Json;
use crate::skillsetup::Target;

/// What a skill folder holds: SKILL.md's text if it exists, and whether
/// anything else is in the folder.
pub(crate) fn read_skill(t: &Target) -> (Option<String>, bool) {
    let md = std::fs::read(t.skill_md())
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    let others = std::fs::read_dir(&t.dir)
        .map(|rd| rd.flatten().any(|e| e.file_name() != "SKILL.md"))
        .unwrap_or(false);
    (md, others)
}

/// The settings file's text and value; `None` when there is no file.
pub(crate) fn read_settings(p: &Path) -> Result<Option<(String, Json)>, String> {
    let text = match std::fs::read_to_string(p) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read it: {e}")),
    };
    match Json::parse(&text) {
        Ok(j) => Ok(Some((text, j))),
        Err(e) => Err(format!("not JSON ({e}); crew leaves the file alone")),
    }
}

/// Write `text` to `p` by a rename, so a reader never sees half a file. A
/// symlinked file (a dotfiles repo) is written where the link points, and an
/// existing file keeps its permissions.
pub(crate) fn write_file(p: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let real = match std::fs::symlink_metadata(p) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(p)?,
        _ => p.to_path_buf(),
    };
    let dir = real.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let name = real.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = dir.join(format!(".{name}.crew-{}.tmp", std::process::id()));
    let perms = std::fs::metadata(&real).ok().map(|m| m.permissions());
    let wrote = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        match perms {
            Some(p) => f.set_permissions(p),
            None => Ok(()),
        }
    });
    match wrote.and_then(|()| std::fs::rename(&tmp, &real)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}
