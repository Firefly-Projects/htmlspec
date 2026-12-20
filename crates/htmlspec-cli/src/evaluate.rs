//! `htmlspec evaluate`: start the next attempt of a change's evaluation against the project's
//! commitments, or, with `--check`, assess the archive stage of what a pull request archives.
//!
//! The change `hold-a-change-to-the-project-s-commitments`, its design's decisions 10, 12, 14, and
//! 18. The program writes a skeleton and never an answer: an attempt copies each commitment the
//! trusted base holds, every check unanswered, with the revision and content it was asked of, and an
//! agent writes the answers. It is written through a hidden temporary file linked into place, so an
//! attempt is whole or absent, and an existing attempt is never opened for writing.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::commands::{resolve_change_in, Refusal};
use crate::commitments::read::{Reader, DEFAULT_BASE};
use crate::commitments::report::{BasisReport, StageReport};
use crate::commitments::{
    assess, skeleton, AttemptNumber, Basis, Commitment, RecordFault, Sealing, Stage, Unsealable,
    Verdict,
};
use crate::exit::Outcome;
use crate::git::Git;
use crate::output::Streams;
use crate::project::ProjectRoot;

/// What `evaluate` was asked to do, once its options are read together.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Write the next attempt of one stage of one change.
    Write {
        /// The change, by name or by directory.
        change: String,
        /// The stage.
        stage: Stage,
        /// Whether an earlier attempt is to be sealed by a new one.
        again: bool,
    },
    /// Write nothing, and assess the archive stage of the change named, or of every change archived
    /// since the trusted base and every active change holding an archive attempt whose directory
    /// differs from the base's.
    Check {
        /// The change, where one is named.
        change: Option<String>,
    },
}

impl Mode {
    /// Reads `evaluate`'s options into one mode, or the sentence that says which is missing or
    /// surplus.
    pub fn of(
        change: Option<String>,
        stage: Option<Stage>,
        again: bool,
        check: bool,
    ) -> Result<Self, &'static str> {
        match (change, stage, again, check) {
            (change, None | Some(Stage::Archive), false, true) => Ok(Self::Check { change }),
            (_, Some(Stage::Apply), _, true) => Err(
                "--check assesses the archive stage, which is the one archival refuses on, so it \
                 takes no --stage apply. Drop --stage, or drop --check to write an apply attempt",
            ),
            (_, _, true, true) => Err(
                "--check writes nothing, so it takes no --again. Drop one: `htmlspec evaluate \
                 --check` to assess, or `htmlspec evaluate <change> --stage <stage> --again` to \
                 write the next attempt",
            ),
            (Some(change), Some(stage), again, false) => Ok(Self::Write {
                change,
                stage,
                again,
            }),
            (None, _, _, false) => Err(
                "writing an attempt needs a change: `htmlspec evaluate <change> --stage apply` or \
                 `--stage archive`. To assess what is archived, pass --check",
            ),
            (Some(_), None, _, false) => Err(
                "writing an attempt needs its stage: --stage apply, before the change's first task \
                 leaves todo, or --stage archive, after the project's version is raised",
            ),
        }
    }
}

/// Runs `evaluate` in `mode`, against the trusted base `trusted` names, or `origin/HEAD`.
pub fn command<O: Write, E: Write>(
    mode: Mode,
    trusted: Option<&str>,
    store: Option<&str>,
    streams: &mut Streams<O, E>,
) -> Outcome {
    let project = match crate::store::project_for(store) {
        Ok(project) => project,
        Err(report) => {
            let _ = streams.failure(&report);
            return Outcome::OperationalFailure;
        }
    };
    let working = match std::env::current_dir() {
        Ok(working) => working,
        Err(error) => {
            let _ = streams.failure(&format!("the working directory cannot be read: {error}"));
            return Outcome::OperationalFailure;
        }
    };
    let reader = Reader::new(Git::on_this_machine(), &project, &working);
    match mode {
        Mode::Write {
            change,
            stage,
            again,
        } => match change_directory(&project, &change, store) {
            Ok(directory) => write(&reader, &directory, stage, again, trusted, streams),
            Err(report) => refuse(streams, &report),
        },
        Mode::Check { change } => check(&reader, change.as_deref(), trusted, store, streams),
    }
}

/// Prints `report` as a refusal and exits as an operation that could not run.
fn refuse<O: Write, E: Write>(streams: &mut Streams<O, E>, report: &str) -> Outcome {
    let _ = streams.failure(report);
    Outcome::OperationalFailure
}

/// The directory of the change `named`, which must be an active change or an archived one of the
/// project, never a runbook, a run's record, or a path beneath a change's evidence.
fn change_directory(
    project: &ProjectRoot,
    named: &str,
    store: Option<&str>,
) -> Result<PathBuf, String> {
    let directory = resolve_change_in(store, Path::new(named), Refusal::Evaluation)?;
    if project.is_within_change_evidence(&directory) {
        return Err(format!(
            "{} is beneath a change's evidence, which no operation of the program writes into. \
             Name the change itself",
            directory.display()
        ));
    }
    let canonical = crate::project::canonical(&directory);
    let active = canonical.parent()
        == Some(crate::project::canonical(&project.changes()).as_path())
        && canonical != crate::project::canonical(&project.archive());
    if active || project.is_archived_change(&directory) {
        Ok(directory)
    } else {
        Err(format!(
            "{} is not a change of the project at {}: a change is a directory in {}, or one \
             archived in {}",
            directory.display(),
            project.path().display(),
            project.changes().display(),
            project.archive().display()
        ))
    }
}

/// The change's name, as reports and payloads name it.
fn change_name(directory: &Path) -> String {
    directory
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| directory.display().to_string())
}

/// Writes the next attempt of `stage` for the change at `directory`, or refuses, writing nothing.
fn write<O: Write, E: Write>(
    reader: &Reader<'_>,
    directory: &Path,
    stage: Stage,
    again: bool,
    trusted: Option<&str>,
    streams: &mut Streams<O, E>,
) -> Outcome {
    let archived = reader.project().is_archived_change(directory);
    if archived && stage == Stage::Apply {
        return refuse(
            streams,
            &format!(
                "{} is archived, so its work has started and finished: an archived change takes \
                 an archive attempt alone",
                directory.display()
            ),
        );
    }
    if stage == Stage::Archive
        && !directory
            .join(crate::project::CHANGE_SPECIFICATION)
            .exists()
    {
        return refuse(
            streams,
            &format!(
                "{} has no {}, and the archive stage evaluates the change as built, which its \
                 specification states. Write it first, as archival's second step does",
                directory.display(),
                crate::project::CHANGE_SPECIFICATION
            ),
        );
    }
    let gathered = match reader.gather(&reader.in_force(trusted), directory) {
        Ok(gathered) => gathered,
        Err(fault) => return refuse(streams, &fault.to_string()),
    };
    let inputs = reader.inputs(&gathered, directory, stage);
    let assessment = assess(stage, &inputs);
    let named = trusted.unwrap_or(DEFAULT_BASE);
    let basis = BasisReport {
        named,
        was_named: trusted.is_some(),
        basis: &inputs.basis,
        held: &inputs.held,
        differs: &inputs.working_tree_differs,
    };
    let change = change_name(directory);

    match &assessment.verdict {
        Verdict::Unverifiable(causes) => {
            let mut report = String::from(
                "evaluate does not write an attempt while what it would be compared with cannot be \
                 read:",
            );
            for cause in causes.as_slice() {
                report.push_str(&format!("\n  {cause}"));
            }
            if trusted.is_none() {
                report.push_str(
                    "\nName the branch this change merges into with --trusted, never a revision \
                     this change wrote",
                );
            }
            return refuse(streams, &report);
        }
        Verdict::NoneRequired(_) => {
            for line in basis.lines() {
                let _ = streams.report(&format!("{line}\n"));
            }
            let _ = streams.report(&format!(
                "{change}: no commitment is required of it, so nothing was written\n"
            ));
            emit_written(streams, &change, stage, None, &basis, &[]);
            return Outcome::Success;
        }
        Verdict::Unavailable(causes) => {
            let mut report = String::from(
                "evaluate does not write an attempt while a commitment at the trusted base cannot \
                 be evaluated against, and no change passes while one cannot. Repair it on the \
                 base:",
            );
            for (name, cause) in causes.as_slice() {
                report.push_str(&format!("\n  {}: {cause}", name.as_str()));
            }
            let _ = streams.failure(&report);
            return Outcome::DocumentViolation;
        }
        _ => {}
    }
    let Ok(Basis::Trusted(base)) = &inputs.basis else {
        return refuse(
            streams,
            "no trusted base was read, so no attempt can pin one",
        );
    };
    if archived {
        match reader.archived_at(&base.revision) {
            Ok(held) if held.contains(&change) => {
                return refuse(
                    streams,
                    &format!(
                        "{change} is archived in {} as well, so it is history, and nothing writes \
                         into it. Only a change archived since the trusted base takes a new \
                         archive attempt",
                        base.named
                    ),
                )
            }
            Ok(_) => {}
            Err(fault) => {
                return refuse(
                    streams,
                    &format!(
                        "whether {} holds {change} could not be read: {fault}",
                        base.named
                    ),
                )
            }
        }
    }

    let (number, seals) = match (&inputs.history, again) {
        (Ok(None), false) => (AttemptNumber::FIRST, Vec::new()),
        (Ok(None), true) => {
            return refuse(
                streams,
                &format!(
                    "the {} stage has no attempt to evaluate again, so --again has nothing to seal. \
                     Run `htmlspec evaluate {change} --stage {}`",
                    stage.name(),
                    stage.name()
                ),
            )
        }
        (Ok(Some(history)), false) => {
            return refuse(
                streams,
                &format!(
                    "the {} stage already holds attempt {}, and evaluate never writes an attempt \
                     again. Answer it, or start the next with `htmlspec evaluate {change} --stage {} \
                     --again`, which keeps every earlier attempt as it is",
                    stage.name(),
                    history.current_number().get(),
                    stage.name()
                ),
            )
        }
        (Ok(Some(history)), true) => match history.seal_next(stage) {
            Ok(Sealing { next, seals }) => (next, seals),
            Err(unsealable) => {
                return refuse(streams, &unsealable_report(&unsealable, stage, &change));
            }
        },
        (Err(faults), _) => {
            let mut report = String::from(
                "the stage's attempts are not a history, so no next attempt can seal them. Restore \
                 what is missing, and remove what is no attempt:",
            );
            for fault in faults.as_slice() {
                report.push_str(&format!("\n  {fault}"));
            }
            return refuse(streams, &report);
        }
    };

    // Read wherever the base holds a commitment, which every verdict reaching here needs.
    let Some(change_read) = &gathered.change else {
        return refuse(
            streams,
            "the change's documents were not read, because no commitment compares them, so no \
             attempt records them",
        );
    };
    let evaluated = match reader.evaluated(change_read) {
        Ok(evaluated) => evaluated,
        Err(report) => return refuse(streams, &report),
    };
    let commitments: Vec<Commitment> = inputs.held.available().cloned().collect();
    let text = skeleton(stage, number, &seals, base, &evaluated, &commitments);
    let stage_directory = ProjectRoot::evaluations(directory, stage);
    let written = match publish(&stage_directory, number, &text) {
        Ok(written) => written,
        Err(report) => return refuse(streams, &report),
    };

    let copied: Vec<String> = commitments
        .iter()
        .map(|commitment| format!("{} {}", commitment.name.as_str(), commitment.version))
        .collect();
    let _ = streams.report(&format!(
        "{}: wrote attempt {} of the {} evaluation, against {} ({}), copying {} commitment(s): {}. \
         Judge whether each applies, answer each check of each one that applies, and read the \
         verdict with `htmlspec status --change {change}`.\n",
        written.display(),
        number.get(),
        stage.name(),
        base.named,
        base.revision.object().short(),
        copied.len(),
        copied.join(", ")
    ));
    emit_written(
        streams,
        &change,
        stage,
        Some((&written, number)),
        &basis,
        &commitments,
    );
    Outcome::Success
}

/// Why `--again` refuses, as a person reads it: the attempt to repair and how, and every fault.
fn unsealable_report(unsealable: &Unsealable, stage: Stage, change: &str) -> String {
    let (head, faults): (String, &[RecordFault]) = match unsealable {
        Unsealable::Current { attempt, faults } => (
            format!(
                "attempt {n} of the {stage} stage, the current attempt, is malformed, and --again \
                 would seal every attempt as it stands, whatever an earlier one now says, so it \
                 does not write. Attempt {n} is not sealed yet: repair it in place, as `htmlspec \
                 status --change {change}` reads it, and run --again then:",
                n = attempt.get(),
                stage = stage.name()
            ),
            faults.as_slice(),
        ),
        Unsealable::Seals(faults) => (
            format!(
                "a sealed attempt of the {} stage is not as it was sealed, and --again would seal \
                 it as it stands, so it does not write. Restore each sealed attempt named here from \
                 history, which Git holds:",
                stage.name()
            ),
            faults.as_slice(),
        ),
        Unsealable::Exhausted => {
            return String::from("no attempt number follows the current one");
        }
    };
    let mut report = head;
    for fault in faults {
        report.push_str(&format!("\n  {fault}"));
    }
    report
}

/// Writes attempt `number` into `stage_directory`, whole or not at all, and returns its path.
///
/// A hidden temporary file is written and linked into place with [`std::fs::hard_link`], which fails
/// rather than replace an attempt that exists, so a second `evaluate` racing this one fails on the
/// link and writes nothing. A temporary file an earlier run left behind is removed first.
///
/// **Each run's temporary file is its own**, named for the attempt and the process, and a run
/// removes only a temporary file it created. Under one shared name, a second run that found the
/// first's file there removed it on its way out, and the first's link then failed too, so two runs
/// at once could write no attempt at all; and a run could link a file another run was still
/// writing. Now, where a run's sweep removes a temporary file another run is still writing, that
/// run's link finds nothing and fails, and the sweeping run links its own, so exactly one attempt
/// is written.
fn publish(stage_directory: &Path, number: AttemptNumber, text: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(stage_directory)
        .map_err(|error| format!("cannot create {}: {error}", stage_directory.display()))?;
    if let Ok(entries) = std::fs::read_dir(stage_directory) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') && name.contains(".json") && name.ends_with(".tmp") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let target = stage_directory.join(number.file_name());
    let temporary = stage_directory.join(format!(
        ".{}.{}.tmp",
        number.file_name(),
        std::process::id()
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| {
            format!(
                "cannot write {}: {error}. Nothing was written",
                temporary.display()
            )
        })?;
    if let Err(error) = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
    {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!(
            "cannot write {}: {error}. Nothing was written",
            temporary.display()
        ));
    }
    drop(file);
    let linked = std::fs::hard_link(&temporary, &target);
    let _ = std::fs::remove_file(&temporary);
    linked.map_err(|error| match error.kind() {
        std::io::ErrorKind::AlreadyExists => format!(
            "{} appeared while this evaluate ran, so another took its number. Nothing was written",
            target.display()
        ),
        std::io::ErrorKind::NotFound => format!(
            "{} was removed while this evaluate ran, most likely by another evaluate writing {}. \
             Nothing was written",
            temporary.display(),
            target.display()
        ),
        _ => format!(
            "cannot write {}: {error}. Nothing was written",
            target.display()
        ),
    })?;
    Ok(target)
}

/// The payload of a write: whether an attempt was written, where, and what it copied.
fn emit_written<O: Write, E: Write>(
    streams: &mut Streams<O, E>,
    change: &str,
    stage: Stage,
    written: Option<(&Path, AttemptNumber)>,
    basis: &BasisReport<'_>,
    commitments: &[Commitment],
) {
    if !streams.form().is_structured() {
        return;
    }
    let payload = json!({
        "mode": "write",
        "change": change,
        "stage": stage.name(),
        "written": written.is_some(),
        "attempt": written.map(|(path, _)| path.display().to_string()),
        "number": written.map(|(_, number)| number.get()),
        "basis": basis.basis_json(),
        "commitments": commitments
            .iter()
            .map(|commitment| json!({
                "name": commitment.name.as_str(),
                "version": commitment.version.to_string(),
            }))
            .collect::<Vec<_>>(),
    });
    if let Ok(json) = serde_json::to_string_pretty(&payload) {
        let _ = streams.payload(&json);
    }
}

/// One change `--check` assesses, or leaves unchecked.
struct Checked {
    name: String,
    directory: PathBuf,
    archived: bool,
}

/// The changes `--check` covers with no change named, and the active changes it leaves unchecked
/// because this branch has not changed them.
#[derive(Default)]
struct Scope {
    covered: Vec<Checked>,
    skipped: Vec<Checked>,
}

/// Assesses the archive stage of each change `--check` covers, writing nothing.
///
/// The commitments in force are read once, and each change's own documents and attempts once each.
fn check<O: Write, E: Write>(
    reader: &Reader<'_>,
    named: Option<&str>,
    trusted: Option<&str>,
    store: Option<&str>,
    streams: &mut Streams<O, E>,
) -> Outcome {
    let project = reader.project();
    let base_named = trusted.unwrap_or(DEFAULT_BASE);
    let in_force = reader.in_force(trusted);
    let basis_report = BasisReport {
        named: base_named,
        was_named: trusted.is_some(),
        basis: &in_force.basis,
        held: &in_force.held,
        differs: &in_force.working_tree_differs,
    };

    let scope: Scope = match named {
        Some(named) => match change_directory(project, named, store) {
            Ok(directory) => Scope {
                covered: vec![Checked {
                    name: change_name(&directory),
                    archived: project.is_archived_change(&directory),
                    directory,
                }],
                skipped: Vec::new(),
            },
            Err(report) => return refuse(streams, &report),
        },
        None => match &in_force.basis {
            Err(fault) => {
                for line in basis_report.lines() {
                    let _ = streams.report(&format!("{line}\n"));
                }
                emit_checked(streams, &basis_report, &[], &[]);
                let _ = streams.failure(&format!(
                    "the changes to check are found against the trusted base, which could not be \
                     read: {fault}"
                ));
                return Outcome::OperationalFailure;
            }
            Ok(Basis::NoneAnywhere { .. }) => Scope::default(),
            Ok(Basis::Trusted(base)) => match covered_since(reader, project, &base.revision) {
                Ok(scope) => scope,
                Err(report) => return refuse(streams, &report),
            },
        },
    };
    let Scope { covered, skipped } = scope;

    for line in basis_report.lines() {
        let _ = streams.report(&format!("{line}\n"));
    }
    let mut assessed = Vec::with_capacity(covered.len());
    for checked in &covered {
        let gathered = match reader.gather(&in_force, &checked.directory) {
            Ok(gathered) => gathered,
            Err(fault) => return refuse(streams, &format!("{}: {fault}", checked.name)),
        };
        let inputs = reader.inputs(&gathered, &checked.directory, Stage::Archive);
        let assessment = assess(Stage::Archive, &inputs);
        assessed.push((checked, inputs, assessment));
    }

    let mut entries = Vec::with_capacity(assessed.len());
    for (checked, inputs, assessment) in &assessed {
        let report = StageReport {
            stage: Stage::Archive,
            inputs,
            assessment,
        };
        let _ = streams.report(&format!(
            "{}{}:\n",
            checked.name,
            if checked.archived { " (archived)" } else { "" }
        ));
        for line in report.lines() {
            let _ = streams.report(&format!("  {line}\n"));
        }
        entries.push(json!({
            "change": checked.name,
            "directory": checked.directory.display().to_string(),
            "archived": checked.archived,
            "archive": report.json(),
        }));
    }
    emit_checked(streams, &basis_report, &entries, &skipped);

    let unverifiable = assessed
        .iter()
        .any(|(_, _, assessment)| matches!(assessment.verdict, Verdict::Unverifiable(_)));
    let refused = assessed
        .iter()
        .filter(|(_, _, assessment)| !assessment.verdict.permits())
        .count();
    if !skipped.is_empty() {
        let _ = streams.report(&format!(
            "{} active change(s) holding an archive attempt not checked, because {} holds each \
             exactly as the working tree does, so this branch has not changed it: {}. Name one to \
             check it\n",
            skipped.len(),
            base_named,
            skipped
                .iter()
                .map(|checked| checked.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let _ = streams.report(&match (assessed.len(), refused, skipped.is_empty()) {
        (0, _, true) => String::from(
            "no change to check: none is archived since the trusted base, and no active change \
             holds an archive attempt\n",
        ),
        (0, _, false) => String::from(
            "no change to check: none is archived since the trusted base, and no active change \
             this branch changed holds an archive attempt\n",
        ),
        (checked, 0, _) => {
            format!("{checked} change(s) checked, and each one's archive verdict permits\n")
        }
        (checked, refused, _) => {
            format!("{checked} change(s) checked, and {refused} archive verdict(s) do not permit\n")
        }
    });
    if unverifiable {
        Outcome::OperationalFailure
    } else if refused > 0 {
        Outcome::DocumentViolation
    } else {
        Outcome::Success
    }
}

/// What `--check` covers with no change named, against the base at `revision`, each in name order:
/// every change archived since the base, and every active change holding an archive attempt whose
/// directory this branch changed.
///
/// **An active change is skipped where the base holds its directory exactly as the working tree
/// does**: no tracked file beneath it differs from the base's, committed or not, and no file Git
/// would add is there. Such a change is another pull request's, or one already on the base, and
/// this branch did not touch it, so its attempt is no finding of this branch's (review of PR #117:
/// an unrelated pull request failed on another change's stale attempt). In a pipeline, where the
/// working tree is the pull request's head, that is the difference between the base and the head.
fn covered_since(
    reader: &Reader<'_>,
    project: &ProjectRoot,
    revision: &crate::git::Revision,
) -> Result<Scope, String> {
    let at_base = reader
        .archived_at(revision)
        .map_err(|fault| format!("the trusted base's archive could not be read: {fault}"))?;
    let mut scope = Scope::default();
    if let Ok(entries) = std::fs::read_dir(project.archive()) {
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| !at_base.contains(name))
            .collect();
        names.sort();
        scope.covered.extend(names.into_iter().map(|name| Checked {
            directory: project.archive().join(&name),
            name,
            archived: true,
        }));
    }
    let holding: Vec<String> = crate::commands::active_changes(project)
        .into_iter()
        .filter(|name| {
            !matches!(
                crate::commitments::read::read_history(&project.change(name), Stage::Archive),
                Ok(None)
            )
        })
        .collect();
    if holding.is_empty() {
        return Ok(scope);
    }
    let changed = reader
        .active_changes_differing_from(revision)
        .map_err(|fault| {
            format!("which active changes differ from the trusted base could not be read: {fault}")
        })?;
    for name in holding {
        let checked = Checked {
            directory: project.change(&name),
            archived: false,
            name,
        };
        if changed.contains(&checked.name) {
            scope.covered.push(checked);
        } else {
            scope.skipped.push(checked);
        }
    }
    Ok(scope)
}

/// The payload of `--check`: the basis, each change's archive assessment, and each active change
/// left unchecked because this branch has not changed it.
fn emit_checked<O: Write, E: Write>(
    streams: &mut Streams<O, E>,
    basis: &BasisReport<'_>,
    changes: &[Value],
    skipped: &[Checked],
) {
    if !streams.form().is_structured() {
        return;
    }
    let permits = changes
        .iter()
        .all(|change| change["archive"]["permits"] == Value::Bool(true));
    let payload = json!({
        "mode": "check",
        "basis": basis.basis_json(),
        "held": basis.held_json(),
        "changes": changes,
        "skipped": skipped
            .iter()
            .map(|checked| json!({
                "change": checked.name,
                "directory": checked.directory.display().to_string(),
            }))
            .collect::<Vec<_>>(),
        "permits": permits,
    });
    if let Ok(json) = serde_json::to_string_pretty(&payload) {
        let _ = streams.payload(&json);
    }
}

#[cfg(test)]
mod tests {
    //! `evaluate`'s tests, on scratch repositories. The eight cases of the design's verification
    //! table are in `tests/commitments.rs`, against the built binary; these hold the operation's
    //! own refusals and writes.

    use super::*;
    use crate::commitments::read::tests::{repository, security, tasks, write_commitment};
    use crate::commitments::{parse_attempt, Stage, Verdict};
    use crate::git::tests::Scratch;
    use crate::output::Form;
    use crate::runbook_release::ContentDigest;

    /// Runs `write` for `change` in `scratch`'s project, returning the outcome and what it said.
    fn written(
        scratch: &Scratch,
        project: &ProjectRoot,
        change: &Path,
        stage: Stage,
        again: bool,
        trusted: Option<&str>,
    ) -> (Outcome, String, String) {
        let reader = Reader::new(Git::on_this_machine(), project, scratch.path());
        let mut streams = Streams::new(Form::Human, Vec::new(), Vec::new());
        let outcome = write(&reader, change, stage, again, trusted, &mut streams);
        let (out, err) = streams.into_parts();
        (
            outcome,
            String::from_utf8_lossy(&out).into_owned(),
            String::from_utf8_lossy(&err).into_owned(),
        )
    }

    /// Every file beneath `directory`, with its bytes.
    fn files(directory: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        let mut pending = vec![directory.to_owned()];
        while let Some(at) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&at) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let bytes = std::fs::read(&path).expect("readable");
                    found.push((path, bytes));
                }
            }
        }
        found.sort();
        found
    }

    /// A repository holding `security` on `main`, and a change on a branch.
    fn a_change(label: &str) -> (Scratch, ProjectRoot, PathBuf) {
        let (scratch, project) = repository(label, &[("security", security())]);
        scratch.write("htmlspec/changes/a-change/tasks.html", &tasks("A change"));
        scratch.git(&["checkout", "-q", "-b", "a-change"]);
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "a change"]);
        let change = project.change("a-change");
        (scratch, project, change)
    }

    #[test]
    fn the_options_read_as_one_mode() {
        let change = || Some(String::from("a-change"));
        assert_eq!(
            Mode::of(change(), Some(Stage::Apply), false, false),
            Ok(Mode::Write {
                change: String::from("a-change"),
                stage: Stage::Apply,
                again: false
            })
        );
        assert_eq!(
            Mode::of(None, None, false, true),
            Ok(Mode::Check { change: None })
        );
        assert_eq!(
            Mode::of(change(), Some(Stage::Archive), false, true),
            Ok(Mode::Check { change: change() })
        );
        for refused in [
            Mode::of(change(), Some(Stage::Apply), false, true),
            Mode::of(None, None, true, true),
            Mode::of(None, Some(Stage::Apply), false, false),
            Mode::of(change(), None, false, false),
        ] {
            assert!(refused.is_err(), "{refused:?}");
        }
    }

    /// An attempt is written whole through a hidden temporary file, a leftover temporary file is
    /// removed first, and an attempt that appeared meanwhile is never replaced.
    #[test]
    fn publish_writes_whole_removes_a_leftover_and_never_replaces() {
        let scratch = Scratch::new("publish");
        let stage = scratch.join("evaluations/apply");
        scratch.write("evaluations/apply/.1.json.tmp", "half");
        scratch.write("evaluations/apply/.7.json.tmp", "older");
        scratch.write(
            "evaluations/apply/.1.json.4242.tmp",
            "another run's, abandoned",
        );
        let path =
            publish(&stage, AttemptNumber::FIRST, "{ \"whole\": true }\n").expect("it is written");
        assert_eq!(path, stage.join("1.json"));
        assert_eq!(
            std::fs::read_to_string(&path).expect("readable"),
            "{ \"whole\": true }\n"
        );
        let names: Vec<String> = std::fs::read_dir(&stage)
            .expect("the stage")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![String::from("1.json")],
            "a temporary file survived"
        );

        // A second run that took the same number fails on the link and leaves the first's bytes.
        let refused = publish(&stage, AttemptNumber::FIRST, "{ \"second\": true }\n")
            .expect_err("an existing attempt is never replaced");
        assert!(refused.contains("appeared"), "{refused}");
        assert_eq!(
            std::fs::read_to_string(&path).expect("readable"),
            "{ \"whole\": true }\n"
        );
        assert!(!stage.join(".1.json.tmp").exists());
    }

    /// Attempt 1 is a whole skeleton, and `--again` seals every earlier attempt with each one's bytes
    /// unchanged.
    #[test]
    fn the_first_attempt_is_whole_and_again_seals_every_earlier_one() {
        let (scratch, project, change) = a_change("evaluate-again");
        let (outcome, out, err) = written(&scratch, &project, &change, Stage::Apply, false, None);
        assert_eq!(
            outcome,
            Outcome::OperationalFailure,
            "no origin/HEAD, yet:\n{out}{err}"
        );
        let (outcome, out, err) = written(
            &scratch,
            &project,
            &change,
            Stage::Apply,
            false,
            Some("main"),
        );
        assert_eq!(outcome, Outcome::Success, "{out}{err}");
        assert!(
            out.contains("wrote attempt 1 of the apply evaluation"),
            "{out}"
        );
        let stage = ProjectRoot::evaluations(&change, Stage::Apply);
        let first = std::fs::read(stage.join("1.json")).expect("attempt 1");
        assert!(parse_attempt(Stage::Apply, AttemptNumber::FIRST, &first).is_ok());
        let value: serde_json::Value = serde_json::from_slice(&first).expect("JSON");
        assert_eq!(value["commitments"].as_array().map(Vec::len), Some(1));
        assert_eq!(value["commitments"][0]["name"], "security");

        for _ in 0..2 {
            let (outcome, out, err) = written(
                &scratch,
                &project,
                &change,
                Stage::Apply,
                true,
                Some("main"),
            );
            assert_eq!(outcome, Outcome::Success, "{out}{err}");
        }
        let second = std::fs::read(stage.join("2.json")).expect("attempt 2");
        let third: serde_json::Value =
            serde_json::from_slice(&std::fs::read(stage.join("3.json")).expect("attempt 3"))
                .expect("JSON");
        assert_eq!(
            third["sealed"],
            json!([
                { "attempt": 1, "digest": ContentDigest::of(&first).as_str() },
                { "attempt": 2, "digest": ContentDigest::of(&second).as_str() },
            ])
        );
        assert_eq!(
            std::fs::read(stage.join("1.json")).expect("attempt 1"),
            first
        );
        assert_eq!(
            std::fs::read(stage.join("2.json")).expect("attempt 2"),
            second
        );
    }

    /// Each refusal the transition table names writes nothing.
    #[test]
    fn each_refusal_writes_nothing() {
        let (scratch, project, change) = a_change("evaluate-refusals");
        let before = files(&scratch.join("htmlspec"));
        let cases: Vec<(&str, Stage, bool, Option<&str>)> = vec![
            ("again with no attempt", Stage::Apply, true, Some("main")),
            (
                "the archive stage with no specification",
                Stage::Archive,
                false,
                Some("main"),
            ),
            (
                "a trusted base that does not resolve",
                Stage::Apply,
                false,
                Some("no-such"),
            ),
        ];
        for (case, stage, again, trusted) in cases {
            let (outcome, _, err) = written(&scratch, &project, &change, stage, again, trusted);
            assert_eq!(outcome, Outcome::OperationalFailure, "{case}: {err}");
            assert_eq!(
                files(&scratch.join("htmlspec")),
                before,
                "{case} wrote something"
            );
        }

        // An attempt that exists is never written again without --again.
        let (outcome, out, err) = written(
            &scratch,
            &project,
            &change,
            Stage::Apply,
            false,
            Some("main"),
        );
        assert_eq!(outcome, Outcome::Success, "{out}{err}");
        let after_one = files(&scratch.join("htmlspec"));
        let (outcome, _, err) = written(
            &scratch,
            &project,
            &change,
            Stage::Apply,
            false,
            Some("main"),
        );
        assert_eq!(outcome, Outcome::OperationalFailure, "{err}");
        assert!(err.contains("--again"), "{err}");
        assert_eq!(files(&scratch.join("htmlspec")), after_one);

        // A commitment at the base that cannot be evaluated against refuses, exit 1.
        write_commitment(&scratch, "broken", "not a document");
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "a broken commitment"]);
        let before = files(&scratch.join("htmlspec"));
        let (outcome, _, err) = written(
            &scratch,
            &project,
            &change,
            Stage::Apply,
            true,
            Some("a-change"),
        );
        assert_eq!(outcome, Outcome::DocumentViolation, "{err}");
        assert!(err.contains("broken"), "{err}");
        assert_eq!(files(&scratch.join("htmlspec")), before);
    }

    /// An archived change takes an archive attempt only where the trusted base does not hold it, and
    /// never an apply attempt.
    #[test]
    fn an_archived_change_the_base_holds_is_history() {
        let (scratch, project) = repository("evaluate-archived", &[("security", security())]);
        let archived = project.archive().join("2026-12-19-a-change");
        scratch.write(
            "htmlspec/changes/archive/2026-12-19-a-change/tasks.html",
            &tasks("Done"),
        );
        scratch.write(
            "htmlspec/changes/archive/2026-12-19-a-change/specification.html",
            &crate::commitments::read::tests::specification("Done", &[]),
        );
        let (outcome, _, err) = written(
            &scratch,
            &project,
            &archived,
            Stage::Apply,
            false,
            Some("main"),
        );
        assert_eq!(outcome, Outcome::OperationalFailure, "{err}");

        // Archived on this branch and not on main: it takes an archive attempt.
        scratch.git(&["checkout", "-q", "-b", "archiving"]);
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "archived here"]);
        let (outcome, out, err) = written(
            &scratch,
            &project,
            &archived,
            Stage::Archive,
            false,
            Some("main"),
        );
        assert_eq!(outcome, Outcome::Success, "{out}{err}");

        // Held by the base, it is history.
        let (outcome, _, err) = written(
            &scratch,
            &project,
            &archived,
            Stage::Archive,
            true,
            Some("archiving"),
        );
        assert_eq!(outcome, Outcome::OperationalFailure, "{err}");
        assert!(err.contains("history"), "{err}");
    }

    /// `--trusted HEAD` on a branch that edited a commitment pins a revision outside the real base's
    /// history, so the gate that names the base reads the attempt as untrusted.
    #[test]
    fn an_attempt_trusting_head_on_a_branch_that_edited_a_commitment_is_untrusted() {
        let (scratch, project, change) = a_change("evaluate-trusted-head");
        let weakened = crate::commitments::read::tests::specification(
            "Security",
            &[(
                "req-name-who-may-act",
                &[(
                    "verify-the-principal-is-named",
                    "Is the authorized principal named?",
                )],
            )],
        );
        write_commitment(&scratch, "security", &weakened);
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "weaken the commitment"]);
        let (outcome, out, err) = written(
            &scratch,
            &project,
            &change,
            Stage::Apply,
            false,
            Some("HEAD"),
        );
        assert_eq!(outcome, Outcome::Success, "{out}{err}");

        let reader = Reader::new(Git::on_this_machine(), &project, scratch.path());
        let inputs = reader
            .read_inputs(&change, Stage::Apply, Some("main"))
            .expect("read");
        let verdict = assess(Stage::Apply, &inputs).verdict;
        assert!(matches!(verdict, Verdict::Untrusted(_)), "{verdict:?}");
    }

    /// A path beneath a change's evidence, and a directory that is no change, are refused.
    #[test]
    fn a_path_beneath_evidence_or_outside_the_changes_is_refused() {
        let (scratch, project, change) = a_change("evaluate-places");
        std::fs::create_dir_all(change.join("evidence")).expect("evidence");
        std::fs::create_dir_all(project.runbooks().join("release/runs")).expect("runs");
        for path in [
            change.join("evidence"),
            project.runbooks().join("release/runs"),
            project.archive(),
            scratch.join("htmlspec"),
        ] {
            let refused = change_directory(&project, &path.display().to_string(), None);
            assert!(
                refused.is_err(),
                "{} was taken for a change",
                path.display()
            );
        }
        assert!(change_directory(&project, &change.display().to_string(), None).is_ok());
    }
}

#[cfg(test)]
mod check_tests {
    //! `evaluate --check`'s tests: each exit, the changes it covers, and those it leaves unchecked.

    use super::*;
    use crate::commitments::read::tests::{repository, security, specification, tasks};
    use crate::git::tests::Scratch;
    use crate::output::Form;

    /// Runs `--check` in `scratch`'s project, returning the outcome and its payload.
    fn checked(
        scratch: &Scratch,
        project: &ProjectRoot,
        named: Option<&str>,
        trusted: Option<&str>,
    ) -> (Outcome, Value) {
        let reader = Reader::new(Git::on_this_machine(), project, scratch.path());
        let mut streams = Streams::new(Form::Structured, Vec::new(), Vec::new());
        let outcome = check(&reader, named, trusted, None, &mut streams);
        let (out, err) = streams.into_parts();
        let payload = serde_json::from_slice(&out)
            .unwrap_or_else(|_| json!({ "stderr": String::from_utf8_lossy(&err).into_owned() }));
        (outcome, payload)
    }

    /// The names of the changes a payload checked.
    fn names(payload: &Value) -> Vec<String> {
        payload["changes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|change| change["change"].as_str().unwrap_or_default().to_owned())
            .collect()
    }

    /// An active change with a specification and an archive attempt, the attempt answered by `answer`.
    fn evaluated(
        scratch: &Scratch,
        project: &ProjectRoot,
        name: &str,
        answer: impl FnOnce(&mut Value),
    ) {
        scratch.write(&format!("htmlspec/changes/{name}/tasks.html"), &tasks(name));
        scratch.write(
            &format!("htmlspec/changes/{name}/specification.html"),
            &specification(name, &[]),
        );
        let reader = Reader::new(Git::on_this_machine(), project, scratch.path());
        let mut streams = Streams::new(Form::Human, Vec::new(), Vec::new());
        let change = project.change(name);
        let outcome = write(
            &reader,
            &change,
            Stage::Archive,
            false,
            Some("main"),
            &mut streams,
        );
        let (_, err) = streams.into_parts();
        assert_eq!(
            outcome,
            Outcome::Success,
            "{}",
            String::from_utf8_lossy(&err)
        );
        let path = ProjectRoot::evaluations(&change, Stage::Archive).join("1.json");
        let mut attempt: Value =
            serde_json::from_slice(&std::fs::read(&path).expect("attempt 1")).expect("JSON");
        answer(&mut attempt);
        std::fs::write(&path, serde_json::to_string_pretty(&attempt).expect("JSON"))
            .expect("written");
    }

    fn does_not_apply(attempt: &mut Value) {
        attempt["commitments"][0]["applies"] = json!(false);
        attempt["commitments"][0]["reason"] = json!("It alters no one's access.");
    }

    /// Exit 0 where there is none to check or every one permits, 1 where one does not, and 2 where
    /// one could not be determined or the base could not be read.
    #[test]
    fn each_exit() {
        let (scratch, project) = repository("check-exits", &[("security", security())]);
        scratch.git(&["checkout", "-q", "-b", "work"]);
        scratch.write("htmlspec/changes/plan-only/tasks.html", &tasks("A plan"));
        let (outcome, payload) = checked(&scratch, &project, None, Some("main"));
        assert_eq!(outcome, Outcome::Success, "{payload:#}");
        assert!(
            names(&payload).is_empty(),
            "a plan-only change was checked: {payload:#}"
        );

        evaluated(&scratch, &project, "building", |_| {});
        let (outcome, payload) = checked(&scratch, &project, None, Some("main"));
        assert_eq!(outcome, Outcome::DocumentViolation, "{payload:#}");
        assert_eq!(names(&payload), vec![String::from("building")]);
        assert_eq!(payload["changes"][0]["archive"]["verdict"], "incomplete");

        let (outcome, _) = checked(&scratch, &project, None, Some("no-such"));
        assert_eq!(
            outcome,
            Outcome::OperationalFailure,
            "a named base fell back"
        );

        std::fs::remove_dir_all(project.change("building")).expect("removed");
        evaluated(&scratch, &project, "building", does_not_apply);
        let (outcome, payload) = checked(&scratch, &project, None, Some("main"));
        assert_eq!(outcome, Outcome::Success, "{payload:#}");
        assert_eq!(payload["changes"][0]["archive"]["verdict"], "eligible");
        assert_eq!(payload["permits"], true);

        // A change named is checked whether it holds an attempt or not, and here holds none.
        let (outcome, payload) = checked(
            &scratch,
            &project,
            Some(&project.change("plan-only").display().to_string()),
            Some("main"),
        );
        assert_eq!(outcome, Outcome::DocumentViolation, "{payload:#}");
        assert_eq!(payload["changes"][0]["archive"]["verdict"], "not-evaluated");
    }

    /// Review of PR #117: with no change named, `--check` checked every active change holding an
    /// archive attempt, so a pull request that touched none of them failed on another change's
    /// stale attempt. An active change the base holds exactly as the working tree does is left
    /// unchecked, and the report names it; one this branch edits, or adds an attempt to, is
    /// checked.
    #[test]
    fn an_active_change_the_branch_has_not_changed_is_left_unchecked() {
        let (scratch, project) = repository("check-untouched", &[("security", security())]);
        // On the base: an active change whose archive attempt is incomplete.
        evaluated(&scratch, &project, "settled", |_| {});
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "a change, evaluated"]);
        // The branch edits only something else.
        scratch.git(&["checkout", "-q", "-b", "unrelated"]);
        scratch.write("src/code.txt", "code, revised\n");
        scratch.git(&["commit", "-q", "-a", "-m", "unrelated work"]);

        let (outcome, payload) = checked(&scratch, &project, None, Some("main"));
        assert_eq!(outcome, Outcome::Success, "{payload:#}");
        assert!(names(&payload).is_empty(), "{payload:#}");
        assert_eq!(payload["skipped"][0]["change"], "settled", "{payload:#}");
        let reader = Reader::new(Git::on_this_machine(), &project, scratch.path());
        let mut streams = Streams::new(Form::Human, Vec::new(), Vec::new());
        let _ = check(&reader, None, Some("main"), None, &mut streams);
        let (out, _) = streams.into_parts();
        let out = String::from_utf8_lossy(&out);
        assert!(
            out.contains("1 active change(s) holding an archive attempt not checked")
                && out.contains("has not changed it: settled"),
            "{out}"
        );

        // Named, it is checked whatever the branch did.
        let (outcome, payload) = checked(
            &scratch,
            &project,
            Some(&project.change("settled").display().to_string()),
            Some("main"),
        );
        assert_eq!(outcome, Outcome::DocumentViolation, "{payload:#}");
        assert_eq!(payload["skipped"], json!([]));

        // Edited by the branch, committed or not, it is checked.
        let tasks = project.change("settled").join("tasks.html");
        let text = std::fs::read_to_string(&tasks).expect("tasks");
        std::fs::write(&tasks, text.replace("Test a refusal", "Test the refusal"))
            .expect("written");
        let (outcome, payload) = checked(&scratch, &project, None, Some("main"));
        assert_eq!(outcome, Outcome::DocumentViolation, "{payload:#}");
        assert_eq!(names(&payload), vec![String::from("settled")]);
        assert_eq!(payload["skipped"], json!([]));
        std::fs::write(&tasks, text).expect("restored");

        // A new attempt the branch writes, untracked, is a change too.
        scratch.write(
            "htmlspec/changes/settled/evaluations/archive/2.json",
            "not yet\n",
        );
        let (_, payload) = checked(&scratch, &project, None, Some("main"));
        assert_eq!(
            names(&payload),
            vec![String::from("settled")],
            "{payload:#}"
        );
    }

    /// Review of PR #117: `--check` resolved the trusted base, and read and validated its
    /// commitments, again for each change it checked. They are read once a command.
    #[test]
    fn check_reads_the_commitments_in_force_once_however_many_changes_it_checks() {
        let (scratch, project) = repository("check-once", &[("security", security())]);
        scratch.git(&["checkout", "-q", "-b", "work"]);
        for name in ["one", "two", "three"] {
            evaluated(&scratch, &project, name, does_not_apply);
        }
        let counter = Scratch::new("check-once-git");
        let (git, log) = crate::git::tests::counting(&counter);
        let reader = Reader::new(Ok(git), &project, scratch.path());
        let mut streams = Streams::new(Form::Structured, Vec::new(), Vec::new());
        let outcome = check(&reader, None, Some("main"), None, &mut streams);
        let (out, _) = streams.into_parts();
        let payload: Value = serde_json::from_slice(&out).expect("a payload");
        assert_eq!(outcome, Outcome::Success, "{payload:#}");
        assert_eq!(names(&payload).len(), 3, "{payload:#}");
        let resolutions = crate::git::tests::invocations(&log)
            .into_iter()
            .filter(|invocation| invocation.contains("main^{commit}"))
            .count();
        assert_eq!(resolutions, 1, "the base was resolved {resolutions} times");
    }

    /// A change archived on the branch is checked, and one the base already archived is history,
    /// left unchecked.
    #[test]
    fn what_is_archived_since_the_base_is_checked_and_the_bases_archive_is_not() {
        let (scratch, project) = repository("check-archived", &[("security", security())]);
        scratch.write(
            "htmlspec/changes/archive/2026-01-01-old/tasks.html",
            &tasks("Old"),
        );
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "an old change, archived"]);
        scratch.git(&["checkout", "-q", "-b", "work"]);
        evaluated(&scratch, &project, "new", does_not_apply);
        let from = project.change("new");
        let to = project.archive().join("2026-12-19-new");
        std::fs::rename(&from, &to).expect("archived on the branch");

        let (outcome, payload) = checked(&scratch, &project, None, Some("main"));
        assert_eq!(
            names(&payload),
            vec![String::from("2026-12-19-new")],
            "{payload:#}"
        );
        assert_eq!(payload["changes"][0]["archived"], true);
        assert_eq!(outcome, Outcome::Success, "{payload:#}");
    }
}
