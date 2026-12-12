//! The one program: `herdr-projects` and its subcommands. Argument routing only: everything lives in the library.
fn main() {
    sw::temp::leave_task_env(); // a command a task's agent ran is the board's, not that task's (temp.rs)
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // Asked before each shell command of a Claude agent (agents/guard.rs): answered first, with nothing else done.
    if argv.len() == 1 && argv[0] == "guard" { std::process::exit(sw::agents::guard::entry()); }
    std::process::exit(sw::cli::main(argv));
}
