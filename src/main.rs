#![forbid(unsafe_code)]
use regional_format_management::*;

fn main() {
    let locale_out = std::process::Command::new("locale")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let settings = parse_locale(&locale_out);
    let compiled = std::process::Command::new("locale")
        .arg("-a")
        .output()
        .ok()
        .map(|o| parse_locale_a(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default();
    let generated = std::fs::read_to_string("/etc/locale.gen")
        .map(|t| parse_locale_gen(&t))
        .unwrap_or_default();
    println!("compiled locales: {}", compiled.len());
    println!("locale.gen entries: {}", generated.len());
    for s in settings.iter().take(4) {
        println!("  {}={}", s.category, s.value);
    }
    if let Some(lang) = settings
        .iter()
        .find(|s| s.category == "LANG")
        .map(|s| s.value.as_str())
    {
        if let Some(r) = region_hint(lang) {
            println!("region hint: {r}");
        }
    }
    let f = findings(&settings, &compiled, &generated);
    if f.is_empty() {
        println!("findings: none");
    }
    for x in f {
        println!("finding: {x}");
    }
}
