use crate::config::Config;

mod config;

fn main() {
    let config = Config::from_file("repo-sync.example.toml").expect("Failed to load config");
    println!("cfg = {:#?}", config);
}
