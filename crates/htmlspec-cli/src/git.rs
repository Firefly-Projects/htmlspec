//! The one place the program reads a Git repository.
//!
//! The change `hold-a-change-to-the-project-s-commitments` (its design's decision 20): a change is
//! held to the commitments of a trusted base, a Git revision it cannot have written, so the program
//! reads Git for the first time beyond preflight's `git status`. Every read is here, through the
//! `git` executable rather than a library crate, which is the heavy dependency `AGENTS.md` asks to
//! avoid without a clear payoff.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::preflight::host::{
    run_bounded, Bounded, Cancellation, ChildInput, EnvironmentChange, Monotonic, ProbeRequest,
    CLOSED_PROXY,
};
use crate::terminal::shown;

/// A full object name: 40 lowercase hexadecimal characters, or 64 in a SHA-256 repository.
///
/// The form an attempt records a revision in. It says nothing about whether a repository holds the
/// object, which is what distinguishes it from [`Revision`]: an attempt's recorded revision is a
/// claim the gate checks, and a parser that read it straight into a `Revision` would let a file an
/// agent edits stand for a commit Git was asked about.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ObjectName(String);

impl ObjectName {
    /// Reads an object name, refusing anything but a full one in lowercase.
    ///
    /// Full rather than abbreviated, because an abbreviation is resolved against the repository it
    /// is read in, and two repositories can resolve one differently.
    pub fn parse(text: &str) -> Option<Self> {
        let full = matches!(text.len(), 40 | 64);
        let hex = text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        (full && hex).then(|| Self(text.to_owned()))
    }

    /// The name as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name as a report shows it: its first twelve characters, as `git` abbreviates one.
    pub fn short(&self) -> &str {
        self.0.get(..12).unwrap_or(&self.0)
    }
}

impl std::fmt::Display for ObjectName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A commit a repository was asked about and holds: the full object name `git` resolved it to.
///
/// Built only by resolution, so holding one is evidence that a repository held the commit when it
/// was asked. Never the working tree: a revision names committed content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Revision(ObjectName);

impl Revision {
    /// The commit's full object name.
    pub fn object(&self) -> &ObjectName {
        &self.0
    }

    /// A revision no repository was asked about, for the tests of the pure model, which run on
    /// constructed values and need no repository.
    #[cfg(test)]
    pub(crate) fn assumed(object: ObjectName) -> Self {
        Self(object)
    }
}

/// Why a Git read could not answer.
///
/// Each is a reason a verdict could not be determined, never a reason it was decided: a reader that
/// passed what it could not read would let a missing repository stand for a met standard.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GitFault {
    /// No `git` resolves on the search path.
    NoGit,
    /// The directory is in no repository.
    NotARepository,
    /// The revision named does not name a commit.
    Unresolved {
        /// The revision as it was named.
        named: String,
    },
    /// An object the read needed is not in the repository: a shallow clone, or rewritten history.
    MissingObject {
        /// The object.
        object: ObjectName,
    },
    /// The read ran past its bound and was stopped.
    TimedOut,
    /// `git` refused, with what it said.
    Failed {
        /// What it said, on either stream.
        said: String,
    },
}

impl std::fmt::Display for GitFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoGit => f.write_str("no `git` is on the search path"),
            Self::NotARepository => f.write_str("the directory is in no Git repository"),
            Self::Unresolved { named } => write!(f, "`{}` names no commit here", shown(named)),
            Self::MissingObject { object } => write!(
                f,
                "the repository lacks {object}, as a shallow clone does; fetch its whole history, \
                 as `fetch-depth: 0` does in a pipeline"
            ),
            Self::TimedOut => f.write_str("`git` ran past its bound and was stopped"),
            Self::Failed { said } => write!(f, "`git` refused: {said}"),
        }
    }
}

/// What one read's child changes in the environment it inherits.
///
/// Every change preflight's evaluation makes, so no read can reach the network, and three more.
/// `LC_ALL=C`, so `git` speaks in the words this module reads. `GIT_TERMINAL_PROMPT=0`, so it never
/// asks for anything. And the variables that would point it at a repository other than the one
/// its directory is in, removed, because a command run from a Git hook inherits them.
pub(crate) const ENVIRONMENT: &[EnvironmentChange] = &[
    EnvironmentChange::RemoveEveryEndingIn { suffix: "_proxy" },
    EnvironmentChange::Set {
        name: "http_proxy",
        value: CLOSED_PROXY,
    },
    EnvironmentChange::Set {
        name: "HTTP_PROXY",
        value: CLOSED_PROXY,
    },
    EnvironmentChange::Set {
        name: "https_proxy",
        value: CLOSED_PROXY,
    },
    EnvironmentChange::Set {
        name: "HTTPS_PROXY",
        value: CLOSED_PROXY,
    },
    EnvironmentChange::Set {
        name: "all_proxy",
        value: CLOSED_PROXY,
    },
    EnvironmentChange::Set {
        name: "ALL_PROXY",
        value: CLOSED_PROXY,
    },
    EnvironmentChange::Set {
        name: "GIT_PROXY_COMMAND",
        value: "false",
    },
    EnvironmentChange::Set {
        name: "GIT_SSH_COMMAND",
        value: "false",
    },
    EnvironmentChange::Set {
        name: "LC_ALL",
        value: "C",
    },
    EnvironmentChange::Set {
        name: "GIT_TERMINAL_PROMPT",
        value: "0",
    },
    EnvironmentChange::RemoveEveryEndingIn { suffix: "GIT_DIR" },
    EnvironmentChange::RemoveEveryEndingIn {
        suffix: "GIT_WORK_TREE",
    },
    EnvironmentChange::RemoveEveryEndingIn {
        suffix: "GIT_INDEX_FILE",
    },
    EnvironmentChange::RemoveEveryEndingIn {
        suffix: "GIT_COMMON_DIR",
    },
    EnvironmentChange::RemoveEveryEndingIn {
        suffix: "GIT_OBJECT_DIRECTORY",
    },
    EnvironmentChange::RemoveEveryEndingIn {
        suffix: "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    },
    EnvironmentChange::RemoveEveryEndingIn {
        suffix: "GIT_NAMESPACE",
    },
];

/// The machine's `git`, and the bound each read runs under.
///
/// A value passed to every read rather than a search made by each, so the reads of one command use
/// one executable and a test can hand in another.
#[derive(Clone, Debug)]
pub struct Git {
    program: PathBuf,
    deadline: Duration,
}

/// One entry of a tree at a revision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreeEntry {
    /// Its mode, as `git` prints it.
    pub mode: String,
    /// What it is.
    pub kind: EntryKind,
    /// Its object.
    pub object: ObjectName,
    /// Its repository-relative path.
    pub path: String,
}

impl TreeEntry {
    /// The last component of its path.
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}

/// What a tree entry is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryKind {
    /// A file, or a symbolic link.
    Blob,
    /// A directory.
    Tree,
    /// A submodule's recorded commit.
    Commit,
}

/// One entry of the index.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexEntry {
    /// Its mode, as the index records it: `0o100644`, `0o100755`, `0o120000`, or `0o160000`.
    pub mode: u32,
    /// The object the index records for it.
    pub object: ObjectName,
    /// Its merge stage: 0, or 1 to 3 for an unmerged path.
    pub stage: u8,
    /// Whether the entry is outside a sparse checkout, so the working tree holds nothing Git reads
    /// for it and the index's object is its content.
    pub skip_worktree: bool,
    /// Its repository-relative path, as bytes.
    pub path: Vec<u8>,
}

/// A read's answer: the exit status and both streams, whole.
struct Answer {
    status: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl Answer {
    /// What `git` said, for a report.
    fn said(&self) -> String {
        let stderr = String::from_utf8_lossy(&self.stderr);
        let stdout = String::from_utf8_lossy(&self.stdout);
        let said = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        shown(said)
    }

    /// Why the read failed, by what `git` said.
    fn fault(&self) -> GitFault {
        let said = self.said();
        if said.contains("not a git repository") {
            GitFault::NotARepository
        } else {
            GitFault::Failed { said }
        }
    }

    /// The first line of standard output, trimmed.
    fn line(&self) -> String {
        String::from_utf8_lossy(&self.stdout)
            .lines()
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned()
    }
}

impl Git {
    /// The first `git` on `search_path`.
    pub fn on_search_path(search_path: &[PathBuf]) -> Result<Self, GitFault> {
        search_path
            .iter()
            .filter(|directory| !directory.as_os_str().is_empty())
            .map(|directory| directory.join("git"))
            .find(|candidate| crate::preflight::host::is_executable(candidate))
            .map(|program| Self {
                program,
                deadline: crate::preflight::host::DEADLINE,
            })
            .ok_or(GitFault::NoGit)
    }

    /// The first `git` on this process's search path.
    pub fn on_this_machine() -> Result<Self, GitFault> {
        Self::on_search_path(&crate::preflight::host::environment_search_path())
    }

    /// This `git`, with reads stopped at `deadline` rather than preflight's.
    #[cfg(test)]
    pub(crate) fn with_deadline(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }

    /// Runs `git -C <directory> --no-optional-locks <arguments>`, keeping its output whole.
    fn run(&self, directory: &Path, arguments: &[&str]) -> Result<Answer, GitFault> {
        self.run_with(directory, arguments, ChildInput::Closed)
    }

    /// [`Self::run`], with `input` on the child's standard input, for a read that takes its whole
    /// list there and answers for every item in one process.
    fn run_with(
        &self,
        directory: &Path,
        arguments: &[&str],
        input: ChildInput,
    ) -> Result<Answer, GitFault> {
        let directory = std::path::absolute(directory).map_err(|error| GitFault::Failed {
            said: format!(
                "{} could not be made absolute: {error}",
                directory.display()
            ),
        })?;
        let mut every = vec![
            String::from("-C"),
            directory.display().to_string(),
            String::from("--no-optional-locks"),
        ];
        every.extend(arguments.iter().map(|argument| (*argument).to_owned()));
        let request = ProbeRequest {
            program: self.program.clone(),
            arguments: every,
            workdir: directory,
            environment: ENVIRONMENT,
        };
        match run_bounded(
            &request,
            input,
            &Cancellation::new(),
            &Monotonic,
            self.deadline,
            usize::MAX,
        ) {
            Bounded::Exited {
                status,
                stdout,
                stderr,
                dropped: 0,
            } => Ok(Answer {
                status,
                stdout,
                stderr,
            }),
            Bounded::Exited { .. } => Err(GitFault::Failed {
                said: String::from("its output could not be read whole"),
            }),
            Bounded::TimedOut => Err(GitFault::TimedOut),
            Bounded::Cancelled => Err(GitFault::Failed {
                said: String::from("the read was cancelled"),
            }),
            Bounded::NotRun { reason } => Err(GitFault::Failed { said: reason }),
        }
    }

    /// The commit `named` names, from `directory`'s repository.
    ///
    /// A full object name the repository lacks is missing; any other name that names no commit is
    /// unresolved. `named` is never read as an option.
    pub fn resolve(&self, directory: &Path, named: &str) -> Result<Revision, GitFault> {
        let peeled = format!("{named}^{{commit}}");
        let answer = self.run(
            directory,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                "--end-of-options",
                &peeled,
            ],
        )?;
        match answer.status {
            0 => ObjectName::parse(&answer.line())
                .map(Revision)
                .ok_or_else(|| GitFault::Failed {
                    said: format!("`git rev-parse` answered {}", shown(&answer.line())),
                }),
            1 => {
                let unresolved = GitFault::Unresolved {
                    named: named.to_owned(),
                };
                let Some(object) = ObjectName::parse(named) else {
                    return Err(unresolved);
                };
                // A full name the repository holds names something other than a commit.
                let held = self.run(directory, &["cat-file", "-e", object.as_str()])?;
                Err(if held.status == 0 {
                    unresolved
                } else {
                    GitFault::MissingObject { object }
                })
            }
            _ => Err(answer.fault()),
        }
    }

    /// The commit `directory`'s HEAD names.
    pub fn head(&self, directory: &Path) -> Result<Revision, GitFault> {
        self.resolve(directory, "HEAD")
    }

    /// Whether `ancestor` is `descendant` or an ancestor of it.
    ///
    /// In a full clone, a commit the repository lacks is no ancestor of one it holds, because the
    /// descendant's whole history is there. In a shallow clone that answer cannot be given, so a
    /// lacking or unreached ancestor is missing, never "not an ancestor".
    pub fn is_ancestor(
        &self,
        directory: &Path,
        ancestor: &ObjectName,
        descendant: &Revision,
    ) -> Result<bool, GitFault> {
        let missing = || GitFault::MissingObject {
            object: ancestor.clone(),
        };
        let held = format!("{ancestor}^{{commit}}");
        let present = self.run(directory, &["cat-file", "-e", &held])?;
        if present.status != 0 {
            return if self.is_shallow(directory)? {
                Err(missing())
            } else {
                Ok(false)
            };
        }
        let answer = self.run(
            directory,
            &[
                "merge-base",
                "--is-ancestor",
                ancestor.as_str(),
                descendant.object().as_str(),
            ],
        )?;
        match answer.status {
            0 => Ok(true),
            1 if self.is_shallow(directory)? => Err(missing()),
            1 => Ok(false),
            _ => Err(answer.fault()),
        }
    }

    /// Whether `directory`'s repository is a shallow clone.
    fn is_shallow(&self, directory: &Path) -> Result<bool, GitFault> {
        let answer = self.run(directory, &["rev-parse", "--is-shallow-repository"])?;
        match (answer.status, answer.line().as_str()) {
            (0, "true") => Ok(true),
            (0, "false") => Ok(false),
            _ => Err(answer.fault()),
        }
    }

    /// The entries directly beneath the repository-relative `path` at `revision`, in Git's order.
    /// A path the revision does not hold lists nothing.
    pub fn list_tree(
        &self,
        directory: &Path,
        revision: &Revision,
        path: &str,
    ) -> Result<Vec<TreeEntry>, GitFault> {
        let beneath = format!("{}/", path.trim_end_matches('/'));
        let answer = self.run(
            directory,
            &[
                "ls-tree",
                "-z",
                "--full-tree",
                revision.object().as_str(),
                "--",
                &beneath,
            ],
        )?;
        if answer.status != 0 {
            return Err(answer.fault());
        }
        answer
            .stdout
            .split(|byte| *byte == 0)
            .filter(|record| !record.is_empty())
            .map(tree_entry)
            .collect()
    }

    /// Every file and submodule beneath the repository-relative `path` at `revision`, at any depth,
    /// in Git's order: one `git ls-tree -r`, however many it holds. A path the revision does not
    /// hold lists nothing.
    pub fn list_tree_recursive(
        &self,
        directory: &Path,
        revision: &Revision,
        path: &str,
    ) -> Result<Vec<TreeEntry>, GitFault> {
        let beneath = format!("{}/", path.trim_end_matches('/'));
        let answer = self.run(
            directory,
            &[
                "ls-tree",
                "-r",
                "-z",
                "--full-tree",
                revision.object().as_str(),
                "--",
                &beneath,
            ],
        )?;
        if answer.status != 0 {
            return Err(answer.fault());
        }
        answer
            .stdout
            .split(|byte| *byte == 0)
            .filter(|record| !record.is_empty())
            .map(tree_entry)
            .collect()
    }

    /// The content of each of `objects`, in order: one `git cat-file --batch`, however many there
    /// are, and none where there are none. An object the repository lacks is missing.
    pub fn read_objects(
        &self,
        directory: &Path,
        objects: &[ObjectName],
    ) -> Result<Vec<Vec<u8>>, GitFault> {
        if objects.is_empty() {
            return Ok(Vec::new());
        }
        let mut input = Vec::new();
        for object in objects {
            input.extend_from_slice(object.as_str().as_bytes());
            input.push(b'\n');
        }
        let answer = self.run_with(
            directory,
            &["cat-file", "--batch"],
            ChildInput::Bytes(input),
        )?;
        if answer.status != 0 {
            return Err(answer.fault());
        }
        batch_contents(&answer.stdout, objects)
    }

    /// The Git object name each regular file at the repository-relative `paths` would be stored
    /// as, in order, from the top level `top`: one `git hash-object --stdin-paths`, without `-w`,
    /// so nothing is written to the repository. Each path's clean filters apply, end-of-line
    /// conversion and LFS's among them, as `git add` would apply them. None where there are none.
    pub fn hash_paths(&self, top: &Path, paths: &[Vec<u8>]) -> Result<Vec<ObjectName>, GitFault> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let mut input = Vec::new();
        for path in paths {
            input.extend_from_slice(&c_quoted(path));
            input.push(b'\n');
        }
        let answer = self.run_with(
            top,
            &["hash-object", "--stdin-paths"],
            ChildInput::Bytes(input),
        )?;
        if answer.status != 0 {
            return Err(answer.fault());
        }
        let names: Vec<ObjectName> = String::from_utf8_lossy(&answer.stdout)
            .lines()
            .map(|line| {
                ObjectName::parse(line.trim())
                    .ok_or_else(|| unreadable("an object name", line.as_bytes()))
            })
            .collect::<Result<_, _>>()?;
        if names.len() != paths.len() {
            return Err(GitFault::Failed {
                said: format!(
                    "`git hash-object` named {} objects for {} paths",
                    names.len(),
                    paths.len()
                ),
            });
        }
        Ok(names)
    }

    /// The top level of `directory`'s repository.
    pub fn top_level(&self, directory: &Path) -> Result<PathBuf, GitFault> {
        let answer = self.run(directory, &["rev-parse", "--show-toplevel"])?;
        if answer.status != 0 {
            return Err(answer.fault());
        }
        let line = answer
            .stdout
            .split(|byte| *byte == b'\n')
            .next()
            .unwrap_or_default();
        Ok(path_of(line))
    }

    /// Every entry of the index of the repository whose top level is `top`, with its full name and
    /// whether it is outside a sparse checkout.
    pub fn index_paths(&self, top: &Path) -> Result<Vec<IndexEntry>, GitFault> {
        let answer = self.run(top, &["ls-files", "-z", "--stage", "-t", "--full-name"])?;
        if answer.status != 0 {
            return Err(answer.fault());
        }
        answer
            .stdout
            .split(|byte| *byte == 0)
            .filter(|record| !record.is_empty())
            .map(index_entry)
            .collect()
    }

    /// Every path of the repository whose top level is `top` that Git does not track and does not
    /// ignore, by its full name: what `git add -A` would add. A directory that is a repository of
    /// its own is listed by its name and a trailing `/`, and nothing beneath it is.
    pub fn untracked_paths(&self, top: &Path) -> Result<Vec<Vec<u8>>, GitFault> {
        let answer = self.run(
            top,
            &[
                "ls-files",
                "-z",
                "--others",
                "--exclude-standard",
                "--full-name",
            ],
        )?;
        if answer.status != 0 {
            return Err(answer.fault());
        }
        Ok(answer
            .stdout
            .split(|byte| *byte == 0)
            .filter(|record| !record.is_empty())
            .map(<[u8]>::to_vec)
            .collect())
    }

    /// Whether `directory`'s repository records a file's execute bit from the file system, as its
    /// `core.fileMode` says, `true` where it says nothing, as Git reads it.
    pub fn trusts_executable_bit(&self, directory: &Path) -> Result<bool, GitFault> {
        let answer = self.run(directory, &["config", "--bool", "--get", "core.fileMode"])?;
        match (answer.status, answer.line().as_str()) {
            (0, "true") => Ok(true),
            (0, "false") => Ok(false),
            (1, _) => Ok(true),
            _ => Err(answer.fault()),
        }
    }

    /// Every repository-relative path beneath the repository-relative `path` where `directory`'s
    /// working tree differs from `revision`: a tracked file whose content, mode, or presence differs
    /// in the index or the working tree, and a file Git neither tracks nor ignores. Two reads,
    /// however many paths there are.
    pub fn differing_beneath(
        &self,
        directory: &Path,
        revision: &Revision,
        path: &str,
    ) -> Result<Vec<Vec<u8>>, GitFault> {
        let pathspec = format!(":(top,literal){}/", path.trim_end_matches('/'));
        let tracked = self.run(
            directory,
            &[
                "diff",
                "--name-only",
                "-z",
                "--no-renames",
                "--no-ext-diff",
                "--ignore-submodules=none",
                revision.object().as_str(),
                "--",
                &pathspec,
            ],
        )?;
        if tracked.status != 0 {
            return Err(tracked.fault());
        }
        let untracked = self.run(
            directory,
            &[
                "ls-files",
                "-z",
                "--others",
                "--exclude-standard",
                "--full-name",
                "--",
                &pathspec,
            ],
        )?;
        if untracked.status != 0 {
            return Err(untracked.fault());
        }
        Ok(tracked
            .stdout
            .split(|byte| *byte == 0)
            .chain(untracked.stdout.split(|byte| *byte == 0))
            .filter(|record| !record.is_empty())
            .map(<[u8]>::to_vec)
            .collect())
    }

    /// Whether any file Git tracks in `directory`'s repository, outside the repository-relative
    /// paths `excluding`, differs from HEAD in the index or the working tree.
    pub fn modified(&self, directory: &Path, excluding: &[String]) -> Result<bool, GitFault> {
        let mut arguments: Vec<String> = [
            "diff",
            "--quiet",
            "--no-ext-diff",
            "--ignore-submodules=none",
            "HEAD",
            "--",
            ":(top)",
        ]
        .map(str::to_owned)
        .to_vec();
        arguments.extend(
            excluding
                .iter()
                .map(|path| format!(":(top,exclude,literal){path}")),
        );
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let answer = self.run(directory, &arguments)?;
        match answer.status {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(answer.fault()),
        }
    }
}

/// A fault for output this module could not read as `git`'s.
fn unreadable(what: &str, record: &[u8]) -> GitFault {
    GitFault::Failed {
        said: format!(
            "`git` answered {what} this program could not read: {}",
            shown(&String::from_utf8_lossy(record))
        ),
    }
}

/// One record of `git ls-tree -z`: `<mode> SP <type> SP <object> TAB <path>`.
fn tree_entry(record: &[u8]) -> Result<TreeEntry, GitFault> {
    let fault = || unreadable("a tree entry", record);
    let text = std::str::from_utf8(record).map_err(|_| fault())?;
    let (head, path) = text.split_once('\t').ok_or_else(fault)?;
    let mut fields = head.split(' ');
    let (Some(mode), Some(kind), Some(object), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err(fault());
    };
    let kind = match kind {
        "blob" => EntryKind::Blob,
        "tree" => EntryKind::Tree,
        "commit" => EntryKind::Commit,
        _ => return Err(fault()),
    };
    Ok(TreeEntry {
        mode: mode.to_owned(),
        kind,
        object: ObjectName::parse(object).ok_or_else(fault)?,
        path: path.to_owned(),
    })
}

/// One record of `git ls-files -z --stage -t`: `<tag> SP <mode> SP <object> SP <stage> TAB <path>`,
/// where the tag is `H` for a cached entry, `S` for one outside a sparse checkout, and `M` for an
/// unmerged one.
fn index_entry(record: &[u8]) -> Result<IndexEntry, GitFault> {
    let fault = || unreadable("an index entry", record);
    let tab = record
        .iter()
        .position(|byte| *byte == b'\t')
        .ok_or_else(fault)?;
    let (head, path) = record.split_at(tab);
    let head = std::str::from_utf8(head).map_err(|_| fault())?;
    let mut fields = head.split(' ');
    let (Some(tag), Some(mode), Some(object), Some(stage), None) = (
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
    ) else {
        return Err(fault());
    };
    let skip_worktree = match tag {
        "H" | "M" => false,
        "S" => true,
        _ => return Err(fault()),
    };
    Ok(IndexEntry {
        mode: u32::from_str_radix(mode, 8).map_err(|_| fault())?,
        object: ObjectName::parse(object).ok_or_else(fault)?,
        stage: stage.parse().map_err(|_| fault())?,
        skip_worktree,
        path: path.get(1..).unwrap_or_default().to_vec(),
    })
}

/// The contents `git cat-file --batch` gave for `objects`, in order: for each, a header
/// `<object> SP <type> SP <size> LF`, then the content and a LF, or `<object> SP missing LF`.
fn batch_contents(mut output: &[u8], objects: &[ObjectName]) -> Result<Vec<Vec<u8>>, GitFault> {
    let mut contents = Vec::with_capacity(objects.len());
    for object in objects {
        let fault = || unreadable("a batch header", output);
        let end = output
            .iter()
            .position(|byte| *byte == b'\n')
            .ok_or_else(fault)?;
        let header = std::str::from_utf8(&output[..end]).map_err(|_| fault())?;
        let mut fields = header.split(' ');
        let (Some(named), Some(kind), size, None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(fault());
        };
        if named != object.as_str() {
            return Err(fault());
        }
        let size: usize = match (kind, size) {
            ("missing", None) => {
                return Err(GitFault::MissingObject {
                    object: object.clone(),
                })
            }
            (_, Some(size)) => size.parse().map_err(|_| fault())?,
            (_, None) => return Err(fault()),
        };
        let body = &output[end + 1..];
        let (Some(content), Some(b'\n')) = (body.get(..size), body.get(size)) else {
            return Err(fault());
        };
        contents.push(content.to_vec());
        output = &body[size + 1..];
    }
    Ok(contents)
}

/// `path` as C-style quoted text, the form `git hash-object --stdin-paths` unquotes, so a path
/// holding a line break, a quote, or a backslash reaches it as the path it is.
fn c_quoted(path: &[u8]) -> Vec<u8> {
    let mut quoted = vec![b'"'];
    for byte in path {
        match byte {
            b'"' => quoted.extend_from_slice(b"\\\""),
            b'\\' => quoted.extend_from_slice(b"\\\\"),
            b'\n' => quoted.extend_from_slice(b"\\n"),
            b'\r' => quoted.extend_from_slice(b"\\r"),
            b'\t' => quoted.extend_from_slice(b"\\t"),
            0..=0x1f | 0x7f => quoted.extend_from_slice(format!("\\{byte:03o}").as_bytes()),
            _ => quoted.push(*byte),
        }
    }
    quoted.push(b'"');
    quoted
}

/// A path `git` printed as bytes, as this platform names it.
pub(crate) fn path_of(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    //! The Git reader's tests, on scratch repositories this test makes with the machine's `git`,
    //! the sandbox's `gitMinimal` in the suite. None reads this repository's history, as
    //! toolchain-packaging's "Project checks are runnable as one command" requires of every stage.

    use super::*;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    /// Tells apart the directories one process's tests make, which run in parallel.
    static MADE: AtomicUsize = AtomicUsize::new(0);

    /// A temporary directory that removes itself when dropped.
    pub(crate) struct Scratch(PathBuf);

    impl Scratch {
        pub(crate) fn new(label: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "htmlspec-git-{label}-{}-{}",
                std::process::id(),
                MADE.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("the scratch directory is created");
            Self(path)
        }

        pub(crate) fn path(&self) -> &Path {
            &self.0
        }

        pub(crate) fn join(&self, relative: &str) -> PathBuf {
            self.0.join(relative)
        }

        /// Writes `content` at `relative`, making its parents.
        pub(crate) fn write(&self, relative: &str, content: &str) {
            let file = self.0.join(relative);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent).expect("the parent directory is created");
            }
            std::fs::write(&file, content).expect("the file is written");
        }

        /// Runs the machine's `git` here, as a person setting up the case would, and returns what
        /// it printed. Its configuration is stated, so no setting of the machine's reaches it.
        pub(crate) fn git(&self, arguments: &[&str]) -> String {
            run_git(&self.0, arguments)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The machine's `git` in `directory`, configured as a test states it, so no setting of the
    /// machine's reaches it.
    pub(crate) fn git_command(directory: &Path) -> std::process::Command {
        let mut command = std::process::Command::new("git");
        command
            .current_dir(directory)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "A Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_AUTHOR_DATE", "2026-12-19T12:00:00Z")
            .env("GIT_COMMITTER_NAME", "A Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_DATE", "2026-12-19T12:00:00Z")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE");
        command
    }

    /// Runs the machine's `git` in `directory`, failing the test where it fails.
    pub(crate) fn run_git(directory: &Path, arguments: &[&str]) -> String {
        let output = git_command(directory)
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

    /// A repository on `main` with two commits, the second tagged `v2`, and the two commits' names.
    pub(crate) fn two_commits(label: &str) -> (Scratch, String, String) {
        let scratch = Scratch::new(label);
        scratch.git(&["init", "-q", "-b", "main"]);
        scratch.write("README", "one\n");
        scratch.git(&["add", "README"]);
        scratch.git(&["commit", "-q", "-m", "one"]);
        let first = scratch.git(&["rev-parse", "HEAD"]);
        scratch.write("README", "two\n");
        scratch.git(&["commit", "-q", "-a", "-m", "two"]);
        scratch.git(&["tag", "v2"]);
        let second = scratch.git(&["rev-parse", "HEAD"]);
        (scratch, first, second)
    }

    pub(crate) fn machine() -> Git {
        Git::on_this_machine().expect("this test needs a `git` executable on the search path")
    }

    fn named(text: &str) -> ObjectName {
        ObjectName::parse(text).expect("a full object name")
    }

    #[test]
    fn resolve_reads_a_branch_a_tag_a_full_name_and_origin_head_after_a_clone() {
        let (scratch, first, second) = two_commits("resolve");
        let git = machine();
        for (given, wanted) in [
            ("main", &second),
            ("v2", &second),
            ("HEAD~1", &first),
            (first.as_str(), &first),
        ] {
            let revision = git.resolve(scratch.path(), given).expect("it resolves");
            assert_eq!(revision.object().as_str(), wanted, "{given}");
        }

        let clones = Scratch::new("resolve-clone");
        run_git(
            clones.path(),
            &[
                "clone",
                "-q",
                &scratch.path().display().to_string(),
                "clone",
            ],
        );
        let revision = git
            .resolve(&clones.join("clone"), "origin/HEAD")
            .expect("a clone sets origin/HEAD");
        assert_eq!(revision.object().as_str(), second);
    }

    #[test]
    fn is_ancestor_answers_both_ways() {
        let (scratch, first, second) = two_commits("ancestry");
        let git = machine();
        let tip = git.resolve(scratch.path(), "main").expect("main resolves");
        let root = git.resolve(scratch.path(), &first).expect("it resolves");
        assert_eq!(
            git.is_ancestor(scratch.path(), &named(&first), &tip),
            Ok(true)
        );
        assert_eq!(
            git.is_ancestor(scratch.path(), &named(&second), &tip),
            Ok(true),
            "a commit is its own ancestor, as the base itself is trusted"
        );
        assert_eq!(
            git.is_ancestor(scratch.path(), &named(&second), &root),
            Ok(false)
        );
    }

    #[test]
    fn an_object_a_full_clone_lacks_is_no_ancestor_of_it() {
        let (scratch, _, _) = two_commits("ancestry-absent");
        let git = machine();
        let tip = git.resolve(scratch.path(), "main").expect("main resolves");
        let absent = named(&"0".repeat(40));
        assert_eq!(git.is_ancestor(scratch.path(), &absent, &tip), Ok(false));
    }

    /// Review of PR #117: `read_blob` started two processes per file. Its replacement lists the
    /// revision's files once and reads their objects once, with the same answers.
    #[test]
    fn list_tree_and_read_objects_read_the_revision_and_not_the_working_tree() {
        let scratch = Scratch::new("tree");
        scratch.git(&["init", "-q", "-b", "main"]);
        scratch.write("htmlspec/commitments/security/VERSION", "0.1.0\n");
        scratch.write("htmlspec/commitments/telemetry/VERSION", "0.2.0\n");
        scratch.git(&["add", "."]);
        scratch.git(&["commit", "-q", "-m", "commitments"]);
        let git = machine();
        let revision = git.resolve(scratch.path(), "HEAD").expect("HEAD resolves");

        scratch.write("htmlspec/commitments/security/VERSION", "9.9.9\n");
        scratch.write("htmlspec/commitments/drafted/VERSION", "0.1.0\n");

        let listed = git
            .list_tree(scratch.path(), &revision, "htmlspec/commitments")
            .expect("the tree lists");
        let names: Vec<(&str, EntryKind)> = listed
            .iter()
            .map(|entry| (entry.name(), entry.kind))
            .collect();
        assert_eq!(
            names,
            vec![
                ("security", EntryKind::Tree),
                ("telemetry", EntryKind::Tree)
            ]
        );
        assert_eq!(
            listed[0].path, "htmlspec/commitments/security",
            "a listed path is the repository's"
        );
        let files = git
            .list_tree_recursive(scratch.path(), &revision, "htmlspec/commitments")
            .expect("the tree lists");
        assert_eq!(
            files
                .iter()
                .map(|entry| (entry.path.as_str(), entry.kind))
                .collect::<Vec<_>>(),
            vec![
                ("htmlspec/commitments/security/VERSION", EntryKind::Blob),
                ("htmlspec/commitments/telemetry/VERSION", EntryKind::Blob),
            ],
            "the drafted commitment is the working tree's, and the revision does not hold it"
        );
        let objects: Vec<ObjectName> = files.iter().map(|entry| entry.object.clone()).collect();
        assert_eq!(
            git.read_objects(scratch.path(), &objects),
            Ok(vec![b"0.1.0\n".to_vec(), b"0.2.0\n".to_vec()])
        );
        assert_eq!(git.read_objects(scratch.path(), &[]), Ok(Vec::new()));
        let absent = named(&"0".repeat(40));
        assert_eq!(
            git.read_objects(scratch.path(), &[objects[0].clone(), absent.clone()]),
            Err(GitFault::MissingObject { object: absent })
        );
        assert_eq!(
            git.list_tree(scratch.path(), &revision, "htmlspec/runbooks"),
            Ok(Vec::new()),
            "a place the revision does not hold lists nothing"
        );

        // From a directory beneath the top, the paths are still the repository's.
        let beneath = scratch.join("htmlspec/commitments");
        assert_eq!(
            git.list_tree(&beneath, &revision, "htmlspec/commitments")
                .expect("the tree lists")
                .len(),
            2
        );
    }

    #[test]
    fn head_top_level_and_index_paths_read_the_repository_as_it_stands() {
        let (scratch, _, second) = two_commits("index");
        scratch.write("doomed", "soon gone\n");
        scratch.git(&["add", "doomed"]);
        scratch.git(&["commit", "-q", "-m", "doomed"]);
        let third = scratch.git(&["rev-parse", "HEAD"]);
        scratch.write("staged", "new\n");
        scratch.git(&["add", "staged"]);
        std::fs::remove_file(scratch.join("doomed")).expect("removed");
        std::fs::create_dir_all(scratch.join("deep")).expect("made");

        let git = machine();
        assert_eq!(
            git.head(scratch.path()).map(|head| head.object().clone()),
            Ok(named(&third))
        );
        assert_ne!(third, second);
        let top = git
            .top_level(&scratch.join("deep"))
            .expect("the top level reads");
        assert_eq!(
            top.canonicalize().expect("it exists"),
            scratch.path().canonicalize().expect("it exists")
        );
        let paths: Vec<(Vec<u8>, u32, u8)> = git
            .index_paths(&top)
            .expect("the index lists")
            .into_iter()
            .map(|entry| (entry.path, entry.mode, entry.stage))
            .collect();
        assert_eq!(
            paths,
            vec![
                (b"README".to_vec(), 0o100_644, 0),
                (b"doomed".to_vec(), 0o100_644, 0),
                (b"staged".to_vec(), 0o100_644, 0),
            ],
            "a staged new file and a deleted tracked one are both in the index"
        );
    }

    #[test]
    fn modified_says_whether_tracked_files_outside_the_exclusions_differ_from_head() {
        let scratch = Scratch::new("modified");
        scratch.git(&["init", "-q", "-b", "main"]);
        scratch.write("src/code.txt", "one\n");
        scratch.write("htmlspec/changes/a/tasks.html", "tasks\n");
        scratch.git(&["add", "."]);
        scratch.git(&["commit", "-q", "-m", "one"]);
        let git = machine();
        let excluded = [String::from("htmlspec/changes/")];
        assert_eq!(git.modified(scratch.path(), &excluded), Ok(false));

        scratch.write("untracked.txt", "not tracked\n");
        assert_eq!(git.modified(scratch.path(), &excluded), Ok(false));

        scratch.write("htmlspec/changes/a/tasks.html", "tasks, revised\n");
        assert_eq!(git.modified(scratch.path(), &excluded), Ok(false));
        assert_eq!(git.modified(scratch.path(), &[]), Ok(true));

        scratch.write("src/code.txt", "two\n");
        assert_eq!(git.modified(scratch.path(), &excluded), Ok(true));
        assert_eq!(
            git.modified(&scratch.join("htmlspec"), &excluded),
            Ok(true),
            "from beneath the top, the whole repository is compared"
        );
    }

    /// `hash-object --stdin-paths` names each file as `git add` would store it, a path holding a
    /// line break or a quote included, and writes nothing to the repository.
    #[test]
    fn hash_paths_names_each_file_as_git_would_store_it_and_writes_nothing() {
        let (scratch, _, _) = two_commits("hash");
        let strange = "a \"quoted\"\nname\\here";
        scratch.write(strange, "strange\n");
        scratch.write("plain", "plain\n");
        let git = machine();
        let hashed = git
            .hash_paths(
                scratch.path(),
                &[
                    strange.as_bytes().to_vec(),
                    b"plain".to_vec(),
                    b"README".to_vec(),
                ],
            )
            .expect("hashed");
        let expected: Vec<ObjectName> = [strange, "plain", "README"]
            .iter()
            .map(|path| named(&scratch.git(&["hash-object", "--", path])))
            .collect();
        assert_eq!(hashed, expected);
        let stored = git_command(scratch.path())
            .args(["cat-file", "-e", hashed[0].as_str()])
            .output()
            .expect("git runs");
        assert!(!stored.status.success(), "hashing wrote an object");
        assert_eq!(git.hash_paths(scratch.path(), &[]), Ok(Vec::new()));
        assert!(git
            .hash_paths(scratch.path(), &[b"no-such-file".to_vec()])
            .is_err());
    }

    /// An entry outside a sparse checkout is marked, and every other is not.
    #[test]
    fn index_paths_mark_an_entry_outside_a_sparse_checkout() {
        let scratch = Scratch::new("sparse");
        scratch.git(&["init", "-q", "-b", "main"]);
        scratch.write("kept.txt", "kept\n");
        scratch.write("away/gone.txt", "gone\n");
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "two"]);
        scratch.git(&["sparse-checkout", "set", "--no-cone", "/kept.txt"]);
        let marked: Vec<(Vec<u8>, bool)> = machine()
            .index_paths(scratch.path())
            .expect("the index lists")
            .into_iter()
            .map(|entry| (entry.path, entry.skip_worktree))
            .collect();
        assert_eq!(
            marked,
            vec![
                (b"away/gone.txt".to_vec(), true),
                (b"kept.txt".to_vec(), false)
            ]
        );
        assert!(!scratch.join("away/gone.txt").exists());
    }

    /// What Git would add and does not track is listed, and what it ignores is not.
    #[test]
    fn untracked_paths_list_what_git_would_add_and_nothing_it_ignores() {
        let (scratch, _, _) = two_commits("untracked");
        scratch.write(".gitignore", "target/\n");
        scratch.write("target/build.txt", "built\n");
        scratch.write("notes/new.txt", "new\n");
        let git = machine();
        let mut listed = git.untracked_paths(scratch.path()).expect("listed");
        listed.sort();
        assert_eq!(
            listed,
            vec![b".gitignore".to_vec(), b"notes/new.txt".to_vec()]
        );
        assert_eq!(git.trusts_executable_bit(scratch.path()), Ok(true));
        scratch.git(&["config", "core.fileMode", "false"]);
        assert_eq!(git.trusts_executable_bit(scratch.path()), Ok(false));
    }

    /// The paths beneath a directory that differ from a revision are those the working tree changed,
    /// committed or not, and those it adds.
    #[test]
    fn differing_beneath_names_what_the_working_tree_changed_or_added_there() {
        let (scratch, _, _) = two_commits("differing");
        scratch.write("changes/a/tasks.html", "a\n");
        scratch.write("changes/b/tasks.html", "b\n");
        scratch.git(&["add", "-A"]);
        scratch.git(&["commit", "-q", "-m", "two changes"]);
        let git = machine();
        let base = git.head(scratch.path()).expect("HEAD");
        assert_eq!(
            git.differing_beneath(scratch.path(), &base, "changes"),
            Ok(Vec::new())
        );
        scratch.write("changes/a/tasks.html", "a, revised\n");
        scratch.git(&["commit", "-q", "-a", "-m", "revised"]);
        scratch.write("changes/b/evaluations/archive/1.json", "{}\n");
        scratch.write("elsewhere.txt", "not beneath it\n");
        let mut differing = git
            .differing_beneath(scratch.path(), &base, "changes")
            .expect("read");
        differing.sort();
        assert_eq!(
            differing,
            vec![
                b"changes/a/tasks.html".to_vec(),
                b"changes/b/evaluations/archive/1.json".to_vec()
            ]
        );
    }

    /// A `git` that records each invocation's arguments, one line each, in the file returned, and
    /// runs the machine's: how a test counts the processes a read starts.
    pub(crate) fn counting(scratch: &Scratch) -> (Git, PathBuf) {
        let real = machine().program;
        let log = scratch.join("invocations.log");
        let wrapper = scratch.join("bin/git");
        std::fs::create_dir_all(scratch.join("bin")).expect("the wrapper's directory");
        std::fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
                log.display(),
                real.display()
            ),
        )
        .expect("the wrapper is written");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755))
                .expect("the wrapper is made executable");
        }
        let git = Git::on_search_path(&[scratch.join("bin")]).expect("the wrapper resolves");
        (git, log)
    }

    /// Each invocation the counting `git` recorded, as its arguments.
    pub(crate) fn invocations(log: &Path) -> Vec<String> {
        std::fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn no_git_on_the_search_path_is_no_git() {
        let empty = Scratch::new("no-git");
        assert_eq!(
            Git::on_search_path(&[empty.path().to_path_buf()]).map(|_| ()),
            Err(GitFault::NoGit)
        );
        assert_eq!(Git::on_search_path(&[]).map(|_| ()), Err(GitFault::NoGit));
    }

    #[test]
    fn a_directory_in_no_repository_is_not_a_repository() {
        let outside = Scratch::new("outside");
        let git = machine();
        assert_eq!(git.top_level(outside.path()), Err(GitFault::NotARepository));
        assert_eq!(
            git.resolve(outside.path(), "HEAD").map(|_| ()),
            Err(GitFault::NotARepository)
        );
    }

    #[test]
    fn a_revision_that_names_no_commit_is_unresolved() {
        let (scratch, _, _) = two_commits("unresolved");
        let git = machine();
        for given in ["origin/HEAD", "no-such-branch", "--output=x", "v2:README"] {
            assert_eq!(
                git.resolve(scratch.path(), given).map(|_| ()),
                Err(GitFault::Unresolved {
                    named: given.to_owned()
                }),
                "{given}"
            );
        }
    }

    /// A full name the repository holds is missing only where its object is absent: one that
    /// names a file rather than a commit is unresolved.
    #[test]
    fn a_full_name_of_an_object_that_is_no_commit_is_unresolved() {
        let (scratch, _, _) = two_commits("blob");
        let blob = scratch.git(&["rev-parse", "HEAD:README"]);
        assert_eq!(
            machine().resolve(scratch.path(), &blob).map(|_| ()),
            Err(GitFault::Unresolved { named: blob })
        );
    }

    #[test]
    fn a_shallow_clone_lacking_an_object_is_missing_it() {
        let (scratch, first, _) = two_commits("shallow");
        let clones = Scratch::new("shallow-clone");
        run_git(
            clones.path(),
            &[
                "clone",
                "-q",
                "--depth",
                "1",
                &format!("file://{}", scratch.path().display()),
                "clone",
            ],
        );
        let clone = clones.join("clone");
        let git = machine();
        assert_eq!(
            git.resolve(&clone, &first).map(|_| ()),
            Err(GitFault::MissingObject {
                object: named(&first)
            })
        );
        let tip = git.resolve(&clone, "HEAD").expect("the tip is fetched");
        assert_eq!(
            git.is_ancestor(&clone, &named(&first), &tip),
            Err(GitFault::MissingObject {
                object: named(&first)
            }),
            "a shallow clone cannot say an absent commit is no ancestor"
        );
    }

    #[test]
    fn a_read_past_its_bound_is_stopped_and_timed_out() {
        let stub = Scratch::new("slow-git");
        stub.write("git", "#!/bin/sh\nexec sleep 30\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(stub.join("git"), std::fs::Permissions::from_mode(0o755))
                .expect("the stub is made executable");
        }
        let git = Git::on_search_path(&[stub.path().to_path_buf()])
            .expect("the stub resolves")
            .with_deadline(Duration::from_millis(200));
        let started = std::time::Instant::now();
        assert_eq!(git.top_level(stub.path()), Err(GitFault::TimedOut));
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the read waited for the stub rather than stopping it"
        );
    }

    /// Every read closes the network as preflight's evaluation does, and says nothing in another
    /// language.
    #[test]
    fn the_reads_environment_closes_the_network_as_preflight_does() {
        for change in crate::preflight::host::EVALUATION_ENVIRONMENT {
            assert!(
                ENVIRONMENT.contains(change),
                "{change:?} is missing from the reader's environment"
            );
        }
        assert!(ENVIRONMENT.contains(&EnvironmentChange::Set {
            name: "LC_ALL",
            value: "C",
        }));
        for variable in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
            assert!(
                ENVIRONMENT.contains(&EnvironmentChange::RemoveEveryEndingIn { suffix: variable }),
                "{variable} would point the read at another repository"
            );
        }
    }
}
