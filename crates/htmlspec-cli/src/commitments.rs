//! Commitments: the standards a change must meet before apply and again before archive.
//!
//! The change `hold-a-change-to-the-project-s-commitments`. A commitment is a standard kept at
//! `htmlspec/commitments/<name>/`, while the project's obligations remain what its accepted
//! specifications state. A change is held to the commitments of a trusted base, a Git revision it
//! cannot have written, and each evaluation of it is a sequence of attempts,
//! `evaluations/<stage>/<n>.json`, that the program writes once as a skeleton and an agent answers.
//!
//! **This module is the pure model.** [`parse_attempt`], [`skeleton`], [`check_history`], and
//! [`assess`] read nothing and write nothing: Git, the commitments, the change's documents, and the
//! attempts are read at the boundary and handed in as values, so every transition of the design's
//! table is a constructed value in a test that needs no repository. [`assess`] derives each
//! commitment's outcome and, apart from them, the change's verdict, and neither is ever stored.
//!
//! **The boundary is [`read`]**, a module of its own: the reads of Git, of the commitments at a
//! revision, of a change's documents, and of a stage's attempts, composed into [`Inputs`]. The
//! implementation fingerprint, [`implementation`], is the one read kept here, beside the format it
//! computes.

pub mod read;
pub mod report;

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::git::{Git, GitFault, IndexEntry, ObjectName, Revision};
use crate::prerequisites::StepState;
use crate::project::ProjectRoot;
use crate::runbook_release::ContentDigest;
use crate::version::RunbookVersion;

/// The format string an attempt carries.
pub const ATTEMPT_FORMAT: &str = "htmlspec-evaluation/v1";

/// The format string an implementation fingerprint carries.
pub const TREE_FORMAT: &str = "htmlspec-tree/v1";

/// The stage of a change an evaluation is for.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Stage {
    /// Before the first task leaves `todo`: an evaluation of the plan.
    Apply,
    /// After the project's version is raised and before archival: an evaluation of what was built.
    Archive,
}

impl Stage {
    /// The stage's name, as a directory and an attempt spell it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Apply => "apply",
            Self::Archive => "archive",
        }
    }
}

/// A commitment's name: the name of its directory beneath `htmlspec/commitments/`.
///
/// A plain name, [`crate::project::ProjectRoot::is_a_name`]'s rule. A new commitment is held to
/// the stricter rule a new runbook is, where it is created.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct CommitmentName(String);

impl CommitmentName {
    /// Reads a commitment's name, refusing one that is not a plain name.
    pub fn parse(text: &str) -> Option<Self> {
        crate::project::ProjectRoot::is_a_name(text).then(|| Self(text.to_owned()))
    }

    /// The name as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A unit's identifier, as a document declares it in `id` and names it in `data-refs`.
///
/// Not empty, and holding no whitespace and no character a terminal would not show as itself,
/// because an identifier is one word of a space-separated list and a line of a report.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct UnitId(String);

impl UnitId {
    /// Reads an identifier, refusing one no document could declare.
    pub fn parse(text: &str) -> Option<Self> {
        let word = !text.is_empty() && !text.chars().any(char::is_whitespace);
        (word && crate::terminal::first_hidden(text).is_none()).then(|| Self(text.to_owned()))
    }

    /// The identifier as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A list holding at least one item.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NonEmpty<T>(Vec<T>);

impl<T> NonEmpty<T> {
    /// The list, where it holds an item.
    pub fn new(items: Vec<T>) -> Option<Self> {
        (!items.is_empty()).then_some(Self(items))
    }

    /// A list of one.
    pub fn one(item: T) -> Self {
        Self(vec![item])
    }

    /// The items, in order.
    pub fn as_slice(&self) -> &[T] {
        &self.0
    }

    /// The items, in order.
    pub fn into_vec(self) -> Vec<T> {
        self.0
    }

    /// These items, then `more`: still holding at least one, so the result needs no check.
    pub fn followed_by(mut self, more: Vec<T>) -> Self {
        self.0.extend(more);
        self
    }
}

/// An agent's account: why a commitment applies or does not, or what an answer rests on.
///
/// Trimmed, not empty, and holding no character [`crate::terminal::first_hidden`] finds, because
/// `status` prints it on one line beside the answer it explains, and a person reads the judgment
/// there rather than a count.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Account(String);

/// Why text could not be an account.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountFault {
    /// Nothing but whitespace.
    Empty,
    /// A character a terminal would not show as itself.
    Hidden(char),
}

impl Account {
    /// Reads an account.
    pub fn parse(text: &str) -> Result<Self, AccountFault> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(AccountFault::Empty);
        }
        match crate::terminal::first_hidden(trimmed) {
            Some(hidden) => Err(AccountFault::Hidden(hidden)),
            None => Ok(Self(trimmed.to_owned())),
        }
    }

    /// The account as written, trimmed.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An attempt's number: 1, 2, 3, ..., as its file name holds it.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AttemptNumber(NonZeroU32);

impl AttemptNumber {
    /// The first attempt of a stage.
    pub const FIRST: Self = Self(NonZeroU32::MIN);

    /// The number `n`, where it is one.
    pub fn new(n: u32) -> Option<Self> {
        NonZeroU32::new(n).map(Self)
    }

    /// The number.
    pub const fn get(self) -> u32 {
        self.0.get()
    }

    /// The attempt after this one, where there can be one.
    pub fn next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }

    /// The number a file name gives: `<n>.json`, in decimal with no leading zero.
    pub fn of_file_name(name: &str) -> Option<Self> {
        let digits = name.strip_suffix(".json")?;
        let decimal = !digits.is_empty()
            && digits.bytes().all(|byte| byte.is_ascii_digit())
            && !digits.starts_with('0');
        if !decimal {
            return None;
        }
        digits.parse().ok().and_then(Self::new)
    }

    /// The file this attempt is: `<n>.json`.
    pub fn file_name(self) -> String {
        format!("{}.json", self.get())
    }
}

/// The trusted base a gate is given now: a revision as named, and the commit it resolved to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrustedBase {
    /// The revision as named: what `--trusted` gave, or `origin/HEAD`.
    pub named: String,
    /// The commit it resolved to.
    pub revision: Revision,
}

/// Where the commitments in force were read from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Basis {
    /// The trusted base.
    Trusted(TrustedBase),
    /// Nowhere: no revision was named, none could be read, and the working tree holds no
    /// commitment, so none is needed. Never where a revision was named, and never where the working
    /// tree holds one.
    NoneAnywhere {
        /// Why no trusted revision was read.
        why: GitFault,
    },
}

/// The trusted base an attempt recorded: the revision as named, and the commit it resolved to then.
///
/// A recorded object name rather than a [`Revision`], because it is read from a file an agent edits;
/// the gate asks Git about it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PinnedBase {
    /// The revision as named when the attempt was written.
    pub named: String,
    /// The commit it resolved to then.
    pub revision: ObjectName,
}

/// One commitment, as a revision holds it and every document of it validates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Commitment {
    /// Its name.
    pub name: CommitmentName,
    /// Its release, from its `VERSION`.
    pub version: RunbookVersion,
    /// The canonical fingerprint of its `specification.html`.
    pub specification: ContentDigest,
    /// The canonical fingerprint of its `tasks.html`.
    pub tasks: ContentDigest,
    /// Its checks, in document order.
    pub checks: NonEmpty<Check>,
}

/// One yes/no question a commitment asks of a change: a verification unit of its specification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Check {
    /// The verification's identifier.
    pub id: UnitId,
    /// Its heading: the question.
    pub question: String,
    /// The requirements or scenarios it checks, from its `data-refs`.
    pub names: NonEmpty<UnitId>,
}

/// Why a commitment at the trusted base cannot be evaluated against. Each one is never met.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Unavailable {
    /// A file of it could not be read.
    Unreadable(String),
    /// A document of it declares another kind than its file's: `specification.html` a
    /// specification, `tasks.html` a tasks document.
    NotOfItsKind {
        /// The document's file name.
        document: &'static str,
        /// The kind it declares, where it declares one.
        declared: Option<String>,
    },
    /// A document of it does not validate as `new commitment` validates one before writing it.
    Invalid(Vec<htmlspec_validate::Diagnostic>),
    /// It still carries a template's example identifiers or placeholder summary.
    ExampleContent(Vec<String>),
    /// Its `VERSION` is missing or malformed.
    NoVersion(String),
    /// Its changelog has no heading for the version its `VERSION` declares.
    NoChangelogHeading(RunbookVersion),
    /// It holds no check.
    NoCheck,
    /// A check names nothing it checks.
    CheckNamesNothing(UnitId),
    /// A check records an outcome other than `not-run`.
    CheckRecordsAnOutcome(UnitId),
}

/// The commitments one revision holds, each available or not, in name order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Held(BTreeMap<CommitmentName, Result<Commitment, Unavailable>>);

impl Held {
    /// The commitments, each keyed by its own name, so a key and the commitment under it cannot
    /// disagree. The entries are a directory's, so their names are distinct.
    pub fn new(
        entries: impl IntoIterator<Item = Result<Commitment, (CommitmentName, Unavailable)>>,
    ) -> Self {
        Self(
            entries
                .into_iter()
                .map(|entry| match entry {
                    Ok(commitment) => (commitment.name.clone(), Ok(commitment)),
                    Err((name, unavailable)) => (name, Err(unavailable)),
                })
                .collect(),
        )
    }

    /// Whether it holds no commitment at all.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Every commitment it holds that can be evaluated against, in name order.
    pub fn available(&self) -> impl Iterator<Item = &Commitment> {
        self.0.values().filter_map(|held| held.as_ref().ok())
    }

    /// The commitment of this name, available or not.
    fn get(&self, name: &CommitmentName) -> Option<&Result<Commitment, Unavailable>> {
        self.0.get(name)
    }
}

/// A document of a change that an evaluation fingerprints.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ChangeDocument {
    /// `proposal.html`.
    Proposal,
    /// `design.html`.
    Design,
    /// `tasks.html`.
    Tasks,
    /// `specification.html`.
    Specification,
}

impl ChangeDocument {
    /// Every document a change can hold, in the order a reader meets them.
    pub const ALL: [Self; 4] = [
        Self::Proposal,
        Self::Design,
        Self::Tasks,
        Self::Specification,
    ];

    /// The document's file name within the change.
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Proposal => "proposal.html",
            Self::Design => "design.html",
            Self::Tasks => "tasks.html",
            Self::Specification => "specification.html",
        }
    }

    /// The document a file name within the change is.
    fn of_file_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|document| document.file_name() == name)
    }
}

/// The canonical fingerprints of the documents a change holds.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ChangeDocuments(pub BTreeMap<ChangeDocument, ContentDigest>);

/// What a change's documents declare, for the units an answer names.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ChangeUnits {
    /// Every unit identifier the change's documents declare.
    pub units: BTreeSet<UnitId>,
    /// Each task's identifier and state.
    pub tasks: BTreeMap<UnitId, StepState>,
    /// Every identifier the change's specification marks `removed`.
    pub removed: BTreeSet<UnitId>,
}

/// The implementation fingerprint: the `htmlspec-tree/v1` digest of every file outside the project's
/// changes and accepted specifications that Git tracks or would add, as Git would record it, and
/// how many paths it covers. [`implementation`] defines it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Implementation {
    /// The digest.
    pub digest: ContentDigest,
    /// The paths it covers, for a reader.
    pub paths: usize,
}

/// Why the implementation could not be fingerprinted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FingerprintFault {
    /// Git could not list what it tracks or would add, or name an object for it.
    Git(GitFault),
    /// A tracked path is unmerged, so the index holds no one content for it.
    Unmerged(NonEmpty<String>),
    /// A covered path could not be read from the working tree.
    Unreadable {
        /// The repository-relative path.
        path: String,
        /// Why not.
        error: String,
    },
}

/// What an attempt says changed since the attempt before it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Since {
    /// Attempt 1, which has no attempt before it.
    First,
    /// A later attempt the agent has not yet said this of.
    Unwritten,
    /// A later attempt's account of what changed, or why it evaluated again.
    Written(Account),
}

/// What an attempt evaluated: the commit the change stood at, and the content it read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evaluated {
    /// The commit HEAD named.
    pub head: ObjectName,
    /// Whether what the implementation fingerprint covers differed from it: a tracked file outside
    /// the exclusions, or an untracked one it covers.
    pub modified: bool,
    /// The implementation fingerprint.
    pub implementation: Implementation,
    /// The canonical fingerprints of the change's documents.
    pub documents: ChangeDocuments,
}

/// One check as an attempt copied it.
///
/// Read as copied, with no rule of its own, because the copy is compared with Git's: an edited copy
/// is untrusted rather than malformed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CopiedCheck {
    /// The check's identifier.
    pub id: UnitId,
    /// Its question.
    pub question: String,
    /// What it names.
    pub names: Vec<UnitId>,
}

/// Whether a commitment applies, as an agent judged it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Judgment {
    /// Not judged yet. Every check is unanswered.
    Unjudged,
    /// It does not apply, for this reason. Every check is unanswered.
    DoesNotApply {
        /// Why not.
        reason: Account,
    },
    /// It applies, and each check has an answer, one per copied check, in the copied order.
    Applies {
        /// Why it applies, where the agent said. Optional, because whether a commitment applies
        /// is judged from the change and needs no excuse; kept where given, because the approval's
        /// section 4 asks that an attempt preserve its applicability decisions with their reasons.
        reason: Option<Account>,
        /// The answers.
        answers: Vec<Answer>,
    },
}

/// One check's answer, in a commitment that applies.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Answer {
    /// Not answered yet.
    Unanswered,
    /// The change meets the check.
    Yes {
        /// What the answer rests on.
        account: Account,
        /// The units of this change that meet it.
        met_by: NonEmpty<UnitId>,
    },
    /// The change does not meet it.
    No {
        /// What is missing.
        missing: Account,
    },
    /// The check does not arise for this change.
    NotApplicable {
        /// Why not.
        reason: Account,
    },
}

/// One commitment, as an attempt holds it: the copy the program wrote, and the agent's answers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evaluation {
    name: CommitmentName,
    version: RunbookVersion,
    specification: ContentDigest,
    tasks: ContentDigest,
    checks: Vec<CopiedCheck>,
    judgment: Judgment,
}

/// One attempt, parsed at the boundary. Built only by [`parse_attempt`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Attempt {
    stage: Stage,
    number: AttemptNumber,
    sealed: Vec<(AttemptNumber, ContentDigest)>,
    since: Since,
    trusted: PinnedBase,
    evaluated: Evaluated,
    commitments: Vec<Evaluation>,
}

/// A stage's attempts as they sit on disk: each file's number and bytes, numbered from 1 with no
/// gap. Built only by [`History::new`], which refuses a gap.
///
/// The current attempt is held apart from the earlier ones, so it is always there to read: the
/// highest number, derived from the files and never stored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct History {
    /// Attempts 1 to n-1, in order.
    earlier: Vec<(AttemptNumber, Vec<u8>)>,
    /// Attempt n.
    current: (AttemptNumber, Vec<u8>),
}

impl History {
    /// The history these files make, or none where there is no attempt.
    ///
    /// Refuses a number missing below the highest, and a number given twice, naming each.
    pub fn new(
        mut attempts: Vec<(AttemptNumber, Vec<u8>)>,
    ) -> Result<Option<Self>, NonEmpty<RecordFault>> {
        attempts.sort_by_key(|(number, _)| *number);
        let mut faults = Vec::new();
        let mut expected = AttemptNumber::FIRST;
        let mut previous: Option<AttemptNumber> = None;
        for (number, _) in &attempts {
            if previous == Some(*number) {
                faults.push(RecordFault::Repeated { attempt: *number });
                continue;
            }
            if *number > expected {
                faults.push(RecordFault::Gap { missing: expected });
            }
            previous = Some(*number);
            match number.next() {
                Some(next) => expected = next,
                None => break,
            }
        }
        if let Some(faults) = NonEmpty::new(faults) {
            return Err(faults);
        }
        let Some(current) = attempts.pop() else {
            return Ok(None);
        };
        Ok(Some(Self {
            earlier: attempts,
            current,
        }))
    }

    /// The current attempt's number.
    pub fn current_number(&self) -> AttemptNumber {
        self.current.0
    }

    /// What `--again` writes, where it may: the next attempt's number, and its seal of every attempt
    /// here, each the digest of the bytes the file holds now.
    ///
    /// **It refuses while the history is not as it was sealed**, because sealing it would hide that.
    /// A current attempt that does not parse as `stage`'s carries seals nobody can read, and a new
    /// attempt sealing it would seal every earlier file as it stands, an edited one included, so the
    /// current attempt is repaired first, in place, because nothing seals it yet. A seal the current
    /// attempt carries that does not hold is repaired by restoring the sealed file from history.
    /// Review of PR #117 found the first case: an edited attempt 1 and a corrupted attempt 2 were
    /// sealed as they stood.
    pub fn seal_next(&self, stage: Stage) -> Result<Sealing, Unsealable> {
        let (number, bytes) = &self.current;
        if let Err(faults) = check_history(stage, self) {
            // `check_history` reads the seals only of a current attempt that parses, so its faults
            // are the current attempt's own where it does not.
            return Err(if parse_attempt(stage, *number, bytes).is_err() {
                Unsealable::Current {
                    attempt: *number,
                    faults,
                }
            } else {
                Unsealable::Seals(faults)
            });
        }
        let next = number.next().ok_or(Unsealable::Exhausted)?;
        let seals = self
            .earlier
            .iter()
            .chain(std::iter::once(&self.current))
            .map(|(number, bytes)| (*number, ContentDigest::of(bytes)))
            .collect();
        Ok(Sealing { next, seals })
    }
}

/// What `--again` writes: the next attempt's number, and its seal of every attempt before it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Sealing {
    /// The next attempt's number.
    pub next: AttemptNumber,
    /// The digest of every attempt's bytes, in order.
    pub seals: Vec<(AttemptNumber, ContentDigest)>,
}

/// Why `--again` cannot seal a stage's history as it stands.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Unsealable {
    /// The current attempt does not parse. It is not sealed yet, so it is repaired in place.
    Current {
        /// The current attempt.
        attempt: AttemptNumber,
        /// Every way it does not parse.
        faults: NonEmpty<RecordFault>,
    },
    /// A seal the current attempt carries does not hold: a sealed attempt was edited or removed, or
    /// the seals name another set. Each sealed attempt is restored from history, which Git holds.
    Seals(NonEmpty<RecordFault>),
    /// No attempt number follows the current one.
    Exhausted,
}

/// Why a stage's attempts are malformed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecordFault {
    /// The attempt is not JSON, or not one JSON object.
    NotAnObject {
        /// The attempt.
        attempt: AttemptNumber,
        /// What the JSON reader said.
        error: String,
    },
    /// The attempt names a format this program does not read.
    Format {
        /// The attempt.
        attempt: AttemptNumber,
        /// The format it names, where it names one.
        found: Option<String>,
    },
    /// A field the format does not have. Refused rather than ignored, because a field spelled
    /// `anwser` read as absent would leave a check silently unanswered.
    UnknownField {
        /// The attempt.
        attempt: AttemptNumber,
        /// Where, as `commitments[0].checks[1].anwser`.
        field: String,
    },
    /// A field the format requires is absent.
    MissingField {
        /// The attempt.
        attempt: AttemptNumber,
        /// Where.
        field: String,
    },
    /// A field holds a value of another shape than the format's.
    Shape {
        /// The attempt.
        attempt: AttemptNumber,
        /// Where.
        field: String,
        /// What the format holds there.
        expected: &'static str,
    },
    /// The attempt's `stage` or `attempt` is not the file's place.
    NotItsPlace {
        /// The attempt, by its file's name.
        attempt: AttemptNumber,
        /// `stage` or `attempt`.
        field: &'static str,
        /// What it says.
        found: String,
    },
    /// Attempt 1 says what changed since an attempt before it, and there is none.
    SinceOnTheFirst,
    /// Two entries for one commitment, check, seal, or unit.
    Duplicate {
        /// The attempt.
        attempt: AttemptNumber,
        /// Where.
        field: String,
        /// The repeated value.
        value: String,
    },
    /// An answer, or a judgment, in a combination the format refuses.
    Answer {
        /// The attempt.
        attempt: AttemptNumber,
        /// Where.
        field: String,
        /// What is wrong.
        problem: AnswerFault,
    },
    /// An attempt number is missing from the history.
    Gap {
        /// The first number missing.
        missing: AttemptNumber,
    },
    /// Two files for one attempt number.
    Repeated {
        /// The number.
        attempt: AttemptNumber,
    },
    /// An entry of a stage's directory that is no attempt: a file not named `<n>.json`, or a
    /// directory. Refused rather than passed over, because an attempt filed under another name
    /// would otherwise vanish from the history without a gap to show it. A hidden entry, the
    /// temporary file `evaluate` writes among them, is passed over.
    Stray {
        /// The entry's name.
        name: String,
    },
    /// A stage's directory, or an entry of it, could not be read.
    Unreadable {
        /// What could not be read: the directory, or the entry's name.
        name: String,
        /// Why not.
        error: String,
    },
    /// The current attempt's seal of an earlier attempt does not hold.
    Seal {
        /// The current attempt.
        attempt: AttemptNumber,
        /// The earlier attempt the seal is for.
        sealed: AttemptNumber,
        /// What is wrong.
        problem: SealFault,
    },
}

/// Why an answer or a judgment is malformed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AnswerFault {
    /// A check is answered while the commitment is unjudged.
    AnsweredWhileUnjudged,
    /// A check is answered while the commitment does not apply.
    AnsweredWhileNotApplying,
    /// A commitment does not apply, and no reason says why.
    NoReason,
    /// A reason is given while the commitment is unjudged.
    ReasonWhileUnjudged,
    /// A yes names no unit that meets it.
    YesWithoutUnits,
    /// Units are named by an answer other than yes.
    UnitsWithoutYes,
    /// An answer has no account.
    NoAccount,
    /// An account is given for a check that is not answered.
    AccountWithoutAnswer,
    /// An answer other than `yes`, `no`, or `not-applicable`.
    Unknown(String),
    /// The account cannot be one.
    Account(AccountFault),
}

/// Why a seal does not hold.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SealFault {
    /// No seal for an earlier attempt.
    Missing,
    /// A seal for an attempt that is not an earlier one.
    Extra,
    /// The sealed attempt's bytes are not the bytes it was sealed with.
    Mismatch {
        /// The digest the seal records.
        recorded: ContentDigest,
        /// The digest of the file now.
        found: ContentDigest,
    },
}

/// Why a verdict could not be determined.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Unverifiable {
    /// The trusted base could not be read.
    Base(GitFault),
    /// The commitments at the current attempt's revision could not be read.
    AttemptRevision(GitFault),
    /// Whether the current attempt's revision is the base or its ancestor could not be read.
    Ancestry(GitFault),
    /// The boundary read neither the commitments at the current attempt's revision nor its
    /// ancestry, so its provenance was not established.
    ProvenanceUnread,
    /// At the archive stage, the implementation could not be fingerprinted.
    Implementation(FingerprintFault),
    /// At the archive stage, the boundary did not fingerprint the implementation, so the attempt
    /// could not be compared with it.
    ImplementationUnread,
}

/// Why the current attempt is untrusted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Provenance {
    /// Its revision is neither the trusted base nor an ancestor of it.
    NotAnAncestor {
        /// What the attempt recorded.
        pinned: PinnedBase,
        /// The trusted base it is held to now.
        base: TrustedBase,
    },
    /// Its copy of a commitment differs from what Git holds at its revision.
    CopyDiffers {
        /// The commitment.
        commitment: CommitmentName,
    },
    /// It holds a commitment its revision does not.
    NotAtItsRevision {
        /// The commitment.
        commitment: CommitmentName,
    },
    /// Its revision holds a commitment it does not.
    OmittedAtItsRevision {
        /// The commitment.
        commitment: CommitmentName,
    },
    /// A commitment it holds cannot be evaluated against at its revision, so no copy of it can be.
    UnavailableAtItsRevision {
        /// The commitment.
        commitment: CommitmentName,
    },
}

/// Why the current attempt is stale.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Staleness {
    /// The trusted base holds a commitment the attempt does not.
    Gained {
        /// The commitment.
        commitment: CommitmentName,
    },
    /// The attempt holds a commitment the trusted base no longer does: withdrawn at the base.
    Withdrawn {
        /// The commitment.
        commitment: CommitmentName,
    },
    /// The trusted base's release of a commitment differs from the attempt's, in version or
    /// fingerprints.
    Changed {
        /// The commitment.
        commitment: CommitmentName,
        /// The version the attempt was asked.
        was: RunbookVersion,
        /// The version the base holds now.
        now: RunbookVersion,
    },
    /// A change document's canonical fingerprint differs, or the document was added or removed.
    Document {
        /// The document.
        document: ChangeDocument,
        /// Its fingerprint when the attempt was written, if it existed.
        was: Option<ContentDigest>,
        /// Its fingerprint now, if it exists.
        now: Option<ContentDigest>,
    },
    /// At the archive stage, the implementation fingerprint differs.
    Implementation {
        /// What the attempt fingerprinted.
        was: Implementation,
        /// What it fingerprints now.
        now: Implementation,
    },
}

/// Why the current attempt is incomplete.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Gap {
    /// A commitment is not judged.
    Unjudged {
        /// The commitment.
        commitment: CommitmentName,
    },
    /// A commitment applies and a check is unanswered.
    Unanswered {
        /// The commitment.
        commitment: CommitmentName,
        /// The check.
        check: UnitId,
    },
    /// A commitment applies and every check is answered not applicable, which is not met by
    /// default.
    EveryCheckNotApplicable {
        /// The commitment.
        commitment: CommitmentName,
    },
    /// A later attempt does not say what changed since the attempt before it.
    SinceUnwritten {
        /// The attempt.
        attempt: AttemptNumber,
    },
}

/// Why a commitment that applies is unmet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Shortfall {
    /// A check is answered no.
    No {
        /// The commitment.
        commitment: CommitmentName,
        /// The check.
        check: UnitId,
        /// What is missing.
        missing: Account,
    },
    /// A yes names a unit that does not meet it.
    Names {
        /// The commitment.
        commitment: CommitmentName,
        /// The check.
        check: UnitId,
        /// The unit named.
        unit: UnitId,
        /// Why it does not meet it.
        problem: UnitProblem,
    },
}

/// Why a unit a yes names does not meet the check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnitProblem {
    /// The change's documents do not hold it.
    Absent,
    /// The change's specification marks it `removed`.
    Removed,
    /// It is a task, and `dropped`.
    Dropped,
    /// At the archive stage, it is a task that is not `done`.
    NotDone(StepState),
}

/// The outcome a commitment's answers give, apart from freshness.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Answered {
    /// Judged not to apply, with its reason.
    NotApplicable(Account),
    /// Unjudged, or applying with a check unanswered or every check not applicable.
    Incomplete(NonEmpty<Gap>),
    /// Applying, with a check answered no or a yes naming no unit that meets it.
    Unmet(NonEmpty<Shortfall>),
    /// Applying, every check yes or not applicable, at least one yes, and every yes met.
    Met,
}

/// One commitment's state at one stage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// The stage has no attempt, or the current attempt does not hold the commitment.
    NotEvaluated,
    /// Judged not to apply, with its reason. Never shown as met, and counted apart.
    NotApplicable(Account),
    /// See [`Answered::Incomplete`].
    Incomplete(NonEmpty<Gap>),
    /// See [`Answered::Unmet`].
    Unmet(NonEmpty<Shortfall>),
    /// See [`Answered::Met`].
    Met,
    /// The attempt's copy differs from the base's, or the whole attempt is stale: shown with the
    /// outcome its answers give, as "stale (was met)".
    Stale {
        /// What its answers give.
        was: Answered,
        /// Why it is stale.
        why: NonEmpty<Staleness>,
    },
}

/// A change's eligibility at one stage, apart from any outcome. Derived, never stored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Verdict {
    /// A trusted base is needed and cannot be read, or what the gate compares could not be.
    Unverifiable(NonEmpty<Unverifiable>),
    /// No commitment is held to, and where from.
    NoneRequired(Basis),
    /// A commitment at the trusted base cannot be evaluated against.
    Unavailable(NonEmpty<(CommitmentName, Unavailable)>),
    /// The stage has no attempt.
    NotEvaluated,
    /// The history is broken, or the current attempt does not parse.
    Malformed(NonEmpty<RecordFault>),
    /// The current attempt is not of the trusted base's history, or its copies are not Git's.
    Untrusted(NonEmpty<Provenance>),
    /// The current attempt was asked of other commitments, documents, or implementation.
    Stale(NonEmpty<Staleness>),
    /// Something the current attempt must answer is unanswered.
    Incomplete(NonEmpty<Gap>),
    /// A commitment that applies is not met.
    Unmet(NonEmpty<Shortfall>),
    /// Otherwise, with the commitments met and those not applicable counted apart.
    Eligible {
        /// Commitments met.
        met: usize,
        /// Commitments judged not to apply.
        not_applicable: usize,
    },
}

impl Verdict {
    /// Whether the verdict permits the stage's next step.
    pub fn permits(&self) -> bool {
        matches!(self, Self::NoneRequired(_) | Self::Eligible { .. })
    }
}

/// A finding of a rule later than the one that decided the verdict, reported so that one pass
/// shows everything wrong.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Finding {
    /// See [`Verdict::Unavailable`].
    Unavailable(CommitmentName, Unavailable),
    /// See [`Verdict::Malformed`].
    Malformed(RecordFault),
    /// See [`Verdict::Untrusted`].
    Untrusted(Provenance),
    /// See [`Verdict::Stale`].
    Stale(Staleness),
    /// See [`Verdict::Incomplete`].
    Incomplete(Gap),
    /// See [`Verdict::Unmet`].
    Unmet(Shortfall),
}

/// One stage's assessment: the verdict, every later finding, and each commitment's outcome.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Assessment {
    /// The verdict.
    pub verdict: Verdict,
    /// The findings of every rule after the one that decided the verdict, where they can be read.
    pub later: Vec<Finding>,
    /// Each commitment the trusted base holds, in name order, with its outcome, or `None` where the
    /// verdict leaves none derived.
    pub outcomes: Vec<(CommitmentName, Option<Outcome>)>,
    /// The commitments whose working-tree copy differs from the base's: reported, never decisive.
    pub differs: Vec<CommitmentName>,
}

/// Everything [`assess`] reads, as values. Built at the boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Inputs {
    /// Where the commitments in force were read from, or why no trusted base could be read.
    pub basis: Result<Basis, GitFault>,
    /// The commitments the trusted base holds. Empty unless the basis is the trusted base.
    pub held: Held,
    /// The commitments whose working-tree copy differs from the base's.
    pub working_tree_differs: Vec<CommitmentName>,
    /// The stage's attempts: none, a history, or why the files are not one.
    pub history: Result<Option<History>, NonEmpty<RecordFault>>,
    /// The commitments at the current attempt's revision, read where the current attempt parses.
    pub at_attempt: Option<Result<Held, GitFault>>,
    /// Whether the current attempt's revision is the trusted base or its ancestor, read where the
    /// current attempt parses.
    pub ancestry: Option<Result<bool, GitFault>>,
    /// The canonical fingerprints of the change's documents now.
    pub documents: ChangeDocuments,
    /// The implementation fingerprint now, read only where it is compared: at the archive stage,
    /// where the base holds a commitment and the current attempt parses. Fingerprinting reads every
    /// file it covers, so a project with no commitment, or a change with no archive attempt, does
    /// not pay for it on every `status`. A boundary that leaves it unread where it is compared is
    /// unverifiable, never trusted.
    pub implementation: Option<Result<Implementation, FingerprintFault>>,
    /// What the change's documents declare now.
    pub units: ChangeUnits,
}

/// Reads one attempt, refusing every combination the format does not hold and naming the field.
///
/// Every fault the file holds is reported, not only the first, so one reading shows an agent all
/// it has to repair. A file whose format is not [`ATTEMPT_FORMAT`] is refused on that alone,
/// because its other fields are not this format's.
pub fn parse_attempt(
    stage: Stage,
    number: AttemptNumber,
    bytes: &[u8],
) -> Result<Attempt, NonEmpty<RecordFault>> {
    let not_an_object = |error: String| {
        NonEmpty::one(RecordFault::NotAnObject {
            attempt: number,
            error,
        })
    };
    let value: Value =
        serde_json::from_slice(bytes).map_err(|error| not_an_object(error.to_string()))?;
    let Some(top) = value.as_object() else {
        return Err(not_an_object(String::from(
            "it is JSON, but not one object",
        )));
    };
    let format = top.get("format").and_then(Value::as_str);
    if format != Some(ATTEMPT_FORMAT) {
        return Err(NonEmpty::one(RecordFault::Format {
            attempt: number,
            found: format.map(str::to_owned),
        }));
    }
    let mut walk = Walk {
        attempt: number,
        faults: Vec::new(),
    };
    let attempt = walk.attempt(stage, &value);
    match (NonEmpty::new(walk.faults), attempt) {
        (None, Some(attempt)) => Ok(attempt),
        (Some(faults), _) => Err(faults),
        // Every path that builds nothing reports why, so this is a file no rule named. It is
        // refused, never read as an attempt.
        (None, None) => Err(NonEmpty::one(RecordFault::Shape {
            attempt: number,
            field: String::new(),
            expected: "an attempt",
        })),
    }
}

/// A field's place beneath `parent`, as a fault names it: `trusted.revision`.
fn field_of(parent: &str, key: &str) -> String {
    if parent.is_empty() {
        key.to_owned()
    } else {
        format!("{parent}.{key}")
    }
}

/// An item's place in the list at `parent`: `commitments[0]`.
fn item_of(parent: &str, index: usize) -> String {
    format!("{parent}[{index}]")
}

/// One check's answer as the file holds it, before it is read as an [`Answer`].
struct RawAnswer<'v> {
    answer: Option<&'v str>,
    account: Option<&'v str>,
    met_by: Vec<UnitId>,
}

impl RawAnswer<'_> {
    /// Whether nothing is answered.
    fn is_blank(&self) -> bool {
        self.answer.is_none() && self.account.is_none() && self.met_by.is_empty()
    }
}

/// A reading of one attempt, collecting every fault it meets.
///
/// Each reader returns `None` only where it has reported why, or where the field is absent, which
/// [`Walk::object`] reported.
struct Walk {
    attempt: AttemptNumber,
    faults: Vec<RecordFault>,
}

impl Walk {
    fn shape(&mut self, field: String, expected: &'static str) {
        self.faults.push(RecordFault::Shape {
            attempt: self.attempt,
            field,
            expected,
        });
    }

    fn answer_fault(&mut self, field: String, problem: AnswerFault) {
        self.faults.push(RecordFault::Answer {
            attempt: self.attempt,
            field,
            problem,
        });
    }

    fn duplicate(&mut self, field: String, value: &str) {
        self.faults.push(RecordFault::Duplicate {
            attempt: self.attempt,
            field,
            value: value.to_owned(),
        });
    }

    /// The object at `field`, with every unknown field refused and every absent one reported.
    fn object<'v>(
        &mut self,
        value: &'v Value,
        field: &str,
        known: &[&str],
    ) -> Option<&'v Map<String, Value>> {
        let Some(map) = value.as_object() else {
            self.shape(field.to_owned(), "an object");
            return None;
        };
        for key in map.keys() {
            if !known.contains(&key.as_str()) {
                self.faults.push(RecordFault::UnknownField {
                    attempt: self.attempt,
                    field: field_of(field, key),
                });
            }
        }
        for key in known {
            if !map.contains_key(*key) {
                self.faults.push(RecordFault::MissingField {
                    attempt: self.attempt,
                    field: field_of(field, key),
                });
            }
        }
        Some(map)
    }

    fn text<'v>(&mut self, map: &'v Map<String, Value>, field: &str, key: &str) -> Option<&'v str> {
        let value = map.get(key)?;
        let text = value.as_str();
        if text.is_none() {
            self.shape(field_of(field, key), "a string");
        }
        text
    }

    fn optional_text<'v>(
        &mut self,
        map: &'v Map<String, Value>,
        field: &str,
        key: &str,
    ) -> Option<Option<&'v str>> {
        match map.get(key)? {
            Value::Null => Some(None),
            Value::String(text) => Some(Some(text)),
            _ => {
                self.shape(field_of(field, key), "a string, or null");
                None
            }
        }
    }

    fn list<'v>(
        &mut self,
        map: &'v Map<String, Value>,
        field: &str,
        key: &str,
    ) -> Option<&'v Vec<Value>> {
        let list = map.get(key)?.as_array();
        if list.is_none() {
            self.shape(field_of(field, key), "a list");
        }
        list
    }

    fn digest(
        &mut self,
        map: &Map<String, Value>,
        field: &str,
        key: &str,
    ) -> Option<ContentDigest> {
        let digest = ContentDigest::parse(self.text(map, field, key)?).ok();
        if digest.is_none() {
            self.shape(field_of(field, key), "a sha256: digest");
        }
        digest
    }

    fn object_name(
        &mut self,
        map: &Map<String, Value>,
        field: &str,
        key: &str,
    ) -> Option<ObjectName> {
        let name = ObjectName::parse(self.text(map, field, key)?);
        if name.is_none() {
            self.shape(field_of(field, key), "a full object name");
        }
        name
    }

    fn number(&mut self, value: &Value, field: String) -> Option<AttemptNumber> {
        let number = value
            .as_u64()
            .and_then(|number| u32::try_from(number).ok())
            .and_then(AttemptNumber::new);
        if number.is_none() {
            self.shape(field, "an attempt number");
        }
        number
    }

    /// A list of unit identifiers. Where `distinct`, an identifier given twice is refused.
    fn units(
        &mut self,
        map: &Map<String, Value>,
        field: &str,
        key: &str,
        distinct: bool,
    ) -> Option<Vec<UnitId>> {
        let list = self.list(map, field, key)?;
        let field = field_of(field, key);
        let mut units = Vec::with_capacity(list.len());
        let mut seen = BTreeSet::new();
        let mut whole = true;
        for (index, entry) in list.iter().enumerate() {
            match entry.as_str().and_then(UnitId::parse) {
                Some(unit) => {
                    if distinct && !seen.insert(unit.clone()) {
                        self.duplicate(item_of(&field, index), unit.as_str());
                        whole = false;
                    }
                    units.push(unit);
                }
                None => {
                    self.shape(item_of(&field, index), "a unit's identifier");
                    whole = false;
                }
            }
        }
        whole.then_some(units)
    }

    fn attempt(&mut self, stage: Stage, value: &Value) -> Option<Attempt> {
        let top = self.object(
            value,
            "",
            &[
                "format",
                "stage",
                "attempt",
                "sealed",
                "since",
                "trusted",
                "evaluated",
                "commitments",
            ],
        )?;
        if let Some(said) = self.text(top, "", "stage") {
            if said != stage.name() {
                self.faults.push(RecordFault::NotItsPlace {
                    attempt: self.attempt,
                    field: "stage",
                    found: said.to_owned(),
                });
            }
        }
        if let Some(said) = top.get("attempt") {
            match said.as_u64() {
                Some(said) if said == u64::from(self.attempt.get()) => {}
                Some(said) => self.faults.push(RecordFault::NotItsPlace {
                    attempt: self.attempt,
                    field: "attempt",
                    found: said.to_string(),
                }),
                None => self.shape(String::from("attempt"), "an attempt number"),
            }
        }
        let sealed = self.seals(top);
        let since = self.since(top);
        let trusted = top.get("trusted").and_then(|value| self.pinned(value));
        let evaluated = top.get("evaluated").and_then(|value| self.evaluated(value));
        let commitments = self.commitments(top);
        Some(Attempt {
            stage,
            number: self.attempt,
            sealed: sealed?,
            since: since?,
            trusted: trusted?,
            evaluated: evaluated?,
            commitments: commitments?,
        })
    }

    fn seals(&mut self, top: &Map<String, Value>) -> Option<Vec<(AttemptNumber, ContentDigest)>> {
        let list = self.list(top, "", "sealed")?;
        let mut seals = Vec::with_capacity(list.len());
        let mut seen = BTreeSet::new();
        let mut whole = true;
        for (index, entry) in list.iter().enumerate() {
            let field = item_of("sealed", index);
            let Some(map) = self.object(entry, &field, &["attempt", "digest"]) else {
                whole = false;
                continue;
            };
            let number = map
                .get("attempt")
                .and_then(|value| self.number(value, field_of(&field, "attempt")));
            let digest = self.digest(map, &field, "digest");
            match (number, digest) {
                (Some(number), Some(digest)) => {
                    if !seen.insert(number) {
                        self.duplicate(field_of(&field, "attempt"), &number.get().to_string());
                    }
                    seals.push((number, digest));
                }
                _ => whole = false,
            }
        }
        whole.then_some(seals)
    }

    fn since(&mut self, top: &Map<String, Value>) -> Option<Since> {
        let said = self.optional_text(top, "", "since")?;
        match (said, self.attempt == AttemptNumber::FIRST) {
            (None, true) => Some(Since::First),
            (None, false) => Some(Since::Unwritten),
            (Some(_), true) => {
                self.faults.push(RecordFault::SinceOnTheFirst);
                None
            }
            (Some(text), false) => match Account::parse(text) {
                Ok(account) => Some(Since::Written(account)),
                Err(fault) => {
                    self.answer_fault(String::from("since"), AnswerFault::Account(fault));
                    None
                }
            },
        }
    }

    fn pinned(&mut self, value: &Value) -> Option<PinnedBase> {
        let map = self.object(value, "trusted", &["named", "revision"])?;
        let named = match self.text(map, "trusted", "named") {
            Some(named) if !named.trim().is_empty() => Some(named.to_owned()),
            Some(_) => {
                self.shape(String::from("trusted.named"), "a revision as named");
                None
            }
            None => None,
        };
        let revision = self.object_name(map, "trusted", "revision");
        Some(PinnedBase {
            named: named?,
            revision: revision?,
        })
    }

    fn evaluated(&mut self, value: &Value) -> Option<Evaluated> {
        let field = "evaluated";
        let map = self.object(
            value,
            field,
            &["head", "modified", "implementation", "documents"],
        )?;
        let head = self.object_name(map, field, "head");
        let modified = match map.get("modified") {
            Some(Value::Bool(modified)) => Some(*modified),
            Some(_) => {
                self.shape(field_of(field, "modified"), "true or false");
                None
            }
            None => None,
        };
        let implementation = map
            .get("implementation")
            .and_then(|value| self.implementation(value));
        let documents = map.get("documents").and_then(|value| self.documents(value));
        Some(Evaluated {
            head: head?,
            modified: modified?,
            implementation: implementation?,
            documents: documents?,
        })
    }

    fn implementation(&mut self, value: &Value) -> Option<Implementation> {
        let field = "evaluated.implementation";
        let map = self.object(value, field, &["format", "digest", "paths"])?;
        let format = match self.text(map, field, "format") {
            Some(TREE_FORMAT) => Some(()),
            Some(_) => {
                self.shape(field_of(field, "format"), TREE_FORMAT);
                None
            }
            None => None,
        };
        let digest = self.digest(map, field, "digest");
        let paths = match map.get("paths") {
            Some(value) => {
                let paths = value.as_u64().and_then(|paths| usize::try_from(paths).ok());
                if paths.is_none() {
                    self.shape(field_of(field, "paths"), "a count");
                }
                paths
            }
            None => None,
        };
        format?;
        Some(Implementation {
            digest: digest?,
            paths: paths?,
        })
    }

    fn documents(&mut self, value: &Value) -> Option<ChangeDocuments> {
        let field = "evaluated.documents";
        let Some(map) = value.as_object() else {
            self.shape(field.to_owned(), "an object");
            return None;
        };
        let mut documents = BTreeMap::new();
        let mut whole = true;
        for (key, digest) in map {
            let Some(document) = ChangeDocument::of_file_name(key) else {
                self.faults.push(RecordFault::UnknownField {
                    attempt: self.attempt,
                    field: field_of(field, key),
                });
                whole = false;
                continue;
            };
            match digest
                .as_str()
                .and_then(|text| ContentDigest::parse(text).ok())
            {
                Some(digest) => {
                    documents.insert(document, digest);
                }
                None => {
                    self.shape(field_of(field, key), "a sha256: digest");
                    whole = false;
                }
            }
        }
        whole.then_some(ChangeDocuments(documents))
    }

    fn commitments(&mut self, top: &Map<String, Value>) -> Option<Vec<Evaluation>> {
        let list = self.list(top, "", "commitments")?;
        let mut evaluations: Vec<Evaluation> = Vec::with_capacity(list.len());
        let mut whole = true;
        for (index, entry) in list.iter().enumerate() {
            let field = item_of("commitments", index);
            match self.evaluation(entry, &field) {
                Some(evaluation) => {
                    if evaluations
                        .iter()
                        .any(|earlier| earlier.name == evaluation.name)
                    {
                        self.duplicate(field_of(&field, "name"), evaluation.name.as_str());
                    }
                    evaluations.push(evaluation);
                }
                None => whole = false,
            }
        }
        evaluations.sort_by(|one, other| one.name.cmp(&other.name));
        whole.then_some(evaluations)
    }

    fn evaluation(&mut self, value: &Value, field: &str) -> Option<Evaluation> {
        let map = self.object(
            value,
            field,
            &[
                "name",
                "version",
                "specification",
                "tasks",
                "applies",
                "reason",
                "checks",
            ],
        )?;
        let name = match self.text(map, field, "name") {
            Some(text) => {
                let name = CommitmentName::parse(text);
                if name.is_none() {
                    self.shape(field_of(field, "name"), "a commitment's name");
                }
                name
            }
            None => None,
        };
        let version = match self.text(map, field, "version") {
            Some(text) => {
                let version = RunbookVersion::parse(text).ok();
                if version.is_none() {
                    self.shape(field_of(field, "version"), "a version");
                }
                version
            }
            None => None,
        };
        let specification = self.digest(map, field, "specification");
        let tasks = self.digest(map, field, "tasks");
        let applies = match map.get("applies") {
            Some(Value::Null) => Some(None),
            Some(Value::Bool(applies)) => Some(Some(*applies)),
            Some(_) => {
                self.shape(field_of(field, "applies"), "true, false, or null");
                None
            }
            None => None,
        };
        let reason = self.optional_text(map, field, "reason");
        let checks = self.checks(map, field);
        let (name, version, specification, tasks, applies, reason, checks) = (
            name?,
            version?,
            specification?,
            tasks?,
            applies?,
            reason?,
            checks?,
        );
        let judgment = self.judgment(field, applies, reason, &checks)?;
        Some(Evaluation {
            name,
            version,
            specification,
            tasks,
            checks: checks.into_iter().map(|(check, _)| check).collect(),
            judgment,
        })
    }

    fn checks<'v>(
        &mut self,
        map: &'v Map<String, Value>,
        field: &str,
    ) -> Option<Vec<(CopiedCheck, RawAnswer<'v>)>> {
        let list = self.list(map, field, "checks")?;
        let field = field_of(field, "checks");
        let mut checks: Vec<(CopiedCheck, RawAnswer<'v>)> = Vec::with_capacity(list.len());
        let mut whole = true;
        for (index, entry) in list.iter().enumerate() {
            let field = item_of(&field, index);
            let Some(map) = self.object(
                entry,
                &field,
                &["id", "names", "question", "answer", "account", "metBy"],
            ) else {
                whole = false;
                continue;
            };
            let id = match self.text(map, &field, "id") {
                Some(text) => {
                    let id = UnitId::parse(text);
                    if id.is_none() {
                        self.shape(field_of(&field, "id"), "a unit's identifier");
                    }
                    id
                }
                None => None,
            };
            let names = self.units(map, &field, "names", false);
            let question = self.text(map, &field, "question");
            let answer = self.optional_text(map, &field, "answer");
            let account = self.optional_text(map, &field, "account");
            let met_by = self.units(map, &field, "metBy", true);
            let (Some(id), Some(names), Some(question), Some(answer), Some(account), Some(met_by)) =
                (id, names, question, answer, account, met_by)
            else {
                whole = false;
                continue;
            };
            if checks.iter().any(|(earlier, _)| earlier.id == id) {
                self.duplicate(field_of(&field, "id"), id.as_str());
            }
            checks.push((
                CopiedCheck {
                    id,
                    question: question.to_owned(),
                    names,
                },
                RawAnswer {
                    answer,
                    account,
                    met_by,
                },
            ));
        }
        whole.then_some(checks)
    }

    fn judgment(
        &mut self,
        field: &str,
        applies: Option<bool>,
        reason: Option<&str>,
        checks: &[(CopiedCheck, RawAnswer<'_>)],
    ) -> Option<Judgment> {
        let checks_field = field_of(field, "checks");
        match applies {
            None | Some(false) => {
                let mut whole = true;
                let reason = match (applies, reason) {
                    (None, None) => None,
                    (None, Some(_)) => {
                        self.answer_fault(
                            field_of(field, "reason"),
                            AnswerFault::ReasonWhileUnjudged,
                        );
                        whole = false;
                        None
                    }
                    (_, None) => {
                        self.answer_fault(field_of(field, "reason"), AnswerFault::NoReason);
                        whole = false;
                        None
                    }
                    (_, Some(text)) => match Account::parse(text) {
                        Ok(reason) => Some(reason),
                        Err(fault) => {
                            self.answer_fault(
                                field_of(field, "reason"),
                                AnswerFault::Account(fault),
                            );
                            whole = false;
                            None
                        }
                    },
                };
                let problem = if applies.is_none() {
                    AnswerFault::AnsweredWhileUnjudged
                } else {
                    AnswerFault::AnsweredWhileNotApplying
                };
                for (index, (_, raw)) in checks.iter().enumerate() {
                    if !raw.is_blank() {
                        self.answer_fault(item_of(&checks_field, index), problem.clone());
                        whole = false;
                    }
                }
                if !whole {
                    return None;
                }
                Some(match reason {
                    None => Judgment::Unjudged,
                    Some(reason) => Judgment::DoesNotApply { reason },
                })
            }
            Some(true) => {
                let mut whole = true;
                let reason = match reason.map(Account::parse) {
                    None => None,
                    Some(Ok(reason)) => Some(reason),
                    Some(Err(fault)) => {
                        self.answer_fault(field_of(field, "reason"), AnswerFault::Account(fault));
                        whole = false;
                        None
                    }
                };
                let mut answers = Vec::with_capacity(checks.len());
                for (index, (_, raw)) in checks.iter().enumerate() {
                    match self.answer(&item_of(&checks_field, index), raw) {
                        Some(answer) => answers.push(answer),
                        None => whole = false,
                    }
                }
                whole.then_some(Judgment::Applies { reason, answers })
            }
        }
    }

    fn answer(&mut self, field: &str, raw: &RawAnswer<'_>) -> Option<Answer> {
        let Some(given) = raw.answer else {
            let mut whole = true;
            if raw.account.is_some() {
                self.answer_fault(
                    field_of(field, "account"),
                    AnswerFault::AccountWithoutAnswer,
                );
                whole = false;
            }
            if !raw.met_by.is_empty() {
                self.answer_fault(field_of(field, "metBy"), AnswerFault::UnitsWithoutYes);
                whole = false;
            }
            return whole.then_some(Answer::Unanswered);
        };
        if !["yes", "no", "not-applicable"].contains(&given) {
            self.answer_fault(
                field_of(field, "answer"),
                AnswerFault::Unknown(given.to_owned()),
            );
            return None;
        }
        let account = match raw.account {
            None => {
                self.answer_fault(field_of(field, "account"), AnswerFault::NoAccount);
                None
            }
            Some(text) => match Account::parse(text) {
                Ok(account) => Some(account),
                Err(fault) => {
                    self.answer_fault(field_of(field, "account"), AnswerFault::Account(fault));
                    None
                }
            },
        };
        if given == "yes" {
            let met_by = NonEmpty::new(raw.met_by.clone());
            if met_by.is_none() {
                self.answer_fault(field_of(field, "metBy"), AnswerFault::YesWithoutUnits);
            }
            return Some(Answer::Yes {
                account: account?,
                met_by: met_by?,
            });
        }
        if !raw.met_by.is_empty() {
            self.answer_fault(field_of(field, "metBy"), AnswerFault::UnitsWithoutYes);
            return None;
        }
        let account = account?;
        Some(if given == "no" {
            Answer::No { missing: account }
        } else {
            Answer::NotApplicable { reason: account }
        })
    }
}

/// A JSON value with its object fields in the order they are written: the skeleton's form.
///
/// Written by [`Json::write`], which cannot fail, so the skeleton is a `String` with no fallback.
/// `serde_json`'s own objects order their keys, and the skeleton keeps the design's order, so an
/// agent reads an attempt's format, stage, and number first and each check's question before its
/// answer.
enum Json {
    Null,
    Bool(bool),
    Number(String),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(&'static str, Json)>),
}

impl Json {
    fn text(text: &str) -> Self {
        Self::Text(text.to_owned())
    }

    /// Writes the value at `depth`, indented by two spaces a level, as `serde_json` pretty-prints.
    fn write(&self, depth: usize, out: &mut String) {
        let pad = |out: &mut String, depth: usize| out.push_str(&"  ".repeat(depth));
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Self::Number(digits) => out.push_str(digits),
            // A string's JSON form, escaped by the library that reads it back.
            Self::Text(text) => out.push_str(&Value::String(text.clone()).to_string()),
            Self::List(items) if items.is_empty() => out.push_str("[]"),
            Self::List(items) => {
                out.push_str("[\n");
                for (index, item) in items.iter().enumerate() {
                    pad(out, depth + 1);
                    item.write(depth + 1, out);
                    out.push_str(if index + 1 < items.len() { ",\n" } else { "\n" });
                }
                pad(out, depth);
                out.push(']');
            }
            Self::Object(fields) if fields.is_empty() => out.push_str("{}"),
            Self::Object(fields) => {
                out.push_str("{\n");
                for (index, (key, value)) in fields.iter().enumerate() {
                    pad(out, depth + 1);
                    out.push_str(&Value::String((*key).to_owned()).to_string());
                    out.push_str(": ");
                    value.write(depth + 1, out);
                    out.push_str(if index + 1 < fields.len() {
                        ",\n"
                    } else {
                        "\n"
                    });
                }
                pad(out, depth);
                out.push('}');
            }
        }
    }
}

/// The skeleton of an attempt: every commitment copied, every check unanswered.
///
/// Commitments in name order, checks in document order, seals in number order, two-space
/// indentation, and a final newline, so two calls on the same input write the same bytes.
pub fn skeleton(
    stage: Stage,
    number: AttemptNumber,
    sealed: &[(AttemptNumber, ContentDigest)],
    trusted: &TrustedBase,
    evaluated: &Evaluated,
    held: &[Commitment],
) -> String {
    let mut sealed: Vec<&(AttemptNumber, ContentDigest)> = sealed.iter().collect();
    sealed.sort_by_key(|(number, _)| *number);
    let mut held: Vec<&Commitment> = held.iter().collect();
    held.sort_by(|one, other| one.name.cmp(&other.name));
    let implementation = &evaluated.implementation;
    let attempt = Json::Object(vec![
        ("format", Json::text(ATTEMPT_FORMAT)),
        ("stage", Json::text(stage.name())),
        ("attempt", Json::Number(number.get().to_string())),
        (
            "sealed",
            Json::List(
                sealed
                    .into_iter()
                    .map(|(number, digest)| {
                        Json::Object(vec![
                            ("attempt", Json::Number(number.get().to_string())),
                            ("digest", Json::text(digest.as_str())),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("since", Json::Null),
        (
            "trusted",
            Json::Object(vec![
                ("named", Json::text(&trusted.named)),
                ("revision", Json::text(trusted.revision.object().as_str())),
            ]),
        ),
        (
            "evaluated",
            Json::Object(vec![
                ("head", Json::text(evaluated.head.as_str())),
                ("modified", Json::Bool(evaluated.modified)),
                (
                    "implementation",
                    Json::Object(vec![
                        ("format", Json::text(TREE_FORMAT)),
                        ("digest", Json::text(implementation.digest.as_str())),
                        ("paths", Json::Number(implementation.paths.to_string())),
                    ]),
                ),
                (
                    "documents",
                    Json::Object(
                        evaluated
                            .documents
                            .0
                            .iter()
                            .map(|(document, digest)| {
                                (document.file_name(), Json::text(digest.as_str()))
                            })
                            .collect(),
                    ),
                ),
            ]),
        ),
        (
            "commitments",
            Json::List(held.into_iter().map(copied).collect()),
        ),
    ]);
    let mut out = String::new();
    attempt.write(0, &mut out);
    out.push('\n');
    out
}

/// One commitment as a skeleton copies it: unjudged, every check unanswered.
fn copied(commitment: &Commitment) -> Json {
    let checks = commitment
        .checks
        .as_slice()
        .iter()
        .map(|check| {
            Json::Object(vec![
                ("id", Json::text(check.id.as_str())),
                (
                    "names",
                    Json::List(
                        check
                            .names
                            .as_slice()
                            .iter()
                            .map(|named| Json::text(named.as_str()))
                            .collect(),
                    ),
                ),
                ("question", Json::text(&check.question)),
                ("answer", Json::Null),
                ("account", Json::Null),
                ("metBy", Json::List(Vec::new())),
            ])
        })
        .collect();
    Json::Object(vec![
        ("name", Json::text(commitment.name.as_str())),
        ("version", Json::Text(commitment.version.to_string())),
        (
            "specification",
            Json::text(commitment.specification.as_str()),
        ),
        ("tasks", Json::text(commitment.tasks.as_str())),
        ("applies", Json::Null),
        ("reason", Json::Null),
        ("checks", Json::List(checks)),
    ])
}

/// Verifies a stage's history, its seals, and its current attempt, and returns that attempt.
///
/// Nothing in a sealed attempt is read but its bytes, so an attempt abandoned out of shape when it
/// was sealed is kept as it was.
pub fn check_history(stage: Stage, history: &History) -> Result<Attempt, NonEmpty<RecordFault>> {
    let (number, bytes) = &history.current;
    let attempt = parse_attempt(stage, *number, bytes)?;
    match NonEmpty::new(seal_faults(&attempt, history)) {
        None => Ok(attempt),
        Some(faults) => Err(faults),
    }
}

/// Every way the current attempt's seals fail to match the earlier attempts' bytes.
fn seal_faults(attempt: &Attempt, history: &History) -> Vec<RecordFault> {
    let found: BTreeMap<AttemptNumber, ContentDigest> = history
        .earlier
        .iter()
        .map(|(number, bytes)| (*number, ContentDigest::of(bytes)))
        .collect();
    let recorded: BTreeMap<AttemptNumber, &ContentDigest> = attempt
        .sealed
        .iter()
        .map(|(number, digest)| (*number, digest))
        .collect();
    let seal = |sealed: AttemptNumber, problem: SealFault| RecordFault::Seal {
        attempt: attempt.number,
        sealed,
        problem,
    };
    let mut faults = Vec::new();
    for (sealed, found) in &found {
        match recorded.get(sealed) {
            None => faults.push(seal(*sealed, SealFault::Missing)),
            Some(recorded) if *recorded != found => faults.push(seal(
                *sealed,
                SealFault::Mismatch {
                    recorded: (*recorded).clone(),
                    found: found.clone(),
                },
            )),
            Some(_) => {}
        }
    }
    for sealed in recorded.keys() {
        if !found.contains_key(sealed) {
            faults.push(seal(*sealed, SealFault::Extra));
        }
    }
    faults
}

/// The current attempt of a stage, as far as it can be read.
enum Current {
    /// The stage has no attempt.
    None,
    /// The files are not a history, or the current attempt does not parse.
    Broken(NonEmpty<RecordFault>),
    /// The current attempt, and every way its seals fail.
    Read {
        attempt: Box<Attempt>,
        seals: Vec<RecordFault>,
    },
}

/// One stage's assessment of these inputs, by the design's ten rules in order.
///
/// The first rule that holds decides the verdict. Every finding of that rule is in the verdict, and
/// every finding of a later rule that can still be read is in [`Assessment::later`], so one pass
/// shows everything wrong. No clock is read, and nothing is counted or kept.
pub fn assess(stage: Stage, inputs: &Inputs) -> Assessment {
    let differs = inputs.working_tree_differs.clone();
    let names: Vec<CommitmentName> = inputs.held.0.keys().cloned().collect();
    let undetermined = |verdict: Verdict, later: Vec<Finding>| Assessment {
        verdict,
        later,
        outcomes: names.iter().cloned().map(|name| (name, None)).collect(),
        differs: differs.clone(),
    };
    let none_required = |basis: Basis| Assessment {
        verdict: Verdict::NoneRequired(basis),
        later: Vec::new(),
        outcomes: Vec::new(),
        differs: differs.clone(),
    };

    // Rules 1 and 2, for the basis.
    let base = match &inputs.basis {
        Err(fault) => {
            return undetermined(
                Verdict::Unverifiable(NonEmpty::one(Unverifiable::Base(fault.clone()))),
                Vec::new(),
            )
        }
        // No revision was read, so no commitment can be trusted to be one: a basis of nowhere
        // beside commitments is refused rather than read as needing none.
        Ok(Basis::NoneAnywhere { why }) if !inputs.held.is_empty() => {
            return undetermined(
                Verdict::Unverifiable(NonEmpty::one(Unverifiable::Base(why.clone()))),
                Vec::new(),
            )
        }
        Ok(basis @ Basis::NoneAnywhere { .. }) => return none_required(basis.clone()),
        Ok(Basis::Trusted(base)) => base,
    };
    if inputs.held.is_empty() {
        return none_required(Basis::Trusted(base.clone()));
    }

    let mut available: BTreeMap<&CommitmentName, &Commitment> = BTreeMap::new();
    let mut unavailable = Vec::new();
    for (name, held) in &inputs.held.0 {
        match held {
            Ok(commitment) => {
                available.insert(name, commitment);
            }
            Err(cause) => unavailable.push((name.clone(), cause.clone())),
        }
    }
    let unavailable_findings = || -> Vec<Finding> {
        unavailable
            .iter()
            .map(|(name, cause)| Finding::Unavailable(name.clone(), cause.clone()))
            .collect()
    };

    let current = match &inputs.history {
        Err(faults) => Current::Broken(faults.clone()),
        Ok(None) => Current::None,
        Ok(Some(history)) => {
            let (number, bytes) = &history.current;
            match parse_attempt(stage, *number, bytes) {
                Err(faults) => Current::Broken(faults),
                Ok(attempt) => Current::Read {
                    seals: seal_faults(&attempt, history),
                    attempt: Box::new(attempt),
                },
            }
        }
    };

    let (attempt, seals) = match current {
        // Rules 3 and 4.
        Current::None => {
            if let Some(unavailable) = NonEmpty::new(unavailable) {
                return undetermined(Verdict::Unavailable(unavailable), Vec::new());
            }
            return Assessment {
                verdict: Verdict::NotEvaluated,
                later: Vec::new(),
                outcomes: names
                    .iter()
                    .cloned()
                    .map(|name| (name, Some(Outcome::NotEvaluated)))
                    .collect(),
                differs,
            };
        }
        // Rules 3 and 5, where nothing later can be read.
        Current::Broken(faults) => {
            let malformed: Vec<Finding> = faults
                .as_slice()
                .iter()
                .cloned()
                .map(Finding::Malformed)
                .collect();
            if let Some(unavailable) = NonEmpty::new(unavailable.clone()) {
                return undetermined(Verdict::Unavailable(unavailable), malformed);
            }
            return undetermined(Verdict::Malformed(faults), Vec::new());
        }
        Current::Read { attempt, seals } => (attempt, seals),
    };

    let (unverifiable, untrusted) = provenance(stage, inputs, base, &attempt);
    let stale = staleness(stage, inputs, &available, &attempt);
    let mut gaps = Vec::new();
    let mut shortfalls = Vec::new();
    for evaluation in &attempt.commitments {
        if inputs.held.get(&evaluation.name).is_some() {
            gaps.extend(gaps_of(evaluation));
            shortfalls.extend(shortfalls_of(stage, &inputs.units, evaluation));
        }
    }
    if attempt.since == Since::Unwritten {
        gaps.push(Gap::SinceUnwritten {
            attempt: attempt.number,
        });
    }

    let malformed_findings = seals.iter().cloned().map(Finding::Malformed);
    let untrusted_findings = untrusted.iter().cloned().map(Finding::Untrusted);
    let stale_findings = stale.iter().cloned().map(Finding::Stale);
    let gap_findings = gaps.iter().cloned().map(Finding::Incomplete);
    let shortfall_findings = shortfalls.iter().cloned().map(Finding::Unmet);

    // Rule 1, for what the attempt needs read.
    if let Some(unverifiable) = NonEmpty::new(unverifiable) {
        let later = unavailable_findings()
            .into_iter()
            .chain(malformed_findings)
            .chain(untrusted_findings)
            .chain(stale_findings)
            .chain(gap_findings)
            .chain(shortfall_findings)
            .collect();
        return undetermined(Verdict::Unverifiable(unverifiable), later);
    }
    // Rule 3.
    if let Some(unavailable) = NonEmpty::new(unavailable.clone()) {
        let later = malformed_findings
            .chain(untrusted_findings)
            .chain(stale_findings)
            .chain(gap_findings)
            .chain(shortfall_findings)
            .collect();
        return undetermined(Verdict::Unavailable(unavailable), later);
    }
    // Rule 5, for the seals.
    if let Some(seals) = NonEmpty::new(seals.clone()) {
        let later = untrusted_findings
            .chain(stale_findings)
            .chain(gap_findings)
            .chain(shortfall_findings)
            .collect();
        return undetermined(Verdict::Malformed(seals), later);
    }
    // Rule 6.
    if let Some(untrusted) = NonEmpty::new(untrusted.clone()) {
        let later = stale_findings
            .chain(gap_findings)
            .chain(shortfall_findings)
            .collect();
        return undetermined(Verdict::Untrusted(untrusted), later);
    }

    // From here every outcome is derived.
    let whole: Vec<&Staleness> = stale
        .iter()
        .filter(|staleness| {
            matches!(
                staleness,
                Staleness::Document { .. } | Staleness::Implementation { .. }
            )
        })
        .collect();
    let outcomes: Vec<(CommitmentName, Option<Outcome>)> = names
        .iter()
        .map(|name| {
            let outcome = match attempt.commitments.iter().find(|held| &held.name == name) {
                None => Outcome::NotEvaluated,
                Some(evaluation) => {
                    let was = answered(stage, &inputs.units, evaluation);
                    let why: Vec<Staleness> = whole
                        .iter()
                        .copied()
                        .chain(stale.iter().filter(|staleness| {
                            matches!(staleness, Staleness::Changed { commitment, .. } if commitment == name)
                        }))
                        .cloned()
                        .collect();
                    match NonEmpty::new(why) {
                        None => was.into(),
                        Some(why) => Outcome::Stale { was, why },
                    }
                }
            };
            (name.clone(), Some(outcome))
        })
        .collect();
    let assessment = |verdict: Verdict, later: Vec<Finding>| Assessment {
        verdict,
        later,
        outcomes: outcomes.clone(),
        differs: differs.clone(),
    };

    // Rules 7 to 10.
    if let Some(stale) = NonEmpty::new(stale.clone()) {
        let later = gap_findings.chain(shortfall_findings).collect();
        return assessment(Verdict::Stale(stale), later);
    }
    if let Some(gaps) = NonEmpty::new(gaps.clone()) {
        return assessment(Verdict::Incomplete(gaps), shortfall_findings.collect());
    }
    if let Some(shortfalls) = NonEmpty::new(shortfalls.clone()) {
        return assessment(Verdict::Unmet(shortfalls), Vec::new());
    }
    let count = |wanted: fn(&Outcome) -> bool| {
        outcomes
            .iter()
            .filter(|(_, outcome)| outcome.as_ref().is_some_and(wanted))
            .count()
    };
    let met = count(|outcome| matches!(outcome, Outcome::Met));
    let not_applicable = count(|outcome| matches!(outcome, Outcome::NotApplicable(_)));
    assessment(
        Verdict::Eligible {
            met,
            not_applicable,
        },
        Vec::new(),
    )
}

impl From<Answered> for Outcome {
    fn from(answered: Answered) -> Self {
        match answered {
            Answered::NotApplicable(reason) => Self::NotApplicable(reason),
            Answered::Incomplete(gaps) => Self::Incomplete(gaps),
            Answered::Unmet(shortfalls) => Self::Unmet(shortfalls),
            Answered::Met => Self::Met,
        }
    }
}

/// Rule 1's findings for what the attempt needs read, and rule 6's: whether its revision is the
/// trusted base's history, and whether its copies are what Git holds there.
fn provenance(
    stage: Stage,
    inputs: &Inputs,
    base: &TrustedBase,
    attempt: &Attempt,
) -> (Vec<Unverifiable>, Vec<Provenance>) {
    let mut unverifiable = Vec::new();
    let mut untrusted = Vec::new();
    // Outside the base's history, the attempt is untrusted whatever its revision holds, so what
    // could not be read there is moot rather than a reason the verdict could not be determined.
    let outside = matches!(inputs.ancestry, Some(Ok(false)));
    match &inputs.ancestry {
        Some(Ok(true)) | None => {}
        Some(Ok(false)) => untrusted.push(Provenance::NotAnAncestor {
            pinned: attempt.trusted.clone(),
            base: base.clone(),
        }),
        Some(Err(fault)) => unverifiable.push(Unverifiable::Ancestry(fault.clone())),
    }
    match &inputs.at_attempt {
        Some(Ok(then)) => untrusted.extend(copies(attempt, then)),
        Some(Err(fault)) if !outside => {
            unverifiable.push(Unverifiable::AttemptRevision(fault.clone()));
        }
        Some(Err(_)) | None => {}
    }
    if inputs.ancestry.is_none() || inputs.at_attempt.is_none() {
        unverifiable.push(Unverifiable::ProvenanceUnread);
    }
    if stage == Stage::Archive {
        match &inputs.implementation {
            Some(Ok(_)) => {}
            Some(Err(fault)) => unverifiable.push(Unverifiable::Implementation(fault.clone())),
            None => unverifiable.push(Unverifiable::ImplementationUnread),
        }
    }
    (unverifiable, untrusted)
}

/// Every way the attempt's copies differ from the commitments at its revision.
fn copies(attempt: &Attempt, then: &Held) -> Vec<Provenance> {
    let mut found = Vec::new();
    for evaluation in &attempt.commitments {
        let commitment = evaluation.name.clone();
        match then.get(&evaluation.name) {
            None => found.push(Provenance::NotAtItsRevision { commitment }),
            Some(Err(_)) => found.push(Provenance::UnavailableAtItsRevision { commitment }),
            Some(Ok(held)) if !is_copy_of(evaluation, held) => {
                found.push(Provenance::CopyDiffers { commitment });
            }
            Some(Ok(_)) => {}
        }
    }
    for name in then.0.keys() {
        if !attempt
            .commitments
            .iter()
            .any(|evaluation| &evaluation.name == name)
        {
            found.push(Provenance::OmittedAtItsRevision {
                commitment: name.clone(),
            });
        }
    }
    found
}

/// Whether the attempt's copy is exactly the commitment: its version, fingerprints, and every
/// check's identifier, question, and named units, in order.
fn is_copy_of(evaluation: &Evaluation, commitment: &Commitment) -> bool {
    let checks = commitment.checks.as_slice();
    evaluation.version == commitment.version
        && evaluation.specification == commitment.specification
        && evaluation.tasks == commitment.tasks
        && evaluation.checks.len() == checks.len()
        && evaluation.checks.iter().zip(checks).all(|(copied, check)| {
            copied.id == check.id
                && copied.question == check.question
                && copied.names.as_slice() == check.names.as_slice()
        })
}

/// Rule 7's findings: every way the attempt was asked of other commitments, documents, or, at the
/// archive stage, implementation than the gate holds it to now.
fn staleness(
    stage: Stage,
    inputs: &Inputs,
    available: &BTreeMap<&CommitmentName, &Commitment>,
    attempt: &Attempt,
) -> Vec<Staleness> {
    let mut found = Vec::new();
    for (name, commitment) in available {
        match attempt
            .commitments
            .iter()
            .find(|evaluation| &evaluation.name == *name)
        {
            None => found.push(Staleness::Gained {
                commitment: (*name).clone(),
            }),
            Some(evaluation)
                if evaluation.version != commitment.version
                    || evaluation.specification != commitment.specification
                    || evaluation.tasks != commitment.tasks =>
            {
                found.push(Staleness::Changed {
                    commitment: (*name).clone(),
                    was: evaluation.version,
                    now: commitment.version,
                });
            }
            Some(_) => {}
        }
    }
    for evaluation in &attempt.commitments {
        if inputs.held.get(&evaluation.name).is_none() {
            found.push(Staleness::Withdrawn {
                commitment: evaluation.name.clone(),
            });
        }
    }
    for document in ChangeDocument::ALL {
        let was = attempt.evaluated.documents.0.get(&document);
        let now = inputs.documents.0.get(&document);
        if was != now {
            found.push(Staleness::Document {
                document,
                was: was.cloned(),
                now: now.cloned(),
            });
        }
    }
    if stage == Stage::Archive {
        if let Some(Ok(now)) = &inputs.implementation {
            let was = &attempt.evaluated.implementation;
            if was.digest != now.digest {
                found.push(Staleness::Implementation {
                    was: was.clone(),
                    now: now.clone(),
                });
            }
        }
    }
    found
}

/// What a commitment's answers give, apart from freshness.
fn answered(stage: Stage, units: &ChangeUnits, evaluation: &Evaluation) -> Answered {
    if let Judgment::DoesNotApply { reason } = &evaluation.judgment {
        return Answered::NotApplicable(reason.clone());
    }
    if let Some(gaps) = NonEmpty::new(gaps_of(evaluation)) {
        return Answered::Incomplete(gaps);
    }
    match NonEmpty::new(shortfalls_of(stage, units, evaluation)) {
        Some(shortfalls) => Answered::Unmet(shortfalls),
        None => Answered::Met,
    }
}

/// What one commitment leaves unanswered.
fn gaps_of(evaluation: &Evaluation) -> Vec<Gap> {
    let commitment = || evaluation.name.clone();
    match &evaluation.judgment {
        Judgment::Unjudged => vec![Gap::Unjudged {
            commitment: commitment(),
        }],
        Judgment::DoesNotApply { .. } => Vec::new(),
        Judgment::Applies { answers, .. } => {
            let mut gaps: Vec<Gap> = evaluation
                .checks
                .iter()
                .zip(answers)
                .filter(|(_, answer)| matches!(answer, Answer::Unanswered))
                .map(|(check, _)| Gap::Unanswered {
                    commitment: commitment(),
                    check: check.id.clone(),
                })
                .collect();
            if answers
                .iter()
                .all(|answer| matches!(answer, Answer::NotApplicable { .. }))
            {
                gaps.push(Gap::EveryCheckNotApplicable {
                    commitment: commitment(),
                });
            }
            gaps
        }
    }
}

/// What one commitment that applies answers no, or names as meeting a check and does not.
fn shortfalls_of(stage: Stage, units: &ChangeUnits, evaluation: &Evaluation) -> Vec<Shortfall> {
    let Judgment::Applies { answers, .. } = &evaluation.judgment else {
        return Vec::new();
    };
    let mut shortfalls = Vec::new();
    for (check, answer) in evaluation.checks.iter().zip(answers) {
        match answer {
            Answer::No { missing } => shortfalls.push(Shortfall::No {
                commitment: evaluation.name.clone(),
                check: check.id.clone(),
                missing: missing.clone(),
            }),
            Answer::Yes { met_by, .. } => {
                for unit in met_by.as_slice() {
                    if let Some(problem) = unit_problem(stage, units, unit) {
                        shortfalls.push(Shortfall::Names {
                            commitment: evaluation.name.clone(),
                            check: check.id.clone(),
                            unit: unit.clone(),
                            problem,
                        });
                    }
                }
            }
            Answer::Unanswered | Answer::NotApplicable { .. } => {}
        }
    }
    shortfalls
}

/// Why a unit a yes names does not meet the check, if it does not.
fn unit_problem(stage: Stage, units: &ChangeUnits, unit: &UnitId) -> Option<UnitProblem> {
    let task = units.tasks.get(unit);
    if task.is_none() && !units.units.contains(unit) {
        return Some(UnitProblem::Absent);
    }
    if units.removed.contains(unit) {
        return Some(UnitProblem::Removed);
    }
    match task {
        Some(StepState::Dropped) => Some(UnitProblem::Dropped),
        Some(state) if stage == Stage::Archive && *state != StepState::Done => {
            Some(UnitProblem::NotDone(*state))
        }
        _ => None,
    }
}

/// The implementation fingerprint of the repository `working` is in, as `htmlspec-tree/v1`
/// defines it: Git's view of the working tree, the content `git add -A` would stage, read without
/// writing anything to the repository.
///
/// **What is covered:** every path the index lists, and every path Git neither tracks nor ignores,
/// from the repository's top level, as `git ls-files --cached --others --exclude-standard` lists
/// them, except the project's changes, accepted specifications, and runbook adoption marker where
/// the project lies inside that repository. An untracked directory that is a repository of its own,
/// which Git lists by its name alone, is passed over, because `git add` would record no file of it.
///
/// **How each is read**, so two machines holding the same content compute the same digest whatever
/// their end-of-line, filter, or file-mode settings:
///
/// - a regular file as the object `git hash-object --stdin-paths` names for it, which applies the
///   path's clean filters, end-of-line conversion and LFS's among them, and as `file` or
///   `executable` by the mode Git would record: the file system's execute bit where `core.fileMode`
///   trusts it, and otherwise the index's mode for a tracked path and no execute bit for an
///   untracked one;
/// - an entry outside a sparse checkout as the index holds it, its object and its mode;
/// - a symbolic link as the `sha256` of its target text, never followed, which is the text Git
///   stores for it;
/// - a submodule as the commit the index records;
/// - and a tracked path missing from the working tree, or now a directory, as absent.
///
/// The digest is `sha256` over one line per path, in byte order: the path, a NUL, the kind, a NUL,
/// the content as above in hexadecimal, empty for an absent path, and a newline. An unmerged path
/// refuses the fingerprint. However many paths there are, it starts six `git` processes at most.
pub fn implementation(
    git: &Git,
    working: &Path,
    project: &ProjectRoot,
) -> Result<Implementation, FingerprintFault> {
    let top = git.top_level(working).map_err(FingerprintFault::Git)?;
    let excluded = Exclusions::of(&top, project)?;
    let tracked: Vec<IndexEntry> = git
        .index_paths(&top)
        .map_err(FingerprintFault::Git)?
        .into_iter()
        .filter(|entry| !excluded.covers(&entry.path))
        .collect();

    let mut unmerged: Vec<String> = tracked
        .iter()
        .filter(|entry| entry.stage != 0)
        .map(|entry| String::from_utf8_lossy(&entry.path).into_owned())
        .collect();
    unmerged.sort();
    unmerged.dedup();
    if let Some(unmerged) = NonEmpty::new(unmerged) {
        return Err(FingerprintFault::Unmerged(unmerged));
    }

    let untracked = untracked_covered(git, &top, &excluded)?;
    let trusts_bit = git
        .trusts_executable_bit(&top)
        .map_err(FingerprintFault::Git)?;
    let mut covered: BTreeMap<Vec<u8>, Covered> = BTreeMap::new();
    for entry in &tracked {
        covered.insert(entry.path.clone(), read_tracked(&top, entry, trusts_bit)?);
    }
    for path in untracked {
        if let Some(found) = read_untracked(&top, &path, trusts_bit)? {
            covered.insert(path, found);
        }
    }

    let to_hash: Vec<Vec<u8>> = covered
        .iter()
        .filter(|(_, found)| matches!(found, Covered::Hashed { .. }))
        .map(|(path, _)| path.clone())
        .collect();
    let hashed: BTreeMap<Vec<u8>, ObjectName> = to_hash
        .iter()
        .cloned()
        .zip(
            git.hash_paths(&top, &to_hash)
                .map_err(FingerprintFault::Git)?,
        )
        .collect();
    let stored_links: Vec<ObjectName> = covered
        .values()
        .filter_map(|found| match found {
            Covered::StoredLink(object) => Some(object.clone()),
            _ => None,
        })
        .collect();
    let targets: BTreeMap<ObjectName, Vec<u8>> = stored_links
        .iter()
        .cloned()
        .zip(
            git.read_objects(&top, &stored_links)
                .map_err(FingerprintFault::Git)?,
        )
        .collect();

    let mut lines = Vec::new();
    for (path, found) in &covered {
        let (kind, content) = match found {
            Covered::Hashed { executable } => (
                file_kind(*executable),
                hashed.get(path).map(|object| object.as_str().to_owned()),
            ),
            Covered::Stored { executable, object } => {
                (file_kind(*executable), Some(object.as_str().to_owned()))
            }
            Covered::Link(target) => ("link", Some(htmlspec_assets::sha256_hex(target))),
            // Looked up rather than taken, because two links with one target are one object.
            Covered::StoredLink(object) => (
                "link",
                targets
                    .get(object)
                    .map(|target| htmlspec_assets::sha256_hex(target)),
            ),
            Covered::Submodule(object) => ("submodule", Some(object.as_str().to_owned())),
            Covered::Absent => ("absent", Some(String::new())),
        };
        let content = content.ok_or_else(|| FingerprintFault::Unreadable {
            path: String::from_utf8_lossy(path).into_owned(),
            error: String::from("`git` gave no object for it"),
        })?;
        lines.extend_from_slice(path);
        lines.push(0);
        lines.extend_from_slice(kind.as_bytes());
        lines.push(0);
        lines.extend_from_slice(content.as_bytes());
        lines.push(b'\n');
    }
    Ok(Implementation {
        digest: ContentDigest::of(&lines),
        paths: covered.len(),
    })
}

/// Whether the repository `working` is in holds a file the implementation fingerprint covers that
/// Git does not track: what makes HEAD alone not the content an attempt evaluated, beside a tracked
/// file that differs from it.
pub fn holds_untracked_covered(
    git: &Git,
    working: &Path,
    project: &ProjectRoot,
) -> Result<bool, FingerprintFault> {
    let top = git.top_level(working).map_err(FingerprintFault::Git)?;
    let excluded = Exclusions::of(&top, project)?;
    Ok(!untracked_covered(git, &top, &excluded)?.is_empty())
}

/// Every path Git neither tracks nor ignores outside the exclusions, but a repository of its own,
/// which Git lists by its name and a trailing `/`.
fn untracked_covered(
    git: &Git,
    top: &Path,
    excluded: &Exclusions,
) -> Result<Vec<Vec<u8>>, FingerprintFault> {
    Ok(git
        .untracked_paths(top)
        .map_err(FingerprintFault::Git)?
        .into_iter()
        .filter(|path| !path.ends_with(b"/") && !excluded.covers(path))
        .collect())
}

/// One path the fingerprint covers, as Git would record it, before its content is named.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Covered {
    /// A regular file in the working tree, its object to be named by `git hash-object`.
    Hashed {
        /// Whether Git would record it as executable.
        executable: bool,
    },
    /// A regular file outside a sparse checkout, as the index holds it.
    Stored {
        /// Whether the index records it as executable.
        executable: bool,
        /// The index's object.
        object: ObjectName,
    },
    /// A symbolic link in the working tree, by its target text.
    Link(Vec<u8>),
    /// A symbolic link outside a sparse checkout, whose target text is the index's object.
    StoredLink(ObjectName),
    /// A submodule, by the commit the index records.
    Submodule(ObjectName),
    /// A tracked path the working tree no longer holds as a file or a link.
    Absent,
}

/// A regular file's kind, by whether Git records it as executable.
const fn file_kind(executable: bool) -> &'static str {
    if executable {
        "executable"
    } else {
        "file"
    }
}

/// The repository-relative paths the implementation fingerprint does not cover.
///
/// The three places the archive sequence writes after the evaluation, or whose content is
/// fingerprinted already, of this project only: where the project is not inside the repository,
/// under `--store`, nothing is excluded.
struct Exclusions {
    directories: Vec<Vec<u8>>,
    files: Vec<Vec<u8>>,
}

impl Exclusions {
    fn of(top: &Path, project: &ProjectRoot) -> Result<Self, FingerprintFault> {
        let canonical = |path: &Path| {
            std::fs::canonicalize(path).map_err(|error| FingerprintFault::Unreadable {
                path: path.display().to_string(),
                error: error.to_string(),
            })
        };
        let top = canonical(top)?;
        let root = canonical(project.path())?;
        let Ok(within) = root.strip_prefix(&top) else {
            return Ok(Self {
                directories: Vec::new(),
                files: Vec::new(),
            });
        };
        let relative = |place: PathBuf| -> Vec<u8> {
            let beneath = place
                .strip_prefix(project.path())
                .map(Path::to_path_buf)
                .unwrap_or(place);
            let joined = within.join(beneath);
            let mut bytes = bytes_of(&joined);
            // A path Git prints separates its components with `/` on every platform.
            if std::path::MAIN_SEPARATOR != '/' {
                for byte in &mut bytes {
                    if *byte == std::path::MAIN_SEPARATOR as u8 {
                        *byte = b'/';
                    }
                }
            }
            bytes
        };
        let directory = |place: PathBuf| {
            let mut bytes = relative(place);
            bytes.push(b'/');
            bytes
        };
        Ok(Self {
            directories: vec![directory(project.changes()), directory(project.specs())],
            files: vec![relative(project.runbook_releases())],
        })
    }

    fn covers(&self, path: &[u8]) -> bool {
        self.directories
            .iter()
            .any(|directory| path.starts_with(directory))
            || self.files.iter().any(|file| path == file.as_slice())
    }

    /// The excluded paths as repository-relative strings, each directory with its trailing `/`,
    /// which is what [`Git::modified`] takes, so whether a tracked file differs from HEAD is asked
    /// of exactly the paths the fingerprint covers.
    fn as_strings(&self) -> Vec<String> {
        self.directories
            .iter()
            .chain(&self.files)
            .map(|path| String::from_utf8_lossy(path).into_owned())
            .collect()
    }
}

/// What the working tree holds at a path: nothing, a directory, a link and its target, or a regular
/// file and whether its execute bit is set.
enum OnDisk {
    /// Nothing, or a path through something that is not a directory.
    Nothing,
    /// A directory.
    Directory,
    /// A symbolic link, with its target text.
    Link(Vec<u8>),
    /// A regular file, and whether the file system sets its execute bit.
    File {
        /// The execute bit.
        executable: bool,
    },
}

/// What the working tree holds at the repository-relative `relative`, never following a link.
///
/// Anything but a file, a link, or a directory refuses the fingerprint, naming the path.
fn on_disk(top: &Path, relative: &[u8]) -> Result<OnDisk, FingerprintFault> {
    let path = top.join(crate::git::path_of(relative));
    let unreadable = |error: std::io::Error| FingerprintFault::Unreadable {
        path: String::from_utf8_lossy(relative).into_owned(),
        error: error.to_string(),
    };
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(OnDisk::Nothing)
        }
        Err(error) => return Err(unreadable(error)),
    };
    let kind = metadata.file_type();
    if kind.is_symlink() {
        let target = std::fs::read_link(&path).map_err(unreadable)?;
        return Ok(OnDisk::Link(bytes_of(&target)));
    }
    if kind.is_dir() {
        return Ok(OnDisk::Directory);
    }
    if !kind.is_file() {
        return Err(unreadable(std::io::Error::other(
            "it is neither a file, a link, nor a directory",
        )));
    }
    Ok(OnDisk::File {
        executable: is_executable(&metadata),
    })
}

/// One tracked path as Git would record it from the working tree.
///
/// A submodule is the commit the index records, and an entry outside a sparse checkout is the
/// index's object and mode, because the working tree holds nothing Git reads for it. Otherwise the
/// working tree decides: a link by its target, a regular file by its content and, where
/// `trusts_bit`, its execute bit, or else the index's mode, as `git add` keeps it under
/// `core.fileMode=false`; and nothing, or a directory where the file was, as absent.
fn read_tracked(
    top: &Path,
    entry: &IndexEntry,
    trusts_bit: bool,
) -> Result<Covered, FingerprintFault> {
    const SUBMODULE: u32 = 0o160_000;
    const LINK: u32 = 0o120_000;
    const EXECUTABLE: u32 = 0o100_755;
    if entry.mode == SUBMODULE {
        return Ok(Covered::Submodule(entry.object.clone()));
    }
    if entry.skip_worktree {
        return Ok(if entry.mode == LINK {
            Covered::StoredLink(entry.object.clone())
        } else {
            Covered::Stored {
                executable: entry.mode == EXECUTABLE,
                object: entry.object.clone(),
            }
        });
    }
    Ok(match on_disk(top, &entry.path)? {
        OnDisk::Nothing | OnDisk::Directory => Covered::Absent,
        OnDisk::Link(target) => Covered::Link(target),
        OnDisk::File { executable } => Covered::Hashed {
            executable: if trusts_bit {
                executable
            } else {
                entry.mode == EXECUTABLE
            },
        },
    })
}

/// One untracked path as `git add` would record it, or none where it is gone since Git listed it.
///
/// A regular file is executable only where `trusts_bit`: under `core.fileMode=false`, Git records a
/// new file without its execute bit.
fn read_untracked(
    top: &Path,
    path: &[u8],
    trusts_bit: bool,
) -> Result<Option<Covered>, FingerprintFault> {
    Ok(match on_disk(top, path)? {
        OnDisk::Nothing | OnDisk::Directory => None,
        OnDisk::Link(target) => Some(Covered::Link(target)),
        OnDisk::File { executable } => Some(Covered::Hashed {
            executable: trusts_bit && executable,
        }),
    })
}

/// A path's bytes, as this platform names it.
fn bytes_of(path: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        path.to_string_lossy().into_owned().into_bytes()
    }
}

/// Whether a file's execute bit is set, on a platform that has one.
fn is_executable(metadata: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        false
    }
}

#[cfg(test)]
mod tests {
    //! The model's tests, on constructed values and with no repository.
    //!
    //! Each row of the design's transition table, each of the ten rules of "Outcomes and the
    //! verdict", their order, and each of the six outcomes has a test here, and each negative
    //! shape of an attempt and each seal check has one too. None of them is evidence that an agent
    //! detects anything: they hold the program to what it can check, an attempt's structure, its
    //! freshness, its provenance, and its history.

    use super::*;
    use serde_json::{json, Value};

    fn name(text: &str) -> CommitmentName {
        CommitmentName::parse(text).expect("a commitment name")
    }

    fn unit(text: &str) -> UnitId {
        UnitId::parse(text).expect("a unit identifier")
    }

    fn account(text: &str) -> Account {
        Account::parse(text).expect("an account")
    }

    fn digest(text: &str) -> ContentDigest {
        ContentDigest::of(text.as_bytes())
    }

    fn version(text: &str) -> RunbookVersion {
        RunbookVersion::parse(text).expect("a version")
    }

    fn object(fill: char) -> ObjectName {
        ObjectName::parse(&fill.to_string().repeat(40)).expect("an object name")
    }

    fn number(n: u32) -> AttemptNumber {
        AttemptNumber::new(n).expect("a number above zero")
    }

    fn base(fill: char) -> TrustedBase {
        TrustedBase {
            named: String::from("origin/HEAD"),
            revision: Revision::assumed(object(fill)),
        }
    }

    fn checks(list: &[(&str, &str, &[&str])]) -> NonEmpty<Check> {
        NonEmpty::new(
            list.iter()
                .map(|(id, question, names)| Check {
                    id: unit(id),
                    question: (*question).to_owned(),
                    names: NonEmpty::new(names.iter().map(|named| unit(named)).collect())
                        .expect("a check names something"),
                })
                .collect(),
        )
        .expect("a commitment holds a check")
    }

    /// The note's security commitment, at 0.1.0, with two of its checks.
    fn security() -> Commitment {
        Commitment {
            name: name("security"),
            version: version("0.1.0"),
            specification: digest("security's specification"),
            tasks: digest("security's tasks"),
            checks: checks(&[
                (
                    "check-the-principal-is-named",
                    "Is the authorized principal named?",
                    &["req-name-who-may-act"],
                ),
                (
                    "check-refusals-are-tested",
                    "Are unauthorized requests covered by tests?",
                    &["req-test-the-refused-request"],
                ),
            ]),
        }
    }

    /// A second commitment, with one check.
    fn telemetry() -> Commitment {
        Commitment {
            name: name("telemetry"),
            version: version("0.1.0"),
            specification: digest("telemetry's specification"),
            tasks: digest("telemetry's tasks"),
            checks: checks(&[(
                "check-the-operation-emits-a-metric",
                "Does each new operation emit a metric?",
                &["req-measure-each-operation"],
            )]),
        }
    }

    /// One change, at one stage, against one trusted base, as the boundary would read it.
    pub(super) struct World {
        pub(super) stage: Stage,
        pub(super) base: TrustedBase,
        /// The commitments the trusted base holds now.
        pub(super) held: Vec<Commitment>,
        /// The commitments at the revision the attempt was written against, which it copies.
        pub(super) then: Vec<Commitment>,
        pub(super) documents: ChangeDocuments,
        pub(super) implementation: Implementation,
        pub(super) units: ChangeUnits,
    }

    impl World {
        pub(super) fn new(stage: Stage) -> Self {
            let tasks: BTreeMap<UnitId, StepState> = [
                ("task-1-1", StepState::Todo),
                ("task-1-2", StepState::Done),
                ("task-1-3", StepState::Dropped),
            ]
            .into_iter()
            .map(|(id, state)| (unit(id), state))
            .collect();
            let mut units: BTreeSet<UnitId> = tasks.keys().cloned().collect();
            units.extend(["decision-the-store", "req-withdrawn"].map(unit));
            Self {
                stage,
                base: base('a'),
                held: vec![security(), telemetry()],
                then: vec![security(), telemetry()],
                documents: ChangeDocuments(
                    [
                        (ChangeDocument::Proposal, digest("the proposal")),
                        (ChangeDocument::Design, digest("the design")),
                        (ChangeDocument::Tasks, digest("the tasks")),
                    ]
                    .into_iter()
                    .collect(),
                ),
                implementation: Implementation {
                    digest: digest("the tree"),
                    paths: 12,
                },
                units: ChangeUnits {
                    units,
                    tasks,
                    removed: [unit("req-withdrawn")].into_iter().collect(),
                },
            }
        }

        fn evaluated(&self) -> Evaluated {
            Evaluated {
                head: object('b'),
                modified: true,
                implementation: self.implementation.clone(),
                documents: self.documents.clone(),
            }
        }

        /// The skeleton of attempt `n`, sealing `sealed`.
        pub(super) fn skeleton(&self, n: u32, sealed: &[(AttemptNumber, ContentDigest)]) -> String {
            skeleton(
                self.stage,
                number(n),
                sealed,
                &self.base,
                &self.evaluated(),
                &self.then,
            )
        }

        fn held(&self) -> Held {
            Held::new(self.held.iter().cloned().map(Ok))
        }

        fn then(&self) -> Held {
            Held::new(self.then.iter().cloned().map(Ok))
        }

        /// The inputs for these attempt files, numbered from 1, as the boundary reads them.
        pub(super) fn inputs(&self, attempts: &[Vec<u8>]) -> Inputs {
            let read = (!attempts.is_empty()).then_some(());
            Inputs {
                basis: Ok(Basis::Trusted(self.base.clone())),
                held: self.held(),
                working_tree_differs: Vec::new(),
                history: History::new(
                    attempts
                        .iter()
                        .enumerate()
                        .map(|(index, bytes)| {
                            (
                                number(u32::try_from(index + 1).expect("few")),
                                bytes.clone(),
                            )
                        })
                        .collect(),
                ),
                at_attempt: read.map(|()| Ok(self.then())),
                ancestry: read.map(|()| Ok(true)),
                documents: self.documents.clone(),
                implementation: Some(Ok(self.implementation.clone())),
                units: self.units.clone(),
            }
        }

        fn assess(&self, attempts: &[Vec<u8>]) -> Assessment {
            assess(self.stage, &self.inputs(attempts))
        }
    }

    /// The attempt `text` with `change` made to it, as an agent's editor would leave it.
    pub(super) fn edit(text: &str, change: impl FnOnce(&mut Value)) -> Vec<u8> {
        let mut value: Value = serde_json::from_str(text).expect("the attempt is JSON");
        change(&mut value);
        let mut bytes = serde_json::to_vec_pretty(&value).expect("the attempt serializes");
        bytes.push(b'\n');
        bytes
    }

    /// Judges commitment `c` to apply.
    pub(super) fn applies(value: &mut Value, c: usize) {
        value["commitments"][c]["applies"] = json!(true);
    }

    /// Judges commitment `c` not to apply, for `reason`.
    pub(super) fn does_not_apply(value: &mut Value, c: usize, reason: &str) {
        value["commitments"][c]["applies"] = json!(false);
        value["commitments"][c]["reason"] = json!(reason);
    }

    /// Answers check `k` of commitment `c`.
    pub(super) fn answer(
        value: &mut Value,
        c: usize,
        k: usize,
        answer: &str,
        account: &str,
        met_by: &[&str],
    ) {
        let check = &mut value["commitments"][c]["checks"][k];
        check["answer"] = json!(answer);
        check["account"] = json!(account);
        check["metBy"] = json!(met_by);
    }

    /// Every commitment applies and every check is yes, met by the done task.
    pub(super) fn all_yes(value: &mut Value) {
        let commitments = value["commitments"].as_array().map_or(0, Vec::len);
        for c in 0..commitments {
            applies(value, c);
            let checks = value["commitments"][c]["checks"]
                .as_array()
                .map_or(0, Vec::len);
            for k in 0..checks {
                answer(value, c, k, "yes", "Task 1.2 does it.", &["task-1-2"]);
            }
        }
    }

    fn eligible(met: usize, not_applicable: usize) -> Verdict {
        Verdict::Eligible {
            met,
            not_applicable,
        }
    }

    fn outcome(assessment: &Assessment, commitment: &str) -> Option<Outcome> {
        assessment
            .outcomes
            .iter()
            .find(|(held, _)| held.as_str() == commitment)
            .and_then(|(_, outcome)| outcome.clone())
    }

    fn findings<T: Clone>(list: &NonEmpty<T>) -> Vec<T> {
        list.as_slice().to_vec()
    }

    // ---------------------------------------------------------------------------------------
    // The transition table, one test for each row.
    // ---------------------------------------------------------------------------------------

    /// `htmlspec evaluate <change> --stage s`: not evaluated to incomplete. The skeleton holds every
    /// commitment unjudged.
    #[test]
    fn the_first_attempt_moves_not_evaluated_to_incomplete() {
        let world = World::new(Stage::Apply);
        assert_eq!(world.assess(&[]).verdict, Verdict::NotEvaluated);
        let assessment = world.assess(&[world.skeleton(1, &[]).into_bytes()]);
        assert_eq!(
            assessment.verdict,
            Verdict::Incomplete(
                NonEmpty::new(vec![
                    Gap::Unjudged {
                        commitment: name("security")
                    },
                    Gap::Unjudged {
                        commitment: name("telemetry")
                    },
                ])
                .expect("two")
            )
        );
    }

    /// The same, where the stage has an attempt: the command refuses and names `--again`. What
    /// the model gives it is the history's next number, which is never one already taken.
    #[test]
    fn a_stage_with_an_attempt_offers_only_the_next_number() {
        let world = World::new(Stage::Apply);
        let first = world.skeleton(1, &[]).into_bytes();
        let history = History::new(vec![(number(1), first.clone())])
            .expect("a history")
            .expect("one attempt");
        let Sealing { next, seals } = history.seal_next(Stage::Apply).expect("a number follows 1");
        assert_eq!(next, number(2));
        assert_eq!(seals, vec![(number(1), ContentDigest::of(&first))]);
    }

    /// The same, or `--again`, while the verdict would be unverifiable or unavailable: the command
    /// refuses on the verdict the model gives, and names its cause.
    #[test]
    fn the_verdicts_evaluate_refuses_on_name_their_cause() {
        let world = World::new(Stage::Apply);
        let mut inputs = world.inputs(&[]);
        inputs.basis = Err(GitFault::NoGit);
        inputs.held = Held::default();
        assert_eq!(
            assess(Stage::Apply, &inputs).verdict,
            Verdict::Unverifiable(NonEmpty::one(Unverifiable::Base(GitFault::NoGit)))
        );

        let mut inputs = world.inputs(&[]);
        inputs.held = Held::new([
            Ok(security()),
            Err((name("telemetry"), Unavailable::NoCheck)),
        ]);
        assert_eq!(
            assess(Stage::Apply, &inputs).verdict,
            Verdict::Unavailable(NonEmpty::one((name("telemetry"), Unavailable::NoCheck)))
        );
    }

    /// `--again`: from incomplete, unmet, eligible, stale, or untrusted, the next attempt seals every
    /// earlier one and is incomplete until it is answered. From malformed it refuses, the current
    /// attempt's case and a broken seal's both, as
    /// [`again_refuses_while_an_attempt_is_malformed_or_a_seal_fails`] holds.
    #[test]
    fn again_after_any_verdict_but_malformed_starts_an_incomplete_attempt() {
        let world = World::new(Stage::Apply);
        let skeleton = world.skeleton(1, &[]);
        let starts: Vec<(&str, Vec<u8>)> = vec![
            ("incomplete", skeleton.clone().into_bytes()),
            (
                "unmet",
                edit(&skeleton, |value| {
                    all_yes(value);
                    answer(value, 0, 1, "no", "No task tests a refusal.", &[]);
                }),
            ),
            ("eligible", edit(&skeleton, all_yes)),
        ];
        for (from, first) in starts {
            let history = History::new(vec![(number(1), first.clone())])
                .expect("a history")
                .expect("one attempt");
            let Sealing { next, seals } =
                history.seal_next(Stage::Apply).expect("a number follows 1");
            let second = world.skeleton(next.get(), &seals).into_bytes();
            let assessment = world.assess(&[first, second]);
            assert!(
                matches!(assessment.verdict, Verdict::Incomplete(_)),
                "from {from}: {:?}",
                assessment.verdict
            );
        }

        // Stale and untrusted: the first attempt was asked against other documents, or its copy
        // was edited; the next one is asked afresh.
        let mut earlier = World::new(Stage::Apply);
        earlier
            .documents
            .0
            .insert(ChangeDocument::Design, digest("an earlier design"));
        let stale = edit(&earlier.skeleton(1, &[]), all_yes);
        let untrusted = edit(&skeleton, |value| {
            all_yes(value);
            value["commitments"][0]["checks"]
                .as_array_mut()
                .expect("checks")
                .remove(1);
        });
        for (from, first) in [("stale", stale), ("untrusted", untrusted)] {
            let history = History::new(vec![(number(1), first.clone())])
                .expect("a history")
                .expect("one attempt");
            let Sealing { next, seals } =
                history.seal_next(Stage::Apply).expect("a number follows 1");
            let second = world.skeleton(next.get(), &seals).into_bytes();
            assert!(
                matches!(
                    world.assess(&[first, second]).verdict,
                    Verdict::Incomplete(_)
                ),
                "from {from}"
            );
        }
    }

    /// Review of PR #117: where the current attempt did not parse, nothing checked the seals it
    /// carries, and `--again` sealed every earlier attempt as it stood, an edited one included. Now
    /// `--again` refuses while the current attempt does not parse, naming it to be repaired in
    /// place, and while a seal fails, naming the sealed attempt to be restored; once both are
    /// repaired, it seals.
    #[test]
    fn again_refuses_while_an_attempt_is_malformed_or_a_seal_fails() {
        let world = World::new(Stage::Apply);
        let first = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            answer(value, 0, 1, "no", "No task tests a refusal.", &[]);
        });
        let sealed = [(number(1), ContentDigest::of(&first))];
        let second = world.skeleton(2, &sealed).into_bytes();
        let edited = edit(&String::from_utf8_lossy(&first), all_yes);
        let corrupt = b"{ \"format\": ".to_vec();
        let history = |one: &[u8], two: &[u8]| {
            History::new(vec![(number(1), one.to_vec()), (number(2), two.to_vec())])
                .expect("a history")
                .expect("two attempts")
        };

        // The reviewer's case: attempt 1 edited, and attempt 2 corrupted.
        let refused = history(&edited, &corrupt).seal_next(Stage::Apply);
        assert!(
            matches!(&refused, Err(Unsealable::Current { attempt, .. }) if *attempt == number(2)),
            "{refused:?}"
        );
        // Attempt 2 repaired in place: attempt 1's seal fails, naming it.
        let refused = history(&edited, &second).seal_next(Stage::Apply);
        let Err(Unsealable::Seals(faults)) = &refused else {
            panic!("a broken seal was sealed: {refused:?}");
        };
        assert!(
            faults.as_slice().iter().any(|fault| matches!(
                fault,
                RecordFault::Seal { sealed, problem: SealFault::Mismatch { .. }, .. }
                    if *sealed == number(1)
            )),
            "{faults:?}"
        );
        // A corrupted current attempt alone is refused too, where it used to be sealed as it stood.
        assert!(matches!(
            history(&first, &corrupt).seal_next(Stage::Apply),
            Err(Unsealable::Current { .. })
        ));
        // Both repaired: it seals both attempts as they are.
        assert_eq!(
            history(&first, &second).seal_next(Stage::Apply),
            Ok(Sealing {
                next: number(3),
                seals: vec![
                    (number(1), ContentDigest::of(&first)),
                    (number(2), ContentDigest::of(&second)),
                ],
            })
        );
    }

    /// Answering: incomplete to incomplete, unmet, or eligible, by what the answers say.
    #[test]
    fn answering_moves_incomplete_to_incomplete_unmet_or_eligible() {
        let world = World::new(Stage::Apply);
        let skeleton = world.skeleton(1, &[]);
        let some = edit(&skeleton, |value| {
            applies(value, 0);
            answer(
                value,
                0,
                0,
                "yes",
                "Decision 2 names the administrator.",
                &["decision-the-store"],
            );
        });
        assert!(matches!(
            world.assess(&[some]).verdict,
            Verdict::Incomplete(_)
        ));
        let unmet = edit(&skeleton, |value| {
            all_yes(value);
            answer(
                value,
                0,
                1,
                "no",
                "No task tests a refused invitation.",
                &[],
            );
        });
        assert!(matches!(world.assess(&[unmet]).verdict, Verdict::Unmet(_)));
        let met = edit(&skeleton, all_yes);
        assert_eq!(world.assess(&[met]).verdict, eligible(2, 0));
    }

    /// Editing a change document for formatting alone: its canonical fingerprint is the same, so
    /// the verdict is.
    #[test]
    fn a_formatting_only_edit_leaves_the_verdict_unchanged() {
        let world = World::new(Stage::Archive);
        let met = edit(&world.skeleton(1, &[]), all_yes);
        let before = world.assess(std::slice::from_ref(&met));
        let mut reformatted = World::new(Stage::Archive);
        // The boundary fingerprints the canonical form, so a reformatted design reads as the same
        // digest. The model is handed that digest.
        reformatted.documents = world.documents.clone();
        assert_eq!(reformatted.assess(&[met]), before);
    }

    /// Editing a change document in content, a task's state included: the attempt is stale, and
    /// what its answers give is still reported.
    #[test]
    fn an_attempt_answered_against_other_documents_is_stale_and_not_unmet() {
        let world = World::new(Stage::Apply);
        let unmet = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            answer(
                value,
                0,
                1,
                "no",
                "No task tests a refused invitation.",
                &[],
            );
        });
        let mut revised = World::new(Stage::Apply);
        revised.documents.0.insert(
            ChangeDocument::Tasks,
            digest("the tasks, with task 3.4 added"),
        );
        let assessment = revised.assess(&[unmet]);
        assert_eq!(
            assessment.verdict,
            Verdict::Stale(NonEmpty::one(Staleness::Document {
                document: ChangeDocument::Tasks,
                was: Some(digest("the tasks")),
                now: Some(digest("the tasks, with task 3.4 added")),
            }))
        );
        assert!(
            assessment
                .later
                .iter()
                .any(|finding| matches!(finding, Finding::Unmet(Shortfall::No { .. }))),
            "the no is still reported: {:?}",
            assessment.later
        );
        assert!(matches!(
            outcome(&assessment, "security"),
            Some(Outcome::Stale {
                was: Answered::Unmet(_),
                ..
            })
        ));
    }

    /// Editing a file the fingerprint covers, outside the exclusions: stale at the archive stage,
    /// and nothing changes at the apply stage, which records the fingerprint for provenance only.
    #[test]
    fn the_implementation_is_compared_only_at_the_archive_stage() {
        for stage in [Stage::Apply, Stage::Archive] {
            let world = World::new(stage);
            let met = edit(&world.skeleton(1, &[]), all_yes);
            let mut edited = World::new(stage);
            edited.implementation = Implementation {
                digest: digest("the tree, with the audit call removed"),
                paths: 12,
            };
            let verdict = edited.assess(&[met]).verdict;
            match stage {
                Stage::Apply => assert_eq!(verdict, eligible(2, 0)),
                Stage::Archive => assert_eq!(
                    verdict,
                    Verdict::Stale(NonEmpty::one(Staleness::Implementation {
                        was: world.implementation.clone(),
                        now: edited.implementation.clone(),
                    }))
                ),
            }
        }
    }

    /// Editing an untracked or ignored file, or one beneath the project's changes or accepted
    /// specifications: no fingerprint covers it, so the inputs and the verdict are unchanged. Which
    /// files the fingerprints cover is held by the fingerprint's own tests.
    #[test]
    fn an_edit_no_fingerprint_covers_leaves_the_verdict_unchanged() {
        let world = World::new(Stage::Archive);
        let met = edit(&world.skeleton(1, &[]), all_yes);
        assert_eq!(
            world.assess(std::slice::from_ref(&met)).verdict,
            eligible(2, 0)
        );
        assert_eq!(
            World::new(Stage::Archive).assess(&[met]).verdict,
            eligible(2, 0)
        );
    }

    /// The trusted base gains, changes, or removes a commitment: the attempt is stale, or none is
    /// required where none is left.
    #[test]
    fn the_base_gaining_changing_or_removing_a_commitment_makes_the_attempt_stale() {
        let mut world = World::new(Stage::Archive);
        world.held = vec![security()];
        world.then = vec![security()];
        let met = edit(&world.skeleton(1, &[]), all_yes);
        assert_eq!(
            world.assess(std::slice::from_ref(&met)).verdict,
            eligible(1, 0)
        );

        let mut gained = World::new(Stage::Archive);
        gained.then = vec![security()];
        let assessment = gained.assess(std::slice::from_ref(&met));
        assert_eq!(
            assessment.verdict,
            Verdict::Stale(NonEmpty::one(Staleness::Gained {
                commitment: name("telemetry")
            }))
        );
        assert_eq!(
            outcome(&assessment, "telemetry"),
            Some(Outcome::NotEvaluated)
        );

        let mut changed = World::new(Stage::Archive);
        let mut released = security();
        released.version = version("0.2.0");
        released.specification = digest("security's specification, with a check added");
        changed.held = vec![released];
        changed.then = vec![security()];
        assert_eq!(
            changed.assess(std::slice::from_ref(&met)).verdict,
            Verdict::Stale(NonEmpty::one(Staleness::Changed {
                commitment: name("security"),
                was: version("0.1.0"),
                now: version("0.2.0"),
            }))
        );

        let mut withdrawn = World::new(Stage::Archive);
        withdrawn.held = vec![telemetry()];
        withdrawn.then = vec![security()];
        let assessment = withdrawn.assess(std::slice::from_ref(&met));
        assert!(
            matches!(&assessment.verdict, Verdict::Stale(why) if why.as_slice().contains(&Staleness::Withdrawn { commitment: name("security") })),
            "{:?}",
            assessment.verdict
        );

        let mut none_left = World::new(Stage::Archive);
        none_left.held = Vec::new();
        assert_eq!(
            none_left.assess(&[met]).verdict,
            Verdict::NoneRequired(Basis::Trusted(base('a')))
        );
    }

    /// The working tree's copy of a commitment is edited: the verdict is unchanged, and the
    /// difference is reported.
    #[test]
    fn a_working_tree_difference_never_decides_the_verdict() {
        let world = World::new(Stage::Apply);
        let met = edit(&world.skeleton(1, &[]), all_yes);
        let mut inputs = world.inputs(std::slice::from_ref(&met));
        let without = assess(Stage::Apply, &inputs);
        inputs.working_tree_differs = vec![name("security")];
        let with = assess(Stage::Apply, &inputs);
        assert_eq!(with.verdict, without.verdict);
        assert_eq!(with.outcomes, without.outcomes);
        assert_eq!(with.differs, vec![name("security")]);
        assert!(without.differs.is_empty());
    }

    /// The attempt's copy of a commitment is edited, or the base is rewritten so the attempt's
    /// revision leaves its history: untrusted.
    #[test]
    fn an_edited_copy_or_a_revision_outside_the_bases_history_is_untrusted() {
        let world = World::new(Stage::Apply);
        let dropped = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            value["commitments"][0]["checks"]
                .as_array_mut()
                .expect("checks")
                .remove(1);
        });
        assert_eq!(
            world.assess(&[dropped]).verdict,
            Verdict::Untrusted(NonEmpty::one(Provenance::CopyDiffers {
                commitment: name("security")
            }))
        );

        let met = edit(&world.skeleton(1, &[]), all_yes);
        let mut inputs = world.inputs(&[met]);
        inputs.ancestry = Some(Ok(false));
        // A revision outside the base's history may be missing from this clone too, and what is
        // missing at it is then moot: the attempt is untrusted, not unverifiable.
        inputs.at_attempt = Some(Err(GitFault::MissingObject {
            object: object('a'),
        }));
        assert_eq!(
            assess(Stage::Apply, &inputs).verdict,
            Verdict::Untrusted(NonEmpty::one(Provenance::NotAnAncestor {
                pinned: PinnedBase {
                    named: String::from("origin/HEAD"),
                    revision: object('a'),
                },
                base: base('a'),
            }))
        );
    }

    /// A sealed attempt is edited or removed: malformed.
    #[test]
    fn an_edited_or_removed_sealed_attempt_is_malformed() {
        let world = World::new(Stage::Apply);
        let first = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            answer(
                value,
                0,
                1,
                "no",
                "No task tests a refused invitation.",
                &[],
            );
        });
        let second = world
            .skeleton(2, &[(number(1), ContentDigest::of(&first))])
            .into_bytes();
        assert!(matches!(
            world.assess(&[first.clone(), second.clone()]).verdict,
            Verdict::Incomplete(_)
        ));

        let rewritten = edit(&String::from_utf8_lossy(&first), all_yes);
        assert_eq!(
            world.assess(&[rewritten.clone(), second.clone()]).verdict,
            Verdict::Malformed(NonEmpty::one(RecordFault::Seal {
                attempt: number(2),
                sealed: number(1),
                problem: SealFault::Mismatch {
                    recorded: ContentDigest::of(&first),
                    found: ContentDigest::of(&rewritten),
                },
            }))
        );

        let mut inputs = world.inputs(&[]);
        inputs.history = History::new(vec![(number(2), second)]);
        assert_eq!(
            assess(Stage::Apply, &inputs).verdict,
            Verdict::Malformed(NonEmpty::one(RecordFault::Gap { missing: number(1) }))
        );
    }

    /// The apply gate: work starts while the apply verdict permits, and the first task leaving
    /// `todo` edits the tasks document, which makes the apply attempt stale, as expected.
    #[test]
    fn settling_a_task_after_the_apply_gate_makes_the_apply_attempt_stale() {
        let world = World::new(Stage::Apply);
        let met = edit(&world.skeleton(1, &[]), all_yes);
        assert!(world.assess(std::slice::from_ref(&met)).verdict.permits());
        let mut started = World::new(Stage::Apply);
        started.documents.0.insert(
            ChangeDocument::Tasks,
            digest("the tasks, task 1.1 in progress"),
        );
        assert!(matches!(started.assess(&[met]).verdict, Verdict::Stale(_)));
    }

    /// `htmlspec archive`, its `--check`, and `evaluate --check` proceed on exactly two verdicts.
    #[test]
    fn eligible_and_none_required_are_the_two_verdicts_that_permit() {
        assert!(eligible(0, 1).permits());
        assert!(Verdict::NoneRequired(Basis::Trusted(base('a'))).permits());
        assert!(Verdict::NoneRequired(Basis::NoneAnywhere {
            why: GitFault::NotARepository
        })
        .permits());
    }

    /// The same, at any other verdict: they refuse, and nothing they write moves. Which exit each
    /// refusal takes is the commands' own test.
    #[test]
    fn every_other_verdict_does_not_permit() {
        let gap = NonEmpty::one(Gap::Unjudged {
            commitment: name("security"),
        });
        let others = [
            Verdict::Unverifiable(NonEmpty::one(Unverifiable::Base(GitFault::TimedOut))),
            Verdict::Unavailable(NonEmpty::one((name("security"), Unavailable::NoCheck))),
            Verdict::NotEvaluated,
            Verdict::Malformed(NonEmpty::one(RecordFault::SinceOnTheFirst)),
            Verdict::Untrusted(NonEmpty::one(Provenance::CopyDiffers {
                commitment: name("security"),
            })),
            Verdict::Stale(NonEmpty::one(Staleness::Gained {
                commitment: name("security"),
            })),
            Verdict::Incomplete(gap),
            Verdict::Unmet(NonEmpty::one(Shortfall::No {
                commitment: name("security"),
                check: unit("check-refusals-are-tested"),
                missing: account("No refusal is tested."),
            })),
        ];
        for verdict in others {
            assert!(!verdict.permits(), "{verdict:?}");
        }
    }

    /// Archival completes, and the attempts move with the change. Freshness is content, so a
    /// commit of the evaluated working tree, a rebase, a squash, or the move leaves an attempt
    /// fresh: the HEAD it recorded is provenance and decides nothing.
    #[test]
    fn freshness_is_content_so_a_commit_or_a_move_leaves_an_attempt_fresh() {
        let world = World::new(Stage::Archive);
        let met = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            value["evaluated"]["head"] = json!(object('c').as_str());
            value["evaluated"]["modified"] = json!(false);
        });
        assert_eq!(world.assess(&[met]).verdict, eligible(2, 0));
    }

    // ---------------------------------------------------------------------------------------
    // The ten rules, in order.
    // ---------------------------------------------------------------------------------------

    /// Rule 1: a trusted base that is needed and cannot be read is unverifiable, whatever the
    /// cause, and no outcome is derived.
    #[test]
    fn rule_1_a_trusted_base_that_cannot_be_read_is_unverifiable() {
        let faults = [
            GitFault::NoGit,
            GitFault::NotARepository,
            GitFault::Unresolved {
                named: String::from("origin/HEAD"),
            },
            GitFault::MissingObject {
                object: object('a'),
            },
            GitFault::TimedOut,
            GitFault::Failed {
                said: String::from("fatal: bad object"),
            },
        ];
        let world = World::new(Stage::Archive);
        for fault in faults {
            let mut inputs = world.inputs(&[]);
            inputs.basis = Err(fault.clone());
            inputs.held = Held::default();
            let assessment = assess(Stage::Archive, &inputs);
            assert_eq!(
                assessment.verdict,
                Verdict::Unverifiable(NonEmpty::one(Unverifiable::Base(fault)))
            );
            assert!(assessment.outcomes.is_empty());
        }
    }

    /// Rule 1, for what an attempt needs read: the commitments at its revision, its ancestry, and
    /// at the archive stage the implementation. A boundary that read none of the provenance is
    /// unverifiable too, rather than trusted by default.
    #[test]
    fn rule_1_what_an_attempt_needs_read_and_cannot_be_is_unverifiable() {
        let world = World::new(Stage::Archive);
        let met = edit(&world.skeleton(1, &[]), all_yes);

        let mut inputs = world.inputs(std::slice::from_ref(&met));
        inputs.at_attempt = Some(Err(GitFault::TimedOut));
        inputs.ancestry = Some(Err(GitFault::MissingObject {
            object: object('a'),
        }));
        inputs.implementation = Some(Err(FingerprintFault::Unmerged(NonEmpty::one(
            String::from("src/invite.txt"),
        ))));
        let assessment = assess(Stage::Archive, &inputs);
        assert_eq!(
            assessment.verdict,
            Verdict::Unverifiable(
                NonEmpty::new(vec![
                    Unverifiable::Ancestry(GitFault::MissingObject {
                        object: object('a')
                    }),
                    Unverifiable::AttemptRevision(GitFault::TimedOut),
                    Unverifiable::Implementation(FingerprintFault::Unmerged(NonEmpty::one(
                        String::from("src/invite.txt")
                    ))),
                ])
                .expect("three")
            )
        );
        assert!(assessment
            .outcomes
            .iter()
            .all(|(_, outcome)| outcome.is_none()));

        let mut inputs = world.inputs(std::slice::from_ref(&met));
        inputs.at_attempt = None;
        inputs.ancestry = None;
        assert_eq!(
            assess(Stage::Archive, &inputs).verdict,
            Verdict::Unverifiable(NonEmpty::one(Unverifiable::ProvenanceUnread))
        );

        for fault in [
            FingerprintFault::Git(GitFault::NoGit),
            FingerprintFault::Unreadable {
                path: String::from("src/invite.txt"),
                error: String::from("permission denied"),
            },
        ] {
            let mut inputs = world.inputs(std::slice::from_ref(&met));
            inputs.implementation = Some(Err(fault.clone()));
            assert_eq!(
                assess(Stage::Archive, &inputs).verdict,
                Verdict::Unverifiable(NonEmpty::one(Unverifiable::Implementation(fault.clone())))
            );
            // At the apply stage the fingerprint is not compared, so it cannot be decisive.
            let apply = World::new(Stage::Apply);
            let met = edit(&apply.skeleton(1, &[]), all_yes);
            let mut inputs = apply.inputs(&[met]);
            inputs.implementation = Some(Err(fault));
            assert_eq!(assess(Stage::Apply, &inputs).verdict, eligible(2, 0));
        }
    }

    /// The fingerprint is read only where it is compared (found on review of group 6). At the
    /// archive stage, a boundary that left it unread beside an attempt is unverifiable rather than
    /// fresh by default. At the apply stage, and wherever no attempt is compared, its absence
    /// decides nothing.
    #[test]
    fn rule_1_an_implementation_left_unread_where_it_is_compared_is_unverifiable() {
        let world = World::new(Stage::Archive);
        let met = edit(&world.skeleton(1, &[]), all_yes);
        let mut inputs = world.inputs(std::slice::from_ref(&met));
        inputs.implementation = None;
        assert_eq!(
            assess(Stage::Archive, &inputs).verdict,
            Verdict::Unverifiable(NonEmpty::one(Unverifiable::ImplementationUnread))
        );

        let mut inputs = world.inputs(&[]);
        inputs.implementation = None;
        assert_eq!(
            assess(Stage::Archive, &inputs).verdict,
            Verdict::NotEvaluated
        );
        inputs.held = Held::default();
        assert_eq!(
            assess(Stage::Archive, &inputs).verdict,
            Verdict::NoneRequired(Basis::Trusted(world.base.clone()))
        );

        let apply = World::new(Stage::Apply);
        let met = edit(&apply.skeleton(1, &[]), all_yes);
        let mut inputs = apply.inputs(&[met]);
        inputs.implementation = None;
        assert_eq!(assess(Stage::Apply, &inputs).verdict, eligible(2, 0));
    }

    /// Rule 1's fail-closed edge: a basis that says no revision was read, beside commitments it
    /// says do not exist, cannot be trusted to need none.
    #[test]
    fn rule_1_no_revision_read_beside_commitments_is_unverifiable() {
        let world = World::new(Stage::Apply);
        let mut inputs = world.inputs(&[]);
        inputs.basis = Ok(Basis::NoneAnywhere {
            why: GitFault::NotARepository,
        });
        assert_eq!(
            assess(Stage::Apply, &inputs).verdict,
            Verdict::Unverifiable(NonEmpty::one(Unverifiable::Base(GitFault::NotARepository)))
        );
    }

    /// Rule 2: the trusted base holds no commitment, so none is required, whatever attempts the
    /// change holds.
    #[test]
    fn rule_2_a_base_holding_no_commitment_requires_none() {
        let mut world = World::new(Stage::Archive);
        let stale = world.skeleton(1, &[]).into_bytes();
        world.held = Vec::new();
        for attempts in [Vec::new(), vec![stale]] {
            let assessment = world.assess(&attempts);
            assert_eq!(
                assessment.verdict,
                Verdict::NoneRequired(Basis::Trusted(base('a')))
            );
            assert!(assessment.outcomes.is_empty());
            assert!(assessment.later.is_empty());
        }
    }

    /// Rule 2's other case: no revision named, none read, and the working tree holds none. The
    /// basis says why no trusted revision was read.
    #[test]
    fn no_revision_and_no_commitment_anywhere_is_none_required_with_its_basis() {
        let world = World::new(Stage::Archive);
        let mut inputs = world.inputs(&[]);
        inputs.basis = Ok(Basis::NoneAnywhere {
            why: GitFault::Unresolved {
                named: String::from("origin/HEAD"),
            },
        });
        inputs.held = Held::default();
        let assessment = assess(Stage::Archive, &inputs);
        assert_eq!(
            assessment.verdict,
            Verdict::NoneRequired(Basis::NoneAnywhere {
                why: GitFault::Unresolved {
                    named: String::from("origin/HEAD")
                }
            })
        );
        assert!(assessment.verdict.permits());
    }

    /// Rule 3: a commitment at the base that cannot be evaluated against is unavailable, for every
    /// cause, and never met.
    #[test]
    fn rule_3_a_commitment_that_cannot_be_evaluated_against_is_unavailable() {
        let causes = [
            Unavailable::Unreadable(String::from("its tasks.html could not be read")),
            Unavailable::Invalid(Vec::new()),
            Unavailable::ExampleContent(vec![String::from("req-example")]),
            Unavailable::NoVersion(String::from("it has no VERSION")),
            Unavailable::NoChangelogHeading(version("0.2.0")),
            Unavailable::NoCheck,
            Unavailable::CheckNamesNothing(unit("check-example")),
            Unavailable::CheckRecordsAnOutcome(unit("check-example")),
        ];
        let world = World::new(Stage::Archive);
        let met = edit(&world.skeleton(1, &[]), all_yes);
        for cause in causes {
            let mut inputs = world.inputs(std::slice::from_ref(&met));
            inputs.held = Held::new([Ok(security()), Err((name("telemetry"), cause.clone()))]);
            let assessment = assess(Stage::Archive, &inputs);
            assert_eq!(
                assessment.verdict,
                Verdict::Unavailable(NonEmpty::one((name("telemetry"), cause)))
            );
            assert_eq!(
                assessment.outcomes,
                vec![(name("security"), None), (name("telemetry"), None)]
            );
        }
    }

    /// Rule 4: the stage has no attempt, and every commitment is not evaluated.
    #[test]
    fn rule_4_a_stage_with_no_attempt_is_not_evaluated() {
        let assessment = World::new(Stage::Apply).assess(&[]);
        assert_eq!(assessment.verdict, Verdict::NotEvaluated);
        assert_eq!(
            assessment.outcomes,
            vec![
                (name("security"), Some(Outcome::NotEvaluated)),
                (name("telemetry"), Some(Outcome::NotEvaluated)),
            ]
        );
    }

    /// Rule 5: a current attempt that does not parse is malformed, and no outcome is derived.
    #[test]
    fn rule_5_an_attempt_that_does_not_parse_is_malformed() {
        let world = World::new(Stage::Apply);
        let assessment = world.assess(&[b"[]".to_vec()]);
        assert!(matches!(assessment.verdict, Verdict::Malformed(_)));
        assert!(assessment
            .outcomes
            .iter()
            .all(|(_, outcome)| outcome.is_none()));
    }

    /// Rule 6: an attempt whose copy holds a commitment its revision does not, or omits one it
    /// holds, is untrusted, as is one whose revision holds it unavailable.
    #[test]
    fn rule_6_a_copy_that_is_not_gits_at_its_revision_is_untrusted() {
        let world = World::new(Stage::Apply);
        let met = edit(&world.skeleton(1, &[]), all_yes);
        let mut inputs = world.inputs(std::slice::from_ref(&met));
        inputs.at_attempt = Some(Ok(Held::new([Ok(security())])));
        assert_eq!(
            assess(Stage::Apply, &inputs).verdict,
            Verdict::Untrusted(NonEmpty::one(Provenance::NotAtItsRevision {
                commitment: name("telemetry")
            }))
        );

        let mut persistence = telemetry();
        persistence.name = name("persistence");
        inputs.at_attempt = Some(Ok(Held::new([
            Ok(security()),
            Ok(telemetry()),
            Ok(persistence),
        ])));
        assert_eq!(
            assess(Stage::Apply, &inputs).verdict,
            Verdict::Untrusted(NonEmpty::one(Provenance::OmittedAtItsRevision {
                commitment: name("persistence")
            }))
        );

        inputs.at_attempt = Some(Ok(Held::new([
            Ok(security()),
            Err((name("telemetry"), Unavailable::NoCheck)),
        ])));
        assert_eq!(
            assess(Stage::Apply, &inputs).verdict,
            Verdict::Untrusted(NonEmpty::one(Provenance::UnavailableAtItsRevision {
                commitment: name("telemetry")
            }))
        );
    }

    /// Rule 7: a document added since the attempt, or removed, makes it stale as an edit does.
    #[test]
    fn rule_7_a_document_added_or_removed_since_the_attempt_makes_it_stale() {
        let world = World::new(Stage::Archive);
        let met = edit(&world.skeleton(1, &[]), all_yes);
        let mut specified = World::new(Stage::Archive);
        specified
            .documents
            .0
            .insert(ChangeDocument::Specification, digest("the specification"));
        assert_eq!(
            specified.assess(std::slice::from_ref(&met)).verdict,
            Verdict::Stale(NonEmpty::one(Staleness::Document {
                document: ChangeDocument::Specification,
                was: None,
                now: Some(digest("the specification")),
            }))
        );
        let mut removed = World::new(Stage::Archive);
        removed.documents.0.remove(&ChangeDocument::Proposal);
        assert_eq!(
            removed.assess(&[met]).verdict,
            Verdict::Stale(NonEmpty::one(Staleness::Document {
                document: ChangeDocument::Proposal,
                was: Some(digest("the proposal")),
                now: None,
            }))
        );
    }

    /// Rule 8: each way to be incomplete. Unjudged; applying with a check unanswered; applying
    /// with every check not applicable; and a later attempt with no `since`.
    #[test]
    fn rule_8_each_way_to_be_incomplete() {
        let world = World::new(Stage::Apply);
        let skeleton = world.skeleton(1, &[]);
        let unanswered = edit(&skeleton, |value| {
            all_yes(value);
            let check = &mut value["commitments"][1]["checks"][0];
            check["answer"] = Value::Null;
            check["account"] = Value::Null;
            check["metBy"] = json!([]);
        });
        assert_eq!(
            world.assess(&[unanswered]).verdict,
            Verdict::Incomplete(NonEmpty::one(Gap::Unanswered {
                commitment: name("telemetry"),
                check: unit("check-the-operation-emits-a-metric"),
            }))
        );

        let first = edit(&skeleton, all_yes);
        let second = edit(
            &world.skeleton(2, &[(number(1), ContentDigest::of(&first))]),
            all_yes,
        );
        assert_eq!(
            world.assess(&[first.clone(), second]).verdict,
            Verdict::Incomplete(NonEmpty::one(Gap::SinceUnwritten { attempt: number(2) }))
        );
        let said = edit(
            &world.skeleton(2, &[(number(1), ContentDigest::of(&first))]),
            |value| {
                all_yes(value);
                value["since"] = json!("Evaluated again after a rebase; nothing changed.");
            },
        );
        assert_eq!(world.assess(&[first, said]).verdict, eligible(2, 0));
    }

    /// A commitment that applies with every check answered not applicable is incomplete, never
    /// met: counting it met would be the vacuous truth the approval rules out.
    #[test]
    fn a_commitment_whose_every_check_is_not_applicable_is_incomplete() {
        let world = World::new(Stage::Apply);
        let vacuous = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            for k in 0..2 {
                answer(
                    value,
                    0,
                    k,
                    "not-applicable",
                    "Nothing here grants access.",
                    &[],
                );
            }
        });
        let assessment = world.assess(&[vacuous]);
        let gap = NonEmpty::one(Gap::EveryCheckNotApplicable {
            commitment: name("security"),
        });
        assert_eq!(assessment.verdict, Verdict::Incomplete(gap.clone()));
        assert_eq!(
            outcome(&assessment, "security"),
            Some(Outcome::Incomplete(gap))
        );
    }

    /// Rule 9: a no, and each way a yes names no unit that meets it. At the archive stage a task
    /// that is not done meets nothing; at the apply stage the plan's tasks are still to do.
    #[test]
    fn rule_9_each_way_to_be_unmet() {
        let cases: [(Stage, &str, Option<UnitProblem>); 5] = [
            (
                Stage::Apply,
                "task-that-is-not-there",
                Some(UnitProblem::Absent),
            ),
            (Stage::Apply, "req-withdrawn", Some(UnitProblem::Removed)),
            (Stage::Apply, "task-1-3", Some(UnitProblem::Dropped)),
            (
                Stage::Archive,
                "task-1-1",
                Some(UnitProblem::NotDone(StepState::Todo)),
            ),
            (Stage::Apply, "task-1-1", None),
        ];
        for (stage, named, problem) in cases {
            let world = World::new(stage);
            let attempt = edit(&world.skeleton(1, &[]), |value| {
                all_yes(value);
                answer(
                    value,
                    0,
                    0,
                    "yes",
                    "That unit names the principal.",
                    &[named],
                );
            });
            let verdict = world.assess(&[attempt]).verdict;
            match problem {
                Some(problem) => assert_eq!(
                    verdict,
                    Verdict::Unmet(NonEmpty::one(Shortfall::Names {
                        commitment: name("security"),
                        check: unit("check-the-principal-is-named"),
                        unit: unit(named),
                        problem,
                    })),
                    "{named} at {stage:?}"
                ),
                None => assert_eq!(verdict, eligible(2, 0), "{named} at {stage:?}"),
            }
        }

        let world = World::new(Stage::Apply);
        let no = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            answer(
                value,
                0,
                1,
                "no",
                "No task tests a refused invitation.",
                &[],
            );
        });
        assert_eq!(
            world.assess(&[no]).verdict,
            Verdict::Unmet(NonEmpty::one(Shortfall::No {
                commitment: name("security"),
                check: unit("check-refusals-are-tested"),
                missing: account("No task tests a refused invitation."),
            }))
        );
    }

    /// Rule 10: otherwise eligible, with the commitments met and those not applicable counted
    /// apart.
    #[test]
    fn not_applicable_is_counted_apart_from_met() {
        let world = World::new(Stage::Apply);
        let attempt = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            let telemetry = &mut value["commitments"][1];
            telemetry["checks"][0]["answer"] = Value::Null;
            telemetry["checks"][0]["account"] = Value::Null;
            telemetry["checks"][0]["metBy"] = json!([]);
            does_not_apply(value, 1, "No operation is added.");
        });
        let assessment = world.assess(&[attempt]);
        assert_eq!(assessment.verdict, eligible(1, 1));
        assert_eq!(outcome(&assessment, "security"), Some(Outcome::Met));
        assert_eq!(
            outcome(&assessment, "telemetry"),
            Some(Outcome::NotApplicable(account("No operation is added.")))
        );
    }

    /// Eligible with no commitment met says so: "eligible: 0 met, 2 not applicable".
    #[test]
    fn an_eligible_change_with_no_commitment_met_says_so() {
        let world = World::new(Stage::Archive);
        let attempt = edit(&world.skeleton(1, &[]), |value| {
            does_not_apply(value, 0, "No access or permission behaviour changed.");
            does_not_apply(value, 1, "No operation is added.");
        });
        let assessment = world.assess(&[attempt]);
        assert_eq!(assessment.verdict, eligible(0, 2));
        assert!(assessment.verdict.permits());
        assert!(assessment
            .outcomes
            .iter()
            .all(|(_, outcome)| matches!(outcome, Some(Outcome::NotApplicable(_)))));
    }

    /// The rules' order decides the verdict where several hold, and every later finding that can
    /// still be read is reported.
    #[test]
    fn the_first_rule_that_holds_decides_and_later_findings_are_reported() {
        let world = World::new(Stage::Archive);
        let attempt = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            answer(
                value,
                0,
                1,
                "no",
                "No task tests a refused invitation.",
                &[],
            );
            let telemetry = &mut value["commitments"][1]["checks"][0];
            telemetry["answer"] = Value::Null;
            telemetry["account"] = Value::Null;
            telemetry["metBy"] = json!([]);
        });
        let mut later = World::new(Stage::Archive);
        later.implementation = Implementation {
            digest: digest("another tree"),
            paths: 13,
        };
        let mut inputs = later.inputs(&[attempt]);
        inputs.ancestry = Some(Ok(false));
        let assessment = assess(Stage::Archive, &inputs);
        assert!(matches!(
            assessment.verdict,
            Verdict::Untrusted(ref why) if findings(why) == vec![Provenance::NotAnAncestor {
                pinned: PinnedBase { named: String::from("origin/HEAD"), revision: object('a') },
                base: base('a'),
            }]
        ));
        assert_eq!(
            assessment.later,
            vec![
                Finding::Stale(Staleness::Implementation {
                    was: world.implementation.clone(),
                    now: later.implementation.clone(),
                }),
                Finding::Incomplete(Gap::Unanswered {
                    commitment: name("telemetry"),
                    check: unit("check-the-operation-emits-a-metric"),
                }),
                Finding::Unmet(Shortfall::No {
                    commitment: name("security"),
                    check: unit("check-refusals-are-tested"),
                    missing: account("No task tests a refused invitation."),
                }),
            ]
        );
    }

    // ---------------------------------------------------------------------------------------
    // The six outcomes.
    // ---------------------------------------------------------------------------------------

    /// Each outcome, the stale one carrying what its answers give.
    #[test]
    fn each_outcome_is_derived_for_each_commitment() {
        let world = World::new(Stage::Apply);
        assert_eq!(
            outcome(&world.assess(&[]), "security"),
            Some(Outcome::NotEvaluated)
        );

        let skeleton = world.skeleton(1, &[]);
        let attempt = edit(&skeleton, |value| {
            does_not_apply(value, 1, "No operation is added.");
        });
        let assessment = world.assess(&[attempt]);
        assert_eq!(
            outcome(&assessment, "security"),
            Some(Outcome::Incomplete(NonEmpty::one(Gap::Unjudged {
                commitment: name("security")
            })))
        );
        assert_eq!(
            outcome(&assessment, "telemetry"),
            Some(Outcome::NotApplicable(account("No operation is added.")))
        );

        let unmet = edit(&skeleton, |value| {
            all_yes(value);
            answer(value, 0, 1, "no", "No refusal is tested.", &[]);
        });
        let assessment = world.assess(std::slice::from_ref(&unmet));
        assert_eq!(
            outcome(&assessment, "security"),
            Some(Outcome::Unmet(NonEmpty::one(Shortfall::No {
                commitment: name("security"),
                check: unit("check-refusals-are-tested"),
                missing: account("No refusal is tested."),
            })))
        );
        assert_eq!(outcome(&assessment, "telemetry"), Some(Outcome::Met));

        let mut released = World::new(Stage::Apply);
        let mut security = security();
        security.tasks = digest("security's tasks, revised");
        released.held = vec![security, telemetry()];
        let assessment = released.assess(&[unmet]);
        assert_eq!(
            outcome(&assessment, "telemetry"),
            Some(Outcome::Met),
            "a commitment whose copy is the base's is fresh while another's is not"
        );
        assert!(matches!(
            outcome(&assessment, "security"),
            Some(Outcome::Stale {
                was: Answered::Unmet(_),
                ref why,
            }) if findings(why) == vec![Staleness::Changed {
                commitment: name("security"),
                was: version("0.1.0"),
                now: version("0.1.0"),
            }]
        ));
    }

    // ---------------------------------------------------------------------------------------
    // The attempt format, and the history.
    // ---------------------------------------------------------------------------------------

    /// The faults of parsing `bytes` as attempt `n` of the apply stage.
    fn faults(n: u32, bytes: &[u8]) -> Vec<RecordFault> {
        match parse_attempt(Stage::Apply, number(n), bytes) {
            Ok(attempt) => panic!("parsed: {attempt:?}"),
            Err(faults) => faults.into_vec(),
        }
    }

    fn answer_fault(field: &str, problem: AnswerFault) -> RecordFault {
        RecordFault::Answer {
            attempt: number(1),
            field: field.to_owned(),
            problem,
        }
    }

    #[test]
    fn a_commitment_that_does_not_apply_but_answers_a_check_is_malformed() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            does_not_apply(value, 0, "No access changed.");
            answer(value, 0, 0, "yes", "Named anyway.", &["task-1-2"]);
        });
        assert_eq!(
            faults(1, &bytes),
            vec![answer_fault(
                "commitments[0].checks[0]",
                AnswerFault::AnsweredWhileNotApplying
            )]
        );
    }

    #[test]
    fn a_not_applicable_judgment_with_no_reason_is_malformed() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            value["commitments"][0]["applies"] = json!(false);
        });
        assert_eq!(
            faults(1, &bytes),
            vec![answer_fault("commitments[0].reason", AnswerFault::NoReason)]
        );
    }

    /// The dry runs' finding F2: every session wrote why a commitment applies, and the format
    /// refused it, so the reasoning was lost. A reason is optional where a commitment applies, and
    /// kept where given, as the approval's section 4 asks an attempt to keep its applicability
    /// decisions with their reasons.
    #[test]
    fn a_commitment_that_applies_keeps_the_reason_given_for_it() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            value["commitments"][0]["reason"] = json!("  It changes who may invite.  ");
        });
        let attempt = parse_attempt(Stage::Apply, number(1), &bytes).expect("it parses");
        let Judgment::Applies { reason, answers } = &attempt.commitments[0].judgment else {
            panic!(
                "security does not apply: {:?}",
                attempt.commitments[0].judgment
            );
        };
        assert_eq!(
            reason.as_ref(),
            Some(&account("It changes who may invite."))
        );
        assert_eq!(answers.len(), 2);
        let Judgment::Applies { reason, .. } = &attempt.commitments[1].judgment else {
            panic!("telemetry does not apply");
        };
        assert_eq!(reason, &None, "a commitment that applies needs no reason");
    }

    #[test]
    fn a_reason_for_a_commitment_that_applies_is_held_to_an_account() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            value["commitments"][0]["reason"] = json!("   ");
        });
        assert_eq!(
            faults(1, &bytes),
            vec![answer_fault(
                "commitments[0].reason",
                AnswerFault::Account(AccountFault::Empty)
            )]
        );
    }

    #[test]
    fn a_reason_for_an_unjudged_commitment_is_malformed() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            value["commitments"][0]["reason"] = json!("It changes who may invite.");
        });
        assert_eq!(
            faults(1, &bytes),
            vec![answer_fault(
                "commitments[0].reason",
                AnswerFault::ReasonWhileUnjudged
            )]
        );
    }

    #[test]
    fn a_yes_naming_no_unit_is_malformed() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            answer(value, 0, 0, "yes", "It is named.", &[]);
        });
        assert_eq!(
            faults(1, &bytes),
            vec![answer_fault(
                "commitments[0].checks[0].metBy",
                AnswerFault::YesWithoutUnits
            )]
        );
    }

    #[test]
    fn a_no_or_a_not_applicable_naming_units_is_malformed() {
        let world = World::new(Stage::Apply);
        for given in ["no", "not-applicable"] {
            let bytes = edit(&world.skeleton(1, &[]), |value| {
                all_yes(value);
                answer(value, 0, 0, given, "It is not.", &["task-1-2"]);
            });
            assert_eq!(
                faults(1, &bytes),
                vec![answer_fault(
                    "commitments[0].checks[0].metBy",
                    AnswerFault::UnitsWithoutYes
                )],
                "{given}"
            );
        }
    }

    #[test]
    fn an_answer_with_no_account_or_a_hidden_character_in_it_is_malformed() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            all_yes(value);
            value["commitments"][0]["checks"][0]["account"] = Value::Null;
            value["commitments"][0]["checks"][1]["account"] = json!("Task 1.2\u{200b} does it.");
        });
        assert_eq!(
            faults(1, &bytes),
            vec![
                answer_fault("commitments[0].checks[0].account", AnswerFault::NoAccount),
                answer_fault(
                    "commitments[0].checks[1].account",
                    AnswerFault::Account(AccountFault::Hidden('\u{200b}'))
                ),
            ]
        );
    }

    #[test]
    fn the_first_attempt_saying_what_changed_since_is_malformed() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            value["since"] = json!("Nothing came before.");
        });
        assert_eq!(faults(1, &bytes), vec![RecordFault::SinceOnTheFirst]);
    }

    #[test]
    fn an_attempt_whose_contents_are_not_its_files_place_is_malformed() {
        let world = World::new(Stage::Archive);
        let bytes = world.skeleton(1, &[]).into_bytes();
        assert_eq!(
            faults(1, &bytes),
            vec![RecordFault::NotItsPlace {
                attempt: number(1),
                field: "stage",
                found: String::from("archive"),
            }]
        );
        let apply = World::new(Stage::Apply).skeleton(1, &[]).into_bytes();
        assert_eq!(
            faults(2, &apply),
            vec![RecordFault::NotItsPlace {
                attempt: number(2),
                field: "attempt",
                found: String::from("1"),
            }]
        );
    }

    #[test]
    fn an_unknown_field_is_refused_rather_than_read_as_absent() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            applies(value, 0);
            let check = value["commitments"][0]["checks"][0]
                .as_object_mut()
                .expect("a check");
            check.insert(String::from("anwser"), json!("yes"));
        });
        assert_eq!(
            faults(1, &bytes),
            vec![RecordFault::UnknownField {
                attempt: number(1),
                field: String::from("commitments[0].checks[0].anwser"),
            }]
        );
    }

    #[test]
    fn a_repeated_commitment_or_check_is_malformed() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            let commitments = value["commitments"].as_array_mut().expect("commitments");
            let first = commitments[0].clone();
            commitments.push(first);
        });
        assert_eq!(
            faults(1, &bytes),
            vec![RecordFault::Duplicate {
                attempt: number(1),
                field: String::from("commitments[2].name"),
                value: String::from("security"),
            }]
        );
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            let checks = value["commitments"][0]["checks"]
                .as_array_mut()
                .expect("checks");
            let first = checks[0].clone();
            checks.push(first);
        });
        assert_eq!(
            faults(1, &bytes),
            vec![RecordFault::Duplicate {
                attempt: number(1),
                field: String::from("commitments[0].checks[2].id"),
                value: String::from("check-the-principal-is-named"),
            }]
        );
    }

    #[test]
    fn an_unknown_format_is_refused() {
        let world = World::new(Stage::Apply);
        let bytes = edit(&world.skeleton(1, &[]), |value| {
            value["format"] = json!("htmlspec-evaluation/v2");
        });
        assert_eq!(
            faults(1, &bytes),
            vec![RecordFault::Format {
                attempt: number(1),
                found: Some(String::from("htmlspec-evaluation/v2")),
            }]
        );
        assert!(matches!(
            faults(1, b"not json").as_slice(),
            [RecordFault::NotAnObject { .. }]
        ));
    }

    /// The faults of checking this history at the apply stage.
    fn history_faults(attempts: Vec<Vec<u8>>) -> Vec<RecordFault> {
        let numbered = attempts
            .into_iter()
            .enumerate()
            .map(|(index, bytes)| (number(u32::try_from(index + 1).expect("few")), bytes))
            .collect();
        let history = History::new(numbered).expect("no gap").expect("an attempt");
        match check_history(Stage::Apply, &history) {
            Ok(attempt) => panic!("checked: {attempt:?}"),
            Err(faults) => faults.into_vec(),
        }
    }

    #[test]
    fn a_gap_in_the_numbers_or_a_number_twice_is_malformed() {
        let world = World::new(Stage::Apply);
        let first = world.skeleton(1, &[]).into_bytes();
        assert_eq!(
            History::new(vec![(number(1), first.clone()), (number(3), first.clone())]),
            Err(NonEmpty::one(RecordFault::Gap { missing: number(2) }))
        );
        assert_eq!(
            History::new(vec![(number(1), first.clone()), (number(1), first)]),
            Err(NonEmpty::one(RecordFault::Repeated { attempt: number(1) }))
        );
        assert_eq!(History::new(Vec::new()), Ok(None));
    }

    #[test]
    fn a_seal_that_is_missing_extra_or_mismatched_is_malformed() {
        let world = World::new(Stage::Apply);
        let first = world.skeleton(1, &[]).into_bytes();
        let sealed = ContentDigest::of(&first);

        let unsealed = world.skeleton(2, &[]).into_bytes();
        assert_eq!(
            history_faults(vec![first.clone(), unsealed]),
            vec![RecordFault::Seal {
                attempt: number(2),
                sealed: number(1),
                problem: SealFault::Missing,
            }]
        );

        let extra = world
            .skeleton(
                2,
                &[(number(1), sealed.clone()), (number(2), sealed.clone())],
            )
            .into_bytes();
        assert_eq!(
            history_faults(vec![first.clone(), extra]),
            vec![RecordFault::Seal {
                attempt: number(2),
                sealed: number(2),
                problem: SealFault::Extra,
            }]
        );

        let wrong = digest("other bytes");
        let mismatched = world
            .skeleton(2, &[(number(1), wrong.clone())])
            .into_bytes();
        assert_eq!(
            history_faults(vec![first, mismatched]),
            vec![RecordFault::Seal {
                attempt: number(2),
                sealed: number(1),
                problem: SealFault::Mismatch {
                    recorded: wrong,
                    found: sealed,
                },
            }]
        );
    }

    /// A sealed attempt that was out of shape when it was sealed is kept as it was: nothing in it
    /// is read but its bytes.
    #[test]
    fn a_sealed_attempt_out_of_shape_but_matching_its_seal_is_accepted() {
        let world = World::new(Stage::Apply);
        let abandoned = b"{ \"format\": \"half-written".to_vec();
        let second = edit(
            &world.skeleton(2, &[(number(1), ContentDigest::of(&abandoned))]),
            |value| value["since"] = json!("Attempt 1 was abandoned half written."),
        );
        let history = History::new(vec![(number(1), abandoned), (number(2), second)])
            .expect("no gap")
            .expect("attempts");
        let attempt = check_history(Stage::Apply, &history).expect("the history holds");
        assert_eq!(attempt.number, number(2));
        assert_eq!(
            attempt.since,
            Since::Written(account("Attempt 1 was abandoned half written."))
        );
    }

    /// A skeleton parses back to what it was written from, and two calls on the same input write
    /// the same bytes.
    #[test]
    fn a_skeleton_round_trips_and_is_deterministic() {
        let world = World::new(Stage::Archive);
        let sealed = [(number(1), digest("attempt 1"))];
        let text = world.skeleton(2, &sealed);
        assert_eq!(text, world.skeleton(2, &sealed));
        assert!(text.ends_with("}\n"));
        assert!(text.contains("\n  \"format\": \"htmlspec-evaluation/v1\""));

        let attempt =
            parse_attempt(Stage::Archive, number(2), text.as_bytes()).expect("a skeleton parses");
        assert_eq!(attempt.stage, Stage::Archive);
        assert_eq!(attempt.number, number(2));
        assert_eq!(attempt.sealed, sealed.to_vec());
        assert_eq!(attempt.since, Since::Unwritten);
        assert_eq!(
            attempt.trusted,
            PinnedBase {
                named: String::from("origin/HEAD"),
                revision: object('a'),
            }
        );
        assert_eq!(attempt.evaluated, world.evaluated());
        let names: Vec<&str> = attempt
            .commitments
            .iter()
            .map(|evaluation| evaluation.name.as_str())
            .collect();
        assert_eq!(names, vec!["security", "telemetry"]);
        let security = &attempt.commitments[0];
        assert_eq!(security.version, version("0.1.0"));
        assert_eq!(security.specification, digest("security's specification"));
        assert_eq!(security.tasks, digest("security's tasks"));
        assert_eq!(security.judgment, Judgment::Unjudged);
        assert_eq!(
            security.checks,
            vec![
                CopiedCheck {
                    id: unit("check-the-principal-is-named"),
                    question: String::from("Is the authorized principal named?"),
                    names: vec![unit("req-name-who-may-act")],
                },
                CopiedCheck {
                    id: unit("check-refusals-are-tested"),
                    question: String::from("Are unauthorized requests covered by tests?"),
                    names: vec![unit("req-test-the-refused-request")],
                },
            ]
        );

        // Commitments in name order, whatever order they are handed in.
        let mut reversed = World::new(Stage::Archive);
        reversed.then.reverse();
        assert_eq!(reversed.skeleton(2, &sealed), text);

        // The first attempt's skeleton reads as the first.
        let first = parse_attempt(
            Stage::Archive,
            AttemptNumber::FIRST,
            world.skeleton(1, &[]).as_bytes(),
        )
        .expect("a skeleton parses");
        assert_eq!(first.since, Since::First);
    }

    /// An attempt's file name is its number in decimal with no leading zero, and nothing else.
    #[test]
    fn an_attempts_file_name_is_its_number() {
        assert_eq!(AttemptNumber::of_file_name("1.json"), Some(number(1)));
        assert_eq!(AttemptNumber::of_file_name("12.json"), Some(number(12)));
        for refused in [
            "0.json",
            "01.json",
            "1.JSON",
            "1",
            "a.json",
            ".1.json.tmp",
            "+1.json",
            ".json",
        ] {
            assert_eq!(AttemptNumber::of_file_name(refused), None, "{refused}");
        }
        assert_eq!(number(3).file_name(), "3.json");
        assert_eq!(number(3).next(), Some(number(4)));
        assert_eq!(number(u32::MAX).next(), None);
    }

    /// An account is trimmed, and refused where it is empty or hides a character.
    #[test]
    fn an_account_is_trimmed_and_refused_where_it_cannot_be_read() {
        assert_eq!(
            account("  Task 3.4 tests it.  ").as_str(),
            "Task 3.4 tests it."
        );
        assert_eq!(Account::parse(" \n "), Err(AccountFault::Empty));
        assert_eq!(
            Account::parse("Task\u{202e} 3.4"),
            Err(AccountFault::Hidden('\u{202e}'))
        );
    }

    // ---------------------------------------------------------------------------------------
    // The implementation fingerprint, on scratch repositories.
    // ---------------------------------------------------------------------------------------

    mod fingerprint {
        use super::super::implementation;
        use super::*;
        use crate::git::tests::{git_command, machine, run_git, Scratch};
        use crate::project::ProjectRoot;

        /// One case: what it does, and doing it to a repository.
        type Case = (&'static str, fn(&Scratch));

        /// A repository holding a project at its top: source, a link, the project's changes,
        /// accepted specifications, and adoption marker, and an ignore rule, all committed.
        fn repository(label: &str) -> (Scratch, ProjectRoot) {
            let scratch = Scratch::new(label);
            scratch.git(&["init", "-q", "-b", "main"]);
            scratch.write("src/invite.txt", "invite\n");
            scratch.write("src/audit.txt", "audit\n");
            scratch.write(".gitignore", "target/\n");
            scratch.write(
                "htmlspec/changes/add-user-invitations/tasks.html",
                "tasks\n",
            );
            scratch.write("htmlspec/specs/access/spec.html", "spec\n");
            scratch.write("htmlspec/runbook-releases.json", "{}\n");
            link(&scratch, "src/invite.txt", "current");
            scratch.git(&["add", "-A"]);
            scratch.git(&["commit", "-q", "-m", "the work"]);
            let project = ProjectRoot::establish(scratch.path()).expect("the project is made");
            (scratch, project)
        }

        /// A symbolic link at `at`, to `target`.
        fn link(scratch: &Scratch, target: &str, at: &str) {
            let path = scratch.join(at);
            let _ = std::fs::remove_file(&path);
            #[cfg(unix)]
            std::os::unix::fs::symlink(target, &path).expect("the link is made");
            #[cfg(not(unix))]
            std::fs::write(&path, target).expect("the link stands in as a file");
        }

        fn fingerprint(scratch: &Scratch, project: &ProjectRoot) -> Implementation {
            implementation(&machine(), scratch.path(), project).expect("the tree fingerprints")
        }

        #[cfg(unix)]
        fn executable(scratch: &Scratch, relative: &str) {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                scratch.join(relative),
                std::fs::Permissions::from_mode(0o755),
            )
            .expect("the mode is changed");
        }

        /// Each covered kind of change moves the digest: a tracked edit, an execute bit, a link's
        /// target, a tracked deletion, a staged new file, an untracked file or link Git would add,
        /// and a submodule's recorded commit.
        #[test]
        fn each_change_to_what_the_fingerprint_covers_moves_it() {
            let changes: Vec<Case> = vec![
                // Review of PR #117: an untracked file was left out, so a met verdict could rest on
                // code never fingerprinted, and committing it then made the attempt stale.
                ("an untracked file", |scratch| {
                    scratch.write("notes.txt", "scratch\n");
                }),
                ("an untracked link", |scratch| {
                    link(scratch, "src/audit.txt", "another")
                }),
                ("a tracked edit", |scratch| {
                    scratch.write("src/audit.txt", "the audit call, removed\n");
                }),
                #[cfg(unix)]
                ("an execute bit", |scratch| {
                    executable(scratch, "src/audit.txt")
                }),
                ("a link's target", |scratch| {
                    link(scratch, "src/audit.txt", "current")
                }),
                ("a tracked deletion", |scratch| {
                    std::fs::remove_file(scratch.join("src/audit.txt")).expect("removed");
                }),
                ("a staged new file", |scratch| {
                    scratch.write("src/new.txt", "new\n");
                    scratch.git(&["add", "src/new.txt"]);
                }),
                ("a submodule's recorded commit", |scratch| {
                    let commit = scratch.git(&["rev-parse", "HEAD"]);
                    scratch.git(&[
                        "update-index",
                        "--add",
                        "--cacheinfo",
                        &format!("160000,{commit},vendor/library"),
                    ]);
                }),
            ];
            for (what, change) in changes {
                let (scratch, project) = repository("moves");
                let before = fingerprint(&scratch, &project);
                change(&scratch);
                assert_ne!(
                    fingerprint(&scratch, &project).digest,
                    before.digest,
                    "{what} left the fingerprint as it was"
                );
            }

            let (scratch, project) = repository("submodule");
            let first = scratch.git(&["rev-parse", "HEAD"]);
            scratch.git(&[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("160000,{first},vendor/library"),
            ]);
            let before = fingerprint(&scratch, &project);
            scratch.git(&["commit", "-q", "--allow-empty", "-m", "another"]);
            let second = scratch.git(&["rev-parse", "HEAD"]);
            scratch.git(&[
                "update-index",
                "--cacheinfo",
                &format!("160000,{second},vendor/library"),
            ]);
            assert_ne!(
                fingerprint(&scratch, &project).digest,
                before.digest,
                "a submodule moved to another commit left the fingerprint as it was"
            );
        }

        /// What Git ignores, and what the archive sequence writes, leave the digest as it was: an
        /// ignored file, an untracked repository of its own, the project's changes and accepted
        /// specifications, an untracked file beneath them, its adoption marker, and a commit of the
        /// evaluated working tree, a new file in it included.
        #[test]
        fn what_is_ignored_or_excluded_leaves_the_fingerprint() {
            let changes: Vec<Case> = vec![
                ("an ignored file", |scratch| {
                    scratch.write("target/debug/htmlspec", "a build\n");
                }),
                ("an untracked repository of its own", |scratch| {
                    scratch.write("vendored/README", "another project\n");
                    run_git(&scratch.join("vendored"), &["init", "-q"]);
                }),
                (
                    "an untracked file beneath the project's changes",
                    |scratch| {
                        scratch.write("htmlspec/changes/add-user-invitations/notes.txt", "mine\n");
                    },
                ),
                ("an edit beneath the project's changes", |scratch| {
                    scratch.write(
                        "htmlspec/changes/add-user-invitations/tasks.html",
                        "tasks, task 1.1 done\n",
                    );
                }),
                (
                    "a new attempt beneath the project's changes, staged",
                    |scratch| {
                        scratch.write(
                            "htmlspec/changes/add-user-invitations/evaluations/apply/1.json",
                            "{}\n",
                        );
                        scratch.git(&["add", "-A"]);
                    },
                ),
                ("an edit beneath the accepted specifications", |scratch| {
                    scratch.write("htmlspec/specs/access/spec.html", "spec, merged\n");
                }),
                ("an edit to the adoption marker", |scratch| {
                    scratch.write("htmlspec/runbook-releases.json", "{\"adopted\": true}\n");
                }),
                ("a move within the project's changes", |scratch| {
                    scratch.git(&[
                        "mv",
                        "htmlspec/changes/add-user-invitations",
                        "htmlspec/changes/archive",
                    ]);
                }),
            ];
            for (what, change) in changes {
                let (scratch, project) = repository("stays");
                let before = fingerprint(&scratch, &project);
                change(&scratch);
                assert_eq!(
                    fingerprint(&scratch, &project),
                    before,
                    "{what} moved the fingerprint"
                );
            }

            // Review of PR #117: committing an evaluated new file made the attempt stale. Covered
            // while untracked, it fingerprints alike once committed.
            let (scratch, project) = repository("committed");
            scratch.write("src/audit.txt", "audit, revised\n");
            scratch.write("src/new.txt", "written after the last commit\n");
            #[cfg(unix)]
            executable(&scratch, "src/new.txt");
            let evaluated = fingerprint(&scratch, &project);
            scratch.git(&["add", "-A"]);
            scratch.git(&["commit", "-q", "-m", "the evaluated tree"]);
            assert_eq!(
                fingerprint(&scratch, &project),
                evaluated,
                "committing the evaluated working tree moved the fingerprint"
            );
        }

        /// Review of PR #117: the fingerprint hashed the working tree's bytes, so a checkout with
        /// `core.autocrlf=true`, which writes CRLF to disk, fingerprinted differently from an LF
        /// checkout of the same commit. It hashes what Git would store, after the clean filters.
        #[test]
        fn an_autocrlf_checkout_fingerprints_as_an_lf_checkout_of_the_same_commit() {
            let (scratch, project) = repository("lf");
            let clones = Scratch::new("crlf");
            run_git(
                clones.path(),
                &[
                    "clone",
                    "-q",
                    "-c",
                    "core.autocrlf=true",
                    &scratch.path().display().to_string(),
                    "clone",
                ],
            );
            let there = clones.join("clone");
            let on_disk = std::fs::read(there.join("src/invite.txt")).expect("checked out");
            assert_eq!(
                on_disk,
                b"invite\r\n".to_vec(),
                "the checkout did not write CRLF, so this test's subject does not exist"
            );
            let elsewhere = ProjectRoot::establish(&there).expect("the project is made");
            assert_eq!(
                implementation(&machine(), &there, &elsewhere).expect("the clone fingerprints"),
                fingerprint(&scratch, &project)
            );
        }

        /// Review of PR #117: the fingerprint read the file system's execute bit, which Git ignores
        /// under `core.fileMode=false`. There, a changed execute bit leaves the digest, tracked or
        /// new, and the index's mode is the one recorded.
        #[cfg(unix)]
        #[test]
        fn with_file_mode_off_a_changed_execute_bit_leaves_the_fingerprint() {
            let (scratch, project) = repository("file-mode");
            scratch.write("src/new.txt", "new\n");
            scratch.git(&["config", "core.fileMode", "false"]);
            let before = fingerprint(&scratch, &project);
            executable(&scratch, "src/audit.txt");
            executable(&scratch, "src/new.txt");
            assert_eq!(fingerprint(&scratch, &project), before);

            // The mode the index records is still Git's, and it moves the digest.
            scratch.git(&["update-index", "--chmod=+x", "src/audit.txt"]);
            assert_ne!(fingerprint(&scratch, &project).digest, before.digest);
        }

        /// Review of PR #117: a sparse checkout leaves out of the working tree what it does not
        /// check out, and the fingerprint read each such path as absent. It reads the index's
        /// object and mode for an entry outside the checkout, so a sparse checkout fingerprints as
        /// a full one.
        #[test]
        fn a_sparse_checkout_fingerprints_as_a_full_one() {
            let (scratch, project) = repository("sparse");
            let full = fingerprint(&scratch, &project);
            scratch.git(&[
                "sparse-checkout",
                "set",
                "--no-cone",
                "/src/invite.txt",
                "/.gitignore",
                "/htmlspec/",
            ]);
            assert!(!scratch.join("src/audit.txt").exists());
            assert!(!scratch.join("current").exists(), "the link is checked out");
            assert_eq!(fingerprint(&scratch, &project), full);
        }

        /// Review of PR #117: a fingerprint is a bounded number of `git` processes, however many
        /// paths it covers, where reading every file one process at a time would grow with them.
        #[test]
        fn the_fingerprint_starts_a_bounded_number_of_git_processes() {
            let (scratch, project) = repository("bounded");
            for n in 0..40 {
                scratch.write(&format!("src/many/{n}.txt"), &format!("{n}\n"));
            }
            scratch.git(&["add", "-A"]);
            scratch.git(&["commit", "-q", "-m", "many"]);
            for n in 0..20 {
                scratch.write(&format!("src/new/{n}.txt"), &format!("{n}\n"));
            }
            let counter = Scratch::new("bounded-git");
            let (git, log) = crate::git::tests::counting(&counter);
            let counted = implementation(&git, scratch.path(), &project).expect("fingerprinted");
            assert_eq!(counted, fingerprint(&scratch, &project));
            assert_eq!(counted.paths, 64, "four, forty committed, and twenty new");
            let invocations = crate::git::tests::invocations(&log);
            assert!(
                invocations.len() <= 6,
                "{} processes: {invocations:#?}",
                invocations.len()
            );
        }

        /// Two clones of the same content fingerprint alike, wherever they are.
        #[test]
        fn the_same_content_fingerprints_alike_on_another_machine() {
            let (scratch, project) = repository("here");
            let clones = Scratch::new("there");
            run_git(
                clones.path(),
                &[
                    "clone",
                    "-q",
                    &scratch.path().display().to_string(),
                    "clone",
                ],
            );
            let there = clones.join("clone");
            let elsewhere = ProjectRoot::establish(&there).expect("the project is made");
            assert_eq!(
                implementation(&machine(), &there, &elsewhere).expect("the clone fingerprints"),
                fingerprint(&scratch, &project)
            );
        }

        /// An unmerged path holds no one content, so the fingerprint is refused, naming it.
        #[test]
        fn an_unmerged_path_refuses_the_fingerprint_naming_it() {
            let (scratch, project) = repository("unmerged");
            scratch.git(&["checkout", "-q", "-b", "theirs"]);
            scratch.write("src/invite.txt", "theirs\n");
            scratch.git(&["commit", "-q", "-a", "-m", "theirs"]);
            scratch.git(&["checkout", "-q", "main"]);
            scratch.write("src/invite.txt", "ours\n");
            scratch.git(&["commit", "-q", "-a", "-m", "ours"]);
            let merge = git_command(scratch.path())
                .args(["merge", "-q", "theirs"])
                .output()
                .expect("git runs");
            assert!(!merge.status.success(), "the merge was meant to conflict");
            assert_eq!(
                implementation(&machine(), scratch.path(), &project),
                Err(FingerprintFault::Unmerged(NonEmpty::one(String::from(
                    "src/invite.txt"
                ))))
            );
        }

        /// A project in a subdirectory of its repository excludes only its own changes,
        /// specifications, and marker, and the count is of the paths covered.
        #[test]
        fn a_project_in_a_subdirectory_excludes_only_its_own_paths() {
            let scratch = Scratch::new("nested");
            scratch.git(&["init", "-q", "-b", "main"]);
            scratch.write("tool/htmlspec/changes/x/tasks.html", "the project's\n");
            scratch.write("tool/htmlspec/specs/a/spec.html", "the project's\n");
            scratch.write("htmlspec/changes/y/tasks.html", "not the project's\n");
            scratch.write("tool/src/code.txt", "code\n");
            scratch.git(&["add", "-A"]);
            scratch.git(&["commit", "-q", "-m", "nested"]);
            let project =
                ProjectRoot::establish(&scratch.join("tool")).expect("the project is made");
            let git = machine();
            let before = implementation(&git, &scratch.join("tool"), &project)
                .expect("the tree fingerprints");
            assert_eq!(
                before.paths, 2,
                "the other directory's change and the code are covered, and nothing else"
            );

            scratch.write(
                "tool/htmlspec/changes/x/tasks.html",
                "the project's, edited\n",
            );
            assert_eq!(
                implementation(&git, &scratch.join("tool"), &project),
                Ok(before.clone())
            );
            scratch.write(
                "htmlspec/changes/y/tasks.html",
                "not the project's, edited\n",
            );
            assert_ne!(
                implementation(&git, &scratch.join("tool"), &project)
                    .expect("the tree fingerprints")
                    .digest,
                before.digest
            );
        }

        /// The count is of every path the digest covers.
        #[test]
        fn the_count_of_paths_covered_is_recorded() {
            let (scratch, project) = repository("count");
            // `.gitignore`, the two sources, and the link; the changes, the specifications, and
            // the marker are excluded.
            assert_eq!(fingerprint(&scratch, &project).paths, 4);
        }
    }
}
