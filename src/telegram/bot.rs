use {
    super::{commands::Command, handlers::*},
    crate::{config::BotConfig, error::Result},
    std::sync::{Arc, RwLock},
    teloxide::{prelude::*, update_listeners::webhooks},
    tracing::info,
};

pub struct TelegramBot {
    pub bot: Bot,
    pub config: BotConfig,
    pub trade_flag: Arc<RwLock<bool>>,
}

impl TelegramBot {
    pub fn new(config: BotConfig, trade_flag: Arc<RwLock<bool>>) -> Self {
        TelegramBot {
            bot: Bot::new(config.telegram_token.clone()),
            config,
            trade_flag,
        }
    }

    pub async fn run(self) -> Result<()> {
        let handler = dptree::entry()
            .branch(
                Update::filter_message()
                    .filter_command::<Command>()
                    .endpoint({
                        let flag = self.trade_flag.clone();
                        move |bot: Bot, msg: Message, cmd: Command| {
                            handle_command(bot, msg, cmd, flag)
                        }
                    }),
            )
            .branch(Update::filter_callback_query().endpoint({
                let flag = self.trade_flag.clone();
                move |bot: Bot, q: CallbackQuery| {
                    handle_callback(bot, q, flag)
                }
            }
            ));

        let addr = ([0, 0, 0, 0], 8080).into();

        let listener = webhooks::axum(
            self.bot.clone(),
            webhooks::Options::new(
                addr,
                self.config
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
