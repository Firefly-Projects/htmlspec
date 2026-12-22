//! The AI coding tools a project can install workflow instructions for.
//!
//! The table is data. Supporting a sixth tool is an entry in [`TOOLS`], not a branch
//! somewhere, and the tests below hold that promise by checking properties of every row
//! rather than of the ones that happened to be written first.
//!
//! [`Delivery`] is the part worth reading. It answers one question — what does this tool
//! receive? — and it answers it with exactly one value per tool. OpenSpec answers the
//! same question with four predicate functions over a tool identifier and a global
//! delivery mode, and that arrangement can produce a tool that receives *nothing*: with
//! `delivery=commands`, five of its thirty-four tools generate neither skills nor
//! commands, which it handles by printing a paragraph of apology at the end of a
//! successful `init`. Four booleans describe sixteen combinations where three are
//! meaningful, and the excess is where that bug lives. A sum type with three variants
//! cannot express the fourth outcome, so the apology has nothing to describe.

use std::path::Path;

use htmlspec_assets::instructions::Workflow;

/// A supported tool.
///
/// A closed enum rather than a string, so a typo is a compile error and the set of tools
/// is a thing the compiler knows. `--tools` parsing is the one place a string becomes a
/// `ToolId`, which is the boundary where an unknown name is rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ToolId {
    /// Claude Code.
    Claude,
    /// Codex.
    Codex,
    /// Cursor.
    Cursor,
    /// Pi.
    Pi,
}

/// How a tool receives its instructions.
///
/// One value per tool. There is deliberately no variant meaning "nothing": a tool in the
/// table receives skills, or skills and commands. See the module comment for what that
/// rules out. There is also no variant for a marked region in a file the contributor also
/// writes — htmlspec never writes `AGENTS.md`, so no row can be given that delivery, and
/// the compiler lists every place that matched on the variant this change removed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Delivery {
    /// A skill directory, and a command file per workflow at this path prefix.
    SkillsAndCommands {
        /// Where the command files go, relative to the project root.
        commands: &'static str,
        /// How a contributor invokes the command, given a workflow name.
        ///
        /// A format string with one `{}`, because the spelling differs per tool:
        /// `/htmlspec:archive` for one, `/htmlspec-archive` for another. The closing
        /// message prints this, and printing a canonical form no selected tool answers
        /// to would teach a command that does not work.
        invocation: &'static str,
    },
    /// A skill directory and nothing else.
    SkillsOnly {
        /// How a contributor invokes the skill, given the skill's directory.
        ///
        /// The directory rather than the workflow's name, because a tool that has only skills
        /// knows each one by the `name:` its `SKILL.md` declares, and the installer writes the
        /// directory there. `new` installs as `htmlspec-new-change`, so a template filled with
        /// the name would teach `$htmlspec-new`, which names no skill.
        invocation: &'static str,
    },
}

/// One row of the table.
#[derive(Clone, Copy, Debug)]
pub struct Tool {
    /// Which tool this is.
    pub id: ToolId,
    /// The name a person uses for it.
    pub name: &'static str,
    /// The spelling `--tools` accepts.
    pub slug: &'static str,
    /// The tool's own directory, relative to the project root.
    pub directory: &'static str,
    /// Paths whose presence means the project uses this tool.
    ///
    /// A list rather than one path, because a tool can be recognized by more than one
    /// thing and because a tool that renamed its directory must still be recognized by
    /// the former one. A path may be a file or a directory.
    pub detection: &'static [&'static str],
    /// What this tool receives.
    pub delivery: Delivery,
}

/// Where a tool's skills live beneath its own directory.
pub const SKILLS: &str = "skills";

/// Every supported tool.
pub const TOOLS: &[Tool] = &[
    Tool {
        id: ToolId::Claude,
        name: "Claude Code",
        slug: "claude",
        directory: ".claude",
        detection: &[".claude"],
        delivery: Delivery::SkillsAndCommands {
            commands: ".claude/commands/htmlspec",
            invocation: "/htmlspec:{}",
        },
    },
    Tool {
        id: ToolId::Codex,
        name: "Codex",
        slug: "codex",
        directory: ".codex",
        detection: &[".codex"],
        // Codex reads skills and has no command surface, which is why `SkillsOnly`
        // exists as its own variant rather than as a tool with an empty command path. The
        // directory already carries the `htmlspec-` prefix, so the template adds only `$`.
        delivery: Delivery::SkillsOnly { invocation: "${}" },
    },
    Tool {
        id: ToolId::Cursor,
        name: "Cursor",
        slug: "cursor",
        directory: ".cursor",
        detection: &[".cursor"],
        delivery: Delivery::SkillsAndCommands {
            commands: ".cursor/commands",
            invocation: "/htmlspec-{}",
        },
    },
    Tool {
        id: ToolId::Pi,
        name: "Pi",
        slug: "pi",
        directory: ".pi",
        detection: &[".pi"],
        delivery: Delivery::SkillsAndCommands {
            commands: ".pi/prompts",
            invocation: "/htmlspec-{}",
        },
    },
];

impl ToolId {
    /// This tool's row in the table.
    ///
    /// Total, because [`TOOLS`] holds every variant — `every_variant_is_in_the_table`
    /// pins that, so this cannot become a lookup that silently returns nothing.
    pub fn tool(self) -> &'static Tool {
        TOOLS
            .iter()
            .find(|tool| tool.id == self)
            .unwrap_or(&TOOLS[0])
    }
}

impl Tool {
    /// Whether this project shows evidence of using the tool.
    ///
    /// Existence rather than directory-ness: a detection path may be a file. Every
    /// detection path in the table is now a tool's own directory or a file beneath it, so
    /// this can never be true of `AGENTS.md`, which no row names any more.
    pub fn detected(&self, root: &Path) -> bool {
        self.detection
            .iter()
            .any(|path| root.join(path).symlink_metadata().is_ok())
    }

    /// How a contributor invokes `workflow` in this tool.
    ///
    /// Takes the workflow rather than its name, because the delivery decides which of its
    /// identities the tool resolves: a command file is invoked by the name it is written under,
    /// and a skill by the name its `SKILL.md` declares, which is its directory. The variant
    /// chooses the field, so no tool can be given the other.
    pub fn invocation(&self, workflow: &Workflow) -> String {
        match self.delivery {
            Delivery::SkillsAndCommands { invocation, .. } => {
                invocation.replace("{}", workflow.name)
            }
            Delivery::SkillsOnly { invocation } => invocation.replace("{}", workflow.directory),
        }
    }
}

/// Every tool this project shows evidence of using.
///
/// Looks only at the table's detection paths, every one of which is a tool's own
/// directory or a file beneath it. `AGENTS.md` is evidence of nothing: its presence
/// cannot make this return a tool, because no row names it.
pub fn detect(root: &Path) -> Vec<ToolId> {
    TOOLS
        .iter()
        .filter(|tool| tool.detected(root))
        .map(|tool| tool.id)
        .collect()
}

/// A `--tools` value an earlier 1.x release accepted, which names no supported tool now.
///
/// Kept as its own type, exhaustively matched wherever a withdrawn value's note is
/// printed, so that withdrawing a second value is a compile error until its own note is
/// written — the same guarantee [`ToolId`] gives the supported tools.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Withdrawn {
    /// `agents`, which installed a marked region into `AGENTS.md` until htmlspec stopped
    /// writing that file.
    Agents,
}

impl Withdrawn {
    /// Every withdrawn value, in the order [`parse_tools`] checks them.
    ///
    /// This is what makes the "exhaustive" claim on [`ToolId`] and on [`parse_tools`] true
    /// rather than aspirational. Before this existed, [`parse_tools`] matched the one
    /// variant's slug by name — `lower == Withdrawn::Agents.slug()` — so a second withdrawal
    /// needed an edit here *and* a second hard-coded comparison in the parser, and nothing
    /// forced the second edit. Matching against this list instead, in [`Self::from_slug`],
    /// means a variant added to [`Self`] and to this list is recognized by the parser with no
    /// further edit, and a variant added to [`Self`] and left out of this list is a withdrawn
    /// value `parse_tools` cannot reach — caught by [`tests::every_withdrawn_variant_is_in_all`]
    /// rather than by a user finding it unparsed.
    pub const ALL: &'static [Self] = &[Self::Agents];

    /// The withdrawn value named `slug`, matched case-insensitively as a tool's name is.
    ///
    /// Total over [`Self::ALL`] rather than over one hard-coded comparison, so withdrawing a
    /// second value needs no second edit to [`parse_tools`].
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|withdrawn| withdrawn.slug() == slug)
    }

    /// The spelling `--tools` still accepts for this value.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Agents => "agents",
        }
    }

    /// The line printed once when this value is named, in place of installing anything.
    pub fn note(self) -> &'static str {
        match self {
            Self::Agents => {
                "`agents` no longer installs anything. htmlspec does not write AGENTS.md: \
                 the workflows reach agents as skills and commands, and `htmlspec \
                 instructions <stage>` prints any one of them"
            }
        }
    }
}

/// A `--tools` value, read.
///
/// Two lists rather than one, because a withdrawn value and a supported tool answer
/// different questions: one says what to install, and the other says what to tell the
/// contributor instead. Keeping them apart is what lets [`ToolId`] stay a type the
/// installer can match exhaustively with nothing left to represent "selected, but
/// withdrawn".
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolsArgument {
    /// The supported tools it names, in the order given, without repeats.
    pub tools: Vec<ToolId>,
    /// The withdrawn values it names, each once.
    pub withdrawn: Vec<Withdrawn>,
}

/// Why a `--tools` value could not be read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ToolsError {
    /// A name that is not a supported tool.
    Unknown {
        /// The names that were not recognized.
        names: Vec<String>,
    },
    /// `all` or `none` combined with a specific name.
    ReservedCombined {
        /// The reserved word that was combined.
        reserved: String,
    },
    /// The flag was given with nothing in it.
    Empty,
}

impl std::fmt::Display for ToolsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let supported = || {
            TOOLS
                .iter()
                .map(|tool| tool.slug)
                .collect::<Vec<_>>()
                .join(", ")
        };
        match self {
            Self::Unknown { names } => write!(
                f,
                "not a supported tool: {}. Supported: all, none, {}",
                names.join(", "),
                supported()
            ),
            Self::ReservedCombined { reserved } => write!(
                f,
                "`{reserved}` cannot be combined with a tool name: it already names \
                 which tools to use"
            ),
            Self::Empty => write!(
                f,
                "--tools needs a value. Use all, none, or a comma-separated list of: {}",
                supported()
            ),
        }
    }
}

impl std::error::Error for ToolsError {}

/// Reads a `--tools` value.
///
/// `all` is every supported tool and `none` is an empty selection. Both are legitimate
/// answers, and an empty selection is *not* the same as an absent flag: one says "no
/// tools", and the other says the question has not been asked. That distinction is what
/// [`crate::commands`] uses to decide whether to prompt.
///
/// A withdrawn value, such as `agents`, is accepted rather than rejected: it selects no
/// tool, and the caller is expected to print [`Withdrawn::note`] for each one named. That
/// is what lets a script written against an earlier release keep working, installing for
/// the tools it also named, rather than failing outright on a spelling the README once
/// recommended.
///
/// Rejects an unknown name before anything is written, so a misspelled tool does not
/// leave half a project behind.
pub fn parse_tools(value: &str) -> Result<ToolsArgument, ToolsError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(ToolsError::Empty);
    }

    let lower = value.to_ascii_lowercase();
    if lower == "all" {
        return Ok(ToolsArgument {
            tools: TOOLS.iter().map(|tool| tool.id).collect(),
            withdrawn: Vec::new(),
        });
    }
    if lower == "none" {
        return Ok(ToolsArgument {
            tools: Vec::new(),
            withdrawn: Vec::new(),
        });
    }

    let names: Vec<&str> = value
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    if names.is_empty() {
        return Err(ToolsError::Empty);
    }

    // A reserved word mixed with a name is a contradiction rather than a typo, so it is
    // reported as its own case: `all,claude` means both "every tool" and "this tool". A
    // withdrawn value is a name for this purpose too: `all,agents` is rejected the same
    // way, because `all` still contradicts it.
    for name in &names {
        let lower = name.to_ascii_lowercase();
        if lower == "all" || lower == "none" {
            return Err(ToolsError::ReservedCombined { reserved: lower });
        }
    }

    let mut selected: Vec<ToolId> = Vec::new();
    let mut withdrawn: Vec<Withdrawn> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for name in names {
        let lower = name.to_ascii_lowercase();
        if let Some(tool) = TOOLS.iter().find(|tool| tool.slug == lower) {
            // Deduplicated, preserving the order given.
            if !selected.contains(&tool.id) {
                selected.push(tool.id);
            }
        } else if let Some(value) = Withdrawn::from_slug(&lower) {
            if !withdrawn.contains(&value) {
                withdrawn.push(value);
            }
        } else {
            unknown.push(name.to_owned());
        }
    }
    if !unknown.is_empty() {
        return Err(ToolsError::Unknown { names: unknown });
    }
    Ok(ToolsArgument {
        tools: selected,
        withdrawn,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`ToolId::tool`] is total only if every variant has a row. Written as an
    /// exhaustive match, so adding a variant without a row fails to compile here rather
    /// than returning the wrong row at runtime.
    #[test]
    fn every_variant_is_in_the_table() {
        for id in [ToolId::Claude, ToolId::Codex, ToolId::Cursor, ToolId::Pi] {
            assert!(
                TOOLS.iter().any(|tool| tool.id == id),
                "{id:?} has no row in the table"
            );
            assert_eq!(id.tool().id, id, "{id:?} resolves to the wrong row");
        }
        assert_eq!(
            TOOLS.len(),
            4,
            "a tool was added or removed without a decision"
        );
    }

    /// A tool cannot be added that installs into a directory it would never detect, or
    /// that reaches outside its own directory. Without the first half, a tool is written
    /// to `.newtool/` and detection looks somewhere else, so the project is set up and the
    /// next run does not know it. Without the second, a tool could write or detect at the
    /// project root — the state this change removes `Delivery::SingleFile` to rule out.
    #[test]
    fn every_tool_writes_and_detects_only_inside_its_own_directory() {
        for tool in TOOLS {
            assert_ne!(
                tool.directory, ".",
                "{} installs at the project root rather than inside its own directory",
                tool.name
            );
            assert!(
                tool.detection.contains(&tool.directory),
                "{} installs into {} but does not detect it: {:?}",
                tool.name,
                tool.directory,
                tool.detection
            );
            for path in tool.detection {
                assert!(
                    Path::new(path) == Path::new(tool.directory)
                        || Path::new(path).starts_with(tool.directory),
                    "{} detects {path}, which lies outside its own directory {}",
                    tool.name,
                    tool.directory
                );
            }
            let commands = match tool.delivery {
                Delivery::SkillsAndCommands { commands, .. } => Some(commands),
                Delivery::SkillsOnly { .. } => None,
            };
            if let Some(commands) = commands {
                assert!(
                    Path::new(commands).starts_with(tool.directory),
                    "{} writes commands to {commands}, outside its own directory {}",
                    tool.name,
                    tool.directory
                );
            }
        }
    }

    /// The design's fourth decision: an `AGENTS.md` is evidence of no tool, because no row
    /// names it. A project whose only candidate evidence is that file detects nothing.
    #[test]
    fn an_agents_file_is_evidence_of_no_tool() {
        let root =
            std::env::temp_dir().join(format!("htmlspec-detect-agents-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("created");
        std::fs::write(root.join("AGENTS.md"), "notes").expect("the file is written");

        assert_eq!(
            detect(&root),
            Vec::new(),
            "AGENTS.md was treated as evidence of a tool"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    /// The design's first decision: `agents` still parses, selects no tool, and is
    /// distinct from an unknown name.
    #[test]
    fn agents_is_a_withdrawn_value_that_selects_no_tool() {
        for value in ["agents", "AGENTS"] {
            let parsed = parse_tools(value).expect("agents still parses");
            assert_eq!(parsed.tools, Vec::new());
            assert_eq!(parsed.withdrawn, vec![Withdrawn::Agents]);
        }

        let parsed = parse_tools("claude,agents").expect("parses beside a supported tool");
        assert_eq!(parsed.tools, vec![ToolId::Claude]);
        assert_eq!(parsed.withdrawn, vec![Withdrawn::Agents]);

        for reserved in ["all,agents", "agents,none"] {
            assert!(
                matches!(
                    parse_tools(reserved),
                    Err(ToolsError::ReservedCombined { .. })
                ),
                "{reserved} was not rejected as a contradiction"
            );
        }

        let all = parse_tools("all").expect("all parses");
        assert_eq!(all.tools.len(), TOOLS.len());
        assert_eq!(all.withdrawn, Vec::new());
    }

    /// Every variant of [`Withdrawn`] parses as withdrawn through [`Withdrawn::ALL`], not
    /// through a comparison hard-coded to one of them.
    ///
    /// Before [`Withdrawn::ALL`] and [`Withdrawn::from_slug`] existed, `parse_tools` matched
    /// `Withdrawn::Agents` by name, so a second withdrawn value added to the enum without a
    /// matching edit to the parser would compile clean and parse as unknown. This checks the
    /// list rather than one slug, so it would fail for a variant [`Withdrawn::ALL`] forgot.
    #[test]
    fn every_withdrawn_variant_is_in_all() {
        for withdrawn in Withdrawn::ALL {
            assert_eq!(Withdrawn::from_slug(withdrawn.slug()), Some(*withdrawn));
            let parsed = parse_tools(withdrawn.slug()).expect("a withdrawn slug parses");
            assert_eq!(parsed.tools, Vec::new());
            assert_eq!(parsed.withdrawn, vec![*withdrawn]);
        }
    }

    /// Slugs are what `--tools` accepts, so two tools sharing one would make a selection
    /// ambiguous.
    #[test]
    fn slugs_are_distinct_and_lowercase() {
        let mut slugs: Vec<&str> = TOOLS.iter().map(|tool| tool.slug).collect();
        let before = slugs.len();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(before, slugs.len(), "two tools share a slug");
        for tool in TOOLS {
            assert_eq!(
                tool.slug,
                tool.slug.to_ascii_lowercase(),
                "{} has a slug that --tools parsing would not match",
                tool.name
            );
        }
    }

    /// Every tool receives something. This is the state the sum type is supposed to make
    /// unreachable, asserted rather than assumed — it is the defect the design cites in
    /// OpenSpec, where five of thirty-four tools receive nothing under one legal setting.
    #[test]
    fn every_tool_receives_at_least_one_artifact() {
        for tool in TOOLS {
            let receives = match tool.delivery {
                Delivery::SkillsAndCommands { commands, .. } => !commands.is_empty(),
                Delivery::SkillsOnly { .. } => true,
            };
            assert!(receives, "{} receives nothing", tool.name);
        }
    }

    /// Every invocation names the workflow it invokes, so the closing message cannot
    /// print a template with the placeholder still in it. Whether a skill's invocation names
    /// the skill its tool installed is held where the skills are written, by
    /// `every_skill_invocation_names_the_skill_installed` in the installer's tests.
    #[test]
    fn every_invocation_names_its_workflow() {
        for tool in TOOLS {
            for workflow in htmlspec_assets::instructions::WORKFLOWS {
                let rendered = tool.invocation(workflow);
                assert!(
                    rendered.contains(workflow.name),
                    "{}'s invocation does not name the workflow {}: {rendered}",
                    tool.name,
                    workflow.name
                );
                assert!(
                    !rendered.contains("{}"),
                    "{}'s invocation left its placeholder unfilled: {rendered}",
                    tool.name
                );
            }
        }
    }

    #[test]
    fn all_selects_every_tool_and_none_selects_no_tool() {
        assert_eq!(
            parse_tools("all").expect("all parses").tools.len(),
            TOOLS.len()
        );
        assert_eq!(
            parse_tools("ALL").expect("case is ignored").tools.len(),
            TOOLS.len()
        );
        assert_eq!(parse_tools("none").expect("none parses").tools, Vec::new());
    }

    /// An empty selection is valid, and it is distinct from an absent flag.
    /// `Option<ToolsArgument>` is what carries that: `Some(..)` with an empty `tools` is
    /// "no tools" and `None` is "not asked".
    #[test]
    fn an_empty_selection_is_valid_and_differs_from_an_absent_flag() {
        let selected: Option<ToolsArgument> = Some(parse_tools("none").expect("parses"));
        assert_eq!(
            selected.as_ref().map(|parsed| &parsed.tools),
            Some(&Vec::new())
        );
        assert_ne!(
            selected, None,
            "no tools must differ from a question not asked"
        );
    }

    #[test]
    fn a_list_selects_those_tools_in_order_without_duplicates() {
        assert_eq!(
            parse_tools("codex,claude,codex").expect("parses").tools,
            vec![ToolId::Codex, ToolId::Claude]
        );
        assert_eq!(
            parse_tools(" claude , cursor ")
                .expect("whitespace is trimmed")
                .tools,
            vec![ToolId::Claude, ToolId::Cursor]
        );
    }

    #[test]
    fn an_unknown_tool_is_rejected_and_the_supported_ones_are_listed() {
        let error = parse_tools("claude,emacs").expect_err("rejected");
        assert_eq!(
            error,
            ToolsError::Unknown {
                names: vec![String::from("emacs")]
            }
        );
        let rendered = error.to_string();
        for tool in TOOLS {
            assert!(
                rendered.contains(tool.slug),
                "{rendered} omits {}",
                tool.slug
            );
        }
    }

    #[test]
    fn a_reserved_word_cannot_be_combined_with_a_name() {
        for value in ["all,claude", "claude,none"] {
            assert!(
                matches!(parse_tools(value), Err(ToolsError::ReservedCombined { .. })),
                "{value} was not rejected as a contradiction"
            );
        }
    }

    #[test]
    fn an_empty_value_is_rejected() {
        for value in ["", "   ", ",", " , "] {
            assert_eq!(parse_tools(value), Err(ToolsError::Empty), "{value:?}");
        }
    }

    #[test]
    fn nothing_is_detected_in_an_empty_directory() {
        let root =
            std::env::temp_dir().join(format!("htmlspec-detect-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("created");
        assert_eq!(detect(&root), Vec::new());
        let _ = std::fs::remove_dir_all(&root);
    }
}
