//! Any `delvedit` command as one of `run`'s operations: its words as `op`, its options as the
//! other keys, run in the same process on the folder, Land, flow and packages `run` was given.

use anyhow::{Result, anyhow};
use clap::{ArgAction, CommandFactory};
use serde_json::{Value, json};

use super::{Cli, run};

/// The ground's operations that are the commands of the same name, run on `run`'s one copy of the
/// Land. Any other command named as a ground operation is that command: `fill` fills with what
/// biomes grow, and the water's fill is `water fill`.
pub(super) const SAME_AS_COMMANDS: [&str; 8] = [
    "raise", "lower", "smooth", "flatten", "ramp", "ridge", "erode", "valleys",
];

/// What `run` was given, for the commands that take it.
pub(super) struct Given<'a> {
    pub folder: &'a str,
    pub land: Option<&'a str>,
    pub flow: Option<&'a str>,
    pub packages: Option<&'a str>,
}

/// The words of the command `op` names, when it names one that `run` can do: none for a ground,
/// location or cave operation, or for `run` itself.
pub(super) fn command_words(op: &str) -> Option<Vec<&str>> {
    let words: Vec<&str> = op.split_whitespace().collect();
    if words.first() == Some(&"run") || leaf(&words).is_none() {
        return None;
    }
    Some(words)
}

/// The command `words` name, when they name one with no commands of its own.
fn leaf(words: &[&str]) -> Option<clap::Command> {
    let mut at = Cli::command();
    for word in words {
        at = at.find_subcommand(word)?.clone();
    }
    (!words.is_empty() && !at.has_subcommands()).then_some(at)
}

/// Runs command `words` with the options in `v`, and what it printed, as JSON when it is.
pub(super) fn command(words: &[&str], v: &Value, given: &Given) -> Result<Value> {
    let leaf = leaf(words).ok_or_else(|| anyhow!("there's no command {:?}", words.join(" ")))?;
    let mut args: Vec<String> = std::iter::once("delvedit")
        .chain(words.iter().copied())
        .map(String::from)
        .collect();
    let options = v.as_object().cloned().unwrap_or_default();
    let mut positionals = vec![];
    for (key, value) in options.iter().filter(|(k, _)| k.as_str() != "op") {
        let name = kebab(key.trim_start_matches('-'));
        if let Some(arg) = leaf
            .get_positionals()
            .find(|a| a.get_id() == name.replace('-', "_").as_str())
        {
            positionals.push((arg.get_id().to_string(), value.clone()));
            continue;
        }
        let arg = leaf
            .get_arguments()
            .find(|a| a.get_long() == Some(name.as_str()))
            .ok_or_else(|| anyhow!("{} takes no --{name}", words.join(" ")))?;
        option(&mut args, &name, arg, value);
    }
    let mut fill = |long: &str, value: Option<&str>| {
        let takes = leaf.get_arguments().any(|a| a.get_long() == Some(long));
        let named = args.iter().any(|a| a == &format!("--{long}"));
        if let Some(value) = value.filter(|_| takes && !named) {
            args.extend([format!("--{long}"), value.to_string()]);
        }
    };
    fill("land", given.land);
    fill("flow", given.flow);
    fill("packages", given.packages);
    for arg in leaf.get_positionals() {
        let id = arg.get_id().as_str();
        match positionals.iter().find(|(k, _)| k == id) {
            Some((_, value)) => match value {
                Value::Array(list) => args.extend(list.iter().map(text)),
                value => args.push(text(value)),
            },
            None if id == "folder" => args.push(given.folder.to_string()),
            None => {}
        }
    }
    let cli = parsed(&args)?;
    let printed = run(cli)?;
    let said = serde_json::from_str(&printed.text).unwrap_or(Value::String(printed.text));
    Ok(if printed.wanting {
        json!({ "wanting": true, "said": said })
    } else {
        said
    })
}

/// Reads `args` as a command line, saying what's wrong with it as clap would.
fn parsed(args: &[String]) -> Result<Cli> {
    use clap::Parser;
    Cli::try_parse_from(args).map_err(|e| anyhow!("{}", e.render().to_string().trim()))
}

/// Puts option `--name` with `value` on `args`, as `arg` takes it.
fn option(args: &mut Vec<String>, name: &str, arg: &clap::Arg, value: &Value) {
    let flag = format!("--{name}");
    match arg.get_action() {
        ArgAction::SetTrue | ArgAction::SetFalse | ArgAction::Count => {
            if value.as_bool().unwrap_or(true) {
                args.push(flag);
            }
        }
        action => {
            let many = arg.get_num_args().is_some_and(|n| n.max_values() > 1);
            match value {
                Value::Array(list) if many => {
                    args.push(flag);
                    args.extend(list.iter().map(text));
                }
                Value::Array(list)
                    if matches!(action, ArgAction::Append) && !list.iter().all(Value::is_number) =>
                {
                    for each in list {
                        args.extend([flag.clone(), text(each)]);
                    }
                }
                value => args.extend([flag, text(value)]),
            }
        }
    }
}

/// `value` as a command line has it: a string or number as it is, a list of numbers joined with
/// commas, as places are given, and anything else as JSON.
fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Array(list) if !list.is_empty() && list.iter().all(Value::is_number) => {
            list.iter().map(text).collect::<Vec<_>>().join(",")
        }
        other => other.to_string(),
    }
}

/// `key` as an option's long name: `spawnArea` and `spawn_area` are `spawn-area`.
fn kebab(key: &str) -> String {
    let mut out = String::new();
    for c in key.chars() {
        if c.is_uppercase() {
            out.push('-');
            out.extend(c.to_lowercase());
        } else if c == '_' {
            out.push('-');
        } else {
            out.push(c);
        }
    }
    out
}

/// Every command with no commands of its own, by its words.
#[cfg(test)]
pub(super) fn every_command() -> Vec<Vec<String>> {
    fn walk(at: &clap::Command, words: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
        if !at.has_subcommands() {
            out.push(words.clone());
            return;
        }
        for sub in at.get_subcommands().filter(|s| s.get_name() != "help") {
            words.push(sub.get_name().to_string());
            walk(sub, words, out);
            words.pop();
        }
    }
    let mut out = vec![];
    walk(&Cli::command(), &mut vec![], &mut out);
    out
}
