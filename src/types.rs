use {
    crate::{
        config::ClientConfig,
        error::{Result, SemtexError},
        protocols::*,
    },
    solana_sdk::instruction::Instruction,
    solana_transaction_status::UiInstruction,
    std::{future::Future, pin::Pin},
};


#[derive(Clone, Debug)]
pub struct PST {
    pub protocol: Protocol,
    pub signature: Signature,
    pub timestamp: i64,
}

pub type Signature = String;

#[derive(Clone, Debug)]
pub enum Protocol {
    Raydium,
    PumpFun,
    Moonshot,
    Meteora,
    Fluxbeam,
}

impl Protocol {
    pub fn into_str(&self) -> &'static str {
        match self {
            Self::Raydium => "675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8",
            Self::PumpFun => "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P",
            Self::Moonshot => "MoonCVVNZFSYkqNXP6bxHLPL6QQJiMagDL3qcqUQTrG",
            Self::Fluxbeam => "FLUXubRmkEi2q6K3Y9kBPg9248ggaZVsoSFhtJHSrm1X",
            Self::Meteora => "Eo7WjKq67rjJQSZxS6z3YkapzY3eMj6Xy8X5EQVn5UaB",
        }
    }

    #[allow(dead_code)]
    pub fn from_str(input: &str) -> Result<Self> {
        match input {
            "675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8" => Ok(Self::Raydium),
            "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P" => Ok(Self::PumpFun),
            "MoonCVVNZFSYkqNXP6bxHLPL6QQJiMagDL3qcqUQTrG" => Ok(Self::Moonshot),
            "FLUXubRmkEi2q6K3Y9kBPg9248ggaZVsoSFhtJHSrm1X" => Ok(Self::Fluxbeam),
            "Eo7WjKq67rjJQSZxS6z3YkapzY3eMj6Xy8X5EQVn5UaB" => Ok(Self::Meteora),
            _ => return Err(SemtexError::InvalidStr),
        }
    }

    pub fn match_pool_log(self, log: &String) -> Option<Self> {
        let predicate = match self {
            Self::Raydium => "initialize2",
            Self::PumpFun => "Create",
            Self::Moonshot => "TokenMint",
            Self::Fluxbeam => "Init",
            Self::Meteora => "Create",
        };

        log.find(predicate).is_some().then(|| self)
    }

    pub fn get_ix_idx(&self) -> usize {
        match self {
            Self::Raydium => 0,
            Self::Moonshot => 0, //MoonshotAccounts::LOG_CREATE_IX_IDX,
            Self::PumpFun => PumpFun::LOG_CREATE_IX_IDX,
            Self::Fluxbeam => 0, //FluxbeamAccounts::LOG_CREATE_IX_IDX,
            Self::Meteora => 0,
        }
    }

    pub fn get_accounts(&self, accounts: &[String]) -> Result<ProtocolAccounts> {
        Ok(match self {
            Self::Raydium => unimplemented!(),
            Self::Moonshot => unimplemented!(), //Accounts::Moonshot(MoonshotAccounts::get_accounts(accounts)?),
            Self::PumpFun => ProtocolAccounts::PumpFun(PumpFun::get_accounts(accounts)?),
            Self::Fluxbeam => unimplemented!(), //Accounts::Fluxbeam(FluxbeamAccounts::get_accounts(accounts)?),
            Self::Meteora => unimplemented!(),
        })
    }

    pub fn check_len(&self, ix: &[UiInstruction]) -> bool {
        if ix.len() <= {
            match self {
                Self::PumpFun => PumpFun::LOG_CREATE_IX_IDX,
                Self::Moonshot => 0, //MoonshotAccounts::LOG_CREATE_IX_IDX,
                Self::Fluxbeam => 0, //FluxbeamAccounts::LOG_CREATE_IX_IDX,
                Self::Raydium => 0,
                Self::Meteora => 0,
            }
        } {
            false
        } else {
            true
        }
    }
}

#[derive(Clone, Debug)]
pub enum ProtocolAccounts {
    PumpFun(PumpFun),
    //Moonshot(MoonshotAccounts),
    //Fluxbeam(FluxbeamAccounts),
    //Meteora(MeteoraAccounts),
    //Raydium(RaydiumAccounts),
}

impl GetAccountDetails for ProtocolAccounts {
    type Output = ();
    fn get_account_details(
        &mut self,
        config: ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>> {
        Box::pin(async move {
            Ok(match self {
                Self::PumpFun(accounts) => accounts.get_account_details(config).await?,
                //Self::Moonshot(_accounts) => return Err(SemtexError::Unimplemented),
                //Self::Fluxbeam(_accounts) => return Err(SemtexError::Unimplemented),
                //Self::Meteora(accounts) => Box::pin(accounts.get_account_details(config)),
                //Self::Raydium(accounts) => Box::pin(accounts.get_account_details(config)),
            })
        })
    }
}

impl Buyable for ProtocolAccounts {
    type Output = Vec<Instruction>;
    fn build_buy_ix(
        self,
        config: ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Instruction>>> + Send + 'static>> {
        Box::pin(async move {
            Ok(match self {
                Self::PumpFun(accounts) => accounts.build_buy_ix(config).await?,
                //Self::Moonshot(_accounts) => return Err(SemtexError::Unimplemented),
                //Self::Fluxbeam(_accounts) => return Err(SemtexError::Unimplemented),
                //Self::Meteora(accounts) => Box::pin(accounts.get_account_details(config)),
                //Self::Raydium(accounts) => Box::pin(accounts.get_account_details(config)),
            })
        })
    }

    fn set_timestamp(&mut self, timestamp: i64) {
        match self {
            Self::PumpFun(accounts) => accounts.set_timestamp(timestamp),
            //Self::Moonshot(accounts) => accounts.set_timestamp(timestamp),
            //Self::Fluxbeam(accounts) => accounts.set_timestamp(timestamp),
            //Self::Meteora(accounts) => accounts.set_timestamp(timestamp),
            //Self::Raydium(accounts) => accounts.set_timestamp(timestamp),
        }
    }
}

impl Sellable for ProtocolAccounts {
    type Output = Vec<Instruction>;
    fn build_sell_ix(
        self,
        config: ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Instruction>>> + Send + 'static>> {
        Box::pin(async move {
            Ok(match self {
                Self::PumpFun(accounts) => accounts.build_sell_ix(config).await?,
                //Self::Moonshot(_accounts) => return Err(SemtexError::Unimplemented),
                //Self::Fluxbeam(_accounts) => return Err(SemtexError::Unimplemented),
                //Self::Meteora(accounts) => Box::pin(accounts.get_account_details(config)),
                //Self::Raydium(accounts) => Box::pin(accounts.get_account_details(config)),
            })
        })
    }

    fn get_timestamp(&self) -> Option<i64> {
        match self {
            Self::PumpFun(accounts) => accounts.get_timestamp(),
            //Self::Moonshot(accounts) => accounts.get_timestamp(),
            //Self::Fluxbeam(accounts) => accounts.get_timestamp(),
            //Self::Meteora(accounts) => accounts.get_timestamp(),
            //Self::Raydium(accounts) => accounts.get_timestamp(),
        }
    }
}

impl GetDetails for ProtocolAccounts {
    fn get_details(&self) {
        match self {
            Self::PumpFun(accounts) => accounts.get_details(),
            //Self::Moonshot(accounts) => accounts.get_details(),
            //Self::Fluxbeam(accounts) => accounts.get_details(),
            //Self::Meteora(accounts) => accounts.get_details(),
            //Self::Raydium(accounts) => accounts.get_details(),
        }
    }
}
