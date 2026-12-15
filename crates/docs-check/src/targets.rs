//! The buildl targets that the shipped prose names, held to `build.lua`.
//!
//! Its own module because its subject is a command rather than a path, an output or a version, and
//! no other guard reads `build.lua`. `AGENTS.md` describes what the gate runs, and a README or a
//! book chapter tells a reader to run a target; a target that is renamed or dropped, or one added
//! to the build that `AGENTS.md` never mentions, leaves that prose false and nothing in the build
//! notices. The prose must also name nothing of the cargo-make runner this build replaced.
//!
//! Responsibilities:
//!
//! - Reading the target names that `build.lua` declares: `target`, `test` and `alias` calls and
//!   the `rust` plugin's `binary`, `test` and `library` calls, each with a string-literal name. A
//!   call in a comment or a string declares nothing, long strings and long comments included, and
//!   neither does `option`, `use` or any other call.
//! - Finding every `//:name` label in a fenced code block or an inline code span of the documents
//!   `workspace::documents` lists (`AGENTS.md`, the root `README.md` and every `README.md` under
//!   `crates/`, the examples' included) and of every chapter directly in `book/src/`, and requiring
//!   the name to be declared. A label glued to a word, a slash or a colon is not a label, and what
//!   follows the label is ignored.
//! - Requiring every declared target to be run as `//:name` in a code span or a code block of
//!   `AGENTS.md`. A bare `:name` would also be satisfied by prose that merely mentions the word,
//!   so the label form is the one that names a target. No target is excepted as plumbing: each is
//!   part of what the build runs.
//! - Reporting `cargo make`, `cargo-make` and `Makefile.toml` wherever they appear in those
//!   documents, in code or in plain text: the runner is gone, and any mention of it is stale.
//! - Reporting a `build.lua`, a document or the chapter directory that cannot be read.
//!
//! Non-responsibilities: what a target does, which is the target and the gate; labels in `build.lua`
//! itself; a call without parentheses, which declares nothing here; and indented code blocks, HTML
//! and text outside backticks, which are not code here.

use std::fs;
use std::path::Path;

use crate::workspace::documents;

/// The build file, relative to the repository root.
const BUILDLUA: &str = "build.lua";

/// The document that must name the build's targets, relative to the repository root.
const AGENTS_MD: &str = "AGENTS.md";

/// The chapter directory of the book, relative to the repository root; every `.md` file directly
/// in it is scanned.
const BOOK_SRC: &str = "book/src";

/// The spellings of the removed runner: the prose must name none of them.
const REMOVED: [&str; 3] = ["cargo make", "cargo-make", "Makefile.toml"];

/// What every target name is written with: ASCII letters, digits, `.`, `-` and `_`.
fn is_name(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_')
}

/// A piece of code in a document: an inline span or one line of a fenced block.
#[derive(Debug, PartialEq, Eq)]
struct Region {
    /// 1-based line the piece starts on.
    line: usize,
    /// Its text. An inline span that runs over several lines has them joined with a space.
    text: String,
}

/// The paragraph being collected, and what decides where it ends.
#[derive(Default)]
struct Paragraph {
    /// Its lines, joined with `\n`.
    text: String,
    /// 1-based line of its first line.
    line: usize,
    /// Whether it is inside a blockquote, whose continuation lines carry the marker.
    quoted: bool,
}

impl Paragraph {
    /// Pushes the spans of the paragraph and starts an empty one.
    fn end(&mut self, regions: &mut Vec<Region>) {
        inline_spans(&self.text, self.line, regions);
        self.text.clear();
        self.quoted = false;
    }

    /// Adds a line, which starts the paragraph when it is empty.
    fn push(&mut self, number: usize, line: &str) {
        if self.text.is_empty() {
            self.line = number;
        } else {
            self.text.push('\n');
        }
        self.text.push_str(line);
    }
}

/// Every inline span and every line of a fenced block in `text`, in order.
///
/// A fence is three or more backticks or tildes opening a line, closed by a line of the same
/// character at least as long and nothing else, or by the end of the text; the info string of a
/// backtick fence holds no backtick. A paragraph ends at a blank line, a fence, an ATX heading
/// (which is a paragraph of its own), a bullet or numbered item, and a blockquote line that does
/// not continue a quote. A span is a run of backticks closed by a run of the same length within
/// the paragraph; a run with no closer is ordinary text, and a backslash makes the backtick after
/// it ordinary text outside a span.
fn code_regions(text: &str) -> Vec<Region> {
    let mut regions = Vec::new();
    let mut paragraph = Paragraph::default();
    // The open fence's character and length.
    let mut fence: Option<(char, usize)> = None;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        if let Some((mark, length)) = fence {
            let closing = line.trim();
            if closing.len() >= length && closing.chars().all(|ch| ch == mark) {
                fence = None;
            } else {
                regions.push(Region {
                    line: number,
                    text: line.to_owned(),
                });
            }
            continue;
        }
        if let Some(opened) = fence_opening(line) {
            paragraph.end(&mut regions);
            fence = Some(opened);
        } else if line.trim().is_empty() {
            paragraph.end(&mut regions);
        } else if is_heading(line) {
            paragraph.end(&mut regions);
            paragraph.push(number, line);
            paragraph.end(&mut regions);
        } else if let Some(quote) = quoted_content(line) {
            if !paragraph.quoted {
                paragraph.end(&mut regions);
                paragraph.quoted = true;
            }
            paragraph.push(number, quote);
        } else {
            if is_list_item(line) {
                paragraph.end(&mut regions);
            }
            paragraph.push(number, line);
        }
    }
    paragraph.end(&mut regions);
    regions
}

/// The line without its leading spaces, at most three of them: more is an indented code block.
fn unindented(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(' ');
    (line.len() - rest.len() <= 3).then_some(rest)
}

/// The character and length of the fence a line opens, or `None` when it opens none.
fn fence_opening(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start();
    let mark = trimmed
        .chars()
        .next()
        .filter(|ch| matches!(ch, '`' | '~'))?;
    let length = trimmed.chars().take_while(|ch| *ch == mark).count();
    let info = &trimmed[length..];
    (length >= 3 && !(mark == '`' && info.contains('`'))).then_some((mark, length))
}

/// Whether a line is an ATX heading: one to six `#` and then a space, a tab or the end.
fn is_heading(line: &str) -> bool {
    let Some(rest) = unindented(line) else {
        return false;
    };
    let hashes = rest.chars().take_while(|ch| *ch == '#').count();
    (1..=6).contains(&hashes)
        && rest[hashes..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace)
}

/// Whether a line starts a bullet (`-`, `*`, `+`) or a numbered item (up to nine digits, then `.`
/// or `)`), each followed by a space or a tab.
fn is_list_item(line: &str) -> bool {
    let Some(rest) = unindented(line) else {
        return false;
    };
    let after_marker = if let Some(after) = rest.strip_prefix(['-', '*', '+']) {
        after
    } else {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if !(1..=9).contains(&digits) {
            return false;
        }
        match rest[digits..].strip_prefix(['.', ')']) {
            Some(after) => after,
            None => return false,
        }
    };
    after_marker.starts_with([' ', '\t'])
}

/// What a blockquote line says after its `>` and the one space that may follow, or `None` when the
/// line is not a blockquote line.
fn quoted_content(line: &str) -> Option<&str> {
    let after = unindented(line)?.strip_prefix('>')?;
    Some(after.strip_prefix(' ').unwrap_or(after))
}

/// Pushes every inline code span of one paragraph, which starts on `first_line`.
fn inline_spans(paragraph: &str, first_line: usize, regions: &mut Vec<Region>) {
    let bytes = paragraph.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'\\' && bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) {
            at += 2;
            continue;
        }
        if bytes[at] != b'`' {
            at += 1;
            continue;
        }
        let open = at;
        while bytes.get(at) == Some(&b'`') {
            at += 1;
        }
        let width = at - open;
        let mut scan = at;
        while scan < bytes.len() {
            if bytes[scan] != b'`' {
                scan += 1;
                continue;
            }
            let run = scan;
            while bytes.get(scan) == Some(&b'`') {
                scan += 1;
            }
            if scan - run == width {
                regions.push(Region {
                    line: first_line + paragraph[..open].matches('\n').count(),
                    text: paragraph[at..run].replace('\n', " "),
                });
                at = scan;
                break;
            }
        }
    }
}

/// The calls that declare a target, matched on the method name after any receiver: `b.test(`,
/// `rust.binary(` and the like.
const DECLARE: [&str; 5] = ["target", "test", "alias", "binary", "library"];

/// Skips a short string starting at its quote, leaving `at` past its closer or at the end.
fn skip_string(bytes: &[u8], at: &mut usize) {
    let quote = bytes[*at];
    *at += 1;
    while let Some(&ch) = bytes.get(*at) {
        *at += 1;
        if ch == b'\\' {
            if bytes.get(*at).is_some() {
                *at += 1;
            }
        } else if ch == quote {
            break;
        }
    }
}

/// The level of the long bracket opening at `at` (`[[`, `[=[`, ...), or `None` when `at` holds no
/// opening bracket.
fn bracket_level(bytes: &[u8], at: usize) -> Option<usize> {
    if bytes.get(at) != Some(&b'[') {
        return None;
    }
    let mut level = 0;
    while bytes.get(at + 1 + level) == Some(&b'=') {
        level += 1;
    }
    (bytes.get(at + 1 + level) == Some(&b'[')).then_some(level)
}

/// Skips a long string or comment whose opening bracket starts at `at`, leaving `at` past its
/// closer or at the end.
fn skip_long(bytes: &[u8], at: &mut usize) {
    let level = bracket_level(bytes, *at).unwrap_or(0);
    *at += 2 + level;
    while *at < bytes.len() {
        let closer = bytes[*at] == b']'
            && (0..level).all(|i| bytes.get(*at + 1 + i) == Some(&b'='))
            && bytes.get(*at + 1 + level) == Some(&b']');
        if closer {
            *at += 2 + level;
            return;
        }
        *at += 1;
    }
}

/// Skips a comment starting at the first `-` of `--`, leaving `at` past a long comment's closer,
/// at the line's end, or at the end.
fn skip_comment(bytes: &[u8], at: &mut usize) {
    if bracket_level(bytes, *at + 2).is_some() {
        *at += 2;
        skip_long(bytes, at);
    } else {
        while let Some(&ch) = bytes.get(*at) {
            if ch == b'\n' {
                break;
            }
            *at += 1;
        }
    }
}

/// Skips whitespace and comments.
fn skip_gap(bytes: &[u8], at: &mut usize) {
    loop {
        while bytes.get(*at).is_some_and(u8::is_ascii_whitespace) {
            *at += 1;
        }
        if bytes.get(*at) == Some(&b'-') && bytes.get(*at + 1) == Some(&b'-') {
            skip_comment(bytes, at);
        } else {
            return;
        }
    }
}

/// The short string literal at `at`, leaving `at` past its closer, or `None` when `at` holds no
/// short literal. Escapes resolve to the character they escape.
fn read_literal(bytes: &[u8], at: &mut usize) -> Option<String> {
    let quote = *bytes.get(*at)?;
    if quote != b'\'' && quote != b'"' {
        return None;
    }
    let mut name = Vec::new();
    *at += 1;
    while let Some(&ch) = bytes.get(*at) {
        *at += 1;
        if ch == b'\\' {
            let &escaped = bytes.get(*at)?;
            name.push(escaped);
            *at += 1;
        } else if ch == quote {
            return String::from_utf8(name).ok();
        } else {
            name.push(ch);
        }
    }
    None
}

/// The target names `build.lua` declares, sorted, each once.
fn declared_targets(code: &str) -> Vec<String> {
    let bytes = code.as_bytes();
    let mut at = 0;
    let mut found = Vec::new();
    // The last identifier read: `b.test(` reads `b`, then `.`, then the `test` that the `(` calls.
    let mut word: Option<String> = None;
    while at < bytes.len() {
        let ch = bytes[at];
        if ch == b'-' && bytes.get(at + 1) == Some(&b'-') {
            // A comment is whitespace: it does not end the call it stands in.
            skip_comment(bytes, &mut at);
        } else if ch == b'\'' || ch == b'"' {
            skip_string(bytes, &mut at);
            word = None;
        } else if ch == b'[' && bracket_level(bytes, at).is_some() {
            skip_long(bytes, &mut at);
            word = None;
        } else if ch == b'.' && bytes.get(at + 1) == Some(&b'.') {
            at += 2;
            word = None;
        } else if ch == b'.' {
            at += 1;
        } else if ch.is_ascii_alphabetic() || ch == b'_' {
            let start = at;
            while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                at += 1;
            }
            word = Some(code[start..at].to_owned());
        } else if ch == b'(' {
            at += 1;
            if word.as_deref().is_some_and(|name| DECLARE.contains(&name)) {
                skip_gap(bytes, &mut at);
                if let Some(name) = read_literal(bytes, &mut at) {
                    found.push(name);
                }
            }
            word = None;
        } else if ch.is_ascii_whitespace() {
            at += 1;
        } else {
            at += 1;
            word = None;
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Every `//:name` label a piece of code names, in order.
fn labels_run(code: &str) -> Vec<&str> {
    let mut labels = Vec::new();
    let mut rest = code;
    while let Some(pos) = rest.find("//:") {
        let glued = rest[..pos].chars().next_back().is_some_and(|ch| {
            ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':' | '/')
        });
        let after = &rest[pos + "//:".len()..];
        let end = after.find(|ch| !is_name(ch)).unwrap_or(after.len());
        if !glued && end > 0 {
            labels.push(&after[..end]);
        }
        rest = after;
    }
    labels
}

/// One line for every `//:name` label in `text` whose name is not in `declared`, in order.
/// `shown` is the document's path as the line prints it.
fn unknown_target_problems(shown: &str, text: &str, declared: &[&str]) -> Vec<String> {
    code_regions(text)
        .iter()
        .flat_map(|region| {
            labels_run(&region.text)
                .into_iter()
                .filter(|label| !declared.contains(label))
                .map(|label| {
                    format!(
                        "{shown}:{}: runs `//:{label}`, but {BUILDLUA} declares no target `{label}`",
                        region.line
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// One line for every declared target that no code of `guidance` runs as `//:name`, in the order
/// they are declared.
fn unnamed_target_problems(guidance: &str, declared: &[&str]) -> Vec<String> {
    let regions = code_regions(guidance);
    declared
        .iter()
        .filter(|target| {
            !regions
                .iter()
                .any(|region| labels_run(&region.text).contains(target))
        })
        .map(|target| format!("{AGENTS_MD}: never names `//:{target}`, which {BUILDLUA} declares"))
        .collect()
}

/// One line for every line of `text` that names the removed runner, in order.
fn removed_problems(shown: &str, text: &str) -> Vec<String> {
    text.lines()
        .enumerate()
        .flat_map(|(index, line)| {
            REMOVED
                .iter()
                .copied()
                .filter(|term| line.contains(*term))
                .map(|term| {
                    format!(
                        "{shown}:{}: names `{term}`, which the buildl migration removed; run the buildl target instead",
                        index + 1
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The text of a document, or the problem line saying why it cannot be read.
fn read_document(root: &Path, rel: &str) -> Result<String, String> {
    fs::read_to_string(root.join(rel)).map_err(|err| format!("{rel}: could not be read: {err}"))
}

/// The chapters of the book, as paths relative to the root, in name order.
fn book_chapters(root: &Path) -> Result<Vec<String>, String> {
    let listed = fs::read_dir(root.join(BOOK_SRC)).and_then(Iterator::collect::<Result<Vec<_>, _>>);
    let entries = listed.map_err(|err| format!("{BOOK_SRC}: could not be listed: {err}"))?;
    let mut chapters: Vec<String> = entries
        .iter()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| {
            Path::new(name)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        })
        .map(|name| format!("{BOOK_SRC}/{name}"))
        .collect();
    chapters.sort();
    Ok(chapters)
}

/// A document's path under `root`, written with `/` on every platform.
fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Every way the prose under `root` drifts from `build.lua`, one line each, empty when it does not.
///
/// A `build.lua` that cannot be read is the only line then: with no targets to compare with, any
/// other line would only be noise. A document or the chapter directory that cannot be read is a
/// line of its own and the others are still read.
fn problems(root: &Path) -> Vec<String> {
    let build = match fs::read_to_string(root.join(BUILDLUA)) {
        Ok(build) => build,
        Err(err) => return vec![format!("{BUILDLUA}: could not be read: {err}")],
    };
    let declared = declared_targets(&build);
    let refs: Vec<&str> = declared.iter().map(String::as_str).collect();
    let mut found = Vec::new();
    let mut documents: Vec<String> = documents(root)
        .iter()
        .map(|path| shown(root, path))
        .collect();
    match book_chapters(root) {
        Ok(chapters) => documents.extend(chapters),
        Err(line) => found.push(line),
    }
    for rel in &documents {
        match read_document(root, rel) {
            Ok(text) => {
                found.extend(removed_problems(rel, &text));
                found.extend(unknown_target_problems(rel, &text, &refs));
                if rel == AGENTS_MD {
                    found.extend(unnamed_target_problems(&text, &refs));
                }
            }
            Err(line) => found.push(line),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::unwrap_used,
        reason = "fixtures are known to be creatable; a panic is the failure signal"
    )]

    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use super::{code_regions, declared_targets, problems, unknown_target_problems};
    use crate::workspace;

    /// A build file shaped like the real one: two plain targets, one plugin binary, one option
    /// that is not a target, and a comment and a helper call that declare nothing.
    const BUILDFILE: &str = r#"
local b = buildl
local rust = buildl.use("rust")

-- b.test("commented") declares nothing, and neither does "x".
b.test("gate", {})
b.target("lib", { outputs = { "lib.so" } })
rust.binary("app", { args = rust.package("app") })
b.option("crate", { default = "" })
"#;

    /// An `AGENTS.md` that runs every target as `//:name` in a code block or a code span, and also
    /// uses `:lib` bare and `buildl test` without a label: neither names a target.
    const AGENTS: &str = r"## Commands

```bash
buildl test //:gate
buildl build //:lib //:app
```

The gate runs `//:gate` and `//:lib`, and ships `//:app`. `buildl test` runs
every test, and `:lib` alone is not the label form.
";

    fn write(root: &Path, rel: &str, content: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// A whole valid tree: the build file above, the `AGENTS.md` above, and the READMEs (root, two
    /// crates, the examples index and one example) and a book chapter that run only declared
    /// targets. Every test changes one input of it.
    fn fixture() -> TempDir {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write(root, "build.lua", BUILDFILE);
        write(root, "AGENTS.md", AGENTS);
        write(root, "README.md", "Run `buildl build //:app` to ship.\n");
        write(root, "crates/airsl/README.md", "No targets here.\n");
        write(
            root,
            "crates/airsl/examples/README.md",
            "No targets here.\n",
        );
        write(
            root,
            "crates/airsl/examples/demo/README.md",
            "No targets here.\n",
        );
        write(root, "crates/airsl-cli/README.md", "No targets here.\n");
        write(root, "book/src/ch01.md", "Then `buildl test //:gate`.\n");
        dir
    }

    /// Leaves the documents that run targets with text that runs none, for a test that swaps the
    /// build file and wants only its own problem.
    fn quiet_documents(root: &Path) {
        write(root, "README.md", "Nothing to run.\n");
        write(root, "book/src/ch01.md", "Nothing to run.\n");
    }

    const DECLARED: [&str; 3] = ["app", "gate", "lib"];

    /// The refusal line for a `//:label` of `text` at `line`, for a label that is not in
    /// `DECLARED`.
    fn unknown(shown: &str, line: usize, label: &str) -> String {
        format!("{shown}:{line}: runs `//:{label}`, but build.lua declares no target `{label}`")
    }

    /// The refusal line for a target that `AGENTS.md` never names.
    fn unnamed(target: &str) -> String {
        format!("AGENTS.md: never names `//:{target}`, which build.lua declares")
    }

    /// The refusal line for a removed spelling on `line` of a document.
    fn removed(shown: &str, line: usize, term: &str) -> String {
        format!(
            "{shown}:{line}: names `{term}`, which the buildl migration removed; run the buildl target instead"
        )
    }

    #[test]
    fn the_fixture_tree_has_no_problem() {
        let dir = fixture();
        assert_eq!(problems(dir.path()), Vec::<String>::new());
    }

    #[test]
    fn a_label_build_lua_does_not_declare_is_reported_in_a_code_block() {
        let dir = fixture();
        write(
            dir.path(),
            "AGENTS.md",
            &format!("{AGENTS}\n```bash\nbuildl test //:nosuch\n```\n"),
        );
        assert_eq!(
            problems(dir.path()),
            vec![unknown("AGENTS.md", 12, "nosuch")]
        );
    }

    #[test]
    fn a_label_build_lua_does_not_declare_is_reported_in_every_document_that_names_it() {
        let dir = fixture();
        for rel in [
            "README.md",
            "crates/airsl/README.md",
            "crates/airsl/examples/README.md",
            "crates/airsl/examples/demo/README.md",
            "crates/airsl-cli/README.md",
            "book/src/ch01.md",
        ] {
            write(dir.path(), rel, "text\nthen `buildl test //:nosuch` runs\n");
        }
        assert_eq!(
            problems(dir.path()),
            [
                "README.md",
                "crates/airsl/README.md",
                "crates/airsl/examples/README.md",
                "crates/airsl/examples/demo/README.md",
                "crates/airsl-cli/README.md",
                "book/src/ch01.md",
            ]
            .map(|rel| unknown(rel, 2, "nosuch"))
        );
    }

    #[test]
    fn every_book_chapter_is_read_in_name_order() {
        let dir = fixture();
        write(dir.path(), "book/src/b.md", "`//:two`\n");
        write(dir.path(), "book/src/a.md", "`//:one`\n");
        write(dir.path(), "book/src/notes.txt", "`//:ignored`\n");
        let found = problems(dir.path());
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with("book/src/a.md:1: "), "{found:?}");
        assert!(found[1].starts_with("book/src/b.md:1: "), "{found:?}");
    }

    #[test]
    fn a_label_glued_to_a_word_a_slash_or_a_colon_is_not_a_label() {
        let text = "Run `x//:one`, `///:two` and `y://:three` now\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_address_with_two_slashes_is_not_a_label() {
        let text = "See `https://example.com/x` and `file:///y`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_empty_label_is_not_a_label() {
        let text = "Run `//:` now\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            Vec::<String>::new()
        );
    }

    #[test]
    fn several_labels_in_one_region_are_each_reported() {
        let text = "Run `//:one //:two`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 1, "one"), unknown("x.md", 1, "two")]
        );
    }

    #[test]
    fn what_follows_the_label_is_ignored() {
        let text = "`buildl test //:app --set crate=airsl`\n`//:gate extra`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_span_broken_across_lines_still_names_its_label() {
        let text = "Run `buildl test //:no\nsuch` now\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 1, "no")]
        );
    }

    #[test]
    fn prose_outside_a_code_span_or_block_is_not_a_command() {
        let text = "You can run //:nosuch in prose.\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_indented_code_block_is_not_code() {
        let text = "Run:\n\n    buildl test //:nosuch\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_double_backtick_span_and_a_longer_fence_are_code() {
        let text = "``//:one``\n\n````\n```\n//:two\n```\n````\n~~~\n//:three\n~~~\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![
                unknown("x.md", 1, "one"),
                unknown("x.md", 5, "two"),
                unknown("x.md", 9, "three"),
            ]
        );
    }

    #[test]
    fn a_fence_that_is_never_closed_runs_to_the_end_of_the_text() {
        let text = "```\nbuildl test //:nosuch\n";
        assert_eq!(unknown_target_problems("x.md", text, &DECLARED).len(), 1);
    }

    #[test]
    fn a_backtick_fence_whose_info_string_has_a_backtick_is_not_a_fence() {
        let text = "``` rust `x`\nbuildl test //:nosuch\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_tilde_fence_may_carry_a_backtick_in_its_info_string() {
        let text = "~~~ rust `x`\nbuildl test //:nosuch\n~~~\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 2, "nosuch")]
        );
    }

    #[test]
    fn an_escaped_backtick_does_not_open_a_span() {
        let text = "an escaped \\` then `//:nosuch`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 1, "nosuch")]
        );
    }

    #[test]
    fn an_escaped_backslash_does_not_escape_the_backtick_after_it() {
        let text = "a path \\\\`//:nosuch`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 1, "nosuch")]
        );
    }

    #[test]
    fn a_backslash_inside_a_span_is_literal() {
        let text = "`//:nosuch \\` then `//:app`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 1, "nosuch")]
        );
    }

    #[test]
    fn a_heading_ends_the_paragraph_before_it_and_is_its_own() {
        let text = "# a ` stray\n`//:nosuch1`\n# `//:nosuch2`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 2, "nosuch1"), unknown("x.md", 3, "nosuch2")]
        );
    }

    #[test]
    fn a_bullet_item_ends_the_paragraph_before_it() {
        let text = "- one ` stray\n- two `//:nosuch`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 2, "nosuch")]
        );
    }

    #[test]
    fn a_numbered_item_ends_the_paragraph_before_it() {
        let text = "1. one ` stray\n2) two `//:nosuch`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 2, "nosuch")]
        );
    }

    #[test]
    fn a_blockquote_ends_the_paragraph_before_it() {
        let text = "text ` stray\n> quoted `//:nosuch`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 2, "nosuch")]
        );
    }

    #[test]
    fn a_span_may_continue_over_a_blockquote_line() {
        let text = "> run `//:no\n> such` now\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 1, "no")]
        );
    }

    #[test]
    fn a_fence_ends_the_paragraph_before_it() {
        let text = "a stray ` here\n~~~\n//:nosuch1\n~~~\nthen `//:nosuch2`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            vec![unknown("x.md", 3, "nosuch1"), unknown("x.md", 5, "nosuch2")]
        );
    }

    #[test]
    fn a_flag_looking_line_or_a_hash_without_a_space_does_not_end_a_paragraph() {
        let text = "a ` stray\n-D warnings and #tag then `//:nosuch`\n";
        assert_eq!(
            unknown_target_problems("x.md", text, &DECLARED),
            Vec::<String>::new()
        );
    }

    #[test]
    fn dropping_lib_from_agents_md_is_reported() {
        let dir = fixture();
        write(dir.path(), "AGENTS.md", &AGENTS.replace("//:lib", "lib"));
        assert_eq!(problems(dir.path()), vec![unnamed("lib")]);
    }

    #[test]
    fn several_missing_targets_are_each_reported_in_declaration_order() {
        let dir = fixture();
        write(dir.path(), "AGENTS.md", "Nothing to run.\n");
        assert_eq!(
            problems(dir.path()),
            vec![unnamed("app"), unnamed("gate"), unnamed("lib")]
        );
    }

    #[test]
    fn a_target_named_only_bare_is_not_named() {
        let dir = fixture();
        write(dir.path(), "AGENTS.md", &AGENTS.replace("//:app", ":app"));
        assert_eq!(problems(dir.path()), vec![unnamed("app")]);
    }

    #[test]
    fn a_target_named_only_in_prose_is_not_named() {
        let dir = fixture();
        write(
            dir.path(),
            "AGENTS.md",
            &AGENTS
                .replace("`//:app`", "//:app")
                .replace("//:app\n", "app\n"),
        );
        assert_eq!(problems(dir.path()), vec![unnamed("app")]);
    }

    #[test]
    fn a_name_inside_a_longer_name_does_not_name_the_shorter_target() {
        let dir = fixture();
        write(
            dir.path(),
            "build.lua",
            "b.test(\"test\", {})\nb.test(\"test-cargo\", {})\n",
        );
        write(dir.path(), "AGENTS.md", "Runs `//:test-cargo`.\n");
        quiet_documents(dir.path());
        assert_eq!(problems(dir.path()), vec![unnamed("test")]);
    }

    #[test]
    fn cargo_make_in_a_span_is_reported() {
        let dir = fixture();
        write(dir.path(), "README.md", "Run `cargo make dod`.\n");
        assert_eq!(
            problems(dir.path()),
            vec![removed("README.md", 1, "cargo make")]
        );
    }

    #[test]
    fn cargo_make_in_plain_prose_is_reported() {
        let dir = fixture();
        write(dir.path(), "README.md", "We once ran cargo make dod.\n");
        assert_eq!(
            problems(dir.path()),
            vec![removed("README.md", 1, "cargo make")]
        );
    }

    #[test]
    fn the_hyphen_spelling_and_the_makefile_name_are_each_reported() {
        let dir = fixture();
        write(
            dir.path(),
            "README.md",
            "The cargo-make runner.\nSee Makefile.toml.\n",
        );
        assert_eq!(
            problems(dir.path()),
            vec![
                removed("README.md", 1, "cargo-make"),
                removed("README.md", 2, "Makefile.toml"),
            ]
        );
    }

    #[test]
    fn two_removed_spellings_on_one_line_are_each_reported() {
        let dir = fixture();
        write(dir.path(), "README.md", "cargo make in Makefile.toml.\n");
        assert_eq!(
            problems(dir.path()),
            vec![
                removed("README.md", 1, "cargo make"),
                removed("README.md", 1, "Makefile.toml"),
            ]
        );
    }

    #[test]
    fn declarations_come_from_every_call_form() {
        let code = "b.test(\"a\", {})\ntest(\"b\", {})\nrust.binary(\"c\", {})\n\
                    x.alias(\"d\", \":a\")\nrust.test(\"e\", {})\nrust.library(\"f\", {})\n";
        assert_eq!(
            declared_targets(code),
            ["a", "b", "c", "d", "e", "f"].map(str::to_owned)
        );
    }

    #[test]
    fn comments_strings_and_long_strings_declare_nothing() {
        let code = "-- b.test(\"commented\")\n\
                    --[[ b.test(\"long-commented\") ]]\n\
                    --[=[ b.test(\"leveled\") ]=]\n\
                    local s = \"b.test(\\\"quoted\\\")\"\n\
                    local t = 'b.test(\\'quoted\\')'\n\
                    local u = [[b.test(\"long\") and --policy]]\n\
                    b.test(\"real\", {})\n";
        assert_eq!(declared_targets(code), ["real"].map(str::to_owned));
    }

    #[test]
    fn other_calls_declare_nothing() {
        let code = "b.option(\"crate\", {})\nbuildl.use(\"rust\")\nrust.package(\"p\")\n\
                    b.sources(\"**/*.rs\")\nlocal x = a .. \"y\"\nf (\"x\")\n";
        assert_eq!(declared_targets(code), Vec::<String>::new());
    }

    #[test]
    fn a_call_without_parentheses_declares_nothing() {
        assert_eq!(declared_targets("test \"sugar\"\n"), Vec::<String>::new());
    }

    #[test]
    fn duplicates_are_reported_once_in_sorted_order() {
        let code = "b.test(\"b\", {})\nb.test(\"a\", {})\nb.test(\"b\", {})\n";
        assert_eq!(declared_targets(code), ["a", "b"].map(str::to_owned));
    }

    #[test]
    fn whitespace_and_comments_may_stand_between_the_call_and_its_name() {
        let code = "b.test --[[gap]] (\n -- more\n \"spaced\"\n)\n";
        assert_eq!(declared_targets(code), ["spaced"].map(str::to_owned));
    }

    #[test]
    fn a_build_file_that_cannot_be_read_is_reported_alone() {
        let dir = fixture();
        fs::remove_file(dir.path().join("build.lua")).unwrap();
        let found = problems(dir.path());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("build.lua: could not be read: "),
            "{found:?}"
        );
    }

    #[test]
    fn a_document_that_cannot_be_read_is_reported() {
        let dir = fixture();
        fs::remove_file(dir.path().join("README.md")).unwrap();
        let found = problems(dir.path());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("README.md: could not be read: "),
            "{found:?}"
        );
    }

    #[test]
    fn a_book_directory_that_cannot_be_listed_is_reported() {
        let dir = fixture();
        fs::remove_dir_all(dir.path().join("book/src")).unwrap();
        let found = problems(dir.path());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("book/src: could not be listed: "),
            "{found:?}"
        );
    }

    #[test]
    fn crlf_line_endings_give_the_regions_lf_gives() {
        let lf = "# Title\n\nRun `//:no\nsuch` now.\n\n- item `a`\n\n```bash\n//:two\n```\n";
        let crlf = lf.replace('\n', "\r\n");
        assert_eq!(code_regions(&crlf), code_regions(lf));
        assert_eq!(code_regions(lf).len(), 3);
    }

    #[test]
    fn the_prose_names_only_targets_build_lua_declares_and_agents_md_names_every_target() {
        assert_eq!(problems(&workspace::root()), Vec::<String>::new());
    }
}
