use {
    super::{handlers::*, commands::Command},
    crate::{config::BotConfig, error::Result},
    teloxide::{prelude::*, update_listeners::webhooks},
    tracing::info,
};

pub struct TelegramBot {
    pub bot: Bot,
    pub config: BotConfig,
}

impl TelegramBot {
    pub fn new(config: BotConfig) -> Self {
        TelegramBot {
            bot: Bot::new(config.telegram_token.clone()),
            config,
        }
    }

    pub async fn run(self) -> Result<()> {
        let handler = dptree::entry()
            .branch(
                Update::filter_message()
                    .filter_command::<Command>()
                    .endpoint(handle_command),
            )
            .branch(Update::filter_callback_query().endpoint(handle_callback));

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
