//! A leftover block in a contributor's `AGENTS.md`, read only to recommend removing it.
//!
//! htmlspec never writes `AGENTS.md`. Before this module existed, 1.5.0 and earlier wrote a
//! marked region into it on every `init`. A project that ran one of those releases may still
//! hold the block, and this module reads the project root's file, at most once per call, to
//! say so — nothing here ever writes, renames, or deletes the file.
//!
//! [`find`] is the one function that opens the file. It answers `None` on any read error,
//! including the file being absent, so a leftover check can never turn into a failure: the
//! note it feeds is advice, not a condition anything else depends on.

use std::path::Path;

use crate::version::ProjectVersion;

/// The file this module reads, at a project's root.
pub const AGENTS_FILE: &str = "AGENTS.md";

/// A block a program once wrote into a contributor's `AGENTS.md`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Block {
    /// htmlspec's own region, until 1.5.0.
    Htmlspec,
    /// OpenSpec's stub, 0.6 through 0.23.
    OpenSpec,
}

impl Block {
    /// The opening and closing markers this block is found between.
    const fn markers(self) -> (&'static str, &'static str) {
        match self {
            Self::Htmlspec => ("<!-- htmlspec:begin -->", "<!-- htmlspec:end -->"),
            Self::OpenSpec => ("<!-- OPENSPEC:START -->", "<!-- OPENSPEC:END -->"),
        }
    }
}

/// What the project root's `AGENTS.md` holds of one [`Block`].
///
/// A size can only be reported where the block's end is known, which is what keeps `Closed`
/// and `Unclosed` apart rather than giving `bytes` and `lines` a sentinel for "unknown".
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Leftover {
    /// Both markers are present, in order.
    Closed {
        /// Which block this is.
        block: Block,
        /// Its size, from the first byte of the opening marker through the last byte of the
        /// closing one.
        bytes: usize,
        /// Its size in lines, counted the same way.
        lines: usize,
        /// The release its header names, where one can be read.
        release: Option<ProjectVersion>,
    },
    /// The opening marker is present and no closing marker follows it.
    Unclosed {
        /// Which block this is.
        block: Block,
        /// The release its header names, where one can be read.
        release: Option<ProjectVersion>,
    },
}

impl Leftover {
    /// The note to print about this leftover, without the leading `note:`.
    ///
    /// The caller adds that prefix, as it already does for the similar "was left as it is"
    /// note about a stored asset that drifted from the pinned runtime — one convention for
    /// advisory lines, in one place.
    pub fn note(&self) -> String {
        match self {
            Self::Closed {
                block: Block::Htmlspec,
                bytes,
                lines,
                release,
            } => {
                let (start, end) = Block::Htmlspec.markers();
                format!(
                    "AGENTS.md holds a block {} wrote, {bytes} bytes in {lines} lines. \
                     htmlspec no longer maintains it, and agents that read AGENTS.md load it \
                     on every call. To remove it, delete the lines from `{start}` through \
                     `{end}`. htmlspec will not edit the file",
                    wrote_by(*release)
                )
            }
            Self::Closed {
                block: Block::OpenSpec,
                bytes,
                lines,
                ..
            } => {
                let (start, end) = Block::OpenSpec.markers();
                format!(
                    "AGENTS.md holds an OpenSpec stub, {bytes} bytes in {lines} lines, \
                     between `{start}` and `{end}`. This project no longer uses OpenSpec. \
                     To remove it, delete the lines from `{start}` through `{end}`. \
                     htmlspec will not edit the file"
                )
            }
            Self::Unclosed {
                block: Block::Htmlspec,
                release,
            } => {
                let (start, _end) = Block::Htmlspec.markers();
                format!(
                    "AGENTS.md holds htmlspec's opening marker, `{start}`, from {}, and no \
                     closing marker after it, so where that block ends cannot be told. \
                     htmlspec no longer maintains it, and agents that read AGENTS.md load it \
                     on every call. To remove it, delete from that marker through the end of \
                     the text htmlspec wrote. htmlspec will not edit the file",
                    wrote_by(*release)
                )
            }
            Self::Unclosed {
                block: Block::OpenSpec,
                ..
            } => {
                let (start, _end) = Block::OpenSpec.markers();
                format!(
                    "AGENTS.md holds OpenSpec's opening marker, `{start}`, and no closing \
                     marker after it, so where that stub ends cannot be told. This project no \
                     longer uses OpenSpec. To remove it, delete from that marker through the \
                     end of the text it wrote. htmlspec will not edit the file"
                )
            }
        }
    }
}

/// "htmlspec 1.5.0", or "an earlier htmlspec release" where no release could be read.
fn wrote_by(release: Option<ProjectVersion>) -> String {
    match release {
        Some(release) => format!("htmlspec {release}"),
        None => String::from("an earlier htmlspec release"),
    }
}

/// Reads `root`'s `AGENTS.md` and reports a [`Block`] it holds, if any.
///
/// Reads the file's bytes once, and never writes it. Any read error — the file is absent,
/// unreadable, or a directory — answers `None`, because this check is advisory: a file it
/// cannot read must give no note rather than fail the caller that asked for one.
pub fn find(root: &Path, block: Block) -> Option<Leftover> {
    let bytes = std::fs::read(root.join(AGENTS_FILE)).ok()?;
    find_in(&bytes, block)
}

/// Reads `root`'s `AGENTS.md` once and reports a [`Leftover`] for each of `blocks` that is
/// present, in the order given.
///
/// One read rather than one per block. A caller checking both [`Block::Htmlspec`] and
/// [`Block::OpenSpec`] used to call [`find`] once for each, opening and reading the file
/// twice for two answers a single read already holds everything needed for.
pub fn find_all(root: &Path, blocks: &[Block]) -> Vec<(Block, Leftover)> {
    let Ok(bytes) = std::fs::read(root.join(AGENTS_FILE)) else {
        return Vec::new();
    };
    blocks
        .iter()
        .filter_map(|&block| find_in(&bytes, block).map(|leftover| (block, leftover)))
        .collect()
}

/// [`find`] and [`find_all`]'s shared body, over bytes already read.
///
/// **A block counts only where its marker is a whole line on its own, trimmed.** Every
/// release of htmlspec's writer put the opening marker alone on its own line, with nothing
/// else there, and the closing marker the same way. Prose that only quotes a marker — "delete
/// the lines from `<!-- htmlspec:begin -->` through `<!-- htmlspec:end -->`", which is this
/// release's own upgrade note — shares a line with the sentence around it, so that line does
/// not equal the marker once leading and trailing whitespace is trimmed, and opens no block.
/// The earlier version of this function searched for the marker as a substring anywhere in
/// the file, which read a quotation as a real block.
///
/// **The release is read only from the line directly after the opening marker's own line**,
/// which is where every release's writer put the `Generated by htmlspec X.Y.Z` header. The
/// earlier version searched the whole remaining span for that header, which could misread a
/// *later* line in an unclosed block — a second `Generated by` line, or one only quoted in
/// prose further down the file — as this block's release.
fn find_in(bytes: &[u8], block: Block) -> Option<Leftover> {
    let (start_marker, end_marker) = block.markers();
    let lines = line_ranges(bytes);

    let start_index = lines
        .iter()
        .position(|&(start, end)| trim_ascii(&bytes[start..end]) == start_marker.as_bytes())?;
    let (start_line_start, start_line_end) = lines[start_index];
    let marker_start =
        start_line_start + leading_whitespace(&bytes[start_line_start..start_line_end]);

    let release = lines
        .get(start_index + 1)
        .and_then(|&(start, end)| find_release(&bytes[start..end]));

    let end_offset = lines[start_index + 1..]
        .iter()
        .position(|&(start, end)| trim_ascii(&bytes[start..end]) == end_marker.as_bytes());

    match end_offset {
        Some(offset) => {
            let (end_line_start, end_line_end) = lines[start_index + 1 + offset];
            let marker_end = end_line_start
                + leading_whitespace(&bytes[end_line_start..end_line_end])
                + end_marker.len();
            let span = &bytes[marker_start..marker_end];
            Some(Leftover::Closed {
                block,
                bytes: span.len(),
                lines: count_lines(span),
                release,
            })
        }
        None => Some(Leftover::Unclosed { block, release }),
    }
}

/// The byte range of each line in `bytes`, split on `\n` and excluding it, in order.
///
/// A file with no trailing newline still ends in one range, from the last `\n` (or the
/// start of the file, if there is none) through the end of the bytes — so the final line is
/// never dropped for lacking a newline of its own.
fn line_ranges(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            ranges.push((start, index));
            start = index + 1;
        }
    }
    ranges.push((start, bytes.len()));
    ranges
}

/// `bytes` with leading and trailing ASCII whitespace removed.
///
/// Byte-for-byte rather than through `str::trim`, so a line need not be valid UTF-8 to be
/// compared with a marker, which is ASCII.
fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    &bytes[start..end]
}

/// How many bytes of leading ASCII whitespace `bytes` opens with.
///
/// Used to find where a marker starts within the line that holds it exactly once it is
/// trimmed, so an indented marker still reports a span that starts at the marker's own first
/// byte rather than at the line's.
fn leading_whitespace(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|byte| byte.is_ascii_whitespace())
        .count()
}

/// The marker every release of htmlspec's writer put right after the opening one.
const RELEASE_PREFIX: &[u8] = b"Generated by htmlspec ";

/// The release named in a `Generated by htmlspec X.Y.Z` header within `line`, if one is there
/// and is readable as a [`ProjectVersion`].
fn find_release(line: &[u8]) -> Option<ProjectVersion> {
    let at = find_bytes(line, RELEASE_PREFIX)?;
    let after = &line[at + RELEASE_PREFIX.len()..];
    // The header continues "{version}. Edits between...", so the version ends at the full
    // stop that opens the next sentence.
    let end = find_bytes(after, b". ")?;
    let text = std::str::from_utf8(&after[..end]).ok()?;
    ProjectVersion::parse(text).ok()
}

/// How many lines `span` holds, counting a final line with no trailing newline as one.
fn count_lines(span: &[u8]) -> usize {
    span.iter().filter(|byte| **byte == b'\n').count() + 1
}

/// The first position at which `needle` occurs in `haystack`, searched byte for byte so
/// neither side needs to be valid UTF-8.
fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("htmlspec-leftover-{label}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("created");
            Self(path)
        }

        fn write(&self, bytes: &[u8]) {
            std::fs::write(self.0.join(AGENTS_FILE), bytes).expect("written");
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A complete block in the shape 1.5.0's writer produced.
    fn htmlspec_block(release: &str) -> String {
        format!(
            "<!-- htmlspec:begin -->\n\
             <!-- Generated by htmlspec {release}. Edits between these markers are replaced \
             when `htmlspec init` runs again. -->\n\n\
             ## htmlspec: apply\n\nBody.\n\
             <!-- htmlspec:end -->"
        )
    }

    #[test]
    fn no_file_gives_none() {
        let scratch = Scratch::new("absent");
        assert_eq!(find(&scratch.0, Block::Htmlspec), None);
    }

    #[test]
    fn a_hand_written_file_gives_none() {
        let scratch = Scratch::new("hand-written");
        scratch.write(b"# My notes\n\nMine.\n");
        assert_eq!(find(&scratch.0, Block::Htmlspec), None);
        assert_eq!(find(&scratch.0, Block::OpenSpec), None);
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_file_gives_none() {
        use std::os::unix::fs::PermissionsExt;

        let scratch = Scratch::new("unreadable");
        scratch.write(htmlspec_block("1.5.0").as_bytes());
        let path = scratch.0.join(AGENTS_FILE);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000))
            .expect("permissions set");
        let result = find(&scratch.0, Block::Htmlspec);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))
            .expect("restored, so the scratch directory can be removed");
        // Root can read a file with no permission bits set, so this assertion only holds
        // where the process is not root, which is how continuous integration runs it.
        if !uid_is_root() {
            assert_eq!(result, None);
        }
    }

    #[cfg(unix)]
    fn uid_is_root() -> bool {
        // Read through the `id` executable rather than `libc::getuid`, so this test needs no
        // `unsafe` — the workspace forbids it, and a shelled-out check is cheap for a guard
        // that exists only to skip one assertion under a root build sandbox.
        std::process::Command::new("id")
            .arg("-u")
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).trim() == "0")
            .unwrap_or(false)
    }

    #[test]
    fn a_complete_block_gives_closed_with_counted_bytes_and_lines_and_its_release() {
        let scratch = Scratch::new("closed");
        let prefix = "# Mine\n\n";
        let block = htmlspec_block("1.5.0");
        scratch.write(format!("{prefix}{block}\n").as_bytes());

        let found = find(&scratch.0, Block::Htmlspec).expect("found");
        match found {
            Leftover::Closed {
                block: Block::Htmlspec,
                bytes,
                lines,
                release,
            } => {
                assert_eq!(bytes, block.len());
                assert_eq!(lines, block.matches('\n').count() + 1);
                assert_eq!(
                    release,
                    Some(ProjectVersion::parse("1.5.0").expect("parses"))
                );
            }
            other => panic!("expected Closed, got {other:?}"),
        }
    }

    #[test]
    fn a_block_with_no_header_line_gives_no_release() {
        let scratch = Scratch::new("no-header");
        scratch.write(b"<!-- htmlspec:begin -->\nsomething\n<!-- htmlspec:end -->");
        match find(&scratch.0, Block::Htmlspec).expect("found") {
            Leftover::Closed { release, .. } => assert_eq!(release, None),
            other => panic!("expected Closed, got {other:?}"),
        }
    }

    #[test]
    fn an_opening_marker_alone_gives_unclosed() {
        let scratch = Scratch::new("unclosed");
        scratch.write(
            b"<!-- htmlspec:begin -->\n\
              <!-- Generated by htmlspec 1.3.2. Edits between these markers are replaced \
              when `htmlspec init` runs again. -->\n\nsomething\n\nMy own prose below.\n",
        );
        match find(&scratch.0, Block::Htmlspec).expect("found") {
            Leftover::Unclosed { release, .. } => {
                assert_eq!(
                    release,
                    Some(ProjectVersion::parse("1.3.2").expect("parses"))
                );
            }
            other => panic!("expected Unclosed, got {other:?}"),
        }
    }

    #[test]
    fn a_closing_marker_only_before_the_opening_one_gives_unclosed() {
        let scratch = Scratch::new("reversed");
        scratch.write(b"<!-- htmlspec:end -->\n\nMy notes.\n\n<!-- htmlspec:begin -->\nmore\n");
        assert!(matches!(
            find(&scratch.0, Block::Htmlspec),
            Some(Leftover::Unclosed { .. })
        ));
    }

    #[test]
    fn an_openspec_stub_is_found_under_openspec_and_not_under_htmlspec() {
        let scratch = Scratch::new("openspec");
        scratch.write(b"<!-- OPENSPEC:START -->\nstub\n<!-- OPENSPEC:END -->\n");
        assert!(find(&scratch.0, Block::Htmlspec).is_none());
        match find(&scratch.0, Block::OpenSpec).expect("found") {
            Leftover::Closed {
                block: Block::OpenSpec,
                release,
                ..
            } => assert_eq!(release, None, "OpenSpec's stub names no release"),
            other => panic!("expected Closed, got {other:?}"),
        }
    }

    #[test]
    fn invalid_utf8_around_the_block_does_not_stop_it_being_found() {
        let scratch = Scratch::new("non-utf8");
        let mut bytes = vec![0xff, 0xfe, b'#', b' ', 0xff];
        bytes.extend_from_slice(b"\n\n");
        bytes.extend_from_slice(htmlspec_block("1.5.0").as_bytes());
        // On its own line: the closing marker's own line must equal the marker once trimmed,
        // so invalid UTF-8 glued directly onto it with no newline would no longer be "around"
        // the block but inside the one line that has to match exactly.
        bytes.extend_from_slice(b"\n");
        bytes.extend_from_slice(&[0xff, 0xfe]);
        scratch.write(&bytes);

        assert!(matches!(
            find(&scratch.0, Block::Htmlspec),
            Some(Leftover::Closed { .. })
        ));
    }

    /// Prose that only quotes the markers inline, the way this release's own upgrade note
    /// does, opens no block.
    ///
    /// **The earlier version of this check would have read this as a real block.** It
    /// searched for the marker as a substring anywhere in the file, and a sentence that
    /// quotes `<!-- htmlspec:begin -->` in backticks contains that substring. A block counts
    /// only where the marker is a whole line on its own, trimmed, and a quotation shares its
    /// line with the rest of the sentence.
    #[test]
    fn prose_that_only_quotes_the_markers_inline_gives_no_block() {
        let scratch = Scratch::new("prose-quotation");
        scratch.write(
            b"A block an earlier release wrote there, between `<!-- htmlspec:begin -->` and \
              `<!-- htmlspec:end -->`, stays exactly as it is. Delete the lines from \
              `<!-- htmlspec:begin -->` through `<!-- htmlspec:end -->` to remove it.\n",
        );
        assert_eq!(find(&scratch.0, Block::Htmlspec), None);
        assert_eq!(find(&scratch.0, Block::OpenSpec), None);
    }

    /// An unclosed block's release is read only from the line right after the opening
    /// marker, never from a later line that also happens to hold a `Generated by htmlspec`
    /// header.
    ///
    /// **The earlier version of this check could misread this.** It searched the whole
    /// remainder of the file for the header, so a second header further down — here, one a
    /// person's own prose quotes — would have been read as this block's release.
    #[test]
    fn an_unclosed_block_does_not_read_a_later_lines_release() {
        let scratch = Scratch::new("unclosed-later-release");
        scratch.write(
            b"<!-- htmlspec:begin -->\n\
              something, with no Generated by line right after the marker\n\n\
              Quoting it in my own notes: `<!-- Generated by htmlspec 9.9.9. -->`\n",
        );
        match find(&scratch.0, Block::Htmlspec).expect("found") {
            Leftover::Unclosed { release, .. } => {
                assert_eq!(
                    release, None,
                    "a later line's header was misread as the release"
                );
            }
            other => panic!("expected Unclosed, got {other:?}"),
        }
    }

    #[test]
    fn every_note_names_the_lines_to_delete_and_says_htmlspec_will_not_edit_the_file() {
        let closed = Leftover::Closed {
            block: Block::Htmlspec,
            bytes: 10,
            lines: 2,
            release: Some(ProjectVersion::parse("1.5.0").expect("parses")),
        };
        let unclosed = Leftover::Unclosed {
            block: Block::Htmlspec,
            release: None,
        };
        for leftover in [&closed, &unclosed] {
            let note = leftover.note();
            assert!(note.contains("htmlspec will not edit the file"), "{note}");
        }
        assert!(closed.note().contains("delete the lines from"));
        assert!(unclosed.note().contains("delete from that marker"));
    }
}
