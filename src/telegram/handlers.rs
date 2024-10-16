use {
    super::commands::Command,
    crate::{
        config::{keypair::*, load_config, ClientConfig},
        positions::PositionFlag,
    },
    solana_client::{rpc_client::RpcClient, rpc_request::TokenAccountsFilter},
    solana_sdk::{bs58, commitment_config::CommitmentConfig, pubkey::Pubkey, signature::Signer},
    std::{
        str::FromStr,
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
    },
    teloxide::{
        errors::ApiError,
        prelude::*,
        types::{InlineKeyboardButton, InlineKeyboardMarkup, ParseMode},
        utils::command::BotCommands,
        RequestError,
    },
    tokio::sync::mpsc::Sender,
    tracing::{debug, error, info},
};

pub async fn handle_callback(
    bot: Bot,
    q: CallbackQuery,
    buy_flag: Arc<AtomicBool>,
    fee_flag: Arc<AtomicBool>,
    pos_tx: Sender<PositionFlag>,
    client_config: ClientConfig,
) -> ResponseResult<()> {
    let chat_id = q
        .message
        .ok_or(teloxide::RequestError::Api(
            teloxide::ApiError::InvalidQueryId,
        ))?
        .chat()
        .id;

    if let Some(data) = q.data {
        if let Ok(cmd) = Command::from_str(data.as_str()) {
            handler(
                &bot,
                &cmd,
                &chat_id,
                buy_flag,
                fee_flag,
                pos_tx,
                &client_config,
            )
            .await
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

pub async fn handle_command(
    bot: Bot,
    msg: Message,
    cmd: Command,
    buy_flag: Arc<AtomicBool>,
    fee_flag: Arc<AtomicBool>,
    pos_tx: Sender<PositionFlag>,
    client_config: ClientConfig,
) -> ResponseResult<()> {
    handler(
        &bot,
        &cmd,
        &msg.chat.id,
        buy_flag,
        fee_flag,
        pos_tx,
        &client_config,
    )
    .await
}

async fn handler(
    bot: &Bot,
    cmd: &Command,
    chat_id: &ChatId,
    buy_flag: Arc<AtomicBool>,
    fee_flag: Arc<AtomicBool>,
    pos_tx: Sender<PositionFlag>,
    client_config: &ClientConfig,
) -> ResponseResult<()> {
    match cmd {
        Command::Start => handle_start(bot, chat_id).await?,
        Command::StartBot => handle_start_bot(bot, chat_id, buy_flag, pos_tx).await?,
        Command::StopBot => handle_stop_bot(bot, chat_id, buy_flag, pos_tx).await?,
        Command::StopBuys => handle_stop_buys(bot, chat_id, buy_flag).await?,
        Command::StopSells => handle_stop_sells(bot, chat_id, pos_tx).await?,
        Command::ResumeBuys => handle_resume_buys(bot, chat_id, buy_flag).await?,
        Command::ResumeSells => handle_resume_sells(bot, chat_id, pos_tx).await?,
        Command::IncreasePriorityFee => {
            handle_increase_priority_fee(bot, chat_id, fee_flag).await?
        }
        Command::DecreasePriorityFee => {
            handle_decrease_priority_fee(bot, chat_id, fee_flag).await?
        }
        Command::Balances => handle_balances(bot, chat_id, client_config).await?,
        Command::Positions => handle_positions(bot, chat_id, client_config).await?,
        Command::EmergencySell => handle_emergency_sell(bot, chat_id, buy_flag, pos_tx).await?,
        Command::Lockdown => handle_lockdown(bot, chat_id, client_config, buy_flag, pos_tx).await?,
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

<b>Start Bot:</b> Starts the DEX sniper - Buys and sells tokens

<b>Stop Bot:</b> Stops both buys and sells

<b>Stop Buys:</b> Stops buys only

<b>Stop Sells:</b> Stops sells only

<b>Resume Buys:</b> Resumes buys only

<b>Resume Sells:</b> Resumes sells only

<b>Increase Fee:</b> Increases the priority fee for transactions

<b>Decrease Fee:</b> Decreases the priority fee for transactions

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
            InlineKeyboardButton::callback("🔺 Stop Buys", "stop_buys"),
            InlineKeyboardButton::callback("🔻 Stop Sells", "stop_sells"),
        ],
        vec![
            InlineKeyboardButton::callback("💲 Resume Buys", "resume_buys"),
            InlineKeyboardButton::callback("💱 Resume Sells", "resume_sells"),
        ],
        vec![
            InlineKeyboardButton::callback("🚨 Emergency Sell", "emergency_sell"),
            InlineKeyboardButton::callback("🔒 Lockdown", "lockdown"),
        ],
        vec![
            InlineKeyboardButton::callback("➕ Increase Fee", "increase_fee"),
            InlineKeyboardButton::callback("➖ Decrease Fee", "decrease_fee"),
        ],
        vec![
            InlineKeyboardButton::callback("📈 Positions", "positions"),
            InlineKeyboardButton::callback("💷 Balances", "balances"),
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

    bot.send_message(*chat_id, format!("Your semtex pubkey: {}", pubkey))
        .await?;

    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

/// Starts both buys and sells
async fn handle_start_bot(
    bot: &Bot,
    chat_id: &ChatId,
    buy_flag: Arc<AtomicBool>,
    pos_tx: Sender<PositionFlag>,
) -> ResponseResult<()> {
    tracing::info!("handle start bot");

    buy_flag.store(true, Ordering::SeqCst);

    pos_tx.send(PositionFlag::Run).await.map_err(|e| {
        error!("Error sending position signal: {}", e);
        RequestError::Api(ApiError::Unknown(e.to_string()))
    })?;
    tracing::info!("Starting sniper...");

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

/// Immediately stops both buys and sells
async fn handle_stop_bot(
    bot: &Bot,
    chat_id: &ChatId,
    buy_flag: Arc<AtomicBool>,
    pos_tx: Sender<PositionFlag>,
) -> ResponseResult<()> {
    tracing::info!("handle stop bot");
    pos_tx.send(PositionFlag::Stop).await.map_err(|e| {
        error!("Error sending position signal: {}", e);
        RequestError::Api(ApiError::Unknown(e.to_string()))
    })?;

    buy_flag.store(false, Ordering::SeqCst);

    bot.send_message(*chat_id, "Stopping buys and sells...")
        .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}
/// Stops buys immediately, but allows sells to complete
async fn handle_stop_buys(
    bot: &Bot,
    chat_id: &ChatId,
    buy_flag: Arc<AtomicBool>,
) -> ResponseResult<()> {
    tracing::info!("handle stop bot");
    buy_flag.store(false, Ordering::SeqCst);
    tracing::info!("Stopping sniper...");
    bot.send_message(*chat_id, "Stopping DEX Sniper...").await?;
    bot.send_message(*chat_id, "DEX Sniper successfully stopped.")
        .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_stop_sells(
    bot: &Bot,
    chat_id: &ChatId,
    pos_tx: Sender<PositionFlag>,
) -> ResponseResult<()> {
    debug!("handle stop sell");
    pos_tx.send(PositionFlag::Stop).await.map_err(|e| {
        error!("Error sending position signal: {}", e);
        RequestError::Api(ApiError::Unknown(e.to_string()))
    })?;
    bot.send_message(*chat_id, "Stopping sells...").await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

/// Resume buys only
async fn handle_resume_buys(
    bot: &Bot,
    chat_id: &ChatId,
    buy_flag: Arc<AtomicBool>,
) -> ResponseResult<()> {
    tracing::info!("handle resume buy");
    buy_flag.store(true, Ordering::SeqCst);
    bot.send_message(*chat_id, "Resuming buys...").await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

/// Resumes sells only
async fn handle_resume_sells(
    bot: &Bot,
    chat_id: &ChatId,
    pos_tx: Sender<PositionFlag>,
) -> ResponseResult<()> {
    tracing::info!("handle resume sell");
    pos_tx.send(PositionFlag::Run).await.map_err(|e| {
        error!("Error sending position signal: {}", e);
        RequestError::Api(ApiError::Unknown(e.to_string()))
    })?;
    bot.send_message(*chat_id, "Resuming sells...").await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_balances(
    bot: &Bot,
    chat_id: &ChatId,
    client_config: &ClientConfig,
) -> ResponseResult<()> {
    debug!("handle balances");
    bot.send_message(*chat_id, "Retrieving balances...").await?;
    let url = client_config.get_url();
    let client = RpcClient::new_with_commitment(url, CommitmentConfig::confirmed());

    let pubkey = get_keypair_file()
        .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?
        .pubkey();
    let balance = client
        .get_balance(&pubkey)
        .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?;
    let ui_balance = solana_sdk::native_token::lamports_to_sol(balance);
    bot.send_message(*chat_id, format!("Your balance: {}", ui_balance))
        .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_positions(
    bot: &Bot,
    chat_id: &ChatId,
    client_config: &ClientConfig,
) -> ResponseResult<()> {
    debug!("handle positions");
    bot.send_message(*chat_id, "Retrieving positions...")
        .await?;
    let url = client_config.get_url();
    let client = RpcClient::new_with_commitment(url, CommitmentConfig::confirmed());

    let pubkey = get_keypair_file()
        .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?
        .pubkey();

    let token_accounts = client
        .get_token_accounts_by_owner(&pubkey, TokenAccountsFilter::ProgramId(spl_token::id()))
        .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?;

    for account in &token_accounts {
        let balance = client
            .get_token_account_balance(
                &Pubkey::from_str(&account.pubkey)
                    .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?,
            )
            .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?;
        let ui_amount = balance
            .ui_amount
            .ok_or(RequestError::Api(ApiError::Unknown(
                "Could not get UI amount".to_string(),
            )))?;
        bot.send_message(
            *chat_id,
            format!("Account: {}\nBalance: {}", account.pubkey, ui_amount),
        )
        .await?;
    }

    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

/// Immediately stops buys and sells, and sells all outstanding positions
async fn handle_emergency_sell(
    bot: &Bot,
    chat_id: &ChatId,
    buy_flag: Arc<AtomicBool>,
    pos_tx: Sender<PositionFlag>,
) -> ResponseResult<()> {
    tracing::info!("handle emergency sell");

    pos_tx.send(PositionFlag::Drain).await.map_err(|e| {
        error!("Error sending position signal: {}", e);
        RequestError::Api(ApiError::Unknown(e.to_string()))
    })?;

    buy_flag.store(false, Ordering::SeqCst);

    bot.send_message(*chat_id, "Triggering emergency sell...")
        .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

/// Immediately stops buys and sells, and sells all outstanding positions and withdraws to an
/// external wallet
async fn handle_lockdown(
    bot: &Bot,
    chat_id: &ChatId,
    client_config: &ClientConfig,
    buy_flag: Arc<AtomicBool>,
    pos_tx: Sender<PositionFlag>,
) -> ResponseResult<()> {
    let config = load_config().map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?;
    let url = client_config.get_url();
    let client = RpcClient::new_with_commitment(url, CommitmentConfig::confirmed());

    pos_tx.send(PositionFlag::Drain).await.map_err(|e| {
        error!("Error sending position signal: {}", e);
        RequestError::Api(ApiError::Unknown(e.to_string()))
    })?;

    buy_flag.store(false, Ordering::SeqCst);

    Ok(())
}

/// Withdraw funds to an external wallet
async fn handle_withdraw() -> ResponseResult<()> {
    Ok(())
}

async fn handle_increase_priority_fee(
    bot: &Bot,
    chat_id: &ChatId,
    fee_flag: Arc<AtomicBool>,
) -> ResponseResult<()> {
    tracing::info!("handle increase priority fee");
    bot.send_message(*chat_id, "Increasing priority fee...")
        .await?;
    fee_flag.store(true, Ordering::SeqCst);

    bot.send_message(*chat_id, "Priority fee increased.")
        .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;

    Ok(())
}

async fn handle_decrease_priority_fee(
    bot: &Bot,
    chat_id: &ChatId,
    fee_flag: Arc<AtomicBool>,
) -> ResponseResult<()> {
    tracing::info!("handle decrease priority fee");
    bot.send_message(*chat_id, "Decreasing priority fee...")
        .await?;
    fee_flag.store(false, Ordering::SeqCst);
    bot.send_message(*chat_id, "Priority fee decreased.")
        .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;

    Ok(())
}

/// Displays secret and keypair path
async fn handle_secret(bot: &Bot, chat_id: &ChatId) -> ResponseResult<()> {
    debug!("handle secret");
    let keypair_path = crate::config::get_folder()
        .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?
        .join("semtex.json");
    let secret = get_keypair_file()
        .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?
        .secret()
        .to_bytes();
    bot.send_message(
        *chat_id,
        format!("Your keypair path: {}", keypair_path.display()),
    )
    .await?;
    bot.send_message(
        *chat_id,
        format!("Your secret key: {}", bs58::encode(secret).into_string()),
    )
    .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}
