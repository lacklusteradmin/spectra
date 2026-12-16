//! Solana send: native SOL transfer, token transfers (planned under the
//! mint's Token-2022 rules in `solana_token`), message compilation and
//! Ed25519 signing.

use crate::send::error::SendError;

use crate::send::keys::Ed25519Seed;

use crate::api::solana_json_rpc::{SolanaClient, TOKEN_PROGRAMS};
use crate::derivation::solana::decode_b58_32;

// ── Transaction builder

/// Build a signed Solana legacy transaction for a native SOL transfer.
///
/// Wire format (legacy):
///   compact_u16(num_sigs) || sig[0..64] || message_bytes
///
/// Message:
///   [header: 3 bytes] [compact_u16(num_accounts)] [accounts..] [blockhash: 32]
///   [compact_u16(num_instructions)] [instruction: program_id_idx | compact_u16(accounts) | compact_u16(data)]
#[cfg(test)]
pub fn build_sol_transfer(
    from: &[u8; 32],
    to: &[u8; 32],
    lamports: u64,
    recent_blockhash_b58: &str,
    private_key: &Ed25519Seed,
) -> Result<Vec<u8>, SendError> {
    let mut data = 2u32.to_le_bytes().to_vec();
    data.extend_from_slice(&lamports.to_le_bytes());
    compile_and_sign(
        from,
        &[(*from, true), (*to, true), ([0; 32], false)],
        &[(2, vec![0, 1], data)],
        recent_blockhash_b58,
        private_key,
    )
}

// ── SPL helpers: ATA derivation and SPL Transfer transaction builder

/// Associated Token Account program id (decoded base58).
pub const ASSOCIATED_TOKEN_PROGRAM_ID: [u8; 32] = [
    140, 151, 37, 143, 78, 36, 137, 241, 187, 61, 16, 41, 20, 142, 13, 131, 11, 90, 19, 153, 218,
    255, 16, 132, 4, 142, 123, 216, 219, 233, 248, 89,
];

/// Derive the Associated Token Account for a (wallet, mint) pair.
///
/// PDA seeds = [wallet, TOKEN_PROGRAM_ID, mint], program = ASSOCIATED_TOKEN_PROGRAM_ID.
pub fn derive_associated_token_account(
    wallet: &[u8; 32],
    mint: &[u8; 32],
    token_program: &[u8; 32],
) -> Result<[u8; 32], SendError> {
    find_program_address(&[wallet, token_program, mint], &ASSOCIATED_TOKEN_PROGRAM_ID)
}

/// `Pubkey::find_program_address`: the first bump from 255 down whose
/// address is off the curve, so no key can sign for it. Seeds are at most 32
/// bytes each and, with the bump, at most 16.
pub(crate) fn find_program_address(
    seeds: &[&[u8]],
    program: &[u8; 32],
) -> Result<[u8; 32], SendError> {
    use sha2::{Digest, Sha256};
    if seeds.len() >= 16 || seeds.iter().any(|seed| seed.len() > 32) {
        return Err(SendError::invalid("Invalid Solana program address seeds"));
    }
    for bump in (0u8..=255u8).rev() {
        let mut h = Sha256::new();
        for s in seeds {
            h.update(s);
        }
        h.update([bump]);
        h.update(program);
        h.update(b"ProgramDerivedAddress");
        let digest: [u8; 32] = h.finalize().into();
        if is_off_curve(&digest) {
            return Ok(digest);
        }
    }
    Err(SendError::Internal("failed to find PDA bump".into()))
}

/// An ed25519 point is "off-curve" if CompressedEdwardsY::decompress returns None.
/// PDAs are valid only when the resulting point is off-curve (so they cannot
/// coincide with a real pubkey).
pub(crate) fn is_off_curve(bytes: &[u8; 32]) -> bool {
    use curve25519_dalek::edwards::CompressedEdwardsY;
    CompressedEdwardsY::from_slice(bytes)
        .ok()
        .and_then(|p| p.decompress())
        .is_none()
}

/// Build a signed Solana legacy transaction that
///   1. Issues an Associated Token Account Create-Idempotent instruction
///      so the destination ATA is materialized if needed,
///   2. Issues an SPL Token `TransferChecked` instruction for the transfer.
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub fn build_spl_transfer_checked(
    from_owner: &[u8; 32],
    to_owner: &[u8; 32],
    mint: &[u8; 32],
    source_ata: &[u8; 32],
    dest_ata: &[u8; 32],
    token_program: &[u8; 32],
    amount_raw: u64,
    decimals: u8,
    recent_blockhash_b58: &str,
    private_key: &Ed25519Seed,
) -> Result<Vec<u8>, SendError> {
    let mut data = vec![12];
    data.extend_from_slice(&amount_raw.to_le_bytes());
    data.push(decimals);
    compile_and_sign(
        from_owner,
        &[
            (*from_owner, true),
            (*dest_ata, true),
            (*source_ata, true),
            (*to_owner, false),
            (*mint, false),
            ([0; 32], false),
            (*token_program, false),
            (ASSOCIATED_TOKEN_PROGRAM_ID, false),
        ],
        &[
            (7, vec![0, 1, 3, 4, 5, 6], vec![1]),
            (6, vec![2, 4, 1, 0], data),
        ],
        recent_blockhash_b58,
        private_key,
    )
}

/// Compile account identities once across all instructions. Aliases merge
/// writable privileges, then every instruction is remapped to the unique keys.
/// These transfer instructions have exactly one signer: the fee payer.
#[cfg(test)]
fn compile_and_sign(
    payer: &[u8; 32],
    account_metas: &[([u8; 32], bool)],
    instructions: &[(usize, Vec<usize>, Vec<u8>)],
    blockhash: &str,
    key: &Ed25519Seed,
) -> Result<Vec<u8>, SendError> {
    PreparedSolanaTransaction {
        payer: *payer,
        blockhash: blockhash.into(),
        message: compile_message(payer, account_metas, instructions, blockhash)?,
        account_seed: None,
        network_fee: None,
        stake_rent: None,
        token: None,
    }
    .sign(key)
}

pub(crate) fn prepare_staking_data(
    owner: &str,
    target: &str,
    amount: u64,
    rent: u64,
    blockhash: &str,
    seed: Option<&str>,
    action: crate::staking::StakingAction,
) -> Result<PreparedSolanaTransaction, SendError> {
    use sha2::{Digest, Sha256};
    let payer = decode_b58_32(owner)?;
    let target = decode_b58_32(target)?;
    let program = decode_b58_32(
        crate::registry::Chain::Solana
            .solana_stake_program()
            .map_err(SendError::invalid)?,
    )?;
    let (metas, instructions) = match action {
        crate::staking::StakingAction::Stake => {
            let seed = seed
                .filter(|s| !s.is_empty() && s.len() <= 32)
                .ok_or_else(|| SendError::invalid("Missing Solana stake-account seed"))?;
            let account: [u8; 32] = Sha256::new()
                .chain_update(payer)
                .chain_update(seed.as_bytes())
                .chain_update(program)
                .finalize()
                .into();
            let mut create = 3u32.to_le_bytes().to_vec();
            create.extend(payer);
            create.extend((seed.len() as u64).to_le_bytes());
            create.extend(seed.as_bytes());
            create.extend(
                amount
                    .checked_add(rent)
                    .ok_or_else(|| SendError::invalid("Solana stake plus rent overflow"))?
                    .to_le_bytes(),
            );
            create.extend(200u64.to_le_bytes());
            create.extend(program);
            let mut initialize = 0u32.to_le_bytes().to_vec();
            initialize.extend(payer);
            initialize.extend(payer);
            initialize.extend([0; 48]);
            (
                vec![
                    (payer, true),
                    (account, true),
                    ([0; 32], false),
                    (program, false),
                    (target, false),
                ],
                vec![
                    (2, vec![0, 1], create),
                    (3, vec![1], initialize),
                    (3, vec![1, 4, 0], 2u32.to_le_bytes().to_vec()),
                ],
            )
        }
        crate::staking::StakingAction::Unstake => (
            vec![(payer, true), (target, true), (program, false)],
            vec![(2, vec![1, 0], 5u32.to_le_bytes().to_vec())],
        ),
        crate::staking::StakingAction::Withdraw => {
            if amount == 0 {
                return Err(SendError::invalid("Solana withdrawal must be positive"));
            }
            let mut data = 4u32.to_le_bytes().to_vec();
            data.extend(amount.to_le_bytes());
            (
                vec![(payer, true), (target, true), (program, false)],
                vec![(2, vec![1, 0, 0], data)],
            )
        }
        _ => return Err(SendError::invalid("Solana rewards compound into stake")),
    };
    Ok(PreparedSolanaTransaction {
        payer,
        blockhash: blockhash.into(),
        message: compile_message(&payer, &metas, &instructions, blockhash)?,
        account_seed: seed.map(str::to_string),
        network_fee: None,
        stake_rent: Some(rent),
        token: None,
    })
}

pub(crate) fn stake_account_address(owner: &str, seed: &str) -> Result<String, SendError> {
    use sha2::{Digest, Sha256};
    let program = decode_b58_32(
        crate::registry::Chain::Solana
            .solana_stake_program()
            .map_err(SendError::invalid)?,
    )?;
    Ok(bs58::encode(
        Sha256::new()
            .chain_update(decode_b58_32(owner)?)
            .chain_update(seed.as_bytes())
            .chain_update(program)
            .finalize(),
    )
    .into_string())
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct PreparedSolanaTransaction {
    pub payer: [u8; 32],
    pub blockhash: String,
    pub message: Vec<u8>,
    pub account_seed: Option<String>,
    pub network_fee: Option<u64>,
    pub stake_rent: Option<u64>,
    /// The token transfer the message is, checked again before signing.
    pub token: Option<super::solana_token::PreparedSolanaTokenTransfer>,
}
impl PreparedSolanaTransaction {
    pub fn sign(&self, key: &Ed25519Seed) -> Result<Vec<u8>, SendError> {
        key.require_public_key(&self.payer)?;
        let mut tx = vec![1];
        tx.extend(key.sign(&self.message));
        tx.extend(&self.message);
        Ok(tx)
    }
}

pub(crate) async fn prepare_transfer(
    client: &SolanaClient,
    from: &str,
    to: &str,
    amount: u64,
    token: Option<(&str, u8)>,
) -> Result<PreparedSolanaTransaction, SendError> {
    let payer = decode_b58_32(from)?;
    let recipient = decode_b58_32(to)?;
    let token = match token {
        Some((mint, decimals)) => Some(
            super::solana_token::PreparedSolanaTokenTransfer::plan(
                client, &payer, &recipient, mint, decimals, amount,
            )
            .await?,
        ),
        None => None,
    };
    if token.is_none() {
        native_transfer_can_land(client, &payer, &recipient, amount).await?;
    }
    let blockhash = client.fetch_recent_blockhash().await?;
    let message = match &token {
        Some(token) => token.message(&payer, &recipient, &blockhash)?,
        None => {
            let mut data = 2u32.to_le_bytes().to_vec();
            data.extend(amount.to_le_bytes());
            compile_message(
                &payer,
                &[(payer, true), (recipient, true), ([0; 32], false)],
                &[(2, vec![0, 1], data)],
                &blockhash,
            )?
        }
    };
    if let Some(hook) = token.as_ref().and_then(|token| token.hook.as_ref())
        && let Some(error) = client.simulate_message(&message).await?
    {
        return Err(SendError::Invalid(crate::error::LocalizableMessage::new(
            "The token's transfer hook program %@ refused this transfer: %@",
            [hook.program.as_str(), error.as_str()],
        )));
    }
    Ok(PreparedSolanaTransaction {
        payer,
        blockhash,
        message,
        account_seed: None,
        network_fee: None,
        stake_rent: None,
        token,
    })
}

/// Refuse a recipient that is not a wallet, and say whether anything is at
/// the address. A token transfer credits the associated account derived
/// from the recipient's address, which only that address can sign for, and
/// SOL sits at the address itself. A token account or a mint never signs:
/// what is sent to one stays there, or waits on the account being closed.
/// An account another program owns gives up what it holds only if that
/// program was written to, which nothing here can tell. An address with
/// nothing at it is a wallet not yet funded when a key can exist for it,
/// and no one's when it is off the curve.
pub(crate) async fn recipient_is_a_wallet(
    client: &SolanaClient,
    recipient: &[u8; 32],
) -> Result<bool, SendError> {
    const SYSTEM_PROGRAM: [u8; 32] = [0; 32];
    match client
        .fetch_account_owner(&bs58::encode(recipient).into_string())
        .await?
    {
        Some(SYSTEM_PROGRAM) => Ok(true),
        None if !is_off_curve(recipient) => Ok(false),
        Some(owner) if TOKEN_PROGRAMS.contains(&bs58::encode(owner).into_string().as_str()) => {
            Err(SendError::invalid(
                "The recipient address is a token account or a mint, not a wallet; send to the wallet address that owns it",
            ))
        }
        Some(_) => Err(SendError::invalid(
            "The recipient address is an account a program owns, not a wallet; what is sent to it may be out of anyone's reach",
        )),
        None => Err(SendError::invalid(
            "The recipient address has no key and no account on the network; what is sent to it may be out of anyone's reach",
        )),
    }
}

/// Refuse a SOL transfer of `amount` lamports from `payer` to `recipient`
/// that the network would refuse, read before it is built and again before
/// it is signed: a recipient that is not a wallet or that the amount does
/// not open, and a sender whose SOL does not pay it.
pub(crate) async fn native_transfer_can_land(
    client: &SolanaClient,
    payer: &[u8; 32],
    recipient: &[u8; 32],
    amount: u64,
) -> Result<(), SendError> {
    native_recipient_can_be_paid(client, recipient, amount).await?;
    sender_pays(client, payer, SolDebit::Payment(amount)).await
}

/// A SOL transfer's recipient: a wallet, and when nothing is at its address
/// yet, an amount that opens the account. An account the transfer creates
/// must end it holding at least an empty account's rent-exempt minimum
/// (agave's rent-state check: no account goes from nothing to below it). An
/// account already there takes any amount: one holding less than the
/// minimum counts as exempt and may be credited (SIMD-0392).
async fn native_recipient_can_be_paid(
    client: &SolanaClient,
    recipient: &[u8; 32],
    amount: u64,
) -> Result<(), SendError> {
    if recipient_is_a_wallet(client, recipient).await? {
        return Ok(());
    }
    let minimum = client.fetch_rent_exemption(0).await?;
    if amount < minimum {
        return Err(SendError::refused(
            "%@ is not on the network yet: a payment of at least %@ %@ creates it.",
            [
                bs58::encode(recipient).into_string(),
                sol(u128::from(minimum)),
                crate::registry::Chain::Solana.coin_symbol().to_string(),
            ],
        ));
    }
    Ok(())
}

/// What a transaction does to the sender's SOL besides taking its fee.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SolDebit {
    /// SOL paid to the recipient.
    Payment(u64),
    /// A token payment, depositing the rent of the recipient's token account
    /// when it opens one.
    TokenAccountRent(Option<u64>),
    /// A new stake account: the stake, and the rent-exempt minimum of the
    /// account's size, which the account keeps.
    Stake { amount: u64, rent: u64 },
    /// SOL the transaction returns to the sender after its fee is taken: a
    /// stake withdrawn to it, or the rent of the token accounts it closes.
    /// Nothing for one that moves no SOL of the sender's, a deactivation.
    Credit(u64),
}

/// `lamports` as an exact decimal of SOL.
pub(crate) fn sol(lamports: u128) -> String {
    crate::amount::decimal::from_units(
        lamports,
        u32::from(crate::registry::Chain::Solana.native_decimals()),
    )
}

/// Whether the network lets an account of no data hold `lamports` after a
/// debit, where `kept` is an empty account's rent-exempt minimum: nothing,
/// or at least that. Since SIMD-0392 an account below the minimum counts as
/// exempt before a transaction, so a debit may not leave it below the
/// minimum either, short of emptying it.
fn may_hold(lamports: u128, kept: u128) -> bool {
    lamports == 0 || lamports >= kept
}

/// The most SOL an account holding `balance` lamports can send, paying a
/// `fee`: all of it after the fee, which empties the account, when what the
/// fee leaves may be held, and otherwise none. The fee is taken before the
/// transaction runs and that balance is checked then, so an account the fee
/// would leave below `kept` sends nothing. A maximum above zero is at least
/// `kept`, which opens a recipient's account too.
pub(crate) fn native_maximum(balance: u64, fee: u64, kept: u64) -> u64 {
    let after_fee = balance.saturating_sub(fee);
    if may_hold(u128::from(after_fee), u128::from(kept)) {
        after_fee
    } else {
        0
    }
}

/// Refuse a sender whose SOL does not pay a one-signature transaction's fee
/// (it sets no compute-unit price) and `debit`, or that the network would
/// refuse for what it leaves, as [`sender_pays_fee`] reads it.
pub(crate) async fn sender_pays(
    client: &SolanaClient,
    owner: &[u8; 32],
    debit: SolDebit,
) -> Result<(), SendError> {
    sender_pays_fee(client, owner, lamports_per_signature()?, debit).await
}

/// Refuse a sender whose SOL does not pay `fee` and `debit`, or that the
/// network would refuse for what it leaves. The runtime takes the fee before
/// the transaction runs and checks the account then, before anything the
/// transaction returns to it comes back (agave's `validate_fee_payer`), and
/// checks it again after (its rent-state check of each writable account):
/// each time it may hold only what [`may_hold`] allows.
pub(crate) async fn sender_pays_fee(
    client: &SolanaClient,
    owner: &[u8; 32],
    fee: u64,
    debit: SolDebit,
) -> Result<(), SendError> {
    let symbol = crate::registry::Chain::Solana.coin_symbol();
    let fee = u128::from(fee);
    let (taken, returned) = match debit {
        SolDebit::Payment(amount) => (u128::from(amount), 0),
        SolDebit::TokenAccountRent(rent) => (u128::from(rent.unwrap_or(0)), 0),
        SolDebit::Stake { amount, rent } => (u128::from(amount) + u128::from(rent), 0),
        SolDebit::Credit(lamports) => (0, u128::from(lamports)),
    };
    let cost = fee + taken;
    let balance = u128::from(
        client
            .fetch_balance(&bs58::encode(owner).into_string())
            .await?
            .lamports,
    );
    let Some(left) = balance.checked_sub(cost) else {
        return Err(SendError::InsufficientFunds(match debit {
            SolDebit::Payment(_) => crate::error::LocalizableMessage::new(
                "Insufficient %@ for the amount plus the network fee (requires %@ %@).",
                [symbol, sol(cost).as_str(), symbol],
            ),
            SolDebit::TokenAccountRent(None) | SolDebit::Credit(_) => {
                "Insufficient SOL for the network fee".into()
            }
            SolDebit::TokenAccountRent(Some(rent)) => crate::error::LocalizableMessage::new(
                "Insufficient %@ for the network fee and the %@ %@ that opens the recipient's token account (requires %@ %@).",
                [
                    symbol,
                    sol(u128::from(rent)).as_str(),
                    symbol,
                    sol(cost).as_str(),
                    symbol,
                ],
            ),
            SolDebit::Stake { .. } => {
                "Insufficient native balance for staking and network fee".into()
            }
        }));
    };
    let after_fee = balance - fee;
    let left = left + returned;
    if after_fee > 0 || left > 0 {
        let kept = u128::from(client.fetch_rent_exemption(0).await?);
        if !may_hold(after_fee, kept) || !may_hold(left, kept) {
            return Err(SendError::InsufficientFunds(
                crate::error::LocalizableMessage::new(
                    "Insufficient %@ to leave the %@ %@ the account must keep after this send (requires %@ %@).",
                    [
                        symbol,
                        sol(kept).as_str(),
                        symbol,
                        sol(cost + kept).as_str(),
                        symbol,
                    ],
                ),
            ));
        }
    }
    Ok(())
}

/// What one signature costs, in lamports: the registry's fee for a
/// transaction that signs once and sets no compute-unit price.
fn lamports_per_signature() -> Result<u64, SendError> {
    crate::registry::Chain::Solana
        .static_fee_units()
        .and_then(|fee| u64::try_from(fee).ok())
        .ok_or_else(|| SendError::Internal("Solana transaction fee unavailable".into()))
}

/// The most compute units a transaction can be charged for, ComputeBudget's
/// `MAX_COMPUTE_UNIT_LIMIT`: a larger limit is cut to it.
const MAX_COMPUTE_UNIT_LIMIT: u64 = 1_400_000;

/// The most a legacy message pays in fees, in lamports, as the runtime
/// charges it (agave's `calculate_fee_details`): each signature it requires
/// at [`lamports_per_signature`], and a ComputeBudget unit price in
/// micro-lamports times the unit limit, rounded up to a lamport. A limit
/// the message does not set is counted at [`MAX_COMPUTE_UNIT_LIMIT`], so a
/// price without one is priced high, never low. `None` for what this cannot
/// price: a versioned or malformed message, a ComputeBudget instruction
/// repeated or not read here, or a precompile instruction, whose signatures
/// are charged too.
pub(crate) fn message_fee_at_most(message: &[u8]) -> Option<u64> {
    struct Reader<'a>(&'a [u8]);
    impl<'a> Reader<'a> {
        fn take(&mut self, count: usize) -> Option<&'a [u8]> {
            let (taken, rest) = self.0.split_at_checked(count)?;
            self.0 = rest;
            Some(taken)
        }
        fn byte(&mut self) -> Option<u8> {
            self.take(1).map(|taken| taken[0])
        }
        fn compact_u16(&mut self) -> Option<usize> {
            let mut value = 0;
            for shift in [0, 7, 14] {
                let byte = self.byte()?;
                value |= usize::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    return Some(value);
                }
            }
            None
        }
    }
    let program = |id: &str| decode_b58_32(id).ok();
    let compute_budget = program("ComputeBudget111111111111111111111111111111")?;
    let precompiles = [
        program("Ed25519SigVerify111111111111111111111111111")?,
        program("KeccakSecp256k11111111111111111111111111111")?,
        program("Secp256r1SigVerify1111111111111111111111111")?,
    ];
    let mut message = Reader(message);
    let signatures = message.byte()?;
    // A versioned message's first byte is its version, with the top bit set.
    if signatures & 0x80 != 0 {
        return None;
    }
    message.take(2)?;
    let keys = message.compact_u16()?;
    let keys = message.take(keys.checked_mul(32)?)?;
    message.take(32)?;
    let (mut limit, mut price) = (None, None);
    for _ in 0..message.compact_u16()? {
        let index = usize::from(message.byte()?);
        let id = keys.get(index * 32..index * 32 + 32)?;
        let accounts = message.compact_u16()?;
        message.take(accounts)?;
        let length = message.compact_u16()?;
        let data = message.take(length)?;
        if precompiles.iter().any(|precompile| precompile == id) {
            return None;
        }
        if id != compute_budget {
            continue;
        }
        match data {
            [2, units @ ..] if limit.is_none() => {
                limit = Some(u64::from(u32::from_le_bytes(units.try_into().ok()?)));
            }
            [3, micro_lamports @ ..] if price.is_none() => {
                price = Some(u64::from_le_bytes(micro_lamports.try_into().ok()?));
            }
            // A heap frame or a loaded-data limit, which cost nothing.
            [1 | 4, _, _, _, _] => {}
            _ => return None,
        }
    }
    if !message.0.is_empty() {
        return None;
    }
    let units = limit
        .unwrap_or(MAX_COMPUTE_UNIT_LIMIT)
        .min(MAX_COMPUTE_UNIT_LIMIT);
    let priority = (u128::from(price.unwrap_or(0)) * u128::from(units)).div_ceil(1_000_000);
    u64::from(signatures)
        .checked_mul(lamports_per_signature().ok()?)?
        .checked_add(u64::try_from(priority).ok()?)
}

/// `TransferChecked`, or on a mint with a transfer-fee extension
/// `TransferCheckedWithFee` stating the fee. Both take the same accounts:
/// source, mint, destination, owner.
///
/// Stating the fee is the point: Token-2022 recomputes it when the
/// transaction executes and fails the transfer on any mismatch, so a fee
/// changed after review cannot withhold more from the recipient than the
/// review said.
pub(crate) fn token_transfer_data(amount: u64, decimals: u8, fee: Option<u64>) -> Vec<u8> {
    // Token-2022 `TransferFeeExtension` (26), sub-instruction
    // `TransferCheckedWithFee` (1); the base `TransferChecked` is 12.
    let mut data = if fee.is_some() { vec![26, 1] } else { vec![12] };
    data.extend(amount.to_le_bytes());
    data.push(decimals);
    if let Some(fee) = fee {
        data.extend(fee.to_le_bytes());
    }
    data
}

/// The most token accounts one transaction closes, well inside a legacy
/// transaction's 1232 bytes.
pub(crate) const MAX_CLOSED_ACCOUNTS: usize = 20;

/// Empty token accounts closed into their owner, and what the message was
/// compiled from, so it can be compiled again and compared before signing.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct PreparedSolanaAccountClosure {
    /// Each closed account and the token program that owns it, base58.
    pub accounts: Vec<(String, String)>,
    pub transaction: PreparedSolanaTransaction,
}

impl PreparedSolanaAccountClosure {
    pub(crate) fn prepare(
        owner: &str,
        accounts: Vec<(String, String)>,
        blockhash: &str,
        network_fee: u64,
    ) -> Result<Self, SendError> {
        let message = close_accounts_message(owner, &accounts, blockhash)?;
        Ok(Self {
            transaction: PreparedSolanaTransaction {
                payer: decode_b58_32(owner)?,
                blockhash: blockhash.into(),
                message,
                account_seed: None,
                network_fee: Some(network_fee),
                stake_rent: None,
                token: None,
            },
            accounts,
        })
    }

    /// Whether the message is exactly these closures, from `owner`.
    pub(crate) fn is_exact(&self, owner: &str) -> bool {
        close_accounts_message(owner, &self.accounts, &self.transaction.blockhash)
            .is_ok_and(|message| message == self.transaction.message)
    }
}

/// One SPL `CloseAccount` (9) per account: the account, its rent's
/// destination (the owner) and the owner signing.
fn close_accounts_message(
    owner: &str,
    accounts: &[(String, String)],
    blockhash: &str,
) -> Result<Vec<u8>, SendError> {
    if accounts.is_empty() || accounts.len() > MAX_CLOSED_ACCOUNTS {
        return Err(SendError::invalid(
            "Invalid number of Solana accounts to close",
        ));
    }
    let payer = decode_b58_32(owner)?;
    let mut metas = vec![(payer, true)];
    let mut instructions = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (account, program) in accounts {
        if !TOKEN_PROGRAMS.contains(&program.as_str()) {
            return Err(SendError::invalid("Not a token program"));
        }
        let account = decode_b58_32(account)?;
        if account == payer || !seen.insert(account) {
            return Err(SendError::invalid("Invalid Solana account to close"));
        }
        metas.push((account, true));
        metas.push((decode_b58_32(program)?, false));
        instructions.push((metas.len() - 1, vec![metas.len() - 2, 0, 0], vec![9]));
    }
    compile_message(&payer, &metas, &instructions, blockhash)
}

pub(crate) fn compile_message(
    payer: &[u8; 32],
    account_metas: &[([u8; 32], bool)],
    instructions: &[(usize, Vec<usize>, Vec<u8>)],
    blockhash: &str,
) -> Result<Vec<u8>, SendError> {
    let blockhash = decode_b58_32(blockhash)?;
    let mut accounts = vec![(*payer, true)];
    for (pubkey, writable) in account_metas {
        if let Some(existing) = accounts.iter_mut().find(|a| a.0 == *pubkey) {
            existing.1 |= writable;
        } else {
            accounts.push((*pubkey, *writable));
        }
    }
    // Stable sort: signer first, followed by writable and readonly unsigned.
    accounts.sort_by_key(|(pubkey, writable)| (pubkey != payer, !writable));
    let readonly = accounts.iter().filter(|a| !a.1).count();
    let mut msg = vec![1, 0, readonly as u8];
    msg.extend(compact_u16(accounts.len()));
    for (pubkey, _) in &accounts {
        msg.extend(pubkey);
    }
    msg.extend(blockhash);
    msg.extend(compact_u16(instructions.len()));
    let index = |original: usize| -> u8 {
        accounts
            .iter()
            .position(|a| a.0 == account_metas[original].0)
            .expect("registered account") as u8
    };
    for (program, metas, data) in instructions {
        msg.push(index(*program));
        msg.extend(compact_u16(metas.len()));
        msg.extend(metas.iter().map(|i| index(*i)));
        msg.extend(compact_u16(data.len()));
        msg.extend(data);
    }
    Ok(msg)
}

/// Solana's compact-u16: LEB128 of a count no transaction lets past
/// `u16::MAX`.
fn compact_u16(val: usize) -> Vec<u8> {
    super::leb128::encode(u64::from(val as u16))
}

#[cfg(test)]
mod token_transfer_data_tests {
    use super::*;

    /// Closing an SPL and a Token-2022 account, as @solana/web3.js compiles
    /// and signs it.
    #[test]
    fn closing_token_accounts_matches_web3_js() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/solana-close-accounts.json"
        ))
        .unwrap();
        let text = |value: &serde_json::Value| value.as_str().unwrap().to_string();
        let accounts: Vec<(String, String)> = fixture["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| (text(&row["account"]), text(&row["program"])))
            .collect();
        let owner = text(&fixture["owner"]);
        let prepared = PreparedSolanaAccountClosure::prepare(
            &owner,
            accounts.clone(),
            &text(&fixture["blockhash"]),
            5000,
        )
        .unwrap();
        assert_eq!(
            hex::encode(&prepared.transaction.message),
            text(&fixture["message"])
        );
        assert!(prepared.is_exact(&owner));
        let key = Ed25519Seed::from_hex(&text(&fixture["seed"])).unwrap();
        assert_eq!(
            hex::encode(prepared.transaction.sign(&key).unwrap()),
            text(&fixture["signed"])
        );
        // Not a token program, the owner itself, or one account twice.
        let blockhash = text(&fixture["blockhash"]);
        let system = "11111111111111111111111111111111".to_string();
        assert!(
            PreparedSolanaAccountClosure::prepare(
                &owner,
                vec![(accounts[0].0.clone(), system)],
                &blockhash,
                0
            )
            .is_err()
        );
        assert!(
            PreparedSolanaAccountClosure::prepare(
                &owner,
                vec![(owner.clone(), accounts[0].1.clone())],
                &blockhash,
                0
            )
            .is_err()
        );
        assert!(
            PreparedSolanaAccountClosure::prepare(
                &owner,
                vec![accounts[0].clone(), accounts[0].clone()],
                &blockhash,
                0
            )
            .is_err()
        );
    }

    /// Byte layouts from spl-token-2022's `TokenInstruction::TransferChecked`
    /// and `TransferFeeInstruction::TransferCheckedWithFee` packing.
    #[test]
    fn transfer_checked_and_with_fee_layouts() {
        let amount = 0x0102_0304_0506_0708u64;
        let mut plain = vec![12];
        plain.extend([8, 7, 6, 5, 4, 3, 2, 1]);
        plain.push(6);
        assert_eq!(token_transfer_data(amount, 6, None), plain);
        let mut with_fee = vec![26, 1];
        with_fee.extend([8, 7, 6, 5, 4, 3, 2, 1]);
        with_fee.push(6);
        with_fee.extend([0x39, 0x30, 0, 0, 0, 0, 0, 0]);
        assert_eq!(token_transfer_data(amount, 6, Some(12345)), with_fee);
    }
}

#[cfg(test)]
mod fee_tests {
    use super::*;

    /// A transfer of one lamport from a payer to another account, with
    /// these ComputeBudget instructions first, and `signers` signatures.
    fn transfer_with(signers: u8, budget: &[Vec<u8>]) -> Vec<u8> {
        let (payer, other) = ([7; 32], [9; 32]);
        let compute_budget = decode_b58_32("ComputeBudget111111111111111111111111111111").unwrap();
        let mut transfer = 2u32.to_le_bytes().to_vec();
        transfer.extend(1u64.to_le_bytes());
        let mut instructions: Vec<_> = budget
            .iter()
            .map(|data| (3, vec![], data.clone()))
            .collect();
        instructions.push((2, vec![0, 1], transfer));
        let mut message = compile_message(
            &payer,
            &[
                (payer, true),
                (other, true),
                ([0; 32], false),
                (compute_budget, false),
            ],
            &instructions,
            &bs58::encode([3; 32]).into_string(),
        )
        .unwrap();
        message[0] = signers;
        message
    }

    fn limit(units: u32) -> Vec<u8> {
        [&[2][..], &units.to_le_bytes()].concat()
    }

    fn price(micro_lamports: u64) -> Vec<u8> {
        [&[3][..], &micro_lamports.to_le_bytes()].concat()
    }

    /// The fee each message is charged, as mainnet's `getFeeForMessage`
    /// answered for the same instructions: 5,000 lamports a signature, and
    /// the unit price times the unit limit in micro-lamports, rounded up and
    /// the limit cut to 1,400,000. A price with no limit is priced at that
    /// most; the network charged 11,000 for it.
    #[test]
    fn a_message_pays_its_signatures_and_compute_price() {
        for (message, fee) in [
            (transfer_with(1, &[]), Some(5_000)),
            (transfer_with(2, &[]), Some(10_000)),
            (
                transfer_with(1, &[limit(200_000), price(10_000)]),
                Some(7_000),
            ),
            (transfer_with(1, &[limit(1), price(999_999)]), Some(5_001)),
            (
                transfer_with(1, &[limit(2_000_000), price(1_000_000)]),
                Some(1_405_000),
            ),
            (transfer_with(1, &[price(1_000_000)]), Some(1_405_000)),
            (transfer_with(1, &[limit(200_000)]), Some(5_000)),
            // A heap frame and a loaded-data limit cost nothing.
            (
                transfer_with(1, &[[&[1][..], &(64u32 * 1024).to_le_bytes()].concat()]),
                Some(5_000),
            ),
            // Refused rather than priced: a price set twice, an instruction
            // not read here.
            (transfer_with(1, &[price(1), price(1)]), None),
            (transfer_with(1, &[vec![5]]), None),
        ] {
            assert_eq!(
                message_fee_at_most(&message),
                fee,
                "{}",
                hex::encode(&message)
            );
        }
        let mut versioned = transfer_with(1, &[]);
        versioned.insert(0, 0x80);
        let mut trailing = transfer_with(1, &[]);
        trailing.push(0);
        let precompile = compile_message(
            &[7; 32],
            &[
                ([7; 32], true),
                (
                    decode_b58_32("Ed25519SigVerify111111111111111111111111111").unwrap(),
                    false,
                ),
            ],
            &[(1, vec![], vec![1, 0])],
            &bs58::encode([3; 32]).into_string(),
        )
        .unwrap();
        for message in [versioned, trailing, precompile, Vec::new()] {
            assert_eq!(message_fee_at_most(&message), None);
        }
    }
}

#[cfg(test)]
mod associated_token_account_tests {
    use super::*;

    /// Independent @solana/spl-token 0.4.14 vectors, for the legacy Token
    /// program and Token-2022.
    #[test]
    fn associated_token_accounts_match_spl_token_vectors() {
        let key = |b58: &str| crate::derivation::solana::decode_b58_32(b58).unwrap();
        let owner = key("HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk");
        let mint = [0x44; 32];
        for (program, expected) in [
            (
                "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA",
                "FF2BjgeRK2LgK8Lj4wY2CTJrmJAKV5ZPCdHqfq1tJLGi",
            ),
            (
                "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb",
                "Hzvpgx8hB4wZewvsYXSedgrgSb4yNycQRhufYeMaKuRM",
            ),
        ] {
            let ata = derive_associated_token_account(&owner, &mint, &key(program)).unwrap();
            assert_eq!(bs58::encode(ata).into_string(), expected);
        }
    }
}
