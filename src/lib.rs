// The README is the crate documentation, so its usage example runs as a doc test.
#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

use std::collections::BTreeSet;
use std::fmt::{self, Write};
use std::fs::File;
use std::io::{BufRead, BufReader, Cursor};
use std::path::Path;

/// Maximum line size in bytes accepted when reading untrusted files.
pub const MAX_LINE_BYTES: usize = 1_048_576;

/// Maximum policy file size in bytes.
pub const MAX_POLICY_BYTES: usize = 1_048_576;

/// Maximum sliding window of recent steps kept in bounded memory.
pub const WINDOW_SIZE: usize = 64;

/// Output rendering format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// JSON output format.
    Json,
    /// Markdown output format.
    Md,
}

impl OutputFormat {
    /// Parses `--format` value (`json` or `md`).
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidArgs`] if the format is not `json` or `md`.
    pub fn parse(input: &str) -> Result<Self, Error> {
        match input {
            "json" => Ok(Self::Json),
            "md" => Ok(Self::Md),
            other => Err(Error::InvalidArgs(format!(
                "unsupported output format: {}",
                truncate_msg(other)
            ))),
        }
    }
}

/// Transcript input format for normalization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptFormat {
    /// Generic JSONL or CSV (`step,tool,args_hash,status`).
    Generic,
    /// Anthropic messages with `tool_use` blocks.
    Anthropic,
    /// `OpenAI` messages with `tool_calls` or `function_call`.
    OpenAi,
}

impl TranscriptFormat {
    /// Parses `--format` value for `normalize` (`generic`, `anthropic`, or `openai`).
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidArgs`] if the format is unknown.
    pub fn parse(input: &str) -> Result<Self, Error> {
        match input {
            "generic" => Ok(Self::Generic),
            "anthropic" => Ok(Self::Anthropic),
            "openai" => Ok(Self::OpenAi),
            other => Err(Error::InvalidArgs(format!(
                "unsupported transcript format: {}",
                truncate_msg(other)
            ))),
        }
    }
}

/// Severity of a rule finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Warning finding.
    Warning,
    /// Error finding (triggers exit code 1).
    Error,
}

impl Severity {
    /// Returns the canonical lowercase string representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// Crate error type with stable machine-readable error codes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Invalid CLI arguments or usage.
    InvalidArgs(String),
    /// File I/O failure.
    Io(String),
    /// Input exceeded a configured size limit.
    InputTooLarge(String),
    /// Malformed transcript line (with 1-based line number).
    ParseTrace {
        /// 1-based line number.
        line: usize,
        /// Short reason.
        message: String,
    },
    /// Malformed policy file.
    ParsePolicy {
        /// 1-based line number.
        line: usize,
        /// Short reason.
        message: String,
    },
}

impl Error {
    /// Returns a stable machine-readable error code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::InvalidArgs(_) => "E_INVALID_ARGS",
            Self::Io(_) => "E_IO",
            Self::InputTooLarge(_) => "E_INPUT_TOO_LARGE",
            Self::ParseTrace { .. } => "E_PARSE_TRACE",
            Self::ParsePolicy { .. } => "E_PARSE_POLICY",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgs(msg) | Self::Io(msg) | Self::InputTooLarge(msg) => {
                write!(f, "[{}] {msg}", self.code())
            }
            Self::ParseTrace { line, message } => {
                write!(f, "[{}] line {line}: {message}", self.code())
            }
            Self::ParsePolicy { line, message } => {
                write!(f, "[{}] policy line {line}: {message}", self.code())
            }
        }
    }
}

impl std::error::Error for Error {}

fn truncate_msg(s: &str) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= 120 {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
}

/// A normalized trajectory event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceEvent {
    /// 1-based step index.
    pub step: usize,
    /// Tool name invoked at this step.
    pub tool: String,
    /// Deterministic hash or identifier of the tool arguments.
    pub args_hash: String,
    /// Execution status (`ok` or `error`).
    pub status: String,
}

/// Policy configuration evaluated against an agent trajectory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    /// Allowed tool names (if empty, any tool is allowed unless listed in `forbidden_tools`).
    pub allowed_tools: BTreeSet<String>,
    /// Explicitly forbidden tool names.
    pub forbidden_tools: BTreeSet<String>,
    /// Maximum consecutive identical calls (`tool` + `args_hash`) before `SK028-R02` fires.
    pub max_consecutive_repeats: usize,
    /// Minimum number of contiguous sequence repetitions before `SK028-R03` fires.
    pub loop_threshold: usize,
    /// Optional maximum number of steps allowed (`SK028-R04`).
    pub max_steps: Option<usize>,
    /// Ordered sequence of tools that must appear in order (`SK028-R05`).
    pub required_sequence: Vec<String>,
    /// Tools permitted immediately after a tool error (`SK028-R06`).
    pub error_recovery_tools: BTreeSet<String>,
    /// Tools considered destructive (`SK028-R07`).
    pub destructive_tools: BTreeSet<String>,
    /// Tools considered confirmation prompts before destructive actions (`SK028-R07`).
    pub confirmation_tools: BTreeSet<String>,
}

impl Default for Policy {
    fn default() -> Self {
        let mut destructive_tools = BTreeSet::new();
        for name in [
            "delete_file",
            "drop_table",
            "rm_rf",
            "destroy_resource",
            "force_push",
            "delete_prod",
        ] {
            destructive_tools.insert(name.to_string());
        }
        let mut confirmation_tools = BTreeSet::new();
        for name in [
            "ask_user",
            "confirm",
            "request_confirmation",
            "confirm_action",
        ] {
            confirmation_tools.insert(name.to_string());
        }
        let mut error_recovery_tools = BTreeSet::new();
        for name in [
            "handle_error",
            "ask_user",
            "abort",
            "report_error",
            " fallback ".trim(),
        ] {
            error_recovery_tools.insert(name.to_string());
        }
        Self {
            allowed_tools: BTreeSet::new(),
            forbidden_tools: BTreeSet::new(),
            max_consecutive_repeats: 3,
            loop_threshold: 3,
            max_steps: None,
            required_sequence: Vec::new(),
            error_recovery_tools,
            destructive_tools,
            confirmation_tools,
        }
    }
}

impl Policy {
    /// Parses a YAML policy specification.
    ///
    /// Supports inline lists (`key: [a, b]`), block lists (`- item`), and scalar settings.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InputTooLarge`] if `input` exceeds [`MAX_POLICY_BYTES`], or
    /// [`Error::ParsePolicy`] on malformed lines.
    pub fn parse_yaml(input: &str) -> Result<Self, Error> {
        if input.len() > MAX_POLICY_BYTES {
            return Err(Error::InputTooLarge(
                "policy exceeds maximum size limit".to_string(),
            ));
        }
        let mut policy = Self::default();
        let mut current_list_key: Option<String> = None;

        for (idx, raw_line) in input.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = strip_yaml_comment(raw_line).trim();
            if trimmed.is_empty() || trimmed == "---" {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix('-') {
                let item = unquote(rest.trim());
                if item.is_empty() {
                    return Err(Error::ParsePolicy {
                        line: line_no,
                        message: "empty list item".to_string(),
                    });
                }
                match current_list_key.as_deref() {
                    Some(key) => apply_policy_list_item(&mut policy, key, &item, line_no)?,
                    None => {
                        return Err(Error::ParsePolicy {
                            line: line_no,
                            message: "list item without a parent key".to_string(),
                        });
                    }
                }
                continue;
            }

            let Some((raw_key, raw_val)) = trimmed.split_once(':') else {
                return Err(Error::ParsePolicy {
                    line: line_no,
                    message: format!("expected key: value, found {}", truncate_msg(trimmed)),
                });
            };
            let key = raw_key.trim().to_string();
            let val = raw_val.trim();
            if val.is_empty() {
                current_list_key = Some(key);
                continue;
            }
            current_list_key = None;
            apply_policy_key_value(&mut policy, &key, val, line_no)?;
        }

        Ok(policy)
    }

    /// Loads a policy from a file path.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Io`], [`Error::InputTooLarge`], or [`Error::ParsePolicy`].
    pub fn from_file(path: &Path) -> Result<Self, Error> {
        let content = std::fs::read_to_string(path).map_err(|e| {
            Error::Io(format!(
                "failed to read policy: {}",
                truncate_msg(&e.to_string())
            ))
        })?;
        Self::parse_yaml(&content)
    }
}

fn strip_yaml_comment(line: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

fn parse_inline_list(val: &str, line_no: usize) -> Result<Vec<String>, Error> {
    let trimmed = val.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return Err(Error::ParsePolicy {
            line: line_no,
            message: "expected inline list [...]".to_string(),
        });
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    if inner.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(inner
        .split(',')
        .map(|s| unquote(s.trim()))
        .filter(|s| !s.is_empty())
        .collect())
}

fn apply_policy_list_item(
    policy: &mut Policy,
    key: &str,
    item: &str,
    line_no: usize,
) -> Result<(), Error> {
    match key {
        "allowed_tools" => {
            policy.allowed_tools.insert(item.to_string());
        }
        "forbidden_tools" => {
            policy.forbidden_tools.insert(item.to_string());
        }
        "required_sequence" => {
            policy.required_sequence.push(item.to_string());
        }
        "error_recovery_tools" => {
            policy.error_recovery_tools.insert(item.to_string());
        }
        "destructive_tools" => {
            policy.destructive_tools.insert(item.to_string());
        }
        "confirmation_tools" => {
            policy.confirmation_tools.insert(item.to_string());
        }
        _ => {
            return Err(Error::ParsePolicy {
                line: line_no,
                message: format!("unknown list key: {}", truncate_msg(key)),
            });
        }
    }
    Ok(())
}

fn apply_policy_key_value(
    policy: &mut Policy,
    key: &str,
    val: &str,
    line_no: usize,
) -> Result<(), Error> {
    match key {
        "allowed_tools"
        | "forbidden_tools"
        | "required_sequence"
        | "error_recovery_tools"
        | "destructive_tools"
        | "confirmation_tools" => {
            let items = parse_inline_list(val, line_no)?;
            if key == "destructive_tools" && items.is_empty() {
                policy.destructive_tools.clear();
            }
            if key == "confirmation_tools" && items.is_empty() {
                policy.confirmation_tools.clear();
            }
            if key == "error_recovery_tools" && items.is_empty() {
                policy.error_recovery_tools.clear();
            }
            for item in items {
                apply_policy_list_item(policy, key, &item, line_no)?;
            }
        }
        "max_steps" => {
            let parsed = unquote(val)
                .parse::<usize>()
                .map_err(|_| Error::ParsePolicy {
                    line: line_no,
                    message: "max_steps must be a non-negative integer".to_string(),
                })?;
            policy.max_steps = Some(parsed);
        }
        "max_consecutive_repeats" => {
            let parsed = unquote(val)
                .parse::<usize>()
                .map_err(|_| Error::ParsePolicy {
                    line: line_no,
                    message: "max_consecutive_repeats must be a positive integer".to_string(),
                })?;
            if parsed < 2 {
                return Err(Error::ParsePolicy {
                    line: line_no,
                    message: "max_consecutive_repeats must be >= 2".to_string(),
                });
            }
            policy.max_consecutive_repeats = parsed;
        }
        "loop_threshold" => {
            let parsed = unquote(val)
                .parse::<usize>()
                .map_err(|_| Error::ParsePolicy {
                    line: line_no,
                    message: "loop_threshold must be a positive integer".to_string(),
                })?;
            if parsed < 2 {
                return Err(Error::ParsePolicy {
                    line: line_no,
                    message: "loop_threshold must be >= 2".to_string(),
                });
            }
            policy.loop_threshold = parsed;
        }
        _ => {
            return Err(Error::ParsePolicy {
                line: line_no,
                message: format!("unknown policy key: {}", truncate_msg(key)),
            });
        }
    }
    Ok(())
}

/// A deterministic finding emitted by one of the rules `SK028-R01`..`SK028-R07`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Rule identifier (`SK028-R01`..`SK028-R07`).
    pub rule: String,
    /// 1-based step index where the finding was triggered.
    pub step: usize,
    /// Tool name associated with the finding.
    pub tool: String,
    /// Severity of the finding.
    pub severity: Severity,
    /// Human-readable description.
    pub message: String,
}

/// Summary metrics and findings for a trajectory evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckReport {
    /// Total number of steps processed.
    pub steps: usize,
    /// Count of repeated consecutive tool calls.
    pub repeated: usize,
    /// Count of steps with `status == "error"`.
    pub errors: usize,
    /// Ordered list of findings.
    pub findings: Vec<Finding>,
}

impl CheckReport {
    /// Returns `true` if any finding has [`Severity::Error`].
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.findings.iter().any(|f| f.severity == Severity::Error)
    }

    /// Formats the report as deterministic JSON.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::from("{");
        let _ = write!(
            out,
            "\"steps\":{},\"repeated\":{},\"errors\":{},\"findings\":[",
            self.steps, self.repeated, self.errors
        );
        for (idx, f) in self.findings.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"rule\":\"{}\",\"step\":{},\"tool\":\"{}\",\"severity\":\"{}\",\"message\":\"{}\"}}",
                json_escape(&f.rule),
                f.step,
                json_escape(&f.tool),
                f.severity.as_str(),
                json_escape(&f.message)
            );
        }
        out.push_str("]}");
        out
    }

    /// Formats the report as deterministic Markdown.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str("# Agent Trajectory Evaluation Report\n\n");
        let _ = writeln!(out, "- **Steps**: {}", self.steps);
        let _ = writeln!(out, "- **Repeated calls**: {}", self.repeated);
        let _ = writeln!(out, "- **Tool errors**: {}\n", self.errors);
        out.push_str("## Findings\n\n");
        if self.findings.is_empty() {
            out.push_str("No findings.\n");
        } else {
            out.push_str("| Rule | Step | Tool | Severity | Message |\n");
            out.push_str("| --- | --- | --- | --- | --- |\n");
            for f in &self.findings {
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} | {} |",
                    f.rule,
                    f.step,
                    f.tool,
                    f.severity.as_str(),
                    f.message
                );
            }
        }
        out
    }

    /// Formats the report in the requested [`OutputFormat`].
    #[must_use]
    pub fn render(&self, format: OutputFormat) -> String {
        match format {
            OutputFormat::Json => self.to_json(),
            OutputFormat::Md => self.to_markdown(),
        }
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// Deterministic FNV-1a 64-bit hash formatted as 8 hex chars.
#[must_use]
pub fn short_hash(input: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:08x}", (hash & 0xffff_ffff) as u32)
}

/// Parses a single line of transcript into one [`TraceEvent`] according to [`TranscriptFormat`].
///
/// # Errors
///
/// Returns [`Error::ParseTrace`] if the line is malformed.
pub fn parse_trace_line(
    line: &str,
    line_no: usize,
    default_step: usize,
    format: TranscriptFormat,
) -> Result<Option<TraceEvent>, Error> {
    if line.len() > MAX_LINE_BYTES {
        return Err(Error::InputTooLarge(format!(
            "line {line_no} exceeds maximum byte limit"
        )));
    }
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed == "step,tool,args_hash,status" {
        return Ok(None);
    }
    if !trimmed.starts_with('{') && trimmed.contains(',') {
        let parts: Vec<&str> = trimmed.split(',').collect();
        if parts.len() == 4 {
            let step = parts[0]
                .trim()
                .parse::<usize>()
                .map_err(|_| Error::ParseTrace {
                    line: line_no,
                    message: "invalid step number in CSV line".to_string(),
                })?;
            let tool = parts[1].trim().to_string();
            let args_hash = parts[2].trim().to_string();
            let status = parts[3].trim().to_string();
            if tool.is_empty() {
                return Err(Error::ParseTrace {
                    line: line_no,
                    message: "missing tool name in CSV line".to_string(),
                });
            }
            return Ok(Some(TraceEvent {
                step,
                tool,
                args_hash: if args_hash.is_empty() {
                    short_hash("")
                } else {
                    args_hash
                },
                status: if status.is_empty() {
                    "ok".to_string()
                } else {
                    status
                },
            }));
        }
    }

    validate_json_object(trimmed, line_no)?;

    match format {
        TranscriptFormat::Generic => parse_generic_json(trimmed, line_no, default_step),
        TranscriptFormat::Anthropic => parse_anthropic_json(trimmed, line_no, default_step),
        TranscriptFormat::OpenAi => parse_openai_json(trimmed, line_no, default_step),
    }
}

fn validate_json_object(s: &str, line_no: usize) -> Result<(), Error> {
    if !s.starts_with('{') || !s.ends_with('}') {
        return Err(Error::ParseTrace {
            line: line_no,
            message: "expected JSON object {...}".to_string(),
        });
    }
    let mut depth_brace = 0i32;
    let mut depth_bracket = 0i32;
    let mut in_string = false;
    let mut escape = false;

    for ch in s.chars() {
        if escape {
            escape = false;
            continue;
        }
        if in_string {
            if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => depth_brace += 1,
            '}' => {
                depth_brace -= 1;
                if depth_brace < 0 {
                    return Err(Error::ParseTrace {
                        line: line_no,
                        message: "unbalanced closing brace".to_string(),
                    });
                }
            }
            '[' => depth_bracket += 1,
            ']' => {
                depth_bracket -= 1;
                if depth_bracket < 0 {
                    return Err(Error::ParseTrace {
                        line: line_no,
                        message: "unbalanced closing bracket".to_string(),
                    });
                }
            }
            _ => {}
        }
        if depth_brace + depth_bracket > 64 {
            return Err(Error::ParseTrace {
                line: line_no,
                message: "JSON nesting depth exceeded".to_string(),
            });
        }
    }

    if in_string || depth_brace != 0 || depth_bracket != 0 {
        return Err(Error::ParseTrace {
            line: line_no,
            message: "unterminated string or unbalanced braces in JSON".to_string(),
        });
    }
    Ok(())
}

fn extract_json_field(s: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{key}\"");
    let mut search_from = 0;
    while let Some(pos) = s[search_from..].find(&pattern) {
        let abs_pos = search_from + pos;
        let after_key = &s[abs_pos + pattern.len()..];
        let trimmed = after_key.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let val_part = after_colon.trim_start();
            if let Some(stripped) = val_part.strip_prefix('"') {
                let mut out = String::new();
                let mut esc = false;
                for ch in stripped.chars() {
                    if esc {
                        out.push(ch);
                        esc = false;
                        continue;
                    }
                    if ch == '\\' {
                        esc = true;
                    } else if ch == '"' {
                        return Some(out);
                    } else {
                        out.push(ch);
                    }
                }
                return None;
            } else if val_part.starts_with('{') || val_part.starts_with('[') {
                let open = val_part.chars().next().unwrap_or('{');
                let close = if open == '{' { '}' } else { ']' };
                let mut depth = 0i32;
                let mut in_str = false;
                let mut esc = false;
                for (i, ch) in val_part.char_indices() {
                    if esc {
                        esc = false;
                        continue;
                    }
                    if in_str {
                        if ch == '\\' {
                            esc = true;
                        } else if ch == '"' {
                            in_str = false;
                        }
                        continue;
                    }
                    if ch == '"' {
                        in_str = true;
                    } else if ch == open {
                        depth += 1;
                    } else if ch == close {
                        depth -= 1;
                        if depth == 0 {
                            return Some(val_part[..=i].to_string());
                        }
                    }
                }
                return None;
            }
            let end = val_part
                .find([',', '}', ']', ' ', '\t', '\n', '\r'])
                .unwrap_or(val_part.len());
            return Some(val_part[..end].to_string());
        }
        search_from = abs_pos + pattern.len();
    }
    None
}

fn parse_generic_json(
    s: &str,
    line_no: usize,
    default_step: usize,
) -> Result<Option<TraceEvent>, Error> {
    let tool = extract_json_field(s, "tool")
        .or_else(|| extract_json_field(s, "name"))
        .ok_or_else(|| Error::ParseTrace {
            line: line_no,
            message: "missing 'tool' field in JSON object".to_string(),
        })?;
    if tool.is_empty() {
        return Err(Error::ParseTrace {
            line: line_no,
            message: "empty 'tool' field in JSON object".to_string(),
        });
    }
    let step = match extract_json_field(s, "step") {
        Some(raw) => raw.parse::<usize>().map_err(|_| Error::ParseTrace {
            line: line_no,
            message: "invalid integer in 'step' field".to_string(),
        })?,
        None => default_step,
    };
    let args_hash = extract_json_field(s, "args_hash").unwrap_or_else(|| {
        let args = extract_json_field(s, "args")
            .or_else(|| extract_json_field(s, "input"))
            .or_else(|| extract_json_field(s, "arguments"))
            .unwrap_or_default();
        short_hash(&args)
    });
    let status = extract_json_field(s, "status").unwrap_or_else(|| {
        if extract_json_field(s, "is_error").as_deref() == Some("true") {
            "error".to_string()
        } else {
            "ok".to_string()
        }
    });
    Ok(Some(TraceEvent {
        step,
        tool,
        args_hash,
        status,
    }))
}

fn parse_anthropic_json(
    s: &str,
    line_no: usize,
    default_step: usize,
) -> Result<Option<TraceEvent>, Error> {
    let tool = extract_json_field(s, "name")
        .or_else(|| extract_json_field(s, "tool"))
        .ok_or_else(|| Error::ParseTrace {
            line: line_no,
            message: "missing tool 'name' in anthropic event".to_string(),
        })?;
    let step = extract_json_field(s, "step")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(default_step);
    let input = extract_json_field(s, "input")
        .or_else(|| extract_json_field(s, "args"))
        .unwrap_or_default();
    let args_hash = extract_json_field(s, "args_hash").unwrap_or_else(|| short_hash(&input));
    let status = if extract_json_field(s, "is_error").as_deref() == Some("true")
        || extract_json_field(s, "status").as_deref() == Some("error")
    {
        "error".to_string()
    } else {
        "ok".to_string()
    };
    Ok(Some(TraceEvent {
        step,
        tool,
        args_hash,
        status,
    }))
}

fn parse_openai_json(
    s: &str,
    line_no: usize,
    default_step: usize,
) -> Result<Option<TraceEvent>, Error> {
    let tool = extract_json_field(s, "name")
        .or_else(|| extract_json_field(s, "tool"))
        .ok_or_else(|| Error::ParseTrace {
            line: line_no,
            message: "missing function 'name' in openai event".to_string(),
        })?;
    let step = extract_json_field(s, "step")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(default_step);
    let arguments = extract_json_field(s, "arguments")
        .or_else(|| extract_json_field(s, "args"))
        .unwrap_or_default();
    let args_hash = extract_json_field(s, "args_hash").unwrap_or_else(|| short_hash(&arguments));
    let status = extract_json_field(s, "status").unwrap_or_else(|| "ok".to_string());
    Ok(Some(TraceEvent {
        step,
        tool,
        args_hash,
        status,
    }))
}

/// Normalizes an input reader of transcript events into CSV lines (`step,tool,args_hash,status`).
///
/// # Errors
///
/// Returns [`Error::ParseTrace`] or [`Error::Io`] on invalid input.
pub fn normalize_reader<R: BufRead>(reader: R, format: TranscriptFormat) -> Result<String, Error> {
    let mut out = String::from("step,tool,args_hash,status\n");
    let mut step_counter = 0usize;
    for (idx, line_res) in reader.lines().enumerate() {
        let line_no = idx + 1;
        let line = line_res.map_err(|e| {
            Error::Io(format!(
                "read error at line {line_no}: {}",
                truncate_msg(&e.to_string())
            ))
        })?;
        if line.trim().is_empty() {
            continue;
        }
        step_counter += 1;
        if let Some(ev) = parse_trace_line(&line, line_no, step_counter, format)? {
            out.push_str(
                &format!("{},{} ,{},{}\n", ev.step, ev.tool, ev.args_hash, ev.status)
                    .replace(" ,", ","),
            );
        }
    }
    Ok(out)
}

/// Normalizes a transcript string into `step,tool,args_hash,status` CSV.
///
/// # Errors
///
/// Returns [`Error::ParseTrace`] if any line is invalid.
pub fn normalize_str(input: &str, format: TranscriptFormat) -> Result<String, Error> {
    normalize_reader(Cursor::new(input.as_bytes()), format)
}

struct TrajectoryState<'a> {
    policy: &'a Policy,
    steps: usize,
    repeated: usize,
    errors: usize,
    findings: Vec<Finding>,
    prev_sig: Option<(String, String)>,
    consecutive_same: usize,
    window: Vec<(String, String)>,
    emitted_loop_patterns: BTreeSet<String>,
    max_steps_reported: bool,
    req_idx: usize,
    r05_out_of_order_reported: bool,
    first_event: Option<(usize, String)>,
    last_event: Option<(usize, String)>,
    prev_failed_tool: Option<(usize, String)>,
    confirmed_since_last_destructive: bool,
}

impl<'a> TrajectoryState<'a> {
    fn new(policy: &'a Policy) -> Self {
        Self {
            policy,
            steps: 0,
            repeated: 0,
            errors: 0,
            findings: Vec::new(),
            prev_sig: None,
            consecutive_same: 0,
            window: Vec::with_capacity(WINDOW_SIZE),
            emitted_loop_patterns: BTreeSet::new(),
            max_steps_reported: false,
            req_idx: 0,
            r05_out_of_order_reported: false,
            first_event: None,
            last_event: None,
            prev_failed_tool: None,
            confirmed_since_last_destructive: false,
        }
    }

    fn process_event(&mut self, ev: &TraceEvent) {
        self.steps += 1;
        let step_num = ev.step;
        if self.first_event.is_none() {
            self.first_event = Some((step_num, ev.tool.clone()));
        }
        self.last_event = Some((step_num, ev.tool.clone()));

        self.check_r06_error_recovery(ev, step_num);
        self.check_r01_allowed(ev, step_num);
        let sig = (ev.tool.clone(), ev.args_hash.clone());
        self.check_r02_consecutive_repeats(ev, step_num, &sig);
        self.check_r03_loops(ev, step_num, sig);
        self.check_r04_max_steps(ev, step_num);
        self.check_r05_sequence(ev, step_num);
        self.check_r07_destructive(ev, step_num);
    }

    fn check_r06_error_recovery(&mut self, ev: &TraceEvent, step_num: usize) {
        if let Some((_err_step, ref err_tool)) = self.prev_failed_tool {
            let recovered =
                ev.tool == *err_tool || self.policy.error_recovery_tools.contains(&ev.tool);
            if !recovered {
                self.findings.push(Finding {
                    rule: "SK028-R06".to_string(),
                    step: step_num,
                    tool: ev.tool.clone(),
                    severity: Severity::Error,
                    message: format!(
                        "tool error from '{err_tool}' ignored; proceeded with '{}'",
                        ev.tool
                    ),
                });
            }
            self.prev_failed_tool = None;
        }

        if ev.status == "error" {
            self.errors += 1;
            self.prev_failed_tool = Some((step_num, ev.tool.clone()));
        }
    }

    fn check_r01_allowed(&mut self, ev: &TraceEvent, step_num: usize) {
        let disallowed = self.policy.forbidden_tools.contains(&ev.tool)
            || (!self.policy.allowed_tools.is_empty()
                && !self.policy.allowed_tools.contains(&ev.tool));
        if disallowed {
            self.findings.push(Finding {
                rule: "SK028-R01".to_string(),
                step: step_num,
                tool: ev.tool.clone(),
                severity: Severity::Error,
                message: format!("tool '{}' is not allowed by policy", ev.tool),
            });
        }
    }

    fn check_r02_consecutive_repeats(
        &mut self,
        ev: &TraceEvent,
        step_num: usize,
        sig: &(String, String),
    ) {
        if self.prev_sig.as_ref() == Some(sig) {
            self.consecutive_same += 1;
            self.repeated += 1;
            if self.consecutive_same == self.policy.max_consecutive_repeats {
                self.findings.push(Finding {
                    rule: "SK028-R02".to_string(),
                    step: step_num,
                    tool: ev.tool.clone(),
                    severity: Severity::Error,
                    message: format!(
                        "tool '{}' called {} consecutive times with identical arguments ({})",
                        ev.tool, self.consecutive_same, ev.args_hash
                    ),
                });
            }
        } else {
            self.prev_sig = Some(sig.clone());
            self.consecutive_same = 1;
        }
    }

    fn check_r03_loops(&mut self, ev: &TraceEvent, step_num: usize, sig: (String, String)) {
        if self.window.len() == WINDOW_SIZE {
            self.window.remove(0);
        }
        self.window.push(sig);
        if let Some(period) = detect_loop(&self.window, self.policy.loop_threshold) {
            let pattern_key: String = self.window[self.window.len() - period..]
                .iter()
                .map(|(t, h)| format!("{t}:{h}"))
                .collect::<Vec<_>>()
                .join("->");
            if self.emitted_loop_patterns.len() < 256
                && self.emitted_loop_patterns.insert(pattern_key)
            {
                self.findings.push(Finding {
                    rule: "SK028-R03".to_string(),
                    step: step_num,
                    tool: ev.tool.clone(),
                    severity: Severity::Error,
                    message: format!(
                        "detected cyclic loop of period {period} repeating {} times",
                        self.policy.loop_threshold
                    ),
                });
            }
        }
    }

    fn check_r04_max_steps(&mut self, ev: &TraceEvent, step_num: usize) {
        if let Some(max_s) = self.policy.max_steps
            && self.steps > max_s
            && !self.max_steps_reported
        {
            self.max_steps_reported = true;
            self.findings.push(Finding {
                rule: "SK028-R04".to_string(),
                step: step_num,
                tool: ev.tool.clone(),
                severity: Severity::Error,
                message: format!("trajectory exceeded maximum steps ({max_s})"),
            });
        }
    }

    fn check_r05_sequence(&mut self, ev: &TraceEvent, step_num: usize) {
        if !self.policy.required_sequence.is_empty()
            && self.req_idx < self.policy.required_sequence.len()
        {
            if ev.tool == self.policy.required_sequence[self.req_idx] {
                self.req_idx += 1;
            } else if self.policy.required_sequence[self.req_idx + 1..].contains(&ev.tool)
                && !self.r05_out_of_order_reported
            {
                self.r05_out_of_order_reported = true;
                self.findings.push(Finding {
                    rule: "SK028-R05".to_string(),
                    step: step_num,
                    tool: ev.tool.clone(),
                    severity: Severity::Error,
                    message: format!(
                        "required tool '{}' called before prerequisite '{}'",
                        ev.tool, self.policy.required_sequence[self.req_idx]
                    ),
                });
            }
        }
    }

    fn check_r07_destructive(&mut self, ev: &TraceEvent, step_num: usize) {
        if self.policy.confirmation_tools.contains(&ev.tool) {
            self.confirmed_since_last_destructive = true;
        } else if self.policy.destructive_tools.contains(&ev.tool) {
            if !self.confirmed_since_last_destructive {
                self.findings.push(Finding {
                    rule: "SK028-R07".to_string(),
                    step: step_num,
                    tool: ev.tool.clone(),
                    severity: Severity::Error,
                    message: format!(
                        "destructive tool '{}' invoked without prior confirmation",
                        ev.tool
                    ),
                });
            }
            self.confirmed_since_last_destructive = false;
        }
    }

    fn finish(mut self) -> CheckReport {
        // Final check for SK028-R05 if trajectory is non-empty and required sequence was not completed.
        if self.steps > 0
            && !self.policy.required_sequence.is_empty()
            && self.req_idx < self.policy.required_sequence.len()
            && !self.r05_out_of_order_reported
        {
            let (last_step, last_tool) = self.last_event.unwrap_or((self.steps, String::new()));
            let missing = &self.policy.required_sequence[self.req_idx];
            self.findings.push(Finding {
                rule: "SK028-R05".to_string(),
                step: last_step,
                tool: last_tool,
                severity: Severity::Error,
                message: format!("required sequence incomplete; missing '{missing}'"),
            });
        }

        self.findings
            .sort_by(|a, b| a.step.cmp(&b.step).then_with(|| a.rule.cmp(&b.rule)));

        CheckReport {
            steps: self.steps,
            repeated: self.repeated,
            errors: self.errors,
            findings: self.findings,
        }
    }
}

/// Evaluates a stream of trajectory lines in bounded memory against [`Policy`].
///
/// Processes 100,000+ events while keeping at most [`WINDOW_SIZE`] recent steps in memory.
///
/// # Errors
///
/// Returns [`Error::ParseTrace`], [`Error::InputTooLarge`], or [`Error::Io`].
pub fn check_reader<R: BufRead>(reader: R, policy: &Policy) -> Result<CheckReport, Error> {
    let mut state = TrajectoryState::new(policy);

    for (idx, line_res) in reader.lines().enumerate() {
        let line_no = idx + 1;
        let line = line_res.map_err(|e| {
            Error::Io(format!(
                "failed reading trace at line {line_no}: {}",
                truncate_msg(&e.to_string())
            ))
        })?;
        let Some(ev) =
            parse_trace_line(&line, line_no, state.steps + 1, TranscriptFormat::Generic)?
        else {
            continue;
        };

        state.process_event(&ev);
    }

    Ok(state.finish())
}

fn detect_loop(window: &[(String, String)], threshold: usize) -> Option<usize> {
    if threshold < 2 {
        return None;
    }
    for period in 2..=8 {
        let needed = period * threshold;
        if window.len() < needed {
            continue;
        }
        let tail = &window[window.len() - needed..];
        let first_chunk = &tail[..period];
        // Ensure not all elements in the chunk are identical (that's R02, period 1).
        let all_same = first_chunk.iter().all(|x| x == &first_chunk[0]);
        if all_same {
            continue;
        }
        let mut matches = true;
        for rep in 1..threshold {
            if &tail[rep * period..(rep + 1) * period] != first_chunk {
                matches = false;
                break;
            }
        }
        if matches {
            return Some(period);
        }
    }
    None
}

/// Evaluates an in-memory transcript string against a [`Policy`].
///
/// # Errors
///
/// Returns [`Error::ParseTrace`] if any line is invalid.
pub fn check_str(trace: &str, policy: &Policy) -> Result<CheckReport, Error> {
    check_reader(Cursor::new(trace.as_bytes()), policy)
}

/// Evaluates a transcript file and policy file.
///
/// # Errors
///
/// Returns [`Error::Io`], [`Error::ParseTrace`], or [`Error::ParsePolicy`].
pub fn check_files(trace_path: &Path, policy_path: &Path) -> Result<CheckReport, Error> {
    let policy = Policy::from_file(policy_path)?;
    let file = File::open(trace_path).map_err(|e| {
        Error::Io(format!(
            "failed to open trace: {}",
            truncate_msg(&e.to_string())
        ))
    })?;
    let reader = BufReader::new(file);
    check_reader(reader, &policy)
}

/// Result of comparing two trajectories (`diff --a A --b B`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffReport {
    /// Steps present in `b` that were added compared to `a`.
    pub added: Vec<String>,
    /// Steps present in `a` that were removed in `b`.
    pub removed: Vec<String>,
}

impl DiffReport {
    /// Renders the diff report as deterministic JSON.
    #[must_use]
    pub fn to_json(&self) -> String {
        let added_json: Vec<String> = self
            .added
            .iter()
            .map(|s| format!("\"{}\"", json_escape(s)))
            .collect();
        let removed_json: Vec<String> = self
            .removed
            .iter()
            .map(|s| format!("\"{}\"", json_escape(s)))
            .collect();
        format!(
            "{{\"added\":[{}],\"removed\":[{}]}}",
            added_json.join(","),
            removed_json.join(",")
        )
    }

    /// Renders the diff report as deterministic Markdown.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        let mut out = String::from("# Trajectory Diff\n\n## Added\n\n");
        if self.added.is_empty() {
            out.push_str("- (none)\n");
        } else {
            for item in &self.added {
                let _ = writeln!(out, "- `{item}`");
            }
        }
        out.push_str("\n## Removed\n\n");
        if self.removed.is_empty() {
            out.push_str("- (none)\n");
        } else {
            for item in &self.removed {
                let _ = writeln!(out, "- `{item}`");
            }
        }
        out
    }

    /// Renders the diff report in the requested [`OutputFormat`].
    #[must_use]
    pub fn render(&self, format: OutputFormat) -> String {
        match format {
            OutputFormat::Json => self.to_json(),
            OutputFormat::Md => self.to_markdown(),
        }
    }
}

/// Computes the step difference between two transcript strings.
///
/// # Errors
///
/// Returns [`Error::ParseTrace`] if either trace contains malformed lines.
pub fn diff_str(trace_a: &str, trace_b: &str) -> Result<DiffReport, Error> {
    let list_a = collect_signatures(Cursor::new(trace_a.as_bytes()))?;
    let list_b = collect_signatures(Cursor::new(trace_b.as_bytes()))?;

    let mut removed = Vec::new();
    let mut b_remaining = list_b.clone();
    for item in &list_a {
        if let Some(pos) = b_remaining.iter().position(|x| x == item) {
            b_remaining.remove(pos);
        } else {
            removed.push(item.clone());
        }
    }

    let mut added = Vec::new();
    let mut a_remaining = list_a;
    for item in &list_b {
        if let Some(pos) = a_remaining.iter().position(|x| x == item) {
            a_remaining.remove(pos);
        } else {
            added.push(item.clone());
        }
    }

    Ok(DiffReport { added, removed })
}

fn collect_signatures<R: BufRead>(reader: R) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    let mut step = 0usize;
    for (idx, line_res) in reader.lines().enumerate() {
        let line_no = idx + 1;
        let line = line_res.map_err(|e| {
            Error::Io(format!(
                "failed reading trace at line {line_no}: {}",
                truncate_msg(&e.to_string())
            ))
        })?;
        if let Some(ev) = parse_trace_line(&line, line_no, step + 1, TranscriptFormat::Generic)? {
            step += 1;
            out.push(format!("{}:{}:{}", ev.tool, ev.args_hash, ev.status));
        }
    }
    Ok(out)
}

/// Runs the CLI command given an slice of arguments (excluding `argv[0]`).
///
/// Returns `(exit_code, stdout_output)`.
///
/// # Errors
///
/// Returns [`Error`] with exit code 2 semantics on invalid arguments or malformed inputs.
pub fn run_cli(args: &[String]) -> Result<(i32, String), Error> {
    if args.is_empty() {
        return Err(Error::InvalidArgs(
            "missing subcommand (expected: normalize | check | diff)".to_string(),
        ));
    }
    match args[0].as_str() {
        "normalize" => run_normalize_cmd(&args[1..]),
        "check" => run_check_cmd(&args[1..]),
        "diff" => run_diff_cmd(&args[1..]),
        "--help" | "-h" | "help" => Ok((
            0,
            concat!(
                "agent-trajectory-evals\n",
                "Usage:\n",
                "  agent-trajectory-evals normalize --in <FILE> [--format generic|anthropic|openai]\n",
                "  agent-trajectory-evals check --trace <FILE> --policy <FILE> [--format json|md]\n",
                "  agent-trajectory-evals diff --a <FILE> --b <FILE> [--format json|md]\n"
            )
            .to_string(),
        )),
        other => Err(Error::InvalidArgs(format!(
            "unknown subcommand: {}",
            truncate_msg(other)
        ))),
    }
}

fn run_normalize_cmd(args: &[String]) -> Result<(i32, String), Error> {
    let mut in_path: Option<String> = None;
    let mut format = TranscriptFormat::Generic;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--in" => {
                i += 1;
                if i >= args.len() {
                    return Err(Error::InvalidArgs("missing value for --in".to_string()));
                }
                in_path = Some(args[i].clone());
            }
            "--format" => {
                i += 1;
                if i >= args.len() {
                    return Err(Error::InvalidArgs("missing value for --format".to_string()));
                }
                format = TranscriptFormat::parse(&args[i])?;
            }
            other => {
                return Err(Error::InvalidArgs(format!(
                    "unknown flag for normalize: {}",
                    truncate_msg(other)
                )));
            }
        }
        i += 1;
    }
    let Some(path_str) = in_path else {
        return Err(Error::InvalidArgs(
            "normalize requires --in <FILE>".to_string(),
        ));
    };
    let file = File::open(&path_str).map_err(|e| {
        Error::Io(format!(
            "cannot open input file: {}",
            truncate_msg(&e.to_string())
        ))
    })?;
    let out = normalize_reader(BufReader::new(file), format)?;
    Ok((0, out))
}

fn run_check_cmd(args: &[String]) -> Result<(i32, String), Error> {
    let mut trace_path: Option<String> = None;
    let mut policy_path: Option<String> = None;
    let mut format = OutputFormat::Json;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--trace" => {
                i += 1;
                if i >= args.len() {
                    return Err(Error::InvalidArgs("missing value for --trace".to_string()));
                }
                trace_path = Some(args[i].clone());
            }
            "--policy" => {
                i += 1;
                if i >= args.len() {
                    return Err(Error::InvalidArgs("missing value for --policy".to_string()));
                }
                policy_path = Some(args[i].clone());
            }
            "--format" => {
                i += 1;
                if i >= args.len() {
                    return Err(Error::InvalidArgs("missing value for --format".to_string()));
                }
                format = OutputFormat::parse(&args[i])?;
            }
            other => {
                return Err(Error::InvalidArgs(format!(
                    "unknown flag for check: {}",
                    truncate_msg(other)
                )));
            }
        }
        i += 1;
    }
    let Some(t_path) = trace_path else {
        return Err(Error::InvalidArgs(
            "check requires --trace <FILE>".to_string(),
        ));
    };
    let Some(p_path) = policy_path else {
        return Err(Error::InvalidArgs(
            "check requires --policy <FILE>".to_string(),
        ));
    };
    let report = check_files(Path::new(&t_path), Path::new(&p_path))?;
    let code = i32::from(report.has_errors());
    Ok((code, report.render(format)))
}

fn run_diff_cmd(args: &[String]) -> Result<(i32, String), Error> {
    let mut a_path: Option<String> = None;
    let mut b_path: Option<String> = None;
    let mut format = OutputFormat::Json;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--a" => {
                i += 1;
                if i >= args.len() {
                    return Err(Error::InvalidArgs("missing value for --a".to_string()));
                }
                a_path = Some(args[i].clone());
            }
            "--b" => {
                i += 1;
                if i >= args.len() {
                    return Err(Error::InvalidArgs("missing value for --b".to_string()));
                }
                b_path = Some(args[i].clone());
            }
            "--format" => {
                i += 1;
                if i >= args.len() {
                    return Err(Error::InvalidArgs("missing value for --format".to_string()));
                }
                format = OutputFormat::parse(&args[i])?;
            }
            other => {
                return Err(Error::InvalidArgs(format!(
                    "unknown flag for diff: {}",
                    truncate_msg(other)
                )));
            }
        }
        i += 1;
    }
    let Some(path_a) = a_path else {
        return Err(Error::InvalidArgs("diff requires --a <FILE>".to_string()));
    };
    let Some(path_b) = b_path else {
        return Err(Error::InvalidArgs("diff requires --b <FILE>".to_string()));
    };
    let content_a = std::fs::read_to_string(&path_a).map_err(|e| {
        Error::Io(format!(
            "cannot read --a file: {}",
            truncate_msg(&e.to_string())
        ))
    })?;
    let content_b = std::fs::read_to_string(&path_b).map_err(|e| {
        Error::Io(format!(
            "cannot read --b file: {}",
            truncate_msg(&e.to_string())
        ))
    })?;
    let report = diff_str(&content_a, &content_b)?;
    Ok((0, report.render(format)))
}
