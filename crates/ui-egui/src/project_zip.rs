//! A project as one `.zip` file (P8.5.5c): the browser edition cannot write
//! a folder, so Save project downloads the project's files in a zip and Open
//! project reads one back. The zip holds the same files as a project folder
//! (see `project`): the `.rcraft` file, the script, the log, R's saved
//! objects, the package list and the plan, so a zip opens on the desktop
//! after it is unpacked, and a folder zipped by hand opens in the browser.

use rcraft_rdata::pack::zip;
use rcraft_rdata::unpack::open_folder;

use rcraft_engine::{CommandId, Engine, FileTake, Outcome};

use crate::project::{Project, ENDING};

/// Most bytes a project zip may unpack to.
pub const MAX_UNPACKED: u64 = 1_000_000_000;

/// Where R writes the files of the project being saved, in its file system.
pub const FOLDER: &str = "/tmp/rcraft-project";

/// The project's files, ready to be zipped.
pub struct Parts<'a> {
    pub project: &'a Project,
    pub script: &'a str,
    pub log: &'a str,
    /// The kept plan, as its Markdown file.
    pub plan: Option<&'a str>,
    /// R's saved objects (`None`: R saved none).
    pub workspace: Option<&'a [u8]>,
    pub packages: Option<&'a [u8]>,
}

/// The zip of a project.
pub fn pack(parts: &Parts) -> Result<Vec<u8>, String> {
    let p = parts.project;
    let project_file = format!("{}.{ENDING}", file_stem(&p.name));
    let project_text = p.to_text();
    let mut files: Vec<(&str, &[u8])> = vec![
        (&project_file, project_text.as_bytes()),
        (&p.script, parts.script.as_bytes()),
        (&p.log, parts.log.as_bytes()),
    ];
    if let Some(bytes) = parts.workspace {
        files.push((&p.workspace, bytes));
    }
    if let Some(bytes) = parts.packages {
        files.push((&p.packages, bytes));
    }
    if let Some(plan) = parts.plan {
        files.push((rcraft_catalog::plan_file::FILE, plan.as_bytes()));
    }
    zip(&files)
}

/// Largest saved-objects file read back from R, in bytes.
const MAX_FILE_BYTES: u64 = 500_000_000;

/// A project being saved: R writes its objects and package list into
/// [`FOLDER`], then the files are read back and zipped.
pub struct SaveJob {
    pub command: CommandId,
    pub project: Project,
    pub script: String,
    pub log: String,
    pub plan: Option<String>,
    workspace: Option<Option<Vec<u8>>>,
    packages: Option<Option<Vec<u8>>>,
}

impl SaveJob {
    pub fn new(
        command: CommandId,
        project: Project,
        script: String,
        log: String,
        plan: Option<String>,
    ) -> SaveJob {
        SaveJob {
            command,
            project,
            script,
            log,
            plan,
            workspace: None,
            packages: None,
        }
    }

    /// Called every frame while R is ready: `None` until the zip is ready,
    /// then the zip or what went wrong.
    pub fn step(&mut self, engine: &mut Engine) -> Option<Result<Vec<u8>, String>> {
        match engine.history().get(self.command).and_then(|h| h.outcome) {
            None => return None,
            Some(Outcome::Ok) => {}
            Some(_) => return Some(Err("R could not save the project's objects.".into())),
        }
        let mut read = |slot: &mut Option<Option<Vec<u8>>>, name: &str| -> Result<(), String> {
            if slot.is_some() {
                return Ok(());
            }
            let path = std::path::Path::new(FOLDER).join(name);
            match engine.take_written(&path, MAX_FILE_BYTES) {
                FileTake::Later => {}
                FileTake::Bytes(bytes) => *slot = Some(Some(bytes)),
                FileTake::TooLarge => {
                    return Err(format!(
                        "{name} is over {} MB, too big for the browser to save.",
                        MAX_FILE_BYTES / 1_000_000
                    ))
                }
                // a file R did not write is a project without it
                FileTake::Failed(_) => *slot = Some(None),
            }
            Ok(())
        };
        let (workspace, packages) = (
            self.project.workspace.clone(),
            self.project.packages.clone(),
        );
        if let Err(e) = read(&mut self.workspace, &workspace) {
            return Some(Err(e));
        }
        if let Err(e) = read(&mut self.packages, &packages) {
            return Some(Err(e));
        }
        let (Some(workspace), Some(packages)) = (&self.workspace, &self.packages) else {
            return None;
        };
        Some(pack(&Parts {
            project: &self.project,
            script: &self.script,
            log: &self.log,
            plan: self.plan.as_deref(),
            workspace: workspace.as_deref(),
            packages: packages.as_deref(),
        }))
    }
}

/// What a project zip holds.
#[derive(Debug, PartialEq, Eq)]
pub struct Opened {
    pub project: Project,
    pub script: String,
    pub plan: Option<String>,
    pub workspace: Option<Vec<u8>>,
    pub packages: Option<String>,
}

/// The last part of a path inside the zip: a project zipped with its folder
/// has its files one level down.
fn base(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

/// Reads a project zip (`name` is the file's name, for messages).
pub fn read(bytes: &[u8], name: &str) -> Result<Opened, String> {
    let files = open_folder(bytes, name, MAX_UNPACKED)
        .map_err(|e| format!("{name}: {e}"))?
        .ok_or_else(|| format!("{name} is not a zip"))?;
    let find = |wanted: &str| files.iter().find(|f| base(&f.name) == wanted);
    let ending = format!(".{ENDING}");
    let project_file = files
        .iter()
        .find(|f| base(&f.name).to_ascii_lowercase().ends_with(&ending))
        .ok_or_else(|| format!("{name} has no .{ENDING} project file in it"))?;
    let text = String::from_utf8(project_file.bytes.clone())
        .map_err(|_| format!("{} is not text", project_file.name))?;
    let project = Project::parse(&text)?;
    let script = find(&project.script)
        .map(|f| String::from_utf8_lossy(&f.bytes).replace("\r\n", "\n"))
        .unwrap_or_default();
    Ok(Opened {
        script,
        plan: find(rcraft_catalog::plan_file::FILE)
            .and_then(|f| String::from_utf8(f.bytes.clone()).ok()),
        workspace: find(&project.workspace).map(|f| f.bytes.clone()),
        packages: find(&project.packages).and_then(|f| String::from_utf8(f.bytes.clone()).ok()),
        project,
    })
}

/// A file name made from a project's name (no folders, no odd characters).
pub fn file_stem(name: &str) -> String {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let clean = clean.trim_matches(['.', ' ']).to_string();
    if clean.is_empty() {
        "project".into()
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        Project::new("wages study", false)
    }

    #[test]
    fn a_project_zip_opens_with_everything_in_it() {
        let p = project();
        let zipped = pack(&Parts {
            project: &p,
            script: "x <- 1\r\ny <- 2\n",
            log: "> x <- 1\n",
            plan: Some("# Plan\n"),
            workspace: Some(&[1, 2, 3, 0, 255]),
            packages: Some(b"# RCraft package list (version 1)\n"),
        })
        .unwrap();
        let opened = read(&zipped, "wages study.zip").unwrap();
        assert_eq!(opened.project, p);
        assert_eq!(opened.script, "x <- 1\ny <- 2\n");
        assert_eq!(opened.plan.as_deref(), Some("# Plan\n"));
        assert_eq!(opened.workspace.as_deref(), Some(&[1, 2, 3, 0, 255][..]));
        assert!(opened
            .packages
            .unwrap()
            .starts_with("# RCraft package list"));
    }

    #[test]
    fn a_project_with_nothing_but_its_script_still_opens() {
        let p = project();
        let zipped = pack(&Parts {
            project: &p,
            script: "1 + 1",
            log: "",
            plan: None,
            workspace: None,
            packages: None,
        })
        .unwrap();
        let opened = read(&zipped, "p.zip").unwrap();
        assert_eq!(opened.script, "1 + 1");
        assert!(opened.workspace.is_none() && opened.plan.is_none());
    }

    #[test]
    fn a_zip_without_a_project_file_or_not_a_zip_is_told_plainly() {
        let zipped = zip(&[("notes.txt", b"hi")]).unwrap();
        assert!(read(&zipped, "a.zip").unwrap_err().contains("no .rcraft"));
        assert!(read(b"plain text", "a.zip").is_err());
        assert!(read(&zip(&[("x.rcraft", b"nope")]).unwrap(), "a.zip").is_err());
    }

    #[test]
    fn a_project_zipped_inside_its_folder_opens_too() {
        let p = project();
        let text = p.to_text();
        let zipped = zip(&[
            ("wages/wages.rcraft", text.as_bytes()),
            ("wages/script.R", b"y"),
        ])
        .unwrap();
        assert_eq!(read(&zipped, "w.zip").unwrap().script, "y");
    }

    #[test]
    fn file_names_are_clean() {
        assert_eq!(file_stem("wages study"), "wages study");
        assert_eq!(file_stem("a/b\\c:d"), "a_b_c_d");
        assert_eq!(file_stem("  ..  "), "project");
    }
}
