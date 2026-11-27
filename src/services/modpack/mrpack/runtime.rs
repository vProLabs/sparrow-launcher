use crate::domain::errors::{AppError, AppResult};
use crate::domain::game::LoaderKind;
use std::borrow::Borrow;
use std::collections::HashMap;

use super::types::ResolvedRuntime;

/// Map dependencies to a Sparrow runtime. Accepts the index itself or the raw
/// map. Unknown keys only warn (forward compat); a missing `minecraft` key
/// or conflicting loaders fail. Quilt resolves to vanilla with
/// `quilt_present` set.
pub fn resolve_runtime(
    dependencies: &impl Borrow<HashMap<String, String>>,
) -> AppResult<ResolvedRuntime> {
    let dependencies: &HashMap<String, String> = dependencies.borrow();
    let minecraft_version = dependencies
        .get("minecraft")
        .cloned()
        .filter(|version| !version.trim().is_empty())
        .ok_or_else(|| {
            AppError::Integrity("mrpack index is missing the minecraft dependency".to_string())
        })?;
    let mut warnings = Vec::new();
    for key in dependencies.keys() {
        if !matches!(
            key.as_str(),
            "minecraft" | "fabric-loader" | "forge" | "neoforge" | "neo-forge" | "quilt-loader"
        ) {
            warnings.push(format!("unknown dependency {key:?}, ignoring"));
        }
    }
    let fabric = dependencies.get("fabric-loader");
    let forge = dependencies.get("forge");
    let neoforge = dependencies
        .get("neoforge")
        .or_else(|| dependencies.get("neo-forge"));
    if let (Some(first), Some(second)) =
        (dependencies.get("neoforge"), dependencies.get("neo-forge"))
    {
        if first != second {
            warnings.push(format!(
                "conflicting neoforge ({first}) and neo-forge ({second}) versions, using neoforge"
            ));
        }
    }
    let quilt = dependencies.get("quilt-loader");
    let mut loaders: Vec<(LoaderKind, &String)> = Vec::new();
    if let Some(version) = fabric {
        loaders.push((LoaderKind::Fabric, version));
    }
    if let Some(version) = forge {
        loaders.push((LoaderKind::Forge, version));
    }
    if let Some(version) = neoforge {
        loaders.push((LoaderKind::NeoForge, version));
    }
    if loaders.len() > 1 || (quilt.is_some() && !loaders.is_empty()) {
        let mut kinds: Vec<&str> = loaders.iter().map(|(kind, _)| kind.as_str()).collect();
        if quilt.is_some() {
            kinds.push("quilt-loader");
        }
        return Err(AppError::Integrity(format!(
            "conflicting loaders in pack dependencies: {}",
            kinds.join(", ")
        )));
    }
    if let Some((loader, version)) = loaders.pop() {
        return Ok(ResolvedRuntime {
            minecraft_version: minecraft_version.clone(),
            mc_version: minecraft_version,
            loader,
            loader_version: Some(version.clone()),
            quilt_present: false,
            warnings,
        });
    }
    if quilt.is_some() {
        warnings.push(
            "pack needs quilt-loader, which Sparrow cannot install; continuing with vanilla plus pack files"
                .to_string(),
        );
        return Ok(ResolvedRuntime {
            minecraft_version: minecraft_version.clone(),
            mc_version: minecraft_version,
            loader: LoaderKind::Vanilla,
            loader_version: None,
            quilt_present: true,
            warnings,
        });
    }
    Ok(ResolvedRuntime {
        minecraft_version: minecraft_version.clone(),
        mc_version: minecraft_version,
        loader: LoaderKind::Vanilla,
        loader_version: None,
        quilt_present: false,
        warnings,
    })
}
