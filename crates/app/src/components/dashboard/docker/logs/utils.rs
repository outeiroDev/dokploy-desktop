//! ≈ `components/dashboard/docker/logs/utils.ts`: parseo das liñas de `docker logs`
//! e detección do tipo (error, warning, success, info, debug) para colorealas.

use std::sync::LazyLock;

use chrono::{DateTime, NaiveDateTime, Utc};
use regex::Regex;

#[derive(Debug, Clone, PartialEq)]
pub struct LogLine {
    pub raw_timestamp: Option<String>,
    pub timestamp: Option<DateTime<Utc>>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogType {
    Error,
    Warning,
    Success,
    Info,
    Debug,
}

impl LogType {
    pub const ALL: [(&'static str, &'static str); 5] = [
        ("Info", "info"),
        ("Success", "success"),
        ("Warning", "warning"),
        ("Debug", "debug"),
        ("Error", "error"),
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Success => "success",
            Self::Info => "info",
            Self::Debug => "debug",
        }
    }
}

/// `resolveContainerSelection`: mantén a selección se segue na lista; se non, o primeiro.
pub fn resolve_container_selection(current: Option<&str>, containers: Option<&[String]>) -> Option<String> {
    let Some(containers) = containers else {
        return current.map(str::to_string);
    };
    if let Some(current) = current.filter(|c| containers.iter().any(|id| id == c)) {
        return Some(current.to_string());
    }
    containers.first().cloned()
}

static LOG_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?s)^(?:(?P<line>\d+)\s+)?(?P<ts>\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?Z|\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}\.\d{3} UTC)?\s*(?P<msg>.*)$",
    )
    .expect("regex")
});

fn parse_timestamp(raw: &str) -> Option<DateTime<Utc>> {
    let iso = raw.replace(" UTC", "Z");
    DateTime::parse_from_rfc3339(&iso)
        .map(|d| d.with_timezone(&Utc))
        .ok()
        .or_else(|| {
            NaiveDateTime::parse_from_str(raw.trim_end_matches(" UTC"), "%Y-%m-%d %H:%M:%S%.3f")
                .ok()
                .map(|n| n.and_utc())
        })
}

/// `parseLogs(logString)`
pub fn parse_logs(log: &str) -> Vec<LogLine> {
    log.split('\n')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|line| {
            let caps = LOG_REGEX.captures(line)?;
            let message = caps.name("msg").map(|m| m.as_str().trim()).unwrap_or_default();
            if message.is_empty() {
                return None;
            }
            let raw = caps.name("ts").map(|m| m.as_str().to_string());
            Some(LogLine {
                timestamp: raw.as_deref().and_then(parse_timestamp),
                raw_timestamp: raw,
                message: message.to_string(),
            })
        })
        .collect()
}

fn level_name(name: &str) -> Option<LogType> {
    Some(match name.to_lowercase().as_str() {
        "trace" | "debug" => LogType::Debug,
        "info" | "information" | "notice" => LogType::Info,
        "warn" | "warning" => LogType::Warning,
        "error" | "err" | "fatal" | "critical" | "panic" | "alert" | "emergency" => LogType::Error,
        _ => return None,
    })
}

fn numeric_level(level: u32) -> LogType {
    if level >= 50 {
        LogType::Error
    } else if level >= 40 {
        LogType::Warning
    } else if level >= 30 {
        LogType::Info
    } else if level >= 10 {
        LogType::Debug
    } else if level <= 3 {
        LogType::Error
    } else if level == 4 {
        LogType::Warning
    } else if level <= 6 {
        LogType::Info
    } else {
        LogType::Debug
    }
}

macro_rules! re {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).expect("regex"));
    };
}

re!(JSON_LEVEL, r#"(?i)"(?:level|severity|log\.level|loglevel)"\s*:\s*"([a-z]+)""#);
re!(JSON_NUMERIC, r#""level"\s*:\s*(\d{1,2})\b"#);
re!(LOGFMT_LEVEL, r"(?i)(?:^|\s)(?:level|severity)=([a-z]+)\b");
re!(STATUS_CODE, r#""statusCode"\s*:\s*"?(\d{3})"?"#);
re!(
    INFO_FIRST,
    r"(?i)(?:^|\s)(?:info|inf|information):?\s|\[(?:info|information)\]|\b(?:status|state|current|progress)\b:?\s|\b(?:processing|executing|performing)\b"
);
// JS usa lookahead `(?=...)`: aquí o carácter final captúrase e devólvese no reemplazo.
re!(
    NON_ERROR_COLON,
    r#"(?i)\b(?:error|err|errors|failed|failure|failures)\s*:\s*(?:none|null|nil|false|0|no|-|""|'')([,;.)\]]|$)"#
);
re!(
    NON_ERROR_LOGFMT,
    r#"(?i)\b(?:error|err|errors|failed|failure|failures)\s*=\s*(?:none|null|nil|false|0|no|-|""|'')([\s,;.)\]]|$)"#
);
re!(
    ERROR_I,
    r"(?i)(?:^|\s)(?:error|err):?\s|\b(?:exception|failed|failure)\b|(?:stack\s?trace):\s*$|\b(?:uncaught|unhandled)\s+(?:exception|error)\b|\b(?:errno|code):\s*(?:\d+|[A-Z_]+)\b|\[(?:error|err|fatal)\]|\b(?:crash|critical|fatal)\b|\b(?:fail(?:ed|ure)?|broken|dead)\b"
);
re!(ERROR_CS, r"^\s*at\s+[\w.]+\s*\(?.+:\d+:\d+\)?|Error:\s.*(?:in|at)\s+.*:\d+(?::\d+)?");
re!(
    WARNING,
    r"(?i)(?:^|\s)(?:warning|warn):?\s|\[(?:warn(?:ing)?|attention)\]|(?:deprecated|obsolete)\s+(?:since|in|as\s+of)|\b(?:caution|attention|notice):\s|(?:might|may|could)\s+(?:not|cause|lead\s+to)|(?:!+\s*(?:warning|caution|attention)\s*!+)|\b(?:deprecated|obsolete)\b|\b(?:unstable|experimental)\b|⚠"
);
re!(
    SUCCESS,
    r"(?i)(?:successfully|complete[d]?)\s+(?:initialized|started|completed|created|done|deployed)|\[(?:success|ok|done)\]|(?:listening|running)\s+(?:on|at)\s+(?:port\s+)?\d+|(?:connected|established|ready)\s+(?:to|for|on)|\b(?:loaded|mounted|initialized)\s+successfully\b|✓|√|✅|\[ok\]|done!|\b(?:success(?:ful)?|completed|ready)\b|\b(?:started|starting|active)\b"
);
re!(
    DEBUG,
    r"(?i)(?:^|\s)(?:info|inf):?\s|\[(info|log|debug|trace|server|db|api|http|request|response)\]|\b(?:version|config|import|load|get|HTTP|PATCH|POST|debug)\b:?"
);

/// `getExplicitLevelType`: o nivel que declara un logger estruturado.
fn explicit_level(message: &str) -> Option<LogType> {
    if let Some(c) = JSON_LEVEL.captures(message) {
        return level_name(&c[1]);
    }
    if let Some(c) = JSON_NUMERIC.captures(message) {
        return c[1].parse().ok().map(numeric_level);
    }
    if let Some(c) = LOGFMT_LEVEL.captures(message) {
        return level_name(&c[1]);
    }
    None
}

/// `getLogType(message).type`
pub fn get_log_type(message: &str) -> LogType {
    if let Some(t) = explicit_level(message) {
        return t;
    }
    if let Some(c) = STATUS_CODE.captures(message) {
        let code: u32 = c[1].parse().unwrap_or(0);
        return if code >= 500 {
            LogType::Error
        } else if code >= 400 {
            LogType::Warning
        } else if (200..300).contains(&code) {
            LogType::Success
        } else {
            LogType::Info
        };
    }
    let lower = message.to_lowercase();
    if INFO_FIRST.is_match(&lower) {
        return LogType::Info;
    }
    let scope = NON_ERROR_COLON.replace_all(&lower, "$1");
    let scope = NON_ERROR_LOGFMT.replace_all(&scope, "$1");
    if ERROR_I.is_match(&scope) || ERROR_CS.is_match(&scope) {
        return LogType::Error;
    }
    if WARNING.is_match(&lower) {
        return LogType::Warning;
    }
    if SUCCESS.is_match(&lower) {
        return LogType::Success;
    }
    if DEBUG.is_match(&lower) {
        return LogType::Debug;
    }
    LogType::Info
}

/// Quita as secuencias ANSI (Dokploy convérteas a HTML con `fancy-ansi`).
pub fn strip_ansi(text: &str) -> String {
    static ANSI: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07]*\x07").expect("regex"));
    ANSI.replace_all(text, "").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_docker_lines() {
        let logs = parse_logs("2024-12-10T10:00:00.000Z The server is running on port 8080\n\n  plain line \n");
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].message, "The server is running on port 8080");
        assert!(logs[0].timestamp.is_some());
        assert_eq!(logs[1].raw_timestamp, None);
        assert_eq!(logs[1].message, "plain line");
    }

    #[test]
    fn detects_types_like_dokploy() {
        assert_eq!(get_log_type(r#"{"level":"error","msg":"x"}"#), LogType::Error);
        assert_eq!(get_log_type(r#"{"level":30}"#), LogType::Info);
        assert_eq!(get_log_type(r#"{"statusCode": 503}"#), LogType::Error);
        assert_eq!(get_log_type("Listening on port 3000"), LogType::Success);
        assert_eq!(get_log_type("error: none,"), LogType::Info);
        assert_eq!(get_log_type("Unhandled exception happened"), LogType::Error);
        assert_eq!(get_log_type("this API is deprecated"), LogType::Warning);
        assert_eq!(get_log_type("GET /index"), LogType::Debug);
        assert_eq!(get_log_type("hello"), LogType::Info);
    }

    #[test]
    fn keeps_selected_container() {
        let list = vec!["a".to_string(), "b".to_string()];
        assert_eq!(resolve_container_selection(Some("b"), Some(&list)), Some("b".into()));
        assert_eq!(resolve_container_selection(Some("z"), Some(&list)), Some("a".into()));
        assert_eq!(resolve_container_selection(Some("z"), None), Some("z".into()));
    }
}
