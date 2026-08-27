use crate::config::Config;
use std::path::Path;

mod config;

fn main() {
    let config =
        Config::from_file(Path::new("repo-sync.example.toml")).expect("Failed to load config");
    println!("cfg = {:#?}", config);
}
