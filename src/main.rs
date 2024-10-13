use {
    semtex::{
        client::RpcManager,
        config::{load_config, ClientConfig, Config},
        error::Result,
        position_manager::{PositionManager, PositionManagerFlag},
        processor::ProcessingManager,
        telegram::TelegramBot,
        types::{Protocol, ProtocolAccounts},
        ws::WsManager,
    },
    solana_client::pubsub_client::LogsSubscription,
    solana_rpc_client_api::response::{Response, RpcLogsResponse},
    solana_sdk::signature::Signature,
    std::sync::{atomic::AtomicBool, Arc, RwLock},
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
    let (pos_tx, pos_rx) = tokio::sync::mpsc::channel::<PositionManagerFlag>(1);

    info!("Creating teloxide bot...");
    let telegram_bot = TelegramBot::new(
        config.bot,
        client_config.clone(),
        Arc::clone(&trade_flag),
        pos_tx,
    );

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
    let mut position_manager = PositionManager::<ProtocolAccounts>::new(
        client_config,
        rpc_pool_rx,
        trade_duration,
        pos_rx,
    );

    let mut handles = Vec::with_capacity(5);
    info!("Running data retrieval...");
    handles.push(tokio::spawn(async move { ws_manager.run().await }));

    info!("Running processors...");
    handles.push(tokio::spawn(async move { proc_manager.run().await }));

    info!("Running rpc clients...");
    handles.push(tokio::spawn(
        async move { rpc_transaction_manager.run().await },
    ));

    handles.push(tokio::spawn(async move { position_manager.run().await }));

    info!("Running telegram bot...");
    handles.push(tokio::spawn(async move { telegram_bot.run().await }));

    tokio::signal::ctrl_c().await?;
    for handle in handles.drain(..) {
        handle.abort();
    }

    std::process::exit(0);

    //Ok(())
}
