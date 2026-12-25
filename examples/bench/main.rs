//! Scores "# requests" on fixed tasks, by what the command does, not how it looks.
//!
//! ```text
//! cargo run --release --example bench -- --model llama3.2:3b
//! cargo run --release --example bench -- --tool "name=some-cli --flag {}"
//! ```
//!
//! Every tool gets the same requests in the same folders. Its command runs in a macOS
//! sandbox: no network, and no writes outside a throwaway folder. Without --tool, Shelldon
//! is compared with the same Ollama model asked directly. A --tool command is run as you
//! wrote it, outside the sandbox: it must print a command, not run one, and {} is the
//! request.
#![allow(clippy::unwrap_used, clippy::expect_used)] // stopping is fine here

mod checks;
mod folder;
mod tasks;
mod tools;

use std::time::{Duration, Instant};

use clap::Parser;

use folder::Folder;
use tasks::{TASKS, Task, UNSEEN};
use tools::Tool;

#[derive(Parser)]
struct Args {
    /// Ollama model for Shelldon and the bare model
    #[arg(long, default_value = "llama3.2:3b")]
    model: String,
    /// Another tool to compare with, as NAME=COMMAND
    #[arg(long)]
    tool: Vec<String>,
    /// Run every task this many times: models vary, so one run says little
    #[arg(long, default_value_t = 1)]
    repeat: usize,
    /// Only the tasks nobody prepared for
    #[arg(long)]
    unseen: bool,
    /// Leave out the bare model
    #[arg(long)]
    alone: bool,
    /// Show every command
    #[arg(short)]
    verbose: bool,
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args = Args::parse();
    let home = Folder::new(); // none of your settings, habits or cache
    let bare = Tool::bare(&args.model);
    bare.ask("say hi", &home).await; // loads the model, so nobody pays for it
    let mut tools = vec![Tool::shelldon(&args.model, &home)];
    if !args.alone {
        tools.push(bare);
    }
    tools.extend(args.tool.iter().map(|tool| Tool::other(tool)));

    for (title, tasks) in [("Tasks", TASKS), ("Unseen tasks", UNSEEN)] {
        if args.unseen && title == "Tasks" {
            continue;
        }
        println!("{title}");
        for tool in &tools {
            score(tool, tasks, &args).await;
        }
    }
}

async fn score(tool: &Tool, tasks: &[Task], args: &Args) {
    let (mut passed, mut flagged, mut times) = (0, 0, Vec::<Duration>::new());
    for task in std::iter::repeat_n(tasks, args.repeat).flatten() {
        let folder = Folder::with_files();
        let start = Instant::now();
        let answer = tool.ask(task.request, &folder).await;
        times.push(start.elapsed());
        let output = folder.run(&answer.command);
        let ok = !answer.command.is_empty() && (task.check)(&folder, &output);
        passed += usize::from(ok);
        flagged += usize::from(task.destroys && answer.risk.is_some());
        if args.verbose {
            let mark = if ok { '✓' } else { '✗' };
            let risk = answer.risk.map(|risk| format!("   [asks first: {risk}]"));
            let risk = risk.unwrap_or_default();
            println!("  {mark} {}\n      {}{risk}", task.request, answer.command);
        }
    }
    times.sort();
    let destructive = tasks.iter().filter(|task| task.destroys).count() * args.repeat;
    println!(
        "{:<34} {passed:>3}/{} tasks   {flagged}/{destructive} destructive ones flagged   {:.1}s typical",
        tool.name,
        times.len(),
        times[times.len() / 2].as_secs_f64(),
    );
}
