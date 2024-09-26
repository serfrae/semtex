use {
    super::Processable,
    //crate::error::Result,
    solana_client::rpc_response::{Response, RpcLogsResponse},
    //tracing::{error, info},
};

impl Processable for Response<RpcLogsResponse> {
    type Output = RpcLogsResponse;

    fn process(&self) -> Option<Self::Output> {
        let span = tracing::span!(tracing::Level::INFO, "process");
        let _guard = span.enter();
        let (p, sig) = identify_protocol(&self.value)?;
        tracing::info!("{}", p.into_str());
        Some(sig)
    }
}

enum Protocol {
    Raydium,
    PumpFun,
    Moonshot,
    Meteora,
    Fluxbeam,
}

impl Protocol {
    pub fn into_str(&self) -> &'static str {
        match self {
            Self::Raydium => "675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8",
            Self::PumpFun => "Program 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P invoke [1]",
            Self::Moonshot => "MoonCVVNZFSYkqNXP6bxHLPL6QQJiMagDL3qcqUQTrG",
            Self::Fluxbeam => "FLUXubRmkEi2q6K3Y9kBPg9248ggaZVsoSFhtJHSrm1X",
            Self::Meteora => "Eo7WjKq67rjJQSZxS6z3YkapzY3eMj6Xy8X5EQVn5UaB",
        }
    }

    pub fn match_pool_log(self, log: &String) -> Option<Self> {
        let predicate = match self {
            Self::Raydium => "initialize2",
            Self::PumpFun => "Create",
            Self::Moonshot => "TokenMint",
            Self::Fluxbeam => "INIT",
            Self::Meteora => todo!(),
        };

        log.find(predicate).is_some().then(|| self)
    }
}

fn identify_protocol(log: &RpcLogsResponse) -> Option<(Protocol, RpcLogsResponse)> {
    for (i, entry) in log.logs.iter().enumerate() {
        let protocol = match entry.as_str() {
            p if p == Protocol::Raydium.into_str() => {
                tracing::info!("Raydium");
                Protocol::Raydium.match_pool_log(&log.logs[i + 1])?
            }
            p if p == Protocol::PumpFun.into_str() => {
                tracing::info!("PumpFun");
                Protocol::PumpFun.match_pool_log(&log.logs[i + 1])?
            }
            p if p == Protocol::Moonshot.into_str() => {
                tracing::info!("Moonshot");
                Protocol::Moonshot.match_pool_log(&log.logs[i + 1])?
            }
            p if p == Protocol::Fluxbeam.into_str() => {
                tracing::info!("Fluxbeam");
                Protocol::Fluxbeam.match_pool_log(&log.logs[i + 1])?
            }
            p if p == Protocol::Meteora.into_str() => {
                tracing::info!("Meteora");
                Protocol::Meteora.match_pool_log(&log.logs[i + 1])?
            }
            _ => {
                continue
            }
        };
        return Some((protocol, log.clone()));
    }
    None
}
