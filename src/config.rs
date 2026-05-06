use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq)]
pub struct Config {
    pub schema: String,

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

impl Config {
    pub fn from_str(s: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(s)
    }

    pub fn from_file(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;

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
        assert!(err.to_string().contains("missing field `schema`"));
    }

    #[test]
    fn config_from_str_minimal() {
        let toml_str = r#"
            schema = "v1"
        "#;

        let c = Config::from_str(toml_str).unwrap();
        assert_eq!(c.schema, "v1");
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
        assert_eq!(c.schema, "v1");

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
        assert_eq!(c.schema, "v1");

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
        assert_eq!(c.schema, "v1");
        assert_ne!(c.categories.len(), 0);

        c.categories
            .get("monorepos")
            .expect("monorepos category should exist");

        c.categories
            .get("libraries")
            .expect("libraries category should exist");
    }
}
