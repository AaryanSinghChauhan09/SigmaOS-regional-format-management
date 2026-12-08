#![forbid(unsafe_code)]
//! SigmaOS-regional-format-management — locale & regional format audit.

/// One locale category setting.
#[derive(Debug, Clone, PartialEq)]
pub struct LocaleSetting {
    pub category: String,
    pub value: String,
}

/// Parse `locale` command output (KEY="value" or KEY=value).
pub fn parse_locale(text: &str) -> Vec<LocaleSetting> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() {
                return None;
            }
            let (k, v) = l.split_once('=')?;
            let v = v.trim().trim_matches('"').to_string();
            Some(LocaleSetting {
                category: k.trim().to_string(),
                value: v,
            })
        })
        .collect()
}

/// Parse /etc/default/locale (KEY="value" lines).
pub fn parse_default_locale(text: &str) -> Vec<LocaleSetting> {
    parse_locale(text)
}

/// Parse /etc/locale.gen — uncommented `xx_YY.UTF-8 UTF-8` entries.
pub fn parse_locale_gen(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_whitespace().next().map(str::to_string))
        .collect()
}

/// `locale -a` list normalized (strip .utf8/UTF-8 codeset suffix).
pub fn parse_locale_a(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "C" && *l != "POSIX")
        .map(|l| l.split('.').next().unwrap_or(l).to_string())
        .collect()
}

/// Whether a locale is compiled or generatable.
pub fn locale_available(name: &str, compiled: &[String], generated: &[String]) -> bool {
    let base = name.split('.').next().unwrap_or(name);
    compiled.iter().any(|c| c == base || c == name)
        || generated.iter().any(|g| g == base || g == name)
}

/// Consistency findings across settings.
pub fn findings(
    settings: &[LocaleSetting],
    compiled: &[String],
    generated: &[String],
) -> Vec<String> {
    let mut f = Vec::new();
    let get = |k: &str| {
        settings
            .iter()
            .find(|s| s.category == k)
            .map(|s| s.value.as_str())
    };
    let lang = get("LANG").unwrap_or("");
    if lang.is_empty() || lang == "C" || lang == "POSIX" {
        f.push("LANG unset or POSIX — no regional formats".into());
    }
    if let Some(langlist) = get("LANGUAGE") {
        for l in langlist.split(':') {
            if l.len() < 4 {
                continue;
            } // bare codes like "en" are generic fallbacks
            let b = l.split('.').next().unwrap_or(l);
            if !locale_available(b, compiled, generated) {
                f.push(format!(
                    "LANGUAGE entry '{l}' not in locale -a or locale.gen"
                ));
            }
        }
    }
    for cat in [
        "LC_CTYPE",
        "LC_NUMERIC",
        "LC_TIME",
        "LC_COLLATE",
        "LC_MONETARY",
        "LC_MESSAGES",
        "LC_PAPER",
        "LC_NAME",
        "LC_ADDRESS",
        "LC_TELEPHONE",
        "LC_MEASUREMENT",
        "LC_IDENTIFICATION",
    ] {
        if let Some(v) = get(cat) {
            if !v.is_empty() && v != lang && !v.starts_with(&format!("{lang}.")) {
                let b = v.split('.').next().unwrap_or(v);
                if !locale_available(b, compiled, generated) {
                    f.push(format!("{cat}={v} locale not available"));
                }
            }
        }
    }
    if let Some(all) = get("LC_ALL") {
        if !all.is_empty() {
            let b = all.split('.').next().unwrap_or(all);
            if !locale_available(b, compiled, generated) {
                f.push(format!(
                    "LC_ALL={all} overrides everything but locale unavailable"
                ));
            }
        }
    }
    f
}

/// Detect likely region from LANG (e.g. en_IN -> India).
pub fn region_hint(lang: &str) -> Option<&'static str> {
    let l = lang.to_uppercase();
    Some(match l.as_str() {
        l if l.starts_with("EN_IN") => "India",
        l if l.starts_with("EN_US") => "United States",
        l if l.starts_with("DE_DE") => "Germany",
        l if l.starts_with("FR_FR") => "France",
        l if l.starts_with("JA_JP") => "Japan",
        l if l.starts_with("ZH_CN") => "China",
        l if l.starts_with("ES_ES") => "Spain",
        l if l.starts_with("IT_IT") => "Italy",
        l if l.starts_with("PT_BR") => "Brazil",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_locale_out() {
        let v = parse_locale("LANG=en_IN\nLC_TIME=\"en_IN\"\nLC_ALL=\n");
        assert_eq!(v[0].value, "en_IN");
        assert_eq!(v[2].value, "");
    }

    #[test]
    fn locale_gen_parse() {
        let v = parse_locale_gen("# en_US.UTF-8 UTF-8\nen_IN.UTF-8 UTF-8\n");
        assert_eq!(v, vec!["en_IN.UTF-8"]);
    }

    #[test]
    fn locale_a_norm() {
        let v = parse_locale_a("en_IN.utf8\nC.UTF-8\nPOSIX\n");
        assert!(v.contains(&"en_IN".to_string()));
        assert!(v.contains(&"C".to_string()));
        assert!(!v.iter().any(|x| x == "POSIX"));
    }

    #[test]
    fn findings_unavailable() {
        let s = vec![
            LocaleSetting {
                category: "LANG".into(),
                value: "en_IN".into(),
            },
            LocaleSetting {
                category: "LC_TIME".into(),
                value: "xx_YY".into(),
            },
        ];
        let f = findings(&s, &["en_IN".into()], &[]);
        assert!(f.iter().any(|x| x.contains("LC_TIME")));
    }

    #[test]
    fn findings_language_short_ok() {
        let s = vec![
            LocaleSetting {
                category: "LANG".into(),
                value: "en_IN".into(),
            },
            LocaleSetting {
                category: "LANGUAGE".into(),
                value: "en_IN:en".into(),
            },
        ];
        let f = findings(&s, &["en_IN".into()], &[]);
        assert!(f.is_empty());
    }

    #[test]
    fn region_hint_test() {
        assert_eq!(region_hint("en_IN.UTF-8"), Some("India"));
        assert_eq!(region_hint("fr_FR"), Some("France"));
        assert_eq!(region_hint("tlh"), None);
    }
}
