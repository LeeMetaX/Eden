// wf — local workflow orchestrator and ultracode harness.
//
// Replaces the removed in-runtime Workflow tool and the server-side ultracode
// flag with a locally-compiled binary that owns the plan, the phase ledger, the
// schema check, and the ultracode verify / discover / critic policy. It does
// not spawn agents itself — the main-loop agent fans out by reading the
// manifest this binary writes, invoking Agent in parallel, and dropping each
// result as a JSON file the binary reads on the next `advance`.

mod advance;
mod cli;
mod manifest;
mod plan;
mod schema;
mod signature;
mod state;
mod template;
mod verify;

use anyhow::Result;
use clap::Parser;

use crate::cli::{Cli, Command};

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Plan { plan_file, run_dir } => cli::plan_cmd(&plan_file, &run_dir),
        Command::Advance { run_dir } => cli::advance_cmd(&run_dir),
        Command::Status { run_dir } => cli::status_cmd(&run_dir),
        Command::Report { run_dir, output } => cli::report_cmd(&run_dir, output.as_deref()),
    }
}
