use {
    crate::error::{Result, SemtexError},
    teloxide::utils::command::BotCommands,
    tracing::error,
};

#[derive(BotCommands, Debug, Clone)]
#[command(description = "The following commands are supported:")]
pub enum Command {
    #[command(rename = "start", description = "Start the telegram bot")]
    Start,
    #[command(
        rename = "start_bot",
        description = "Start the trading bot - both buys and sells"
    )]
    StartBot,
    #[command(
        rename = "stop_bot",
        description = "Stop the trading bot - both buys and sells"
    )]
    StopBot,
    #[command(rename = "stop_buys", description = "Stop buys only")]
    StopBuys,
    #[command(rename = "stop_sells", description = "Stop sells only")]
    StopSells,
    #[command(rename = "resume_buys", description = "Resume buys only")]
    ResumeBuys,
    #[command(rename = "resume_sells", description = "Resume sells only")]
    ResumeSells,
    #[command(
        rename = "increase_fee",
        description = "Increase the priority fee for the trades"
    )]
    IncreasePriorityFee,
    #[command(
        rename = "decrease_fee",
        description = "Decrease the priority fee for the trades"
    )]
    DecreasePriorityFee,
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
            "stop_buys" => Ok(Self::StopBuys),
            "stop_sells" => Ok(Self::StopSells),
            "resume_buys" => Ok(Self::ResumeBuys),
            "resume_sells" => Ok(Self::ResumeSells),
            "increase_fee" => Ok(Self::IncreasePriorityFee),
            "decrease_fee" => Ok(Self::DecreasePriorityFee),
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
            Command::StopBuys => "stop_buys",
            Command::StopSells => "stop_sells",
            Command::ResumeBuys => "resume_buys",
            Command::ResumeSells => "resume_sells",
            Command::IncreasePriorityFee => "increase_fee",
            Command::DecreasePriorityFee => "decrease_fee",
            Command::Balances => "balances",
            Command::Positions => "positions",
            Command::EmergencySell => "emergency_sell",
            Command::Lockdown => "lockdown",
            Command::DisplaySecret => "display_secret",
            Command::Help => "help",
        }
    }
}
