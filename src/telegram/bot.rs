use {
    super::{commands::Command, handlers::*},
    crate::{
        config::{BotConfig, ClientConfig},
        error::Result,
        positions::PositionManagerFlag,
    },
    std::sync::{atomic::AtomicBool, Arc, RwLock},
    teloxide::{prelude::*, update_listeners::webhooks},
    tokio::sync::mpsc::Sender,
    tracing::info,
};

pub struct TelegramBot {
    pub bot: Bot,
    pub bot_config: BotConfig,
    pub client_config: ClientConfig,
    pub trade_flag: Arc<RwLock<bool>>,
    pub pos_tx: Sender<PositionManagerFlag>,
}

impl TelegramBot {
    pub fn new(
        bot_config: BotConfig,
        client_config: ClientConfig,
        trade_flag: Arc<RwLock<bool>>,
        pos_tx: Sender<PositionManagerFlag>,
    ) -> Self {
        TelegramBot {
            bot: Bot::new(bot_config.telegram_token.clone()),
            bot_config,
            client_config,
            trade_flag,
            pos_tx,
        }
    }

    pub async fn run(self) -> Result<()> {
        let flag = Arc::clone(&self.trade_flag);
        let client_config = self.client_config.clone();
        let pos_tx = self.pos_tx.clone();
        let handler = dptree::entry()
            .branch(
                Update::filter_message()
                    .filter_command::<Command>()
                    .endpoint({
                        let flag = Arc::clone(&flag);
                        move |bot: Bot, msg: Message, cmd: Command| {
                            handle_command(
                                bot,
                                msg,
                                cmd,
                                Arc::clone(&flag),
                                pos_tx.clone(),
                                client_config.clone(),
                            )
                        }
                    }),
            )
            .branch(Update::filter_callback_query().endpoint({
                move |bot: Bot, q: CallbackQuery| {
                    handle_callback(
                        bot,
                        q,
                        Arc::clone(&flag),
                        self.pos_tx.clone(),
                        self.client_config.clone(),
                    )
                }
            }));

        let addr = ([0, 0, 0, 0], 8080).into();

        let listener = webhooks::axum(
            self.bot.clone(),
            webhooks::Options::new(
                addr,
                self.bot_config
                    .webhook_url
                    .parse()
                    .expect("Could not parse webhook url"),
            ),
        )
        .await
        .expect("Could not setup webhook");
        info!("Listening on port :8080...");

        Dispatcher::builder(self.bot, handler)
            .enable_ctrlc_handler()
            .build()
            .dispatch_with_listener(
                listener,
                LoggingErrorHandler::with_custom_text("A listener error occurred"),
            )
            .await;

        Ok(())
    }
}
