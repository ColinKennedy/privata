use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};
#[derive(Default)]
pub struct Config {
    pub generated: HashSet<PathBuf>,
    pub allow: HashMap<String, Option<HashSet<String>>>,
}
#[must_use]
pub fn identifier(s: &str) -> bool {
    s.split('.').all(|part| {
        !part.is_empty()
            && part
                .chars()
                .enumerate()
                .all(|(i, c)| c == '_' || c.is_alphabetic() || (i > 0 && c.is_numeric()))
    })
}
impl Config {
    /// Load the project's privacy rules and generated file paths.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid TOML or invalid Privata settings.
    pub fn load(root: &Path) -> Result<Self, String> {
        let mut config = Self::default();
        let path = root.join("pyproject.toml");
        if !path.exists() {
            return Ok(config);
        }
        let data = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())?
            .parse::<toml::Table>()
            .map_err(|e| format!("invalid pyproject.toml: {e}"))?;
        let Some(tool) = data.get("tool") else {
            return Ok(config);
        };
        let mut generated = |base: &Path, path: Option<&toml::Value>| {
            if let Some(p) = path.and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                let path = base.join(p);
                config
                    .generated
                    .insert(dunce::canonicalize(&path).unwrap_or(path));
            }
        };
        if let Some(scm) = tool.get("setuptools_scm") {
            generated(root, scm.get("version_file"));
            generated(
                &root.join(scm.get("root").and_then(|v| v.as_str()).unwrap_or("")),
                scm.get("write_to"),
            );
        }
        generated(
            root,
            tool.get("versioningit")
                .and_then(|v| v.get("write"))
                .and_then(|v| v.get("file")),
        );
        if let Some(build) = tool.get("hatch").and_then(|v| v.get("build")) {
            for target in std::iter::once(build).chain(
                build
                    .get("targets")
                    .and_then(|v| v.as_table())
                    .into_iter()
                    .flat_map(|t| t.values()),
            ) {
                generated(
                    root,
                    target
                        .get("hooks")
                        .and_then(|v| v.get("vcs"))
                        .and_then(|v| v.get("version-file")),
                );
            }
        }
        let Some(table) = tool.get("privata") else {
            return Ok(config);
        };
        let table = table.as_table().ok_or("[tool.privata] must be a table")?;
        let unknown: Vec<_> = table
            .keys()
            .filter(|k| k.as_str() != "allow-reexports")
            .cloned()
            .collect();
        if !unknown.is_empty() {
            return Err(format!(
                "[tool.privata] unknown keys: {}; supported: allow-reexports",
                unknown.join(", ")
            ));
        }
        if let Some(raw) = table.get("allow-reexports") {
            for (k, v) in raw
                .as_table()
                .ok_or("[tool.privata.allow-reexports] must be a table")?
            {
                if !identifier(k) {
                    return Err(format!(
                        "[tool.privata.allow-reexports] invalid module name: '{k}'"
                    ));
                }
                let names = if v.as_str() == Some("*") {
                    None
                } else {
                    let invalid = || {
                        format!(
                        "[tool.privata.allow-reexports] '{k}' must be '*' or a list of non-empty names"
                    )
                    };
                    let entries = v.as_array().ok_or_else(invalid)?;
                    let mut names = HashSet::new();
                    for entry in entries {
                        let name = entry
                            .as_str()
                            .filter(|n| !n.is_empty())
                            .ok_or_else(invalid)?;
                        names.insert(name.to_owned());
                    }
                    Some(names)
                };
                config.allow.insert(k.clone(), names);
            }
        }
        Ok(config)
    }
}
