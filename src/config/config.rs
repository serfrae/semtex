use {
    crate::error::Result,
    serde::Deserialize,
    std::{fs::File, io::Read},
    toml,
};

#[derive(Debug, Deserialize)]
pub struct Config {
    pub bot: BotConfig,
    pub solana: SolanaConfig
}

#[derive(Debug, Deserialize)]
pub struct BotConfig {
    pub webhook_url: String,
    pub telegram_token: String,
}

#[derive(Debug, Deserialize)]
pub struct SolanaConfig {
    pub rpc_url: String,
    pub wallet: String,
}

pub fn load_config(file_path: &str) -> Result<Config> {
    let mut file = File::open(file_path)?;
    let mut contents = String::new();
    let _ = file.read_to_string(&mut contents)?;

    let config: Config = toml::de::from_str(&contents)?;

    Ok(config)
}

