use std::sync::OnceLock;

use regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecretMatch {
    pub label: &'static str,
    pub start: usize,
}

struct TokenPattern {
    label: &'static str,
    regex_src: &'static str,
}

const TOKEN_PATTERNS: &[TokenPattern] = &[
    TokenPattern {
        label: "GitHub personal access token",
        regex_src: "ghp_[A-Za-z0-9]{36}",
    },
    TokenPattern {
        label: "GitHub OAuth token",
        regex_src: "gho_[A-Za-z0-9]{36}",
    },
    TokenPattern {
        label: "GitHub server-to-server token",
        regex_src: "ghs_[A-Za-z0-9]{36}",
    },
    TokenPattern {
        label: "GitHub refresh token",
        regex_src: "ghr_[A-Za-z0-9]{36}",
    },
    TokenPattern {
        label: "GitHub fine-grained personal access token",
        regex_src: "github_pat_[A-Za-z0-9_]{20,}",
    },
    TokenPattern {
        label: "OpenAI/Stripe-style secret key",
        regex_src: "sk-[A-Za-z0-9_-]{20,}",
    },
    TokenPattern {
        label: "Slack token",
        regex_src: "xox[baprs]-[A-Za-z0-9-]{10,}",
    },
    TokenPattern {
        label: "AWS access key id",
        regex_src: "AKIA[A-Z0-9]{16}",
    },
    TokenPattern {
        label: "AWS temporary access key id",
        regex_src: "ASIA[A-Z0-9]{16}",
    },
    TokenPattern {
        label: "Google API key",
        regex_src: "AIza[A-Za-z0-9_-]{35}",
    },
    TokenPattern {
        label: "JSON Web Token",
        regex_src: r"eyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]*",
    },
    TokenPattern {
        label: "Azure connection-string key",
        regex_src: r"(?:AccountKey|SharedAccessKey)=[A-Za-z0-9+/=]{20,}",
    },
    TokenPattern {
        label: "GCP service-account private_key",
        regex_src: r#""private_key"\s*:\s*"[^"]{20,}""#,
    },
];

fn pem_header_regex() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| {
        Regex::new(r"-----BEGIN ((?:[A-Z0-9]+ )*)PRIVATE KEY-----").expect("pem regex is valid")
    })
}

fn compiled_token_patterns() -> &'static [(Regex, &'static str)] {
    static CELL: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    CELL.get_or_init(|| {
        TOKEN_PATTERNS
            .iter()
            .map(|p| {
                (
                    Regex::new(p.regex_src).expect("secret pattern regex is valid"),
                    p.label,
                )
            })
            .collect()
    })
}

/// `password = "..."`, `secret: ...`, `api_key=...` style assignments. The
/// value is captured and judged in `is_real_assignment_value`.
fn assignment_regex() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| {
        Regex::new(
            r#"(?i)(?:password|passwd|secret|api[_-]?key|access[_-]?token|auth[_-]?token)[A-Za-z0-9_-]{0,20}["']?\s*(?::=|=>|:|=)\s*(?:"([^"\s{}$<>]{8,})"|'([^'\s{}$<>]{8,})'|([A-Za-z0-9/+_.~=-]{12,}))"#,
        )
        .expect("assignment regex is valid")
    })
}

fn is_real_assignment_value(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    const PLACEHOLDERS: &[&str] = &[
        "example",
        "placeholder",
        "changeme",
        "change_me",
        "your",
        "xxxx",
        "****",
        "redacted",
        "dummy",
        "sample",
        "env",
        "todo",
        "password",
        "secret",
    ];
    if PLACEHOLDERS.iter().any(|p| lower.contains(p)) {
        return false;
    }
    let first = value.chars().next().unwrap_or(' ');
    if value.chars().all(|c| c == first) {
        return false;
    }
    looks_like_secret_data(value)
}

/// True when `value` looks like secret DATA rather than code or prose: 8+ characters, no whitespace, not a path / URL-ish
/// value / dotted identifier, not an ALL_CAPS env-var name, not a letters-only camelCase or kebab-case identifier, and a mix
/// of character classes (letters and digits, or 16+ characters with mixed case or symbols).
fn looks_like_secret_data(value: &str) -> bool {
    if value.chars().count() < 8 || value.chars().any(char::is_whitespace) {
        return false;
    }
    if value.contains('/') || value.contains('\\') {
        return false;
    }
    // `word.word` (dotted identifier, file name, domain).
    if value.contains('.')
        && value.split('.').all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
    {
        return false;
    }
    // ALL_CAPS env-var name.
    if value
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && value.chars().any(|c| c.is_ascii_uppercase())
        && !value.chars().any(|c| c.is_ascii_digit())
    {
        return false;
    }
    let letters = value.chars().any(|c| c.is_ascii_alphabetic());
    let digits = value.chars().any(|c| c.is_ascii_digit());
    // Letters-only identifiers (camelCase, kebab-case, snake_case, plain words).
    if !digits
        && value
            .chars()
            .all(|c| c.is_ascii_alphabetic() || c == '-' || c == '_')
    {
        return false;
    }
    let upper = value.chars().any(|c| c.is_ascii_uppercase());
    let lower = value.chars().any(|c| c.is_ascii_lowercase());
    let symbols = value.chars().any(|c| !c.is_ascii_alphanumeric());
    (letters && digits) || (value.chars().count() >= 16 && ((upper && lower) || symbols))
}

pub fn find_probable_secrets(text: &str) -> Vec<SecretMatch> {
    let mut matches = Vec::new();

    let mut spans: Vec<(usize, usize)> = Vec::new();
    for (re, label) in compiled_token_patterns() {
        for m in re.find_iter(text) {
            spans.push((m.start(), m.end()));
            matches.push(SecretMatch {
                label,
                start: m.start(),
            });
        }
    }

    // Any `<BEGIN> [KIND ]PRIVATE KEY` header with a non-empty body and the
    // matching END marker (EC, DSA, ENCRYPTED, RSA, OPENSSH, plain PKCS#8, ...).
    let mut search_from = 0;
    while let Some(h) = pem_header_regex().captures_at(text, search_from) {
        let whole = h.get(0).expect("group 0 exists");
        let kind = h.get(1).map_or("", |k| k.as_str());
        let end_marker = format!("-----END {kind}PRIVATE KEY-----");
        let after_begin = whole.end();
        match text[after_begin..].find(&end_marker) {
            // Two markers back-to-back (e.g. this table's own constants) never count.
            Some(end_rel) if end_rel > 0 => {
                let label = match kind {
                    "RSA " => "RSA private key",
                    "" => "PKCS#8 private key",
                    "OPENSSH " => "OpenSSH private key",
                    _ => "Private key (PEM)",
                };
                let end_abs = after_begin + end_rel + end_marker.len();
                spans.push((whole.start(), end_abs));
                matches.push(SecretMatch {
                    label,
                    start: whole.start(),
                });
                search_from = end_abs;
            }
            _ => search_from = after_begin,
        }
    }

    for caps in assignment_regex().captures_iter(text) {
        let Some(value) = caps
            .get(1)
            .or(caps.get(2))
            .or(caps.get(3))
            .map(|m| m.as_str())
        else {
            continue;
        };
        let start = caps.get(0).map_or(0, |m| m.start());
        // A token already reported inside this assignment is not reported twice.
        let covered = spans
            .iter()
            .any(|&(s, e)| s >= start && s < start + caps[0].len() && e > s);
        if !covered && is_real_assignment_value(value) {
            matches.push(SecretMatch {
                label: "Credential assignment",
                start,
            });
        }
    }

    matches.sort_by_key(|m| m.start);
    matches
}

pub fn contains_probable_secret(text: &str) -> bool {
    !find_probable_secrets(text).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Review-fix rules. Fake values are assembled at runtime or with concat!
    // so this file does not trip secret sweeps.
    #[test]
    fn detects_hyphenated_sk_keys() {
        let key = format!("{}{}", "sk-ant-api03-", "Ab1_".repeat(8));
        assert!(contains_probable_secret(&key));
        let key = format!("{}{}", "sk-proj-", "Zy9-".repeat(8));
        assert!(contains_probable_secret(&key));
    }

    #[test]
    fn ordinary_code_shapes_assigned_to_secret_named_keys_pass() {
        for text in [
            "jobs_secretScan: 'read.worktree'",
            "jobs_setupSecret: 'ungranted'",
            "\"jobs.servicenow.setClientSecret\": \"servicenow/vscodeServiceNow.ts\"",
            "secrets: 'NPM_TOKEN'",
            "secret: \"dir\\\\temp\\\\vault.json\"",
            "secret: 'https-proxy-config'",
            "secret: 'someCamelCaseName'",
            "SecretAccessKey: 'wJalrXUtnFEMI'",
            "api_key = \"v1.2.3-beta.4\"",
        ] {
            assert!(!contains_probable_secret(text), "{text}");
        }
    }

    #[test]
    fn detects_any_private_key_header() {
        for kind in ["EC ", "DSA ", "ENCRYPTED ", "RSA ", ""] {
            let text = format!(
                "{}{kind}{}\nMIIBfake\n{}{kind}{}",
                concat!("-----BEG", "IN "),
                "PRIVATE KEY-----",
                "-----END ",
                "PRIVATE KEY-----"
            );
            assert!(contains_probable_secret(&text), "kind {kind:?}");
        }
    }

    #[test]
    fn detects_credential_assignments() {
        for text in [
            concat!("pass", "word = \"hunter2hunter2\""),
            concat!("sec", "ret: \"abcd1234efgh\""),
            concat!("api", "_key=a1b2c3d4e5f6g7h8"),
            concat!("\"client_", "secret\": \"s3cr3tvalue99\""),
        ] {
            assert!(contains_probable_secret(text), "{text}");
        }
    }

    #[test]
    fn detects_a_jwt() {
        let jwt = format!(
            "{}.{}.{}",
            "eyJhbGciOiJIUzI1", "eyJzdWIiOiIxMjM0NTY3", "sig_fake-123"
        );
        assert!(contains_probable_secret(&format!("Bearer {jwt}")));
    }

    #[test]
    fn detects_azure_connection_string_keys() {
        let a = format!("{}{}", "AccountKey=", "QWJjZGVmZ2hpamtsbW5vcHFy+/==");
        let s = format!("{}{}", "SharedAccessKey=", "QWJjZGVmZ2hpamtsbW5vcHFy");
        assert!(contains_probable_secret(&a));
        assert!(contains_probable_secret(&s));
    }

    #[test]
    fn detects_gcp_service_account_private_key() {
        let text = format!(
            "{{\"{}\": \"{}\"}}",
            "private_key", "fakefakefakefakefakefake\\nfake"
        );
        assert!(contains_probable_secret(&text));
    }

    #[test]
    fn ordinary_code_and_prose_about_passwords_pass() {
        for text in [
            "Enter your password to continue.",
            "let password = read_password();",
            "password: String,",
            "fn check(password: &str, secret: &Secret) {}",
            "the api_key field is optional",
            "password = \"{}\"",
            "secret: administrator-approved",
            "password = \"changeme-example\"",
            "token = next_token",
            "max_tokens = 4096",
            "sk-short",
            "eyJ is a prefix",
        ] {
            assert!(!contains_probable_secret(text), "{text}");
        }
    }
}
