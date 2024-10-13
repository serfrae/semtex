use {
    super::commands::Command,
    crate::config::{keypair::*, load_config, ClientConfig},
    solana_client::{rpc_client::RpcClient, rpc_request::TokenAccountsFilter},
    solana_sdk::{
        bs58, commitment_config::CommitmentConfig, pubkey::Pubkey, signature::Signer,
        transaction::Transaction,
    },
    std::{
        str::FromStr,
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc, RwLock,
        },
    },
    teloxide::{
        errors::ApiError,
        prelude::*,
        types::{InlineKeyboardButton, InlineKeyboardMarkup, ParseMode},
        utils::command::BotCommands,
        RequestError,
    },
    tracing::{debug, error, info},
};

pub async fn handle_callback(
    bot: Bot,
    q: CallbackQuery,
    trade_flag: Arc<RwLock<bool>>,
    pos_tx: tokio::sync::mpsc::Sender<bool>,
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
            handler(&bot, &cmd, &chat_id, trade_flag, pos_tx, client_config).await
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
    trade_flag: Arc<RwLock<bool>>,
    pos_tx: tokio::sync::mpsc::Sender<bool>,
    client_config: ClientConfig,
) -> ResponseResult<()> {
    handler(&bot, &cmd, &msg.chat.id, trade_flag, pos_tx, client_config).await
}

async fn handler(
    bot: &Bot,
    cmd: &Command,
    chat_id: &ChatId,
    trade_flag: Arc<RwLock<bool>>,
    pos_tx: tokio::sync::mpsc::Sender<bool>,
    client_config: ClientConfig,
) -> ResponseResult<()> {
    match cmd {
        Command::Start => handle_start(bot, chat_id).await?,
        Command::StartBot => handle_start_bot(bot, chat_id, trade_flag, pos_tx).await?,
        Command::StopBot => handle_stop_bot(bot, chat_id, trade_flag).await?,
        Command::Balances => handle_balances(bot, chat_id, client_config).await?,
        Command::Positions => handle_positions(bot, chat_id, client_config).await?,
        Command::EmergencySell => {
            handle_emergency_sell(bot, chat_id, client_config, trade_flag, pos_tx).await?
        }
        Command::Lockdown => {
            handle_lockdown(bot, chat_id, client_config, trade_flag, pos_tx).await?
        }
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

    bot.send_message(*chat_id, format!("Your semtex pubkey: {}", pubkey))
        .await?;

    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_start_bot(
    bot: &Bot,
    chat_id: &ChatId,
    trade_flag: Arc<RwLock<bool>>,
    pos_tx: tokio::sync::mpsc::Sender<bool>,
) -> ResponseResult<()> {
    tracing::info!("handle start bot");
    match trade_flag.write() {
        Ok(mut f) => *f = true,
        Err(e) => {
            error!("Error writing to flag: {}", e);
            return Err(RequestError::Api(ApiError::Unknown(e.to_string())));
        }
    }

    pos_tx.send(true).await.map_err(|e| {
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

async fn handle_stop_bot(
    bot: &Bot,
    chat_id: &ChatId,
    flag: Arc<RwLock<bool>>,
) -> ResponseResult<()> {
    debug!("handle stop bot");
    match flag.write() {
        Ok(mut f) => {
            if *f {
                *f = false
            }
        }
        Err(e) => {
            error!("error writing to flag: {}", e);
            return Err(RequestError::Api(ApiError::Unknown(e.to_string())));
        }
    }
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

async fn handle_balances(
    bot: &Bot,
    chat_id: &ChatId,
    client_config: ClientConfig,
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
    client_config: ClientConfig,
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

async fn handle_emergency_sell(
    bot: &Bot,
    chat_id: &ChatId,
    client_config: ClientConfig,
    trade_flag: Arc<RwLock<bool>>,
    pos_tx: tokio::sync::mpsc::Sender<bool>,
) -> ResponseResult<()> {
    tracing::info!("handle emergency sell");
    let config = load_config().map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?;
    let url = client_config.get_url();
    let client = RpcClient::new_with_commitment(url, CommitmentConfig::confirmed());

    tracing::info!("e sell - before pos_tx.send");
    pos_tx.send(false).await.map_err(|e| {
        error!("Error sending position signal: {}", e);
        RequestError::Api(ApiError::Unknown(e.to_string()))
    })?;

    tracing::info!("e sell - before flag");
    match trade_flag.write() {
        Ok(mut f) => {
            if *f {
                *f = false;
            }
        }
        Err(e) => {
            error!("error writing to flag: {}", e);
            return Err(RequestError::Api(ApiError::Unknown(e.to_string())));
        }
    }

    //let wallet =
    //    get_keypair_file().map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?;
    //let pubkey = wallet.pubkey();
    //let balance = client
    //    .get_balance(&pubkey)
    //    .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?;
    //let transfer_ix = solana_sdk::system_instruction::transfer(
    //    &pubkey,
    //    &Pubkey::from_str(&config.wallets.wallet_a)
    //        .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?,
    //    balance,
    //);
    //let txn = Transaction::new_signed_with_payer(
    //    &[transfer_ix],
    //    Some(&pubkey),
    //    &[&wallet],
    //    client
    //        .get_latest_blockhash()
    //        .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?,
    //);
    //let signature = client.send_and_confirm_transaction(&txn);
    bot.send_message(*chat_id, "Triggering emergency sell...")
        .await?;
    //bot.send_message(*chat_id, format!("Signature: {:?}", signature))
    //    .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

async fn handle_lockdown(
    bot: &Bot,
    chat_id: &ChatId,
    client_config: ClientConfig,
    trade_flag: Arc<RwLock<bool>>,
    pos_tx: tokio::sync::mpsc::Sender<bool>,
) -> ResponseResult<()> {
    tracing::info!("handle lockdown");
    let config = load_config().map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?;
    let url = client_config.get_url();
    let client = RpcClient::new_with_commitment(url, CommitmentConfig::confirmed());

    tracing::info!("lockdown - before pos_tx.send");
    pos_tx.send(false).await.map_err(|e| {
        error!("Error sending position signal: {}", e);
        RequestError::Api(ApiError::Unknown(e.to_string()))
    })?;

    tracing::info!("lockdown - before trade flag");
    match trade_flag.write() {
        Ok(mut f) => {
            if *f {
                *f = false;
            }
        }
        Err(e) => {
            error!("error writing to flag: {}", e);
            return Err(RequestError::Api(ApiError::Unknown(e.to_string())));
        }
    }

    //let wallet =
    //    get_keypair_file().map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?;
    //let pubkey = wallet.pubkey();
    //let balance = client
    //    .get_balance(&pubkey)
    //    .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?;
    //let transfer_ix = solana_sdk::system_instruction::transfer(
    //    &pubkey,
    //    &Pubkey::from_str(&config.wallets.wallet_b)
    //        .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?,
    //    balance,
    //);
    //let txn = Transaction::new_signed_with_payer(
    //    &[transfer_ix],
    //    Some(&pubkey),
    //    &[&wallet],
    //    client
    //        .get_latest_blockhash()
    //        .map_err(|e| RequestError::Api(ApiError::Unknown(e.to_string())))?,
    //);
    //let signature = client.send_and_confirm_transaction(&txn);
    bot.send_message(*chat_id, "Triggering emergency sell...")
        .await?;
    bot.send_message(*chat_id, "Transferring to external wallet...")
        .await?;
    //bot.send_message(*chat_id, format!("Signature: {:?}", signature))
    //    .await?;
    bot.send_message(*chat_id, main_text())
        .parse_mode(ParseMode::Html)
        .reply_markup(create_keyboard())
        .await?;
    Ok(())
}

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
