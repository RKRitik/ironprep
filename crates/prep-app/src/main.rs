use prep_core::loader::ProblemRegistry;
use std::path::Path;

fn main() {
    let registry = ProblemRegistry::with_defaults();
    let report = registry.load_all(Path::new("problems"));
    println!(
        "IronPrep core initialized: {} problem(s) loaded, {} issue(s).",
        report.problems.len(),
        report.issues.len()
    );
}
