use {
    crate::error::{Result, SemtexError},
    anchor_lang::prelude::*,
    solana_sdk::pubkey::Pubkey,
    std::str::FromStr,
};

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
            Self::Raydium => unimplemented!(),
            Self::Moonshot => MoonshotAccounts::LOG_CREATE_IX_IDX,
            Self::PumpFun => PumpFunAccounts::LOG_CREATE_IX_IDX,
            Self::Fluxbeam => FluxbeamAccounts::LOG_CREATE_IX_IDX,
            Self::Meteora => unimplemented!(),
        }
    }

    pub fn get_accounts(&self, accounts: &[String]) -> Result<Accounts> {
        Ok(match self {
            Self::Raydium => unimplemented!(),
            Self::Moonshot => Accounts::Moonshot(MoonshotAccounts::get_accounts(accounts)?),
            Self::PumpFun => Accounts::PumpFun(PumpFunAccounts::get_accounts(accounts)?),
            Self::Fluxbeam => Accounts::Fluxbeam(FluxbeamAccounts::get_accounts(accounts)?),
            Self::Meteora => unimplemented!(),
        })
    }
}

#[derive(Debug)]
pub enum Accounts {
    Moonshot(MoonshotAccounts),
    PumpFun(PumpFunAccounts),
    Fluxbeam(FluxbeamAccounts),
    //Meteora(MeteoraAccounts),
    //Raydium(RaydiumAccounts),
}

pub trait GetAccounts: Sized {
    fn get_accounts(accounts: &[String]) -> Result<Self>;
}

pub trait GetInstructionIndexes {
    fn get_instruction_indexes() -> Self;
}

#[derive(Debug)]
pub struct PumpFunAccounts {
    pub mint: Pubkey,
    pub bonding_curve: Pubkey,
    pub assc_bonding_curve: Pubkey,
    pub global: Pubkey,
}

impl PumpFunAccounts {
    pub const LOG_CREATE_IX_IDX: usize = 3;
    pub const LOG_CREATE_MINT_IDX: usize = 0;
    pub const LOG_CREATE_BONDING_CURVE_IDX: usize = 2;
    pub const LOG_CREATE_ASSC_BONDING_CURVE_IDX: usize = 3;
    pub const LOG_CREATE_GLOBAL_IDX: usize = 4;
}

impl GetAccounts for PumpFunAccounts {
    fn get_accounts(accounts: &[String]) -> Result<PumpFunAccounts> {
        Ok(Self {
            mint: Pubkey::from_str(&accounts[Self::LOG_CREATE_MINT_IDX])?,
            bonding_curve: Pubkey::from_str(&accounts[Self::LOG_CREATE_BONDING_CURVE_IDX])?,
            assc_bonding_curve: Pubkey::from_str(
                &accounts[Self::LOG_CREATE_ASSC_BONDING_CURVE_IDX],
            )?,
            global: Pubkey::from_str(&accounts[Self::LOG_CREATE_GLOBAL_IDX])?,
        })
    }
}

#[derive(Debug)]
pub struct FluxbeamAccounts {
    pub pool: Pubkey,
    pub mint_a: Pubkey,
    pub mint_b: Pubkey,
    pub token_a: Pubkey,
    pub token_b: Pubkey,
}

impl FluxbeamAccounts {
    pub const LOG_CREATE_IX_IDX: usize = 11;
    pub const LOG_CREATE_POOL_IDX: usize = 2;
    pub const LOG_CREATE_MINT_A_IDX: usize = 4;
    pub const LOG_CREATE_MINT_B_IDX: usize = 5;
    pub const LOG_CREATE_TOKEN_A_IDX: usize = 6;
    pub const LOG_CREATE_TOKEN_B_IDX: usize = 7;
}

impl GetAccounts for FluxbeamAccounts {
    fn get_accounts(accounts: &[String]) -> Result<FluxbeamAccounts> {
        Ok(Self {
            pool: Pubkey::from_str(&accounts[Self::LOG_CREATE_POOL_IDX])?,
            mint_a: Pubkey::from_str(&accounts[Self::LOG_CREATE_MINT_A_IDX])?,
            mint_b: Pubkey::from_str(&accounts[Self::LOG_CREATE_MINT_B_IDX])?,
            token_a: Pubkey::from_str(&accounts[Self::LOG_CREATE_TOKEN_A_IDX])?,
            token_b: Pubkey::from_str(&accounts[Self::LOG_CREATE_TOKEN_B_IDX])?,
        })
    }
}

#[derive(Debug)]
pub struct MoonshotAccounts {
    pub curve: Pubkey,
    pub mint: Pubkey,
    pub curve_ata: Pubkey,
    pub config: Pubkey,
}

impl MoonshotAccounts {
    pub const LOG_CREATE_IX_IDX: usize = 1;
    pub const LOG_CREATE_CURVE_IDX: usize = 2;
    pub const LOG_CREATE_MINT_IDX: usize = 3;
    pub const LOG_CREATE_CURVE_ATA_IDX: usize = 4;
    pub const LOG_CREATE_CONFIG_IDX: usize = 7;
}

impl GetAccounts for MoonshotAccounts {
    fn get_accounts(accounts: &[String]) -> Result<MoonshotAccounts> {
        Ok(Self {
            curve: Pubkey::from_str(&accounts[Self::LOG_CREATE_CURVE_IDX])?,
            mint: Pubkey::from_str(&accounts[Self::LOG_CREATE_MINT_IDX])?,
            curve_ata: Pubkey::from_str(&accounts[Self::LOG_CREATE_CURVE_ATA_IDX])?,
            config: Pubkey::from_str(&accounts[Self::LOG_CREATE_CONFIG_IDX])?,
        })
    }
}

#[derive(Debug, AnchorDeserialize)]
pub struct PumpFunGlobalAccount {
    pub initialized: bool,
    pub authority: Pubkey,
    pub fee_recipient: Pubkey,
    pub initial_virtual_token_reserves: u64,
    pub initial_virtual_sol_reserves: u64,
    pub initial_real_token_reserved: u64,
    pub total_token_supply: u64,
    pub fee_basis_points: u64,
}

#[derive(Debug, AnchorDeserialize)]
pub struct PumpFunBCAccount {
    pub virtual_token_reserves: u64,
    pub virtaul_sol_reserves: u64,
    pub real_token_reserves: u64,
    pub real_sol_reserves: u64,
    pub token_total_supply: u64,
    pub complete: bool,
}
