use {
    super::*,
    crate::{
        config::{keypair::get_keypair_file, ClientConfig},
        error::{Result, SemtexError},
        get_discriminator,
        types::Protocol,
    },
    anchor_lang::{prelude::*, AnchorDeserialize, AnchorSerialize},
    solana_client::nonblocking::rpc_client::RpcClient,
    solana_sdk::{
        commitment_config::CommitmentConfig,
        instruction::{AccountMeta, Instruction},
        pubkey::Pubkey,
        signature::Signer,
        transaction::Transaction,
    },
    spl_token_2022::{extension::StateWithExtensions, state::Mint},
    std::{future::Future, pin::Pin, str::FromStr},
    tokio::time::{sleep, timeout, Duration},
};

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct BuyArgs {
    amount: u64,
    max_sol_cost: u64,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct SellArgs {
    amount: u64,
    min_sol_output: u64,
}

#[derive(Clone, Debug)]
pub struct PumpFun {
    pub mint: (Pubkey, Option<Mint>, Option<Pubkey>),
    pub bonding_curve: (Pubkey, Option<PumpFunBCAccount>),
    pub assc_bonding_curve: Pubkey,
    pub global: (Pubkey, Option<PumpFunGlobalAccount>),
    pub event_authority: Pubkey,
}

impl GetAccounts for PumpFun {
    fn get_accounts(accounts: &[String]) -> Result<PumpFun> {
        if accounts.len() < 13 {
            return Err(SemtexError::MissingAccount);
        }
        Ok(Self {
            mint: (
                Pubkey::from_str(&accounts[Self::LOG_CREATE_MINT_IDX])?,
                None,
                None,
            ),
            bonding_curve: (
                Pubkey::from_str(&accounts[Self::LOG_CREATE_BONDING_CURVE_IDX])?,
                None,
            ),
            assc_bonding_curve: Pubkey::from_str(
                &accounts[Self::LOG_CREATE_ASSC_BONDING_CURVE_IDX],
            )?,
            global: (
                Pubkey::from_str(&accounts[Self::LOG_CREATE_GLOBAL_IDX])?,
                None,
            ),
            event_authority: Pubkey::from_str(&accounts[Self::LOG_CREATE_EVENT_AUTHORITY_IDX])?,
        })
    }
}

#[derive(Clone, Debug, AnchorDeserialize)]
pub struct PumpFunGlobalAccount {
    pub initialized: bool,
    pub authority: Pubkey,
    pub fee_recipient: Pubkey,
    pub initial_virtual_token_reserves: u64,
    pub initial_virtual_sol_reserves: u64,
    pub initial_real_token_reserves: u64,
    pub total_token_supply: u64,
    pub fee_basis_points: u64,
}

#[derive(Clone, Debug, AnchorDeserialize)]
pub struct PumpFunBCAccount {
    pub virtual_token_reserves: u64,
    pub virtual_sol_reserves: u64,
    pub real_token_reserves: u64,
    pub real_sol_reserves: u64,
    pub token_total_supply: u64,
    pub complete: bool,
}

impl PumpFun {
    pub const LOG_CREATE_IX_IDX: usize = 3;
    pub const LOG_CREATE_MINT_IDX: usize = 0;
    pub const LOG_CREATE_BONDING_CURVE_IDX: usize = 2;
    pub const LOG_CREATE_ASSC_BONDING_CURVE_IDX: usize = 3;
    pub const LOG_CREATE_GLOBAL_IDX: usize = 4;
    pub const LOG_CREATE_EVENT_AUTHORITY_IDX: usize = 12;
    pub const BUY_IX_IDX: usize = 3;
    pub const SELL_IX_IDX: usize = 4;

    fn get_buy_price(&self, amount: u64) -> Option<u64> {
        let product_of_reserves = self
            .bonding_curve
            .1
            .as_ref()?
            .virtual_sol_reserves
            .checked_div(self.bonding_curve.1.as_ref()?.virtual_token_reserves)?;
        let new_virtual_token_reserves = self
            .bonding_curve
            .1
            .as_ref()?
            .virtual_token_reserves
            .checked_sub(amount)?;
        let new_virtual_sol_reserves = product_of_reserves
            .checked_div(new_virtual_token_reserves)?
            .checked_add(1)?;
        if new_virtual_sol_reserves > self.bonding_curve.1.as_ref()?.virtual_sol_reserves {
            Some(
                new_virtual_sol_reserves
                    .checked_sub(self.bonding_curve.1.as_ref()?.virtual_sol_reserves)?,
            )
        } else {
            None
        }
    }

    fn apply_buy(&self, amount: u64) -> Option<(u64, u64)> {
        let token_amount = if amount > self.bonding_curve.1.as_ref()?.real_token_reserves {
            self.bonding_curve.1.as_ref()?.real_token_reserves
        } else {
            amount
        };
        let sol_amount = self.get_buy_price(token_amount)?;
        Some((token_amount, sol_amount))
    }

    fn get_sell_price(&self, amount: u64) -> Option<u64> {
        let sell_proportion = amount
            .checked_mul(self.global.1.as_ref()?.initial_virtual_token_reserves)?
            .checked_div(self.bonding_curve.1.as_ref()?.virtual_token_reserves)?;
        let sol_received = self
            .bonding_curve
            .1
            .as_ref()?
            .virtual_sol_reserves
            .checked_mul(sell_proportion)?
            .checked_div(self.global.1.as_ref()?.initial_virtual_token_reserves)?;
        Some(
            if sol_received < self.bonding_curve.1.as_ref()?.real_sol_reserves {
                sol_received
            } else {
                self.bonding_curve.1.as_ref()?.real_sol_reserves
            },
        )
    }
}

impl Buyable for PumpFun {
    type Output = ();
    fn execute_buy(
        self,
        config: ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + 'static + Send>> {
        tracing::info!("Executing buy for PumpFun: {}", &self.mint.0);
        Box::pin(async move {
            let client = RpcClient::new_with_timeouts_and_commitment(
                config.get_url(),
                tokio::time::Duration::from_secs(20),
                CommitmentConfig::confirmed(),
                tokio::time::Duration::from_secs(20),
            );
            let program_id = Pubkey::from_str(Protocol::PumpFun.into_str())?;
            let mut accounts = Vec::with_capacity(12);
            let keypair = get_keypair_file()?;
            let pubkey = keypair.pubkey();
            let balance = client.get_balance(&pubkey).await?;
            let amount = balance.checked_mul(2).ok_or(SemtexError::Overflow)?;
            let token_program = self.mint.2.ok_or(SemtexError::MissingAccount)?;

            let ata = spl_associated_token_account::get_associated_token_address_with_program_id(
                &pubkey,
                &self.mint.0,
                &token_program,
            );

            let create_ata_ix =
                spl_associated_token_account::instruction::create_associated_token_account(
                    &pubkey,
                    &pubkey,
                    &self.mint.0,
                    &token_program,
                );

            accounts.push(AccountMeta::new_readonly(self.global.0, false));
            accounts.push(AccountMeta::new(
                self.global
                    .1
                    .ok_or(SemtexError::MissingAccount)?
                    .fee_recipient,
                false,
            ));
            accounts.push(AccountMeta::new_readonly(self.mint.0, false));
            accounts.push(AccountMeta::new(self.bonding_curve.0, false));
            accounts.push(AccountMeta::new(self.assc_bonding_curve, false));
            accounts.push(AccountMeta::new(ata, false));
            accounts.push(AccountMeta::new(pubkey, true));
            accounts.push(AccountMeta::new_readonly(
                solana_program::system_program::ID,
                false,
            ));
            accounts.push(AccountMeta::new_readonly(token_program, false));
            accounts.push(AccountMeta::new_readonly(
                solana_program::sysvar::rent::ID,
                false,
            ));
            accounts.push(AccountMeta::new_readonly(self.event_authority, false));
            accounts.push(AccountMeta::new_readonly(program_id, false));

            let max_cost = amount
                .checked_div(10)
                .ok_or(SemtexError::Overflow)?
                .checked_add(amount)
                .ok_or(SemtexError::Overflow)?;

            let args = BuyArgs {
                amount,
                max_sol_cost: max_cost,
            };

            //let budget_limit_ix =
            //    solana_sdk::compute_budget::ComputeBudgetInstruction::set_compute_unit_limit(
            //        150_000,
            //    );

            //let budget_ix =
            //    solana_sdk::compute_budget::ComputeBudgetInstruction::set_compute_unit_price(
            //        880_000,
            //    );

            let ix_discriminator = get_discriminator("global", "buy");
            let mut ix_data = Vec::with_capacity(256);
            ix_data.extend_from_slice(&ix_discriminator);
            args.serialize(&mut ix_data)?;

            let buy_ix = Instruction {
                program_id,
                accounts,
                data: ix_data,
            };

            let tx = Transaction::new_signed_with_payer(
                &[create_ata_ix, buy_ix],
                Some(&pubkey),
                &[&keypair],
                client.get_latest_blockhash().await?,
            );

            let signature = client.send_and_confirm_transaction(&tx).await?;

            tracing::info!("Buy transaction signature: {:?}", signature);

            Ok(())
        })
    }
}

impl Sellable for PumpFun {
    type Output = ();
    fn execute_sell(
        self,
        config: ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + 'static>> {
        Box::pin(async move {
            tracing::info!("Executing sell for: {}", &self.mint.0);
            let program_id = Pubkey::from_str(Protocol::PumpFun.into_str())?;
            let mut accounts = Vec::with_capacity(11);
            let keypair = get_keypair_file()?;
            let pubkey = keypair.pubkey();
            let client =
                RpcClient::new_with_commitment(config.get_url(), CommitmentConfig::confirmed());
            let token_program = self.mint.2.ok_or(SemtexError::MissingAccount)?;
            let ata = spl_associated_token_account::get_associated_token_address_with_program_id(
                &pubkey,
                &self.mint.0,
                &token_program,
            );
            let balance = client.get_token_account_balance(&ata).await?;

            accounts.push(AccountMeta::new_readonly(self.global.0, false));
            accounts.push(AccountMeta::new(
                self.global
                    .1
                    .ok_or(SemtexError::MissingAccount)?
                    .fee_recipient,
                false,
            ));
            accounts.push(AccountMeta::new_readonly(self.mint.0, false));
            accounts.push(AccountMeta::new(self.bonding_curve.0, false));
            accounts.push(AccountMeta::new(self.assc_bonding_curve, false));
            accounts.push(AccountMeta::new(ata, false));
            accounts.push(AccountMeta::new(pubkey, true));
            accounts.push(AccountMeta::new_readonly(
                solana_program::system_program::ID,
                false,
            ));
            accounts.push(AccountMeta::new_readonly(
                spl_associated_token_account::ID,
                false,
            ));
            accounts.push(AccountMeta::new_readonly(token_program, false));
            accounts.push(AccountMeta::new_readonly(self.event_authority, false));
            accounts.push(AccountMeta::new_readonly(program_id, false));

            let close_ata_ix = {
                if &token_program == &spl_token::id() {
                    spl_token::instruction::close_account(
                        &token_program,
                        &ata,
                        &pubkey,
                        &pubkey,
                        &[&pubkey],
                    )
                    .map_err(|_| SemtexError::InstructionCreationError)?
                } else if &token_program == &spl_token_2022::id() {
                    spl_token_2022::instruction::close_account(
                        &token_program,
                        &ata,
                        &pubkey,
                        &pubkey,
                        &[&pubkey],
                    )
                    .map_err(|_| SemtexError::InstructionCreationError)?
                } else {
                    return Err(SemtexError::TokenProgramError);
                }
            };

            let amount = spl_token::ui_amount_to_amount(
                balance.ui_amount.ok_or(SemtexError::MissingAccount)?,
                self.mint.1.ok_or(SemtexError::MissingAccount)?.decimals,
            );

            let args = SellArgs {
                amount,
                min_sol_output: 1,
            };

            //let budget_limit_ix =
            //    solana_sdk::compute_budget::ComputeBudgetInstruction::set_compute_unit_limit(
            //        150_000,
            //    );
            //let budget_ix =
            //    solana_sdk::compute_budget::ComputeBudgetInstruction::set_compute_unit_price(
            //        880_000,
            //    );

            let ix_discriminator = get_discriminator("global", "sell");
            let mut ix_data = Vec::with_capacity(256);
            ix_data.extend_from_slice(&ix_discriminator);
            args.serialize(&mut ix_data)?;

            let ix = Instruction {
                program_id,
                accounts,
                data: ix_data,
            };

            let max_retries = 12;
            let sig_future = async {
                let mut retries = 0;
                loop {
                    let latest_blockhash = client.get_latest_blockhash().await?;

                    let tx = Transaction::new_signed_with_payer(
                        &[ix.clone(), close_ata_ix.clone()],
                        Some(&pubkey),
                        &[&keypair],
                        latest_blockhash,
                    );
                    match client.send_and_confirm_transaction(&tx).await {
                        Ok(sig) => return Ok(sig),
                        Err(e) if retries < max_retries => {
                            retries += 1;
                            tracing::warn!(
                                "Error sending transaction (attempt {}): {}. Retrying...",
                                retries,
                                e
                            );
                            sleep(Duration::from_millis(500)).await;
                        }
                        Err(e) => return Err(SemtexError::from(e)),
                    }
                }
            };

            let signature = sig_future.await?;

            tracing::info!("Sell transaction signature: {:?}", signature);

            Ok(())
        })
    }
}

impl GetAccountDetails for PumpFun {
    type Output = ();
    fn get_account_details(
        &mut self,
        config: ClientConfig,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + Send + '_>> {
        let url = config.get_url();
        let max_retries = 3;
        let retry_delay = Duration::from_millis(500);
        let total_timeout = Duration::from_secs(10);

        Box::pin(async move {
            let client = RpcClient::new_with_commitment(url, CommitmentConfig::confirmed());
            let accounts_future = async {
                let mut retries = 0;
                loop {
                    match client
                        .get_multiple_accounts_with_commitment(
                            &[self.mint.0, self.global.0, self.bonding_curve.0],
                            CommitmentConfig::confirmed(),
                        )
                        .await
                    {
                        Ok(infos) => return Ok(infos),
                        Err(e) if retries < max_retries => {
                            retries += 1;
                            tracing::warn!(
                                "Error getting transaction (attempt {}): {}. Retrying...",
                                retries,
                                e
                            );
                            sleep(retry_delay).await;
                        }
                        Err(e) => return Err(SemtexError::from(e)),
                    }
                }
            };

            let account_infos = match timeout(total_timeout, accounts_future).await {
                Ok(ac_infos) => ac_infos,
                Err(_) => Err(SemtexError::Timeout),
            };

            let details = account_infos?.value;

            let Some(mint) = details[0]
                .as_ref()
                .map(|acc| StateWithExtensions::<Mint>::unpack(&acc.data))
            else {
                return Err(SemtexError::MissingAccount);
            };

            let Some(global) = details[1]
                .as_ref()
                .map(|acc| PumpFunGlobalAccount::try_from_slice(&acc.data[8..]))
            else {
                return Err(SemtexError::MissingAccount);
            };

            let Some(bonding_curve) = details[2]
                .as_ref()
                .map(|acc| PumpFunBCAccount::try_from_slice(&acc.data[8..]))
            else {
                return Err(SemtexError::MissingAccount);
            };

            let token_program = details[0].as_ref().map(|acc| acc.owner);

            tracing::debug!("{:?}", details[0]);
            self.mint.1 = Some(mint?.base);
            self.mint.2 = token_program;
            self.global.1 = Some(global?);
            self.bonding_curve.1 = Some(bonding_curve?);

            tracing::debug!("PumpFun account details: {:?}", self);

            Ok(())
        })
    }
}

impl GetDetails for PumpFun {
    fn get_details(&self) {
        tracing::info!("{}", format!(
            "Protocol: PumpFun\n 
            Mint: {}",
            self.mint.0,
        ));
    }
}
