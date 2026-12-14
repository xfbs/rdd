//! Help output that lists the commands grouped by task.
//!
//! clap lists subcommands under a single heading, so the command list is
//! rendered here from clap's own descriptions and placed into the help
//! template.
// rdd: 0013, 0014

use crate::Options;
use clap::{ArgMatches, CommandFactory, FromArgMatches};
use std::fmt::Write;

/// The groups of commands, in the order of the sections of the CLI
/// specification.
const GROUPS: &[(&str, &[&str])] = &[
    ("Setup", &["init", "skill"]),
    (
        "Authoring",
        &["new", "edit", "link", "unlink", "set", "renumber", "reslug"],
    ),
    ("Removing", &["remove"]),
    (
        "Querying",
        &["list", "show", "deps", "impact", "graph", "search"],
    ),
    ("Review", &["status", "ack", "implement"]),
    ("Code", &["refs", "governs"]),
    ("Checking", &["check"]),
];

/// Builds the command-line parser, with the grouped command list in its
/// help.
pub fn command() -> clap::Command {
    let command = Options::command();
    let header = command.get_styles().get_header();
    let width = command
        .get_subcommands()
        .map(|sub| sub.get_name().len())
        .max()
        .unwrap_or(0);
    let mut groups = String::new();
    for (heading, names) in GROUPS {
        writeln!(groups, "{header}{heading}:{header:#}").unwrap();
        for name in *names {
            let about = command
                .find_subcommand(name)
                .and_then(|sub| sub.get_about())
                .map(ToString::to_string)
                .unwrap_or_default();
            writeln!(groups, "  {name:width$}  {about}").unwrap();
        }
        groups.push('\n');
    }
    let template = format!(
        "{{about-with-newline}}\n{{usage-heading}} {{usage}}\n\n{groups}\
         {header}Options:{header:#}\n{{options}}\n\n\
         Run `rdd help <command>` for the options of a command.\n"
    );
    command.help_template(template)
}

impl Options {
    /// Parses the arguments of the running process, exiting with a message
    /// if they are invalid or help was asked for.
    pub fn parse_args() -> Self {
        let matches: ArgMatches = command().get_matches();
        Self::from_arg_matches(&matches).unwrap_or_else(|error| error.exit())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_list_every_command_once() {
        let mut grouped: Vec<&str> = GROUPS
            .iter()
            .flat_map(|(_, names)| *names)
            .copied()
            .collect();
        grouped.sort();
        let mut commands: Vec<String> = Options::command()
            .get_subcommands()
            .map(|sub| sub.get_name().to_owned())
            .collect();
        commands.sort();
        assert_eq!(grouped, commands);
    }

    #[test]
    fn help() {
        insta::assert_snapshot!(command().render_help().to_string());
    }
}
