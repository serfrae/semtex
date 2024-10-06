use {
    super::commands::Command,
    crate::config::keypair::*,
    solana_sdk::signature::Signer,
    teloxide::{
        prelude::*,
        errors::ApiError,
        types::{InlineKeyboardButton, InlineKeyboardMarkup, ParseMode},
        utils::command::BotCommands,
        RequestError,
    },
    tracing::{info, error, debug},
    std::sync::{Arc, RwLock},
};

pub async fn handle_callback(bot: Bot, q: CallbackQuery, flag: Arc<RwLock<bool>>) -> ResponseResult<()> {
    let chat_id = q
        .message
        .ok_or(teloxide::RequestError::Api(
            teloxide::ApiError::InvalidQueryId,
        ))?
        .chat()
        .id;

    if let Some(data) = q.data {
        if let Ok(cmd) = Command::from_str(data.as_str()) {
            handler(&bot, &cmd, &chat_id, flag).await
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

pub async fn handle_command(bot: Bot, msg: Message, cmd: Command, flag: Arc<RwLock<bool>>) -> ResponseResult<()> {
    handler(&bot, &cmd, &msg.chat.id, flag).await
}

async fn handler(bot: &Bot, cmd: &Command, chat_id: &ChatId, flag: Arc<RwLock<bool>>) -> ResponseResult<()> {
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
    let pubkey = if let Ok(kp) = get_keypair_file() {
        kp.pubkey()
    } else {
        info!("No keypair found, generating new keypair...");
        create_keypair_file()
            .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?
            .pubkey()
    };

    bot.send_message(*chat_id, format!("Your semtex pubkey: {}", pubkey)).await?;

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
