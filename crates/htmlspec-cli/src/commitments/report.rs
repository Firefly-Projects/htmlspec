//! How an assessment reads: each finding and fault in words, and one stage's verdict and outcomes
//! as the lines `status`, `evaluate --check`, and archival print and the payload each writes.
//!
//! The change `hold-a-change-to-the-project-s-commitments`, its design's decision 15. The verdict is
//! printed first, then every finding, then one line per commitment with its outcome, and for a
//! commitment that applies, one line per check with its answer and account, so a person reads the
//! judgment rather than a count. Not applicable is printed as not applicable, with its reason, and
//! never as met. A commitment that applies is printed with its reason too, where the agent gave
//! one. Each check is named by its question beside its identifier, as workflow-reporting's "A
//! report names what its references point at" asks of a pointer.

use std::fmt;

use serde_json::{json, Value};

use super::{
    parse_attempt, Account, Answer, AnswerFault, Answered, Assessment, Attempt, Basis, Commitment,
    CommitmentName, Evaluation, Finding, FingerprintFault, Gap, Held, Inputs, Judgment, Outcome,
    Provenance, RecordFault, SealFault, Shortfall, Stage, Staleness, Unavailable, UnitProblem,
    Unverifiable, Verdict,
};
use crate::git::{GitFault, ObjectName};
use crate::prerequisites::StepState;
use crate::terminal::shown;

/// An object name as a report shows it.
fn short(object: &ObjectName) -> &str {
    object.short()
}

impl fmt::Display for FingerprintFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Git(fault) => write!(f, "{fault}"),
            Self::Unmerged(paths) => write!(
                f,
                "a tracked path is unmerged, so the index holds no one content for it: {}",
                paths
                    .as_slice()
                    .iter()
                    .map(|path| shown(path))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Unreadable { path, error } => {
                write!(f, "{} could not be read: {error}", shown(path))
            }
        }
    }
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(why) => f.write_str(why),
            Self::NotOfItsKind { document, declared } => write!(
                f,
                "its {document} declares {}",
                declared.as_deref().map_or_else(
                    || String::from("no kind"),
                    |kind| format!("the {} kind", shown(kind))
                )
            ),
            Self::Invalid(diagnostics) => {
                let first = diagnostics
                    .first()
                    .map(|diagnostic| format!(": {}: {}", diagnostic.rule, diagnostic.message))
                    .unwrap_or_default();
                write!(
                    f,
                    "a document of it does not validate, with {} error(s){first}",
                    diagnostics.len()
                )
            }
            Self::ExampleContent(kept) => write!(
                f,
                "it still carries a template's example content: {}",
                kept.join(", ")
            ),
            Self::NoVersion(why) => f.write_str(why),
            Self::NoChangelogHeading(version) => {
                write!(
                    f,
                    "its changelog has no heading for {version}, the version it declares"
                )
            }
            Self::NoCheck => f.write_str("it holds no check"),
            Self::CheckNamesNothing(check) => write!(
                f,
                "its check {} names nothing in `data-refs`",
                check.as_str()
            ),
            Self::CheckRecordsAnOutcome(check) => write!(
                f,
                "its check {} records an outcome other than `not-run`",
                check.as_str()
            ),
        }
    }
}

impl fmt::Display for AnswerFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AnsweredWhileUnjudged => {
                f.write_str("a check is answered while `applies` is null")
            }
            Self::AnsweredWhileNotApplying => {
                f.write_str("a check is answered while `applies` is false")
            }
            Self::NoReason => f.write_str("`applies` is false and `reason` gives none"),
            Self::ReasonWhileUnjudged => f.write_str("a `reason` is given while `applies` is null"),
            Self::YesWithoutUnits => f.write_str("a yes names nothing in `metBy`"),
            Self::UnitsWithoutYes => {
                f.write_str("`metBy` names units for an answer other than yes")
            }
            Self::NoAccount => f.write_str("an answer gives no `account`"),
            Self::AccountWithoutAnswer => f.write_str("an `account` is given with no `answer`"),
            Self::Unknown(given) => write!(
                f,
                "`{}` is not an answer: give `yes`, `no`, or `not-applicable`",
                shown(given)
            ),
            Self::Account(super::AccountFault::Empty) => f.write_str("the text is empty"),
            Self::Account(super::AccountFault::Hidden(hidden)) => write!(
                f,
                "the text holds {}, which a terminal would not show as itself",
                hidden.escape_unicode()
            ),
        }
    }
}

impl fmt::Display for SealFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("no seal records it"),
            Self::Extra => f.write_str("a seal records it, and it is not an earlier attempt"),
            Self::Mismatch { recorded, found } => write!(
                f,
                "its bytes are {}, and the seal records {}; restore it from Git",
                found.as_str(),
                recorded.as_str()
            ),
        }
    }
}

impl fmt::Display for RecordFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnObject { attempt, error } => {
                write!(
                    f,
                    "attempt {} is not one JSON object: {error}",
                    attempt.get()
                )
            }
            Self::Format { attempt, found } => write!(
                f,
                "attempt {} names the format {}, and this program reads {}",
                attempt.get(),
                found
                    .as_deref()
                    .map_or_else(|| String::from("nothing"), shown),
                super::ATTEMPT_FORMAT
            ),
            Self::UnknownField { attempt, field } => write!(
                f,
                "attempt {} holds `{}`, a field the format does not have",
                attempt.get(),
                shown(field)
            ),
            Self::MissingField { attempt, field } => {
                write!(f, "attempt {} lacks `{}`", attempt.get(), shown(field))
            }
            Self::Shape {
                attempt,
                field,
                expected,
            } => write!(
                f,
                "attempt {}'s `{}` is not {expected}",
                attempt.get(),
                shown(field)
            ),
            Self::NotItsPlace {
                attempt,
                field,
                found,
            } => write!(
                f,
                "attempt {}'s `{field}` says {}, which is not the file's place",
                attempt.get(),
                shown(found)
            ),
            Self::SinceOnTheFirst => f.write_str(
                "attempt 1 says what changed since an attempt before it, and there is none",
            ),
            Self::Duplicate {
                attempt,
                field,
                value,
            } => write!(
                f,
                "attempt {} gives {} twice, at `{}`",
                attempt.get(),
                shown(value),
                shown(field)
            ),
            Self::Answer {
                attempt,
                field,
                problem,
            } => write!(
                f,
                "attempt {}'s `{}`: {problem}",
                attempt.get(),
                shown(field)
            ),
            Self::Gap { missing } => write!(f, "attempt {} is missing", missing.get()),
            Self::Repeated { attempt } => write!(f, "attempt {} is given twice", attempt.get()),
            Self::Seal {
                attempt,
                sealed,
                problem,
            } => write!(
                f,
                "attempt {}'s seal of attempt {}: {problem}",
                attempt.get(),
                sealed.get()
            ),
            Self::Stray { name } => write!(
                f,
                "{} is in the stage's directory and is no attempt, which is named `<n>.json`",
                shown(name)
            ),
            Self::Unreadable { name, error } => {
                write!(f, "{} could not be read: {error}", shown(name))
            }
        }
    }
}

impl fmt::Display for Unverifiable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Base(fault) => write!(f, "the trusted base could not be read: {fault}"),
            Self::AttemptRevision(fault) => write!(
                f,
                "the commitments at the attempt's revision could not be read: {fault}"
            ),
            Self::Ancestry(fault) => write!(
                f,
                "whether the attempt's revision is the trusted base or its ancestor could not be \
                 read: {fault}"
            ),
            Self::ProvenanceUnread => f.write_str("the attempt's provenance was not read"),
            Self::Implementation(fault) => {
                write!(f, "the implementation could not be fingerprinted: {fault}")
            }
            Self::ImplementationUnread => f.write_str(
                "the implementation was not fingerprinted, so the attempt could not be compared \
                 with it",
            ),
        }
    }
}

impl fmt::Display for Provenance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnAncestor { pinned, base } => write!(
                f,
                "the attempt was asked at {} ({}), which is neither {} ({}) nor its ancestor; \
                 evaluate again against the base as it is",
                short(&pinned.revision),
                shown(&pinned.named),
                shown(&base.named),
                short(base.revision.object())
            ),
            Self::CopyDiffers { commitment } => write!(
                f,
                "the attempt's copy of {} differs from what Git holds at its revision",
                commitment.as_str()
            ),
            Self::NotAtItsRevision { commitment } => write!(
                f,
                "the attempt holds {}, which its revision does not",
                commitment.as_str()
            ),
            Self::OmittedAtItsRevision { commitment } => write!(
                f,
                "the attempt's revision holds {}, which the attempt does not",
                commitment.as_str()
            ),
            Self::UnavailableAtItsRevision { commitment } => write!(
                f,
                "{} cannot be evaluated against at the attempt's revision",
                commitment.as_str()
            ),
        }
    }
}

impl fmt::Display for Staleness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gained { commitment } => write!(
                f,
                "the trusted base holds {}, which the attempt was not asked",
                commitment.as_str()
            ),
            Self::Withdrawn { commitment } => write!(
                f,
                "the attempt holds {}, which the trusted base no longer does: withdrawn at the base",
                commitment.as_str()
            ),
            Self::Changed {
                commitment,
                was,
                now,
            } if was == now => write!(
                f,
                "the trusted base's {} {now} differs from the release the attempt was asked",
                commitment.as_str()
            ),
            Self::Changed {
                commitment,
                was,
                now,
            } => write!(
                f,
                "the trusted base holds {} {now}, and the attempt was asked {was}",
                commitment.as_str()
            ),
            Self::Document { document, was, now } => write!(
                f,
                "{} {} since the attempt",
                document.file_name(),
                match (was, now) {
                    (None, _) => "was added",
                    (_, None) => "was removed",
                    _ => "has changed",
                }
            ),
            Self::Implementation { was, now } => write!(
                f,
                "the implementation has changed since the attempt: the fingerprint of what Git \
                 tracks or would add outside the project's changes and accepted specifications, {} \
                 paths now and {} then, differs",
                now.paths, was.paths
            ),
        }
    }
}

impl fmt::Display for Gap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unjudged { commitment } => write!(
                f,
                "{} is not judged: say whether it applies",
                commitment.as_str()
            ),
            Self::Unanswered { commitment, check } => write!(
                f,
                "{}'s check {} is unanswered",
                commitment.as_str(),
                check.as_str()
            ),
            Self::EveryCheckNotApplicable { commitment } => write!(
                f,
                "{} applies and every check is answered not applicable, which is not met",
                commitment.as_str()
            ),
            Self::SinceUnwritten { attempt } => write!(
                f,
                "attempt {} does not say in `since` what changed since the attempt before it",
                attempt.get()
            ),
        }
    }
}

impl fmt::Display for UnitProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absent => f.write_str("the change's documents do not hold"),
            Self::Removed => f.write_str("the change's specification marks removed"),
            Self::Dropped => f.write_str("is a dropped task"),
            Self::NotDone(state) => write!(f, "is a task still {}", state_word(*state)),
        }
    }
}

/// A task's state as its document spells it.
fn state_word(state: StepState) -> &'static str {
    match state {
        StepState::Todo => "todo",
        StepState::InProgress => "in-progress",
        StepState::Done => "done",
        StepState::Dropped => "dropped",
        StepState::Undeclared => "in no state",
    }
}

impl fmt::Display for Shortfall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::No {
                commitment,
                check,
                missing,
            } => write!(
                f,
                "{}'s check {} is answered no: {}",
                commitment.as_str(),
                check.as_str(),
                missing.as_str()
            ),
            Self::Names {
                commitment,
                check,
                unit,
                problem,
            } => write!(
                f,
                "{}'s check {} is answered yes naming {}, which {problem}",
                commitment.as_str(),
                check.as_str(),
                unit.as_str()
            ),
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(name, cause) => write!(f, "{}: {cause}", name.as_str()),
            Self::Malformed(fault) => write!(f, "{fault}"),
            Self::Untrusted(provenance) => write!(f, "{provenance}"),
            Self::Stale(staleness) => write!(f, "{staleness}"),
            Self::Incomplete(gap) => write!(f, "{gap}"),
            Self::Unmet(shortfall) => write!(f, "{shortfall}"),
        }
    }
}

impl Finding {
    /// The rule this finding is of, as a payload spells it.
    fn rule(&self) -> &'static str {
        match self {
            Self::Unavailable(..) => "unavailable",
            Self::Malformed(_) => "malformed",
            Self::Untrusted(_) => "untrusted",
            Self::Stale(_) => "stale",
            Self::Incomplete(_) => "incomplete",
            Self::Unmet(_) => "unmet",
        }
    }
}

impl Verdict {
    /// The verdict as a payload spells it.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Unverifiable(_) => "unverifiable",
            Self::NoneRequired(_) => "none-required",
            Self::Unavailable(_) => "unavailable",
            Self::NotEvaluated => "not-evaluated",
            Self::Malformed(_) => "malformed",
            Self::Untrusted(_) => "untrusted",
            Self::Stale(_) => "stale",
            Self::Incomplete(_) => "incomplete",
            Self::Unmet(_) => "unmet",
            Self::Eligible { .. } => "eligible",
        }
    }

    /// Every finding of the rule that decided the verdict, each with that rule's word.
    fn findings(&self) -> Vec<(&'static str, String)> {
        fn each<T: fmt::Display>(rule: &'static str, items: &[T]) -> Vec<(&'static str, String)> {
            items.iter().map(|item| (rule, item.to_string())).collect()
        }
        match self {
            Self::Unverifiable(causes) => each("unverifiable", causes.as_slice()),
            Self::Unavailable(causes) => causes
                .as_slice()
                .iter()
                .map(|(name, cause)| ("unavailable", format!("{}: {cause}", name.as_str())))
                .collect(),
            Self::Malformed(faults) => each("malformed", faults.as_slice()),
            Self::Untrusted(found) => each("untrusted", found.as_slice()),
            Self::Stale(found) => each("stale", found.as_slice()),
            Self::Incomplete(gaps) => each("incomplete", gaps.as_slice()),
            Self::Unmet(shortfalls) => each("unmet", shortfalls.as_slice()),
            Self::NoneRequired(_) | Self::NotEvaluated | Self::Eligible { .. } => Vec::new(),
        }
    }
}

impl Outcome {
    /// The outcome as a payload spells it.
    fn word(&self) -> &'static str {
        match self {
            Self::NotEvaluated => "not-evaluated",
            Self::NotApplicable(_) => "not-applicable",
            Self::Incomplete(_) => "incomplete",
            Self::Unmet(_) => "unmet",
            Self::Met => "met",
            Self::Stale { .. } => "stale",
        }
    }
}

impl Answered {
    /// What the answers give, as a payload spells it.
    fn word(&self) -> &'static str {
        match self {
            Self::NotApplicable(_) => "not-applicable",
            Self::Incomplete(_) => "incomplete",
            Self::Unmet(_) => "unmet",
            Self::Met => "met",
        }
    }
}

/// A payload's word as a person reads it: `not-applicable` as "not applicable".
fn spoken(word: &str) -> String {
    word.replace('-', " ")
}

/// Where the commitments were read from, or why they could not be, for one command that named
/// `named`, or none.
pub struct BasisReport<'a> {
    /// The revision as named, or `origin/HEAD` where none was.
    pub named: &'a str,
    /// Whether `--trusted` named it.
    pub was_named: bool,
    /// The basis, or why no trusted base could be read.
    pub basis: &'a Result<Basis, GitFault>,
    /// The commitments the base holds.
    pub held: &'a Held,
    /// The commitments whose working-tree copy differs from the base's.
    pub differs: &'a [CommitmentName],
}

impl BasisReport<'_> {
    /// The basis as a payload states it.
    pub fn basis_json(&self) -> Value {
        match self.basis {
            Ok(Basis::Trusted(base)) => json!({
                "kind": "trusted",
                "named": base.named,
                "revision": base.revision.object().as_str(),
                "why": Value::Null,
            }),
            Ok(Basis::NoneAnywhere { why }) => json!({
                "kind": "none-anywhere",
                "named": Value::Null,
                "revision": Value::Null,
                "why": format!(
                    "no trusted revision was read: {why}; and the working tree holds no commitment"
                ),
            }),
            Err(fault) => json!({
                "kind": "unreadable",
                "named": self.named,
                "revision": Value::Null,
                "why": fault.to_string(),
            }),
        }
    }

    /// Each commitment the base holds, and each whose working-tree copy differs.
    pub fn held_json(&self) -> Value {
        let mut names: Vec<&CommitmentName> = self.held.0.keys().collect();
        for name in self.differs {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names.sort();
        Value::Array(
            names
                .into_iter()
                .map(|name| {
                    let held = self.held.get(name);
                    json!({
                        "name": name.as_str(),
                        "held": held.is_some(),
                        "version": held.and_then(|held| held.as_ref().ok()).map(|commitment| commitment.version.to_string()),
                        "available": held.is_some_and(Result::is_ok),
                        "unavailable": held.and_then(|held| held.as_ref().err()).map(ToString::to_string),
                        "differsInWorkingTree": self.differs.contains(name),
                    })
                })
                .collect(),
        )
    }

    /// The lines a person reads: where the commitments came from, and each that differs or cannot
    /// be evaluated against.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        match self.basis {
            Ok(Basis::Trusted(base)) => {
                lines.push(format!(
                    "commitments: {} held at {} ({}), read from Git and never from the working tree",
                    self.held.0.len(),
                    shown(&base.named),
                    short(base.revision.object())
                ));
                for (name, held) in &self.held.0 {
                    if let Err(cause) = held {
                        lines.push(format!("  {}: unavailable: {cause}", name.as_str()));
                    }
                }
                lines.extend(self.differs_lines(base));
            }
            Ok(Basis::NoneAnywhere { why }) => lines.push(format!(
                "commitments: none required: no trusted revision was read ({why}), and the working \
                 tree holds no commitment"
            )),
            Err(fault) => lines.push(format!(
                "commitments: the trusted base {} could not be read: {fault}{}",
                shown(self.named),
                if self.was_named {
                    ""
                } else {
                    ". Name the branch this change merges into with --trusted"
                }
            )),
        }
        lines
    }

    /// Each commitment whose working-tree copy differs from `base`'s, one line each.
    fn differs_lines(&self, base: &super::TrustedBase) -> Vec<String> {
        self.differs
            .iter()
            .map(|name| {
                format!(
                    "  {}: the working tree's copy differs from {}'s, which is the one in force",
                    name.as_str(),
                    shown(&base.named)
                )
            })
            .collect()
    }

    /// The one line that says no stage needs a commitment, for the reason `basis` gives, and each
    /// working-tree copy that differs from the base's, which is still worth an author's notice.
    fn none_required_lines(&self, basis: &Basis) -> Vec<String> {
        let mut lines = vec![format!("commitments: {}", none_required(basis))];
        if let Basis::Trusted(base) = basis {
            lines.extend(self.differs_lines(base));
        }
        lines
    }
}

/// Why no commitment is required, as a person reads it: the trusted base holds none, or no trusted
/// revision was read and the working tree holds none.
fn none_required(basis: &Basis) -> String {
    match basis {
        Basis::Trusted(base) => format!(
            "none required: {} ({}) holds no commitment",
            shown(&base.named),
            short(base.revision.object())
        ),
        Basis::NoneAnywhere { why } => format!(
            "none required: no trusted revision was read ({why}), and the working tree holds no \
             commitment"
        ),
    }
}

/// The lines a person reads for `stages`, after where the commitments came from.
///
/// **Where every stage is none required for one reason, that reason is said once, on one line.**
/// A project that never adopts commitments reads it on every `status` and every archival, and the
/// basis and each stage repeating one reason is three lines saying one thing. Otherwise the basis,
/// then each stage's verdict, findings, and outcomes, apart, as decision 15 asks. The payload
/// keeps both stages and their verdicts whichever the lines are.
fn report_lines(basis: &BasisReport<'_>, stages: &[StageReport<'_>]) -> Vec<String> {
    let mut reasons = stages.iter().map(|stage| match &stage.assessment.verdict {
        Verdict::NoneRequired(reason) => Some(reason),
        _ => None,
    });
    let one_reason = match reasons.next() {
        Some(Some(first)) if reasons.all(|reason| reason == Some(first)) => Some(first),
        _ => None,
    };
    if let Some(reason) = one_reason {
        return basis.none_required_lines(reason);
    }
    let mut lines = basis.lines();
    for stage in stages {
        lines.extend(stage.lines());
    }
    lines
}

/// One stage's assessment, as a report and a payload state it.
pub struct StageReport<'a> {
    /// The stage.
    pub stage: Stage,
    /// What the assessment read.
    pub inputs: &'a Inputs,
    /// The assessment.
    pub assessment: &'a Assessment,
}

impl StageReport<'_> {
    /// The current attempt, where it parses, for its answers.
    fn current(&self) -> Option<Attempt> {
        let Ok(Some(history)) = &self.inputs.history else {
            return None;
        };
        let (number, bytes) = &history.current;
        parse_attempt(self.stage, *number, bytes).ok()
    }

    /// The current attempt's number and how many attempts the stage holds, where its files are a
    /// history.
    fn attempts(&self) -> (Option<u32>, Option<usize>) {
        match &self.inputs.history {
            Ok(None) => (None, Some(0)),
            Ok(Some(history)) => (
                Some(history.current.0.get()),
                Some(history.earlier.len() + 1),
            ),
            Err(_) => (None, None),
        }
    }

    /// The commitment the base holds under `name`, where it is available.
    fn held(&self, name: &CommitmentName) -> Option<&Commitment> {
        self.inputs
            .held
            .get(name)
            .and_then(|held| held.as_ref().ok())
    }

    /// The stage as a payload states it.
    pub fn json(&self) -> Value {
        let verdict = &self.assessment.verdict;
        let (attempt, attempts) = self.attempts();
        let (met, not_applicable) = match verdict {
            Verdict::Eligible {
                met,
                not_applicable,
            } => (json!(met), json!(not_applicable)),
            _ => (Value::Null, Value::Null),
        };
        let mut findings: Vec<Value> = verdict
            .findings()
            .into_iter()
            .map(|(rule, text)| json!({ "rule": rule, "text": text, "later": false }))
            .collect();
        findings.extend(self.assessment.later.iter().map(
            |finding| json!({ "rule": finding.rule(), "text": finding.to_string(), "later": true }),
        ));
        let current = self.current();
        let outcomes: Vec<Value> = self
            .assessment
            .outcomes
            .iter()
            .map(|(name, outcome)| {
                let evaluation = current.as_ref().and_then(|attempt| evaluation_of(attempt, name));
                json!({
                    "name": name.as_str(),
                    "version": self.held(name).map(|commitment| commitment.version.to_string()),
                    "outcome": outcome.as_ref().map(Outcome::word),
                    "was": match outcome {
                        Some(Outcome::Stale { was, .. }) => Some(was.word()),
                        _ => None,
                    },
                    "reason": match outcome {
                        Some(Outcome::NotApplicable(reason)) => Some(reason.as_str()),
                        Some(Outcome::Stale { was: Answered::NotApplicable(reason), .. }) => Some(reason.as_str()),
                        Some(_) => evaluation.and_then(applies_reason).map(Account::as_str),
                        None => None,
                    },
                    "checks": evaluation.map_or_else(Vec::new, checks_json),
                })
            })
            .collect();
        json!({
            "verdict": verdict.word(),
            "permits": verdict.permits(),
            "met": met,
            "notApplicable": not_applicable,
            "attempt": attempt,
            "attempts": attempts,
            "findings": findings,
            "outcomes": outcomes,
        })
    }

    /// The stage as a person reads it: the verdict first, every finding, then each commitment's
    /// outcome and, for one that applies, each check's answer and account.
    pub fn lines(&self) -> Vec<String> {
        let verdict = &self.assessment.verdict;
        let (attempt, attempts) = self.attempts();
        let of = match (attempt, attempts) {
            (Some(attempt), Some(attempts)) => format!(" (attempt {attempt} of {attempts})"),
            _ => String::new(),
        };
        let headline = match verdict {
            Verdict::NoneRequired(basis) => none_required(basis),
            Verdict::NotEvaluated => String::from("not evaluated: the stage has no attempt"),
            Verdict::Eligible {
                met,
                not_applicable,
            } => format!("eligible: {met} met, {not_applicable} not applicable{of}"),
            other => format!("{}{of}", spoken(other.word())),
        };
        let mut lines = vec![format!("{} evaluation: {headline}", self.stage.name())];
        for (rule, text) in verdict.findings() {
            lines.push(format!("  {}: {text}", spoken(rule)));
        }
        for finding in &self.assessment.later {
            lines.push(format!("  also {}: {finding}", spoken(finding.rule())));
        }
        let current = self.current();
        for (name, outcome) in &self.assessment.outcomes {
            let called = match self.held(name) {
                Some(commitment) => format!("{} {}", name.as_str(), commitment.version),
                None => name.as_str().to_owned(),
            };
            let Some(outcome) = outcome else {
                lines.push(format!(
                    "  {called}: no outcome while the verdict is {}",
                    spoken(verdict.word())
                ));
                continue;
            };
            lines.push(format!("  {called}: {}", outcome_text(outcome)));
            if let Some(evaluation) = current
                .as_ref()
                .and_then(|attempt| evaluation_of(attempt, name))
            {
                lines.extend(check_lines(evaluation));
            }
        }
        lines
    }
}

/// An outcome as a person reads it.
fn outcome_text(outcome: &Outcome) -> String {
    match outcome {
        Outcome::NotApplicable(reason) => format!("not applicable: {}", reason.as_str()),
        Outcome::Stale {
            was: Answered::NotApplicable(reason),
            ..
        } => format!("stale (was not applicable: {})", reason.as_str()),
        Outcome::Stale { was, .. } => format!("stale (was {})", spoken(was.word())),
        other => spoken(other.word()),
    }
}

/// The current attempt's evaluation of `name`.
fn evaluation_of<'a>(attempt: &'a Attempt, name: &CommitmentName) -> Option<&'a Evaluation> {
    attempt
        .commitments
        .iter()
        .find(|evaluation| &evaluation.name == name)
}

/// Why a commitment the current attempt judges to apply applies, where the agent said.
fn applies_reason(evaluation: &Evaluation) -> Option<&Account> {
    match &evaluation.judgment {
        Judgment::Applies { reason, .. } => reason.as_ref(),
        Judgment::Unjudged | Judgment::DoesNotApply { .. } => None,
    }
}

/// Each check of a commitment that applies, one line each: the answer, the question with the
/// check's identifier, and the account. Where the agent said why the commitment applies, that comes
/// first, on its own line.
fn check_lines(evaluation: &Evaluation) -> Vec<String> {
    let Judgment::Applies { answers, .. } = &evaluation.judgment else {
        return Vec::new();
    };
    let checks = evaluation
        .checks
        .iter()
        .zip(answers)
        .map(|(check, answer)| {
            let (word, account) = match answer {
                Answer::Unanswered => ("unanswered", String::new()),
                Answer::Yes { account, met_by } => (
                    "yes",
                    format!(
                        ": {} Met by {}.",
                        account.as_str(),
                        met_by
                            .as_slice()
                            .iter()
                            .map(|unit| unit.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ),
                Answer::No { missing } => ("no", format!(": {}", missing.as_str())),
                Answer::NotApplicable { reason } => {
                    ("not applicable", format!(": {}", reason.as_str()))
                }
            };
            format!(
                "    {word:<14} {} ({}){account}",
                shown(&check.question),
                check.id.as_str()
            )
        });
    applies_reason(evaluation)
        .map(|reason| format!("    applies: {}", reason.as_str()))
        .into_iter()
        .chain(checks)
        .collect()
}

/// Each copied check with its answer, as a payload states it.
fn checks_json(evaluation: &Evaluation) -> Vec<Value> {
    let answers: Vec<Option<&Answer>> = match &evaluation.judgment {
        Judgment::Applies { answers, .. } => answers.iter().map(Some).collect(),
        Judgment::Unjudged | Judgment::DoesNotApply { .. } => {
            evaluation.checks.iter().map(|_| None).collect()
        }
    };
    evaluation
        .checks
        .iter()
        .zip(answers)
        .map(|(check, answer)| {
            let (given, account, met_by): (Option<&str>, Option<&str>, Vec<&str>) = match answer {
                None | Some(Answer::Unanswered) => (None, None, Vec::new()),
                Some(Answer::Yes { account, met_by }) => (
                    Some("yes"),
                    Some(account.as_str()),
                    met_by.as_slice().iter().map(|unit| unit.as_str()).collect(),
                ),
                Some(Answer::No { missing }) => (Some("no"), Some(missing.as_str()), Vec::new()),
                Some(Answer::NotApplicable { reason }) => {
                    (Some("not-applicable"), Some(reason.as_str()), Vec::new())
                }
            };
            json!({
                "id": check.id.as_str(),
                "question": check.question,
                "answer": given,
                "account": account,
                "metBy": met_by,
            })
        })
        .collect()
}

impl fmt::Display for super::read::ChangeFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable { document, error } => write!(
                f,
                "the change's {} could not be read as an evaluation compares it: {error}",
                document.file_name()
            ),
        }
    }
}

/// What a change's commitments report says, for one command: the lines a person reads, and the
/// payload's `commitments`.
pub struct Reported {
    /// The lines, unindented.
    pub lines: Vec<String>,
    /// The payload's value.
    pub json: Value,
    /// Each stage's verdict, in the order the stages were assessed.
    pub verdicts: Vec<(Stage, Verdict)>,
}

/// Assesses `stages` of the change at `directory` against the trusted base `trusted` names, or
/// `origin/HEAD`, reading what every stage shares once.
pub fn assessed(
    reader: &super::read::Reader<'_>,
    directory: &std::path::Path,
    trusted: Option<&str>,
    stages: &[Stage],
) -> Result<Reported, super::read::ChangeFault> {
    let gathered = reader.gather(&reader.in_force(trusted), directory)?;
    let basis = BasisReport {
        named: trusted.unwrap_or(super::read::DEFAULT_BASE),
        was_named: trusted.is_some(),
        basis: &gathered.basis,
        held: &gathered.held,
        differs: &gathered.working_tree_differs,
    };
    let assessed: Vec<(Stage, Inputs, Assessment)> = stages
        .iter()
        .map(|stage| {
            let inputs = reader.inputs(&gathered, directory, *stage);
            let assessment = super::assess(*stage, &inputs);
            (*stage, inputs, assessment)
        })
        .collect();
    let reports: Vec<StageReport<'_>> = assessed
        .iter()
        .map(|(stage, inputs, assessment)| StageReport {
            stage: *stage,
            inputs,
            assessment,
        })
        .collect();
    let lines = report_lines(&basis, &reports);
    let mut json_stages = serde_json::Map::new();
    for report in &reports {
        json_stages.insert(report.stage.name().to_owned(), report.json());
    }
    let verdicts = assessed
        .iter()
        .map(|(stage, _, assessment)| (*stage, assessment.verdict.clone()))
        .collect();
    let json = json!({
        "basis": basis.basis_json(),
        "held": basis.held_json(),
        "stages": json_stages,
    });
    Ok(Reported {
        lines,
        json,
        verdicts,
    })
}

#[cfg(test)]
mod tests {
    //! How each verdict and each outcome reads, in a person's report and in a payload, on the
    //! model's constructed inputs and with no repository.

    use super::super::tests::{answer, applies, does_not_apply, edit, World};
    use super::*;
    use crate::commitments::{assess, ChangeDocument, Inputs};

    fn name(text: &str) -> CommitmentName {
        CommitmentName::parse(text).expect("a name")
    }

    /// One stage of `inputs`, as lines and as a payload.
    fn rendered(stage: Stage, inputs: &Inputs) -> (Vec<String>, Value) {
        let assessment = assess(stage, inputs);
        let report = StageReport {
            stage,
            inputs,
            assessment: &assessment,
        };
        (report.lines(), report.json())
    }

    /// Security applies, its first check yes and its second `second`; telemetry does not apply.
    fn security_and(skeleton: &str, second: &str) -> Vec<u8> {
        edit(skeleton, |attempt| {
            applies(attempt, 0);
            answer(
                attempt,
                0,
                0,
                "yes",
                "The design names administrators.",
                &["task-1-2"],
            );
            match second {
                "yes" => answer(attempt, 0, 1, "yes", "Task 1.2 tests it.", &["task-1-2"]),
                _ => answer(attempt, 0, 1, "no", "No task tests a refusal.", &[]),
            }
            does_not_apply(attempt, 1, "No operation was added.");
        })
    }

    /// The outcome `name` holds in a payload.
    fn outcome_of<'v>(json: &'v Value, commitment: &str) -> &'v Value {
        json["outcomes"]
            .as_array()
            .and_then(|outcomes| {
                outcomes
                    .iter()
                    .find(|outcome| outcome["name"] == commitment)
            })
            .unwrap_or_else(|| panic!("no outcome for {commitment}: {json:#}"))
    }

    #[test]
    fn every_verdict_reads_in_both_forms() {
        let world = World::new(Stage::Apply);
        let skeleton = world.skeleton(1, &[]);
        let attempt = || vec![skeleton.clone().into_bytes()];
        let mut cases: Vec<(&str, &str, Inputs)> = Vec::new();

        let mut inputs = world.inputs(&[]);
        inputs.basis = Err(GitFault::NoGit);
        inputs.held = Held::default();
        cases.push(("unverifiable", "unverifiable", inputs));
        let mut inputs = world.inputs(&[]);
        inputs.held = Held::default();
        cases.push(("none-required", "none required: origin/HEAD", inputs));
        let mut inputs = world.inputs(&[]);
        inputs.basis = Ok(Basis::NoneAnywhere {
            why: GitFault::NoGit,
        });
        inputs.held = Held::default();
        cases.push(("none-required", "no trusted revision was read", inputs));
        let mut inputs = world.inputs(&[]);
        inputs.held = Held::new(vec![Err((name("security"), Unavailable::NoCheck))]);
        cases.push(("unavailable", "unavailable", inputs));
        cases.push(("not-evaluated", "not evaluated", world.inputs(&[])));
        cases.push((
            "malformed",
            "malformed",
            world.inputs(&[b"not JSON".to_vec()]),
        ));
        let mut inputs = world.inputs(&attempt());
        inputs.ancestry = Some(Ok(false));
        cases.push(("untrusted", "untrusted (attempt 1 of 1)", inputs));
        let mut inputs = world.inputs(&attempt());
        inputs.documents.0.remove(&ChangeDocument::Design);
        cases.push(("stale", "stale (attempt 1 of 1)", inputs));
        cases.push((
            "incomplete",
            "incomplete (attempt 1 of 1)",
            world.inputs(&attempt()),
        ));
        cases.push((
            "unmet",
            "unmet (attempt 1 of 1)",
            world.inputs(&[security_and(&skeleton, "no")]),
        ));
        cases.push((
            "eligible",
            "eligible: 1 met, 1 not applicable (attempt 1 of 1)",
            world.inputs(&[security_and(&skeleton, "yes")]),
        ));

        for (word, headline, inputs) in cases {
            let (lines, json) = rendered(Stage::Apply, &inputs);
            assert_eq!(json["verdict"], word, "{lines:?}");
            assert_eq!(
                json["permits"],
                matches!(word, "eligible" | "none-required"),
                "{word}"
            );
            assert_eq!(
                lines[0],
                format!(
                    "apply evaluation: {}",
                    lines[0].trim_start_matches("apply evaluation: ")
                ),
            );
            assert!(lines[0].contains(headline), "{word}: {lines:?}");
            if !matches!(word, "eligible" | "none-required" | "not-evaluated") {
                assert!(
                    json["findings"]
                        .as_array()
                        .is_some_and(|found| !found.is_empty()),
                    "{word} names no finding: {json:#}"
                );
                let spoken = format!("{}:", word.replace('-', " "));
                assert!(
                    lines
                        .iter()
                        .any(|line| line.trim_start().starts_with(&spoken)),
                    "{word} prints no finding: {lines:?}"
                );
            }
        }
    }

    #[test]
    fn every_outcome_reads_in_both_forms() {
        let world = World::new(Stage::Apply);
        let skeleton = world.skeleton(1, &[]);

        let (lines, json) = rendered(Stage::Apply, &world.inputs(&[]));
        assert_eq!(outcome_of(&json, "security")["outcome"], "not-evaluated");
        assert!(
            lines.contains(&String::from("  security 0.1.0: not evaluated")),
            "{lines:?}"
        );

        let (lines, json) = rendered(
            Stage::Apply,
            &world.inputs(&[skeleton.clone().into_bytes()]),
        );
        assert_eq!(outcome_of(&json, "security")["outcome"], "incomplete");
        assert!(
            lines.contains(&String::from("  security 0.1.0: incomplete")),
            "{lines:?}"
        );

        let (lines, json) = rendered(
            Stage::Apply,
            &world.inputs(&[security_and(&skeleton, "no")]),
        );
        let security = outcome_of(&json, "security");
        assert_eq!(security["outcome"], "unmet");
        assert_eq!(security["checks"][1]["answer"], "no");
        assert_eq!(security["checks"][1]["account"], "No task tests a refusal.");
        assert!(
            lines.contains(&String::from("  security 0.1.0: unmet")),
            "{lines:?}"
        );
        assert!(
            lines.iter().any(|line| line.contains("no ")
                && line.contains("Are unauthorized requests covered by tests?")
                && line.contains("check-refusals-are-tested")
                && line.ends_with("No task tests a refusal.")),
            "{lines:?}"
        );

        let (lines, json) = rendered(
            Stage::Apply,
            &world.inputs(&[security_and(&skeleton, "yes")]),
        );
        assert_eq!(outcome_of(&json, "security")["outcome"], "met");
        assert_eq!(
            outcome_of(&json, "security")["checks"][0]["metBy"],
            json!(["task-1-2"])
        );
        let telemetry = outcome_of(&json, "telemetry");
        assert_eq!(telemetry["outcome"], "not-applicable");
        assert_eq!(telemetry["reason"], "No operation was added.");
        assert_eq!(telemetry["checks"][0]["answer"], Value::Null);
        assert!(
            lines.contains(&String::from("  security 0.1.0: met")),
            "{lines:?}"
        );
        assert!(
            lines.contains(&String::from(
                "  telemetry 0.1.0: not applicable: No operation was added."
            )),
            "{lines:?}"
        );
        assert!(
            !lines
                .iter()
                .any(|line| line.starts_with("  telemetry") && line.contains(": met")),
            "not applicable was shown as met: {lines:?}"
        );

        let mut inputs = world.inputs(&[security_and(&skeleton, "yes")]);
        inputs.documents.0.remove(&ChangeDocument::Design);
        let (lines, json) = rendered(Stage::Apply, &inputs);
        assert_eq!(outcome_of(&json, "security")["outcome"], "stale");
        assert_eq!(outcome_of(&json, "security")["was"], "met");
        assert_eq!(outcome_of(&json, "telemetry")["was"], "not-applicable");
        assert!(
            lines.contains(&String::from("  security 0.1.0: stale (was met)")),
            "{lines:?}"
        );

        // Where the verdict leaves no outcome derived, each commitment is listed beside it.
        let mut inputs = world.inputs(&[security_and(&skeleton, "yes")]);
        inputs.ancestry = Some(Ok(false));
        let (lines, json) = rendered(Stage::Apply, &inputs);
        assert_eq!(outcome_of(&json, "security")["outcome"], Value::Null);
        assert!(
            lines.contains(&String::from(
                "  security 0.1.0: no outcome while the verdict is untrusted"
            )),
            "{lines:?}"
        );
    }

    /// The basis reads as where the commitments came from, and each working-tree difference is
    /// named beside it.
    #[test]
    fn the_basis_names_where_the_commitments_came_from() {
        let world = World::new(Stage::Apply);
        let inputs = world.inputs(&[]);
        let differs = [name("security")];
        let report = BasisReport {
            named: "origin/HEAD",
            was_named: false,
            basis: &inputs.basis,
            held: &inputs.held,
            differs: &differs,
        };
        let lines = report.lines();
        assert!(
            lines[0].starts_with("commitments: 2 held at origin/HEAD ("),
            "{lines:?}"
        );
        assert!(lines
            .iter()
            .any(|line| line.contains("security: the working tree's copy differs")));
        assert_eq!(report.basis_json()["kind"], "trusted");
        let held = report.held_json();
        assert_eq!(held[0]["name"], "security");
        assert_eq!(held[0]["differsInWorkingTree"], true);
        assert_eq!(held[1]["differsInWorkingTree"], false);

        let unread = Err(GitFault::NoGit);
        let empty = Held::default();
        let report = BasisReport {
            named: "origin/HEAD",
            was_named: false,
            basis: &unread,
            held: &empty,
            differs: &[],
        };
        assert!(
            report.lines()[0].contains("--trusted"),
            "{:?}",
            report.lines()
        );
        assert_eq!(report.basis_json()["kind"], "unreadable");
    }

    /// Both stages, and archival's one, as `assessed` combines them: the lines for `stages`, and
    /// each stage's payload.
    fn combined(
        inputs: &Inputs,
        differs: &[CommitmentName],
        stages: &[Stage],
    ) -> (Vec<String>, Vec<Value>) {
        let assessments: Vec<Assessment> =
            stages.iter().map(|stage| assess(*stage, inputs)).collect();
        let reports: Vec<StageReport<'_>> = stages
            .iter()
            .zip(&assessments)
            .map(|(stage, assessment)| StageReport {
                stage: *stage,
                inputs,
                assessment,
            })
            .collect();
        let basis = BasisReport {
            named: "origin/HEAD",
            was_named: false,
            basis: &inputs.basis,
            held: &inputs.held,
            differs,
        };
        (
            report_lines(&basis, &reports),
            reports.iter().map(StageReport::json).collect(),
        )
    }

    /// Found on review of group 6: a project that never adopts commitments read one reason three
    /// times on every `status`. Where every stage is none required for one reason, it is said once,
    /// on one line, in `status` and in archival alike, and the payload still holds every stage and
    /// its verdict. A working-tree copy that differs is still named beside it.
    #[test]
    fn none_required_for_one_reason_is_said_once() {
        let world = World::new(Stage::Apply);
        let trusted = format!(
            "commitments: none required: origin/HEAD ({}) holds no commitment",
            "a".repeat(12)
        );
        let nowhere = String::from(
            "commitments: none required: no trusted revision was read (no `git` is on the search \
             path), and the working tree holds no commitment",
        );
        for (basis, line) in [
            (Ok(Basis::Trusted(world.base.clone())), trusted.clone()),
            (
                Ok(Basis::NoneAnywhere {
                    why: GitFault::NoGit,
                }),
                nowhere,
            ),
        ] {
            let mut inputs = world.inputs(&[]);
            inputs.basis = basis;
            inputs.held = Held::default();
            for stages in [&[Stage::Apply, Stage::Archive][..], &[Stage::Archive][..]] {
                let (lines, json) = combined(&inputs, &[], stages);
                assert_eq!(lines, vec![line.clone()], "{stages:?}");
                assert_eq!(json.len(), stages.len());
                for stage in &json {
                    assert_eq!(stage["verdict"], "none-required", "{stage:#}");
                    assert_eq!(stage["permits"], true, "{stage:#}");
                }
            }
        }

        let mut inputs = world.inputs(&[]);
        inputs.held = Held::default();
        let (lines, _) = combined(
            &inputs,
            &[name("security")],
            &[Stage::Apply, Stage::Archive],
        );
        assert_eq!(
            lines,
            vec![
                trusted,
                String::from(
                    "  security: the working tree's copy differs from origin/HEAD's, which is the \
                     one in force"
                ),
            ]
        );
    }

    /// Where the base holds commitments, the basis, each stage's verdict, and each commitment's
    /// outcome are reported apart, as the review of the approval requires.
    #[test]
    fn held_commitments_keep_each_stage_and_outcome_apart() {
        let world = World::new(Stage::Apply);
        let (lines, json) = combined(&world.inputs(&[]), &[], &[Stage::Apply, Stage::Archive]);
        assert!(
            lines[0].starts_with("commitments: 2 held at origin/HEAD ("),
            "{lines:?}"
        );
        for stage in ["apply", "archive"] {
            let headline = format!("{stage} evaluation: not evaluated: the stage has no attempt");
            let at = lines
                .iter()
                .position(|line| *line == headline)
                .unwrap_or_else(|| panic!("no {stage} verdict: {lines:?}"));
            assert_eq!(
                lines[at + 1..at + 3],
                [
                    String::from("  security 0.1.0: not evaluated"),
                    String::from("  telemetry 0.1.0: not evaluated"),
                ],
                "{lines:?}"
            );
        }
        assert_eq!(json[0]["verdict"], "not-evaluated");
        assert_eq!(json[1]["verdict"], "not-evaluated");
    }
}
