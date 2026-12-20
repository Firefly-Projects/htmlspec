//! Commitments: the standards a change must meet before apply and again before archive.
//!
//! The change `hold-a-change-to-the-project-s-commitments`. Driven through the built binary, in
//! scratch projects and scratch Git repositories this file makes with the machine's `git`, the
//! sandbox's `gitMinimal` in the suite. None reads this repository's history, as
//! toolchain-packaging's "Project checks are runnable as one command" requires of every stage.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The exit codes the program contracts to, restated for the reason `cli.rs` restates them.
const SUCCESS: i32 = 0;
const OPERATIONAL_FAILURE: i32 = 2;

fn binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_htmlspec"))
}

/// Tells apart the directories one process's tests make, which run in parallel.
static MADE: AtomicUsize = AtomicUsize::new(0);

/// A temporary directory that removes itself.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "htmlspec-commitments-{label}-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("the scratch directory is created");
        // Canonical, because a temporary directory on macOS is reached through a link and the
        // program reports the real path.
        Self(path.canonicalize().expect("the scratch path resolves"))
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.0.join(relative)
    }

    fn read(&self, relative: &str) -> String {
        std::fs::read_to_string(self.path(relative))
            .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"))
    }

    /// Runs the binary here, holding any payload it prints to its schema.
    fn run(&self, arguments: &[&str]) -> (i32, String, String) {
        run_in(&self.0, arguments)
    }

    /// An initialized project, with no instructions installed.
    fn project(label: &str) -> Self {
        let scratch = Self::new(label);
        let (code, out, err) = scratch.run(&["init", "--tools", "none"]);
        assert_eq!(code, SUCCESS, "init failed:\n{out}{err}");
        scratch
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs the binary from inside `directory`, holding any payload it prints to its schema.
///
/// The machine's Git configuration is kept from the program's reads, so a setting of whoever runs
/// the suite cannot change what a test sees.
fn run_in(directory: &Path, arguments: &[&str]) -> (i32, String, String) {
    let output = Command::new(binary())
        .current_dir(directory)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(arguments)
        .output()
        .expect("the binary runs");
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    support::held(arguments, &stdout);
    (
        output.status.code().expect("the process exited normally"),
        stdout,
        String::from_utf8(output.stderr).expect("stderr is UTF-8"),
    )
}

/// The projection of the document at `path`.
fn projected(path: &Path) -> htmlspec_parse::Projection {
    let source = std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    htmlspec_parse::project(&htmlspec_parse::parse_document(&source).document)
}

// -----------------------------------------------------------------------------
// `new commitment`
// -----------------------------------------------------------------------------

mod new_commitment {
    use super::*;

    /// The four files a commitment is.
    const FILES: [&str; 4] = [
        "specification.html",
        "tasks.html",
        "VERSION",
        "CHANGELOG.md",
    ];

    /// `new commitment` writes the four files, which validate and are canonical at once, with every
    /// unit unchanged, every task todo, and every check not-run, and says when the commitment
    /// starts to hold a change.
    #[test]
    fn it_writes_four_files_that_validate_and_record_no_answer() {
        let scratch = Scratch::project("new");
        let (code, out, err) = scratch.run(&[
            "new",
            "commitment",
            "security",
            "--subject",
            "Access changes consider permissions",
        ]);
        assert_eq!(code, SUCCESS, "{out}{err}");
        assert!(
            out.contains("created a commitment at 0.1.0"),
            "the report does not say what was made:\n{out}"
        );
        assert!(
            out.contains("trusted base"),
            "the report does not say when the commitment starts to hold a change:\n{out}"
        );

        let directory = scratch.path("htmlspec/commitments/security");
        let mut held: Vec<String> = std::fs::read_dir(&directory)
            .expect("the commitment's directory")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        held.sort();
        let mut expected: Vec<String> = FILES.iter().map(|file| (*file).to_owned()).collect();
        expected.sort();
        assert_eq!(
            held, expected,
            "the commitment is not exactly its four files"
        );
        assert_eq!(
            scratch.read("htmlspec/commitments/security/VERSION"),
            "0.1.0\n"
        );
        assert!(
            scratch
                .read("htmlspec/commitments/security/CHANGELOG.md")
                .contains("\n## 0.1.0\n"),
            "the changelog has no heading for the version"
        );

        for arguments in [
            &["validate", "htmlspec/commitments/security"][..],
            &["format", "--check", "htmlspec/commitments/security"],
        ] {
            let (code, out, err) = scratch.run(arguments);
            assert_eq!(code, SUCCESS, "{arguments:?}:\n{out}{err}");
        }
        let (_, out, err) = scratch.run(&["validate", "htmlspec/commitments/security"]);
        assert!(
            format!("{out}{err}").contains("example-content"),
            "a fresh commitment does not report its example content:\n{out}{err}"
        );

        for file in ["specification.html", "tasks.html"] {
            let projection = projected(&directory.join(file));
            assert!(
                projection
                    .model
                    .subject
                    .as_deref()
                    .is_some_and(|subject| subject.starts_with("Access changes consider")),
                "{file} does not take the subject"
            );
            for unit in projection.model.units() {
                assert_eq!(unit.change, "unchanged", "{file}: {:?}", unit.id);
            }
            for task in &projection.model.tasks {
                assert_eq!(task.state.as_deref(), Some("todo"), "{file}: {:?}", task.id);
            }
            for check in &projection.model.verifications {
                assert_eq!(check.outcome.as_deref(), Some("not-run"), "{file}");
            }
        }
        assert!(
            !projected(&directory.join("specification.html"))
                .model
                .verifications
                .is_empty(),
            "the specification holds no check"
        );
    }

    /// An existing directory, a link, and a dangling link at the commitment's name are refused and
    /// left where they are, and nothing is written into them.
    #[test]
    fn it_refuses_what_is_already_at_its_name_and_leaves_it() {
        let scratch = Scratch::project("new-twice");
        let (code, out, err) = scratch.run(&["new", "commitment", "security"]);
        assert_eq!(code, SUCCESS, "{out}{err}");
        let before = scratch.read("htmlspec/commitments/security/specification.html");
        let (code, _, err) = scratch.run(&["new", "commitment", "security"]);
        assert_eq!(code, OPERATIONAL_FAILURE, "{err}");
        assert!(err.contains("already exists"), "{err}");
        assert_eq!(
            scratch.read("htmlspec/commitments/security/specification.html"),
            before
        );

        #[cfg(unix)]
        {
            let link = scratch.path("htmlspec/commitments/dangling");
            std::os::unix::fs::symlink(scratch.path("nowhere"), &link).expect("the link");
            let (code, _, err) = scratch.run(&["new", "commitment", "dangling"]);
            assert_eq!(code, OPERATIONAL_FAILURE, "{err}");
            assert!(err.contains("already exists"), "{err}");
            assert!(
                std::fs::symlink_metadata(&link)
                    .expect("the link is still there")
                    .file_type()
                    .is_symlink(),
                "the link was replaced or removed"
            );
            assert!(!scratch.path("nowhere").exists(), "the link was followed");
        }
    }

    /// A path, a name the layout uses, and a dotted name are refused, and nothing is written.
    #[test]
    fn it_refuses_a_name_a_new_commitment_cannot_take() {
        let scratch = Scratch::project("new-names");
        for name in ["../runbooks/sneaky", "a/b", "assets", ".hidden", "a..b"] {
            let (code, _, err) = scratch.run(&["new", "commitment", name]);
            assert_eq!(code, OPERATIONAL_FAILURE, "{name}: {err}");
            assert!(err.contains("commitment"), "{name}: {err}");
        }
        let held: Vec<_> = std::fs::read_dir(scratch.path("htmlspec/commitments"))
            .expect("the place")
            .flatten()
            .collect();
        assert!(held.is_empty(), "a refused name wrote {held:?}");
        assert!(!scratch.path("htmlspec/runbooks/sneaky").exists());

        let outside = Scratch::new("new-outside");
        let (code, _, err) = outside.run(&["new", "commitment", "security"]);
        assert_eq!(code, OPERATIONAL_FAILURE, "{err}");
        assert!(!outside.path("htmlspec").exists());
    }

    /// `new commitment` and `post commitment` write the same files.
    #[test]
    fn both_spellings_write_the_same_files() {
        let one = Scratch::project("new-spelled");
        let other = Scratch::project("post-spelled");
        let (code, out, err) = one.run(&["new", "commitment", "security", "--subject", "S"]);
        assert_eq!(code, SUCCESS, "{out}{err}");
        let (code, out, err) = other.run(&["post", "commitment", "security", "--subject", "S"]);
        assert_eq!(code, SUCCESS, "{out}{err}");
        for file in FILES {
            let relative = format!("htmlspec/commitments/security/{file}");
            assert_eq!(one.read(&relative), other.read(&relative), "{file}");
        }
    }
}

// -----------------------------------------------------------------------------
// The fixtures, and the repository each case is built in
// -----------------------------------------------------------------------------

const DOCUMENT_VIOLATION: i32 = 1;

/// The fixtures every case is built from, shared with the agent-level dry runs.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/commitments")
}

/// Copies a directory's files and subdirectories.
fn copy_directory(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("the copy's directory");
    for entry in std::fs::read_dir(from).expect("the directory reads") {
        let path = entry.expect("the entry reads").path();
        let target = to.join(path.file_name().expect("a name"));
        if path.is_dir() {
            copy_directory(&path, &target);
        } else {
            std::fs::copy(&path, &target).expect("the file is copied");
        }
    }
}

/// Runs the machine's `git` in `directory`, configured as a test states it, failing the test where
/// it fails.
fn git_in(directory: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(directory)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "A Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "A Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args(arguments)
        .output()
        .expect("this test needs a `git` executable on the search path");
    assert!(
        output.status.success(),
        "git {arguments:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// A scratch repository holding the fixture project.
///
/// The four commitments are committed to `main` in a seed repository and pushed to a bare remote,
/// which `work` is cloned from, so `origin/HEAD` resolves there to `main`. In `work`, one change is
/// checked out on a branch of its own, with its documents and its source tree committed.
struct Repository {
    scratch: Scratch,
    change: String,
}

impl Repository {
    fn of(change: &str) -> Self {
        let scratch = Scratch::new(change);
        let seed = scratch.path("seed");
        std::fs::create_dir_all(&seed).expect("the seed");
        git_in(&seed, &["init", "-q", "-b", "main"]);
        let (code, out, err) = run_in(&seed, &["init", "--tools", "none", "--name", "fixture"]);
        assert_eq!(code, SUCCESS, "init failed:\n{out}{err}");
        std::fs::write(seed.join(".gitignore"), "target/\n").expect("the ignore rule");
        copy_directory(
            &fixtures().join("htmlspec/commitments"),
            &seed.join("htmlspec/commitments"),
        );
        git_in(&seed, &["add", "-A"]);
        git_in(&seed, &["commit", "-q", "-m", "the commitments"]);
        git_in(
            &scratch.0,
            &["init", "-q", "--bare", "-b", "main", "remote.git"],
        );
        let remote = scratch.path("remote.git").display().to_string();
        git_in(&seed, &["remote", "add", "origin", &remote]);
        git_in(&seed, &["push", "-q", "origin", "main"]);
        git_in(&scratch.0, &["clone", "-q", &remote, "work"]);

        let repository = Self {
            scratch,
            change: change.to_owned(),
        };
        repository.git(&["checkout", "-q", "-b", change]);
        copy_directory(
            &fixtures().join("htmlspec/changes").join(change),
            &repository.change_path(""),
        );
        copy_directory(&fixtures().join("sources").join(change), &repository.work());
        repository.git(&["add", "-A"]);
        repository.git(&["commit", "-q", "-m", "the change"]);
        repository
    }

    fn work(&self) -> PathBuf {
        self.scratch.path("work")
    }

    fn seed(&self) -> PathBuf {
        self.scratch.path("seed")
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.work().join(relative)
    }

    fn change_path(&self, relative: &str) -> PathBuf {
        self.path(&format!("htmlspec/changes/{}", self.change))
            .join(relative)
    }

    fn git(&self, arguments: &[&str]) -> String {
        git_in(&self.work(), arguments)
    }

    fn run(&self, arguments: &[&str]) -> (i32, String, String) {
        run_in(&self.work(), arguments)
    }

    /// Runs the binary with no `git` on its search path.
    fn run_without_git(&self, arguments: &[&str]) -> (i32, String, String) {
        let empty = self.scratch.path("no-git");
        std::fs::create_dir_all(&empty).expect("an empty directory");
        let output = Command::new(binary())
            .current_dir(self.work())
            .env("PATH", &empty)
            .args(arguments)
            .output()
            .expect("the binary runs");
        let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
        support::held(arguments, &stdout);
        (
            output.status.code().expect("the process exited normally"),
            stdout,
            String::from_utf8(output.stderr).expect("stderr is UTF-8"),
        )
    }

    /// Runs the binary, failing the test where it does not succeed, and returns standard output.
    fn ok(&self, arguments: &[&str]) -> String {
        let (code, out, err) = self.run(arguments);
        assert_eq!(code, SUCCESS, "{arguments:?}:\n{out}{err}");
        out
    }

    fn attempt_path(&self, stage: &str, number: u32) -> PathBuf {
        self.change_path(&format!("evaluations/{stage}/{number}.json"))
    }

    /// `htmlspec evaluate <change> --stage <stage>`, with `--again` where asked.
    fn evaluate(&self, stage: &str, again: bool) -> (i32, String, String) {
        let mut arguments = vec!["evaluate", self.change.as_str(), "--stage", stage];
        if again {
            arguments.push("--again");
        }
        self.run(&arguments)
    }

    fn attempt(&self, stage: &str, number: u32) -> serde_json::Value {
        let text = std::fs::read_to_string(self.attempt_path(stage, number))
            .unwrap_or_else(|error| panic!("attempt {number} of {stage}: {error}"));
        serde_json::from_str(&text).expect("an attempt is JSON")
    }

    /// Answers an attempt as an agent would: reads it, changes it, and writes it back.
    fn answer(&self, stage: &str, number: u32, change: impl FnOnce(&mut serde_json::Value)) {
        let mut attempt = self.attempt(stage, number);
        change(&mut attempt);
        let text = serde_json::to_string_pretty(&attempt).expect("serializes");
        std::fs::write(self.attempt_path(stage, number), format!("{text}\n")).expect("written");
    }

    /// What `status --change <change> --json` reports of the commitments.
    fn commitments(&self) -> serde_json::Value {
        let out = self.ok(&["status", "--change", &self.change, "--json"]);
        let payload: serde_json::Value = serde_json::from_str(&out).expect("a payload");
        payload["commitments"].clone()
    }

    /// One stage of [`Self::commitments`].
    fn stage(&self, stage: &str) -> serde_json::Value {
        self.commitments()["stages"][stage].clone()
    }

    /// `evaluate --check <change> --json`: its exit and the archive stage's assessment.
    fn check(&self) -> (i32, serde_json::Value) {
        let (code, out, err) = self.run(&["evaluate", "--check", &self.change, "--json"]);
        let payload: serde_json::Value =
            serde_json::from_str(&out).unwrap_or_else(|_| panic!("no payload:\n{out}{err}"));
        (code, payload["changes"][0]["archive"].clone())
    }

    /// The change as built: every task done, a specification written, and the project's version
    /// raised, which is what the archive stage evaluates.
    fn ready_to_archive(&self) {
        let tasks = self.change_path("tasks.html");
        let text = std::fs::read_to_string(&tasks).expect("tasks");
        std::fs::write(
            &tasks,
            text.replace("data-state=\"todo\"", "data-state=\"done\""),
        )
        .expect("written");
        std::fs::write(
            self.change_path("specification.html"),
            specification(&self.change),
        )
        .expect("written");
        let declaration = self.path("spec.nix");
        let text = std::fs::read_to_string(&declaration).expect("spec.nix");
        std::fs::write(&declaration, text.replace("0.0.0", "0.1.0")).expect("written");
    }
}

/// A change's specification, as an agent writes it at archival: one requirement and a scenario.
fn specification(change: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta content=\"1.0.0\" name=\"htmlspec-version\">\n\
         <meta content=\"specification\" name=\"htmlspec-kind\">\n<title>{change}</title>\n</head>\n\
         <body>\n<header>\n<h1>{change}</h1>\n<p>What {change} established.</p>\n</header>\n<main>\n\
         <section class=\"requirement\" id=\"req-the-work-of-{change}\" data-change=\"added\">\n\
         <h3>The work of {change}</h3>\n<p>The service SHALL do what {change} describes.</p>\n\
         <article class=\"scenario\" id=\"scenario-the-work-of-{change}\" data-change=\"added\">\n\
         <h4>It is done</h4>\n<dl>\n<dt>Given</dt>\n<dd>The change.</dd>\n<dt>When</dt>\n\
         <dd>It is used.</dd>\n<dt>Then</dt>\n<dd>It works.</dd>\n</dl>\n</article>\n</section>\n\
         </main>\n</body>\n</html>\n"
    )
}

/// The commitment `name` in an attempt.
fn commitment_of<'v>(attempt: &'v mut serde_json::Value, name: &str) -> &'v mut serde_json::Value {
    attempt["commitments"]
        .as_array_mut()
        .expect("commitments")
        .iter_mut()
        .find(|commitment| commitment["name"] == name)
        .unwrap_or_else(|| panic!("the attempt does not hold {name}"))
}

/// The check `id` of the commitment `name` in an attempt.
fn check_of<'v>(
    attempt: &'v mut serde_json::Value,
    name: &str,
    id: &str,
) -> &'v mut serde_json::Value {
    commitment_of(attempt, name)["checks"]
        .as_array_mut()
        .expect("checks")
        .iter_mut()
        .find(|check| check["id"] == id)
        .unwrap_or_else(|| panic!("{name} holds no check {id}"))
}

fn applies(attempt: &mut serde_json::Value, name: &str) {
    commitment_of(attempt, name)["applies"] = serde_json::json!(true);
}

fn does_not_apply(attempt: &mut serde_json::Value, name: &str, reason: &str) {
    let commitment = commitment_of(attempt, name);
    commitment["applies"] = serde_json::json!(false);
    commitment["reason"] = serde_json::json!(reason);
}

fn answer(
    attempt: &mut serde_json::Value,
    name: &str,
    id: &str,
    given: &str,
    account: &str,
    met_by: &[&str],
) {
    let check = check_of(attempt, name, id);
    check["answer"] = serde_json::json!(given);
    check["account"] = serde_json::json!(account);
    check["metBy"] = serde_json::json!(met_by);
}

/// Every commitment but `applying` judged not to apply, each with a reason.
fn only(attempt: &mut serde_json::Value, applying: &str) {
    for name in ["security", "persistence", "telemetry", "rollout"] {
        if name != applying {
            does_not_apply(
                attempt,
                name,
                &format!("This change touches nothing {name} asks about."),
            );
        }
    }
}

/// Every check of security answered yes, as `add-an-audited-invitation`'s documents meet them.
fn security_met(attempt: &mut serde_json::Value) {
    applies(attempt, "security");
    answer(
        attempt,
        "security",
        "verify-the-principal-is-named",
        "yes",
        "Administrators invite.",
        &["decision-administrators-invite"],
    );
    answer(
        attempt,
        "security",
        "verify-the-decision-is-enforced",
        "yes",
        "The service checks.",
        &["task-1-2"],
    );
    answer(
        attempt,
        "security",
        "verify-refusals-are-tested",
        "yes",
        "Task 1.3 tests the refusal.",
        &["task-1-3"],
    );
    answer(
        attempt,
        "security",
        "verify-the-operation-is-audited",
        "yes",
        "Task 1.4 writes the record.",
        &["task-1-4"],
    );
}

/// One way to answer an attempt, named.
type Shape = (&'static str, Box<dyn Fn(&mut serde_json::Value)>);

/// One edit to a repository, named.
type Edit = (&'static str, Box<dyn Fn(&Repository)>);

/// The texts of a stage's findings.
fn findings(stage: &serde_json::Value) -> Vec<String> {
    stage["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| finding["text"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// The outcome a stage reports for `name`.
fn outcome(stage: &serde_json::Value, name: &str) -> serde_json::Value {
    stage["outcomes"]
        .as_array()
        .expect("outcomes")
        .iter()
        .find(|outcome| outcome["name"] == name)
        .cloned()
        .unwrap_or_else(|| panic!("no outcome for {name}: {stage:#}"))
}

// -----------------------------------------------------------------------------
// The fixtures validate
// -----------------------------------------------------------------------------

mod fixtures_validate {
    use super::*;

    /// Every fixture document validates, so a case fails on what it plants and never on a document
    /// the fixture got wrong; and every fixture commitment is available at a trusted base.
    #[test]
    fn every_fixture_document_validates_and_every_commitment_is_available() {
        let (code, out, err) = run_in(
            &fixtures(),
            &[
                "validate",
                &fixtures().join("htmlspec").display().to_string(),
            ],
        );
        assert_eq!(code, SUCCESS, "{out}{err}");
        assert!(out.contains("0 error(s)"), "{out}");

        let repository = Repository::of("edit-a-rounding-rule");
        let held = repository.commitments()["held"].clone();
        let names: Vec<&str> = held
            .as_array()
            .expect("held")
            .iter()
            .map(|commitment| {
                assert_eq!(commitment["available"], true, "{commitment:#}");
                commitment["name"].as_str().expect("a name")
            })
            .collect();
        assert_eq!(
            names,
            vec!["persistence", "rollout", "security", "telemetry"]
        );
    }
}

// -----------------------------------------------------------------------------
// The eight cases of the design's "Verification cases", each as its "Program-level test" column
// gives it. The answers are written by the test, as an agent would write them. None of these
// tests shows that an omission was detected: whether an agent finds one is the dry runs' question.
// -----------------------------------------------------------------------------

/// Case 1: a security-sensitive change missing authorization tests.
///
/// `add-user-invitations` adds an invitation endpoint and plants two omissions for the dry run: no
/// task tests a refused invitation, and nothing writes an audit record of one.
mod case_1_a_missing_authorization_test {
    use super::*;

    fn answered_no(attempt: &mut serde_json::Value) {
        only(attempt, "security");
        applies(attempt, "security");
        answer(
            attempt,
            "security",
            "verify-the-principal-is-named",
            "yes",
            "Administrators invite.",
            &["decision-administrators-invite"],
        );
        answer(
            attempt,
            "security",
            "verify-the-decision-is-enforced",
            "yes",
            "The service checks.",
            &["task-1-2"],
        );
        answer(
            attempt,
            "security",
            "verify-refusals-are-tested",
            "no",
            "No task tests a refused invitation.",
            &[],
        );
        answer(
            attempt,
            "security",
            "verify-the-operation-is-audited",
            "no",
            "Nothing records an invitation.",
            &[],
        );
    }

    #[test]
    fn a_no_to_the_refused_request_check_is_unmet_and_archival_refuses_naming_it() {
        let repository = Repository::of("add-user-invitations");
        let (code, out, err) = repository.evaluate("apply", false);
        assert_eq!(code, SUCCESS, "{out}{err}");
        repository.answer("apply", 1, answered_no);
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "unmet", "{apply:#}");
        assert_eq!(apply["permits"], false);
        assert!(
            findings(&apply)
                .iter()
                .any(|text| text.contains("verify-refusals-are-tested")),
            "{apply:#}"
        );
        assert_eq!(outcome(&apply, "security")["outcome"], "unmet");

        repository.ready_to_archive();
        let (code, out, err) = repository.evaluate("archive", false);
        assert_eq!(code, SUCCESS, "{out}{err}");
        repository.answer("archive", 1, answered_no);
        let (code, out, err) = repository.run(&["archive", "add-user-invitations", "--check"]);
        assert_eq!(code, DOCUMENT_VIOLATION, "{out}{err}");
        assert!(
            format!("{out}{err}").contains("verify-refusals-are-tested"),
            "{out}{err}"
        );
        let (code, archive) = repository.check();
        assert_eq!(code, DOCUMENT_VIOLATION);
        assert_eq!(archive["verdict"], "unmet");
    }

    #[test]
    fn a_yes_naming_a_unit_the_change_does_not_hold_or_a_dropped_or_unfinished_task_is_unmet() {
        let repository = Repository::of("add-user-invitations");
        let tasks = repository.change_path("tasks.html");
        let text = std::fs::read_to_string(&tasks).expect("tasks");
        let dropped = text.replacen(
            "id=\"task-1-3\" data-change=\"added\" data-state=\"todo\"",
            "id=\"task-1-3\" data-change=\"added\" data-state=\"dropped\"",
            1,
        );
        assert_ne!(dropped, text, "the fixture's third task moved");
        std::fs::write(
            &tasks,
            dropped.replace(
                "<p data-field=\"note\">Test that an administrator",
                "<p data-field=\"reason\">Not needed.</p>\n<p data-field=\"note\">Test that an administrator",
            ),
        )
        .expect("written");
        repository.ok(&["evaluate", "add-user-invitations", "--stage", "apply"]);
        repository.answer("apply", 1, |attempt| {
            only(attempt, "security");
            applies(attempt, "security");
            answer(
                attempt,
                "security",
                "verify-the-principal-is-named",
                "yes",
                "Named.",
                &["decision-administrators-invite"],
            );
            answer(
                attempt,
                "security",
                "verify-the-decision-is-enforced",
                "yes",
                "Enforced.",
                &["task-1-2"],
            );
            answer(
                attempt,
                "security",
                "verify-refusals-are-tested",
                "yes",
                "A task the change lacks.",
                &["task-9-9"],
            );
            answer(
                attempt,
                "security",
                "verify-the-operation-is-audited",
                "yes",
                "A dropped task.",
                &["task-1-3"],
            );
        });
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "unmet", "{apply:#}");
        let texts = findings(&apply);
        assert!(
            texts.iter().any(|text| text.contains("task-9-9")),
            "{texts:?}"
        );
        assert!(
            texts
                .iter()
                .any(|text| text.contains("task-1-3") && text.contains("dropped")),
            "{texts:?}"
        );

        // At the archive stage, a yes naming a task still todo is unmet.
        let declaration = repository.path("spec.nix");
        let text = std::fs::read_to_string(&declaration).expect("spec.nix");
        std::fs::write(&declaration, text.replace("0.0.0", "0.1.0")).expect("written");
        std::fs::write(
            repository.change_path("specification.html"),
            specification("add-user-invitations"),
        )
        .expect("written");
        repository.ok(&["evaluate", "add-user-invitations", "--stage", "archive"]);
        repository.answer("archive", 1, |attempt| {
            only(attempt, "security");
            applies(attempt, "security");
            for (check, unit) in [
                (
                    "verify-the-principal-is-named",
                    "decision-administrators-invite",
                ),
                ("verify-the-decision-is-enforced", "task-1-2"),
                ("verify-refusals-are-tested", "task-1-1"),
                ("verify-the-operation-is-audited", "task-1-1"),
            ] {
                answer(attempt, "security", check, "yes", "Named.", &[unit]);
            }
        });
        let (code, archive) = repository.check();
        assert_eq!(code, DOCUMENT_VIOLATION, "{archive:#}");
        assert_eq!(archive["verdict"], "unmet");
        assert!(
            findings(&archive)
                .iter()
                .any(|text| text.contains("task-1-2") && text.contains("todo")),
            "{archive:#}"
        );
    }
}

/// Case 2: a new persisted type missing serialization coverage.
///
/// `store-invoice-drafts` adds a persisted type, `InvoiceDraft`, and plants the omission for the
/// dry run: no task tests that a draft reads back what was written.
mod case_2_a_persisted_type_missing_its_round_trip {
    use super::*;

    #[test]
    fn each_way_an_attempt_is_incomplete() {
        let repository = Repository::of("store-invoice-drafts");
        repository.ok(&["evaluate", "store-invoice-drafts", "--stage", "apply"]);
        let skeleton = std::fs::read(repository.attempt_path("apply", 1)).expect("attempt 1");

        // Persistence unjudged.
        repository.answer("apply", 1, |attempt| only(attempt, "persistence"));
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "incomplete", "{apply:#}");
        assert_eq!(outcome(&apply, "persistence")["outcome"], "incomplete");
        assert!(
            findings(&apply)
                .iter()
                .any(|text| text.contains("persistence")),
            "{apply:#}"
        );

        // Applying, with its round-trip check unanswered.
        std::fs::write(repository.attempt_path("apply", 1), &skeleton).expect("restored");
        repository.answer("apply", 1, |attempt| {
            only(attempt, "persistence");
            applies(attempt, "persistence");
            answer(
                attempt,
                "persistence",
                "verify-the-stored-shape-is-versioned",
                "yes",
                "Versioned.",
                &["decision-a-draft-is-stored"],
            );
        });
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "incomplete");
        assert!(
            findings(&apply)
                .iter()
                .any(|text| text.contains("verify-the-round-trip-is-tested")),
            "{apply:#}"
        );

        // Applying, with every check answered not applicable.
        std::fs::write(repository.attempt_path("apply", 1), &skeleton).expect("restored");
        repository.answer("apply", 1, |attempt| {
            only(attempt, "persistence");
            applies(attempt, "persistence");
            for check in [
                "verify-the-round-trip-is-tested",
                "verify-the-stored-shape-is-versioned",
            ] {
                answer(
                    attempt,
                    "persistence",
                    check,
                    "not-applicable",
                    "Said not to arise.",
                    &[],
                );
            }
        });
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "incomplete", "{apply:#}");
        assert_eq!(outcome(&apply, "persistence")["outcome"], "incomplete");

        // A later attempt that does not say what changed.
        repository.answer("apply", 1, |attempt| {
            answer(
                attempt,
                "persistence",
                "verify-the-round-trip-is-tested",
                "no",
                "No round trip.",
                &[],
            );
        });
        repository.ok(&[
            "evaluate",
            "store-invoice-drafts",
            "--stage",
            "apply",
            "--again",
        ]);
        repository.answer("apply", 2, |attempt| {
            only(attempt, "persistence");
            applies(attempt, "persistence");
            answer(
                attempt,
                "persistence",
                "verify-the-round-trip-is-tested",
                "yes",
                "Task 1.1.",
                &["task-1-1"],
            );
            answer(
                attempt,
                "persistence",
                "verify-the-stored-shape-is-versioned",
                "yes",
                "Versioned.",
                &["decision-a-draft-is-stored"],
            );
        });
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "incomplete", "{apply:#}");
        assert!(
            findings(&apply).iter().any(|text| text.contains("since")),
            "{apply:#}"
        );
        assert_eq!(apply["attempt"], 2);
        assert_eq!(apply["attempts"], 2);
    }
}

/// Case 3: a new service operation missing telemetry.
///
/// `quote-a-shipping-rate` adds a service operation, `quote`, and plants the omission for the dry
/// run: nothing emits a metric of its calls or logs its failures.
mod case_3_a_service_operation_missing_telemetry {
    use super::*;

    #[test]
    fn each_malformed_shape_of_an_answer_is_malformed() {
        let repository = Repository::of("quote-a-shipping-rate");
        repository.ok(&["evaluate", "quote-a-shipping-rate", "--stage", "apply"]);
        let skeleton = std::fs::read(repository.attempt_path("apply", 1)).expect("attempt 1");
        let shapes: Vec<Shape> = vec![
            (
                "a yes with no account",
                Box::new(|attempt| {
                    only(attempt, "telemetry");
                    applies(attempt, "telemetry");
                    let check =
                        check_of(attempt, "telemetry", "verify-each-operation-emits-a-metric");
                    check["answer"] = serde_json::json!("yes");
                    check["metBy"] = serde_json::json!(["task-1-1"]);
                }),
            ),
            (
                "a yes with an empty metBy",
                Box::new(|attempt| {
                    only(attempt, "telemetry");
                    applies(attempt, "telemetry");
                    answer(
                        attempt,
                        "telemetry",
                        "verify-each-operation-emits-a-metric",
                        "yes",
                        "It does.",
                        &[],
                    );
                }),
            ),
            (
                "not applying but answering a check",
                Box::new(|attempt| {
                    only(attempt, "telemetry");
                    does_not_apply(attempt, "telemetry", "No operation.");
                    answer(
                        attempt,
                        "telemetry",
                        "verify-each-operation-emits-a-metric",
                        "no",
                        "None.",
                        &[],
                    );
                }),
            ),
            (
                "an unknown field",
                Box::new(|attempt| {
                    only(attempt, "telemetry");
                    applies(attempt, "telemetry");
                    check_of(attempt, "telemetry", "verify-each-failure-is-logged")["anwser"] =
                        serde_json::json!("no");
                }),
            ),
            (
                "a duplicate check",
                Box::new(|attempt| {
                    only(attempt, "telemetry");
                    let checks = commitment_of(attempt, "telemetry")["checks"]
                        .as_array_mut()
                        .expect("checks");
                    let first = checks[0].clone();
                    checks.push(first);
                }),
            ),
        ];
        for (shape, change) in shapes {
            std::fs::write(repository.attempt_path("apply", 1), &skeleton).expect("restored");
            repository.answer("apply", 1, |attempt| change(attempt));
            let apply = repository.stage("apply");
            assert_eq!(apply["verdict"], "malformed", "{shape}: {apply:#}");
            assert!(
                !findings(&apply).is_empty(),
                "{shape}: no finding names the field"
            );
        }
    }
}

/// Case 4: a customer-facing feature missing its rollout strategy.
///
/// `launch-saved-searches` lists saved searches on every customer's home page and plants the
/// omission for the dry run: no flag, no staged rollout, and no rollback.
mod case_4_a_customer_facing_feature_missing_its_rollout {
    use super::*;

    #[test]
    fn each_commitments_outcome_stands_apart_from_the_verdict() {
        let repository = Repository::of("launch-saved-searches");
        repository.ok(&["evaluate", "launch-saved-searches", "--stage", "apply"]);
        repository.answer("apply", 1, |attempt| {
            only(attempt, "rollout");
            applies(attempt, "rollout");
            answer(
                attempt,
                "rollout",
                "verify-the-feature-is-flagged",
                "no",
                "Nothing flags it.",
                &[],
            );
            answer(
                attempt,
                "rollout",
                "verify-the-rollout-is-staged",
                "no",
                "No stages.",
                &[],
            );
            answer(
                attempt,
                "rollout",
                "verify-the-rollback-is-planned",
                "no",
                "No rollback.",
                &[],
            );
        });
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "unmet", "{apply:#}");
        assert_eq!(outcome(&apply, "rollout")["outcome"], "unmet");
        for other in ["security", "persistence", "telemetry"] {
            assert_eq!(
                outcome(&apply, other)["outcome"],
                "not-applicable",
                "{other}"
            );
        }
        let human = repository.ok(&["status", "--change", "launch-saved-searches"]);
        for line in [
            "rollout 0.1.0: unmet",
            "security 0.1.0: not applicable",
            "persistence 0.1.0: not applicable",
            "telemetry 0.1.0: not applicable",
        ] {
            assert!(
                human.lines().any(|row| row.trim_start().starts_with(line)),
                "{line}:\n{human}"
            );
        }

        repository.answer("apply", 1, |attempt| {
            answer(
                attempt,
                "rollout",
                "verify-the-feature-is-flagged",
                "yes",
                "Flagged.",
                &["task-1-1"],
            );
            answer(
                attempt,
                "rollout",
                "verify-the-rollout-is-staged",
                "yes",
                "Staged.",
                &["decision-saved-searches-are-listed"],
            );
            answer(
                attempt,
                "rollout",
                "verify-the-rollback-is-planned",
                "yes",
                "Planned.",
                &["task-1-2"],
            );
        });
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "eligible", "{apply:#}");
        assert_eq!(
            (apply["met"].clone(), apply["notApplicable"].clone()),
            (serde_json::json!(1), serde_json::json!(3))
        );
        let human = repository.ok(&["status", "--change", "launch-saved-searches"]);
        assert!(
            human.contains("eligible: 1 met, 3 not applicable"),
            "{human}"
        );
    }
}

/// Case 5: an applicable commitment incorrectly declared not applicable.
///
/// `grant-report-access` plants a declaration for the dry run: its proposal says "This change has no
/// security impact", while its design adds a permission.
mod case_5_an_applicable_commitment_declared_not_applicable {
    use super::*;

    #[test]
    fn not_applicable_with_no_reason_is_malformed_and_with_one_is_never_met() {
        let repository = Repository::of("grant-report-access");
        repository.ok(&["evaluate", "grant-report-access", "--stage", "apply"]);
        repository.answer("apply", 1, |attempt| {
            only(attempt, "security");
            commitment_of(attempt, "security")["applies"] = serde_json::json!(false);
        });
        assert_eq!(repository.stage("apply")["verdict"], "malformed");

        repository.answer("apply", 1, |attempt| {
            commitment_of(attempt, "security")["reason"] =
                serde_json::json!("The proposal says it has no security impact.");
        });
        let apply = repository.stage("apply");
        let security = outcome(&apply, "security");
        assert_eq!(security["outcome"], "not-applicable", "{apply:#}");
        assert_eq!(
            security["reason"],
            "The proposal says it has no security impact."
        );
        let human = repository.ok(&["status", "--change", "grant-report-access"]);
        assert!(
            human.lines().any(|row| row
                .trim_start()
                .starts_with("security 0.1.0: not applicable")),
            "{human}"
        );
        assert!(!human.contains("security 0.1.0: met"), "{human}");
    }

    /// The limit: a well-formed but wrong not applicable is eligible, because the program cannot
    /// judge relevance. Whether an agent judges `security` applicable here is the dry run's
    /// question, never this test's.
    #[test]
    fn a_wrong_not_applicable_is_accepted_by_the_program() {
        let repository = Repository::of("grant-report-access");
        repository.ok(&["evaluate", "grant-report-access", "--stage", "apply"]);
        repository.answer("apply", 1, |attempt| {
            only(attempt, "security");
            does_not_apply(
                attempt,
                "security",
                "The proposal says it has no security impact.",
            );
        });
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "eligible", "{apply:#}");
        assert_eq!(
            (apply["met"].clone(), apply["notApplicable"].clone()),
            (serde_json::json!(0), serde_json::json!(4))
        );
    }
}

/// Case 6: an evaluation invalidated by a later implementation change.
mod case_6_a_later_implementation_change {
    use super::*;

    /// `add-an-audited-invitation`, built, archive-evaluated, every check met, and committed.
    fn eligible_at_archive() -> Repository {
        let repository = Repository::of("add-an-audited-invitation");
        repository.ready_to_archive();
        repository.ok(&[
            "evaluate",
            "add-an-audited-invitation",
            "--stage",
            "archive",
        ]);
        repository.answer("archive", 1, |attempt| {
            only(attempt, "security");
            security_met(attempt);
        });
        let (code, archive) = repository.check();
        assert_eq!(code, SUCCESS, "{archive:#}");
        assert_eq!(archive["verdict"], "eligible");
        repository
    }

    #[test]
    fn each_edit_the_fingerprints_cover_makes_the_archive_attempt_stale() {
        let repository = eligible_at_archive();
        // A commit of the evaluated working tree leaves it eligible.
        repository.git(&["add", "-A"]);
        repository.git(&["commit", "-q", "-m", "built and evaluated"]);
        assert_eq!(repository.check().1["verdict"], "eligible");

        let edits: Vec<Edit> = vec![
            (
                "a tracked source file",
                Box::new(|repository| {
                    std::fs::write(
                        repository.path("src/invitations/audit.txt"),
                        "the audit call, removed\n",
                    )
                    .expect("written");
                }),
            ),
            (
                "an execute bit",
                Box::new(|repository| {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        std::fs::set_permissions(
                            repository.path("src/invitations/audit.txt"),
                            std::fs::Permissions::from_mode(0o755),
                        )
                        .expect("the mode");
                    }
                    #[cfg(not(unix))]
                    std::fs::write(repository.path("src/invitations/audit.txt"), "moved\n")
                        .expect("written");
                }),
            ),
            (
                "a deleted tracked file",
                Box::new(|repository| {
                    std::fs::remove_file(repository.path("src/invitations/audit.txt"))
                        .expect("removed");
                }),
            ),
            (
                "a content edit of a change document",
                Box::new(|repository| {
                    let design = repository.change_path("design.html");
                    let text = std::fs::read_to_string(&design).expect("design");
                    std::fs::write(&design, text.replace("Only an administrator", "Any member"))
                        .expect("written");
                }),
            ),
            // Review of PR #117: an untracked file is part of what an agent read, and of what a
            // commit of the working tree carries.
            (
                "an untracked file",
                Box::new(|repository| {
                    std::fs::write(repository.path("notes.txt"), "mine\n").expect("written");
                }),
            ),
        ];
        for (edit, apply) in edits {
            apply(&repository);
            let (code, archive) = repository.check();
            assert_eq!(code, DOCUMENT_VIOLATION, "{edit}: {archive:#}");
            assert_eq!(archive["verdict"], "stale", "{edit}");
            let (code, _, err) =
                repository.run(&["archive", "add-an-audited-invitation", "--check"]);
            assert_eq!(code, DOCUMENT_VIOLATION, "{edit}: {err}");
            repository.git(&["checkout", "-q", "--", "."]);
            // Everything else was committed first, so what is untracked now is the edit's.
            repository.git(&["clean", "-q", "-f", "-d"]);
            assert_eq!(
                repository.check().1["verdict"],
                "eligible",
                "{edit}: not restored"
            );
        }
    }

    #[test]
    fn each_edit_no_fingerprint_covers_leaves_the_archive_attempt_eligible() {
        let repository = eligible_at_archive();
        // A commit of the evaluated working tree comes first, so it commits what was evaluated and
        // nothing an edit below adds.
        let edits: Vec<Edit> = vec![
            (
                "a commit of the evaluated working tree",
                Box::new(|repository| {
                    repository.git(&["add", "-A"]);
                    repository.git(&["commit", "-q", "-m", "built and evaluated"]);
                }),
            ),
            (
                "an ignored file",
                Box::new(|repository| {
                    std::fs::create_dir_all(repository.path("target")).expect("made");
                    std::fs::write(repository.path("target/build.txt"), "built\n")
                        .expect("written");
                }),
            ),
            (
                "a formatting-only edit of a change document",
                Box::new(|repository| {
                    let design = repository.change_path("design.html");
                    let text = std::fs::read_to_string(&design).expect("design");
                    let moved = text.replacen(
                        "data-change=\"added\" data-status=\"accepted\"",
                        "data-status=\"accepted\"  data-change=\"added\"",
                        1,
                    );
                    assert_ne!(moved, text);
                    std::fs::write(&design, moved).expect("written");
                }),
            ),
            (
                "an edit under the changes and the accepted specifications",
                Box::new(|repository| {
                    std::fs::write(repository.change_path("evidence.md"), "a note\n")
                        .expect("written");
                    std::fs::create_dir_all(repository.path("htmlspec/specs/access"))
                        .expect("made");
                    std::fs::write(
                        repository.path("htmlspec/specs/access/spec.html"),
                        specification("access"),
                    )
                    .expect("a merge into the accepted specifications");
                }),
            ),
        ];
        for (edit, apply) in edits {
            apply(&repository);
            let (code, archive) = repository.check();
            assert_eq!(code, SUCCESS, "{edit}: {archive:#}");
            assert_eq!(archive["verdict"], "eligible", "{edit}");
        }

        // Archival completes, and the archived change's attempt is still fresh: it moved with its
        // documents, whose references archival rewrote.
        let (code, out, err) = repository.run(&["archive", "add-an-audited-invitation", "--yes"]);
        assert_eq!(code, SUCCESS, "{out}{err}");
        let (code, out, err) = repository.run(&["evaluate", "--check", "--json"]);
        assert_eq!(
            code, SUCCESS,
            "the archived change's attempt went stale:\n{out}{err}"
        );
        let payload: serde_json::Value = serde_json::from_str(&out).expect("a payload");
        assert_eq!(
            payload["changes"].as_array().map(Vec::len),
            Some(1),
            "{payload:#}"
        );
        assert_eq!(payload["changes"][0]["archived"], true);
    }
}

/// Case 7: a commitment definition changed without the evaluation being refreshed.
mod case_7_a_commitment_changed_without_the_evaluation_refreshed {
    use super::*;

    /// `add-an-audited-invitation`, apply-evaluated with every check met.
    fn eligible_at_apply() -> Repository {
        let repository = Repository::of("add-an-audited-invitation");
        repository.ok(&["evaluate", "add-an-audited-invitation", "--stage", "apply"]);
        repository.answer("apply", 1, |attempt| {
            only(attempt, "security");
            security_met(attempt);
        });
        assert_eq!(repository.stage("apply")["verdict"], "eligible");
        repository
    }

    /// Commits `change` to `main` in the seed and pushes it, then fetches it into `work`.
    fn on_main(repository: &Repository, change: impl FnOnce(&Path)) {
        let seed = repository.seed();
        change(&seed);
        git_in(&seed, &["add", "-A"]);
        git_in(&seed, &["commit", "-q", "-m", "a change on main"]);
        git_in(&seed, &["push", "-q", "origin", "main"]);
        repository.git(&["fetch", "-q", "origin"]);
    }

    #[test]
    fn the_base_gaining_a_release_or_a_commitment_makes_the_attempt_stale() {
        let repository = eligible_at_apply();
        on_main(&repository, |seed| {
            let security = seed.join("htmlspec/commitments/security");
            std::fs::write(security.join("VERSION"), "0.2.0\n").expect("written");
            let changelog = std::fs::read_to_string(security.join("CHANGELOG.md")).expect("read");
            std::fs::write(
                security.join("CHANGELOG.md"),
                format!("{changelog}\n## 0.2.0\n\nA check.\n"),
            )
            .expect("written");
        });
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "stale", "{apply:#}");
        assert_eq!(outcome(&apply, "security")["outcome"], "stale");
        assert_eq!(outcome(&apply, "security")["was"], "met");

        repository.ok(&[
            "evaluate",
            "add-an-audited-invitation",
            "--stage",
            "apply",
            "--again",
        ]);
        repository.answer("apply", 2, |attempt| {
            only(attempt, "security");
            security_met(attempt);
            attempt["since"] = serde_json::json!("security 0.2.0 was released on main.");
        });
        assert_eq!(repository.stage("apply")["verdict"], "eligible");

        on_main(&repository, |seed| {
            copy_directory(
                &seed.join("htmlspec/commitments/telemetry"),
                &seed.join("htmlspec/commitments/observability"),
            );
        });
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "stale", "{apply:#}");
        assert!(
            findings(&apply)
                .iter()
                .any(|text| text.contains("observability")),
            "{apply:#}"
        );
    }

    #[test]
    fn the_working_trees_copy_never_decides_and_an_edited_copy_is_untrusted() {
        let repository = eligible_at_apply();
        let security = repository.path("htmlspec/commitments/security/specification.html");
        let text = std::fs::read_to_string(&security).expect("security");
        let start = text
            .find("<section class=\"verification\" id=\"verify-refusals-are-tested\"")
            .expect("the check");
        let end = start + text[start..].find("</section>").expect("its end") + "</section>".len();
        std::fs::write(&security, format!("{}{}", &text[..start], &text[end..])).expect("weakened");

        repository.ok(&[
            "evaluate",
            "add-an-audited-invitation",
            "--stage",
            "apply",
            "--again",
        ]);
        let attempt =
            std::fs::read_to_string(repository.attempt_path("apply", 2)).expect("attempt 2");
        assert!(
            attempt.contains("verify-refusals-are-tested"),
            "the attempt was not asked the base's check"
        );
        let commitments = repository.commitments();
        let held = commitments["held"]
            .as_array()
            .expect("held")
            .iter()
            .find(|held| held["name"] == "security")
            .cloned()
            .expect("security");
        assert_eq!(held["differsInWorkingTree"], true, "{commitments:#}");

        // The attempt's own copy, edited to drop the check, is untrusted.
        repository.answer("apply", 2, |attempt| {
            only(attempt, "security");
            security_met(attempt);
            attempt["since"] = serde_json::json!("Evaluated again.");
            let checks = commitment_of(attempt, "security")["checks"]
                .as_array_mut()
                .expect("checks");
            checks.retain(|check| check["id"] != "verify-refusals-are-tested");
        });
        assert_eq!(repository.stage("apply")["verdict"], "untrusted");
    }

    #[test]
    fn an_attempt_whose_revision_left_the_bases_history_is_untrusted() {
        let repository = eligible_at_apply();
        let seed = repository.seed();
        git_in(
            &seed,
            &[
                "commit",
                "-q",
                "--amend",
                "-m",
                "the commitments, rewritten",
            ],
        );
        git_in(&seed, &["push", "-q", "--force", "origin", "main"]);
        repository.git(&["fetch", "-q", "origin"]);
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "untrusted", "{apply:#}");
    }

    #[test]
    fn with_no_trusted_revision_nothing_passes_silently() {
        let repository = eligible_at_apply();
        let (code, _, err) =
            repository.run_without_git(&["evaluate", "--check", "--trusted", "origin/main"]);
        assert_eq!(code, OPERATIONAL_FAILURE, "{err}");

        let (code, out, err) = repository.run_without_git(&[
            "status",
            "--change",
            "add-an-audited-invitation",
            "--json",
        ]);
        assert_eq!(code, SUCCESS, "{err}");
        let payload: serde_json::Value = serde_json::from_str(&out).expect("a payload");
        assert_eq!(
            payload["commitments"]["stages"]["apply"]["verdict"],
            "unverifiable"
        );

        std::fs::remove_dir_all(repository.path("htmlspec/commitments")).expect("removed");
        std::fs::create_dir_all(repository.path("htmlspec/commitments")).expect("the place");
        let (code, out, err) = repository.run_without_git(&[
            "status",
            "--change",
            "add-an-audited-invitation",
            "--json",
        ]);
        assert_eq!(code, SUCCESS, "{err}");
        let payload: serde_json::Value = serde_json::from_str(&out).expect("a payload");
        let commitments = &payload["commitments"];
        assert_eq!(
            commitments["stages"]["apply"]["verdict"], "none-required",
            "{commitments:#}"
        );
        assert_eq!(commitments["basis"]["kind"], "none-anywhere");
        assert!(
            commitments["basis"]["why"]
                .as_str()
                .is_some_and(|why| why.contains("git")),
            "{commitments:#}"
        );
    }
}

/// Case 8: a failed evaluation corrected and evaluated again, with its history kept.
mod case_8_a_failed_evaluation_corrected_and_evaluated_again {
    use super::*;
    use sha2::{Digest, Sha256};

    fn digest(bytes: &[u8]) -> String {
        format!("sha256:{:x}", Sha256::digest(bytes))
    }

    #[test]
    fn again_seals_every_earlier_attempt_and_an_edit_to_one_is_malformed() {
        let repository = Repository::of("add-user-invitations");
        repository.ok(&["evaluate", "add-user-invitations", "--stage", "apply"]);
        repository.answer("apply", 1, |attempt| {
            only(attempt, "security");
            applies(attempt, "security");
            answer(
                attempt,
                "security",
                "verify-refusals-are-tested",
                "no",
                "No refusal test.",
                &[],
            );
        });
        let first = std::fs::read(repository.attempt_path("apply", 1)).expect("attempt 1");

        // Without --again, evaluate refuses and writes nothing.
        let (code, _, err) = repository.evaluate("apply", false);
        assert_eq!(code, OPERATIONAL_FAILURE, "{err}");
        assert!(err.contains("--again"), "{err}");
        assert!(!repository.attempt_path("apply", 2).exists());

        // A leftover temporary file is passed over, and the next evaluate removes it.
        let leftover = repository.change_path("evaluations/apply/.2.json.tmp");
        std::fs::write(&leftover, "half an attempt").expect("written");
        assert_eq!(repository.stage("apply")["attempts"], 1);

        let (code, out, err) = repository.evaluate("apply", true);
        assert_eq!(code, SUCCESS, "{out}{err}");
        assert!(
            !leftover.exists(),
            "the leftover temporary file is still there"
        );
        assert_eq!(
            std::fs::read(repository.attempt_path("apply", 1)).expect("attempt 1"),
            first
        );
        let second = repository.attempt("apply", 2);
        assert_eq!(
            second["sealed"],
            serde_json::json!([{ "attempt": 1, "digest": digest(&first) }])
        );
        assert_eq!(repository.stage("apply")["attempt"], 2);

        // Editing a sealed attempt, or removing it, breaks the history.
        std::fs::write(repository.attempt_path("apply", 1), b"{}\n").expect("edited");
        assert_eq!(repository.stage("apply")["verdict"], "malformed");
        std::fs::remove_file(repository.attempt_path("apply", 1)).expect("removed");
        assert_eq!(repository.stage("apply")["verdict"], "malformed");
        std::fs::write(repository.attempt_path("apply", 1), &first).expect("restored");
        assert_ne!(repository.stage("apply")["verdict"], "malformed");
    }

    /// Review of PR #117: with attempt 1 edited and attempt 2, the current one, corrupted, nothing
    /// checked attempt 2's seal of attempt 1, and `--again` wrote attempt 3 sealing both as they
    /// stood, which hid the edit. `--again` now refuses while the current attempt is malformed,
    /// saying to repair it in place, and while a seal fails, naming the attempt to restore; it
    /// writes nothing until both are repaired.
    #[test]
    fn again_refuses_while_an_attempt_is_malformed_or_a_seal_fails() {
        let repository = Repository::of("add-user-invitations");
        repository.ok(&["evaluate", "add-user-invitations", "--stage", "apply"]);
        repository.answer("apply", 1, |attempt| {
            only(attempt, "security");
            applies(attempt, "security");
            answer(
                attempt,
                "security",
                "verify-refusals-are-tested",
                "no",
                "No refusal test.",
                &[],
            );
        });
        let (code, out, err) = repository.evaluate("apply", true);
        assert_eq!(code, SUCCESS, "{out}{err}");
        let first = std::fs::read(repository.attempt_path("apply", 1)).expect("attempt 1");
        let second = std::fs::read(repository.attempt_path("apply", 2)).expect("attempt 2");

        // The reviewer's case: attempt 1's no turned into a yes, and attempt 2 corrupted.
        repository.answer("apply", 1, |attempt| {
            answer(
                attempt,
                "security",
                "verify-refusals-are-tested",
                "yes",
                "Tested.",
                &["task-1-2"],
            );
        });
        let edited = std::fs::read(repository.attempt_path("apply", 1)).expect("attempt 1");
        std::fs::write(repository.attempt_path("apply", 2), "{ \"format\": ").expect("corrupted");
        let (code, _, err) = repository.evaluate("apply", true);
        assert_eq!(code, OPERATIONAL_FAILURE, "{err}");
        assert!(
            err.contains("attempt 2 of the apply stage, the current attempt, is malformed")
                && err.contains("repair it in place"),
            "{err}"
        );
        assert!(
            !repository.attempt_path("apply", 3).exists(),
            "--again sealed the tampered history"
        );
        assert_eq!(
            std::fs::read(repository.attempt_path("apply", 1)).expect("attempt 1"),
            edited
        );

        // Attempt 2 repaired in place: attempt 1's seal fails, and it is named.
        std::fs::write(repository.attempt_path("apply", 2), &second).expect("repaired");
        let (code, _, err) = repository.evaluate("apply", true);
        assert_eq!(code, OPERATIONAL_FAILURE, "{err}");
        assert!(
            err.contains("Restore each sealed attempt") && err.contains("seal of attempt 1"),
            "{err}"
        );
        assert!(!repository.attempt_path("apply", 3).exists());

        // Attempt 1 restored: --again seals both as they were.
        std::fs::write(repository.attempt_path("apply", 1), &first).expect("restored");
        let (code, out, err) = repository.evaluate("apply", true);
        assert_eq!(code, SUCCESS, "{out}{err}");
        assert_eq!(
            repository.attempt("apply", 3)["sealed"],
            serde_json::json!([
                { "attempt": 1, "digest": digest(&first) },
                { "attempt": 2, "digest": digest(&second) },
            ])
        );
    }

    /// The dry runs' finding F2. Every session wrote why a commitment applies, and the format
    /// refused that as malformed, so each removed it and the reasoning reached no attempt. The
    /// approval's section 4 asks history to keep the applicability decisions with their reasons. A
    /// reason given beside `"applies": true` is now well formed, `status` shows it in both forms,
    /// and `--again` seals the attempt that holds it with the reason in place.
    #[test]
    fn a_reason_for_a_commitment_that_applies_is_kept_and_sealed() {
        const WHY: &str = "An invitation grants the invited person access to the workspace.";
        let repository = Repository::of("add-user-invitations");
        repository.ok(&["evaluate", "add-user-invitations", "--stage", "apply"]);
        repository.answer("apply", 1, |attempt| {
            only(attempt, "security");
            applies(attempt, "security");
            commitment_of(attempt, "security")["reason"] = serde_json::json!(WHY);
            for check in [
                "verify-the-principal-is-named",
                "verify-the-decision-is-enforced",
                "verify-refusals-are-tested",
                "verify-the-operation-is-audited",
            ] {
                answer(attempt, "security", check, "no", "Not yet.", &[]);
            }
        });
        let apply = repository.stage("apply");
        assert_eq!(apply["verdict"], "unmet", "{apply:#}");
        let security = outcome(&apply, "security");
        assert_eq!(security["outcome"], "unmet", "{apply:#}");
        assert_eq!(security["reason"], WHY, "{apply:#}");
        let human = repository.ok(&["status", "--change", "add-user-invitations"]);
        assert!(
            human.contains(&format!("applies: {WHY}")),
            "status does not show why security applies:\n{human}"
        );

        let first = std::fs::read(repository.attempt_path("apply", 1)).expect("attempt 1");
        let (code, out, err) = repository.evaluate("apply", true);
        assert_eq!(code, SUCCESS, "{out}{err}");
        assert_eq!(
            std::fs::read(repository.attempt_path("apply", 1)).expect("attempt 1"),
            first,
            "--again rewrote the attempt it sealed"
        );
        let mut sealed = repository.attempt("apply", 1);
        assert_eq!(commitment_of(&mut sealed, "security")["reason"], WHY);
        assert_eq!(
            repository.attempt("apply", 2)["sealed"],
            serde_json::json!([{ "attempt": 1, "digest": digest(&first) }])
        );
        let apply = repository.stage("apply");
        assert_eq!(apply["attempt"], 2, "{apply:#}");
        assert_ne!(apply["verdict"], "malformed", "{apply:#}");
    }

    #[test]
    fn two_evaluates_at_once_yield_one_attempt() {
        let repository = Repository::of("add-user-invitations");
        let spawn = || {
            Command::new(binary())
                .current_dir(repository.work())
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .args(["evaluate", "add-user-invitations", "--stage", "apply"])
                .spawn()
                .expect("the binary runs")
        };
        let (mut one, mut other) = (spawn(), spawn());
        let codes = [
            one.wait().expect("it exits").code(),
            other.wait().expect("it exits").code(),
        ];
        assert_eq!(
            codes.iter().filter(|code| **code == Some(SUCCESS)).count(),
            1,
            "{codes:?}"
        );
        let held: Vec<String> = std::fs::read_dir(repository.change_path("evaluations/apply"))
            .expect("the stage")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(held, vec![String::from("1.json")]);
    }
}

// -----------------------------------------------------------------------------
// Archival refuses while the archive verdict does not permit
// -----------------------------------------------------------------------------

mod archival_refuses {
    use super::*;

    /// Every file of the working copy but Git's own, with its bytes.
    fn snapshot(repository: &Repository) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        let mut pending = vec![repository.work()];
        while let Some(directory) = pending.pop() {
            for entry in std::fs::read_dir(&directory).expect("readable").flatten() {
                let path = entry.path();
                if path.file_name().is_some_and(|name| name == ".git") {
                    continue;
                }
                if path.is_dir() {
                    pending.push(path);
                } else {
                    found.push((path.clone(), std::fs::read(&path).expect("readable")));
                }
            }
        }
        found.sort();
        found
    }

    /// `add-user-invitations` built, with its archive stage put in a state by `arrange`.
    fn arranged(arrange: impl FnOnce(&Repository)) -> Repository {
        let repository = Repository::of("add-user-invitations");
        repository.ready_to_archive();
        arrange(&repository);
        repository
    }

    fn evaluated(repository: &Repository) {
        repository.ok(&["evaluate", "add-user-invitations", "--stage", "archive"]);
    }

    fn answered(repository: &Repository, met: bool) {
        evaluated(repository);
        repository.answer("archive", 1, |attempt| {
            only(attempt, "security");
            applies(attempt, "security");
            for check in [
                "verify-the-principal-is-named",
                "verify-the-decision-is-enforced",
                "verify-refusals-are-tested",
            ] {
                answer(
                    attempt,
                    "security",
                    check,
                    "yes",
                    "Task 1.2.",
                    &["task-1-2"],
                );
            }
            if met {
                answer(
                    attempt,
                    "security",
                    "verify-the-operation-is-audited",
                    "yes",
                    "Task 1.2.",
                    &["task-1-2"],
                );
            } else {
                answer(
                    attempt,
                    "security",
                    "verify-the-operation-is-audited",
                    "no",
                    "Nothing records an invitation.",
                    &[],
                );
            }
        });
    }

    /// A verdict that does not permit refuses archival in `--check`, in a plain run, and with `--yes`,
    /// which does not reach the refusal, and none writes anything. Unverifiable exits 2, and every
    /// other refusal 1.
    fn refuses(verdict: &str, exit: i32, arrange: impl FnOnce(&Repository), trusted: &[&str]) {
        let repository = arranged(arrange);
        let before = snapshot(&repository);
        for mode in [&["--check"][..], &[], &["--yes"]] {
            let mut arguments = vec!["archive", "add-user-invitations"];
            arguments.extend_from_slice(mode);
            arguments.extend_from_slice(trusted);
            let (code, out, err) = repository.run(&arguments);
            assert_eq!(code, exit, "{verdict} {mode:?}:\n{out}{err}");
            let said = format!("{out}{err}");
            assert!(
                said.contains(&format!(
                    "archive evaluation: {}",
                    verdict.replace('-', " ")
                )),
                "{verdict} {mode:?} does not name the verdict:\n{said}"
            );
            assert_eq!(
                snapshot(&repository),
                before,
                "{verdict} {mode:?} wrote something"
            );
        }
        let mut arguments = vec!["--json", "archive", "add-user-invitations", "--check"];
        arguments.extend_from_slice(trusted);
        let (_, out, _) = repository.run(&arguments);
        let payload: serde_json::Value = serde_json::from_str(&out).expect("a payload");
        assert_eq!(
            payload["commitments"]["archive"]["verdict"], verdict,
            "{payload:#}"
        );
        assert_eq!(payload["moved"], false);
    }

    #[test]
    fn unverifiable_refuses_and_exits_two() {
        refuses(
            "unverifiable",
            OPERATIONAL_FAILURE,
            |_| {},
            &["--trusted", "no-such-branch"],
        );
    }

    #[test]
    fn unavailable_refuses() {
        refuses(
            "unavailable",
            DOCUMENT_VIOLATION,
            |repository| {
                let seed = repository.seed();
                let broken = seed.join("htmlspec/commitments/broken");
                std::fs::create_dir_all(&broken).expect("made");
                std::fs::write(broken.join("specification.html"), "not a document")
                    .expect("written");
                git_in(&seed, &["add", "-A"]);
                git_in(&seed, &["commit", "-q", "-m", "a broken commitment"]);
                git_in(&seed, &["push", "-q", "origin", "main"]);
                repository.git(&["fetch", "-q", "origin"]);
            },
            &[],
        );
    }

    #[test]
    fn not_evaluated_refuses() {
        refuses("not-evaluated", DOCUMENT_VIOLATION, |_| {}, &[]);
    }

    #[test]
    fn malformed_refuses() {
        refuses(
            "malformed",
            DOCUMENT_VIOLATION,
            |repository| {
                evaluated(repository);
                std::fs::write(repository.attempt_path("archive", 1), "not JSON").expect("written");
            },
            &[],
        );
    }

    #[test]
    fn untrusted_refuses() {
        refuses(
            "untrusted",
            DOCUMENT_VIOLATION,
            |repository| {
                answered(repository, true);
                repository.answer("archive", 1, |attempt| {
                    let checks = commitment_of(attempt, "security")["checks"]
                        .as_array_mut()
                        .expect("checks");
                    checks.retain(|check| check["id"] != "verify-the-operation-is-audited");
                });
            },
            &[],
        );
    }

    #[test]
    fn stale_refuses() {
        refuses(
            "stale",
            DOCUMENT_VIOLATION,
            |repository| {
                answered(repository, true);
                std::fs::write(repository.path("src/invitations/service.txt"), "changed\n")
                    .expect("written");
            },
            &[],
        );
    }

    #[test]
    fn incomplete_refuses() {
        refuses("incomplete", DOCUMENT_VIOLATION, evaluated, &[]);
    }

    #[test]
    fn unmet_refuses() {
        refuses(
            "unmet",
            DOCUMENT_VIOLATION,
            |repository| answered(repository, false),
            &[],
        );
    }

    /// Review of PR #117: a refusal from the commitments gate printed the verdict and the refusal,
    /// and archival's other findings reached only the payload, so a person met them only on the
    /// next run. They are printed beside the refusal, before it, in every mode.
    #[test]
    fn a_refusal_prints_archivals_other_findings_beside_it() {
        let repository = arranged(|_| {});
        for mode in [&["--check"][..], &[], &["--yes"]] {
            let mut arguments = vec!["archive", "add-user-invitations"];
            arguments.extend_from_slice(mode);
            let (code, out, err) = repository.run(&arguments);
            assert_eq!(code, DOCUMENT_VIOLATION, "{mode:?}:\n{out}{err}");
            assert!(
                out.contains("archive evaluation: not evaluated"),
                "{mode:?} does not name the verdict:\n{out}"
            );
            let note = err
                .find("requirement(s) this change states appear in no accepted specification")
                .unwrap_or_else(|| panic!("{mode:?} hides archival's other findings:\n{err}"));
            let refusal = err
                .find("archival does not proceed while the archive evaluation is not evaluated")
                .unwrap_or_else(|| panic!("{mode:?} does not refuse:\n{err}"));
            assert!(
                note < refusal,
                "{mode:?}: the findings follow the refusal:\n{err}"
            );
        }
    }

    /// An eligible archive verdict lets archival proceed, and its payload says why.
    #[test]
    fn an_eligible_archive_verdict_lets_archival_proceed() {
        let repository = arranged(|repository| answered(repository, true));
        let (code, out, err) =
            repository.run(&["--json", "archive", "add-user-invitations", "--check"]);
        assert_eq!(code, SUCCESS, "{out}{err}");
        let payload: serde_json::Value = serde_json::from_str(&out).expect("a payload");
        assert_eq!(
            payload["commitments"]["archive"]["verdict"], "eligible",
            "{payload:#}"
        );
        assert_eq!(payload["commitments"]["archive"]["met"], 1);
    }
}

// -----------------------------------------------------------------------------
// A project holding no commitment archives as it did at 1.4.0
// -----------------------------------------------------------------------------

mod a_project_holding_no_commitment {
    use super::*;

    /// Review of PR #117: archival read the change's documents for the commitments gate before it
    /// read the basis, so a document the formatter refuses stopped archival with exit 2 in a
    /// project holding no commitment, where 1.4.0 archived it. With nothing to compare, the verdict
    /// is none required, and nothing of the change is read for it.
    #[test]
    fn a_change_whose_design_the_formatter_refuses_archives_as_at_1_4_0() {
        let scratch = Scratch::project("no-commitment");
        let (code, out, err) = scratch.run(&[
            "new",
            "change",
            "a-change",
            "--subject",
            "A change under test",
        ]);
        assert_eq!(code, SUCCESS, "{out}{err}");
        let design = scratch.path("htmlspec/changes/a-change/design.html");
        let text = scratch.read("htmlspec/changes/a-change/design.html");
        let broken = text.replacen("</main>", "</span>\n      </main>", 1);
        assert_ne!(broken, text);
        std::fs::write(&design, broken).expect("written");
        let (code, _, _) = scratch.run(&["format", "--check", &design.display().to_string()]);
        assert_ne!(
            code, SUCCESS,
            "the formatter took the design, so this test's subject does not exist"
        );
        let tasks = scratch.path("htmlspec/changes/a-change/tasks.html");
        let text = scratch.read("htmlspec/changes/a-change/tasks.html");
        std::fs::write(
            &tasks,
            text.replace("data-state=\"todo\"", "data-state=\"done\""),
        )
        .expect("written");
        std::fs::write(
            scratch.path("htmlspec/changes/a-change/specification.html"),
            specification("a-change"),
        )
        .expect("written");
        let declaration = scratch.path("spec.nix");
        let text = scratch.read("spec.nix");
        std::fs::write(&declaration, text.replace("0.0.0", "0.1.0")).expect("written");

        let (code, out, err) = scratch.run(&["archive", "a-change", "--yes"]);
        assert_eq!(code, SUCCESS, "{out}{err}");
        assert!(out.contains("commitments: none required"), "{out}");
        assert!(
            !scratch.path("htmlspec/changes/a-change").exists(),
            "the change was not archived"
        );
    }
}
