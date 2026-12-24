use anyhow::{bail, Context, Result};
use globset::{GlobBuilder, GlobMatcher};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use std::{fs, path};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadRule {
    pub priority: i32,
    pub pattern: String,
    pub ordinal: usize,
}

#[derive(Debug, Clone)]
pub struct CompiledRule {
    pub rule: LoadRule,
    matcher: GlobMatcher,
}

#[derive(Debug, Clone)]
pub struct CompiledResourceConfig {
    rules: Vec<CompiledRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceConfig {
    pub source: Option<PathBuf>,
    pub rules: Vec<LoadRule>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct LoadPlacement {
    pub priority: i32,
    pub rule_ordinal: usize,
}

impl ResourceConfig {
    pub fn load(path: Option<&Path>) -> Result<Self> {
        match path {
            Some(path) if path.exists() => {
                let text = fs::read_to_string(path)
                    .with_context(|| format!("read Resource.cfg: {}", path.display()))?;
                let rules = parse_rules(&text)
                    .with_context(|| format!("parse Resource.cfg: {}", path.display()))?;
                if rules.is_empty() {
                    bail!(
                        "Resource.cfg exists but contains no valid PackedFile rules: {}. Refusing to invent default package discovery rules.",
                        path.display()
                    );
                }
                Ok(Self {
                    source: Some(path.to_path_buf()),
                    rules,
                })
            }
            Some(path) => bail!("Resource.cfg does not exist: {}", path.display()),
            None => Ok(Self {
                source: None,
                rules: default_rules(),
            }),
        }
    }

    pub fn compile(&self) -> Result<CompiledResourceConfig> {
        let rules = self
            .rules
            .iter()
            .cloned()
            .map(|rule| {
                let normalized = normalize_pattern(&rule.pattern)?;
                let matcher = GlobBuilder::new(&normalized)
                    .case_insensitive(true)
                    .literal_separator(true)
                    .build()
                    .with_context(|| format!("compile Resource.cfg pattern {}", rule.pattern))?
                    .compile_matcher();
                Ok(CompiledRule { rule, matcher })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(CompiledResourceConfig { rules })
    }

    pub fn placement_for(&self, relative: &Path) -> Result<Option<LoadPlacement>> {
        self.compile()?.placement_for(relative)
    }
}

impl CompiledResourceConfig {
    pub fn placement_for(&self, relative: &Path) -> Result<Option<LoadPlacement>> {
        let slash = relative.to_string_lossy().replace('\\', "/");
        let matches = self
            .rules
            .iter()
            .filter(|compiled| compiled.matcher.is_match(&slash))
            .collect::<Vec<_>>();
        match matches.as_slice() {
            [] => Ok(None),
            [compiled] => Ok(Some(LoadPlacement {
                priority: compiled.rule.priority,
                rule_ordinal: compiled.rule.ordinal,
            })),
            _ => {
                let rules = matches
                    .iter()
                    .map(|compiled| {
                        format!(
                            "#{} Priority {} PackedFile {}",
                            compiled.rule.ordinal, compiled.rule.priority, compiled.rule.pattern
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                bail!(
                    "package path matches multiple Resource.cfg rules and its exact repeated-load precedence cannot be proven safely: {slash} ({rules})"
                )
            }
        }
    }
}

fn parse_rules(text: &str) -> Result<Vec<LoadRule>> {
    let mut priority = 500i32;
    let mut rules = Vec::new();
    for (line_number, raw) in text.lines().enumerate() {
        let line = strip_inline_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(command) = parts.next() else {
            continue;
        };
        if command.eq_ignore_ascii_case("Priority") {
            let Some(raw_value) = parts.next() else {
                bail!(
                    "line {}: Priority requires an integer value",
                    line_number + 1
                );
            };
            if parts.next().is_some() {
                bail!(
                    "line {}: Priority has unexpected extra tokens",
                    line_number + 1
                );
            }
            priority = raw_value.parse::<i32>().with_context(|| {
                format!(
                    "line {}: invalid Priority value {raw_value}",
                    line_number + 1
                )
            })?;
        } else if command.eq_ignore_ascii_case("PackedFile") {
            let pattern = parts.collect::<Vec<_>>().join(" ");
            if pattern.is_empty() {
                bail!("line {}: PackedFile requires a pattern", line_number + 1);
            }
            normalize_pattern(&pattern)
                .with_context(|| format!("line {}: unsafe PackedFile pattern", line_number + 1))?;
            rules.push(LoadRule {
                priority,
                pattern,
                ordinal: rules.len(),
            });
        } else {
            bail!(
                "line {}: unsupported Resource.cfg directive '{command}'. Refusing to guess how it changes TS4 package discovery.",
                line_number + 1
            );
        }
    }
    Ok(rules)
}

fn strip_inline_comment(line: &str) -> &str {
    let hash = line.find('#');
    let semicolon = line.find(';');
    match (hash, semicolon) {
        (Some(a), Some(b)) => &line[..a.min(b)],
        (Some(index), None) | (None, Some(index)) => &line[..index],
        (None, None) => line,
    }
}

fn default_rules() -> Vec<LoadRule> {
    (0..=5)
        .map(|depth| {
            let pattern = if depth == 0 {
                "*.package".to_string()
            } else {
                format!("{}*.package", "*/".repeat(depth))
            };
            LoadRule {
                priority: 500,
                pattern,
                ordinal: depth,
            }
        })
        .collect()
}

fn normalize_pattern(pattern: &str) -> Result<String> {
    let normalized = pattern.replace('\\', "/");
    let normalized = normalized.trim_start_matches("./").trim();
    if normalized.is_empty() {
        bail!("empty PackedFile pattern");
    }
    // Path prefix parsing is host-specific, but this config is for the
    // Windows game. Reject both absolute and drive-relative Windows paths
    // identically when inspecting a config on Linux or another host.
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        if bytes.get(2) == Some(&b'/') {
            bail!("absolute PackedFile patterns are not supported");
        }
        bail!("PackedFile pattern escapes the Mods root");
    }
    if normalized.starts_with('/') || path::Path::new(normalized).is_absolute() {
        bail!("absolute PackedFile patterns are not supported");
    }
    if path::Path::new(normalized).components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        bail!("PackedFile pattern escapes the Mods root");
    }
    Ok(normalized.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_style_config() -> Result<()> {
        let cfg = ResourceConfig {
            source: None,
            rules: parse_rules("Priority 500\nPackedFile *.package\nPackedFile */*.package\n")?,
        };
        assert!(cfg.placement_for(Path::new("a.package"))?.is_some());
        assert!(cfg.placement_for(Path::new("Folder/a.package"))?.is_some());
        assert!(cfg.placement_for(Path::new("A/B/a.package"))?.is_none());
        Ok(())
    }

    #[test]
    fn rejects_unknown_directive_and_empty_explicit_config() {
        assert!(parse_rules("DirectoryFiles Mods autoupdate").is_err());
        assert!(parse_rules("# comments only\n").unwrap().is_empty());
    }

    #[test]
    fn rejects_windows_drive_prefixes_on_every_host() {
        // This configuration governs The Sims 4 on Windows, even when
        // source-only/differential qualification runs on a Unix host.
        for pattern in [
            "C:/Mods/*.package",
            r"D:\Mods\*.package",
            "e:Mods/*.package",
            "./F:/Mods/*.package",
            r".\g:Mods\*.package",
        ] {
            assert!(
                parse_rules(&format!("PackedFile {pattern}\n")).is_err(),
                "Windows drive-prefixed pattern was accepted: {pattern}"
            );
            assert!(
                normalize_pattern(pattern).is_err(),
                "direct rule validation accepted: {pattern}"
            );
        }
        assert_eq!(
            normalize_pattern("./Mods/*.package").unwrap(),
            "Mods/*.package"
        );
        assert_eq!(
            normalize_pattern(r"Mods\Nested\*.package").unwrap(),
            "Mods/Nested/*.package"
        );
        let cfg = ResourceConfig {
            source: None,
            rules: parse_rules(
                "Priority 700\nPackedFile Mods/*.package\nPriority 200\nPackedFile *.package\n",
            )
            .unwrap(),
        };
        let placement = cfg
            .placement_for(Path::new("mods/example.package"))
            .unwrap()
            .unwrap();
        assert_eq!(placement.priority, 700);
        assert_eq!(placement.rule_ordinal, 0);
        assert_eq!(
            cfg.placement_for(Path::new("root.package"))
                .unwrap()
                .unwrap()
                .priority,
            200
        );
    }

    #[test]
    fn rejects_overlapping_rules_for_an_existing_package() -> Result<()> {
        let cfg = ResourceConfig {
            source: None,
            rules: parse_rules("PackedFile */*.package\nPackedFile Mods/*.package\n")?,
        };
        assert!(cfg.placement_for(Path::new("Mods/a.package")).is_err());
        Ok(())
    }

    #[test]
    fn supports_inline_comments_without_extending_the_glob() -> Result<()> {
        let rules = parse_rules("Priority 500 ; normal\nPackedFile *.package # root\n")?;
        assert_eq!(rules[0].pattern, "*.package");
        Ok(())
    }
}
