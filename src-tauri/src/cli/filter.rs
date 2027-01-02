//! 纯 Rust 目录遍历 Glob 过滤与 `.gitignore` / `.copypolishignore` 忽略规则引擎。
//!
//! - 零新增第三方 crate，仅复用标准库与现有 `regex` crate；
//! - 所有相对路径统一规范化为 `/` 分隔符，保证 Windows 与 Linux 匹配行为 100% 一致；
//! - ignore 文件读取严格执行 symlink/reparse point 拒绝、256 KiB 体积上限与 UTF-8 校验。

use std::fs;
use std::io::{ErrorKind, Read};
use std::path::Path;

use regex::Regex;

use super::io_batch::reject_symlink_or_reparse;

/// 单条 glob 模式的最大字节数，避免异常输入导致正则编译开销失控。
pub const MAX_GLOB_PATTERN_BYTES: usize = 512;

/// 单个 `.gitignore` / `.copypolishignore` 文件的最大字节数（256 KiB）。
pub const MAX_IGNORE_FILE_BYTES: u64 = 256 * 1024;

/// 逐层读取的忽略文件名（顺序即优先级：同层 `.copypolishignore` 覆盖 `.gitignore`）。
const IGNORE_FILE_NAMES: [&str; 2] = [".gitignore", ".copypolishignore"];

/// 编译后的 glob 匹配器。
#[derive(Debug, Clone)]
pub struct CompiledGlob {
    match_basename_only: bool,
    regex: Regex,
}

impl CompiledGlob {
    /// 编译一条 CLI `--include` / `--exclude` glob 模式。
    pub fn compile(pattern: &str) -> Result<Self, String> {
        let normalized = normalize_glob_pattern(pattern)?;
        let match_basename_only = !normalized.contains('/');
        let regex = glob_to_regex(&normalized)?;
        Ok(Self {
            match_basename_only,
            regex,
        })
    }

    /// 判断规范化后的相对路径（`/` 分隔）是否命中该 glob。
    pub fn is_match(&self, normalized_rel_path: &str) -> bool {
        if self.regex.is_match(normalized_rel_path) {
            return true;
        }
        if self.match_basename_only {
            let basename = normalized_rel_path
                .rsplit('/')
                .next()
                .unwrap_or(normalized_rel_path);
            return self.regex.is_match(basename);
        }
        false
    }
}

/// 校验 CLI glob 参数合法性（供 `Cli::validate` 提前拦截，返回退出码 2）。
pub fn validate_glob(flag: &str, pattern: &str) -> Result<(), String> {
    CompiledGlob::compile(pattern)
        .map(|_| ())
        .map_err(|err| format!("{flag} 模式无效（{pattern}）：{err}"))
}

/// 将路径规范化为以 `/` 分隔的相对路径字符串（去除前导 `./` 与尾部 `/`）。
pub fn normalize_rel_path(rel: &Path) -> String {
    let raw = rel.to_string_lossy().replace('\\', "/");
    let trimmed = raw.trim_start_matches("./").trim_end_matches('/');
    trimmed.to_string()
}

fn normalize_glob_pattern(pattern: &str) -> Result<String, String> {
    let trimmed = pattern.trim();
    if trimmed.is_empty() {
        return Err("模式不能为空".to_string());
    }
    if trimmed.len() > MAX_GLOB_PATTERN_BYTES {
        return Err(format!("模式长度超过 {MAX_GLOB_PATTERN_BYTES} 字节上限"));
    }
    let replaced = trimmed.replace('\\', "/");
    let cleaned = replaced
        .trim_start_matches("./")
        .trim_start_matches('/')
        .trim_end_matches('/');
    if cleaned.is_empty() {
        return Err("模式不能为空".to_string());
    }
    Ok(cleaned.to_string())
}

/// 将 glob 语法转换为全匹配 `regex::Regex`。
/// 支持 `*`（单层）、`**`（跨层，含 `**/` 与 `/**`）、`?`（单字符）与字符类 `[abc]` / `[!a-z]`。
fn glob_to_regex(pattern: &str) -> Result<Regex, String> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut regex_str = String::with_capacity(pattern.len() * 2 + 8);
    regex_str.push('^');

    let mut i = 0usize;
    while i < chars.len() {
        match chars[i] {
            '*' => {
                if i + 1 < chars.len() && chars[i + 1] == '*' {
                    // 消费连续多个 `*`
                    while i + 1 < chars.len() && chars[i + 1] == '*' {
                        i += 1;
                    }
                    if i + 1 < chars.len() && chars[i + 1] == '/' {
                        // `**/` 匹配零层或多层目录
                        regex_str.push_str("(?:.*/)?");
                        i += 2;
                    } else {
                        // 末尾或非 `/` 后的 `**` 匹配任意字符（含 `/`）
                        regex_str.push_str(".*");
                        i += 1;
                    }
                } else {
                    regex_str.push_str("[^/]*");
                    i += 1;
                }
            }
            '?' => {
                regex_str.push_str("[^/]");
                i += 1;
            }
            '[' => {
                let mut j = i + 1;
                if j >= chars.len() {
                    return Err("字符类 '[' 未闭合".to_string());
                }
                let mut class_buf = String::from("[");
                if chars[j] == '!' || chars[j] == '^' {
                    class_buf.push('^');
                    j += 1;
                }
                if j < chars.len() && chars[j] == ']' {
                    class_buf.push_str(r"\]");
                    j += 1;
                }
                let mut closed = false;
                while j < chars.len() {
                    if chars[j] == ']' {
                        closed = true;
                        break;
                    }
                    if chars[j] == '\\' {
                        class_buf.push_str(r"\\");
                    } else {
                        class_buf.push(chars[j]);
                    }
                    j += 1;
                }
                if !closed {
                    return Err("字符类 '[' 未闭合".to_string());
                }
                class_buf.push(']');
                regex_str.push_str(&class_buf);
                i = j + 1;
            }
            ']' => {
                regex_str.push_str(r"\]");
                i += 1;
            }
            c => {
                if matches!(
                    c,
                    '.' | '+' | '(' | ')' | '{' | '}' | '^' | '$' | '|' | '\\'
                ) {
                    regex_str.push('\\');
                }
                regex_str.push(c);
                i += 1;
            }
        }
    }

    regex_str.push('$');
    Regex::new(&regex_str).map_err(|err| format!("编译 glob 正则失败：{err}"))
}

/// 单条 `.gitignore` / `.copypolishignore` 规则。
#[derive(Debug, Clone)]
struct IgnoreRule {
    negated: bool,
    dir_only: bool,
    anchored: bool,
    regex: Regex,
}

impl IgnoreRule {
    fn parse(raw_line: &str) -> Result<Option<Self>, String> {
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return Ok(None);
        }

        let mut body = trimmed;
        let mut negated = false;
        if let Some(rest) = body.strip_prefix('!') {
            negated = true;
            body = rest;
        } else if let Some(rest) = body.strip_prefix(r"\#") {
            body = rest;
        } else if let Some(rest) = body.strip_prefix(r"\!") {
            body = rest;
        }

        let dir_only = body.ends_with('/');
        if dir_only {
            body = body.trim_end_matches('/');
        }

        let leading_slash = body.starts_with('/');
        if leading_slash {
            body = body.trim_start_matches('/');
        }

        if body.is_empty() {
            return Ok(None);
        }
        if body.len() > MAX_GLOB_PATTERN_BYTES {
            return Err(format!("忽略规则超过 {MAX_GLOB_PATTERN_BYTES} 字节上限"));
        }

        let normalized = body.replace('\\', "/");
        let anchored = leading_slash || normalized.contains('/');
        let regex = glob_to_regex(&normalized)?;
        Ok(Some(Self {
            negated,
            dir_only,
            anchored,
            regex,
        }))
    }

    fn matches(&self, rel_to_layer: &str, is_dir: bool) -> bool {
        if self.dir_only && !is_dir {
            return false;
        }
        if self.anchored {
            self.regex.is_match(rel_to_layer)
        } else {
            let basename = rel_to_layer.rsplit('/').next().unwrap_or(rel_to_layer);
            self.regex.is_match(basename)
        }
    }
}

/// 单个目录层级的忽略规则集合（`.gitignore` 在前、`.copypolishignore` 在后）。
#[derive(Debug, Clone)]
pub struct IgnoreLayer {
    /// 相对于遍历根目录的规范化前缀（根目录为空字符串 `""`）。
    rel_prefix: String,
    rules: Vec<IgnoreRule>,
}

impl IgnoreLayer {
    /// 从指定目录加载 `.gitignore` 与 `.copypolishignore`。
    /// 若 ignore 文件为符号链接/重解析点、超过 256 KiB 或非 UTF-8，直接返回错误。
    pub fn load_for_dir(dir: &Path, rel_prefix: String) -> Result<Option<Self>, String> {
        let mut rules = Vec::new();
        for file_name in IGNORE_FILE_NAMES {
            let path = dir.join(file_name);
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(err) if err.kind() == ErrorKind::NotFound => continue,
                Err(err) => {
                    return Err(format!("检查忽略文件 {} 失败：{err}", path.display()));
                }
            };
            reject_symlink_or_reparse(&path, "忽略文件")?;
            if !meta.is_file() {
                return Err(format!("忽略文件路径不是普通文件：{}", path.display()));
            }
            if meta.len() > MAX_IGNORE_FILE_BYTES {
                return Err(format!(
                    "忽略文件 {} 超过 {} KiB 上限",
                    path.display(),
                    MAX_IGNORE_FILE_BYTES / 1024
                ));
            }
            let file = fs::File::open(&path)
                .map_err(|err| format!("打开忽略文件 {} 失败：{err}", path.display()))?;
            let mut bytes = Vec::with_capacity(meta.len().min(MAX_IGNORE_FILE_BYTES) as usize);
            file.take(MAX_IGNORE_FILE_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|err| format!("读取忽略文件 {} 失败：{err}", path.display()))?;
            if bytes.len() as u64 > MAX_IGNORE_FILE_BYTES {
                return Err(format!(
                    "忽略文件 {} 超过 {} KiB 上限",
                    path.display(),
                    MAX_IGNORE_FILE_BYTES / 1024
                ));
            }
            let text = String::from_utf8(bytes)
                .map_err(|_| format!("忽略文件 {} 不是有效的 UTF-8 文本", path.display()))?;
            for (line_no, line) in text.lines().enumerate() {
                if let Some(rule) = IgnoreRule::parse(line).map_err(|err| {
                    format!(
                        "解析忽略文件 {} 第 {} 行失败：{err}",
                        path.display(),
                        line_no + 1
                    )
                })? {
                    rules.push(rule);
                }
            }
        }
        if rules.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Self { rel_prefix, rules }))
        }
    }

    fn rel_to_self<'a>(&self, full_rel_path: &'a str) -> Option<&'a str> {
        if self.rel_prefix.is_empty() {
            Some(full_rel_path)
        } else {
            full_rel_path
                .strip_prefix(&self.rel_prefix)
                .and_then(|rest| rest.strip_prefix('/'))
        }
    }
}

/// 目录遍历过滤器：统一管理 `--include`、`--exclude` 与 `--no-ignore`。
#[derive(Debug, Clone)]
pub struct DirFilter {
    includes: Vec<CompiledGlob>,
    excludes: Vec<CompiledGlob>,
    pub use_ignore_files: bool,
}

impl DirFilter {
    pub fn new(includes: &[String], excludes: &[String], no_ignore: bool) -> Result<Self, String> {
        let mut compiled_includes = Vec::with_capacity(includes.len());
        for pattern in includes {
            compiled_includes.push(
                CompiledGlob::compile(pattern)
                    .map_err(|err| format!("--include 模式无效（{pattern}）：{err}"))?,
            );
        }
        let mut compiled_excludes = Vec::with_capacity(excludes.len());
        for pattern in excludes {
            compiled_excludes.push(
                CompiledGlob::compile(pattern)
                    .map_err(|err| format!("--exclude 模式无效（{pattern}）：{err}"))?,
            );
        }
        Ok(Self {
            includes: compiled_includes,
            excludes: compiled_excludes,
            use_ignore_files: !no_ignore,
        })
    }

    /// 判断目录或文件是否被 ignore 层栈或 `--exclude` 排除。
    pub fn is_excluded(
        &self,
        normalized_rel_path: &str,
        is_dir: bool,
        ignore_layers: &[IgnoreLayer],
    ) -> bool {
        if self.use_ignore_files && is_ignored_by_layers(normalized_rel_path, is_dir, ignore_layers)
        {
            return true;
        }
        if self
            .excludes
            .iter()
            .any(|glob| glob.is_match(normalized_rel_path))
        {
            return true;
        }
        // 对于目录，`dir/**` 等模式在目录层即可直接剪枝
        if is_dir {
            let as_dir = format!("{normalized_rel_path}/");
            if self.excludes.iter().any(|glob| glob.is_match(&as_dir)) {
                return true;
            }
        }
        false
    }

    /// 判断文件是否满足 `--include` 条件（未指定 `--include` 时一律返回 `true`）。
    pub fn matches_include(&self, normalized_rel_path: &str) -> bool {
        if self.includes.is_empty() {
            return true;
        }
        self.includes
            .iter()
            .any(|glob| glob.is_match(normalized_rel_path))
    }
}

fn is_ignored_by_layers(rel_path: &str, is_dir: bool, layers: &[IgnoreLayer]) -> bool {
    let mut ignored = false;
    for layer in layers {
        let Some(local_rel) = layer.rel_to_self(rel_path) else {
            continue;
        };
        for rule in &layer.rules {
            if rule.matches(local_rel, is_dir) {
                ignored = !rule.negated;
            }
        }
    }
    ignored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_matches_single_double_star_question_and_char_class() {
        let g1 = CompiledGlob::compile("*.generated.md").unwrap();
        assert!(g1.is_match("api.generated.md"));
        assert!(g1.is_match("docs/sub/api.generated.md"));
        assert!(!g1.is_match("docs/api.md"));

        let g2 = CompiledGlob::compile("archive/**").unwrap();
        assert!(g2.is_match("archive/old.md"));
        assert!(g2.is_match("archive/2025/q1/old.md"));
        assert!(!g2.is_match("docs/archive/old.md"));

        let g3 = CompiledGlob::compile("docs/**/ch[0-9]?.md").unwrap();
        assert!(g3.is_match("docs/ch01.md"));
        assert!(g3.is_match("docs/a/b/ch9a.md"));
        assert!(!g3.is_match("docs/ch100.md"));

        let g4 = CompiledGlob::compile("notes/[!0-9]*.md").unwrap();
        assert!(g4.is_match("notes/intro.md"));
        assert!(!g4.is_match("notes/1intro.md"));
    }

    #[test]
    fn glob_normalizes_windows_backslashes_and_rejects_invalid_patterns() {
        let g = CompiledGlob::compile(r"docs\drafts\*.md").unwrap();
        assert!(g.is_match("docs/drafts/a.md"));
        assert!(!g.is_match("docs/final/a.md"));

        assert!(CompiledGlob::compile("").is_err());
        assert!(CompiledGlob::compile("   ").is_err());
        assert!(CompiledGlob::compile("docs/[unclosed.md").is_err());
        assert!(CompiledGlob::compile(&"a".repeat(MAX_GLOB_PATTERN_BYTES + 1)).is_err());
    }

    #[test]
    fn ignore_layers_support_negation_dir_only_and_copypolishignore_override() {
        let layer = IgnoreLayer {
            rel_prefix: String::new(),
            rules: vec![
                IgnoreRule::parse("*.md").unwrap().unwrap(),
                IgnoreRule::parse("!keep.md").unwrap().unwrap(),
                IgnoreRule::parse("build/").unwrap().unwrap(),
            ],
        };
        let layers = std::slice::from_ref(&layer);
        assert!(is_ignored_by_layers("a.md", false, layers));
        assert!(!is_ignored_by_layers("keep.md", false, layers));
        assert!(is_ignored_by_layers("build", true, layers));
        assert!(!is_ignored_by_layers("build", false, layers));
    }
}
