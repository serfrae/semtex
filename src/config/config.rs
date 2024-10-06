use {
    super::utils::get_folder,
    crate::error::Result,
    serde::Deserialize,
    std::{fs::File, io::Read},
    toml,
};

#[derive(Debug, Deserialize)]
pub struct Config {
    pub bot: BotConfig,
    pub solana: SolanaConfig,
    pub wallets: WalletConfig,
    pub trade: TradeConfig,
}

#[derive(Debug, Deserialize)]
pub struct TradeConfig {
    pub duration: i64,
    pub trade_percent: u64,
}

#[derive(Debug, Deserialize)]
pub struct BotConfig {
    pub webhook_url: String,
    pub telegram_token: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SolanaConfig {
    pub rpc_url: String,
    pub api_key: String,
    pub dex_keys: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct WalletConfig {
    pub wallet_a: String,
    pub wallet_b: String,
}

pub fn load_config() -> Result<Config> {
    let file_path = get_folder()?.join("Config.toml");
    let mut file = File::open(file_path)?;
    let mut contents = String::new();
    let _ = file.read_to_string(&mut contents)?;

    let config: Config = toml::de::from_str(&contents)?;

    Ok(config)
}

#[derive(Clone, Debug)]
pub struct ClientConfig {
    pub id: Option<u8>,
    pub rpc_url: String,
    pub api_key: String,
    pub target: Option<String>,
}

impl ClientConfig {
    pub fn get_ws_url(&self) -> String {
        if !self.api_key.is_empty() {
            format!("wss://{}/?api-key={}", self.rpc_url, self.api_key)
        } else {
            format!("wss://{}/", self.rpc_url)
        }
    }

    pub fn get_url(&self) -> String {
        if !self.api_key.is_empty() {
            format!("https://{}/?api-key={}", self.rpc_url, self.api_key)
        } else {
            format!("https://{}/", self.rpc_url)
        }
    }
}
