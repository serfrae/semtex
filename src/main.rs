use {
    semtex::{
        client::RpcManager,
        config::{load_config, ClientConfig, Config},
        error::Result,
        position_manager::PositionManager,
        processor::ProcessingManager,
        telegram::TelegramBot,
        types::{ProtocolAccounts, Protocol},
        ws::WsManager,
    },
    solana_client::pubsub_client::LogsSubscription,
    solana_rpc_client_api::response::{Response, RpcLogsResponse},
    solana_sdk::signature::Signature,
    std::sync::{Arc, RwLock},
    tracing::{info, span, Level},
};

#[tokio::main]
async fn main() -> Result<()> {
    // Start logging
    tracing_subscriber::fmt::init();
    let span = span!(Level::INFO, "main");
    let _guard = span.enter();
    info!("Starting bot...");

    info!("Getting config...");
    let config: Config = load_config()?;
    let trade_flag = Arc::new(RwLock::new(false));
    let busy_flag = Arc::new(RwLock::new(0u8));
    let trade_duration = config.trade.duration;
    let trade_percent = config.trade.trade_percent;
    let solana_config_clone = config.solana.clone();
    let client_config = ClientConfig {
        id: None,
        rpc_url: solana_config_clone.rpc_url,
        api_key: solana_config_clone.api_key,
        target: None,
    };

    info!("Creating teloxide bot...");
    let telegram_bot = TelegramBot::new(config.bot, client_config.clone(), Arc::clone(&trade_flag));

    let (ws_tx, ws_rx) = crossbeam_channel::unbounded::<Response<RpcLogsResponse>>();
    let (proc_tx, proc_rx) = crossbeam_channel::unbounded::<(Protocol, Signature)>();
    let (rpc_pool_tx, rpc_pool_rx) = crossbeam_channel::unbounded::<(i64, ProtocolAccounts)>();

    info!("Creating solana pubsub client...");
    let mut ws_manager = WsManager::<LogsSubscription>::new(config.solana, ws_tx);
    let mut proc_manager =
        ProcessingManager::<Response<RpcLogsResponse>>::new(ws_rx, proc_tx, 5, busy_flag.clone());
    let mut rpc_transaction_manager = RpcManager::<(Protocol, Signature)>::new(
        client_config.clone(),
        proc_rx,
        rpc_pool_tx,
        2,
        trade_flag.clone(),
        busy_flag,
    );
    let position_manager =
        PositionManager::<ProtocolAccounts>::new(client_config, rpc_pool_rx, trade_duration);

    info!("Running data retrieval...");
    let _ws_handle = tokio::spawn(async move { ws_manager.run().await });

    info!("Running processors...");
    let _proc_handle = tokio::spawn(async move { proc_manager.run().await });

    info!("Running rpc clients...");
    let _rpc_handle = tokio::spawn(async move { rpc_transaction_manager.run().await });

    let _position_handle = tokio::spawn(async move { position_manager.run().await });

    info!("Running telegram bot...");
    let _bot_handle = tokio::spawn(async move { telegram_bot.run().await });

    tokio::signal::ctrl_c().await?;

    Ok(())
}
