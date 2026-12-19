use std::process::Command;

fn git_value(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (!value.is_empty()).then_some(value)
}

fn safe_cargo_value(value: &str) -> String {
    value.chars().map(|c| {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' }
    }).collect()
}

fn main() {
    for name in ["GITHUB_SHA", "GITHUB_REF_NAME", "GITHUB_RUN_NUMBER", "GITHUB_RUN_ATTEMPT"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-changed=.git/HEAD");

    let commit = std::env::var("GITHUB_SHA")
        .ok()
        .filter(|sha| sha.len() >= 12 && sha.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|sha| sha.chars().take(12).collect::<String>())
        .or_else(|| git_value(&["rev-parse", "--short=12", "HEAD"]))
        .unwrap_or_else(|| "local".to_string());
    let branch = std::env::var("GITHUB_REF_NAME")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(|value| safe_cargo_value(&value))
        .or_else(|| git_value(&["branch", "--show-current"]).map(|value| safe_cargo_value(&value)))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "local".to_string());
    let run = match (std::env::var("GITHUB_RUN_NUMBER"), std::env::var("GITHUB_RUN_ATTEMPT")) {
        (Ok(number), Ok(attempt)) if !number.is_empty() && !attempt.is_empty() => {
            format!("{}.{}", safe_cargo_value(&number), safe_cargo_value(&attempt))
        }
        (Ok(number), _) if !number.is_empty() => safe_cargo_value(&number),
        _ => "local".to_string(),
    };
    println!("cargo:rustc-env=SHKARPET_BUILD_COMMIT={}", safe_cargo_value(&commit));
    println!("cargo:rustc-env=SHKARPET_BUILD_REF={branch}");
    println!("cargo:rustc-env=SHKARPET_BUILD_RUN={run}");

    // application icon (resource id 1 is what the window and taskbar use)
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/streamtube.rc");
        println!("cargo:rerun-if-changed=assets/streamtube.ico");
        println!("cargo:rerun-if-changed=assets/accent");
        println!("cargo:rerun-if-changed=assets/icons");
        let _ = embed_resource::compile("assets/streamtube.rc", embed_resource::NONE);
    }
}
