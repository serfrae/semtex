use {
    semtex::{
        client::PositionBuilder,
        config::{load_config, ClientConfig, Config},
        error::Result,
        position_manager::{PositionManager, PositionFlag},
        transactions::TransactionManager,
        processor::ProcessingManager,
        telegram::TelegramBot,
        types::{Protocol, Position},
        ws::WsManager,
    },
    solana_client::pubsub_client::LogsSubscription,
    solana_rpc_client_api::response::{Response, RpcLogsResponse},
    solana_sdk::signature::Signature,
    std::sync::{atomic::AtomicBool, Arc},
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
    let buy_flag = Arc::new(AtomicBool::new(false));
    let fee_flag = Arc::new(AtomicBool::new(false));
    let trade_duration = config.trade.duration;
    let _trade_percent = config.trade.trade_percent;
    let solana_config_clone = config.solana.clone();
    let client_config = ClientConfig {
        id: None,
        rpc_url: solana_config_clone.rpc_url,
        api_key: solana_config_clone.api_key,
        target: None,
    };
    let (flag_tx, flag_rx) = tokio::sync::mpsc::channel::<PositionFlag>(1);

    info!("Creating teloxide bot...");
    let telegram_bot = TelegramBot::new(
        config.bot,
        client_config.clone(),
        Arc::clone(&buy_flag),
        Arc::clone(&fee_flag),
        flag_tx,
    );

    let (ws_tx, ws_rx) = crossbeam_channel::unbounded::<Response<RpcLogsResponse>>();
    let (proc_tx, proc_rx) = crossbeam_channel::unbounded::<(Protocol, Signature)>();
    let (pos_tx, pos_rx) = crossbeam_channel::unbounded::<Position>();
    let (txn_tx, txn_rx) = crossbeam_channel::unbounded::<Vec<Position>>();

    info!("Creating solana pubsub client...");
    let mut ws_manager = WsManager::<LogsSubscription>::new(config.solana, ws_tx);
    let mut proc_manager =
        ProcessingManager::<Response<RpcLogsResponse>>::new(ws_rx, proc_tx, 5);
    let mut position_builder = PositionBuilder::<(Protocol, Signature)>::new(
        client_config.clone(),
        proc_rx,
        pos_tx.clone(),
        2,
        buy_flag.clone(),
    );
    let mut txn_manager = TransactionManager::<Position>::new(
        pos_rx,
        txn_tx,
        client_config.clone(),
        fee_flag,
    );
    let mut position_manager = PositionManager::<Position>::new(
        txn_rx,
        pos_tx,
        trade_duration,
        flag_rx,
    );

    let mut handles = Vec::with_capacity(5);
    info!("Running data retrieval...");
    handles.push(tokio::spawn(async move { ws_manager.run().await }));

    info!("Running processors...");
    handles.push(tokio::spawn(async move { proc_manager.run().await }));

    info!("Running position builders...");
    handles.push(tokio::spawn(
        async move { position_builder.run().await },
    ));

    info!("Running transaction manager...");
    handles.push(tokio::spawn(async move { txn_manager.run().await }));

    info!("Running position manager...");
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
