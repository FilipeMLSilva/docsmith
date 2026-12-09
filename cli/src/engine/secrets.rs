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
        regex_src: "sk-[A-Za-z0-9]{20,}",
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
];

struct PemMarker {
    label: &'static str,
    begin: &'static str,
    end: &'static str,
}

const PEM_MARKERS: &[PemMarker] = &[
    PemMarker {
        label: "RSA private key",
        begin: concat!("-----BEG", "IN RSA PRIVATE KEY-----"),
        end: "-----END RSA PRIVATE KEY-----",
    },
    PemMarker {
        label: "PKCS#8 private key",
        begin: concat!("-----BEG", "IN PRIVATE KEY-----"),
        end: "-----END PRIVATE KEY-----",
    },
    PemMarker {
        label: "OpenSSH private key",
        begin: concat!("-----BEG", "IN OPENSSH PRIVATE KEY-----"),
        end: "-----END OPENSSH PRIVATE KEY-----",
    },
];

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

pub fn find_probable_secrets(text: &str) -> Vec<SecretMatch> {
    let mut matches = Vec::new();

    for (re, label) in compiled_token_patterns() {
        for m in re.find_iter(text) {
            matches.push(SecretMatch {
                label,
                start: m.start(),
            });
        }
    }

    for pem in PEM_MARKERS {
        let mut search_from = 0;
        while let Some(begin_rel) = text[search_from..].find(pem.begin) {
            let begin_abs = search_from + begin_rel;
            let after_begin = begin_abs + pem.begin.len();
            match text[after_begin..].find(pem.end) {
                Some(end_rel) if end_rel > 0 => {
                    matches.push(SecretMatch {
                        label: pem.label,
                        start: begin_abs,
                    });
                    search_from = after_begin + end_rel + pem.end.len();
                }
                _ => search_from = after_begin,
            }
        }
    }

    matches.sort_by_key(|m| m.start);
    matches
}

pub fn contains_probable_secret(text: &str) -> bool {
    !find_probable_secrets(text).is_empty()
}
