//! The commands autopilot may approve, by name and subcommand: reads, and
//! the project's own build, test and lint. Everything not named here is
//! handed to the person (`crate::autopilotsafe` holds the rest of the rules).

/// Reads anywhere in the project, and the project's own build and checks.
pub(crate) fn allowed(cmd: &str, args: &[&str]) -> bool {
    let sub = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .copied()
        .unwrap_or("");
    let has = |f: &str| {
        args.iter()
            .any(|a| *a == f || a.starts_with(&format!("{f}=")))
    };
    match cmd {
        "ls" | "cat" | "head" | "tail" | "wc" | "grep" | "rg" | "pwd" | "echo" | "which"
        | "file" | "stat" | "du" | "uniq" | "diff" | "jq" | "true" | "basename" | "dirname" => true,
        "find" => true,
        // `-o FILE` writes its output there.
        "sort" | "tree" => !args.iter().any(|a| a.starts_with("-o")),
        // `-O` opens what `git grep` finds in a program of its choosing.
        "git" if has("-c") || args.iter().any(|a| a.starts_with("-O")) => false,
        "git" => match sub {
            "status" | "diff" | "log" | "show" | "blame" | "ls-files" | "rev-parse"
            | "describe" | "grep" => true,
            "branch" => {
                args.len() == 1
                    || args[1..]
                        .iter()
                        .all(|a| ["-a", "-v", "-vv", "--list", "--show-current"].contains(a))
            }
            _ => false,
        },
        "cargo" if args.iter().any(|a| a.starts_with("-Z")) => false,
        "cargo" => [
            "build", "test", "check", "clippy", "fmt", "doc", "tree", "nextest", "bench",
        ]
        .contains(&sub),
        "npm" | "pnpm" | "yarn" | "bun" => match sub {
            "test" => true,
            "run" => args
                .iter()
                .filter(|a| !a.starts_with('-'))
                .nth(1)
                .is_some_and(|s| SCRIPTS.contains(s)),
            s => SCRIPTS.contains(&s) && cmd != "npm",
        },
        // `make CC=…` swaps what it runs.
        "make" if args.iter().any(|a| a.contains('=')) => false,
        "make" => sub.is_empty() || SCRIPTS.contains(&sub),
        "go" if has("-exec") => false,
        "go" => ["build", "test", "vet"].contains(&sub),
        "pytest" | "tsc" | "mypy" | "eslint" => true,
        "ruff" => sub == "check",
        "swift" => ["build", "test"].contains(&sub),
        _ => false,
    }
}

/// The script names a package manager may run: build, test and check ones.
const SCRIPTS: &[&str] = &[
    "build",
    "test",
    "lint",
    "check",
    "typecheck",
    "fmt",
    "format",
];
