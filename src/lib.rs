use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command<'a> {
    Analyze { path: &'a Path },
    Compare { path: &'a Path, golden: &'a Path },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileMetrics {
    pub path: PathBuf,
    pub language: Language,
    pub total_lines: usize,
    pub blank_lines: usize,
    pub code_lines: usize,
    pub function_count: usize,
    pub variable_count: usize,
    pub unique_names: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodebaseMetrics {
    pub root: PathBuf,
    pub file_count: usize,
    pub total_lines: usize,
    pub blank_lines: usize,
    pub code_lines: usize,
    pub function_count: usize,
    pub variable_count: usize,
    pub unique_names: usize,
    pub files: Vec<FileMetrics>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    Rust,
    Python,
    JavaScript,
    TypeScript,
    #[default]
    Unknown,
}

impl Language {
    fn from_path(path: &Path) -> Self {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("rs") => Self::Rust,
            Some("py") => Self::Python,
            Some("js" | "jsx" | "mjs" | "cjs") => Self::JavaScript,
            Some("ts" | "tsx") => Self::TypeScript,
            _ => Self::Unknown,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Python => "python",
            Self::JavaScript => "javascript",
            Self::TypeScript => "typescript",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComparisonReport {
    pub current: CodebaseMetrics,
    pub golden: CodebaseMetrics,
    pub deltas: BTreeMap<&'static str, f64>,
    pub guidance: Vec<String>,
}

pub fn parse_command<'a>(args: &'a [String]) -> Result<Command<'a>, String> {
    match args {
        [_bin] => Ok(Command::Analyze {
            path: Path::new("."),
        }),
        [_bin, path] => Ok(Command::Analyze {
            path: Path::new(path),
        }),
        [_bin, command, path] if command == "analyze" => Ok(Command::Analyze {
            path: Path::new(path),
        }),
        [_bin, command, path, golden] if command == "compare" => Ok(Command::Compare {
            path: Path::new(path),
            golden: Path::new(golden),
        }),
        _ => Err(usage()),
    }
}

pub fn usage() -> String {
    "Usage:\n  openhaar [PATH]\n  openhaar analyze PATH\n  openhaar compare PATH GOLDEN_PATH"
        .to_string()
}

pub fn analyze_path(path: &Path) -> io::Result<CodebaseMetrics> {
    let root = fs::canonicalize(path)?;
    let mut files = Vec::new();
    collect_files(&root, &root, &mut files)?;

    let mut aggregate = CodebaseMetrics {
        root,
        file_count: files.len(),
        files,
        ..CodebaseMetrics::default()
    };

    for file in &aggregate.files {
        aggregate.total_lines += file.total_lines;
        aggregate.blank_lines += file.blank_lines;
        aggregate.code_lines += file.code_lines;
        aggregate.function_count += file.function_count;
        aggregate.variable_count += file.variable_count;
        aggregate.unique_names += file.unique_names;
    }

    aggregate
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    Ok(aggregate)
}

pub fn compare_paths(path: &Path, golden: &Path) -> io::Result<ComparisonReport> {
    let current = analyze_path(path)?;
    let golden = analyze_path(golden)?;

    let current_files = current.file_count.max(1) as f64;
    let golden_files = golden.file_count.max(1) as f64;

    let mut deltas = BTreeMap::new();
    deltas.insert(
        "lines_per_file",
        (current.total_lines as f64 / current_files) - (golden.total_lines as f64 / golden_files),
    );
    deltas.insert(
        "functions_per_file",
        (current.function_count as f64 / current_files)
            - (golden.function_count as f64 / golden_files),
    );
    deltas.insert(
        "variables_per_file",
        (current.variable_count as f64 / current_files)
            - (golden.variable_count as f64 / golden_files),
    );
    deltas.insert(
        "unique_names_per_file",
        (current.unique_names as f64 / current_files) - (golden.unique_names as f64 / golden_files),
    );

    let guidance = deltas
        .iter()
        .filter_map(|(metric, delta)| guidance_for_delta(metric, *delta))
        .collect();

    Ok(ComparisonReport {
        current,
        golden,
        deltas,
        guidance,
    })
}

pub fn render_analysis(metrics: &CodebaseMetrics) -> String {
    let mut output = String::new();
    output.push_str(&format!(
        "OpenHaar analysis for {}\n",
        metrics.root.display()
    ));
    output.push_str(&format!("files: {}\n", metrics.file_count));
    output.push_str(&format!("total_lines: {}\n", metrics.total_lines));
    output.push_str(&format!("blank_lines: {}\n", metrics.blank_lines));
    output.push_str(&format!("code_lines: {}\n", metrics.code_lines));
    output.push_str(&format!("functions: {}\n", metrics.function_count));
    output.push_str(&format!("variables: {}\n", metrics.variable_count));
    output.push_str(&format!("unique_names: {}\n", metrics.unique_names));
    output.push('\n');
    output.push_str("Per-file metrics\n");

    for file in &metrics.files {
        output.push_str(&format!(
            "{} [{}] lines={} code={} functions={} variables={} unique_names={}\n",
            file.path.display(),
            file.language.label(),
            file.total_lines,
            file.code_lines,
            file.function_count,
            file.variable_count,
            file.unique_names
        ));
    }

    output
}

pub fn render_comparison(report: &ComparisonReport) -> String {
    let mut output = String::new();
    output.push_str(&format!(
        "Comparing {}\nagainst {}\n\n",
        report.current.root.display(),
        report.golden.root.display()
    ));
    output.push_str("Delta vector (current - golden)\n");
    for (metric, delta) in &report.deltas {
        output.push_str(&format!("{metric}: {delta:.2}\n"));
    }

    output.push('\n');
    output.push_str("Guidance\n");
    if report.guidance.is_empty() {
        output.push_str(
            "current codebase is close to the golden sample for the tracked MVP metrics\n",
        );
    } else {
        for line in &report.guidance {
            output.push_str(&format!("- {line}\n"));
        }
    }

    output
}

fn collect_files(root: &Path, current: &Path, files: &mut Vec<FileMetrics>) -> io::Result<()> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;

        if file_type.is_dir() {
            if should_skip_dir(&path) {
                continue;
            }
            collect_files(root, &path, files)?;
            continue;
        }

        if !file_type.is_file() || should_skip_file(&path) {
            continue;
        }

        if let Ok(metrics) = analyze_file(root, &path) {
            files.push(metrics);
        }
    }

    Ok(())
}

fn analyze_file(root: &Path, path: &Path) -> io::Result<FileMetrics> {
    let source = fs::read_to_string(path)?;
    let language = Language::from_path(path);
    let mut unique_names = BTreeSet::new();
    let mut total_lines = 0;
    let mut blank_lines = 0;
    let mut code_lines = 0;
    let mut function_count = 0;
    let mut variable_count = 0;

    for line in source.lines() {
        total_lines += 1;
        let trimmed = line.trim();

        if trimmed.is_empty() {
            blank_lines += 1;
            continue;
        }

        code_lines += 1;
        function_count += count_functions(language, trimmed);
        variable_count += count_variables(language, trimmed);

        for name in extract_identifiers(trimmed) {
            if !is_keyword(language, name) {
                unique_names.insert(name.to_string());
            }
        }
    }

    let relative = path.strip_prefix(root).unwrap_or(path).to_path_buf();

    Ok(FileMetrics {
        path: relative,
        language,
        total_lines,
        blank_lines,
        code_lines,
        function_count,
        variable_count,
        unique_names: unique_names.len(),
    })
}

fn should_skip_dir(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some(".git" | "target" | "node_modules" | ".venv" | "__pycache__")
    )
}

fn should_skip_file(path: &Path) -> bool {
    let extension = path.extension().and_then(|ext| ext.to_str());

    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some("Cargo.lock")
    ) || !matches!(
        extension,
        Some(
            "rs" | "py"
                | "js"
                | "jsx"
                | "mjs"
                | "cjs"
                | "ts"
                | "tsx"
                | "java"
                | "c"
                | "h"
                | "cc"
                | "cpp"
                | "hpp"
                | "go"
                | "lua"
                | "rb"
                | "php"
                | "cs"
                | "swift"
                | "kt"
                | "scala"
        )
    )
}

fn count_functions(language: Language, line: &str) -> usize {
    match language {
        Language::Rust => {
            if line.contains("fn ") {
                1
            } else {
                0
            }
        }
        Language::Python => {
            if line.starts_with("def ") || line.starts_with("async def ") {
                1
            } else {
                0
            }
        }
        Language::JavaScript | Language::TypeScript => {
            let has_function_keyword = line.contains("function ");
            let has_arrow_assignment = line.contains("=>")
                && (line.contains("const ") || line.contains("let ") || line.contains("var "));
            usize::from(has_function_keyword || has_arrow_assignment)
        }
        Language::Unknown => 0,
    }
}

fn count_variables(language: Language, line: &str) -> usize {
    match language {
        Language::Rust => usize::from(
            line.starts_with("let ")
                || line.starts_with("let mut ")
                || line.starts_with("const ")
                || line.starts_with("static "),
        ),
        Language::Python => {
            let has_assignment = line.contains('=')
                && !line.contains("==")
                && !line.starts_with("def ")
                && !line.starts_with("class ")
                && !line.starts_with("import ")
                && !line.starts_with("from ");
            usize::from(has_assignment)
        }
        Language::JavaScript | Language::TypeScript => usize::from(
            line.starts_with("const ") || line.starts_with("let ") || line.starts_with("var "),
        ),
        Language::Unknown => 0,
    }
}

fn extract_identifiers(line: &str) -> Vec<&str> {
    let mut identifiers = Vec::new();
    let mut start = None;

    for (index, ch) in line.char_indices() {
        let valid = ch == '_' || ch.is_ascii_alphanumeric();
        match (start, valid) {
            (None, true) if ch == '_' || ch.is_ascii_alphabetic() => start = Some(index),
            (Some(begin), false) => {
                identifiers.push(&line[begin..index]);
                start = None;
            }
            _ => {}
        }
    }

    if let Some(begin) = start {
        identifiers.push(&line[begin..]);
    }

    identifiers
}

fn is_keyword(language: Language, identifier: &str) -> bool {
    let common = [
        "if", "else", "for", "while", "loop", "return", "true", "false", "match", "in", "as",
    ];
    if common.contains(&identifier) {
        return true;
    }

    let language_keywords: &[&str] = match language {
        Language::Rust => &[
            "fn", "let", "mut", "pub", "impl", "struct", "enum", "trait", "use", "mod", "crate",
            "const", "static", "where", "self", "Self",
        ],
        Language::Python => &[
            "def", "class", "import", "from", "async", "await", "None", "and", "or", "not",
        ],
        Language::JavaScript | Language::TypeScript => &[
            "function",
            "const",
            "let",
            "var",
            "class",
            "import",
            "export",
            "from",
            "new",
            "extends",
            "interface",
            "type",
        ],
        Language::Unknown => &[],
    };

    language_keywords.contains(&identifier)
}

fn guidance_for_delta(metric: &'static str, delta: f64) -> Option<String> {
    if delta.abs() < 0.25 {
        return None;
    }

    let trend = if delta > 0.0 { "higher" } else { "lower" };
    let recommendation = match metric {
        "lines_per_file" => {
            format!(
                "lines per file are {trend} than the golden sample; split large files or consolidate tiny ones"
            )
        }
        "functions_per_file" => {
            format!(
                "functions per file are {trend}; adjust module boundaries and extraction style toward the golden sample"
            )
        }
        "variables_per_file" => {
            format!(
                "variables per file are {trend}; review local state density and intermediate bindings"
            )
        }
        "unique_names_per_file" => {
            format!(
                "unique names per file are {trend}; naming churn may differ from the golden sample"
            )
        }
        _ => return None,
    };

    Some(recommendation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands() {
        let args = vec![
            "openhaar".to_string(),
            "compare".to_string(),
            ".".to_string(),
            "../gold".to_string(),
        ];
        let command = parse_command(&args).expect("compare command");
        assert!(matches!(command, Command::Compare { .. }));
    }

    #[test]
    fn extracts_identifiers_from_code() {
        let identifiers = extract_identifiers("const answer_value = make_answer(foo_bar);");
        assert_eq!(
            identifiers,
            vec!["const", "answer_value", "make_answer", "foo_bar"]
        );
    }

    #[test]
    fn counts_rust_functions_and_variables() {
        assert_eq!(count_functions(Language::Rust, "pub async fn run() {"), 1);
        assert_eq!(count_variables(Language::Rust, "let mut counter = 1;"), 1);
    }

    #[test]
    fn builds_guidance_for_material_deltas() {
        let guidance = guidance_for_delta("lines_per_file", 1.0).expect("guidance");
        assert!(guidance.contains("higher"));
    }
}
