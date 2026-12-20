//! The boundary: everything [`super::assess`] reads, read here and handed to it as values.
//!
//! The change `hold-a-change-to-the-project-s-commitments`, its task 4.4. The commitments in force
//! are read from Git's objects at the trusted base and never from the working tree, whose copies are
//! read only to report that they differ. A change's documents are fingerprinted canonically, its
//! units collected, and a stage's attempts read as bytes. Each read that can fail says why, and a
//! commitment that cannot be evaluated against is [`Unavailable`], never skipped (its design's
//! decision 9).

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{
    implementation, parse_attempt, AttemptNumber, Basis, ChangeDocument, ChangeDocuments,
    ChangeUnits, Check, Commitment, CommitmentName, Evaluated, Exclusions, FingerprintFault, Held,
    History, Implementation, Inputs, NonEmpty, RecordFault, Stage, TrustedBase, Unavailable,
    UnitId,
};
use crate::git::{EntryKind, Git, GitFault, ObjectName, Revision};
use crate::prerequisites::StepState;
use crate::project::ProjectRoot;
use crate::runbook_release::{
    changelog_headings, fingerprint_source, ContentDigest, CHANGELOG_FILE, VERSION_FILE,
};
use crate::version::RunbookVersion;

/// The trusted base where none is named: the branch a clone sets as its remote's head, which a
/// change's own commits cannot move (its design's decision 11).
pub const DEFAULT_BASE: &str = "origin/HEAD";

/// A commitment's specification, within its directory.
const SPECIFICATION: &str = "specification.html";

/// A commitment's tasks document, within its directory.
const TASKS: &str = "tasks.html";

/// Why a change's documents could not be read as an evaluation compares them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChangeFault {
    /// A document of the change could not be read, or has no canonical form to fingerprint.
    Unreadable {
        /// The document.
        document: ChangeDocument,
        /// Why not.
        error: String,
    },
}

/// What a change's documents hold now: their canonical fingerprints, and their units.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Change {
    /// The canonical fingerprint of each document the change holds.
    pub documents: ChangeDocuments,
    /// What the documents declare, for the units an answer names.
    pub units: ChangeUnits,
}

/// The commitments in force for one command: where they were read from, what they are, and which
/// working-tree copies differ from them. The same for every change the command assesses, so read
/// once however many it assesses (review of PR #117: `evaluate --check` read them again for each).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InForce {
    /// Where the commitments in force were read from, or why no trusted base could be read.
    pub basis: Result<Basis, GitFault>,
    /// The commitments the trusted base holds. Empty unless the basis is the trusted base.
    pub held: Held,
    /// The commitments whose working-tree copy differs from the base's.
    pub working_tree_differs: Vec<CommitmentName>,
}

impl InForce {
    /// Whether anything compares a change with these commitments: only where a trusted base was
    /// read and holds one. Elsewhere [`super::assess`] decides at its first two rules, unverifiable
    /// or none required, and reads nothing of the change.
    pub fn compares_a_change(&self) -> bool {
        matches!(self.basis, Ok(Basis::Trusted(_))) && !self.held.is_empty()
    }
}

/// Everything one change's evaluation is compared with that does not depend on the stage, read once
/// for every stage a command assesses.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Gathered {
    /// Where the commitments in force were read from, or why no trusted base could be read.
    pub basis: Result<Basis, GitFault>,
    /// The commitments the trusted base holds.
    pub held: Held,
    /// The commitments whose working-tree copy differs from the base's.
    pub working_tree_differs: Vec<CommitmentName>,
    /// The change's documents and units now, read only where [`InForce::compares_a_change`]: a
    /// project holding no commitment, or one whose base cannot be read, reads none of the change,
    /// so a document of it the formatter refuses does not stop an archival that compares nothing
    /// (review of PR #117).
    pub change: Option<Change>,
}

/// The boundary of one command: the machine's `git`, the project, and the directory the command runs
/// in.
///
/// The commitments and the trusted base are read in the repository holding the project, and the
/// implementation is the repository holding `working`. They are the same repository except under
/// `--store`, where the project lives in another (its design's decision 20).
pub struct Reader<'a> {
    git: Result<Git, GitFault>,
    project: &'a ProjectRoot,
    working: &'a Path,
    /// What each revision read holds, as its files and as read, so one command reads and validates
    /// a revision's commitments once however many of its gates ask.
    read: RefCell<BTreeMap<ObjectName, Read>>,
    /// The implementation fingerprint, taken the first time something compares or records it and
    /// never before, because it reads every file it covers.
    fingerprint: OnceCell<Result<Implementation, FingerprintFault>>,
}

/// One revision's commitments: each one's four files, and each as read.
#[derive(Clone)]
struct Read {
    sources: BTreeMap<CommitmentName, Sources>,
    held: Held,
}

impl<'a> Reader<'a> {
    /// The boundary for `project`, from the directory `working`, through `git` or why there is none.
    pub fn new(git: Result<Git, GitFault>, project: &'a ProjectRoot, working: &'a Path) -> Self {
        Self {
            git,
            project,
            working,
            read: RefCell::new(BTreeMap::new()),
            fingerprint: OnceCell::new(),
        }
    }

    /// The implementation fingerprint of the repository the command runs in, taken once a command,
    /// the first time it is asked for.
    ///
    /// **Asked for only where it is needed**: by [`Self::inputs`] where an archive attempt is
    /// compared with it, and by [`Self::evaluated`] where an attempt records it. Fingerprinting
    /// reads every file it covers, which a project holding no commitment, or a change with no
    /// archive attempt, would otherwise pay on every `status` (found on review of group 6).
    pub fn fingerprint(&self) -> Result<Implementation, FingerprintFault> {
        self.fingerprint
            .get_or_init(|| match self.git() {
                Ok(git) => implementation(git, self.working, self.project),
                Err(fault) => Err(FingerprintFault::Git(fault)),
            })
            .clone()
    }

    /// Whether this command has fingerprinted the implementation yet, for the tests that hold it
    /// to being read only where it is compared.
    #[cfg(test)]
    pub(crate) fn has_fingerprinted(&self) -> bool {
        self.fingerprint.get().is_some()
    }

    /// The machine's `git`, where there is one.
    pub fn git(&self) -> Result<&Git, GitFault> {
        self.git.as_ref().map_err(Clone::clone)
    }

    /// The project.
    pub fn project(&self) -> &ProjectRoot {
        self.project
    }

    /// The trusted base and the commitments it holds.
    ///
    /// A named revision never falls back. Where none is named and `origin/HEAD` cannot be read, a
    /// working tree holding no commitment is the basis of nowhere, and one holding a commitment is a
    /// basis that could not be read (its design's decision 12).
    pub fn basis(&self, trusted: Option<&str>) -> (Result<Basis, GitFault>, Held) {
        let named = trusted.unwrap_or(DEFAULT_BASE);
        let resolved = self
            .git()
            .and_then(|git| git.resolve(self.project.path(), named));
        match resolved {
            Ok(revision) => match self.read_held_at(&revision) {
                Ok(held) => (
                    Ok(Basis::Trusted(TrustedBase {
                        named: named.to_owned(),
                        revision,
                    })),
                    held,
                ),
                Err(fault) => (Err(fault), Held::default()),
            },
            Err(fault) if trusted.is_none() && !self.working_tree_holds_a_commitment() => {
                (Ok(Basis::NoneAnywhere { why: fault }), Held::default())
            }
            Err(fault) => (Err(fault), Held::default()),
        }
    }

    /// The commitments `revision` holds under the project's `htmlspec/commitments/`, read from Git's
    /// objects, each validated as `new commitment` validates one before writing it.
    ///
    /// An entry of the place that is not a directory is no commitment, and is passed over.
    pub fn read_held_at(&self, revision: &Revision) -> Result<Held, GitFault> {
        Ok(self.read_at(revision)?.held)
    }

    /// What `revision` holds, read once a command.
    ///
    /// **Two `git` processes, however many commitments it holds**: one `git ls-tree -r` lists every
    /// file beneath the place, and one `git cat-file --batch` reads each commitment's four files
    /// (review of PR #117: each file took two processes). A commitment is each directory directly
    /// beneath the place; a file there is no commitment, and is passed over.
    fn read_at(&self, revision: &Revision) -> Result<Read, GitFault> {
        if let Some(read) = self.read.borrow().get(revision.object()) {
            return Ok(read.clone());
        }
        let git = self.git()?;
        let place = self.in_repository(git, &self.project.commitments())?;
        let listed = git.list_tree_recursive(self.project.path(), revision, &place)?;
        let beneath = format!("{place}/");
        let mut directories: BTreeMap<CommitmentName, BTreeMap<&str, ObjectName>> = BTreeMap::new();
        for entry in &listed {
            let Some((directory, file)) = entry
                .path
                .strip_prefix(&beneath)
                .and_then(|rest| rest.split_once('/'))
            else {
                continue;
            };
            let Some(name) = CommitmentName::parse(directory) else {
                continue;
            };
            let files = directories.entry(name).or_default();
            if entry.kind == EntryKind::Blob
                && [SPECIFICATION, TASKS, VERSION_FILE, CHANGELOG_FILE].contains(&file)
            {
                files.insert(file, entry.object.clone());
            }
        }
        let wanted: Vec<ObjectName> = directories
            .values()
            .flat_map(|files| files.values().cloned())
            .collect();
        let contents: BTreeMap<ObjectName, Vec<u8>> = wanted
            .iter()
            .cloned()
            .zip(git.read_objects(self.project.path(), &wanted)?)
            .collect();
        let mut sources = BTreeMap::new();
        let mut entries = Vec::new();
        for (name, files) in directories {
            // Looked up rather than taken, because two files with one content are one object.
            let read = |file: &str| {
                files
                    .get(file)
                    .and_then(|object| contents.get(object).cloned())
            };
            let files = Sources {
                specification: read(SPECIFICATION),
                tasks: read(TASKS),
                version: read(VERSION_FILE),
                changelog: read(CHANGELOG_FILE),
            };
            sources.insert(name.clone(), files.clone());
            entries
                .push(commitment_of(self.project, name.clone(), files).map_err(|why| (name, why)));
        }
        let read = Read {
            sources,
            held: Held::new(entries),
        };
        self.read
            .borrow_mut()
            .insert(revision.object().clone(), read.clone());
        Ok(read)
    }

    /// The commitments the working tree holds, read only to report a difference from the base's, or
    /// why the place could not be read.
    pub fn read_held_in_tree(&self) -> Result<Held, String> {
        let place = self.project.commitments();
        let entries = match std::fs::read_dir(&place) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Held::default())
            }
            Err(error) => return Err(format!("{} could not be read: {error}", place.display())),
        };
        let mut held = Vec::new();
        for entry in entries {
            let entry =
                entry.map_err(|error| format!("{} could not be read: {error}", place.display()))?;
            if !entry.path().is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().and_then(CommitmentName::parse) else {
                continue;
            };
            let sources = Sources::in_directory(&entry.path());
            held.push(
                commitment_of(self.project, name.clone(), sources).map_err(|why| (name, why)),
            );
        }
        Ok(Held::new(held))
    }

    /// Whether the working tree holds a commitment, which decides whether no trusted revision means
    /// none is required. A place that cannot be read is taken to hold one, so it is never read as
    /// needing none.
    fn working_tree_holds_a_commitment(&self) -> bool {
        self.read_held_in_tree()
            .map_or(true, |held| !held.is_empty())
    }

    /// The commitments whose working-tree copy differs from what `revision` holds, in name order:
    /// added, removed, or any of its four files holding other bytes. Reported, never decisive, so
    /// the copies are compared as files and never validated.
    pub fn working_tree_differs(&self, revision: &Revision) -> Vec<CommitmentName> {
        let Ok(base) = self.read_at(revision) else {
            return Vec::new();
        };
        let tree = self.tree_sources();
        let names: BTreeSet<&CommitmentName> = base.sources.keys().chain(tree.keys()).collect();
        names
            .into_iter()
            .filter(|name| base.sources.get(name) != tree.get(name))
            .cloned()
            .collect()
    }

    /// Each commitment directory's four files, as the working tree holds them.
    fn tree_sources(&self) -> BTreeMap<CommitmentName, Sources> {
        let Ok(entries) = std::fs::read_dir(self.project.commitments()) else {
            return BTreeMap::new();
        };
        entries
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| {
                let name = entry.file_name().to_str().and_then(CommitmentName::parse)?;
                Some((name, Sources::in_directory(&entry.path())))
            })
            .collect()
    }

    /// `path`, a place within the project, as the repository holding the project names it.
    fn in_repository(&self, git: &Git, path: &Path) -> Result<String, GitFault> {
        let top = crate::project::canonical(&git.top_level(self.project.path())?);
        let root = crate::project::canonical(self.project.path());
        let outside = || GitFault::Failed {
            said: format!(
                "{} is not inside the repository at {}",
                root.display(),
                top.display()
            ),
        };
        let within = root.strip_prefix(&top).map_err(|_| outside())?;
        let beneath = path
            .strip_prefix(self.project.path())
            .map_err(|_| outside())?;
        let joined = within.join(beneath);
        let mut words = Vec::new();
        for component in joined.components() {
            let word = component
                .as_os_str()
                .to_str()
                .ok_or_else(|| GitFault::Failed {
                    said: format!("{} is not a path Git names in UTF-8", joined.display()),
                })?;
            words.push(word.to_owned());
        }
        Ok(words.join("/"))
    }

    /// What the change whose directory is `change` holds now: each document's canonical
    /// fingerprint and every unit the documents declare.
    ///
    /// **An archived change is fingerprinted as it reads from its active place.** Archival rewrites
    /// each reference that would reach another file from the archive, so a document's bytes move
    /// with the change while its content does not. Each document of an archived change is read as
    /// it would be re-expressed back at an active change's depth, which is the text it held when an
    /// evaluation fingerprinted it, so archival leaves an archive attempt fresh.
    pub fn read_change(&self, change: &Path) -> Result<Change, ChangeFault> {
        let relocation = self.relocation(change);
        let mut documents = BTreeMap::new();
        let mut projections = BTreeMap::new();
        for document in ChangeDocument::ALL {
            let path = change.join(document.file_name());
            let source = match std::fs::read_to_string(&path) {
                Ok(source) => source,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(ChangeFault::Unreadable {
                        document,
                        error: error.to_string(),
                    })
                }
            };
            let read = match &relocation {
                Some(moved) => htmlspec_format::relocate(&source, moved).source,
                None => source.clone(),
            };
            let digest = fingerprint_source(&read, document.file_name())
                .map_err(|error| ChangeFault::Unreadable { document, error })?;
            documents.insert(document, digest);
            projections.insert(
                document,
                htmlspec_parse::project(&htmlspec_parse::parse_document(&source).document),
            );
        }
        Ok(Change {
            documents: ChangeDocuments(documents),
            units: units_of(&projections),
        })
    }

    /// The move from an archived change's place back to an active change's depth, where `change` is
    /// archived.
    fn relocation(&self, change: &Path) -> Option<htmlspec_format::Move> {
        if !self.project.is_archived_change(change) {
            return None;
        }
        let name = change.file_name()?;
        htmlspec_format::Move::between(
            &crate::project::canonical(change),
            &crate::project::canonical(&self.project.changes()).join(name),
        )
        .ok()
    }

    /// The commitments in force against the trusted base `trusted` names, or `origin/HEAD`: read
    /// once a command, and handed to [`Self::gather`] for each change it assesses.
    pub fn in_force(&self, trusted: Option<&str>) -> InForce {
        let (basis, held) = self.basis(trusted);
        let working_tree_differs = match &basis {
            Ok(Basis::Trusted(base)) => self.working_tree_differs(&base.revision),
            _ => Vec::new(),
        };
        InForce {
            basis,
            held,
            working_tree_differs,
        }
    }

    /// Everything about `change` that every stage is compared with, against `in_force`.
    ///
    /// **The basis comes first**, and the change is read only where something compares it. Where
    /// the base holds no commitment, or cannot be read, every stage's verdict is decided without
    /// the change, so a document of it that cannot be fingerprinted is no fault here, and archival
    /// proceeds as it did at 1.4.0 (review of PR #117).
    pub fn gather(&self, in_force: &InForce, change: &Path) -> Result<Gathered, ChangeFault> {
        let change_read = if in_force.compares_a_change() {
            Some(self.read_change(change)?)
        } else {
            None
        };
        Ok(Gathered {
            basis: in_force.basis.clone(),
            held: in_force.held.clone(),
            working_tree_differs: in_force.working_tree_differs.clone(),
            change: change_read,
        })
    }

    /// The inputs of `stage`'s assessment of `change`: what `gathered` holds, the stage's attempts,
    /// and, where the current attempt parses, the commitments at the revision it pinned and whether
    /// that revision is the trusted base or its ancestor.
    ///
    /// The implementation is fingerprinted only where [`super::assess`] compares it: at the archive
    /// stage, where the base holds a commitment and the current attempt parses. Everywhere else it
    /// is left unread, and its absence decides nothing. The change's documents and units are empty
    /// where [`Self::gather`] left the change unread, which is only where `assess` decides before it
    /// reads them; and empty documents could only make an attempt stale, never fresh.
    pub fn inputs(&self, gathered: &Gathered, change: &Path, stage: Stage) -> Inputs {
        let history = read_history(change, stage);
        let current = match (&gathered.basis, &history) {
            (Ok(Basis::Trusted(base)), Ok(Some(history))) => {
                let (number, bytes) = &history.current;
                parse_attempt(stage, *number, bytes)
                    .ok()
                    .map(|attempt| (base, attempt))
            }
            _ => None,
        };
        let (at_attempt, ancestry) = match (&current, self.git()) {
            // An attempt pinned to the base itself, the common case, is its own ancestor and holds
            // what the base holds, so neither is read again.
            (Some((base, attempt)), Ok(_))
                if &attempt.trusted.revision == base.revision.object() =>
            {
                (Some(Ok(gathered.held.clone())), Some(Ok(true)))
            }
            (Some((base, attempt)), Ok(git)) => {
                let pinned = &attempt.trusted.revision;
                let ancestry = git.is_ancestor(self.project.path(), pinned, &base.revision);
                let at_attempt = git
                    .resolve(self.project.path(), pinned.as_str())
                    .and_then(|revision| self.read_held_at(&revision));
                (Some(at_attempt), Some(ancestry))
            }
            _ => (None, None),
        };
        let compared = stage == Stage::Archive && current.is_some() && !gathered.held.is_empty();
        let (documents, units) = match &gathered.change {
            Some(change) => (change.documents.clone(), change.units.clone()),
            None => (ChangeDocuments::default(), ChangeUnits::default()),
        };
        Inputs {
            basis: gathered.basis.clone(),
            held: gathered.held.clone(),
            working_tree_differs: gathered.working_tree_differs.clone(),
            history,
            at_attempt,
            ancestry,
            documents,
            implementation: compared.then(|| self.fingerprint()),
            units,
        }
    }

    /// The inputs of `stage`'s assessment of `change`, against the trusted base `trusted` names, or
    /// `origin/HEAD`: [`Self::in_force`], [`Self::gather`], and [`Self::inputs`] at once, for a test
    /// that reads one change.
    #[cfg(test)]
    pub(crate) fn read_inputs(
        &self,
        change: &Path,
        stage: Stage,
        trusted: Option<&str>,
    ) -> Result<Inputs, ChangeFault> {
        let gathered = self.gather(&self.in_force(trusted), change)?;
        Ok(self.inputs(&gathered, change, stage))
    }

    /// What an attempt written now records it evaluated: the commit HEAD names in the repository the
    /// command runs in, whether what the fingerprint covers differs from it, the implementation
    /// fingerprint, and the document fingerprints of `change`.
    ///
    /// `modified` is true where a tracked file outside the exclusions differs from HEAD, and where
    /// the fingerprint covers an untracked file, because HEAD alone then does not hold what was
    /// evaluated.
    pub fn evaluated(&self, change: &Change) -> Result<Evaluated, String> {
        let git = self.git().map_err(|fault| fault.to_string())?;
        let implementation = self
            .fingerprint()
            .map_err(|fault| format!("the implementation could not be fingerprinted: {fault}"))?;
        let head = git
            .head(self.working)
            .map_err(|fault| format!("HEAD could not be read: {fault}"))?;
        let excluded = self.exclusions().map_err(|fault| fault.to_string())?;
        let differs = |fault: &dyn std::fmt::Display| {
            format!(
                "whether what the fingerprint covers differs from HEAD could not be read: {fault}"
            )
        };
        let modified = git
            .modified(self.working, &excluded)
            .map_err(|fault| differs(&fault))?
            || super::holds_untracked_covered(git, self.working, self.project)
                .map_err(|fault| differs(&fault))?;
        Ok(Evaluated {
            head: head.object().clone(),
            modified,
            implementation,
            documents: change.documents.clone(),
        })
    }

    /// The names of the archived changes `revision` holds, by their directories in the project's
    /// archive.
    pub fn archived_at(&self, revision: &Revision) -> Result<BTreeSet<String>, GitFault> {
        let git = self.git()?;
        let place = self.in_repository(git, &self.project.archive())?;
        Ok(git
            .list_tree(self.project.path(), revision, &place)?
            .into_iter()
            .filter(|entry| entry.kind == EntryKind::Tree)
            .map(|entry| entry.name().to_owned())
            .collect())
    }

    /// The names of the project's changes whose directory beneath `htmlspec/changes/` differs between
    /// `revision` and the working tree: a tracked file beneath it that differs, committed or not, or
    /// a file Git would add there. A change the revision does not hold differs wherever the working
    /// tree holds a file of it. Two `git` processes, however many changes there are.
    pub fn active_changes_differing_from(
        &self,
        revision: &Revision,
    ) -> Result<BTreeSet<String>, GitFault> {
        let git = self.git()?;
        let place = self.in_repository(git, &self.project.changes())?;
        let beneath = format!("{place}/");
        Ok(git
            .differing_beneath(self.project.path(), revision, &place)?
            .iter()
            .filter_map(|path| {
                let rest = path.strip_prefix(beneath.as_bytes())?;
                let name = rest.split(|byte| *byte == b'/').next()?;
                (!name.is_empty() && name.len() < rest.len())
                    .then(|| String::from_utf8_lossy(name).into_owned())
            })
            .collect())
    }

    /// The repository-relative paths the implementation fingerprint excludes, for the repository
    /// holding `working`, as [`Git::modified`] takes them.
    pub fn exclusions(&self) -> Result<Vec<String>, FingerprintFault> {
        let git = self.git().map_err(FingerprintFault::Git)?;
        let top = git.top_level(self.working).map_err(FingerprintFault::Git)?;
        Ok(Exclusions::of(&top, self.project)?.as_strings())
    }
}

/// A stage's attempts in the change whose directory is `change`, refusing a gap, a number given
/// twice, and an entry that is no attempt.
///
/// A hidden entry is passed over: the temporary file `evaluate` writes before it links an attempt
/// into place is one, and so is what a file manager leaves. None of them is an attempt, and a
/// removed attempt is caught by the seal the next one carries, not by what else the directory holds.
pub fn read_history(change: &Path, stage: Stage) -> Result<Option<History>, NonEmpty<RecordFault>> {
    let directory = ProjectRoot::evaluations(change, stage);
    let unreadable = |name: String, error: std::io::Error| RecordFault::Unreadable {
        name,
        error: error.to_string(),
    };
    let entries = match std::fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(NonEmpty::one(unreadable(
                directory.display().to_string(),
                error,
            )))
        }
    };
    let mut faults = Vec::new();
    let mut attempts: Vec<(AttemptNumber, Vec<u8>)> = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                faults.push(unreadable(directory.display().to_string(), error));
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let is_file = std::fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_file());
        let Some(number) = AttemptNumber::of_file_name(&name).filter(|_| is_file) else {
            faults.push(RecordFault::Stray { name });
            continue;
        };
        match std::fs::read(&path) {
            Ok(bytes) => attempts.push((number, bytes)),
            Err(error) => faults.push(unreadable(name, error)),
        }
    }
    match (NonEmpty::new(faults), History::new(attempts)) {
        (None, history) => history,
        (Some(faults), Ok(_)) => Err(faults),
        (Some(faults), Err(more)) => Err(faults.followed_by(more.into_vec())),
    }
}

/// The four files a commitment is, as one place holds them, each absent where it holds none.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Sources {
    specification: Option<Vec<u8>>,
    tasks: Option<Vec<u8>>,
    version: Option<Vec<u8>>,
    changelog: Option<Vec<u8>>,
}

impl Sources {
    /// The four files in `directory`, each absent where it cannot be read.
    fn in_directory(directory: &Path) -> Self {
        let read = |file: &str| std::fs::read(directory.join(file)).ok();
        Self {
            specification: read(SPECIFICATION),
            tasks: read(TASKS),
            version: read(VERSION_FILE),
            changelog: read(CHANGELOG_FILE),
        }
    }
}

/// The commitment `sources` make, or the first cause decision 9 names that makes it unavailable.
///
/// Each document is validated where `new commitment` writes it, against the store beside it, so a
/// commitment read from Git is held to what one written now would be.
fn commitment_of(
    project: &ProjectRoot,
    name: CommitmentName,
    sources: Sources,
) -> Result<Commitment, Unavailable> {
    let directory = project.commitment(name.as_str());
    let text = |file: &str, bytes: Option<Vec<u8>>| -> Result<String, Unavailable> {
        let bytes = bytes.ok_or_else(|| Unavailable::Unreadable(format!("it has no {file}")))?;
        String::from_utf8(bytes)
            .map_err(|_| Unavailable::Unreadable(format!("its {file} is not UTF-8")))
    };
    let specification = text(SPECIFICATION, sources.specification)?;
    let tasks = text(TASKS, sources.tasks)?;

    let mut projections = Vec::with_capacity(2);
    for (file, kind, source) in [
        (SPECIFICATION, "specification", &specification),
        (TASKS, "tasks", &tasks),
    ] {
        let outcome = htmlspec_parse::parse_document(source);
        if !outcome.is_recovery_free() {
            return Err(Unavailable::Unreadable(format!(
                "its {file} needs the parser to recover from its markup"
            )));
        }
        let projection = htmlspec_parse::project(&outcome.document);
        if projection.model.kind.as_deref() != Some(kind) {
            return Err(Unavailable::NotOfItsKind {
                document: file,
                declared: projection.model.kind.clone(),
            });
        }
        let report = crate::commands::validate_source_at(source, &directory.join(file));
        if !report.is_accepted() {
            return Err(Unavailable::Invalid(
                report
                    .diagnostics
                    .into_iter()
                    .filter(|diagnostic| diagnostic.severity == htmlspec_validate::Severity::Error)
                    .collect(),
            ));
        }
        projections.push(projection);
    }
    let kept: Vec<String> = projections
        .iter()
        .flat_map(|projection| crate::commands::example_content_in(projection).named())
        .collect();
    if !kept.is_empty() {
        return Err(Unavailable::ExampleContent(kept));
    }

    let version_text = sources
        .version
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .ok_or_else(|| Unavailable::NoVersion(format!("it has no {VERSION_FILE}")))?;
    let version = RunbookVersion::parse(&version_text).map_err(|error| {
        Unavailable::NoVersion(format!(
            "its {VERSION_FILE} does not hold a version: {error}"
        ))
    })?;
    let changelog = sources
        .changelog
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .ok_or_else(|| Unavailable::Unreadable(format!("it has no {CHANGELOG_FILE}")))?;
    if !changelog_headings(&changelog).contains(&version) {
        return Err(Unavailable::NoChangelogHeading(version));
    }

    let Some(specification_projection) = projections.first() else {
        return Err(Unavailable::NoCheck);
    };
    let mut checks = Vec::new();
    for verification in &specification_projection.model.verifications {
        let Some(id) = verification.id.as_deref().and_then(UnitId::parse) else {
            return Err(Unavailable::Unreadable(String::from(
                "a check declares no identifier",
            )));
        };
        if crate::prerequisites::outcome_of(verification) != Some("not-run") {
            return Err(Unavailable::CheckRecordsAnOutcome(id));
        }
        let names: Vec<UnitId> = verification
            .references
            .iter()
            .filter(|reference| {
                reference.origin == htmlspec_parse::model::ReferenceOrigin::Attribute
            })
            .filter_map(|reference| UnitId::parse(&reference.target))
            .collect();
        let Some(names) = NonEmpty::new(names) else {
            return Err(Unavailable::CheckNamesNothing(id));
        };
        let question = htmlspec_parse::model::HeadingName::of(
            verification.title.as_deref().unwrap_or_default(),
            Some(id.as_str()),
        )
        .as_str()
        .to_owned();
        checks.push(Check {
            id,
            question,
            names,
        });
    }
    let checks = NonEmpty::new(checks).ok_or(Unavailable::NoCheck)?;

    Ok(Commitment {
        name,
        version,
        specification: fingerprint_document(&specification, SPECIFICATION)?,
        tasks: fingerprint_document(&tasks, TASKS)?,
        checks,
    })
}

/// A commitment document's canonical fingerprint.
fn fingerprint_document(source: &str, file: &str) -> Result<ContentDigest, Unavailable> {
    fingerprint_source(source, file).map_err(Unavailable::Unreadable)
}

/// What a change's documents declare: every unit's identifier, each task's state from its tasks
/// document, and every identifier its specification marks `removed`.
fn units_of(projections: &BTreeMap<ChangeDocument, htmlspec_parse::Projection>) -> ChangeUnits {
    let mut units = BTreeSet::new();
    for projection in projections.values() {
        units.extend(
            projection
                .model
                .units()
                .into_iter()
                .filter_map(|unit| unit.id.and_then(UnitId::parse)),
        );
    }
    let tasks: BTreeMap<UnitId, StepState> = projections
        .get(&ChangeDocument::Tasks)
        .into_iter()
        .flat_map(|projection| &projection.model.tasks)
        .filter_map(|task| Some((UnitId::parse(task.id.as_deref()?)?, StepState::of(task))))
        .collect();
    let removed: BTreeSet<UnitId> = projections
        .get(&ChangeDocument::Specification)
        .into_iter()
        .flat_map(|projection| projection.model.units())
        .filter(|unit| unit.change == "removed")
        .filter_map(|unit| unit.id.and_then(UnitId::parse))
        .collect();
    ChangeUnits {
        units,
        tasks,
        removed,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    //! The boundary's tests, on scratch repositories made with the machine's `git`. None reads this
    //! repository's history.

    use super::*;
    use crate::commitments::{skeleton, Evaluated, Unavailable};
    use crate::git::tests::{machine, run_git, Scratch};

    /// A specification of a commitment, with each requirement and the checks that name it, in
    /// the order given.
    pub(crate) fn specification(subject: &str, requirements: &[(&str, &[(&str, &str)])]) -> String {
        let mut units = String::new();
        let mut checks = String::new();
        for (requirement, asked) in requirements {
            let tail = requirement.trim_start_matches("req-");
            units.push_str(&format!(
                "<section class=\"requirement\" id=\"{requirement}\" data-change=\"unchanged\">\n\
                 <h3>What {requirement} asks</h3>\n<p>A change MUST meet {requirement}.</p>\n\
                 <article class=\"scenario\" id=\"scenario-{tail}\" data-change=\"unchanged\">\n\
                 <h4>When it arises</h4>\n<dl>\n<dt>Given</dt>\n<dd>A change.</dd>\n\
                 <dt>When</dt>\n<dd>It is evaluated.</dd>\n<dt>Then</dt>\n<dd>It meets it.</dd>\n\
                 </dl>\n</article>\n\
                 </section>\n"
            ));
            for (check, question) in *asked {
                checks.push_str(&format!(
                    "<section class=\"verification\" id=\"{check}\" data-change=\"unchanged\" \
                     data-outcome=\"not-run\" data-refs=\"{requirement}\">\n\
                     <h3>{question} <span class=\"hs-id\">{check}</span></h3>\n\
                     <p data-field=\"method\">Read the change.</p>\n</section>\n"
                ));
            }
        }
        document("specification", subject, &format!("{units}{checks}"))
    }

    /// A tasks document of a commitment, holding one kind of work.
    pub(crate) fn tasks(subject: &str) -> String {
        document(
            "tasks",
            subject,
            "<ul>\n<li class=\"task\" id=\"task-test-a-refusal\" data-change=\"unchanged\" \
             data-state=\"todo\">\n<h3>Test a refusal</h3>\n</li>\n</ul>\n",
        )
    }

    /// A document of `kind` holding `body`, with no asset reference, so it validates with no store.
    pub(crate) fn document(kind: &str, subject: &str, body: &str) -> String {
        format!(
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta content=\"1.0.0\" name=\"htmlspec-version\">\n\
             <meta content=\"{kind}\" name=\"htmlspec-kind\">\n<title>{subject}</title>\n</head>\n\
             <body>\n<header>\n<h1>{subject}</h1>\n<p>What {subject} is for.</p>\n</header>\n\
             <main>\n{body}</main>\n</body>\n</html>\n"
        )
    }

    /// Writes a commitment's four files at `name`, from `specification`.
    pub(crate) fn write_commitment(scratch: &Scratch, name: &str, specification: &str) {
        let at = |file: &str| format!("htmlspec/commitments/{name}/{file}");
        scratch.write(&at("specification.html"), specification);
        scratch.write(&at("tasks.html"), &tasks(name));
        scratch.write(&at("VERSION"), "0.1.0\n");
        scratch.write(
            &at("CHANGELOG.md"),
            "# Changelog\n\n## 0.1.0\n\nThe first.\n",
        );
    }

    /// A repository holding a project, with its commitments committed to `main`.
    pub(crate) fn repository(
        label: &str,
        commitments: &[(&str, String)],
    ) -> (Scratch, ProjectRoot) {
        let scratch = Scratch::new(label);
        scratch.git(&["init", "-q", "-b", "main"]);
        let project = ProjectRoot::establish(scratch.path()).expect("the project is made");
        scratch.write("src/code.txt", "code\n");
        for (name, text) in commitments {
            write_commitment(&scratch, name, text);
        }
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "the commitments"]);
        (scratch, project)
    }

    pub(crate) fn security() -> String {
        specification(
            "Security",
            &[
                (
                    "req-name-who-may-act",
                    &[(
                        "verify-the-principal-is-named",
                        "Is the authorized principal named?",
                    )],
                ),
                (
                    "req-test-the-refused-request",
                    &[(
                        "verify-refusals-are-tested",
                        "Are unauthorized requests covered by tests?",
                    )],
                ),
            ],
        )
    }

    fn head(scratch: &Scratch) -> Revision {
        machine().head(scratch.path()).expect("HEAD resolves")
    }

    fn reader<'a>(scratch: &'a Scratch, project: &'a ProjectRoot) -> Reader<'a> {
        Reader::new(Ok(machine()), project, scratch.path())
    }

    fn name(text: &str) -> CommitmentName {
        CommitmentName::parse(text).expect("a name")
    }

    /// Each cause design decision 9 names makes a commitment unavailable, and a sound one beside
    /// them is read whole.
    #[test]
    fn each_cause_of_unavailable_is_found_at_the_revision() {
        let one_check = |subject: &str, outcome: &str, refs: &str| {
            document(
                "specification",
                subject,
                &format!(
                    "<section class=\"requirement\" id=\"req-a\" data-change=\"unchanged\">\n\
                     <h3>A</h3>\n<p>A change MUST do A.</p>\n\
                     <article class=\"scenario\" id=\"scenario-a\" data-change=\"unchanged\">\n\
                     <h4>A arises</h4>\n<dl>\n<dt>Given</dt>\n<dd>A change.</dd>\n\
                     <dt>When</dt>\n<dd>It is read.</dd>\n<dt>Then</dt>\n<dd>It does A.</dd>\n\
                     </dl>\n</article>\n</section>\n\
                     <section class=\"verification\" id=\"verify-a\" data-change=\"unchanged\" \
                     data-outcome=\"{outcome}\"{refs}>\n<h3>Does it do A?</h3>\n\
                     <p data-field=\"method\">Read it.</p>\n</section>\n"
                ),
            )
        };
        let (scratch, project) = repository(
            "unavailable",
            &[
                ("sound", security()),
                ("recovering", security().replace("<main>", "<main></span>")),
                (
                    "invalid",
                    security().replace(
                        "req-test-the-refused-request\" data-change",
                        "req-name-who-may-act\" data-change",
                    ),
                ),
                (
                    "example",
                    security().replace("req-name-who-may-act", "req-commitment-example"),
                ),
                ("no-check", specification("No check", &[("req-a", &[])])),
                (
                    "records-an-outcome",
                    one_check("Outcome", "passed", " data-refs=\"req-a\""),
                ),
                (
                    "names-nothing",
                    one_check("Nothing", "not-run", "")
                        .replace("Read it.", "Read <a href=\"#req-a\">what A asks</a>."),
                ),
                (
                    "of-another-kind",
                    security().replace("content=\"specification\"", "content=\"tasks\""),
                ),
                ("no-version", security()),
                ("bad-version", security()),
                ("no-heading", security()),
                ("no-tasks", security()),
            ],
        );
        for (name, file, content) in [
            ("bad-version", "VERSION", Some("one\n")),
            (
                "no-heading",
                "CHANGELOG.md",
                Some("# Changelog\n\n## 0.0.9\n"),
            ),
            ("no-version", "VERSION", None),
            ("no-tasks", "tasks.html", None),
        ] {
            let path = format!("htmlspec/commitments/{name}/{file}");
            match content {
                Some(content) => scratch.write(&path, content),
                None => std::fs::remove_file(scratch.join(&path)).expect("removed"),
            }
        }
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "the defects"]);

        let held = reader(&scratch, &project)
            .read_held_at(&head(&scratch))
            .expect("the revision reads");
        let cause = |text: &str| held.get(&name(text)).cloned().expect("held");
        assert!(cause("sound").is_ok(), "{:?}", cause("sound"));
        assert!(
            matches!(cause("recovering"), Err(Unavailable::Unreadable(why)) if why.contains("recover")),
            "{:?}",
            cause("recovering")
        );
        assert!(
            matches!(cause("invalid"), Err(Unavailable::Invalid(found)) if !found.is_empty()),
            "{:?}",
            cause("invalid")
        );
        assert!(
            matches!(cause("example"), Err(Unavailable::ExampleContent(kept)) if kept.contains(&String::from("req-commitment-example"))),
            "{:?}",
            cause("example")
        );
        assert_eq!(cause("no-check"), Err(Unavailable::NoCheck));
        assert_eq!(
            cause("records-an-outcome"),
            Err(Unavailable::CheckRecordsAnOutcome(
                UnitId::parse("verify-a").expect("an id")
            ))
        );
        assert_eq!(
            cause("names-nothing"),
            Err(Unavailable::CheckNamesNothing(
                UnitId::parse("verify-a").expect("an id")
            ))
        );
        assert!(
            matches!(
                cause("of-another-kind"),
                Err(Unavailable::NotOfItsKind {
                    document: "specification.html",
                    ..
                })
            ),
            "{:?}",
            cause("of-another-kind")
        );
        assert!(matches!(
            cause("no-version"),
            Err(Unavailable::NoVersion(_))
        ));
        assert!(matches!(
            cause("bad-version"),
            Err(Unavailable::NoVersion(_))
        ));
        assert_eq!(
            cause("no-heading"),
            Err(Unavailable::NoChangelogHeading(
                RunbookVersion::parse("0.1.0").expect("a version")
            ))
        );
        assert!(
            matches!(cause("no-tasks"), Err(Unavailable::Unreadable(why)) if why.contains("tasks.html")),
            "{:?}",
            cause("no-tasks")
        );
    }

    /// A commitment edited in the working tree is read as the revision holds it, and the working
    /// tree's copy is read only to report that it differs.
    #[test]
    fn a_commitment_edited_in_the_working_tree_is_read_as_the_revision_holds_it() {
        let (scratch, project) = repository("edited", &[("security", security())]);
        let revision = head(&scratch);
        let weakened = specification(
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
        write_commitment(&scratch, "drafted", &security());

        let reader = reader(&scratch, &project);
        let held = reader.read_held_at(&revision).expect("the revision reads");
        let at_revision = held
            .get(&name("security"))
            .cloned()
            .expect("held")
            .expect("sound");
        assert_eq!(
            at_revision.checks.as_slice().len(),
            2,
            "the revision's two checks"
        );
        assert!(
            held.get(&name("drafted")).is_none(),
            "a drafted commitment is not in force"
        );

        let tree = reader.read_held_in_tree().expect("the working tree reads");
        let in_tree = tree
            .get(&name("security"))
            .cloned()
            .expect("held")
            .expect("sound");
        assert_eq!(
            in_tree.checks.as_slice().len(),
            1,
            "the working tree's one check"
        );
        assert_eq!(
            reader.working_tree_differs(&revision),
            vec![name("drafted"), name("security")]
        );
    }

    /// A commitment's checks are read in document order, each with its question and what it names.
    #[test]
    fn the_checks_are_read_in_document_order() {
        let ordered = specification(
            "Ordered",
            &[
                ("req-zulu", &[("verify-zulu", "Is zulu met?")]),
                (
                    "req-alpha",
                    &[
                        ("verify-alpha", "Is alpha met?"),
                        ("verify-mike", "Is mike met?"),
                    ],
                ),
            ],
        );
        let (scratch, project) = repository("order", &[("ordered", ordered)]);
        let held = reader(&scratch, &project)
            .read_held_at(&head(&scratch))
            .expect("the revision reads");
        let commitment = held
            .get(&name("ordered"))
            .cloned()
            .expect("held")
            .expect("sound");
        let read: Vec<(&str, &str, Vec<&str>)> = commitment
            .checks
            .as_slice()
            .iter()
            .map(|check| {
                (
                    check.id.as_str(),
                    check.question.as_str(),
                    check.names.as_slice().iter().map(UnitId::as_str).collect(),
                )
            })
            .collect();
        assert_eq!(
            read,
            vec![
                ("verify-zulu", "Is zulu met?", vec!["req-zulu"]),
                ("verify-alpha", "Is alpha met?", vec!["req-alpha"]),
                ("verify-mike", "Is mike met?", vec!["req-alpha"]),
            ]
        );
        assert_eq!(commitment.version.to_string(), "0.1.0");
    }

    /// A named base never falls back. With none named and no `origin/HEAD`, a working tree holding
    /// no commitment is the basis of nowhere, and one holding a commitment is unreadable.
    #[test]
    fn the_basis_falls_back_only_where_nothing_was_named_and_nothing_is_held() {
        let (scratch, project) = repository("basis", &[]);
        let reader = reader(&scratch, &project);
        assert!(matches!(
            reader.basis(Some("main")),
            (Ok(Basis::Trusted(TrustedBase { named, .. })), held) if named == "main" && held.is_empty()
        ));
        assert!(matches!(
            reader.basis(Some("no-such-branch")),
            (Err(GitFault::Unresolved { named }), _) if named == "no-such-branch"
        ));
        assert!(matches!(
            reader.basis(None),
            (
                Ok(Basis::NoneAnywhere {
                    why: GitFault::Unresolved { .. }
                }),
                _
            )
        ));

        write_commitment(&scratch, "security", &security());
        assert!(matches!(
            reader.basis(None),
            (Err(GitFault::Unresolved { .. }), _)
        ));

        let empty = Scratch::new("basis-no-git");
        let without = Reader::new(
            Git::on_search_path(&[empty.path().to_owned()]),
            &project,
            scratch.path(),
        );
        assert!(matches!(
            without.basis(Some("main")),
            (Err(GitFault::NoGit), _)
        ));
        assert!(matches!(without.basis(None), (Err(GitFault::NoGit), _)));
        std::fs::remove_dir_all(scratch.join("htmlspec/commitments/security")).expect("removed");
        assert!(matches!(
            without.basis(None),
            (
                Ok(Basis::NoneAnywhere {
                    why: GitFault::NoGit
                }),
                _
            )
        ));
    }

    /// A stage's history passes over a hidden entry, refuses a stray one, and reports a gap beside
    /// it; a stage with no directory has no attempt.
    #[test]
    fn a_stages_history_refuses_a_stray_entry_and_passes_over_a_hidden_one() {
        let scratch = Scratch::new("history");
        let change = scratch.join("htmlspec/changes/a-change");
        assert_eq!(read_history(&change, Stage::Apply), Ok(None));

        scratch.write("htmlspec/changes/a-change/evaluations/apply/1.json", "{}");
        scratch.write(
            "htmlspec/changes/a-change/evaluations/apply/.2.json.tmp",
            "half",
        );
        scratch.write("htmlspec/changes/a-change/evaluations/apply/.DS_Store", "");
        let history = read_history(&change, Stage::Apply)
            .expect("a history")
            .expect("an attempt");
        assert_eq!(history.current.0.get(), 1);
        assert!(history.earlier.is_empty());

        scratch.write("htmlspec/changes/a-change/evaluations/apply/3.json", "{}");
        scratch.write(
            "htmlspec/changes/a-change/evaluations/apply/notes.txt",
            "mine",
        );
        std::fs::create_dir_all(change.join("evaluations/apply/4.json")).expect("made");
        let faults = read_history(&change, Stage::Apply)
            .expect_err("not a history")
            .into_vec();
        assert!(
            faults.contains(&RecordFault::Stray {
                name: String::from("notes.txt")
            }),
            "{faults:?}"
        );
        assert!(
            faults.contains(&RecordFault::Stray {
                name: String::from("4.json")
            }),
            "{faults:?}"
        );
        assert!(
            faults.contains(&RecordFault::Gap {
                missing: AttemptNumber::new(2).expect("two")
            }),
            "{faults:?}"
        );
        assert_eq!(read_history(&change, Stage::Archive), Ok(None));
    }

    /// A change's documents are fingerprinted canonically, its units, task states, and withdrawn
    /// identifiers collected, and an archived change's documents read as they read when active.
    #[test]
    fn a_change_is_read_canonically_wherever_it_sits() {
        let (scratch, project) = repository("change", &[]);
        let reader = reader(&scratch, &project);
        let change = project.change("add-user-invitations");
        let design = document(
            "design",
            "A design",
            "<p>See <a href=\"../../specs/access/spec.html\">the access contract</a>.</p>\n\
             <section class=\"decision\" id=\"decision-who\" data-change=\"added\" \
             data-status=\"accepted\">\n<h3>Who</h3>\n<p>Administrators.</p>\n\
             <p data-field=\"rationale\">Because.</p>\n</section>\n",
        );
        let tasks = document(
            "tasks",
            "Tasks",
            "<ul>\n<li class=\"task\" id=\"task-1-1\" data-change=\"added\" data-state=\"done\">\n\
             <h3>One</h3>\n</li>\n<li class=\"task\" id=\"task-1-2\" data-change=\"added\" \
             data-state=\"dropped\">\n<h3>Two</h3>\n<p data-field=\"reason\">Not needed.</p>\n\
             </li>\n</ul>\n",
        );
        let specification = document(
            "specification",
            "Specification",
            "<section class=\"requirement\" id=\"req-gone\" data-change=\"removed\">\n\
             <h3>Gone</h3>\n<p>It MUST go.</p>\n</section>\n",
        );
        scratch.write("htmlspec/changes/add-user-invitations/design.html", &design);
        scratch.write("htmlspec/changes/add-user-invitations/tasks.html", &tasks);
        scratch.write(
            "htmlspec/changes/add-user-invitations/specification.html",
            &specification,
        );

        let read = reader.read_change(&change).expect("the change reads");
        assert_eq!(
            read.documents.0.keys().copied().collect::<Vec<_>>(),
            vec![
                ChangeDocument::Design,
                ChangeDocument::Tasks,
                ChangeDocument::Specification
            ]
        );
        let unit = |text: &str| UnitId::parse(text).expect("an id");
        for declared in ["decision-who", "task-1-1", "task-1-2", "req-gone"] {
            assert!(read.units.units.contains(&unit(declared)), "{declared}");
        }
        assert_eq!(
            read.units.tasks.get(&unit("task-1-1")),
            Some(&StepState::Done)
        );
        assert_eq!(
            read.units.tasks.get(&unit("task-1-2")),
            Some(&StepState::Dropped)
        );
        assert_eq!(
            read.units.removed.iter().collect::<Vec<_>>(),
            vec![&unit("req-gone")]
        );

        // A formatting-only edit leaves the fingerprint as it was.
        scratch.write(
            "htmlspec/changes/add-user-invitations/design.html",
            &design.replace(
                "data-change=\"added\" data-status=\"accepted\"",
                "data-status=\"accepted\"   data-change=\"added\"",
            ),
        );
        assert_eq!(
            reader.read_change(&change).expect("reads").documents,
            read.documents
        );

        // Archived, with its references re-expressed as archival writes them.
        let archived = project.archive().join("2026-12-19-add-user-invitations");
        std::fs::create_dir_all(&archived).expect("the archive");
        let moved = htmlspec_format::Move::between(
            &crate::project::canonical(&change),
            &crate::project::canonical(&project.archive()).join("2026-12-19-add-user-invitations"),
        )
        .expect("absolute");
        for file in ["design.html", "tasks.html", "specification.html"] {
            let source = std::fs::read_to_string(change.join(file)).expect("readable");
            let relocated = htmlspec_format::relocate(&source, &moved);
            if file == "design.html" {
                assert!(!relocated.is_unchanged(), "the design's reference moves");
            }
            std::fs::write(archived.join(file), relocated.source).expect("written");
        }
        std::fs::remove_dir_all(&change).expect("moved");
        assert_eq!(
            reader.read_change(&archived).expect("reads").documents,
            read.documents,
            "archival's rewrite of a reference made the change read differently"
        );
    }

    /// Where the current attempt parses, the commitments at its revision and its ancestry are read,
    /// so provenance is established; where it does not, neither is.
    #[test]
    fn provenance_is_read_whenever_the_current_attempt_parses() {
        let (scratch, project) = repository("provenance", &[("security", security())]);
        let reader = reader(&scratch, &project);
        let change = project.change("add-user-invitations");
        scratch.write(
            "htmlspec/changes/add-user-invitations/tasks.html",
            &tasks("Tasks"),
        );
        let gathered = reader
            .gather(&reader.in_force(Some("main")), &change)
            .expect("gathered");
        let Ok(Basis::Trusted(base)) = &gathered.basis else {
            panic!("no trusted base: {:?}", gathered.basis);
        };
        let held: Vec<Commitment> = gathered
            .held
            .0
            .values()
            .cloned()
            .map(|held| held.expect("sound"))
            .collect();
        let evaluated = Evaluated {
            head: head(&scratch).object().clone(),
            modified: false,
            implementation: reader.fingerprint().expect("fingerprinted"),
            documents: gathered
                .change
                .as_ref()
                .expect("a base holding a commitment reads the change")
                .documents
                .clone(),
        };
        let attempt = skeleton(
            Stage::Apply,
            AttemptNumber::FIRST,
            &[],
            base,
            &evaluated,
            &held,
        );
        scratch.write(
            "htmlspec/changes/add-user-invitations/evaluations/apply/1.json",
            &attempt,
        );

        let inputs = reader.inputs(&gathered, &change, Stage::Apply);
        assert!(
            matches!(inputs.ancestry, Some(Ok(true))),
            "{:?}",
            inputs.ancestry
        );
        assert!(
            matches!(&inputs.at_attempt, Some(Ok(then)) if *then == gathered.held),
            "{:?}",
            inputs.at_attempt
        );
        assert_eq!(
            super::super::assess(Stage::Apply, &inputs).verdict,
            crate::commitments::Verdict::Incomplete(NonEmpty::one(
                crate::commitments::Gap::Unjudged {
                    commitment: name("security")
                }
            ))
        );

        scratch.write(
            "htmlspec/changes/add-user-invitations/evaluations/apply/1.json",
            "not JSON",
        );
        let inputs = reader.inputs(&gathered, &change, Stage::Apply);
        assert_eq!((inputs.ancestry, inputs.at_attempt), (None, None));
        let read = reader
            .read_inputs(&change, Stage::Apply, Some("main"))
            .expect("read");
        assert!(matches!(read.history, Ok(Some(_))));
        assert_eq!((read.ancestry, read.at_attempt), (None, None));
        assert!(reader.inputs(&gathered, &change, Stage::Archive).history == Ok(None));
    }

    /// Found on review of group 6: `status` fingerprinted the whole implementation even where the
    /// verdict was none required, reading every tracked file. The fingerprint is now taken only
    /// where an archive attempt is compared with it, so `status` and archival's report on a project
    /// with no commitment, or a change with no archive attempt, never read the implementation.
    #[test]
    fn the_implementation_is_fingerprinted_only_where_an_archive_attempt_is_compared() {
        use crate::commitments::report::assessed;
        let both = [Stage::Apply, Stage::Archive];
        let skeleton_of = |reader: &Reader<'_>, change: &Path, stage: Stage| {
            let gathered = reader
                .gather(&reader.in_force(Some("main")), change)
                .expect("gathered");
            let Ok(Basis::Trusted(base)) = &gathered.basis else {
                panic!("no trusted base: {:?}", gathered.basis);
            };
            let held: Vec<Commitment> = gathered.held.available().cloned().collect();
            let evaluated = Evaluated {
                head: head_of(reader).object().clone(),
                modified: false,
                implementation: Implementation {
                    digest: ContentDigest::of(b"a tree the reader never read"),
                    paths: 1,
                },
                documents: gathered
                    .change
                    .as_ref()
                    .expect("a base holding a commitment reads the change")
                    .documents
                    .clone(),
            };
            skeleton(stage, AttemptNumber::FIRST, &[], base, &evaluated, &held)
        };

        // No commitment at the base: none required, whatever attempts the change holds.
        let (scratch, project) = repository("unfingerprinted-none", &[]);
        let change = project.change("add-user-invitations");
        scratch.write(
            "htmlspec/changes/add-user-invitations/tasks.html",
            &tasks("Tasks"),
        );
        scratch.write(
            "htmlspec/changes/add-user-invitations/evaluations/archive/1.json",
            "{}",
        );
        let reader = reader(&scratch, &project);
        let reported = assessed(&reader, &change, Some("main"), &both).expect("assessed");
        assert!(reported
            .verdicts
            .iter()
            .all(|(_, verdict)| matches!(verdict, crate::commitments::Verdict::NoneRequired(_))));
        assert!(
            !reader.has_fingerprinted(),
            "none required read the implementation"
        );
        let reader = Reader::new(Ok(machine()), &project, scratch.path());
        let _ = assessed(&reader, &change, None, &[Stage::Archive]).expect("assessed");
        assert!(
            !reader.has_fingerprinted(),
            "a basis of nowhere read the implementation"
        );

        // Commitments held, and an apply attempt but no archive attempt.
        let (scratch, project) = repository("unfingerprinted-held", &[("security", security())]);
        let change = project.change("add-user-invitations");
        scratch.write(
            "htmlspec/changes/add-user-invitations/tasks.html",
            &tasks("Tasks"),
        );
        let reader = Reader::new(Ok(machine()), &project, scratch.path());
        let apply = skeleton_of(&reader, &change, Stage::Apply);
        scratch.write(
            "htmlspec/changes/add-user-invitations/evaluations/apply/1.json",
            &apply,
        );
        let reported = assessed(&reader, &change, Some("main"), &both).expect("assessed");
        assert_eq!(
            reported
                .verdicts
                .iter()
                .map(|(_, verdict)| verdict.word())
                .collect::<Vec<_>>(),
            vec!["incomplete", "not-evaluated"]
        );
        assert!(
            !reader.has_fingerprinted(),
            "no archive attempt, and the implementation was read"
        );

        // An archive attempt that does not parse is malformed, and nothing compares the tree.
        scratch.write(
            "htmlspec/changes/add-user-invitations/evaluations/archive/1.json",
            "not JSON",
        );
        let reader = Reader::new(Ok(machine()), &project, scratch.path());
        let _ = assessed(&reader, &change, Some("main"), &both).expect("assessed");
        assert!(
            !reader.has_fingerprinted(),
            "a malformed attempt read the implementation"
        );

        // An archive attempt that parses is compared with the implementation, which is read.
        let archive = skeleton_of(&reader, &change, Stage::Archive);
        scratch.write(
            "htmlspec/changes/add-user-invitations/evaluations/archive/1.json",
            &archive,
        );
        let reader = Reader::new(Ok(machine()), &project, scratch.path());
        let reported = assessed(&reader, &change, Some("main"), &both).expect("assessed");
        assert!(
            reader.has_fingerprinted(),
            "an archive attempt was not compared"
        );
        assert!(
            matches!(
                reported.verdicts.as_slice(),
                [_, (Stage::Archive, crate::commitments::Verdict::Stale(_))]
            ),
            "the attempt recorded a tree the reader never read: {:?}",
            reported.verdicts
        );
    }

    fn head_of(reader: &Reader<'_>) -> Revision {
        machine()
            .head(reader.project().path())
            .expect("HEAD resolves")
    }

    /// Review of PR #117: each of a commitment's four files took two `git` processes, two
    /// listings and a read each. A revision's commitments are now read by three, however many it
    /// holds: one names the place within the repository, one lists it, and one reads every file.
    /// Two commitments holding the same files are one set of objects, read once and held by both.
    #[test]
    fn a_revisions_commitments_are_read_by_three_git_processes_however_many_it_holds() {
        let (scratch, project) = repository(
            "batch",
            &[
                ("rollout", security()),
                ("security", security()),
                ("telemetry", security()),
            ],
        );
        scratch.write("htmlspec/commitments/README", "not a commitment\n");
        scratch.write(
            "htmlspec/commitments/security/notes/extra.txt",
            "not one of its files\n",
        );
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "beside them"]);
        let counter = Scratch::new("batch-git");
        let (git, log) = crate::git::tests::counting(&counter);
        let counted = Reader::new(Ok(git), &project, scratch.path())
            .read_held_at(&head(&scratch))
            .expect("the revision reads");
        assert_eq!(
            counted
                .available()
                .map(|held| held.name.as_str())
                .collect::<Vec<_>>(),
            vec!["rollout", "security", "telemetry"]
        );
        assert_eq!(
            counted,
            reader(&scratch, &project)
                .read_held_at(&head(&scratch))
                .expect("the revision reads")
        );
        let invocations = crate::git::tests::invocations(&log);
        assert_eq!(invocations.len(), 3, "{invocations:#?}");
    }

    /// Review of PR #117: `gather` read the change's documents before the basis, so a document the
    /// formatter refuses stopped archival in a project holding no commitment, which compares
    /// nothing. The basis comes first, and the change is read only where a commitment compares it.
    #[test]
    fn a_change_is_read_only_where_a_commitment_compares_it() {
        let (scratch, project) = repository("unread", &[]);
        let change = project.change("a-change");
        scratch.write(
            "htmlspec/changes/a-change/design.html",
            &document("design", "A design", "<p>Half</span> a paragraph.</p>\n"),
        );
        let reader = reader(&scratch, &project);
        assert!(
            reader.read_change(&change).is_err(),
            "the formatter took the design, so this test's subject does not exist"
        );
        for trusted in [Some("main"), Some("no-such-branch"), None] {
            let gathered = reader
                .gather(&reader.in_force(trusted), &change)
                .unwrap_or_else(|fault| panic!("{trusted:?}: the change was read: {fault}"));
            assert_eq!(gathered.change, None, "{trusted:?}");
        }

        write_commitment(&scratch, "security", &security());
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "a commitment"]);
        let reader = Reader::new(Ok(machine()), &project, scratch.path());
        assert!(matches!(
            reader.gather(&reader.in_force(Some("main")), &change),
            Err(ChangeFault::Unreadable {
                document: ChangeDocument::Design,
                ..
            })
        ));
    }

    /// The exclusions are the repository-relative paths `git diff` is asked to leave out.
    #[test]
    fn the_exclusions_name_the_projects_places_within_its_repository() {
        let (scratch, project) = repository("exclusions", &[]);
        let excluded = reader(&scratch, &project).exclusions().expect("read");
        assert_eq!(
            excluded,
            vec![
                String::from("htmlspec/changes/"),
                String::from("htmlspec/specs/"),
                String::from("htmlspec/runbook-releases.json"),
            ]
        );
        scratch.write("htmlspec/changes/a/tasks.html", "edited\n");
        assert_eq!(machine().modified(scratch.path(), &excluded), Ok(false));
        let _ = run_git(scratch.path(), &["status", "--short"]);
    }
}
