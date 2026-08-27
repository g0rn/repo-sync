use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq)]
pub struct Config {
    pub schema: Option<String>,

    #[serde(default, flatten)]
    pub categories: BTreeMap<String, Category>,
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Category {
    #[serde(default, flatten)]
    pub sub: BTreeMap<String, Category>,

    #[serde(default)]
    pub repos: Vec<Repo>,
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Repo {
    pub url: String,
    pub folder: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("config file is missing or unreadable: {path}")]
    Io { path: PathBuf, source: io::Error },

    #[error(transparent)]
    Toml(#[from] toml::de::Error),

    #[error("config file is missing the required `schema` field")]
    MissingSchema,

    #[error("schema {schema} is not supported")]
    InvalidSchema { schema: String },
}

impl Config {
    pub fn from_str(s: &str) -> Result<Self, ConfigError> {
        let mut cfg: Config = toml::from_str(s)?;

        let schema = cfg.schema.take().ok_or(ConfigError::MissingSchema)?;
        const SUPPORTED_SCHEMAS: [&str; 1] = ["v1"];
        if !SUPPORTED_SCHEMAS.contains(&schema.as_str()) {
            return Err(ConfigError::InvalidSchema { schema });
        }

        cfg.schema = Some(schema);
        Ok(cfg)
    }

    pub fn from_file(path: &Path) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path).map_err(|e| ConfigError::Io {
            path: path.to_path_buf(),
            source: e,
        })?;

        Ok(Self::from_str(&content)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_from_str_noschema() {
        let toml_str = r#"
            [monorepos]
            repos = [{ url = "qwe" }]
        "#;

        let err = Config::from_str(toml_str).unwrap_err();
        assert!(matches!(err, ConfigError::MissingSchema));
    }

    #[test]
    fn config_from_str_invalid_schema() {
        let toml_str = r#"
            schema = "pew-pew"
            [monorepos]
            repos = [{ url = "qwe" }]
        "#;

        let err = Config::from_str(toml_str).unwrap_err();
        assert!(matches!(err, ConfigError::InvalidSchema { .. }));
    }

    #[test]
    fn config_from_str_minimal() {
        let toml_str = r#"
            schema = "v1"
        "#;

        let c = Config::from_str(toml_str).unwrap();
        assert_eq!(c.schema.as_deref(), Some("v1"));
        assert_eq!(c.categories.len(), 0);
    }

    #[test]
    fn config_from_str_with_categories() {
        let toml_str = r#"
            schema = "v1"

            [monorepos]
            repos = [{ url = "git@github.com:foo/bar.git" }]
        "#;

        let c = Config::from_str(toml_str).unwrap();
        assert_eq!(c.schema.as_deref(), Some("v1"));

        let mr = c
            .categories
            .get("monorepos")
            .expect("monorepos category should exist");
        assert_eq!(mr.repos.len(), 1);

        let repo = &mr.repos[0];
        assert_eq!(repo.url, "git@github.com:foo/bar.git");
        assert_eq!(repo.folder, None);
    }

    #[test]
    fn config_from_str_subcategories() {
        let toml_str = r#"
            schema = "v1"

            [monorepos]
            repos = [{ url = "git@github.com:foo/bar.git" }]

            [monorepos.subcat]
            repos = [{ url = "git@pewpew" }, { url = "git@pewpew2" }, { url = "git@pewpew3", folder = "qwe"}]
        "#;

        let c = Config::from_str(toml_str).unwrap();
        assert_eq!(c.schema.as_deref(), Some("v1"));

        let mr = c
            .categories
            .get("monorepos")
            .expect("monorepos category should exist");

        let subcat = mr.sub.get("subcat").expect("subcat should exist");
        assert_eq!(subcat.repos.len(), 3);
        assert_eq!(subcat.repos[0].url, "git@pewpew");
        assert_eq!(subcat.repos[0].folder, None);
        assert_eq!(subcat.repos[1].url, "git@pewpew2");
        assert_eq!(subcat.repos[1].folder, None);
        assert_eq!(subcat.repos[2].url, "git@pewpew3");
        assert_eq!(subcat.repos[2].folder, Some("qwe".to_string()));
    }

    #[test]
    fn config_from_str_indirect_sub() {
        let toml_str = r#"
            schema = "v1"

            [monorepos.subcat]
            repos = [{ url = "git@pewpew" }, { url = "qwe" }]

            [monorepos.subcat.subsub]
            repos = [{ url = "git@pewpew2" }, { url = "qwe2" }]
        "#;

        let c = Config::from_str(toml_str).unwrap();

        let mr = c
            .categories
            .get("monorepos")
            .expect("monorepos category should exist");

        let subcat = mr.sub.get("subcat").expect("subcat should exist");
        assert_eq!(subcat.repos.len(), 2);

        let subsub = subcat.sub.get("subsub").expect("subsub should exist");
        assert_eq!(subsub.repos.len(), 2);
    }

    #[test]
    fn config_from_str_example_file() {
        let toml_str = include_str!("../repo-sync.example.toml");

        let c = Config::from_str(toml_str).unwrap();
        assert_eq!(c.schema.as_deref(), Some("v1"));
        assert_ne!(c.categories.len(), 0);

        c.categories
            .get("monorepos")
            .expect("monorepos category should exist");

        c.categories
            .get("libraries")
            .expect("libraries category should exist");
    }
}
