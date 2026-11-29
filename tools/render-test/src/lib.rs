//! The render-test runner: renders the tests of a manifest's suites and
//! compares them with their expected images, or a query test's features
//! with its expected features.
//!
//! The tests are in the format of the MapLibre Style Spec's shared render
//! suite (testdata/style-spec/README.md). [`manifest`] describes how a run
//! finds them and what it expects of them. A test renders on a
//! [`TestMap`](test_map::TestMap): [`map`]'s draws through `mln_runtime`.

mod cli;
mod compare;
mod file_source;
mod jobs;
pub mod manifest;
pub mod map;
pub mod operations;
pub mod options;
pub mod padding;
mod report;
mod runner;
pub mod test_map;
mod watchdog;

pub use cli::{Arguments, Command, parse_arguments, usage};
pub use map::harness_device;
pub use report::{Statistics, Status, TestResult};
pub use runner::{RunResult, run};

/// Runs the command line `args`, without the program name, and returns the
/// process's exit code: 0 when the run succeeds, 1 when a test fails, and 2
/// for a usage error or a manifest that doesn't load.
#[must_use]
pub fn main(args: &[String], factory: Option<test_map::MapFactory>) -> i32 {
    if let [flag, dir] = args
        && flag == jobs::WORKER_FLAG
    {
        return jobs::run_worker(std::path::Path::new(dir), factory);
    }
    match parse_arguments(args) {
        Ok(Command::Help) => {
            print!("{}", usage());
            0
        }
        Ok(Command::Run(arguments)) => match run(&arguments, factory) {
            Ok(result) => i32::from(!result.passed()),
            Err(error) => {
                eprintln!("{error}");
                2
            }
        },
        Err(error) => {
            eprintln!("{error}\n\n{}", usage());
            2
        }
    }
}

/// Prints the warnings and errors of the library, and of the crates it
/// uses, to stderr.
struct StderrLog;

impl ::log::Log for StderrLog {
    fn enabled(&self, metadata: &::log::Metadata<'_>) -> bool {
        metadata.level() <= ::log::Level::Warn
    }

    fn log(&self, record: &::log::Record<'_>) {
        if self.enabled(record.metadata()) {
            eprintln!("[{}] [{}] {}", record.level(), record.target(), record.args());
        }
    }

    fn flush(&self) {}
}

/// Makes the program's `log` logger print warnings and errors to stderr,
/// unless it has a logger already.
pub fn log_to_stderr() {
    if ::log::set_logger(&StderrLog).is_ok() {
        ::log::set_max_level(::log::LevelFilter::Warn);
    }
}

/// The directory that a test writes its images to: the one that
/// `MLN_TEST_OUTPUT` names, a temporary directory on devices whose tests run
/// from a copy of their package (Android and `OpenHarmony`), or else
/// `target_tmpdir`, the test's `CARGO_TARGET_TMPDIR`, which is on the machine
/// that built it.
#[must_use]
pub fn test_output_dir(target_tmpdir: &str) -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("MLN_TEST_OUTPUT") {
        return dir.into();
    }
    if cfg!(any(target_os = "android", target_env = "ohos")) {
        // `CARGO_TARGET_TMPDIR` is a host path on a device whose root
        // filesystem is read-only; prefer `TMPDIR` or `/data/local/tmp`.
        let base = std::env::var_os("TMPDIR")
            .filter(|dir| !dir.is_empty())
            .map_or_else(|| std::path::PathBuf::from("/data/local/tmp"), std::path::PathBuf::from);
        return base.join("mln-test-output");
    }
    target_tmpdir.into()
}

/// The package's directory: the `CARGO_MANIFEST_DIR` that Cargo sets when
/// it runs a test, which on a device names the package's copy there, or
/// `built`, the package's directory where it was built.
#[must_use]
pub fn package_dir(built: &str) -> std::path::PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR").map_or_else(|| built.into(), std::path::PathBuf::from)
}

#[cfg(test)]
mod tests;
