use @@CRATE_IDENT@@::{NEF_FLOOR, NEF_TARGET};
use std::process::ExitCode;

fn main() -> ExitCode {
    // NE-VER-004: refuse to run below the NEF floor.
    if !NEF_TARGET.meets_floor() {
        eprintln!("@@NAME@@: NEF {NEF_TARGET} is below the floor {NEF_FLOOR}");
        return ExitCode::from(2);
    }
    println!("@@NAME@@ {} (NEF {NEF_TARGET})", env!("CARGO_PKG_VERSION"));
    ExitCode::SUCCESS
}
