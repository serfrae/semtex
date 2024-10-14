use {
    super::Processable,
    crate::types::Protocol,
    solana_client::rpc_response::{Response, RpcLogsResponse},
    solana_sdk::signature::Signature,
    std::str::FromStr,
};

impl Processable for Response<RpcLogsResponse> {
    type Output = (Protocol, Signature, i64);

    fn process(&self) -> Option<Self::Output> {
        let span = tracing::span!(tracing::Level::INFO, "process");
        let _guard = span.enter();
        let (p, log) = identify_protocol(&self.value)?;
        tracing::info!("{:?}: Create Pool, Tx: {:?}", p, log.signature);
        let now = chrono::Utc::now().timestamp();

        Some((p, Signature::from_str(&log.signature).ok()?, now))
    }
}

fn identify_protocol(log: &RpcLogsResponse) -> Option<(Protocol, RpcLogsResponse)> {
    for (i, entry) in log.logs.iter().enumerate() {
        let protocol = match entry.as_str() {
            p if p.contains(Protocol::Raydium.into_str()) => {
                tracing::debug!("Raydium");
                Protocol::Raydium.match_pool_log(&log.logs[i + 1])?
            }
            p if p.contains(Protocol::PumpFun.into_str()) => {
                tracing::debug!("PumpFun");
                Protocol::PumpFun.match_pool_log(&log.logs[i + 1])?
            }
            p if p.contains(Protocol::Moonshot.into_str()) => {
                tracing::debug!("Moonshot");
                Protocol::Moonshot.match_pool_log(&log.logs[i + 1])?
            }
            p if p.contains(Protocol::Fluxbeam.into_str()) => {
                tracing::debug!("Fluxbeam");
                Protocol::Fluxbeam.match_pool_log(&log.logs[i + 1])?
            }
            p if p.contains(Protocol::Meteora.into_str()) => {
                tracing::debug!("Meteora");
                Protocol::Meteora.match_pool_log(&log.logs[i + 1])?
            }
            _ => continue,
        };
        return Some((protocol, log.clone()));
    }
    None
}
