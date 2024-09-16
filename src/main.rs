use {
    semtex::{
        config::{Config, load_config, get_keypair_file, create_keypair_file},
        error::{Result, SemtexError},
    },
    teloxide::{
        prelude::*,
        types::{InlineKeyboardButton, InlineKeyboardMarkup, ParseMode},
        update_listeners::webhooks,
        utils::command::BotCommands,
    },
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

    let bot = Bot::new(config.bot.telegram_token);

    info!("Setting up handlers...");
    let handler = dptree::entry()
        .branch(
            Update::filter_message()
                .filter_command::<Command>()
                .endpoint(handle_command),
        )
        .branch(Update::filter_callback_query().endpoint(handle_callback));

    let addr = ([0, 0, 0, 0], 8080).into();

    let listener = webhooks::axum(
        bot.clone(),
        webhooks::Options::new(
            addr,
            config
                .bot
                .webhook_url
                .parse()
                .expect("Could not parse webhook url"),
        ),
    )
    .await
    .expect("Could not setup webhook");
    info!("Listening on port :8080...");

    Dispatcher::builder(bot, handler)
        .enable_ctrlc_handler()
        .build()
        .dispatch_with_listener(
            listener,
            LoggingErrorHandler::with_custom_text("A listener error occurred"),
        )
        .await;

    Ok(())
}

#[derive(BotCommands, Debug, Clone)]
#[command(description = "The following commands are supported:")]
enum Command {
    #[command(rename = "start", description = "Start the telegram bot")]
    Start,
    #[command(rename = "start_bot", description = "Start the trading bot")]
    StartBot,
    #[command(rename = "stop_bot", description = "Stop the trading bot")]
    StopBot,
    #[command(
        rename = "balances",
        description = "Display all the balances in the wallet"
    )]
    Balances,
    #[command(
        rename = "positions",
        description = "Display all currently open positions"
    )]
    Positions,
    #[command(
        rename = "emergency_sell",
        description = "Close all currently open positions"
    )]
    EmergencySell,
    #[command(
        rename = "lockdown",
        description = "Close all currently open positions and transfer to a designated wallet"
    )]
    Lockdown,
    #[command(
        rename = "display_secret",
        description = "Displays the secret key to the wallet used by this bot"
    )]
    DisplaySecret,
    #[command(rename = "help", description = "Display this text")]
    Help,
}

impl Command {
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "start" => Ok(Self::Start),
            "start_bot" => Ok(Self::StartBot),
            "stop_bot" => Ok(Self::StopBot),
            "balances" => Ok(Self::Balances),
            "positions" => Ok(Self::Positions),
            "emergency_sell" => Ok(Self::EmergencySell),
            "lockdown" => Ok(Self::Lockdown),
            "display_secret" => Ok(Self::DisplaySecret),
            "help" => Ok(Self::Help),
            _ => {
                error!("An invalid command/callback was submitted");
                Err(SemtexError::InvalidCallback)
            }
        }
    }

    #[allow(dead_code)]
    fn into_str(&self) -> &str {
        match self {
            Command::Start => "start",
            Command::StartBot => "start_bot",
            Command::StopBot => "stop_bot",
            Command::Balances => "balances",
            Command::Positions => "positions",
            Command::EmergencySell => "emergency_sell",
            Command::Lockdown => "lockdown",
            Command::DisplaySecret => "display_secret",
            Command::Help => "help",
        }
    }
}

async fn handle_callback(bot: Bot, q: CallbackQuery) -> ResponseResult<()> {
    let chat_id = q
        .message
        .ok_or(teloxide::RequestError::Api(
            teloxide::ApiError::InvalidQueryId,
        ))?
        .chat()
        .id;

    if let Some(data) = q.data {
        if let Ok(cmd) = Command::from_str(data.as_str()) {
            handler(&bot, &cmd, &chat_id).await
        } else {
            error!("An invalid callback query was submitted");
            Err(teloxide::RequestError::Api(
                teloxide::ApiError::InvalidQueryId,
            ))
        }
    } else {
        error!("No callback query data");
        Err(teloxide::RequestError::Api(
            teloxide::ApiError::InvalidQueryId,
        ))
    }
}

async fn handle_command(bot: Bot, msg: Message, cmd: Command) -> ResponseResult<()> {
    handler(&bot, &cmd, &msg.chat.id).await
}

async fn handler(bot: &Bot, cmd: &Command, chat_id: &ChatId) -> ResponseResult<()> {
    match cmd {
        Command::Start => handle_start(bot, chat_id).await?,
        Command::StartBot => handle_start_bot(bot, chat_id).await?,
        Command::StopBot => handle_stop_bot(bot, chat_id).await?,
        Command::Balances => handle_balances(bot, chat_id).await?,
        Command::Positions => handle_positions(bot, chat_id).await?,
        Command::EmergencySell => handle_emergency_sell(bot, chat_id).await?,
        Command::Lockdown => handle_lockdown(bot, chat_id).await?,
        Command::DisplaySecret => handle_secret(bot, chat_id).await?,
        Command::Help => {
            bot.send_message(*chat_id, Command::descriptions().to_string())
                .reply_markup(create_keyboard())
                .await?;
        }
    }
    Ok(())
}

fn main_text() -> String {
    String::from(
        r#"
<b>🎯 Welcome to Semtex: Your Solana DEX Sniper 🤖</b>

Please select an option:

<b>Start Bot:</b> Starts the DEX sniper

<b>Stop Bot:</b> Stops the DEX sniper

<b>Balances:</b> Displays all tokens and their respective balances

<b>Positions:</b> Displays all open positions and their current performance

<b>Emergency Sell:</b> Closes all positions by converting <b>ALL</b> holdings into SOL

<b>Lockdown:</b> Performs an emergency sell and subsequently transfers funds to the wallet defined in the Config.toml

<b>Secret:</b> Displays the secret key to this wallet

<b>Help:</b> Displays all the commands this bot can execute
        "#,
    )
}

fn create_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        vec![
            InlineKeyboardButton::callback("🟢 Start Bot", "start_bot"),
            InlineKeyboardButton::callback("🛑 Stop Bot", "stop_bot"),
        ],
        vec![
            InlineKeyboardButton::callback("📈 Positions", "positions"),
            InlineKeyboardButton::callback("💷 Balances", "balances"),
        ],
        vec![
            InlineKeyboardButton::callback("🚨 Emergency Sell", "emergency_sell"),
            InlineKeyboardButton::callback("🔒 Lockdown", "lockdown"),
        ],
        vec![
            InlineKeyboardButton::callback("🤫 Secret", "display_secret"),
            InlineKeyboardButton::callback("❓ Help", "help"),
        ],
    ])
}

async fn handle_start(bot: &Bot, chat_id: &ChatId) -> ResponseResult<()> {
    debug!("handle start");
    let keypair = if let Ok(kp) = get_keypair_file() {
        kp
    } else {
        create_keypair_file().map_err(
    };

    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_start_bot(bot: &Bot, chat_id: &ChatId) -> ResponseResult<()> {
    debug!("handle start bot");
    bot.send_message(*chat_id, "Starting DEX Sniper...").await?;
    bot.send_message(
        *chat_id,
        "DEX Sniper successfully started... listening for new pools",
    )
    .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_stop_bot(bot: &Bot, chat_id: &ChatId) -> ResponseResult<()> {
    debug!("handle stop bot");
    bot.send_message(*chat_id, "Stopping DEX Sniper...").await?;
    bot.send_message(*chat_id, "DEX Sniper successfully stopped.")
        .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_balances(bot: &Bot, chat_id: &ChatId) -> ResponseResult<()> {
    debug!("handle balances");
    bot.send_message(*chat_id, "Retrieving balances...").await?;
    bot.send_message(*chat_id, "PLACEHOLDER").await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_positions(bot: &Bot, chat_id: &ChatId) -> ResponseResult<()> {
    debug!("handle positions");
    bot.send_message(*chat_id, "Retrieving positions...")
        .await?;
    bot.send_message(*chat_id, "PLACEHOLDER").await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_emergency_sell(bot: &Bot, chat_id: &ChatId) -> ResponseResult<()> {
    debug!("handle emergency sell");
    bot.send_message(*chat_id, "Triggering emergency sell...")
        .await?;
    bot.send_message(*chat_id, "PLACEHOLDER").await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_lockdown(bot: &Bot, chat_id: &ChatId) -> ResponseResult<()> {
    debug!("handle lockdown");
    bot.send_message(*chat_id, "Triggering emergency sell...")
        .await?;
    bot.send_message(*chat_id, "PLACEHOLDER").await?;
    bot.send_message(*chat_id, "Transferring to external wallet...")
        .await?;
    bot.send_message(*chat_id, "PLACEHOLDER").await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    unimplemented!();
}

async fn handle_secret(bot: &Bot, chat_id: &ChatId) -> ResponseResult<()> {
    debug!("handle secret");
    unimplemented!();
}

