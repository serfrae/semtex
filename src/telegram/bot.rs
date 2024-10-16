use {
    super::{commands::Command, handlers::*},
    crate::{
        config::{BotConfig, ClientConfig},
        error::Result,
        positions::PositionFlag,
    },
    std::sync::{atomic::AtomicBool, Arc},
    teloxide::{prelude::*, update_listeners::webhooks},
    tokio::sync::mpsc::Sender,
    tracing::info,
};

pub struct TelegramBot {
    pub bot: Bot,
    pub bot_config: BotConfig,
    pub client_config: ClientConfig,
    pub buy_flag: Arc<AtomicBool>,
    pub fee_flag: Arc<AtomicBool>,
    pub pos_tx: Sender<PositionFlag>,
}

impl TelegramBot {
    pub fn new(
        bot_config: BotConfig,
        client_config: ClientConfig,
        buy_flag: Arc<AtomicBool>,
        fee_flag: Arc<AtomicBool>,
        pos_tx: Sender<PositionFlag>,
    ) -> Self {
        TelegramBot {
            bot: Bot::new(bot_config.telegram_token.clone()),
            bot_config,
            client_config,
            buy_flag,
            fee_flag,
            pos_tx,
        }
    }

    pub async fn run(self) -> Result<()> {
        let buy_flag = Arc::clone(&self.buy_flag);
        let fee_flag = Arc::clone(&self.fee_flag);
        let client_config = self.client_config.clone();
        let pos_tx = self.pos_tx.clone();
        let handler = dptree::entry()
            .branch(
                Update::filter_message()
                    .filter_command::<Command>()
                    .endpoint({
                        let buy_flag = Arc::clone(&buy_flag);
                        let fee_flag = Arc::clone(&fee_flag);
                        move |bot: Bot, msg: Message, cmd: Command| {
                            handle_command(
                                bot,
                                msg,
                                cmd,
                                Arc::clone(&buy_flag),
                                Arc::clone(&fee_flag),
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
                        Arc::clone(&buy_flag),
                        Arc::clone(&fee_flag),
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
