// HERDR: incremental Tree-sitter syntax highlighting and AST code folding for core languages.
use std::{
    collections::BTreeSet,
    ops::Range,
    sync::LazyLock,
};

use gpui::{Context, HighlightStyle, SharedString, Window};
use gpui_base::input::{
    EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter, Rope,
};
use tree_sitter::{
    InputEdit as TsInputEdit, Language, Node, Parser, Point as TsPoint, Query, QueryCursor,
    StreamingIterator, TextProvider, Tree,
};

struct CompiledLanguage {
    language: Language,
    query: Query,
    /// Pre-mapped semantic token name per query capture index.
    capture_names: Vec<Option<&'static str>>,
}

impl CompiledLanguage {
    fn new(language: Language, query_src: &str) -> Option<Self> {
        let query = Query::new(&language, query_src).ok()?;
        let capture_names = query
            .capture_names()
            .iter()
            .map(|name| map_capture_name(name))
            .collect();
        Some(Self {
            language,
            query,
            capture_names,
        })
    }
}

#[derive(Clone, Copy)]
enum LangId {
    Rust,
    TypeScript,
    Tsx,
    JavaScript,
    Python,
    Json,
    Html,
    Css,
    Bash,
    Go,
    Toml,
    Yaml,
    PowerShell,
    C,
    Cpp,
}

fn resolve_lang(token: &str) -> Option<LangId> {
    match token.trim().to_ascii_lowercase().as_str() {
        "rs" | "rust" => Some(LangId::Rust),
        "ts" | "mts" | "cts" | "typescript" => Some(LangId::TypeScript),
        "tsx" => Some(LangId::Tsx),
        "js" | "mjs" | "cjs" | "jsx" | "javascript" => Some(LangId::JavaScript),
        "py" | "pyi" | "pyw" | "python" => Some(LangId::Python),
        "json" | "jsonc" | "json5" | "jsonl" => Some(LangId::Json),
        "html" | "htm" | "xhtml" | "vue" | "svelte" | "astro" => Some(LangId::Html),
        "css" | "scss" | "less" => Some(LangId::Css),
        "sh" | "bash" | "zsh" | "shell" | "env" => Some(LangId::Bash),
        "go" | "golang" => Some(LangId::Go),
        "toml" => Some(LangId::Toml),
        "yaml" | "yml" => Some(LangId::Yaml),
        "ps1" | "psm1" | "psd1" | "powershell" | "pwsh" => Some(LangId::PowerShell),
        "c" | "h" => Some(LangId::C),
        "cpp" | "cc" | "cxx" | "hpp" | "hxx" | "hh" | "c++" => Some(LangId::Cpp),
        _ => None,
    }
}

fn compiled(id: LangId) -> Option<&'static CompiledLanguage> {
    static RUST: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        CompiledLanguage::new(
            tree_sitter_rust::LANGUAGE.into(),
            tree_sitter_rust::HIGHLIGHTS_QUERY,
        )
    });
    static TYPESCRIPT: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        let query = format!(
            "{}\n{}",
            tree_sitter_javascript::HIGHLIGHT_QUERY,
            tree_sitter_typescript::HIGHLIGHTS_QUERY
        );
        CompiledLanguage::new(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(), &query)
            .or_else(|| {
                CompiledLanguage::new(
                    tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
                    tree_sitter_typescript::HIGHLIGHTS_QUERY,
                )
            })
    });
    static TSX: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        let query = format!(
            "{}\n{}\n{}",
            tree_sitter_javascript::HIGHLIGHT_QUERY,
            tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
            tree_sitter_typescript::HIGHLIGHTS_QUERY
        );
        CompiledLanguage::new(tree_sitter_typescript::LANGUAGE_TSX.into(), &query).or_else(|| {
            CompiledLanguage::new(
                tree_sitter_typescript::LANGUAGE_TSX.into(),
                tree_sitter_typescript::HIGHLIGHTS_QUERY,
            )
        })
    });
    static JAVASCRIPT: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        let query = format!(
            "{}\n{}",
            tree_sitter_javascript::HIGHLIGHT_QUERY,
            tree_sitter_javascript::JSX_HIGHLIGHT_QUERY
        );
        CompiledLanguage::new(tree_sitter_javascript::LANGUAGE.into(), &query).or_else(|| {
            CompiledLanguage::new(
                tree_sitter_javascript::LANGUAGE.into(),
                tree_sitter_javascript::HIGHLIGHT_QUERY,
            )
        })
    });
    static PYTHON: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        CompiledLanguage::new(
            tree_sitter_python::LANGUAGE.into(),
            tree_sitter_python::HIGHLIGHTS_QUERY,
        )
    });
    static JSON: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        let query = format!(
            "{}\n(pair key: (string) @property)\n(true) @boolean\n(false) @boolean\n",
            tree_sitter_json::HIGHLIGHTS_QUERY
        );
        CompiledLanguage::new(tree_sitter_json::LANGUAGE.into(), &query).or_else(|| {
            CompiledLanguage::new(
                tree_sitter_json::LANGUAGE.into(),
                tree_sitter_json::HIGHLIGHTS_QUERY,
            )
        })
    });
    static HTML: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        CompiledLanguage::new(
            tree_sitter_html::LANGUAGE.into(),
            tree_sitter_html::HIGHLIGHTS_QUERY,
        )
    });
    static CSS: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        CompiledLanguage::new(
            tree_sitter_css::LANGUAGE.into(),
            tree_sitter_css::HIGHLIGHTS_QUERY,
        )
    });
    static BASH: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        CompiledLanguage::new(
            tree_sitter_bash::LANGUAGE.into(),
            tree_sitter_bash::HIGHLIGHT_QUERY,
        )
    });
    static GO: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        CompiledLanguage::new(
            tree_sitter_go::LANGUAGE.into(),
            tree_sitter_go::HIGHLIGHTS_QUERY,
        )
    });
    static TOML: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        CompiledLanguage::new(
            tree_sitter_toml_ng::LANGUAGE.into(),
            tree_sitter_toml_ng::HIGHLIGHTS_QUERY,
        )
    });
    static YAML: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        CompiledLanguage::new(
            tree_sitter_yaml::LANGUAGE.into(),
            tree_sitter_yaml::HIGHLIGHTS_QUERY,
        )
    });
const POWERSHELL_HIGHLIGHTS_QUERY: &str = r#"
"param" @keyword
"dynamicparam" @keyword
"begin" @keyword
"process" @keyword
"end" @keyword
"if" @keyword
"elseif" @keyword
"else" @keyword
"switch" @keyword
"foreach" @keyword
"for" @keyword
"while" @keyword
"do" @keyword
"until" @keyword
"function" @keyword
"filter" @keyword
"workflow" @keyword
"break" @keyword
"continue" @keyword
"throw" @keyword
"return" @keyword
"exit" @keyword
"trap" @keyword
"try" @keyword
"catch" @keyword
"finally" @keyword
"data" @keyword
"inlinescript" @keyword
"parallel" @keyword
"sequence" @keyword

"-as" @operator
"-ccontains" @operator
"-ceq" @operator
"-cge" @operator
"-cgt" @operator
"-cle" @operator
"-clike" @operator
"-clt" @operator
"-cmatch" @operator
"-cne" @operator
"-cnotcontains" @operator
"-cnotlike" @operator
"-cnotmatch" @operator
"-contains" @operator
"-creplace" @operator
"-csplit" @operator
"-eq" @operator
"-ge" @operator
"-gt" @operator
"-icontains" @operator
"-ieq" @operator
"-ige" @operator
"-igt" @operator
"-ile" @operator
"-ilike" @operator
"-ilt" @operator
"-imatch" @operator
"-in" @operator
"-ine" @operator
"-inotcontains" @operator
"-inotlike" @operator
"-inotmatch" @operator
"-ireplace" @operator
"-is" @operator
"-isnot" @operator
"-isplit" @operator
"-join" @operator
"-le" @operator
"-like" @operator
"-lt" @operator
"-match" @operator
"-ne" @operator
"-notcontains" @operator
"-notin" @operator
"-notlike" @operator
"-notmatch" @operator
"-replace" @operator
"-shl" @operator
"-shr" @operator
"-split" @operator
"-and" @operator
"-or" @operator
"-xor" @operator
"-band" @operator
"-bor" @operator
"-bxor" @operator
"+" @operator
"-" @operator
"/" @operator
"\\" @operator
"%" @operator
"*" @operator
".." @operator
"-not" @operator

(comment) @comment
(string_literal) @string
(integer_literal) @number
(real_literal) @number
(variable) @variable
(command command_name: (command_name) @function)
(function_statement (function_name) @function)
(invokation_expression (member_name) @function)
(member_access (member_name) @property)
(command_invokation_operator) @operator
(type_spec) @type
"#;

    static POWERSHELL: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        CompiledLanguage::new(
            tree_sitter_powershell::LANGUAGE.into(),
            POWERSHELL_HIGHLIGHTS_QUERY,
        )
    });
    static C: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        CompiledLanguage::new(
            tree_sitter_c::LANGUAGE.into(),
            tree_sitter_c::HIGHLIGHT_QUERY,
        )
    });
    static CPP: LazyLock<Option<CompiledLanguage>> = LazyLock::new(|| {
        let query = format!(
            "{}\n{}",
            tree_sitter_c::HIGHLIGHT_QUERY,
            tree_sitter_cpp::HIGHLIGHT_QUERY
        );
        CompiledLanguage::new(tree_sitter_cpp::LANGUAGE.into(), &query).or_else(|| {
            CompiledLanguage::new(
                tree_sitter_cpp::LANGUAGE.into(),
                tree_sitter_cpp::HIGHLIGHT_QUERY,
            )
        })
    });

    match id {
        LangId::Rust => RUST.as_ref(),
        LangId::TypeScript => TYPESCRIPT.as_ref(),
        LangId::Tsx => TSX.as_ref(),
        LangId::JavaScript => JAVASCRIPT.as_ref(),
        LangId::Python => PYTHON.as_ref(),
        LangId::Json => JSON.as_ref(),
        LangId::Html => HTML.as_ref(),
        LangId::Css => CSS.as_ref(),
        LangId::Bash => BASH.as_ref(),
        LangId::Go => GO.as_ref(),
        LangId::Toml => TOML.as_ref(),
        LangId::Yaml => YAML.as_ref(),
        LangId::PowerShell => POWERSHELL.as_ref(),
        LangId::C => C.as_ref(),
        LangId::Cpp => CPP.as_ref(),
    }
}

fn map_capture_name(name: &str) -> Option<&'static str> {
    if name == "embedded" || name == "none" || name == "spell" || name == "nospell" {
        return None;
    }
    if name == "string.escape" || name == "escape" || name.starts_with("string.escape.") {
        return Some("string.escape");
    }
    if name == "constant.builtin.boolean" || name == "boolean" || name.starts_with("boolean.") {
        return Some("boolean");
    }
    let root = name.split('.').next()?;
    match root {
        "comment" => Some("comment"),
        "string" | "character" => Some("string"),
        "number" | "float" => Some("number"),
        "boolean" => Some("boolean"),
        "constant" => Some("constant"),
        "keyword" | "repeat" | "conditional" | "exception" | "include" | "storageclass" => {
            Some("keyword")
        }
        "operator" => Some("operator"),
        "function" | "method" | "constructor" => Some("function"),
        "type" | "namespace" | "module" => Some("type"),
        "tag" => Some("tag"),
        "attribute" | "label" => Some("attribute"),
        "property" | "field" => Some("property"),
        "variable" | "parameter" => Some("variable"),
        "punctuation" => Some("punctuation"),
        _ => None,
    }
}

fn to_ts_edit(edit: InputEdit) -> TsInputEdit {
    TsInputEdit {
        start_byte: edit.start_byte,
        old_end_byte: edit.old_end_byte,
        new_end_byte: edit.new_end_byte,
        start_position: TsPoint {
            row: edit.start_position.row,
            column: edit.start_position.column,
        },
        old_end_position: TsPoint {
            row: edit.old_end_position.row,
            column: edit.old_end_position.column,
        },
        new_end_position: TsPoint {
            row: edit.new_end_position.row,
            column: edit.new_end_position.column,
        },
    }
}

/// Feeds Rope chunks directly to Tree-sitter without copying the whole document into a String.
struct RopeTextProvider<'a>(&'a Rope);

impl<'a> TextProvider<&'a [u8]> for RopeTextProvider<'a> {
    type I = RopeChunkIter<'a>;

    fn text(&mut self, node: Node) -> Self::I {
        let len = self.0.len();
        let start = node.start_byte().min(len);
        let end = node.end_byte().min(len);
        RopeChunkIter {
            rope: self.0,
            cursor: start,
            end,
        }
    }
}

struct RopeChunkIter<'a> {
    rope: &'a Rope,
    cursor: usize,
    end: usize,
}

impl<'a> Iterator for RopeChunkIter<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        if self.cursor >= self.end {
            return None;
        }
        let (chunk, chunk_start) = self.rope.chunk(self.cursor);
        let local_start = self.cursor - chunk_start;
        let local_end = (self.end - chunk_start).min(chunk.len());
        if local_start >= local_end {
            return None;
        }
        self.cursor += local_end - local_start;
        Some(&chunk.as_bytes()[local_start..local_end])
    }
}

pub(crate) struct TreeSitterHighlighter {
    language: SharedString,
    compiled: &'static CompiledLanguage,
    parser: Parser,
    tree: Option<Tree>,
    rope: Rope,
}

impl TreeSitterHighlighter {
    pub(crate) fn new(language: &str) -> Option<Self> {
        let id = resolve_lang(language)?;
        let compiled = compiled(id)?;
        let mut parser = Parser::new();
        parser.set_language(&compiled.language).ok()?;
        Some(Self {
            language: language.to_owned().into(),
            compiled,
            parser,
            tree: None,
            rope: Rope::new(),
        })
    }

    fn parse_rope(&mut self, text: &Rope) {
        self.rope = text.clone();
        let len = self.rope.len();
        self.tree = self.parser.parse_with_options(
            &mut |byte_offset, _position| {
                if byte_offset >= len {
                    return &[][..];
                }
                let (chunk, chunk_start) = self.rope.chunk(byte_offset);
                &chunk.as_bytes()[byte_offset - chunk_start..]
            },
            self.tree.as_ref(),
            None,
        );
    }

    #[cfg(test)]
    pub(crate) fn parse_str(&mut self, text: &str) {
        let rope = Rope::from_str(text);
        self.parse_rope(&rope);
    }

    #[cfg(test)]
    pub(crate) fn highlight_tokens(&self, range: &Range<usize>) -> Vec<(Range<usize>, &'static str)> {
        self.query_range(range)
    }

    /// Queries captures overlapping `range` and flattens nested captures into sorted,
    /// non-overlapping spans (inner / more specific captures win over outer ones).
    fn query_range(&self, range: &Range<usize>) -> Vec<(Range<usize>, &'static str)> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        if range.is_empty() {
            return Vec::new();
        }
        let mut cursor = QueryCursor::new();
        cursor.set_byte_range(range.clone());
        let mut raw: Vec<(Range<usize>, &'static str, usize)> = Vec::new();
        let mut order = 0usize;
        let mut captures = cursor.captures(
            &self.compiled.query,
            tree.root_node(),
            RopeTextProvider(&self.rope),
        );
        while let Some((m, capture_index)) = captures.next() {
            let capture = m.captures[*capture_index];
            let Some(name) = self
                .compiled
                .capture_names
                .get(capture.index as usize)
                .copied()
                .flatten()
            else {
                continue;
            };
            let start = capture.node.start_byte().max(range.start);
            let end = capture.node.end_byte().min(range.end);
            if start < end {
                raw.push((start..end, name, order));
                order += 1;
            }
        }
        flatten_captures(raw)
    }
}

/// Flattens potentially overlapping/nested captures into ordered, non-overlapping spans.
/// Narrower (more specific) spans win over wider outer spans; for identical spans, later wins.
fn flatten_captures(
    mut spans: Vec<(Range<usize>, &'static str, usize)>,
) -> Vec<(Range<usize>, &'static str)> {
    if spans.is_empty() {
        return Vec::new();
    }
    let mut points: Vec<usize> = Vec::with_capacity(spans.len() * 2);
    for (r, _, _) in &spans {
        points.push(r.start);
        points.push(r.end);
    }
    points.sort_unstable();
    points.dedup();

    // Sort so we can pick the highest-priority span covering each elementary interval:
    // smaller length first, then higher capture order.
    spans.sort_by(|a, b| {
        a.0.len()
            .cmp(&b.0.len())
            .then_with(|| b.2.cmp(&a.2))
    });

    let mut out: Vec<(Range<usize>, &'static str)> = Vec::new();
    for pair in points.windows(2) {
        let seg_start = pair[0];
        let seg_end = pair[1];
        if seg_start >= seg_end {
            continue;
        }
        if let Some((_, name, _)) = spans
            .iter()
            .find(|(r, _, _)| r.start <= seg_start && r.end >= seg_end)
        {
            if let Some(last) = out.last_mut()
                && last.0.end == seg_start
                && last.1 == *name
            {
                last.0.end = seg_end;
            } else {
                out.push((seg_start..seg_end, *name));
            }
        }
    }
    out
}

fn is_foldable_kind(kind: &str) -> bool {
    matches!(
        kind,
        "block"
            | "statement_block"
            | "compound_statement"
            | "field_declaration_list"
            | "declaration_list"
            | "enum_variant_list"
            | "match_block"
            | "object"
            | "object_type"
            | "interface_body"
            | "class_body"
            | "array"
            | "arguments"
            | "parameters"
            | "formal_parameters"
            | "element"
            | "style_element"
            | "script_element"
            | "table"
            | "table_array_element"
            | "block_mapping"
            | "block_sequence"
            | "function_definition"
            | "class_definition"
            | "if_statement"
            | "for_statement"
            | "while_statement"
            | "try_statement"
            | "with_statement"
            | "switch_body"
            | "script_block"
            | "block_comment"
            | "comment"
    ) || kind.ends_with("_block")
        || kind.ends_with("_body")
        || kind.ends_with("_list")
}

fn collect_folds(node: Node, filter: Option<&Range<usize>>, out: &mut BTreeSet<(usize, usize)>) {
    if let Some(r) = filter
        && (node.end_byte() < r.start || node.start_byte() > r.end)
    {
        return;
    }
    let start_row = node.start_position().row;
    let end_row = node.end_position().row;
    if end_row > start_row && node.parent().is_some() && is_foldable_kind(node.kind()) {
        out.insert((start_row, end_row));
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.end_position().row > child.start_position().row {
            collect_folds(child, filter, out);
        }
    }
}

impl InputHighlighter for TreeSitterHighlighter {
    fn language(&self) -> SharedString {
        self.language.clone()
    }

    fn update(
        &mut self,
        edit: Option<InputEdit>,
        text: &Rope,
        _folding: bool,
        _window: &mut Window,
        _cx: &mut Context<EditorState>,
    ) {
        if let (Some(edit), Some(tree)) = (edit, self.tree.as_mut()) {
            tree.edit(&to_ts_edit(edit));
        }
        self.parse_rope(text);
    }

    fn update_batch(
        &mut self,
        edits: &[(InputEdit, Rope)],
        _folding: bool,
        _window: &mut Window,
        _cx: &mut Context<EditorState>,
    ) {
        if let Some(tree) = self.tree.as_mut() {
            for (edit, _) in edits {
                tree.edit(&to_ts_edit(*edit));
            }
        }
        if let Some((_, last_text)) = edits.last() {
            self.parse_rope(last_text);
        }
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let highlights = self.query_range(range);
        crate::syntax::resolve_styles(&highlights, range, resolver)
    }

    fn fold_ranges(&self, _text: &Rope) -> Vec<FoldRange> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let mut set = BTreeSet::new();
        collect_folds(tree.root_node(), None, &mut set);
        set.into_iter()
            .map(|(start, end)| FoldRange::new(start, end))
            .collect()
    }

    fn fold_ranges_for_edit(&self, range: Range<usize>, _text: &Rope) -> Vec<FoldRange> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let mut set = BTreeSet::new();
        collect_folds(tree.root_node(), Some(&range), &mut set);
        set.into_iter()
            .map(|(start, end)| FoldRange::new(start, end))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_typescript_tsx_toml_powershell_and_rust() {
        for (lang, sample, expected_token, expected_name) in [
            (
                "ts",
                "export interface User { name: string; age: number }\nconst u: User = { name: \"a\", age: 1 };\n",
                "interface",
                "keyword",
            ),
            (
                "tsx",
                "export function App() { return <div className=\"hi\">{42}</div>; }\n",
                "div",
                "tag",
            ),
            (
                "toml",
                "[package]\nname = \"herdr\"\nversion = \"0.1.21\"\n",
                "\"herdr\"",
                "string",
            ),
            (
                "ps1",
                "function Get-Greeting { param([string]$Name) Write-Output \"Hello $Name\" }\n",
                "function",
                "keyword",
            ),
            (
                "rs",
                "pub fn add(a: i32, b: i32) -> i32 { a + b }\n",
                "add",
                "function",
            ),
            (
                "json",
                "{\"enabled\": true, \"count\": 3}\n",
                "\"enabled\"",
                "property",
            ),
            (
                "json",
                "{\"enabled\": true, \"count\": 3}\n",
                "true",
                "boolean",
            ),
            (
                "py",
                "def greet(name: str) -> str:\n    return f\"hi {name}\"\n",
                "def",
                "keyword",
            ),
        ] {
            let mut hl = TreeSitterHighlighter::new(lang)
                .unwrap_or_else(|| panic!("expected tree-sitter highlighter for {lang}"));
            hl.parse_str(sample);
            let tokens: Vec<(&str, &str)> = hl
                .highlight_tokens(&(0..sample.len()))
                .into_iter()
                .map(|(r, name)| (&sample[r], name))
                .collect();
            assert!(
                tokens.contains(&(expected_token, expected_name)),
                "lang={lang}: expected ({expected_token:?}, {expected_name:?}) in {tokens:?}"
            );
        }
    }

    #[test]
    fn ast_fold_ranges_ignore_braces_in_strings() {
        let code = "fn demo() {\n    let s = \"{\\nnot a block\\n}\";\n    if true {\n        println!(\"{}\", s);\n    }\n}\n";
        let mut hl = TreeSitterHighlighter::new("rs").unwrap();
        hl.parse_str(code);
        let folds = hl.fold_ranges(&Rope::from_str(code));
        assert!(folds.iter().any(|f| f.start_line == 0 && f.end_line == 5));
        assert!(folds.iter().any(|f| f.start_line == 2 && f.end_line == 4));
        assert!(!folds.iter().any(|f| f.start_line == 1));
    }

    #[test]
    fn incremental_edit_updates_highlights() {
        let mut hl = TreeSitterHighlighter::new("rs").unwrap();
        let before = "let x = 1;\n";
        hl.parse_str(before);
        let edit = InputEdit {
            start_byte: 8,
            old_end_byte: 9,
            new_end_byte: 12,
            start_position: gpui_base::input::Point::new(0, 8),
            old_end_position: gpui_base::input::Point::new(0, 9),
            new_end_position: gpui_base::input::Point::new(0, 12),
        };
        if let Some(tree) = hl.tree.as_mut() {
            tree.edit(&to_ts_edit(edit));
        }
        let after = "let x = \"hi\";\n";
        hl.parse_str(after);
        let tokens: Vec<(&str, &str)> = hl
            .highlight_tokens(&(0..after.len()))
            .into_iter()
            .map(|(r, name)| (&after[r], name))
            .collect();
        assert!(
            tokens.contains(&("\"hi\"", "string")),
            "expected string after incremental edit, got {tokens:?}"
        );
    }
}
