use {
    semtex::{
        config::{load_config, Config},
        error::Result,
        telegram::TelegramBot,
        ws::WsManager,
    },
    solana_client::pubsub_client::LogsSubscription,
    solana_rpc_client_api::response::{Response, RpcLogsResponse},
    tracing::{debug, error, info, span, warn, Level},
};

#[tokio::main]
async fn main() -> Result<()> {
    // Start logging
    tracing_subscriber::fmt::init();
    let span = span!(Level::INFO, "main");
    let _guard = span.enter();
    info!("Starting bot...");

    info!("Getting config...");
    let config: Config = load_config("Config.toml")?;

    info!("Creating teloxide bot...");
    let telegram_bot = TelegramBot::new(config.bot);
    let (tx, rx) = crossbeam_channel::unbounded::<Response<RpcLogsResponse>>();
    info!("Creating solana pubsub client...");
    let mut ws_manager = WsManager::<LogsSubscription>::new(config.solana, tx);

    info!("Running data retrieval...");
    let _ws_handle = tokio::spawn(async move { ws_manager.run().await });

    info!("Running telegram bot...");
    let _bot_handle = tokio::spawn(async move { telegram_bot.run().await });

    let _data_handle = tokio::spawn(async move {
        loop {
            match rx.recv() {
                Ok(data) => {
                    info!("Received data: {:?}", data);
                }
                Err(e) => {
                    tokio::task::yield_now().await;
                }
            }
        }
    });

    tokio::signal::ctrl_c().await?;

    Ok(())
}
