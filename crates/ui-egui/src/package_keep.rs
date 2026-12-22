//! The browser edition keeps the packages installed from webR's package site
//! (P8.5.12d). webR's R starts with only the packages that come with it, so a
//! page that installed `dplyr` for Stata mode asked for it again at every
//! visit. After a command that installed or removed packages, R packs the ones
//! beyond the base set into one file, and the bytes go to the browser's
//! database; the next visit puts them back before anything is asked of them,
//! when they were built for the same R. Nothing is fetched from the network.
//!
//! R is asked through hidden queries, so History, the log and Results are not
//! touched (a line in Results says when packages came back). Nothing here fails
//! loudly: a set of packages too large for the browser to keep, or a browser
//! that will not keep it, is told once.

use std::path::Path;

use rcraft_engine::{CommandId, Engine, FileTake, QueryId};

use crate::workspace_keep::Fetch;

/// The database key.
pub const KEY: &str = "packages";

/// Where R writes the packed packages, in webR's file system.
pub const FILE: &str = "/tmp/rcraft-packages.tgz";

/// Where the browser puts the kept bytes, for R to unpack.
const GIVEN: &str = "rcraft-packages.tgz";

/// Largest set of packages kept, in bytes.
const MAX_BYTES: u64 = 300 * 1_000_000;

/// The first line of every packed file: the R it was built for. A set built
/// for another R (webR was updated) is not put back.
const TAG_FILE: &str = ".rcraft-packages-tag";

/// R code that packs the packages beyond R's base and recommended ones, from
/// R's first library, into `out`. Says `kept` and their names, or `none`.
pub fn pack_code(out: &str) -> String {
    format!(
        "local({{ lib <- .libPaths()[1]\n\
         base <- rownames(utils::installed.packages(priority = c(\"base\", \"recommended\")))\n\
         mine <- setdiff(list.files(lib), base)\n\
         mine <- mine[file.exists(file.path(lib, mine, \"DESCRIPTION\"))]\n\
         out <- {out}\n\
         if (!length(mine)) {{ unlink(out); cat(\"none\") }} else {{\n\
         writeLines(paste(R.version.string, R.version$platform), file.path(lib, \"{TAG_FILE}\"))\n\
         old <- setwd(lib)\n\
         ok <- tryCatch({{ utils::tar(out, c(\"{TAG_FILE}\", mine), compression = \"gzip\", tar = \"internal\"); TRUE }}, \
         error = function(e) FALSE)\n\
         setwd(old)\n\
         if (ok) cat(\"kept\", mine) else cat(\"failed\") }} }})",
        out = rcraft_rcodegen::r_string(out)
    )
}

/// R code that puts the packages packed in the file at `path` back into R's
/// first library: only when they were built for this R, and never over a
/// package that is already there. Says `restored` and their names, `other`
/// when they were built for another R, or `failed`.
pub fn unpack_code(path: &str) -> String {
    format!(
        "local({{ lib <- .libPaths()[1]\n\
         f <- {path}\n\
         tag <- paste(R.version.string, R.version$platform)\n\
         d <- tempfile(); dir.create(d)\n\
         have <- tryCatch({{ utils::untar(f, files = \"{TAG_FILE}\", exdir = d, tar = \"internal\")\n\
         readLines(file.path(d, \"{TAG_FILE}\"), warn = FALSE)[1] }}, error = function(e) \"\")\n\
         if (!identical(have, tag)) {{ cat(if (nzchar(have)) \"other\" else \"failed\") }} else {{\n\
         before <- list.files(lib)\n\
         every <- utils::untar(f, list = TRUE, tar = \"internal\")\n\
         top <- sub(\"/.*$\", \"\", every)\n\
         files <- every[!(top %in% before) & top != \"{TAG_FILE}\"]\n\
         ok <- tryCatch({{ if (length(files)) utils::untar(f, files = files, exdir = lib, tar = \"internal\"); TRUE }}, \
         error = function(e) FALSE)\n\
         if (ok) cat(\"restored\", setdiff(list.files(lib), before)) else cat(\"failed\") }} }})",
        path = rcraft_rcodegen::r_string(path)
    )
}

/// Whether a command's code may have changed which packages are installed.
pub fn changes_packages(code: &str) -> bool {
    ["install.packages(", "webr::install(", "remove.packages("]
        .iter()
        .any(|word| code.contains(word))
}

/// The package names in an answer such as `kept a b c`.
fn names_after<'a>(word: &str, text: &'a str) -> Vec<&'a str> {
    text.trim()
        .strip_prefix(word)
        .map(|rest| rest.split_whitespace().collect())
        .unwrap_or_default()
}

/// What a look at the job found.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    /// Packages from the last visit are back, by name.
    Restored(Vec<String>),
    /// The installed packages are in the browser's database.
    Kept,
    /// It could not be done, and why.
    Problem(String),
}

#[derive(Debug, Default)]
enum Restore {
    /// Asking the database for the packages of the last visit.
    #[default]
    Looking,
    /// They are here; R is not free to take them yet.
    Have(Vec<u8>),
    /// The browser is putting the file in R's file system, at this path.
    Giving(String),
    /// R was asked to unpack them.
    Asked(QueryId),
    /// Nothing more to put back.
    Done,
}

#[derive(Debug, Default)]
enum Keep {
    #[default]
    Idle,
    /// R was asked to pack, after this command.
    Asked(QueryId),
    /// R packed; its file is being read.
    Reading,
}

#[derive(Debug, Default)]
pub struct PackageKeep {
    fetch: Fetch,
    restore: Restore,
    keep: Keep,
    /// The newest command looked at for an install.
    checked: CommandId,
}

impl PackageKeep {
    /// Called every frame while R is ready.
    pub fn tick(&mut self, engine: &mut Engine) -> Step {
        match std::mem::take(&mut self.restore) {
            Restore::Looking => {
                self.fetch.look(KEY);
                if self.fetch.is_asking() {
                    self.restore = Restore::Looking;
                    return Step::Nothing;
                }
                self.restore = match self.fetch.take() {
                    Some(bytes) => Restore::Have(bytes),
                    None => Restore::Done,
                };
                Step::Nothing
            }
            Restore::Have(bytes) => {
                if !engine.is_quiet() || crate::platform::sending() {
                    self.restore = Restore::Have(bytes);
                } else if let Some(path) = crate::platform::give_to_r(GIVEN, &bytes) {
                    self.restore = Restore::Giving(path);
                } else {
                    self.restore = Restore::Done;
                }
                Step::Nothing
            }
            Restore::Giving(path) => {
                if crate::platform::sending() {
                    self.restore = Restore::Giving(path);
                    return Step::Nothing;
                }
                self.restore = Restore::Asked(engine.query(&unpack_code(&path)));
                Step::Nothing
            }
            Restore::Asked(id) => {
                let Some(answer) = engine.query_result(id) else {
                    self.restore = Restore::Asked(id);
                    return Step::Nothing;
                };
                self.restore = Restore::Done;
                // the newest command is not an install the packages came from
                self.checked = engine.history().entries().last().map_or(0, |h| h.id);
                let names = names_after("restored", &answer.text);
                if answer.ok && !names.is_empty() {
                    Step::Restored(names.into_iter().map(str::to_string).collect())
                } else {
                    Step::Nothing
                }
            }
            Restore::Done => {
                self.restore = Restore::Done;
                self.keep_step(engine)
            }
        }
    }

    /// Packs and keeps the packages once R is idle after a command that may
    /// have changed them.
    fn keep_step(&mut self, engine: &mut Engine) -> Step {
        match std::mem::take(&mut self.keep) {
            Keep::Idle => {
                if !engine.is_quiet() {
                    return Step::Nothing;
                }
                let newest = engine.history().entries().last().map_or(0, |h| h.id);
                if newest == self.checked {
                    return Step::Nothing;
                }
                let changed = engine
                    .history()
                    .entries()
                    .iter()
                    .filter(|h| h.id > self.checked)
                    .any(|h| changes_packages(&h.code));
                self.checked = newest;
                if changed {
                    self.keep = Keep::Asked(engine.query(&pack_code(FILE)));
                }
                Step::Nothing
            }
            Keep::Asked(id) => {
                let Some(answer) = engine.query_result(id) else {
                    self.keep = Keep::Asked(id);
                    return Step::Nothing;
                };
                if !answer.ok || answer.text.trim() == "failed" {
                    return Step::Problem(
                        "R could not pack your installed packages for the browser to keep.".into(),
                    );
                }
                if answer.text.trim() == "none" {
                    crate::platform::blob_remove(KEY);
                    return Step::Nothing;
                }
                self.keep = Keep::Reading;
                Step::Nothing
            }
            Keep::Reading => match engine.read_written(Path::new(FILE), MAX_BYTES) {
                FileTake::Later => {
                    self.keep = Keep::Reading;
                    Step::Nothing
                }
                FileTake::Bytes(bytes) => {
                    crate::platform::blob_put(KEY, bytes);
                    Step::Kept
                }
                FileTake::TooLarge => Step::Problem(format!(
                    "Your installed packages are over {} MB, too large for the browser to keep; \
                     they will be asked for again at the next visit.",
                    MAX_BYTES / 1_000_000
                )),
                FileTake::Failed(why) => Step::Problem(format!(
                    "The browser could not read your installed packages from R to keep them: {why}"
                )),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_commands_that_install_or_remove_packages_repack() {
        assert!(changes_packages("install.packages(\"dplyr\")"));
        assert!(changes_packages("webr::install(\"tibble\")"));
        assert!(changes_packages("remove.packages(\"dplyr\")"));
        assert!(!changes_packages("library(dplyr)"));
        assert!(!changes_packages("summary(lm(mpg ~ wt, mtcars))"));
    }

    #[test]
    fn names_are_read_after_the_word() {
        assert_eq!(
            names_after("kept", "kept R6 cli dplyr"),
            ["R6", "cli", "dplyr"]
        );
        assert_eq!(names_after("restored", " restored a b \n"), ["a", "b"]);
        assert!(names_after("restored", "none").is_empty());
        assert!(names_after("restored", "restored").is_empty());
    }

    #[test]
    fn the_codes_name_the_file_and_the_tag() {
        let pack = pack_code(FILE);
        assert!(pack.contains(FILE) && pack.contains(TAG_FILE));
        let unpack = unpack_code("/home/web_user/uploads/rcraft-packages.tgz");
        assert!(
            unpack.contains("/home/web_user/uploads/rcraft-packages.tgz")
                && unpack.contains(TAG_FILE)
        );
    }
}
