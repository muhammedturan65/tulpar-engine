//! Sensitive Data Redactor for Crash Reports, Diagnostics, and Logs.
//!
//! Redacts authorization headers, session cookies, user passwords, API keys,
//! private keys, and local home directory paths from crash dumps and diagnostics.

pub struct SensitiveDataRedactor;

impl SensitiveDataRedactor {
    /// Sanitizes arbitrary text (log lines, stack traces, crash reports).
    pub fn redact_text(input: &str) -> String {
        let mut result = input.to_string();

        // 1. Redact Authorization headers: Bearer and Basic tokens
        result = redact_regex_simple(&result, "Bearer ", |_| "[REDACTED_BEARER]".to_string());
        result = redact_regex_simple(&result, "Basic ", |_| "[REDACTED_BASIC]".to_string());

        // 2. Redact Cookie / Set-Cookie headers in strings
        result = redact_regex_simple(&result, "Cookie: ", |_| "[REDACTED_COOKIE]".to_string());
        result = redact_regex_simple(&result, "Set-Cookie: ", |_| "[REDACTED_COOKIE]".to_string());

        // 3. Redact common URL secret query params: password, secret, token, api_key
        for key in &[
            "password",
            "secret",
            "token",
            "api_key",
            "access_token",
            "auth",
        ] {
            let pattern = format!("{}=", key);
            result = redact_param(&result, &pattern);
        }

        // 4. Redact Windows user paths: C:\Users\<Username>\
        result = redact_windows_user_path(&result);

        // 5. Redact Unix home paths: /home/<username>/
        result = redact_unix_user_path(&result);

        // 6. Redact Private Key blocks
        if result.contains("-----BEGIN") && result.contains("PRIVATE KEY-----") {
            result = redact_private_keys(&result);
        }

        result
    }

    /// Sanitizes HTTP header pairs before logging or crash recording.
    pub fn redact_headers(headers: &[(String, String)]) -> Vec<(String, String)> {
        headers
            .iter()
            .map(|(k, v)| {
                let lower = k.to_ascii_lowercase();
                if lower == "authorization" {
                    (k.clone(), "[REDACTED_AUTH]".to_string())
                } else if lower == "cookie" || lower == "set-cookie" {
                    (k.clone(), "[REDACTED_COOKIE]".to_string())
                } else if lower.contains("key")
                    || lower.contains("secret")
                    || lower.contains("token")
                {
                    (k.clone(), "[REDACTED_SECRET]".to_string())
                } else {
                    (k.clone(), v.clone())
                }
            })
            .collect()
    }
}

fn redact_regex_simple<F>(text: &str, prefix: &str, _replace_fn: F) -> String
where
    F: Fn(&str) -> String,
{
    let mut output = String::new();
    let mut remainder = text;

    while let Some(pos) = remainder
        .to_ascii_lowercase()
        .find(&prefix.to_ascii_lowercase())
    {
        output.push_str(&remainder[..pos]);
        output.push_str(prefix);
        let after = &remainder[pos + prefix.len()..];
        // find end of token (whitespace or quote or semicolon or newline)
        let token_end = after
            .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ';' || c == '\n')
            .unwrap_or(after.len());
        output.push_str("[REDACTED]");
        remainder = &after[token_end..];
    }
    output.push_str(remainder);
    output
}

fn redact_param(text: &str, param_prefix: &str) -> String {
    let mut output = String::new();
    let mut remainder = text;

    while let Some(pos) = remainder
        .to_ascii_lowercase()
        .find(&param_prefix.to_ascii_lowercase())
    {
        output.push_str(&remainder[..pos]);
        output.push_str(param_prefix);
        let after = &remainder[pos + param_prefix.len()..];
        let val_end = after
            .find(['&', ' ', '"', '\'', '\n', '}'])
            .unwrap_or(after.len());
        output.push_str("[REDACTED]");
        remainder = &after[val_end..];
    }
    output.push_str(remainder);
    output
}

fn redact_windows_user_path(text: &str) -> String {
    let mut output = String::new();
    let mut remainder = text;
    let prefix = "C:\\Users\\";

    while let Some(pos) = remainder.find(prefix) {
        output.push_str(&remainder[..pos]);
        output.push_str("C:\\Users\\[LOCAL_USER]\\");
        let after = &remainder[pos + prefix.len()..];
        if let Some(slash_pos) = after.find('\\') {
            remainder = &after[slash_pos + 1..];
        } else {
            remainder = "";
        }
    }
    output.push_str(remainder);
    output
}

fn redact_unix_user_path(text: &str) -> String {
    let mut output = String::new();
    let mut remainder = text;
    let prefix = "/home/";

    while let Some(pos) = remainder.find(prefix) {
        output.push_str(&remainder[..pos]);
        output.push_str("/home/[LOCAL_USER]/");
        let after = &remainder[pos + prefix.len()..];
        if let Some(slash_pos) = after.find('/') {
            remainder = &after[slash_pos + 1..];
        } else {
            remainder = "";
        }
    }
    output.push_str(remainder);
    output
}

fn redact_private_keys(text: &str) -> String {
    let mut output = String::new();
    let mut remainder = text;

    while let Some(start) = remainder.find("-----BEGIN") {
        output.push_str(&remainder[..start]);
        if let Some(end) = remainder[start..].find("-----END") {
            let after_end = &remainder[start + end..];
            if let Some(final_dashes) = after_end
                .find("-----\n")
                .or_else(|| after_end.find("-----"))
            {
                let total_end = start + end + final_dashes + 5;
                output.push_str("[REDACTED_PRIVATE_KEY_BLOCK]");
                remainder = &remainder[total_end..];
                continue;
            }
        }
        output.push_str(&remainder[start..]);
        remainder = "";
        break;
    }
    output.push_str(remainder);
    output
}
