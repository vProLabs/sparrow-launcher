//! Rule evaluation and argument expansion.

use super::types::{Rule, VersionArgument};
use std::collections::HashMap;

/// Platform facts used by Mojang's allow/disallow rules.
#[derive(Debug, Clone)]
pub struct RuleTarget {
    pub os_name: String,
    pub os_arch: String,
    pub features: HashMap<String, bool>,
}

impl RuleTarget {
    pub fn new(os_name: impl Into<String>, os_arch: impl Into<String>) -> Self {
        Self {
            os_name: os_name.into(),
            os_arch: os_arch.into(),
            // Vanilla defaults every feature off. A launcher may opt in to
            // specific features; Sparrow does not yet customise resolution.
            features: HashMap::new(),
        }
    }

    pub fn current() -> Self {
        let os_name = if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "osx"
        } else {
            "linux"
        };
        let arch = std::env::consts::ARCH;
        Self::new(os_name, arch)
    }

    pub fn feature(&self, name: &str) -> bool {
        self.features.get(name).copied().unwrap_or(false)
    }
}

/// Evaluate one rule list. An absent list allows the item. When rules are
/// present the default is deny and the last matching rule wins, matching the
/// vanilla launcher's ordering semantics.
pub fn rules_allow(rules: &[Rule], target: &RuleTarget) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule, target) {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

fn rule_matches(rule: &Rule, target: &RuleTarget) -> bool {
    if let Some(os) = &rule.os {
        if let Some(name) = &os.name {
            if name != &target.os_name {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            let matches = match arch.as_str() {
                "x86" => matches!(target.os_arch.as_str(), "x86" | "i386" | "i686"),
                other => other == target.os_arch,
            };
            if !matches {
                return false;
            }
        }
        // `os.version` is a regex over the OS release. It only appears for
        // Windows-specific tweaks; ignoring it is deterministic and safe.
    }
    if let Some(features) = &rule.features {
        for (name, expected) in features {
            if target.feature(name) != *expected {
                return false;
            }
        }
    }
    true
}

pub fn expand_arguments(arguments: &[VersionArgument], target: &RuleTarget) -> Vec<String> {
    let mut out = Vec::new();
    for argument in arguments {
        match argument {
            VersionArgument::Plain(value) => out.push(value.clone()),
            VersionArgument::Conditional { rules, value } => {
                if rules_allow(rules, target) {
                    out.extend(value.values().into_iter().map(str::to_string));
                }
            }
        }
    }
    out
}
