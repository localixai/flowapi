//! What a wrong command line is answered with: the reason, the usage of the command at hand, taken
//! from the help, and where the rest of it is. The whole help would push the reason off the screen.

/// The answer to `args`, wrong for `reason`.
pub(crate) fn wrong(reason: &str, args: &[String], help: &str) -> String {
    let usage = of(args, help).join("\n       ");
    format!("flowapi: {reason}\n\nUsage: {usage}\n`flowapi --help` says the rest")
}

/// The help's usage lines of the command `args` begin with: those of its first two words, else of
/// its first, else of the command with no subcommand, the first line.
fn of<'h>(args: &[String], help: &'h str) -> Vec<&'h str> {
    let lines: Vec<&str> = help
        .lines()
        .skip_while(|l| !l.starts_with("Usage: "))
        .take_while(|l| !l.is_empty())
        .map(|l| l.trim_start_matches("Usage: ").trim_start())
        .collect();
    for n in [2, 1] {
        let Some(words) = args.get(..n) else { continue };
        let begun = format!("flowapi {} ", words.join(" "));
        let own = lines.iter().filter(|l| format!("{l} ").starts_with(&begun));
        let own: Vec<&str> = own.copied().collect();
        if !own.is_empty() {
            return own;
        }
    }
    lines.into_iter().take(1).collect()
}
