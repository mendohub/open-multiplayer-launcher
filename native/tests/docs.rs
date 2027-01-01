//! The documentation has to say what the code is like now: what it names has
//! to exist, and every file has to be in it.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn files(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let files = fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path());
    files.filter(|file| file.extension().is_some_and(|found| found == extension)).collect()
}

fn name(file: &Path) -> String {
    file.file_name().unwrap().to_string_lossy().into_owned()
}

fn documents() -> Vec<PathBuf> {
    let mut documents = files(&root().join("docs/dev"), "md");
    documents.extend(files(&root().join("docs"), "md"));
    documents.extend(["AGENTS.md", "README.md", "README.en.md"].map(|name| root().join(name)));
    documents
}

/// The texts between those marks.
fn between<'a>(text: &'a str, start: &'a str, end: &'a str) -> impl Iterator<Item = &'a str> {
    text.split(start).skip(1).filter_map(move |rest| Some(rest.split_once(end)?.0))
}

/// What is written as code, without the blocks of several lines.
fn code(text: &str) -> Vec<&str> {
    let lines = text.lines().filter(|line| !line.trim_start().starts_with("```"));
    lines.flat_map(|line| line.split('`').skip(1).step_by(2)).collect()
}

/// The links of GitHub to the titles of a document.
fn anchors(text: &str) -> HashSet<String> {
    let titles = text.lines().filter(|line| line.starts_with('#'));
    let anchor = |title: &str| {
        let title = title.trim_start_matches('#').trim().to_lowercase().replace(' ', "-");
        title.chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_')).collect()
    };
    titles.map(anchor).collect()
}

#[test]
fn every_file_is_explained() {
    for (dir, extension, document) in [("src", "rs", "modules.md"), ("ui", "slint", "interface.md")]
    {
        let text = read(&root().join("docs/dev").join(document));
        for file in files(&root().join("native").join(dir), extension) {
            let name = name(&file);
            assert!(text.contains(&format!("| `{name}` |")), "{name} is not in {document}");
        }
    }
}

/// Each row of the tables of `modules.md`: the file, what it does, and names
/// that are in it.
#[test]
fn what_the_modules_offer_exists() {
    for line in read(&root().join("docs/dev/modules.md")).lines() {
        let cells: Vec<_> = line.split('|').map(str::trim).collect();
        let [_, file, _, offered, _] = cells[..] else { continue };
        let Some(file) = code(file).first().copied().filter(|file| file.ends_with(".rs")) else {
            continue;
        };
        let source = read(&root().join("native/src").join(file));
        for offered in code(offered) {
            let name = offered.rsplit([':', ' ']).next().unwrap();
            assert!(source.contains(name), "{file} does not have {offered}");
        }
    }
}

#[test]
fn what_is_named_exists() {
    let native = root().join("native");
    for document in documents() {
        let text = read(&document);
        for named in code(&text) {
            let is_path = named.ends_with(".rs") || named.ends_with(".slint");
            if !is_path || named.contains([' ', '*', '<']) || named.starts_with('.') {
                continue;
            }
            let dirs = [root(), native.clone(), native.join("src"), native.join("ui")];
            let exists = dirs.iter().any(|dir| dir.join(named).is_file());
            assert!(exists, "{} names {named}", document.display());
        }
    }
}

#[test]
fn links_lead_somewhere() {
    for document in documents() {
        let text = read(&document);
        for link in between(&text, "](", ")") {
            if link.contains("://") || link.contains(char::is_whitespace) {
                continue;
            }
            let (file, anchor) = link.split_once('#').unwrap_or((link, ""));
            let target = match file {
                "" => document.clone(),
                file => document.parent().unwrap().join(file),
            };
            assert!(target.exists(), "{} links to {link}", document.display());
            let is_found = anchor.is_empty() || anchors(&read(&target)).contains(anchor);
            assert!(is_found, "{} links to {link}", document.display());
        }
    }
}
