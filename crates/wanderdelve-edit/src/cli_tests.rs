use clap::Parser;
use serde_json::{Value, json};
use wanderdelve_source::land::Land;
use wanderdelve_source::{Manifest, Package};

use crate::cli::{Cli, run};

/// A package's source in a temp dir: an item, and Lands `lands`, each with a zone and settings.
pub(crate) fn package(lands: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let record = |v: Value| v.as_object().unwrap().clone();
    package
        .records
        .insert(
            "items",
            "pebble",
            record(json!({"id": "pebble", "name": "Pebble"})),
        )
        .unwrap();
    for key in lands {
        let mut land = Land::new(key).unwrap();
        land.settings.insert("name".into(), json!(format!("The {key}")));
        land.records
            .insert("zones", "vale", record(json!({"id": "vale", "name": "Vale"})))
            .unwrap();
        package.lands.insert(key.to_string(), land);
    }
    package.write(dir.path()).unwrap();
    dir
}

/// What delvedit prints for `args`, read as JSON.
pub(crate) fn delvedit(args: &[&str]) -> anyhow::Result<Value> {
    let cli = Cli::try_parse_from(std::iter::once("delvedit").chain(args.iter().copied()))?;
    Ok(serde_json::from_str(&run(cli)?.text)?)
}

/// The test set and the stock packages, in one folder in `dir`.
#[cfg(unix)]
pub(crate) fn test_packages(dir: &std::path::Path) -> std::path::PathBuf {
    let packages = dir.join("packages");
    std::fs::create_dir(&packages).unwrap();
    for from in [
        wanderdelve_source::testing::folder(),
        wanderdelve_source::testing::stock_folder(),
    ] {
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            if entry.path().is_dir() {
                std::os::unix::fs::symlink(entry.path(), packages.join(entry.file_name())).unwrap();
            }
        }
    }
    packages
}

/// A package's source in a temp dir with one Land, `main`: a chunk of ground flat at 10 ft.
pub(crate) fn hills() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut package = Package::new(Manifest::new("hills", "Hills"));
    let mut land = Land::new("main").unwrap();
    land.ground
        .insert(0, 0, wanderdelve_source::land::Chunk::flat(40));
    package.lands.insert("main".into(), land);
    package.write(dir.path()).unwrap();
    dir
}

/// The ground's heights at points of the Land in `dir`, as `check heights` says them.
pub(crate) fn heights_at(dir: &std::path::Path, points: &[&str]) -> Vec<Value> {
    let mut args = vec!["check", "heights", dir.to_str().unwrap()];
    args.extend(points);
    delvedit(&args)
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["height"].clone())
        .collect()
}

pub(crate) fn batch(dir: &std::path::Path, ops: Value) -> anyhow::Result<Value> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("ops.json");
    std::fs::write(&path, serde_json::to_vec(&ops)?)?;
    delvedit(&["run", dir.to_str().unwrap(), path.to_str().unwrap()])
}

/// The repo's folder.
fn repo() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The Markdown files in `folder` and the folders in it.
fn markdown(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(markdown(&path));
        } else if path.extension().is_some_and(|e| e == "md") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// The words of a shell command, as far as the skills' examples need: quotes, and comments left out.
fn words(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quote) = (Vec::new(), None::<String>, None);
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if q == c => quote = None,
            (Some(_), c) => word.get_or_insert_default().push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, '#') if word.is_none() => break,
            (None, c) if c.is_whitespace() => words.extend(word.take()),
            (None, c) => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

/// The commands `text` shows in shell blocks, each on one line.
fn commands(text: &str) -> Vec<String> {
    let (mut commands, mut shell, mut command) = (Vec::new(), false, String::new());
    for line in text.lines().map(str::trim) {
        if line.starts_with("```") {
            shell = line == "```sh";
            continue;
        }
        if !shell {
            continue;
        }
        command.push_str(line.trim_end_matches('\\'));
        // a command goes on past a backslash, or while its quotes are open
        if line.ends_with('\\') || command.matches('\'').count() % 2 == 1 {
            command.push(' ');
            continue;
        }
        commands.push(std::mem::take(&mut command));
    }
    commands
}

#[test]
fn every_command_the_skills_show_is_one_delvedit_takes() {
    let mut tried = 0;
    for file in markdown(&repo().join(".agents")) {
        for command in commands(&std::fs::read_to_string(&file).unwrap()) {
            let args = words(&command.replace("X,Z", "0,0").replace(" X ", " 0 "));
            if args.first().is_none_or(|a| a != "delvedit") || args.iter().any(|a| a == "--help") {
                continue;
            }
            tried += 1;
            if let Err(e) = Cli::try_parse_from(&args) {
                panic!("{}: {command}\n{e}", file.display());
            }
        }
    }
    assert!(tried > 50, "only {tried} commands");
}

#[test]
fn every_link_in_the_docs_goes_somewhere() {
    let root = repo();
    let mut files = markdown(&root.join(".agents"));
    files.extend(markdown(&root.join("docs")));
    files.push(root.join("AGENTS.md"));
    let anchors = |path: &std::path::Path| -> Vec<String> {
        let text = std::fs::read_to_string(path).unwrap();
        text.lines()
            .filter(|l| l.starts_with('#'))
            .map(|l| {
                let title = l.trim_start_matches('#').trim().to_lowercase();
                title
                    .chars()
                    .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-'))
                    .map(|c| if c == ' ' { '-' } else { c })
                    .collect()
            })
            .collect()
    };
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for link in text.split("](").skip(1) {
            let link = link.split(')').next().unwrap();
            if link.contains("://") || link.contains(char::is_whitespace) {
                continue;
            }
            let (path, anchor) = link.split_once('#').unwrap_or((link, ""));
            let to = match path {
                "" => file.clone(),
                path => file.parent().unwrap().join(path),
            };
            assert!(
                to.exists(),
                "{} links to {link}, which isn't there",
                file.display()
            );
            if !anchor.is_empty() {
                assert!(
                    anchors(&to).iter().any(|a| a == anchor),
                    "{} links to {link}, which has no such heading",
                    file.display()
                );
            }
        }
    }
}
