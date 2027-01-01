//! P2C.17g: asdocx's saved defaults in the browser edition. `asdocx
//! setdefaults` keeps them in a file the R helper writes (`asdoc.R`,
//! `stata_ad_defaults_file`). On the desktop that file is `asdocx.txt` in
//! RCraft's own folder and stays there. webR's files start empty on every
//! visit, so the browser names a file for them
//! (`options(rcraft.asdocx_defaults)`), puts the text it kept there when R
//! is ready, and after a command that ran `asdocx setdefaults` keeps the
//! file's text again in its storage.
//!
//! R is asked through hidden queries, so History, the log and Results are
//! not touched. Nothing here fails loudly: a browser that will not keep the
//! text leaves the defaults for this visit only.

use rcraft_engine::{CommandId, Engine, QueryId};

/// The storage key.
pub const KEY: &str = "asdocx-defaults";

/// Where R keeps the defaults in webR's file system.
pub const FILE: &str = "/home/web_user/.rcraft/asdocx.txt";

/// Largest text kept, in bytes (a few lines are expected).
const MAX_BYTES: usize = 64 * 1024;

/// R that names the file and puts the kept text in it.
pub fn start_code(kept: Option<&str>) -> String {
    let file = rcraft_rcodegen::r_string(FILE);
    let mut code = format!("local({{ options(rcraft.asdocx_defaults = {file})");
    if let Some(text) = kept.filter(|t| !t.is_empty() && t.len() <= MAX_BYTES) {
        code.push_str(&format!(
            "; dir.create(dirname({file}), showWarnings = FALSE, recursive = TRUE); \
             writeBin(charToRaw(enc2utf8({})), {file})",
            rcraft_rcodegen::r_string(text)
        ));
    }
    code.push_str(" })");
    code
}

/// R that says what the file holds: `kept` and its text, or `none`.
pub fn read_code() -> String {
    let file = rcraft_rcodegen::r_string(FILE);
    format!(
        "local({{ f <- {file}; if (!file.exists(f)) cat(\"none\") else \
         cat(\"kept\\n\", rawToChar(readBin(f, \"raw\", min(file.info(f)$size, {MAX_BYTES}))), sep = \"\") }})"
    )
}

/// Whether a command's code ran `asdocx setdefaults`.
pub fn sets_defaults(code: &str) -> bool {
    code.contains("stata_ad_setdefaults(")
}

/// What the answer to [`read_code`] asks the storage to do: keep this text,
/// or (`Some("")`) forget it; `None` when R could not say.
fn kept_text(text: &str) -> Option<&str> {
    if text.trim() == "none" {
        return Some("");
    }
    text.strip_prefix("kept\n")
}

#[derive(Debug, Default)]
enum Stage {
    /// R has not been told where the file is.
    #[default]
    Start,
    /// It was told; this is the newest command looked at.
    Watching,
    /// R was asked for the file's text.
    Asked(QueryId),
}

#[derive(Debug, Default)]
pub struct DefaultsKeep {
    stage: Stage,
    checked: CommandId,
}

impl DefaultsKeep {
    /// Called every frame while R is ready (the browser only).
    pub fn tick(&mut self, engine: &mut Engine) {
        match std::mem::take(&mut self.stage) {
            Stage::Start => {
                if !engine.is_quiet() || crate::platform::sending() {
                    return;
                }
                let kept = crate::platform::store_get(KEY);
                let _ = engine.query(&start_code(kept.as_deref()));
                self.checked = engine.history().entries().last().map_or(0, |h| h.id);
                self.stage = Stage::Watching;
            }
            Stage::Watching => {
                self.stage = Stage::Watching;
                if !engine.is_quiet() {
                    return;
                }
                let newest = engine.history().entries().last().map_or(0, |h| h.id);
                if newest == self.checked {
                    return;
                }
                let set = engine
                    .history()
                    .entries()
                    .iter()
                    .filter(|h| h.id > self.checked)
                    .any(|h| sets_defaults(&h.code));
                self.checked = newest;
                if set {
                    self.stage = Stage::Asked(engine.query(&read_code()));
                }
            }
            Stage::Asked(id) => {
                let Some(answer) = engine.query_result(id) else {
                    self.stage = Stage::Asked(id);
                    return;
                };
                self.stage = Stage::Watching;
                match kept_text(&answer.text).filter(|_| answer.ok) {
                    Some("") => crate::platform::store_remove(KEY),
                    Some(text) => {
                        let _ = crate::platform::store_put(KEY, text);
                    }
                    None => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_setdefaults_is_kept_again() {
        assert!(sets_defaults(
            "stata_ad_setdefaults(list(list(key = \"fs\", shown = \"fs(11)\", value = list(fs = 11))))"
        ));
        assert!(sets_defaults("stata_ad_setdefaults(clear = TRUE)"));
        assert!(!sets_defaults("stata_ad_resetfmt()"));
        assert!(!sets_defaults("stata_ad_cmd(TRUE, save = NULL)"));
    }

    #[test]
    fn the_answer_says_keep_or_forget() {
        assert_eq!(
            kept_text("kept\nfs\tfs(11)\tfs\tn\t11\n"),
            Some("fs\tfs(11)\tfs\tn\t11\n")
        );
        assert_eq!(kept_text("none"), Some(""));
        assert_eq!(kept_text("Error in readBin"), None);
    }

    #[test]
    fn the_start_names_the_file_and_writes_what_was_kept() {
        let none = start_code(None);
        assert!(none
            .contains("options(rcraft.asdocx_defaults = \"/home/web_user/.rcraft/asdocx.txt\")"));
        assert!(!none.contains("writeBin"));
        let some = start_code(Some("# RCraft\nfs\tfs(11)\tfs\tn\t11\n"));
        assert!(
            some.contains("writeBin") && some.contains("fs(11)"),
            "{some}"
        );
        // too much text is not handed back
        let big = "x".repeat(MAX_BYTES + 1);
        assert!(!start_code(Some(&big)).contains("writeBin"));
    }
}
