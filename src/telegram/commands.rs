use {
    crate::error::{SemtexError, Result},
    teloxide::utils::command::BotCommands,
    tracing::error,
};

#[derive(BotCommands, Debug, Clone)]
#[command(description = "The following commands are supported:")]
pub enum Command {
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
    pub fn from_str(s: &str) -> Result<Self> {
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
