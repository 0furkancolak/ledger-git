//! What the languages look like. Unknown files are shown without colours.

use std::path::Path;

use super::extension;

pub struct Language {
    extensions: &'static [&'static str],
    pub(super) line_comments: &'static [&'static str],
    pub(super) block_comment: Option<(&'static str, &'static str)>,
    pub(super) quotes: &'static str,
    pub(super) has_lifetimes: bool,
    pub(super) keywords: &'static [&'static str],
}

const C_COMMENT: Option<(&str, &str)> = Some(("/*", "*/"));
const NO_LANGUAGE: Language = Language {
    extensions: &[],
    line_comments: &[],
    block_comment: None,
    quotes: "\"'",
    has_lifetimes: false,
    keywords: &[],
};

/// Files that are recognised by their whole name.
const NAMES: &[(&str, &str)] =
    &[("Makefile", "mk"), ("Dockerfile", "dockerfile"), ("Cargo.lock", "toml"), ("Gemfile", "rb")];

const LANGUAGES: &[Language] = &[
    Language {
        extensions: &["rs"],
        line_comments: &["//"],
        block_comment: C_COMMENT,
        has_lifetimes: true,
        keywords: &[
            "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
            "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
            "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe",
            "use", "where", "while",
        ],
        ..NO_LANGUAGE
    },
    Language {
        extensions: &["js", "jsx", "ts", "tsx", "mjs", "cjs"],
        line_comments: &["//"],
        block_comment: C_COMMENT,
        quotes: "\"'`",
        keywords: &[
            "as",
            "async",
            "await",
            "break",
            "case",
            "catch",
            "class",
            "const",
            "continue",
            "default",
            "delete",
            "do",
            "else",
            "enum",
            "export",
            "extends",
            "false",
            "finally",
            "for",
            "from",
            "function",
            "if",
            "implements",
            "import",
            "in",
            "instanceof",
            "interface",
            "let",
            "new",
            "null",
            "of",
            "return",
            "static",
            "super",
            "switch",
            "this",
            "throw",
            "true",
            "try",
            "type",
            "typeof",
            "undefined",
            "var",
            "void",
            "while",
            "yield",
        ],
        ..NO_LANGUAGE
    },
    Language {
        extensions: &["py", "pyi"],
        line_comments: &["#"],
        keywords: &[
            "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
            "else", "except", "False", "finally", "for", "from", "global", "if", "import", "in", "is",
            "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return", "self", "True", "try",
            "while", "with", "yield",
        ],
        ..NO_LANGUAGE
    },
    Language {
        extensions: &["go"],
        line_comments: &["//"],
        block_comment: C_COMMENT,
        quotes: "\"'`",
        keywords: &[
            "break",
            "case",
            "chan",
            "const",
            "continue",
            "default",
            "defer",
            "else",
            "false",
            "for",
            "func",
            "go",
            "if",
            "import",
            "interface",
            "map",
            "nil",
            "package",
            "range",
            "return",
            "select",
            "struct",
            "switch",
            "true",
            "type",
            "var",
        ],
        ..NO_LANGUAGE
    },
    Language {
        extensions: &[
            "c", "h", "cc", "cpp", "hpp", "cxx", "m", "mm", "java", "cs", "kt", "kts", "swift", "dart",
        ],
        line_comments: &["//"],
        block_comment: C_COMMENT,
        keywords: &[
            "abstract",
            "auto",
            "bool",
            "break",
            "case",
            "catch",
            "char",
            "class",
            "const",
            "continue",
            "default",
            "do",
            "double",
            "else",
            "enum",
            "extends",
            "false",
            "final",
            "float",
            "for",
            "fun",
            "func",
            "guard",
            "if",
            "implements",
            "import",
            "in",
            "int",
            "interface",
            "let",
            "long",
            "namespace",
            "new",
            "nil",
            "null",
            "nullptr",
            "override",
            "package",
            "private",
            "protected",
            "public",
            "return",
            "self",
            "short",
            "signed",
            "sizeof",
            "static",
            "struct",
            "super",
            "switch",
            "template",
            "this",
            "throw",
            "true",
            "try",
            "typedef",
            "typename",
            "union",
            "unsigned",
            "using",
            "val",
            "var",
            "virtual",
            "void",
            "volatile",
            "when",
            "while",
        ],
        ..NO_LANGUAGE
    },
    Language {
        extensions: &["sh", "bash", "zsh", "fish", "mk", "dockerfile"],
        line_comments: &["#"],
        keywords: &[
            "case", "do", "done", "elif", "else", "esac", "exit", "export", "fi", "for", "function", "if",
            "in", "local", "return", "set", "then", "while", "FROM", "RUN", "COPY", "CMD", "ENV", "WORKDIR",
        ],
        ..NO_LANGUAGE
    },
    Language {
        extensions: &["rb"],
        line_comments: &["#"],
        keywords: &[
            "begin", "class", "def", "do", "else", "elsif", "end", "ensure", "false", "if", "module", "nil",
            "require", "rescue", "return", "self", "then", "true", "unless", "until", "when", "while",
            "yield",
        ],
        ..NO_LANGUAGE
    },
    Language {
        extensions: &["toml", "yaml", "yml", "ini", "cfg", "conf"],
        line_comments: &["#", ";"],
        keywords: &["true", "false", "null"],
        ..NO_LANGUAGE
    },
    Language { extensions: &["json"], quotes: "\"", keywords: &["true", "false", "null"], ..NO_LANGUAGE },
    Language { extensions: &["css", "scss", "less"], block_comment: C_COMMENT, ..NO_LANGUAGE },
    Language {
        extensions: &["html", "htm", "xml", "svg", "vue", "plist"],
        block_comment: Some(("<!--", "-->")),
        quotes: "\"",
        ..NO_LANGUAGE
    },
    Language {
        extensions: &["sql"],
        line_comments: &["--"],
        block_comment: C_COMMENT,
        keywords: &[
            "ALTER", "AND", "AS", "BY", "CREATE", "DELETE", "FROM", "GROUP", "INDEX", "INSERT", "INTO",
            "JOIN", "LEFT", "LIMIT", "NOT", "NULL", "ON", "OR", "ORDER", "SELECT", "SET", "TABLE", "UPDATE",
            "VALUES", "WHERE", "and", "as", "create", "from", "insert", "into", "join", "not", "null", "on",
            "or", "select", "table", "update", "where",
        ],
        ..NO_LANGUAGE
    },
    Language {
        extensions: &["lua"],
        line_comments: &["--"],
        keywords: &[
            "and", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil",
            "not", "or", "return", "then", "true", "while",
        ],
        ..NO_LANGUAGE
    },
];

pub fn language_of(path: &Path) -> Option<&'static Language> {
    let name = path.file_name()?.to_string_lossy();
    let known_name = NAMES.iter().find(|(known, _)| *known == name);
    let extension = known_name.map_or_else(|| extension(path), |(_, extension)| (*extension).to_owned());
    LANGUAGES.iter().find(|language| language.extensions.contains(&extension.as_str()))
}
