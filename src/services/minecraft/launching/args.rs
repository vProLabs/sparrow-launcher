//! JVM and game argument assembly with placeholder substitution.

use crate::domain::errors::{AppError, AppResult};
use crate::services::minecraft::metadata::{expand_arguments, RuleTarget, VersionJson};

pub(crate) fn substitute(raw: &str, substitutions: &[(&str, &str)]) -> AppResult<String> {
    let mut out = raw.to_string();
    for (placeholder, value) in substitutions {
        if out.contains(placeholder) {
            out = out.replace(placeholder, value);
        }
    }
    if out.contains("${") {
        return Err(AppError::Launch(format!(
            "unsupported version argument placeholder: {raw}"
        )));
    }
    Ok(out)
}

pub(crate) fn ensure_pair(args: &mut Vec<String>, flag: &str, value: &str) {
    if !args.iter().any(|a| a == flag) {
        args.push(flag.to_string());
        args.push(value.to_string());
    }
}

/// Remove a flag and its following value. Used to guarantee exactly one
/// `-cp` pair even when user JVM arguments supplied one.
pub(crate) fn strip_flag(args: &mut Vec<String>, flag: &str) {
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag {
            args.remove(i);
            if i < args.len() && !args[i].starts_with('-') {
                args.remove(i);
            }
        } else {
            i += 1;
        }
    }
}

pub fn classpath_separator() -> &'static str {
    if cfg!(target_os = "windows") {
        ";"
    } else {
        ":"
    }
}

pub(crate) fn build_jvm_args(
    instance_jvm: &[String],
    version: &VersionJson,
    substitutions: &[(&str, &str)],
    target: &RuleTarget,
    natives: &str,
    classpath: &str,
) -> AppResult<Vec<String>> {
    let mut jvm_args: Vec<String> = if instance_jvm.is_empty() {
        vec!["-Xmx2G".to_string()]
    } else {
        instance_jvm.to_vec()
    };
    if let Some(arguments) = &version.arguments {
        for raw in expand_arguments(&arguments.jvm, target) {
            jvm_args.push(substitute(&raw, substitutions)?);
        }
    }
    if let Some(logging) = &version.logging {
        if !logging.client.argument.trim().is_empty() {
            jvm_args.push(substitute(&logging.client.argument, substitutions)?);
        }
    }
    // Exactly one library path and one classpath must reach the JVM. Version
    // arguments and user arguments may both mention them.
    strip_flag(&mut jvm_args, "-cp");
    strip_flag(&mut jvm_args, "-classpath");
    jvm_args.retain(|a| !a.starts_with("-Djava.library.path="));
    jvm_args.push(format!("-Djava.library.path={natives}"));
    jvm_args.push("-cp".into());
    jvm_args.push(classpath.to_string());
    jvm_args.push(version.main_class.clone());
    Ok(jvm_args)
}

pub(crate) fn build_game_args(
    version: &VersionJson,
    substitutions: &[(&str, &str)],
    target: &RuleTarget,
) -> AppResult<Vec<String>> {
    let mut game_args: Vec<String> = Vec::new();
    if let Some(arguments) = &version.arguments {
        for raw in expand_arguments(&arguments.game, target) {
            game_args.push(substitute(&raw, substitutions)?);
        }
    } else if let Some(legacy) = &version.minecraft_arguments {
        for raw in legacy.split_whitespace() {
            game_args.push(substitute(raw, substitutions)?);
        }
    }
    Ok(game_args)
}
