//! Every harness command by name, with usage and help text (Java: `CommandRegistry`).

use crate::args::{Args, ArgsContext};
use crate::harness_command::{CommandResult, HarnessCommand};
use crate::harness_exception::HarnessException;
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub group: String,
    pub usage: String,
    pub help: String,
    pub command: HarnessCommand,
}

pub struct CommandRegistry {
    by_name: BTreeMap<String, usize>,
    entries: Vec<Entry>,
    /// The groups in the order they were first used, with their entries' indices.
    groups: Vec<(String, Vec<usize>)>,
    group: String,
}

impl CommandRegistry {
    pub fn new() -> Self {
        CommandRegistry { by_name: BTreeMap::new(), entries: Vec::new(), groups: Vec::new(), group: "general".into() }
    }

    /// Commands registered after this call are listed under the given heading by `help`.
    pub fn group(&mut self, group: &str) {
        self.group = group.to_string();
    }

    /// Registers a command; `names` may list aliases separated by '|', the first being the main name.
    pub fn add(&mut self, names: &str, usage: &str, help: &str, command: HarnessCommand) {
        let parts: Vec<&str> = names.split('|').collect();
        let usage = if usage.is_empty() { parts[0].to_string() } else { format!("{} {usage}", parts[0]) };
        let entry = Entry { name: parts[0].into(), group: self.group.clone(), usage, help: help.into(), command };
        let index = self.entries.len();
        self.entries.push(entry);
        for name in parts {
            if self.by_name.insert(name.to_lowercase(), index).is_some() {
                panic!("Duplicate harness command {name}");
            }
        }
        match self.groups.iter_mut().find(|(g, _)| *g == self.group) {
            Some((_, list)) => list.push(index),
            None => self.groups.push((self.group.clone(), vec![index])),
        }
    }

    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.by_name.get(&name.to_lowercase()).map(|&i| &self.entries[i])
    }

    /// The groups in order, each with its commands in the order they were added.
    pub fn groups(&self) -> impl Iterator<Item = (&str, Vec<&Entry>)> {
        self.groups.iter().map(|(g, list)| (g.as_str(), list.iter().map(|&i| &self.entries[i]).collect()))
    }

    /// Parses a command line: its command (`None` for an empty line) and its arguments, with the usage set.
    pub fn parse(
        &self,
        line: &str,
        context: &dyn ArgsContext,
    ) -> Result<Option<(HarnessCommand, Args)>, HarnessException> {
        let mut args = Args::parse(line, context)?;
        if !args.has_next() {
            return Ok(None);
        }
        let name = args.next("command")?;
        let Some(entry) = self.get(&name) else {
            return Err(HarnessException(format!("Unknown command '{name}'; 'help' lists them")));
        };
        args.set_usage(&entry.usage);
        Ok(Some((entry.command, args)))
    }
}

/// Parses and runs one command line on the game thread.
pub fn execute(h: &mut crate::TestHarness, line: &str, out: &mut crate::Reply) -> CommandResult {
    let Some((command, mut args)) = h.commands.parse(line, &*h)? else { return Ok(None) };
    command(h, &mut args, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::NoContext;
    use crate::harness_command::done;

    fn nothing(_: &mut crate::TestHarness, _: &mut Args, _: &mut crate::Reply) -> CommandResult {
        done()
    }

    #[test]
    fn names_aliases_groups_and_usage() {
        let mut r = CommandRegistry::new();
        r.add("help", "[command]", "Help.", nothing);
        r.group("world");
        r.add("quit|exit", "[exit-code]", "Stop.", nothing);
        r.add("status", "", "Status.", nothing);
        assert_eq!(r.get("EXIT").unwrap().usage, "quit [exit-code]");
        assert_eq!(r.get("status").unwrap().usage, "status");
        let groups: Vec<(String, Vec<String>)> =
            r.groups().map(|(g, e)| (g.to_string(), e.iter().map(|e| e.name.clone()).collect())).collect();
        assert_eq!(
            groups,
            [("general".into(), vec!["help".into()]), ("world".into(), vec!["quit".into(), "status".into()])]
        );
        assert!(r.parse("   ", &NoContext).unwrap().is_none());
        assert_eq!(r.parse("frob 1", &NoContext).err().unwrap().0, "Unknown command 'frob'; 'help' lists them");
        let (_, mut args) = r.parse("Quit x", &NoContext).unwrap().unwrap();
        assert_eq!(
            args.next_int("exit-code").err().unwrap().0,
            "exit-code must be a whole number, not 'x'; usage: quit [exit-code]"
        );
    }

    #[test]
    #[should_panic(expected = "Duplicate harness command b")]
    fn duplicates_are_refused() {
        let mut r = CommandRegistry::new();
        r.add("a|b", "", "", nothing);
        r.add("b", "", "", nothing);
    }
}
