# Security checks: notes

What each read of the code for fund safety covered, found correct and found wrong, newest first. The per-area table is in [README.md](README.md); the rows as data are in [findings.json](findings.json).

## Fee ceilings, simulations and staking refusals, 2026-12-16

Checked: 2026-12-16: the changes below were read against each network's
reference implementation or documentation and, read-only, its public
endpoints; `make lint`, `make test` and `make test-cli` then ran.

**Found correct.**

- agave takes the fee and checks what it leaves the payer before the
  transaction runs, on the fee-deducted account, and checks each writable
  account again after (`validate_fee_payer` in `svm/src/account_loader.rs`,
  `transaction_processor.rs`, `rent_calculator.rs`), so rent a closure or a
  withdrawal returns does not help a payer the fee leaves below an empty
  account's minimum (`sender_pays_fee` in `core/src/send/solana.rs`). The
  stake program requires a 200-byte account holding that size's minimum
  (`StakeStateV2::size_of`, `Initialize`).
- java-tron pays a transaction's bandwidth from free bandwidth only while
  the network's shared pool covers it too (`BandwidthProcessor.useFreeNet`,
  `publicNetLimit` 14,400,000,000 by default), and no HTTP answer carries
  that pool: `AccountResourceMessage` has no field for it and
  `getchainparameters` does not list it (read live on both built-in
  endpoints). A deployer's share of a call's energy is the least of its
  percentage, the contract's `origin_energy_limit` and the deployer's
  staked energy left at inclusion (`getTotalEnergyLimitWithFixRatio`,
  `ReceiptCapsule.payEnergyBill`); mainnet USDT's deployer had none left.
  The TVM refunds no energy, so `energy_used` is the least limit for a
  contract that neither forwards energy nor reads what remains;
  `estimateenergy`, which searches for that limit, is refused by both
  built-in endpoints (`core/src/send/tron.rs`). A transaction whose
  sender cannot pay its bandwidth is dropped unincluded and uncharged
  (`Manager.processTransaction`, `pushTransaction`), while a contract call
  whose bandwidth was burned and whose balance then buys too little energy
  is included as failed and charged (`VMActuator.call`, `spendAllEnergy`),
  so a TRC-20 transfer resting on free bandwidth holds that bandwidth in
  reserve (`token_funds_required`).
- Aptos simulates a transaction whose authenticator carries no signature
  (`NoAccountAuthenticator`), skipping only the authentication-key check,
  and charges nobody when its fee payer is `0x0`
  (`transaction_validation.move`); the bodies core sends equal the
  TypeScript SDK's byte for byte (`tests/vectors/`). A mainnet node gave
  107 gas for a transfer to a holder, 5,458 to a new address and 15,686 for
  an account's first transaction to one; the CLI signs for half again what
  a simulation used (`adjust_gas_headroom`)
  (`core/src/service/send_stage/aptos.rs`).
- MetaMask's fee-history estimate took the median of its blocks' rewards at
  a percentile, the lower middle of an even count; ethers and viem ask
  `eth_maxPriorityFeePerGas`. Core's tip is that median over the four
  blocks it asks for. The highest base fee each EVM network's blocks show
  was read from block headers across the history its built-in endpoints
  serve ([audits/networks](../networks/evm-base-fees.json)); Kaia's
  governance bounds its base fee at 750 gwei (`kaia_getParams`).
- Babylon refuses a transaction asking more than 10,000,000 gas in
  `CheckTx` only (`GasLimitDecorator`, `DefaultMaxGasWantedPerTx`), a
  figure each node can set (`core/src/service/staking_babylon.rs`).
- Nomination pools compute an unbond's era at dispatch and pay the member's
  pending rewards first, by a transfer that keeps the reward account alive
  (`unbond`, `do_reward_payout`), as `bond_extra` and `claim_payout` do and
  `join` does not; staking refuses an unbond that leaves a nominating
  pool's stake under `max(MinNominatorBond, existential deposit)` short of
  all of it (staking-async's `unbond`); `withdraw_unbonded` fails only when
  no entry has matured, and under DelegateStake when the member's
  delegation was slashed to nothing. The pool accounts core derives equal
  the runtime's `NominationPoolsApi_pool_accounts`
  (`core/src/api/substrate_json_rpc/pools.rs`).
- A Bitcoin memo's output is 8 bytes of value, a length and its script, 83
  bytes for the 80-byte memo the network takes, and a built spend is priced
  with a change output whether or not its change stands (`select` in
  `core/src/service/send_stage/utxo.rs`); a quoted maximum now builds on
  every account UTXO network tested, 23 of them.

**Findings.** Ten rows of the entries below changed state or what remains
of them (CORE-7, CORE-37, BTC-7, BTC-8, EVM-TD5, ACCT-TD2, ACCT-11,
MISC-22, SUBCOS-12, SUBCOS-13), and five are new (BTC-9, EVM-7, ACCT-12,
ACCT-13, SUBCOS-14).

**Not covered.** Litecoin's and Peercoin's quoted maximum; a contract's
dynamic energy factor rising before inclusion; an Aptos MultiKey
transfer's and staking's gas; the tip ceilings of the EVM networks not
sampled again; whether USDT on Tron is exempt from the 1/64 energy
retention; the app-side rendering of the new refusals.

## Fee quotes, funds checks and fee bumps, 2026-12-15

Checked: 2026-12-15: the changes below were read against each network's
reference implementation or documentation and, read-only, its public
endpoints; `make lint`, `make test` and `make test-cli` then ran.

**Found correct.**

- A TRX or TRC-20 transfer is priced as java-tron charges it
  (`BandwidthProcessor`, `TransferActuator`, `VMActuator`): one bandwidth
  source pays a transaction whole, free bandwidth does not pay for creating
  an account, and `fee_limit` bounds staked energy too
  (`core/src/send/tron.rs`, `core/src/service/send_stage/tron.rs`). A
  mainnet node's constant call gave 64,285 energy for a USDT transfer to a
  holder and 130,285 to an address holding none; `estimateenergy` is not
  served by the built-in endpoint.
- The Associated Token Account program sizes the account it creates by the
  mint's extensions and funds it with that size's rent-exempt minimum
  (`TransferMint.account_len` in `core/src/api/solana_json_rpc.rs`); a
  mainnet Token-2022 account with a transfer fee and a hook is 187 bytes.
  A fee payer may end at nothing or at an empty account's rent-exempt
  minimum, not between (agave's `rent_calculator.rs`). The network's rent
  for 165 bytes read 754,475 lamports, so no figure is written into core.
- rippled charges a multi-signed transaction one base fee and one for each
  signature it carries, and refuses none beyond the quorum
  (`Transactor::calculateBaseFee`, `checkMultiSign`), so a session whose
  every listed signer may sign pays for the whole list
  (`core/src/service/multisig/xrp.rs`).
- Bitcoin Core relays a replacement that pays every evicted fee and its own
  size at the incremental rate, evicts at most 100 and, through version 30,
  pays a higher rate than each direct conflict (`policy/rbf.cpp`);
  version 29 compares rates in whole sat per 1,000 vB
  (`replacement_minimum_fee` in `core/src/service/send_stage/fee_bump.rs`).
  Esplora's `/tx/:txid/outspends` lists one entry per output.
- Lotus estimates gas by running the message at the next nonce, and a
  Cosmos SDK simulation charges each transaction byte and the creation of
  the recipient's account; every built-in Cosmos SDK mainnet endpoint
  answered a balance read for a 32-byte address
  (`core/src/service/send_stage/filecoin.rs`, `cosmos.rs`).

- Bitcoin Core 31 accepts a replacement whose feerate diagram is strictly
  better than that of the clusters it conflicts with
  (`ImprovesFeerateDiagram`, `GetMainStagingDiagrams`), counted in
  sigop-adjusted weight; a one-transaction replacement that pays, per
  weight unit, the rate of the best-paying evicted set closed under what
  its members spend meets it (`Evicted::best_chunk`). The incremental
  relay fee's default fell to 0.1 sat/vB in 29.1, so the 1 sat/vB core
  pays relays under every version.
- A Solana fee payer, and every account a transaction debits, ends at
  nothing, at the rent-exempt minimum or more, or at no less than it began
  (agave's `rent_calculator.rs`, `transaction_account_state_info.rs`), and
  the fee alone is held to the same rule (`validate_fee_payer`); the
  feature that relaxed the older rule is active on mainnet, so an account
  already below the minimum can only be emptied (`sender_pays` in
  `core/src/send/solana.rs`). A message's fee is its signatures at 5,000
  lamports and any compute-unit price times limit (`message_fee_at_most`).
- java-tron charges `getMultiSignFee` only for more than one signature,
  measures bandwidth over the signed transaction plus 64 a contract, and
  uses staked energy before burning (`Manager.consumeMultiSignFee`,
  `BandwidthProcessor.consume`, `ReceiptCapsule.payEnergyBill`); a node's
  `energy_used` includes the dynamic-energy penalty
  (`core/src/service/multisig/tron.rs`, `core/src/send/tron.rs`).
- The facts earlier taken from memory were read at their sources: Thor's
  intrinsic gas, ref-fvm's per-byte and actor-creation gas and Lotus's
  estimate, the Cosmos SDK's per-byte gas and account creation, Tezos's
  257-byte origination at 250 mutez a byte (also the live constants), the
  XRP Ledger's `tec` codes that charge the fee, Stellar's failures that
  charge it and its insufficient balance that does not, and Bitcoin Core's
  10,000 sat/vB default ceiling. Core is stricter than the ledger in three
  places, each refusing what would have succeeded: an XRP payment's fee is
  kept out of the reserve, a Tron contract deployer's energy is not
  counted, and a Tezos recipient with a zero balance is priced as new.

**Findings.** Thirteen rows of the entries below changed state or what
remains of them (CORE-7, CORE-36, BTC-4, ACCT-5, ACCT-TD2, MISC-12,
MISC-TD4, MISC-19, MISC-20, MISC-21, SUBCOS-TD2, TVF-F4, TVF-TD3), and
four are new (MISC-22, ACCT-11, BTC-8, CORE-37).

**Not covered.** Tron's shared free-bandwidth pool, and whether a node's
`energy_used` can fall short of the least `fee_limit` that succeeds; a
replaced send whose inputs became unconfirmed in a reorganization; each
Cosmos SDK network's own address rule for a 32-byte address.

## The fixes read against the code again, 2026-12-12

Checked: 2026-12-12: every finding of the entries below was compared with
the code and with `docs/OPEN-ITEMS.md`, and each fix was read for
what it left out; `make lint`, `make test` and `make test-cli` then ran.

**Found correct.**

- A BIP-39 passphrase is normalised to NFKD before it salts the seed, and
  only a Substrate mini-secret normalises it to NFC (`derive_bip39_seed`
  and `derive_substrate_mini_secret` in `core/src/derivation/primitives.rs`),
  against `bip39` 3.1.0 and `@scure/bip39` 1.6.0 for composed, decomposed
  and full-width passphrases (`core/tests/fixtures/bip39-passphrases.json`)
  and against polkadot.js (`substrate-paths.json`).
- A signed send that expired gives back the sequence, nonce or inputs it
  reserved when the next send needs them (`release_expired_reservations` in
  `core/src/service/send_stage/mod.rs`), so an XRP Ledger or Stellar payment
  that was never broadcast does not hold its account.
- Litecoin and a multisig PSBT session are priced under the same rate
  ceiling as the other UTXO sends (`core/src/service/send_stage/litecoin.rs`,
  `core/src/service/send_preview.rs`, `core/src/service/multisig/psbt.rs`).
- A P2SH multisig session counts an output as change by the same index rule
  as a P2WSH one (`review_p2sh` in `core/src/service/multisig/psbt.rs`).
- The XRP Ledger, Stellar and Cardano stages state the fee their
  transaction carries, so the review shows it instead of the earlier quote
  (`core/src/service/send_stage/xrp.rs`, `stellar.rs`, `cardano.rs`).

**Findings.** None of its own: each row below states where its finding
stands after this pass.

**Not covered.**

- The rows marked `Open` were not reproduced with a test.
- The apps: this pass read core and the CLI.

## Secrets, derivation, amounts and the send flow, 2026-12-12

Checked: 2026-12-12, read-only: the code was read against the BIP-39 and
SLIP-10 texts, ARC-26, BIP-21 and BIP-321, OWASP's Password Storage Cheat
Sheet, the RustSec advisories for the versions in `Cargo.lock`, the XRP
Ledger's transaction cost documentation, SQLite's pragma documentation, the
`bech32` 0.11.1 source and the independent SDK vectors under `tests/vectors/`.
Nothing was compiled or run, and no finding was reproduced with a test.

**Scope.** What every network shares: secret storage (`core/src/secrets/`),
derivation primitives and key import (`core/src/derivation/`), amounts
(`core/src/amount/`), the staged send pipeline (`core/src/send/stages.rs`,
`core/src/service/send_stage/`, `core/src/wallet_db/`), destinations and
scanned codes (`core/src/validation/address.rs`, `core/src/send/flow.rs`,
`core/src/send/scanned_payment.rs`), network trust (`core/src/api/http.rs`,
`api/network.rs`, `api/tor.rs`), the FFI's secret and send exports, and the
dependencies in `Cargo.lock`.

**Found correct.**

- A seed is sealed with AES-256-GCM under a fresh random 96-bit nonce, and a
  password seal under a fresh salt; a changed ciphertext, tag or nonce, or a
  wrong key, is an error (`core/src/secrets/seed_envelope.rs`, whose tests
  flip each).
- The device key comes from `OsRng`, is never replaced when it cannot be read,
  and opening never mints one (`core/src/secrets/device_key.rs`, tested
  against failing stores).
- A password is required exactly when a salt exists, a blank one is refused,
  and a secret that is absent is told apart from a store that failed
  (`core/src/secrets/wallet.rs`).
- The file store keeps directories at 0700 and files at 0600, writes through a
  temporary file and a rename, and percent-encodes key names
  (`core/src/secrets/backends.rs`; a test asserts the modes).
- An import seals its secrets, then commits, and deletes them when the commit
  fails; an id whose secret deletion is pending is refused
  (`core/src/service/wallet_import.rs`).
- Signing derives the key again and refuses a stored address that does not
  match it, and refuses a watch-only wallet
  (`core/src/service/send_identity.rs`); NEAR named accounts and TON wallet
  versions are the exceptions the code names.
- A stored send holds no password, phrase or key (`core/src/send/stages.rs`; a
  test asserts no row contains one), Monero's and MWEB's scan caches are
  encrypted before they reach SQLite, no log statement carries a secret, and
  the CLI takes no secret on its command line.
- A BIP-39 seed (`derive_bip39_seed` in `core/src/derivation/primitives.rs`)
  verifies the checksum, normalizes phrase and passphrase to NFKD, salts with
  "mnemonic" and the passphrase and runs 2,048 rounds, as the BIP-39 text
  states.
- Every registry derivation profile gives the addresses independent SDKs give
  at accounts 0 and 1 (`every_profile_matches_independent_vectors` in
  `core/src/derivation/path.rs`).
- A BIP-32 index is held below 2^31 and a malformed path is refused, not
  defaulted (`core/src/derivation/bip32.rs`, `path.rs`); SLIP-10 ed25519
  hardens every step, as the SLIP-10 text states.
- Key import checks a WIF's network and compression, an ed25519 keypair's
  public half, a Stellar seed's CRC, a Monero scalar's canonical form, the
  secp256k1 range and a Cardano extended key's shape
  (`core/src/derivation/key_formats.rs`, `private_key.rs`,
  `ed25519_extended.rs`); an account public key carries its network's version
  bytes, depth 3 and a hardened index (`account_key.rs`).
- A new phrase takes 128 or 256 bits from `rand::thread_rng()`
  (`core/src/derivation/phrase.rs`). Every ECDSA signature goes through the
  `secp256k1` crate, with no hand-written nonce; its RFC 6979 nonces and low-S
  form were read, not checked against a source.
- Amounts are parsed exactly: digits alone, excess places refused, checked
  `u128` arithmetic (`core/src/amount/input.rs`, `decimal.rs`). Display
  truncates and never rounds up (`presentation.rs`), no `f64` is on an
  amount's path, core converts no fiat amount to coin, and a fee converts to
  units exactly (`fees_never_round_or_saturate` in
  `core/src/send/payload.rs`).
- The review digest covers the request, prepared payload, sender, id, asset,
  staking, operation and review and is checked on every load
  (`core/src/send/stages.rs`); no `serde(skip)` drops a signed field.
- `sign_send` takes an id, a digest and passwords and signs stored content
  alone, read for EVM, Solana and UTXO networks; the attempt is saved before
  the first network write and a broadcast sends the stored bytes, a retry
  included (`core/src/service/send_stage/mod.rs`).
- A reservation and its stage change commit in one `IMMEDIATE` transaction
  with a revision check (`core/src/wallet_db/sends.rs`); status polling never
  fails a send on a read error or on elapsed time; a UTXO send's inputs are
  checked again at signing.
- Recipients: an EVM address with a wrong checksum is refused; a
  Bitcoin-family address is bech32 at witness version 0 and bech32m above it,
  mixed case refused, as the `bech32` 0.11.1 source reads; the Substrate,
  Kaspa, Tezos, Filecoin, Cosmos SDK, XRP Ledger, Stellar, Tron, Algorand,
  TON, Hedera, ICP and Cardano decoders check checksum and network. Monero's
  and Zcash's decoding is the libraries': read, not checked against a source.
- An EIP-681 `/transfer` binds recipient and token and is refused with no
  token selected; nothing scanned reaches signing without the build validating
  the destination again; message signing is domain-separated on every scheme
  but Solana's, which refuses bytes that parse as a transaction
  (`core/src/send/scanned_payment.rs`, `core/src/send/message/mod.rs`).
- `reqwest` verifies with rustls and the webpki roots and no certificate check
  is turned off (`core/src/api/http.rs`); once Tor is wanted the kill switch
  covers every HTTP request and raw socket (`api/tcp.rs`); an endpoint of
  another network is left out of reads and broadcasts where its API can be
  asked (`api/network.rs`); the endpoint catalog holds no API key, and the
  manifests no `[patch]`, git or path dependency.
- `upsert_wallet` and `build_send` are not exported, the send exports take ids
  and typed input, and the release profile keeps overflow checks for core and
  the CLI.

**Findings.**

| Id | Finding | State |
|---|---|---|
| CORE-1 | A signed artifact's reservations were deleted only with its wallet, so a signed send that never landed blocked the account's later sends or locked its coins; an expired holder's are now freed when the next send asks for the same resource, and a signed send with no expiry that is never broadcast still holds what it reserved, with no operation to discard it. (`core/src/wallet_db/sends.rs`; `core/src/service/send_stage/mod.rs` `release_expired_reservations`) | Fixed in part; open: "Release what a signed send that will not be sent reserves" |
| CORE-2 | A Solana token transfer paid the associated account derived from whatever 32-byte address was given, so tokens sent to a pasted token-account address went to an account nobody could sign for. (`core/src/send/solana_token.rs` `recipient_is_a_wallet`) | Fixed |
| CORE-3 | A Sui or Aptos recipient of 1 to 64 hex digits was padded with zeros and paid, so a 40-digit Ethereum address or one with digits missing named an account nobody holds; both now take the whole 64 digits and Starknet refuses an address that fits in 20 bytes. (`core/src/validation/address.rs` `validate_sui_address`, `validate_aptos_address`; `core/src/derivation/starknet.rs` `decode_address`) | Fixed |
| CORE-4 | `Cargo.lock` holds `webpki-roots` 1.0.7, `rustls-webpki` 0.103.11 and `rustls` 0.23.38, versions with published advisories (RUSTSEC-2026-0381 accepts paths through distrusted intermediates), so a network attacker holding such a key could answer for any endpoint; no audit gate is among the checks. (`Cargo.lock`; `core/Cargo.toml`) | Open: "Dependencies with advisories" |
| CORE-5 | `discard_state` deletes the seeds of every wallet a store names, refusing only the bound store's path and never checking that the store cannot be read, and core exports no list of an unreadable store's wallets, so a phrase cannot be revealed before it is deleted. (`core/src/service/state.rs` `discard_state`; `core/src/wallet_db/connection.rs` `stored_wallet_ids`) | Open: "A store that cannot be read" |
| CORE-6 | `next_send_nonce` counts past every signed EVM artifact whatever its attempts or age, so one that never lands leaves a nonce gap and every later send waits behind it. (`core/src/service/send_records.rs` `next_send_nonce`) | Open: "Release what a signed send that will not be sent reserves" |
| CORE-7 | A fee a server stated had no ceiling: the XRP Ledger's was a fresh read at build bounded only by the supply while the review kept the quote's, Stellar's was truncated to 32 bits, and UTXO fee rates had no upper bound; those now have ceilings and state the built fee, an EVM fee still has none, and only an EVM build is refused above its reviewed fee ("Refuse a built fee above the reviewed one outside EVM"); Algorand, VeChainThor, Hedera, Cardano and a Babylon registration's gas now have ceilings too; a suggested EVM tip or gas price now has a per-network ceiling; a UTXO fee from any source and an XRP signer-list session's whole fee are now held to their ceilings; an EVM base fee and an Aptos gas unit price now have ceilings, and a fee bump's fees, read from the replaced transaction, still have none (`core/src/service/send_stage/xrp.rs`; `core/src/api/xrpl_json_rpc.rs`; `core/src/send/stellar.rs`; `core/src/service/send_stage/utxo.rs` `MAX_FEE_RATE`; `core/src/api/evm_json_rpc.rs`). | Fixed in part; open: "Bound the fees a ceiling still misses" |
| CORE-8 | One endpoint's answer is final for a send's status, so a false failure leads to a second payment, and ten read APIs (Whatsonchain, BCH REST, Insight, Kaspa REST, Blockscout, TronGrid, Nearblocks, FastNEAR, Filfox, the ICP replica) are never asked which network they serve. (`core/src/service/pending_status.rs`; `core/src/api/http.rs` `race`; `core/src/api/network.rs` `asks_network`) | Open: "Do not close a send's status on one endpoint's word" |
| CORE-9 | An XRP Ledger, Stellar, Decred or Kaspa send is tracked under whatever id the broadcasting node names, so a node can point the record at another transaction; the single-key XRP Ledger and Stellar transactions also carried no expiry, which they now do. (`core/src/service/send_stage/mod.rs`; `core/src/service/send_stage/xrp.rs`; `core/src/service/send_stage/stellar.rs`; `core/src/send/account_utxo.rs`) | Fixed in part; open: "Compute a transaction's id locally on every network" |
| CORE-10 | Monero's built-in mainnet daemon was a plain `http://` row, open to anyone on the path to read and rewrite fee estimates, decoys and the broadcast result; it is `https://` now, while Stagenet's rows are still `http://` ("Read Monero Stagenet over HTTPS") and nothing refuses plain HTTP to a remote host. (`core/data/endpoints.toml`; `core/src/api/http.rs`; `core/src/api/grpc.rs`) | Fixed in part; open: "Refuse plain HTTP to a remote host" |
| CORE-11 | An ARC-26 code's `amount`, which is microAlgos, was read as whole ALGO, a million times what was asked, and a code naming an `asset` was filled in as an ALGO payment. (`core/src/send/scanned_payment.rs`) | Fixed |
| CORE-12 | A `ton://transfer` code naming a `jetton` had its `amount` scaled by TON's nine places, so a request for 25 of a six-place jetton was filled in as 0.025. (`core/src/send/scanned_payment.rs`) | Fixed |
| CORE-13 | A scanned memo, tag or reference was dropped outside the XRP Ledger, Stellar and TON, so a deposit that needs one was not credited; a Cosmos SDK or Hedera memo is now read and a Solana Pay reference or ARC-26 `xnote` refused, a Cardano `memo` is read, and a code with a parameter that does not decode is refused. (`core/src/send/scanned_payment.rs`) | Fixed |
| CORE-14 | The new-address warning was cleared by any history row, an incoming transfer an attacker planted included; it now counts sends of a non-zero amount of the network's coin or a listed token, which no contract a stranger deploys supplies. (`core/src/service/send_preflight.rs` `paid_addresses`; `core/src/service/history_decode.rs`) | Fixed |
| CORE-15 | A VeChainThor address was folded to lower case before validation, so a mixed-case one with a wrong EIP-55 checksum passed and a mistyped character paid an address nobody holds. (`core/src/send/flow.rs` `normalize_address`) | Fixed |
| CORE-16 | A NEAR token transfer did not read whether the recipient account exists, so a mistyped named account was registered and paid, and whoever later owned that name owned the tokens; a name no account holds is now refused. (`core/src/service/send_stage/near.rs`; `core/src/validation/address.rs`) | Fixed |
| CORE-17 | The wallet password's key is PBKDF2-HMAC-SHA256 at 210,000 iterations, below OWASP's 600,000, a password of four characters is accepted, and the envelope records no KDF parameters, so the cost cannot be raised; in the CLI the device key lies beside the ciphertext and the password is the only protection of a copied data directory. (`core/src/secrets/wallet.rs` `PBKDF2_ITERATIONS`; `core/src/validation/mod.rs` `MIN_WALLET_PASSWORD_CHARS`) | Open: "Wallet password strength" |
| CORE-18 | Hedera's signed bytes carry a valid start taken from a mirror node's time at signing, outside the review digest and unchecked against the local clock, so a mirror stating a future time has a transaction signed that is refused now and can be submitted later, after the person has sent again. (`core/src/service/send_stage/hedera.rs` `valid_start`) | Open: "Hold a validity window to the local clock" |
| CORE-19 | A request made before the store opens ignores the stored Tor setting (the flag starts as off), so a funds scan started then sends a seed's candidate addresses over a direct connection. (`core/src/api/tor.rs` `TOR_WANTED`; `core/src/service/funds_scan.rs` `begin_funds_scan`; `core/src/service/network_balance.rs`) | Open: "Hold requests to the stored Tor setting before the store opens" |
| CORE-20 | `cuprate-cryptonight-mirror` runs over the Monero view key and is required by a caret range, so a later 0.1.x release would enter a build at the next `cargo update`; the lock file holds its checksum until then. (`core/Cargo.toml`; `core/src/send/monero_proof.rs`) | Open: "Pin the CryptoNight crate" |
| CORE-21 | `serde_json` 1.0.149 overflows the stack on deeply nested input parsed as a `Value` (RUSTSEC-2026-0650), which any endpoint's answer reaches, so one endpoint can crash the app on every refresh. (`Cargo.lock`; `core/src/api/http.rs`; `core/src/api/json_rpc.rs`) | Open: "Dependencies with advisories" |
| CORE-22 | A Zcash unified full viewing key sits in plain SQLite beside encrypted Monero and MWEB scan caches, and the CLI's data directory is created with default permissions, so another local user or a backup reads every address, balance and shielded history. (`core/src/wallet_db/zcash.rs`; `cli/src/ctx.rs`) | Open: "Protect what the wallet database tells" |
| CORE-23 | An endpoint's response has no size limit, with gzip on, and an error body passes as written into the error the person sees, so an endpoint can exhaust memory or have its own text shown as the wallet's. (`core/src/api/http.rs`; `core/src/api/error.rs`) | Open: "Close the HTTP client's gaps" |
| CORE-24 | The seed envelope is encrypted without associated data, so blobs sealed under one device key can be swapped between wallets; signing refuses the swapped key and `reveal_seed_phrase` shows the swapped phrase. (`core/src/secrets/seed_envelope.rs` `encrypt`) | Open: "Bind a sealed seed to its wallet" |
| CORE-25 | Minting the device key is locked inside one process alone, so two processes at first use can each mint one, and a seed sealed under the losing key cannot be read. (`core/src/secrets/device_key.rs` `MINTING`) | Open: "Mint the device key once across processes" |
| CORE-26 | Secret-bearing values are not wiped: `bip39` is built without `zeroize`, the import, funds-finder, copy and send request records derive `Debug` and `Clone` over a plain `String` phrase, key or password, and a decrypted seed is returned as a plain `String`. (`core/Cargo.toml`; `core/src/derivation/import.rs`; `core/src/derivation/funds_finder.rs`; `core/src/service/wallet_copy.rs`; `core/src/service/wallet_keys.rs`; `core/src/send/mod.rs`) | Open: "Clear secrets from memory" |
| CORE-27 | The diagnostics sanitizer redacts extended private keys, runs of exactly 64 hex digits and twelve or more English BIP-39 words, and misses WIF, 128-digit keys, other languages' and Monero's words, Stellar seeds and Solana keypairs; no secret was found reaching diagnostics. (`core/src/diagnostics/sanitizer.rs`) | Open: "Redact more key forms in diagnostics" |
| CORE-28 | The module comment says every SOCKS5 connection gets its own Tor circuit, while connections are made on one shared client with no isolation set, so balance reads for different wallets can share a circuit. (`core/src/api/tor.rs`) | Open: "Hold requests to the stored Tor setting before the store opens" |
| CORE-29 | Transport gaps: a blocked HTTP client that fails to build falls back to a direct one under a comment that says it fails closed, no redirect policy is set, and an EVM batch response's ids are not matched to the requests; a user's endpoint may be `http://` on any host ("Refuse plain HTTP to a remote host"), an ENS answer is one endpoint's ("Read what decides a send from more than one endpoint"), and CoinGecko is sent the list of coins held ("Say what leaves the device for prices"). (`core/src/api/http.rs`; `core/src/api/evm_json_rpc.rs`; `core/src/service/endpoint_directory.rs`; `core/src/api/grpc.rs`; `core/src/api/price.rs`) | Open: "Close the HTTP client's gaps" |
| CORE-30 | The wallet database runs in WAL mode with `synchronous = NORMAL`, so a committed record of a signed send about to be broadcast can roll back after a power loss when its bytes have already left. (`core/src/wallet_db/connection.rs`) | Open: "Make the signed stage durable before broadcast" |
| CORE-31 | Scanned codes are read more loosely than their standards: BIP-21's `req-` parameters are not recognized, an address is taken from any scheme's or URL's path, `web+stellar:` reads `destination` whatever the operation, a repeated parameter's first value wins, and TON's `exp` and SEP-7's `network_passphrase` are ignored, so a code can fill in a payment its author did not ask for. (`core/src/send/scanned_payment.rs`; `docs/CHAIN-SUPPORT.md`) | Open: "Read scanned codes as their standards state" |
| CORE-32 | `Cargo.lock` holds further versions with advisories (`h2`, `tokio`, `url`, `libsqlite3-sys`, `anyhow`, `event-listener`, `memmap2`, `rustix`, `crypto-bigint`) and three yanked ones (`spin` 0.9.8, `sha2` 0.11.2, `pin-project-lite` 0.2.17); whether core reaches the affected code was not analysed. (`Cargo.lock`) | Open: "Dependencies with advisories" |
| CORE-33 | Send pipeline: a replaced Bitcoin send is marked failed when a node accepts the replacement; the review digest is unkeyed and a plain transfer's view is not derived from its prepared payload ("Bind a stored send's review to its payload"); the comments on `prepared_fields` and `fee_amount` state what the code does not do ("Comments the code does not keep"). (`core/src/service/send_stage/fee_bump.rs`; `core/src/send/stages.rs`; `core/src/send/mod.rs`) | Open: "Do not mark a replaced send failed on a node's acceptance" |
| CORE-34 | Two models of a valid address: the Bitcoin parser used for validation accepts `bcrt` and any witness version, which the build refuses later; an address is folded in case before it is validated, with Unicode-aware lowercasing; and no burn address or token contract was refused as a recipient, which an EVM send now refuses and other networks do not. (`core/src/derivation/bitcoin.rs`; `core/src/derivation/utxo_address.rs`; `core/src/send/flow.rs`) | Fixed in part; open: "One address model" |
| CORE-35 | A wallet without a password reveals its phrase and exports its key on the app's word alone, the secret crosses the FFI as a plain `String`, and `read_scanned_payment` and `payment_request_uri` take from the app facts core owns. (`core/src/service/wallet_import.rs` `reveal_seed_phrase`; `core/src/service/wallet_keys.rs` `export_wallet_key`; `core/src/send/scanned_payment.rs`) | Open: "Decide what core checks at the FFI for secrets" |
| CORE-36 | A UTXO send's fixed fee; every priced fee is now refused above the ceiling over the size it was priced at (`fee_sat`) is taken above the policy minimum without being held to the fee-rate ceiling × size (`core/src/service/send_stage/utxo.rs`). | Fixed |
| CORE-37 | The CLI's `txs show` prints an empty `failure` field for every reason a send failed; it now prints the reason's kind and sentence (`cli/src/cmd/txs.rs`). | Fixed |
| CORE-TD1 | Whether a wallet is password protected is known from two sources: a flag in the wallet row and the salt's presence in the secret store. (`core/src/store/wallet_domain.rs`; `core/src/secrets/wallet.rs`) | Open: "The send pipeline" |
| CORE-TD2 | Two validators read a Bitcoin address. (`core/src/derivation/bitcoin.rs`; `core/src/derivation/utxo_address.rs`) | Open: "Bitcoin scripts, addresses and fees" |
| CORE-TD3 | An address has two canonical forms: `validate_address`'s normalized value and `normalize_address`'s. (`core/src/validation/address.rs`; `core/src/send/flow.rs`) | Open: "One address model" |
| CORE-TD4 | Two guards hold one EVM nonce: `reserve_nonce` on the history record and the reservations table. (`core/src/wallet_db/history.rs` `reserve_nonce`; `core/src/wallet_db/sends.rs`) | Open: "The send pipeline" |
| CORE-TD5 | `SubmissionOutcome::Rejected` is defined and read and never produced. (`core/src/send/stages.rs`) | Open: "The send pipeline" |
| CORE-TD6 | Send artifacts accumulate without bound: nothing prunes them. (`core/src/wallet_db/sends.rs`) | Open: "Release what a signed send that will not be sent reserves" |
| CORE-TD7 | The XRP Ledger's and Stellar's single-key builders lacked the expiry and local hash their multisig builders have; the expiry is set now, and the two builders of each network are still kept apart. (`core/src/send/xrp.rs`, `xrp_multisig.rs`, `stellar.rs`, `stellar_multisig.rs`) | Fixed in part; open: "Account networks" |
| CORE-TD8 | Scanned-code schemes are handled in one long match with a permissive default arm. (`core/src/send/scanned_payment.rs`) | Open: "The send pipeline" |
| CORE-TD9 | Each memo rule is stated twice. (`core/src/send/payment_memo.rs`) | Open: "The send pipeline" |
| CORE-TD10 | Every send preflight loads the whole history to find the addresses already paid. (`core/src/service/send_preflight.rs` `high_risk_send_reasons`, `paid_addresses`) | Open: "The send pipeline" |
| CORE-TD11 | The lock file holds several generations of `rand`, `getrandom`, `secp256k1` and `sha2`. (`Cargo.lock`) | Open: "The send pipeline" |
| CORE-TD12 | `is_lower_hex` accepted upper-case digits under a name that told its callers otherwise. (`core/src/validation/address.rs` `is_hex`) | Fixed |

**Not covered.**

- Nothing was compiled or run; no finding was reproduced with a test.
- The apps: Keychain accessibility, biometric gating, how fees, warnings and
  the discard prompt are shown, and the order of calls at launch.
- `core/src/derivation/setup.rs`, most of `derivation/funds_finder.rs`, the
  upgrade path of `core/src/service/wallet_import.rs` beyond a skim, the start
  of `service/wallet_copy.rs`, the end of `amount/presentation.rs`, and the
  fields of the wallet state and of multisig session rows.
- Each network's signer beyond its first lines, and Monero's, Zcash
  shielded's, MWEB's and Babylon's entirely; a maximum send on networks with
  reserves; fee behaviour outside the XRP Ledger, Stellar, EVM and UTXO
  networks.
- Multisig, staking and dApp flows (only the dApp digest check was read), the
  callers of `broadcast_raw` and the Bitcoin dApp approval branch.
- Library internals: libsecp256k1's nonces and low-S form, Monero's and
  Zcash's address decoding, Arti's configuration.
- Standards not read in this check: SPL's associated token account rules, Sui's
  and Aptos's address lengths, TON's deep-link units, Hedera's valid-start
  rules and NIST's GCM nonce limits.
- Whether core reaches the code each dependency advisory names.
- The EVM refusal of gas-limit, call-data and access-list overrides, and the
  iOS Keychain accessibility class of the seed bucket, are stated in comments
  and were not verified.

## Staged send pipeline, 2026-12-12

Checked: 2026-12-12, read-only: the code and its tests were read against the
invariants `docs/ARCHITECTURE.md` states for persistent send stages, SQLite's
pragma documentation, and the XRP Ledger's documentation on reliable
transaction submission and transaction cost. No test was run and no scenario
was reproduced.

**Scope.** The pipeline every network's send passes through, apart from any
one network's signing: `core/src/send/stages.rs`,
`core/src/service/send_stage/` (`mod.rs`, `protocols.rs`, `fee_bump.rs`, and
each network's stage for what it returns and reserves),
`core/src/wallet_db/sends.rs`, `state.rs` and `connection.rs`, and
`send_records.rs`, `send_execution.rs`, `send_review.rs`, `owned_send.rs`,
`send_broadcast.rs`, `send_identity.rs`, `pending_status.rs` and
`transaction_recheck.rs` in `core/src/service/`.

**Found correct.**

- The review digest (`StoredSend::digest` in `core/src/send/stages.rs`) covers
  the request, prepared payload, sender, id, creation time, signing payload,
  asset, symbol, staking, operation and review; no covered structure holds a
  `HashMap`, `serde_json` is built with `float_roundtrip`, and the prepared
  fields are derived again on decode. A row altered on disk is refused on
  load.
- `sign_send` (`core/src/service/send_stage/mod.rs`) takes an id, a digest and
  passwords, requires the Prepared stage and a matching digest, derives the
  signer again and refuses a changed one. Validation reads chain state and
  signs stored content alone, read for EVM, Solana, Stellar, XRP Ledger, TON,
  Cosmos SDK, NEAR and UTXO networks.
- Broadcast loads the stored submission and sends those bytes, and a retry
  sends identical bytes (`core/src/service/send_broadcast.rs`; pinned by
  `a_broadcast_proves_every_endpoint_before_submitting_to_any`). Nothing signs
  again automatically.
- A stage change and its reservations commit in one `IMMEDIATE` transaction
  with a revision compare-and-swap and the resource as primary key
  (`core/src/wallet_db/sends.rs`); of two processes signing at once exactly
  one wins (`tests/acceptance/send_stages.py`).
- A replacement holds another's reservation only as an EVM send at an explicit
  nonce with both fees a tenth higher, or a Bitcoin send spending a superset
  of the inputs at a higher fee
  (`only_an_explicit_nonce_with_higher_fees_replaces_a_signed_send`).
- The chosen endpoints, the pending history record and the uncertain attempts
  are saved before anything is sent, and the broadcast runs in a spawned task
  that a dropped caller does not interrupt
  (`core/src/service/send_stage/mod.rs`).
- No send fails on the clock: an unknown transaction and a failed read stay
  pending (`six_failed_status_reads_never_fail_an_old_transaction` in
  `core/src/service/pending_status.rs`), and an unknown outcome keeps its
  reservation. Nothing but a message stands between an uncertain send and a
  second one to the same recipient, which `docs/OPEN-ITEMS.md` holds under
  "Name the artifact a failed one-call send leaves".
- The wallet and network are checked at build, at signing and at every save;
  the key is derived again from the wallet's own secret and compared with the
  stored address; a watch-only wallet is refused
  (`core/src/service/send_identity.rs`).
- Removing a wallet deletes its artifacts and reservations
  (`core/src/wallet_db/state.rs`), and a wallet id is not used again while its
  secret's deletion is pending
  (`stored_sends_hold_no_secret_and_go_with_their_wallet`).
- A request's password is cleared before storage and a stored one fails
  validation; rows hold no phrase or key; the broadcast log line carries the
  endpoint, a detail and the hash alone.
- No FFI export takes transaction fields at execution: `build_owned_send`
  takes typed input, `sign_send` an id, digest and passwords, `broadcast_send`
  an id and endpoints, which must be configured, distinct and verified for the
  network before any submission. `build_send` and `execute_owned_send` are the
  CLI's alone.
- An EVM send's nonce, gas limit and fees are pinned from the preview, and a
  build whose budget exceeds the reviewed fee is refused
  (`core/src/service/send_review.rs`, `core/src/service/send_stage/mod.rs`).
- A UTXO send's review states the exact fee and total; its inputs are read
  again as unspent and unchanged at signing, with no reselection
  (`an_output_spent_after_review_is_refused_at_signing`); a maximum send is
  the total less the fee of all inputs to one output
  (`core/src/service/send_stage/utxo.rs`).
- A fee converts from decimal to units exactly, with no rounding or saturation
  (`fee_units` in `core/src/send/payload.rs`; `fees_never_round_or_saturate`).

**Findings.**

| Id | Finding | State |
|---|---|---|
| SEND-1 | A signed artifact's reservations were deleted only with its wallet, so one signed send that could not land blocked every later send from the account on a network that counts sequences, and its coins on a UTXO network or Monero; an expired holder's are now freed when the next send asks for the same resource, and a signed send with no expiry that is never broadcast still holds what it reserved, with no operation to discard it. (`core/src/wallet_db/sends.rs`; `core/src/service/send_stage/mod.rs` `release_expired_reservations`; `core/src/service/send_stage/utxo.rs` `account_inputs`; `core/src/service/monero_wallet.rs`) | Fixed in part; open: "Release what a signed send that will not be sent reserves" |
| SEND-2 | The automatic EVM nonce counts past every signed artifact, one never broadcast included, so the next send is signed with a nonce gap and cannot be mined, and broadcasting the first to recover pays the recipient twice; the replacement draft reads the old transaction from a node and fails when the node does not hold it. (`core/src/service/send_records.rs` `next_send_nonce`; `core/src/service/send_execution.rs`; `core/src/service/owned_send.rs` `replacement_draft`) | Open: "Release what a signed send that will not be sent reserves" |
| SEND-3 | The XRP Ledger's fee was a fresh read at build bounded only by the supply and destroyed in full, Stellar's was cast to 32 bits by truncation, and the artifact's fee and total stayed the earlier quote's; both fees now have a ceiling, the cast is checked and each stage states the fee it built, while nothing refuses a built fee above the quoted one outside EVM. (`core/src/service/send_stage/xrp.rs`; `core/src/service/send_stage/stellar.rs`; `core/src/api/xrpl_json_rpc.rs` `MAX_FEE_DROPS`; `core/src/api/horizon.rs` `MAX_BASE_FEE_STROOPS`; `core/src/send/stellar.rs`) | Fixed in part; open: "Refuse a built fee above the reviewed one outside EVM" |
| SEND-4 | One endpoint's answer makes a send finally failed or confirmed, and a failed record is no longer polled, so a false failure leads to a second payment. (`core/src/service/pending_status.rs`; `core/src/api/http.rs` `race`) | Open: "Do not close a send's status on one endpoint's word" |
| SEND-5 | A single-key XRP Ledger or Stellar send carried no expiry and no locally computed hash; it now expires, and the stage still returns no hash, so whatever id the broadcasting node names marks the attempt accepted and becomes the record's, and a submission whose answer is lost leaves a record with nothing to poll. (`core/src/service/send_stage/xrp.rs`; `core/src/service/send_stage/stellar.rs`; `core/src/service/send_stage/mod.rs`) | Fixed in part; open: "Compute a transaction's id locally on every network" |
| SEND-6 | A replaced Bitcoin send is marked failed when a node accepts the replacement, not when the replacement confirms, so an original that is mined instead reads as failed and the replacement stays pending. (`core/src/service/send_stage/fee_bump.rs`) | Open: "Do not mark a replaced send failed on a node's acceptance" |
| SEND-7 | The wallet database runs in WAL mode with `synchronous = NORMAL`, so a power loss just after a broadcast can roll back the signed stage, its reservation and the pending record, and the wallet forgets a transaction the network holds. (`core/src/wallet_db/connection.rs`) | Open: "Make the signed stage durable before broadcast" |
| SEND-8 | The review digest is an unkeyed SHA-256 and a plain transfer's view is not compared with its prepared payload, so whatever can write the database between build and sign could swap the payload and recompute the digest while the review shows the request's recipient; a transfer's payload is now held to its view on every read, and a row rewritten consistently, or a Substrate call, still passes. (`core/src/send/stages.rs` `digest`, `validate`) | Fixed in part; open: "Key a stored send's review digest" |
| SEND-TD1 | `SubmissionOutcome::Rejected` is read by two callers and never produced. (`core/src/send/stages.rs`; `core/src/service/litecoin_mweb.rs`; `cli/src/cmd/send/mod.rs`) | Open: "The send pipeline" |
| SEND-TD2 | Prepared and dead signed artifacts are never pruned, and `send_list` skips a row that fails validation while its reservations still hold. (`core/src/wallet_db/sends.rs`) | Open: "Release what a signed send that will not be sent reserves" |
| SEND-TD3 | Two guards hold one EVM nonce: `reserve_nonce` on the history record and the reservations table. (`core/src/wallet_db/history.rs` `reserve_nonce`; `core/src/wallet_db/sends.rs`) | Open: "The send pipeline" |
| SEND-TD4 | The history kind is mapped from `WalletOperation` in one long match at broadcast, where a method on the operation would state it once. (`core/src/service/send_stage/mod.rs`) | Open: "The send pipeline" |
| SEND-TD5 | The XRP Ledger's and Stellar's single-key builders lacked the expiry and hash their multisig builders have; the expiry is set now, and the two builders of each network are still kept apart. (`core/src/send/xrp.rs`, `xrp_multisig.rs`, `stellar.rs`, `stellar_multisig.rs`) | Fixed in part; open: "Account networks" |
| SEND-TD6 | `docs/OPEN-ITEMS.md` said later sends leave a failed Bitcoin stake's reserved coins out, where coin selection picks them and signing refuses. (`docs/OPEN-ITEMS.md`; `core/src/service/send_stage/utxo.rs` `account_inputs`) | Fixed |

**Not covered.**

- The signing functions of Tezos, Starknet, Hedera, Algorand, VeChainThor,
  Filecoin, Cardano, Substrate, Aptos, Tron, Sui, ICP, Babylon, Zcash
  shielded, MWEB and Monero beyond what each returns and reserves.
- Fee behaviour on the other networks whose review has no fee field (a Cosmos
  SDK gas price, Tron's fee limit, Solana's priority fee), and a maximum send
  on networks with reserves (XRP Ledger, Stellar, a Substrate existential
  deposit).
- The tests of `core/src/service/send_review.rs`, and `cli/src/cmd/send`
  beyond the core calls it makes.
- The apps: whether they show the prepared fields, offer a custom nonce, or
  handle a broadcast that fails after signing succeeded.
- Whether `recheck_transaction_status` reads a failed record again, and
  whether a later history merge corrects a send wrongly marked replaced.
- The transaction hash constructions of the XRP Ledger and Stellar and the
  ordering of EVM nonces in a node's pool were not read from a source in
  this check.
- No test or build was run.

## Destination validation, payment codes and the FFI surface, 2026-12-12

Checked: 2026-12-12, read-only: the code was read against BIP-21, BIP-321,
EIP-681, ARC-26, SEP-7, Tonkeeper's wallet-api README and the TON Console
deep-linking documentation, and the associated-token-account program's
instruction interface. Solana Pay's specification and AIP-40 were not read
in this check. Nothing was built or run.

**Scope.** Address validation and normalization (`core/src/validation/`,
`core/src/derivation/`, `core/src/send/flow.rs`), scanned payment codes
(`core/src/send/scanned_payment.rs`, `core/src/send/payment_memo.rs`), the
recipient checks of the send path (`core/src/service/send_preflight.rs`,
`core/src/service/send_destination.rs`, the Solana, Sui, Aptos and NEAR
builders) and the exports that take a destination or return a secret.

**Found correct.**

- Bitcoin-family addresses are held to their network: version bytes and
  HRPs per chain, P2SH refused on BSV, CashAddr's checksum and prefix, mixed
  case refused (`parse_utxo_address` in
  `core/src/derivation/utxo_address.rs`, `core/src/registry/utxo.rs`). Read,
  not checked against a source.
- Witness programs are limited at script build to 20 or 32 bytes at
  version 0 and 32 at version 1, and later versions are refused
  (`fixed_utxo_supports_witness` in `core/src/registry/utxo.rs`,
  `recipient_script` in `core/src/send/account_utxo.rs`). The BIP-350
  checksum per version comes from the `bech32` crate: read, not checked
  against a source.
- A mixed-case EVM address with a wrong EIP-55 checksum is refused, through
  `normalize_address` (`core/src/send/flow.rs`) as well as
  `validate_evm_address` (`core/src/validation/address.rs`); XDC's prefix is
  handled.
- The other networks' address rules hold in `core/src/derivation/`: a
  Cosmos SDK network's own HRP with strict Bech32, an SS58 prefix per
  Substrate network, Cardano's network nibble with Byron refused, Monero's
  network and checksum, Zcash through `zcash_keys`, Filecoin's network
  character and checksums, Hedera's HIP-15 checksum per ledger, ICP's CRC32,
  Tron's base58check under 0x41 alone, TON's CRC16, tag, testnet flag and
  workchain, and Kaspa, Algorand and Tezos. Read, not checked against a
  source.
- XRP Ledger X-addresses and Stellar muxed accounts are refused, so a tag
  or memo cannot conflict with one inside the address; memo ranges are a
  32-bit tag, a 64-bit memo id, 28 bytes of Stellar text and 123 bytes of
  TON comment (`PaymentMemo::validated` in
  `core/src/send/payment_memo.rs`).
- Fullwidth digits, zero-width characters and right-to-left overrides fail
  decoding, and Unicode case folding cannot produce another
  checksum-valid address.
- An EIP-681 code is read as EIP-681 states: a chain id other than the
  network's is refused, `/transfer` pays its `address` parameter and binds
  the contract to the selected token, any other function is refused, `gas`,
  `gasPrice` and `data` are never honoured, and `value` takes integer
  scientific notation alone (`PaymentCode::eip681` and
  `integer_with_exponent` in `core/src/send/scanned_payment.rs`).
- A BIP-21 amount with an exponent, a comma, a sign or a non-ASCII digit is
  refused, and one with more places than the asset has is not truncated
  (`parse_raw_amount` in `core/src/amount/input.rs`), as BIP-21 states.
- A scanned code makes no network request: `r=`, a callback and a Solana
  transaction-request URL are never followed, a SEP-7 `tx` code is refused,
  and a TON code's `bin` or `init` is refused
  (`core/src/send/scanned_payment.rs`).
- What a code yields is a prefill alone: the send still passes
  `resolve_send_destination` and `verify_send_destination`
  (`core/src/service/send_destination.rs`) and the review.
- The send exports take a wallet id, a holding key, a decimal amount, a
  destination and fee or nonce edits; a gas limit, call data or an access
  list is refused in the owned review, the sender is derived in core and
  checked again at signing, and `sign_send` requires the review's digest
  (`core/src/service/send_review.rs`,
  `core/src/service/send_stage/mod.rs`).
- Message signing is domain-separated on every scheme, and a message that
  parses as a Solana transaction is refused
  (`core/src/send/message/mod.rs`). No export signs a raw hash.
- dApp signing, read in outline only: connections are bound to their
  origin, the review digest is checked with a second review, and
  `SIGHASH_NONE` and `SIGHASH_SINGLE` are refused
  (`core/src/service/dapp.rs`, `core/src/send/bitcoin_dapp.rs`).
- No secret is written into an error string or a log in
  `core/src/derivation/`, `core/src/secrets/` or the import and key
  services, by text search.
- The other exports that take a destination validate it:
  `build_account_closing`, `build_litecoin_mweb_send` and
  `build_nft_transfer`.

**Findings.**

| Id | Finding | State |
|---|---|---|
| DEST-1 | A Solana recipient was any 32 bytes and was never read from the network, so tokens sent to a pasted token account went to a nested account no key signs for (`PreparedSolanaTokenTransfer::plan` in `core/src/send/solana_token.rs`), and SOL sent to a mint or a program's address is lost (`prepare_transfer` in `core/src/send/solana.rs`); both paths now read the recipient. | Fixed |
| DEST-2 | A Sui or Aptos recipient of 1 to 64 hex digits was padded with zeros, so a 40-digit Ethereum address or an address one digit short paid an account nobody holds (`validate_sui_address`, `validate_aptos_address` in `core/src/validation/address.rs`); Starknet refuses an address that fits in 20 bytes (`decode_address` in `core/src/derivation/starknet.rs`). | Fixed |
| URI-1 | An ARC-26 `algorand://` code's `amount`, which is microAlgos, was read as whole ALGO and prefilled a million times what was asked, with `asset` and `xnote` ignored (`PaymentCode::request` in `core/src/send/scanned_payment.rs`); the default arm still reads `amount` on networks where `docs/CHAIN-SUPPORT.md` says a code is the address alone. | Fixed in part; open: "Read scanned codes as their standards state" |
| URI-2 | A `ton://transfer` code naming a `jetton` had its `amount` scaled by TON's nine decimals instead of the jetton's, prefilling a thousandth of a 6-decimal jetton's amount (`PaymentCode::request` in `core/src/send/scanned_payment.rs`). | Fixed |
| DEST-3 | The new-address warning was silenced by any history row, received and zero-amount transfers from a look-alike address included; `paid_addresses` in `core/src/service/send_preflight.rs` now counts non-zero sends of the network's coin or a listed token, so a `Transfer` a stranger's contract records from the wallet's address (`core/src/service/history_decode.rs`) no longer clears the warning. | Fixed |
| DEST-4 | A VeChainThor address in mixed case with a wrong EIP-55 checksum was accepted, because it was folded to lower case before it was validated (`normalize_address` in `core/src/send/flow.rs`). | Fixed |
| DEST-5 | A NEAR token transfer registered and paid any well-formed account name without reading whether the account exists, so a mistyped name received tokens nobody held; a name no account holds is now refused (`core/src/service/send_stage/near.rs`, `nep141_transfer_calls` in `core/src/send/near.rs`, `validate_near_address` in `core/src/validation/address.rs`). | Fixed |
| URI-3 | A scanned code's memo or reference was dropped outside the XRP Ledger, Stellar and TON, so a deposit could arrive without the reference that credits it (`memo` in `core/src/send/scanned_payment.rs`); Cosmos SDK and Hedera memos are now read and Solana Pay's `reference` and `memo` refused, a Cardano `memo` is read, and a code with a parameter whose percent-encoding is invalid is refused (`PaymentCode::parse`). | Fixed |
| URI-4 | A BIP-21 code with a `req-` parameter the wallet does not implement is read as a plain payment, where BIP-21 and BIP-321 state the whole code is invalid (`PaymentCode::request` in `core/src/send/scanned_payment.rs`). | Open: "Read scanned codes as their standards state" |
| URI-5 | Any path segment of any URL or scheme that passes the address rule is taken as the recipient, so an explorer link yields a token contract, `https://example.com/pay?amount=5` on NEAR pays `example.com`, and `ethereum:…?value=1e18` on VeChainThor reads as 1 VET (`PaymentCode::candidates` and the scheme check in `PaymentCode::request`, `core/src/send/scanned_payment.rs`). | Open: "Read scanned codes as their standards state" |
| URI-6 | Parameter handling departs from the standards: a repeated parameter's first value is taken, keys are case-sensitive, SEP-7's `network_passphrase` and a TON code's `exp` are ignored, a SEP-7 `memo` without `memo_type` is taken as text, and an `asset_code` without an issuer reads as XLM (`PaymentCode::param`, `memo` in `core/src/send/scanned_payment.rs`). | Open: "Read scanned codes as their standards state" |
| DEST-6 | A fungible send refused no burn address and no token's own contract, and an EVM address in one case is accepted with no note that it carries no checksum; the EVM stage now refuses the zero address and the token's contract (`core/src/service/send_stage/mod.rs`), the other networks refuse neither. | Fixed in part; open: "One address model" |
| DEST-7 | An ENS name's address is the answer of whichever single endpoint replies first, with no second endpoint or proof (`EvmClient::resolve_ens` in `core/src/api/evm_json_rpc.rs`); the resolved address is shown and resolved again at review. | Open: "Read what decides a send from more than one endpoint" |
| FFI-1 | For a wallet without a password, `reveal_seed_phrase` (`core/src/service/wallet_import.rs`) and `export_wallet_key` (`core/src/service/wallet_keys.rs`) are gated by the app alone, and the secret crosses the boundary as a plain `String` that cannot be cleared afterwards. | Open: "Decide what core checks at the FFI for secrets" |
| FFI-2 | Two exports take from the app a fact core owns: `payment_request_uri` encodes whatever address it is passed, so a wrong receive code is possible, and `read_scanned_payment` takes the selected token (`core/src/send/scanned_payment.rs`); the open item names the first, and the second is DEST-TD4. | Open: "Decide what core checks at the FFI for secrets" |
| DEST-TD1 | Two Bitcoin address parsers: `parse_bitcoin_address` (`core/src/derivation/bitcoin.rs`) validates and accepts any witness version and `bcrt`, while `parse_utxo_address` (`core/src/derivation/utxo_address.rs`) serves the send and refuses them. | Open: "One address model" |
| DEST-TD2 | Two canonical forms of an address: `validate_address`'s normalized value and `normalize_address` (`core/src/send/flow.rs`, with the list in `core/src/registry/address.rs`) differ for TON, Kaspa, Bitcoin Cash and Cardano; the split was the root of DEST-4. | Open: "One address model" |
| DEST-TD3 | `core/src/send/scanned_payment.rs` mixes a loose candidate list with per-scheme arms, and its scheme check knows two families only, where one table of scheme, networks, grammar, amount unit and memo keys would do. | Open: "The send pipeline" |
| DEST-TD4 | `read_scanned_payment(chain, token_contract, payload)` takes the network and the selected token from the app instead of a wallet id and holding key as the send exports do (`core/src/send/scanned_payment.rs`), so core cannot scale a token amount by the holding's decimals; no open item names this export (`payment_request_uri`'s address is in "Decide what core checks at the FFI for secrets"). | Open: "Fill a scanned token amount" |
| DEST-TD5 | The new-address check loads the whole history table on every quote to answer whether the wallet has paid one address (`paid_addresses` in `core/src/service/send_preflight.rs`). | Open: "The send pipeline" |
| DEST-TD6 | `core/src/send/payment_memo.rs` states each memo rule twice, in `validated` and again in the per-network accessors. | Open: "The send pipeline" |

**Not covered.**

- Nothing was compiled or executed, and no behaviour on a network was
  tested: what a token program or a NEP-141 contract does with the
  recipients in DEST-1 and DEST-5 is taken from their documentation.
- Per-network transaction encoding, TON's bounce flag for a recipient not
  yet initialized, Monero integrated payment ids, the `zip321` crate's
  internals and silent payments.
- The dApp flows in depth (CIP-30, the Bitcoin providers), multisig,
  staking destinations and the endpoint list `broadcast_send` takes from
  the app.
- The app repositories: how an address is shown or shortened, whether the
  warnings are shown, and the biometric gate around reveal and export.
- The CLI.
- Further recipients of one send (`SendOptions.additional_payments`,
  ZIP-321's further payments): validated at script build, not traced for
  risk warnings or review binding.
- Amounts entered in fiat.

## Network trust and dependencies, 2026-12-12

Checked: 2026-12-12, read-only: core's transport and endpoint code was read
end to end, with TLS features taken from the manifests and cargo's offline
resolution; twelve crates' advisories were read on rustsec.org and one
yanked version on crates.io. No chain endpoint was contacted and nothing
was executed.

**Scope.** `core/src/api/` (the HTTP, TCP, gRPC and Tor transports, the
network identity check, JSON-RPC and amount parsing, the UTXO readers),
the endpoint directory, broadcast and funds-scan paths of
`core/src/service/`, `core/src/store/settings.rs`,
`core/data/endpoints.toml`, the manifests and `Cargo.lock`.

**Found correct.**

- HTTP TLS: `build_reqwest_client` (`core/src/api/http.rs`) sets no
  certificate or TLS-version override; the roots and provider are
  `rustls-tls-webpki-roots` with ring (`core/Cargo.toml`, cargo's
  resolution), and `Cargo.lock` holds no native-tls or OpenSSL.
- gRPC TLS: rustls against the web PKI roots with ALPN `h2` and the server
  name; a Hedera consensus node's channel compares the SHA-384 of the
  end-entity certificate in PEM with the address book's hash and verifies
  the handshake signatures (`pinned_channel` in `core/src/api/grpc.rs`).
- Timeouts: 10 s to connect and 30 s in all over HTTP
  (`core/src/api/http.rs`), the same connect limit on a TCP dial with its
  SOCKS handshake (`core/src/api/tcp.rs`), 10 s and 120 s over gRPC, and an
  answer timeout and a message size cap on Litecoin's peer connection
  (`core/src/api/litecoin_p2p/mod.rs`).
- Tor kill switch: every HTTP request passes `send_with_retry` and
  `get_client` (`core/src/api/http.rs`), which hand out the blocked client
  while Tor is wanted and not carrying traffic; the ICP replica, Monero
  daemon, price and Sapling-parameter requests take the same path. Every
  socket is opened by `dial` (`core/src/api/tcp.rs`), which checks the
  switch before any name lookup; gRPC and Litecoin's peer connection dial
  through it. Core opens no UDP socket and builds no other client.
- A custom proxy is `socks5://` or `socks5h://` with a host and a non-zero
  port (`parsed_socks5_proxy` in `core/src/store/settings.rs`), names are
  resolved at the proxy, and a proxy that cannot be applied yields the
  blocked client.
- Network identity: an EVM endpoint's chain id, a UTXO indexer's block hash
  at the network's identity height and Solana's genesis hash are compared
  with the registry's (`verify_network` in `core/src/api/network.rs`);
  `NetworkChecks::admit` passes an endpoint to reads
  (`core/src/service/endpoint_directory.rs`) and to broadcast
  (`core/src/service/send_stage/protocols.rs`) only after its check
  passed. A check with no answer is asked again and never cached as
  passed. An endpoint whose API cannot be asked is taken for broadcast
  only when it is built in.
- A custom endpoint is validated on adding and on replacing
  (`CustomEndpoint::validated` in
  `core/src/service/endpoint_directory.rs`).
- Where a spend's signature does not commit to the input's amount
  (`reads_outputs_from_transactions` in `core/src/registry/utxo.rs`), each
  input's raw transaction is fetched, its id recomputed from the bytes and
  its amount and script taken from it (`decode_transaction` in
  `core/src/api/utxo.rs`).
- Broadcast: every endpoint is validated before any is sent to, and the
  attempt is stored as uncertain with its artifact before sending
  (`core/src/service/send_stage/mod.rs`); the id a node answers is
  compared with the local one where the signer computes one.
- JSON-RPC: a non-null `error` is a rejection, a missing `result` a decode
  error, and an XRP Ledger `status: "error"` a rejection
  (`core/src/api/json_rpc.rs`).
- Amounts are read as digits, never floats, in
  `core/src/api/coin_amount.rs` (a sign, excess decimals and a value past
  64 bits are refused) and in EVM hex quantities
  (`core/src/api/evm_json_rpc.rs`). The other adapters were searched for
  float amount fields, not read line by line.
- No request carries an API key or an identifier: the headers are
  `Accept`, `Content-Type` and the user agent `spectra-core/<version>`,
  and no URL in `core/data/endpoints.toml` holds a key or a token.
- The manifests have no `[patch]`, `[replace]` or git dependency; 810 of
  the lock file's 815 packages come from crates.io and five are the
  workspace's own.
- The CLI opens the store before it configures the network runtime, and a
  store with Tor enabled is blocked between the two
  (`core/src/service/state.rs`, `core/src/service/transport.rs`).

**Findings.**

| Id | Finding | State |
|---|---|---|
| NET-A1 | The Tor policy is loaded when the store opens (`TOR_WANTED` in `core/src/api/tor.rs`), and `begin_funds_scan` (`core/src/service/funds_scan.rs`) and `fetch_native_balance_summary` (`core/src/service/network_balance.rs`) need no open store, so a scan started before the store opens, or after it fails to open, sends a seed's candidate addresses directly although the stored setting says Tor; whether an app screen reaches a scan that early was not traced. | Open: "Hold requests to the stored Tor setting before the store opens" |
| NET-A2 | The HTTP client leaves reqwest's system and environment proxy handling on (`build_reqwest_client` in `core/src/api/http.rs`), so in direct mode a proxy the process inherits carries the wallet's requests. | Open: "Close the HTTP client's gaps" |
| NET-B1 | An endpoint whose API cannot name its network is admitted for reads unasked, a user's own included: Whatsonchain, BchRestV2, Insight, KaspaRest, Blockscout, TrongridV1, Nearblocks, Fastnear, Filfox and IcpReplica, and an Esplora, Blockbook, BlockCypher, Chronik or Unisat endpoint on a chain with no identity block (`asks_network`, `NetworkChecks::admit` in `core/src/api/network.rs`); another network's balances and statuses can then be shown as this one's. | Open: "Do not close a send's status on one endpoint's word" |
| NET-B2 | The endpoint health probe (`probe_chain_endpoints` in `core/src/service/network.rs`) and the EVM self-test (`core/src/service/diagnostic_state.rs`) send reads to endpoints the identity check has not admitted. | Not a defect: both are the checks that ask an endpoint its network |
| NET-C1 | Witness inputs on Bitcoin and Litecoin, and every input on Bitcoin Cash, BSV, Bitcoin Gold, eCash and Zcash's transparent pool, take the indexer's listed amount without reading the transaction, as do the fee bump, inscription, Babylon and coin-list readers (`core/src/service/send_stage/utxo.rs`). | Not a defect: those signatures commit to each input's amount |
| NET-C2 | That an output is unspent, its confirmed flag and its block height are one indexer's word, and the same endpoint answers the list and the transactions that verify it (`core/src/api/utxo.rs`), so an indexer can show coins that are spent or hide ones that are not. | Open: "Read what decides a send from more than one endpoint" |
| NET-D | An XRP Ledger, Stellar, Decred or Kaspa signer returns no local transaction id (`core/src/service/send_stage/xrp.rs`, `send_stage/stellar.rs`, `core/src/send/account_utxo.rs`), so the comparison in `core/src/service/send_stage/mod.rs` is skipped and the wallet tracks whatever id the broadcasting node names, another transaction's included. | Open: "Compute a transaction's id locally on every network" |
| NET-2 | The network identity check is a question a dishonest endpoint answers truthfully: it catches a misconfigured endpoint, not a lying one, and a verdict stands for the whole process (`NetworkChecks` in `core/src/api/network.rs`). | Open: "Read what decides a send from more than one endpoint" |
| NET-3 | A UTXO fee rate is the one amount carried as a float: an indexer's estimate (`core/src/api/esplora.rs`) reached the fee through `account_fee_policy` (`core/src/service/send_stage/utxo.rs`) with no upper bound; a rate that is not finite, not positive or above 10,000 per virtual byte is now refused. | Fixed |
| NET-5 | `core/src/api/tor.rs` states that every SOCKS connection gets its own circuit, and the stream is opened with no isolation setting, so balance reads for different wallets may share a circuit. | Open: "Hold requests to the stored Tor setting before the store opens" |
| NET-8 | Two fallbacks build a direct client: `build_reqwest_client` when the builder fails with no proxy asked for, and `build_blocked_client` when the dead-proxy client fails to build, so the blocked client fails open where its comment says closed (`core/src/api/http.rs`). | Open: "Close the HTTP client's gaps" |
| NET-9 | A JSON-RPC response's `id` is never compared with the request's (`core/src/api/json_rpc.rs`), and an EVM batch's answers are sorted by id without checking that the ids are the ones asked (`core/src/api/evm_json_rpc.rs`), so a node can pair an answer with another call of the batch. | Open: "Close the HTTP client's gaps" |
| NET-10 | Reported: Ethereum Classic's one built-in endpoint answers `eth_chainId` with a backend error, and ZKsync Era Sepolia's answers chain id 312 (`core/data/endpoints.toml`). | Open: "Replace the built-in endpoints that do not answer" |
| NET-I1 | HTTPS is not enforced by the client, and the built-in catalog held `http://` Monero daemons (`core/data/endpoints.toml`), whose answers anyone on the path can read and alter; mainnet's daemon is now read over HTTPS, Stagenet's three are still `http://`. Litecoin's `tcp://` peers are the peer protocol's own transport. | Fixed in part; open: "Read Monero Stagenet over HTTPS" |
| NET-I2 | A user's endpoint may be `http://` on any host (`CustomEndpoint::validated` in `core/src/service/endpoint_directory.rs`), and gRPC goes in the clear to any `http://` host, not a loopback fixture alone (`target` in `core/src/api/grpc.rs`). | Open: "Refuse plain HTTP to a remote host" |
| NET-I3 | A Hedera consensus node's host and its certificate pin both come from the mirror node's address book (`core/src/api/hedera_hapi.rs`), so the pin is worth the mirror's own TLS: a mirror can direct a submission to its own host and answer that it was accepted. | Open: "Confirm a Hedera account with more than one mirror" |
| NET-S6 | `Cargo.lock` holds versions with RustSec advisories that a later version patches: `rustls-webpki` 0.103.11, `serde_json` 1.0.149, `h2` 0.4.13, `tokio` 1.51.1, `url` 2.5.8, `libsqlite3-sys` 0.35.0, `anyhow` 1.0.102, `event-listener` 5.4.1, `memmap2` 0.9.10 and `rustix` 1.1.4, and `pin-project-lite` 0.2.17 is yanked; `rustls`, `rsa`, `paste`, `humantime` and `quinn-proto` were not confirmed in this check. Each crate is a row of the dependency advisories record of 2026-12-11. | Open: "Dependencies with advisories" |
| NET-TD1 | Comments state what the code does not keep: `core/src/api/http.rs` (a catalog that is HTTPS-only, a blocked client that fails closed, one choke point for every request), `core/src/api/grpc.rs` (plaintext for a loopback fixture), `core/src/api/tor.rs` (stream isolation), `core/src/api/network.rs` (every endpoint asked before any request), `core/src/service/send_stage/protocols.rs` (a network checked when the endpoint joined the catalog), `core/src/service/send_broadcast.rs` (a node that names no id), `core/src/service/funds_scan.rs` (endpoints named before the first batch) and `core/src/store/settings.rs` (9150 as Orbot's port). | Open: "Comments the code does not keep" |
| NET-TD2 | The Kaspa REST health probe reads `/info/network` and requires only that `networkName` is present, without comparing it with the network (`core/src/api/health.rs`), so the one answer that could identify a Kaspa endpoint is not used. | Open: "Do not close a send's status on one endpoint's word" |

**Not covered.**

- The multisig callers of `broadcast_raw` (Safe, Stellar, Aptos, Sui).
- Whether a proxy or a custom endpoint already in the store is validated
  again when the store loads.
- Amount parsing in the adapters beyond `core/src/api/coin_amount.rs` and
  the EVM quantities, which were searched for float fields only.
- The apps' launch sequence, which decides whether NET-A1 can be reached.
- Per network, that the BIP-143, BIP-341, fork-id, ZIP-244 and Kaspa
  signature hashes commit to input amounts: NET-C1 rests on the protocols
  as written, not on a reading of each signer.
- Whether the functions each advisory names are reached from core.

## Bitcoin send path and Babylon staking, 2026-12-12

Checked: 2026-12-12, read-only: Babylon's Go source (babylonlabs-io/babylon,
`x/btcstaking`), UniSat's Open API documentation and one read-only request to
its `available-utxo-data` endpoint, and vectors from bitcoinjs-lib,
btc-staking-ts 2.8.6, bip322-js, @magiceden-oss/runestone-lib and BIP-352's
own send vectors. BIPs 125, 143, 174, 341 and 352 and Bitcoin Core's fee and
dust limits were not read again in this check; no test was run.

**Scope.** Bitcoin signing, derivation and the shared UTXO builder
(`core/src/send/`, `core/src/derivation/`, `core/src/service/send_stage/`),
fee reads in `core/src/api/`, multisig PSBTs (`core/src/service/multisig/`)
and Babylon staking (`core/src/staking/babylon/`,
`core/src/service/staking_babylon.rs`).

**Found correct.**

- Babylon's staking, unbonding and slashing scripts, key sorting, the
  unspendable internal key and the tree shapes
  (`core/src/staking/babylon/script.rs`), against Babylon's
  `btcstaking/scripts_utils.go` and `types.go` and a btc-staking-ts 2.8.6
  fixture.
- The slashing transaction's amount rounding, version, lock time, sequence,
  two outputs and fee (`core/src/staking/babylon/tx.rs`), against Babylon's
  `btcstaking/staking.go` and the same fixture.
- The proof of possession signs the Babylon address's bytes with no context,
  as BIP-322 simple (`core/src/staking/babylon/pop.rs`), against Babylon's
  `MsgToSignBIP322`; the P2WPKH form matches bip322-js byte for byte.
- The unbonding witness's order and quorum, and covenant signatures verified
  against the locally built sighash before use
  (`core/src/staking/babylon/tx.rs`): a captured mainnet delegation's
  covenant signatures verify in the fixture.
- A delegation read from Babylon is used only when its staking output's
  script and value rebuild from its terms and its staker key is the wallet's
  (`core/src/service/staking_babylon.rs`); read, not checked against a
  source.
- A withdrawal's sequence is the lock's blocks, it is refused before the
  unlock height, pays the staker's own script and is priced on the signed
  virtual size (`withdrawal` in `core/src/staking/babylon/tx.rs`); read, and
  pinned by the fixture.
- A signed staking transaction's id must equal the registered one; only
  P2WPKH and P2TR inputs stake; the stake and the parameters are read again
  before signing (`core/src/staking/babylon/mod.rs`,
  `core/src/service/staking_babylon.rs`); read, not checked against a source.
- P2WPKH, nested SegWit, P2PKH and Taproot key-path sighashes, each key bound
  to its script, `SIGHASH_ALL` or the Taproot default only
  (`core/src/send/bitcoin.rs`, `bitcoin_wire.rs`, `legacy_p2pkh.rs`), against
  bitcoinjs-lib vectors: ECDSA byte for byte, the Taproot signature verified
  under bitcoinjs-lib's sighash and output key.
- Derivation paths 44', 49', 84' and 86' with coin 0 and 1, address versions,
  prefixes, the BIP-86 tweak and bech32 or bech32m by witness version
  (`core/data/chains.toml`, `core/src/derivation/bitcoin.rs`,
  `utxo_address.rs`), against bitcoinjs-lib vectors whose paths are written
  independently. The keypool, the gap scan of 20 and the extended-key depth
  checks (`core/src/service/keypool.rs`, `address_discovery.rs`) were read,
  not checked against a source.
- Inputs equal outputs plus fee in checked arithmetic, change below dust
  joins the fee, a payment below dust is refused and change pays the wallet's
  own address (`core/src/send/account_utxo.rs`,
  `core/src/service/send_stage/utxo.rs`); read, not checked against a source.
- An input without a witness is read from a previous transaction whose hash
  is verified, and a witness input's amount is committed by its sighash, so a
  wrong indexer amount yields an invalid signature and not a hidden fee
  (`core/src/api/utxo.rs`, `core/src/registry/utxo.rs`); read.
- The review digest binds the request, the prepared payload, the sender and
  the signing payload, and signing refuses a mismatch
  (`core/src/send/stages.rs`); read.
- A replacement signals with sequence `0xfffffffd`, conflicts with every
  input of the original and adds confirmed plain coins only; it is refused
  for rune, inscription and staking sends, and a child's parent fee comes
  from verified funding transactions
  (`core/src/service/send_stage/fee_bump.rs`); read against BIP-125 from
  memory.
- Every plain spend takes only outpoints on UniSat's `available-utxo-data`
  list that carry no inscription, as an allowlist, and is refused without an
  indexer (`core/src/service/send_stage/utxo.rs`,
  `core/src/api/unisat_open_api.rs`). UniSat documents the list as leaving
  out inscription, rune and Alkanes outputs, and the endpoint answered in the
  shape the client parses.
- A runestone's bytes (`core/src/send/runes.rs`) round-trip through
  @magiceden-oss/runestone-lib; a rune send refuses a memo, further payments
  and silent payments, so no other `OP_RETURN` precedes it
  (`core/src/service/send_stage/runes.rs`).
- An inscription send puts the inscribed input first and its whole value in
  output 0, and refuses a holding output that is spent, unconfirmed, holds
  several inscriptions or carries runes
  (`core/src/service/send_stage/inscription.rs`); read.
- BIP-352 sender derivation, with keys derived again at signing from the
  inputs actually spent (`core/src/send/silent_payment.rs`,
  `core/src/send/account_utxo.rs`), against the BIP's 28 send vectors.
- A dApp's PSBT: previous outputs from hash-verified transactions must equal
  the stated ones, three hash types only, key path only, the wallet's own
  plain inputs only (`core/src/send/bitcoin_dapp.rs`,
  `core/src/service/dapp/btc.rs`), against bitcoinjs-lib vectors.
- `wsh(sortedmulti)`: BIP-67 key order, threshold, witness order, partial
  signatures verified, the fee as inputs less outputs, the broadcast id equal
  to the reviewed one and inputs checked unspent again
  (`core/src/send/psbt.rs`, `core/src/derivation/multisig.rs`,
  `core/src/service/multisig/psbt.rs`), against a bitcoinjs-lib 2-of-3 whose
  final transaction matches byte for byte.
- P2SH multisig: Bitcoin Cash's fork-id digest, Dogecoin's legacy digest,
  low-S signatures, and Dogecoin amounts taken from the wallet's own holdings
  rather than the imported transaction (`core/src/send/p2sh_multisig.rs`);
  read, not checked against a source.

**Findings.**

| Id | Finding | State |
|---|---|---|
| BTC-1 | No ceiling held a fee rate on the UTXO path, whether one indexer's first answer or a typed rate, so an inflated estimate became the fee of a send, a multisig spend or a Babylon stake or withdrawal; a rate is now refused above 10,000 per virtual byte (`account_fee_policy` and `MAX_FEE_RATE` in `core/src/service/send_stage/utxo.rs`, `core/src/service/send_stage/litecoin.rs`, `core/src/service/multisig/psbt.rs`), and nothing yet weighs the fee against the amount. | Fixed in part; open: "Warn of a fee out of proportion to the amount" |
| BTC-2 | Babylon's covenant keys, quorum, slashing script and rate, the finality provider's status and the delegation's status are the first REST node's answer, and any status but pending starts the Bitcoin broadcast, so a dishonest node can have a stake locked under its own committee and take the slashed share (`core/src/api/cosmos_rest/babylon.rs`, `core/src/service/staking_babylon.rs`). | Open: "Pin Babylon's staking parameters and statuses" |
| BTC-3 | A multisig PSBT's output at the account's own script was reviewed as change at any derivation index, so a cosigner could send change to an index the wallet never reads; change is now counted only below the indexes address discovery reads, for P2WSH and P2SH (`change_within` and `tracked_places` in `core/src/service/multisig/psbt.rs`). | Fixed |
| BTC-4 | A replacement's minimum fee is computed from the replaced transaction alone, without its unconfirmed children's fees (BIP-125 rule 3), so nodes reject a speed-up of a send that has a child; no funds move; the minimum now counts every unconfirmed transaction spending the replaced one, and a replacement that would evict more than 100 or a confirmed one is refused; the minimum now pays the rate of the best-paying evicted set, and what is evicted is read again before signing and before the first broadcast (`replacement_minimum_fee` in `core/src/service/send_stage/fee_bump.rs`). | Fixed in part; open: "Read a fee bump's evicted set from more than the indexer's word" |
| BTC-5 | An inscription send carried its postage with no dust check, so one below the recipient script's threshold was signed and then rejected at broadcast; it is now refused at build (`postage_dust` in `core/src/service/send_stage/inscription.rs`). | Fixed |
| BTC-6 | `docs/CHAIN-SUPPORT.md` gave Bitcoin a 1 sat/vB fallback the code does not have, and now states the rule the code follows; the comment on `fetch_fee_rate` in `core/src/api/esplora.rs` still says 10 sat/vB is used when the estimate is unavailable, where an unavailable endpoint is an error. | Fixed in part; open: "Comments the code does not keep" |
| BTC-7 | A Babylon registration simulated above about 7.1 million gas is given a limit above the 10 million a node's mempool admits, so it is refused at submission with no fee charged; the limit now stops at 10,000,000 (`core/src/service/staking_babylon.rs`). | Fixed |
| BTC-8 | A Bitcoin quote does not count the `OP_RETURN` output a memo adds, so a maximum sent with a memo is refused as insufficient; the quote now counts it (`core/src/service/send_stage/utxo.rs`). | Fixed |
| BTC-TD1, BTC-TD2, BTC-TD3, BTC-TD4, BTC-TD5 | One fact in several places: a multisig spend priced in `f64` beside the exact `fee_for_vsize` (`core/src/service/multisig/psbt.rs`, `core/src/service/send_stage/litecoin.rs`) and its coin selection beside `select`; three script builders (`core/src/send/bitcoin_wire.rs`, `core/src/send/bitcoin.rs`, `core/src/derivation/utxo_address.rs`); two Bitcoin address parsers (`core/src/derivation/bitcoin.rs`, `utxo_address.rs`); the Taproot tweak by hand and by rust-bitcoin. | Open: "Bitcoin scripts, addresses and fees" |
| BTC-TD6 | `estimate_vsize` (`core/src/send/psbt.rs`) and `estimate_size` (`core/src/send/p2sh_multisig.rs`) assume one-byte pushes for the key count and threshold, one or two bytes short above 16 keys. | Open: "Bitcoin scripts, addresses and fees" |
| BTC-TD7 | The registry states a flat 546 dust for every Bitcoin script (`core/src/registry/utxo.rs`) beside the per-script rule Litecoin and an inscription's postage use. | Open: "Bitcoin scripts, addresses and fees" |
| BTC-TD8 | An Esplora answer that lists no usable target yields 10 sat/vB (`fetch_fee_rate` in `core/src/api/esplora.rs`) beside Litecoin's 1 sat/vB and Bitcoin's error on a failed read. | Not a defect: stated as the fee rule in `docs/CHAIN-SUPPORT.md` |
| BTC-TD9 | Signet is identified by its genesis block, which every custom signet shares (`identity_block` in `core/src/registry/utxo.rs`). | Open: "Bitcoin scripts, addresses and fees" |
| BTC-TD10 | `Network::Bitcoin` is written into Babylon's code in place of the chain's network (`core/src/staking/babylon/mod.rs`, `core/src/service/staking_babylon.rs`). | Open: "Bitcoin scripts, addresses and fees" |
| BTC-9 | A quoted maximum was priced without the change output every built spend is priced with, so on Bitcoin, Decred, Kaspa, Qtum and Fractal Bitcoin a send of the maximum was refused as insufficient; the quote is now priced as the build (`core/src/service/send_stage/utxo.rs`). | Fixed |

**Not covered.**

- No test or build was run: an item pinned by a vector rests on reading the
  generator and the asserting test.
- BIP-21 parsing and message signing (`core/src/send/message/`), other than
  Babylon's BIP-322 proof of possession.
- The texts of BIPs 125, 143, 174, 341 and 352, which were not read again.
- UniSat under indexer lag, and whether its list holds unconfirmed outputs,
  which decides whether a child-pays-for-parent spend can pass the plain
  check; the first is recorded in `docs/OPEN-ITEMS.md` as
  "Guard the plain-coin list against a lagging Ordinals indexer".
- Whether a rune-bearing output that also carries Alkanes is safe as a rune
  input.
- The Cosmos side of a Babylon registration (signing, gas), and the Blockbook
  and BlockCypher adapters beyond their fee reads.
- The generator of the P2SH multisig vectors beyond its header.
- How the apps draw a review: the fee's prominence, a change output's place
  and the slashing rate.

## UTXO networks other than Bitcoin, 2026-12-12

Checked: 2026-12-12, read-only: the networks' node sources (rusty-kaspa at
master and tags v1.0.1 and v0.15.2, dcrd, Litecoin Core's `libmw` and
`policy.h`, Peercoin, Bitcoin Gold, Dogecoin, Dash, Qtum, DigiByte,
`chronik.proto`) and vectors from kaspa-wasm, dcrd, ltcd's `mweb` branch,
bitcoinjs-lib, ecash-lib, bchaddrjs, ecashaddrjs and zcash-test-vectors. No
test was run and no live endpoint was asked.

**Scope.** Kaspa, Decred, transparent Zcash, Litecoin with MWEB, Bitcoin
Cash, eCash, BSV, Bitcoin Gold, Dogecoin, Dash, Peercoin, Qtum, DigiByte and
Fractal Bitcoin: their builders and signers in `core/src/send/`, addresses
and key formats in `core/src/derivation/`, indexer clients in
`core/src/api/`, and per-network facts in `core/src/registry/utxo.rs`,
`core/src/service/send_stage/` and `core/data/chains.toml`.

**Found correct.**

- Kaspa's sighash (keyed BLAKE2b, field order) and Schnorr signing
  (`core/src/send/kaspa.rs`), against rusty-kaspa's `sighash.rs` and
  kaspa-wasm sighash vectors.
- Kaspa's KIP-9 storage mass and the 100,000 standard limit
  (`core/src/send/kaspa.rs`), against rusty-kaspa; the node fills storage
  mass on mempool entry, so a submission without `mass` is accepted
  (`core/src/api/kaspa_rest.rs`).
- Kaspa's address codec: versions 0, 1 and 8 with the payload length and the
  network prefix enforced (`core/src/derivation/kaspa.rs`), against
  kaspa-wasm addresses.
- Decred's serialization, prefix and witness hashes and `SIGHASH_ALL` digest
  (`core/src/send/decred.rs`), against dcrd's `sighash.go` and its
  `TestCalcSignatureHash` vector.
- Decred's BLAKE-256, hash160, base58check and address versions, with
  `Dk`, `De` and `DS` addresses refused (`core/src/derivation/decred.rs`),
  against dcrd's `stdaddr` vectors.
- Decred's relay fee of 10 atoms a byte, dust of 6,030 and size estimate,
  against dcrd's `policy.go`; its coins come from a raw transaction whose
  prefix hash must equal the id asked for (`core/src/api/insight.rs`), read,
  not checked against a source.
- Transparent Zcash's ZIP-244 id and signature digests and version 5 layout
  (`core/src/send/zcash.rs`): a mainnet transaction's id and signatures
  verify under core's digests, and zcash-test-vectors is the reference; the
  ZIP's text was not read again.
- Zcash's branch id and expiry follow librustzcash's schedule, and a send is
  refused unless Blockbook's stated branch matches
  (`core/src/registry/utxo.rs`, `core/src/api/blockbook.rs`); read, not
  checked against a source.
- Sapling and unified recipients are refused from transparent funds
  (`core/src/send/zcash_stages.rs`), and the ZIP-317 fee by counts is an
  upper bound for the scripts core spends and pays; read.
- Litecoin MWEB: output creation and rewind, input and kernel keys, signature
  messages, offsets, weights and fee, the peg-in script, policy limits and
  serialization (`core/src/send/litecoin_mweb/`,
  `core/src/api/litecoin_p2p/wire.rs`), against `libmw`; six mainnet block
  bodies verify and encode again byte for byte, and ltcd's `coin_test.go`
  vector passes.
- Litecoin's light client: scrypt proof of work, retargeting, the HogEx
  transaction proved by a merkle branch and committing to the MWEB header,
  the leaf set root and output proofs (`core/src/api/litecoin_p2p/mod.rs`);
  read, the MMR verifier's internals not traced.
- Litecoin's dust at 30,000 per kvB, against `policy.h`; its money limit,
  version bytes and prefix (`core/src/send/litecoin.rs`,
  `core/src/registry/utxo.rs`) read, not checked against a source.
- The BIP-143 digest with a fork id for Bitcoin Cash, eCash, BSV and Bitcoin
  Gold (`core/src/send/legacy_p2pkh.rs`, `core/src/send/p2sh_multisig.rs`),
  against Bitcoin Gold's interpreter for fork id 79, a bitcoinjs-lib digest
  and ecash-lib's builder.
- CashAddr decoding: checksum, length, versions 0 and 8 only, mixed case and
  a foreign prefix refused, P2SH32 and token-aware types refused, eCash
  refusing legacy and `bitcoincash:` addresses
  (`core/src/derivation/utxo_address.rs`), against bchaddrjs and ecashaddrjs
  round trips.
- Chronik's protobuf tags, token outputs left out of spending and a coinbase
  maturity of 100 (`core/src/api/chronik.rs`), against `chronik.proto` and
  the node's `consensus.h`.
- Dogecoin's fee of 0.01 DOGE per kB, dust and version bytes, and Dash's
  relay and dust constants, against their node sources; the legacy
  `SIGHASH_ALL` digest (`core/src/send/legacy_p2pkh.rs`) against
  bitcoinjs-lib; inputs of legacy-digest networks are read from a previous
  transaction whose hash is checked (`core/src/api/utxo.rs`).
- Peercoin version 3: no timestamp in the serialization or the digests, the
  fee rule, the money limit, version bytes, prefixes and maturity
  (`core/src/send/peercoin.rs`, `core/src/registry/utxo.rs`), against
  Peercoin's source; signing quotes again and refuses a changed fee
  (`core/src/service/send_stage/peercoin.rs`).
- Qtum's and DigiByte's version bytes, prefixes, fee floors, dust and
  DigiByte's Taproot height, against their node sources; that Fractal keeps
  Bitcoin's versions is read, not checked against a source.
- WIF versions, with a foreign network's and an uncompressed key refused
  (`core/src/registry/keys.rs`, `core/src/derivation/key_formats.rs`),
  against node sources for Peercoin, Dogecoin, DigiByte, Bitcoin Gold and
  Qtum; the rest read, not checked against a source.
- Indexer amounts are parsed as exact integers or decimal text, never as
  floating point (`core/src/api/coin_amount.rs`, `blockbook.rs`,
  `kaspa_rest.rs`, `chronik.rs`, `blockcypher.rs`); SLIP-44 paths in
  `core/data/chains.toml` are pinned by per-network SDK or bitcoinjs-lib
  addresses.

**Findings.**

| Id | Finding | State |
|---|---|---|
| UTXO-1 | Kaspa's fee was counted over a size of 62 bytes of overhead and 119 per input where rusty-kaspa's `transaction_estimated_serialized_size` gives 94 and 118, so a spend with fewer than 32 inputs paid less than the node's minimum and was refused on submission; the sizes are now rusty-kaspa's (`FeePolicy::size` in `core/src/service/send_stage/utxo.rs`), and its test still asserts numbers entered by hand, not an SDK's mass. | Fixed in part; open: "Prove Kaspa's mass against an SDK" |
| UTXO-2 | No ceiling held an indexer's fee rate on Litecoin, DigiByte and Fractal Bitcoin, so an inflated estimate became the fee; a rate is now refused above 10,000 per virtual byte (`account_fee_policy` in `core/src/service/send_stage/utxo.rs`, `core/src/service/send_stage/litecoin.rs`, `core/src/service/send_preview.rs`), and nothing yet weighs the fee against the amount. | Fixed in part; open: "Warn of a fee out of proportion to the amount" |
| UTXO-3 | A Decred witness writes `0xFFFFFFFF` for `block_height` under a comment that calls it the sentinel, where dcrd's null height is 0 (`core/src/send/decred.rs`); the field is outside the id and the signature digest and the network accepts either. | Open: "Write a Decred witness's null block height as zero" |
| UTXO-TD1 | Fee tests for Kaspa, Decred and the static-fee networks assert core's own size constants, none taken from an SDK (`core/src/service/tests/send_stage_utxo.rs`). | Open: "Vectors that pin a layout independently" |
| UTXO-TD2, UTXO-TD3 | Vector generators enter by hand what they should prove: version bytes and prefixes in `tests/vectors/generate-derivation-profile-vectors.cjs`, and the fork-id hash type, Bitcoin Gold's 79 included, in `tests/vectors/generate-account-utxo-vectors.cjs`. | Open: "Vectors that pin a layout independently" |
| UTXO-TD4 | eCash's balance counts the XEC on token-carrying outputs, which no send spends, so the balance shown exceeds what can be sent by 546 satoshis per token output (`fetch_balance` and `fetch_utxos` in `core/src/api/chronik.rs`). | Open: "Leave eCash token outputs out of the balance" |
| UTXO-TD5 | BlockCypher's unspent read asks for no limit and reads one page, so a wallet with more outputs than the default page sees part of its coins (`fetch_utxos` in `core/src/api/blockcypher.rs`); the page size was not read from BlockCypher's documentation. | Open: "Read every page of a wallet's outputs" |
| UTXO-TD6 | Bitcoin Cash's and Dash's static fees are twice the minimum relay fee, and rounding up to a started kilobyte overpays slightly on every legacy network (`static_fee_units` in `core/src/registry/send.rs`, `FeePolicy::fee` in `core/src/service/send_stage/utxo.rs`). | Open: "Bitcoin scripts, addresses and fees" |
| UTXO-TD7 | Bitcoin Cash, BSV and eCash sign with one fork id, so a coin from before their splits held under one key can be replayed across them, and nothing in the wallet guards it (`sighash_fork_id` in `core/src/registry/utxo.rs`). | Open: "Replay between Bitcoin Cash, BSV and eCash" |
| UTXO-TD8 | Peercoin's 0.01 PPC minimum output is enforced for version 3, where consensus applies it only below version 3 (`core/src/send/peercoin.rs`). | Open: "Bitcoin scripts, addresses and fees" |
| UTXO-TD9 | Taproot recipients are refused on Qtum and Bitcoin Gold on the word of a comment about activation, not checked against the networks (`core/src/registry/utxo.rs`). | Open: "Bitcoin scripts, addresses and fees" |

**Not covered.**

- No test was run and no live endpoint was asked, so the Kaspa fee is not
  confirmed against a node.
- The scan, cache and history logic of `core/src/service/litecoin_mweb.rs`,
  and the MMR proof verifier and handshake in
  `core/src/api/litecoin_p2p/mod.rs`, which were read in outline.
- In `core/src/send/p2sh_multisig.rs`, the review, the decoder and the
  Bitcoin Cash PSBT codec; only the digest, build, signature script and
  finalizing were read.
- `core/src/api/whatsonchain.rs`, `core/src/api/bch_rest_v2.rs` and the
  adapters' history paths beyond their amount parsing.
- Signing for Qtum, DigiByte and Fractal Bitcoin and the shared coin
  selection, which the Bitcoin check covers.
- `cli/` and both apps.
- Not read from a source in this check: Litecoin's, Dash's and Zcash's version bytes,
  the CashAddr specification, the texts of ZIP-244 and ZIP-317, Kaspa's
  opcodes.
- Not verifiable: NU7's branch id and expiry delta, Fractal Bitcoin's
  parameters, BSV's rule on P2SH after Genesis.

## Monero and Zcash shielded, 2026-12-12

Checked: 2026-12-12, read-only: wallet2's source and its burning-bug fix
(monero-project/monero, pull request 4438) with Monero's post-mortem, Monero's
`URI_SCHEME.md`, the Zcash wallet threat model, the sources of the pinned
crates (monero-wallet 0.2.0, monero-interface 0.2.0, monero-daemon-rpc 0.2.0,
monero-address 0.1.0, zcash_client_backend 0.25.0, zcash_proofs 0.31.0,
zip321 0.10.0) and vectors from monero-ts 0.11.20, monero-python 1.1.1,
tevador/polyseed, monerod and monero-wallet-rpc v0.18.5.5 and
zcash-test-vectors. One read-only request was made to a public Monero node
over HTTPS; no test was run.

**Scope.** Monero on mainnet and Stagenet and Zcash's shielded pools:
derivation (`core/src/derivation/monero.rs`, `monero_words.rs`,
`polyseed.rs`), scanning, sending and proofs (`core/src/send/monero_local.rs`,
`monero_proof.rs`, `core/src/service/monero_wallet.rs`,
`core/src/api/monero_daemon_rpc.rs`), and the shielded wallet
(`core/src/send/zcash_shielded.rs`, `core/src/service/zcash_shielded.rs`,
`core/src/api/lightwalletd.rs`, `core/src/catalog/restore_heights.rs`).

**Found correct.**

- Monero's spend and view keys, network bytes and chunked base58
  (`core/src/derivation/monero.rs`), against monero-ts 0.11.20 primary and
  subaddress vectors, account above 0 and past the lookahead included.
- The 25-word seed's decoding, per-language prefix length and checksum word
  over 13 word lists (`core/src/derivation/monero_words.rs`), against
  monero-python 1.1.1; Japanese is not in the vectors.
- Polyseed's constants, checksum, key derivation salt and birthday, with
  reserved features and an encrypted seed refused
  (`core/src/derivation/polyseed.rs`), against tevador/polyseed's C library.
- Only 25-word and 16-word phrases are read for Monero, never BIP-39, and an
  imported private spend key is refused when zero or not below the group
  order (`core/src/derivation/monero.rs`,
  `core/src/derivation/key_formats.rs`); read, not checked against a source.
- An output unlocks after 10 blocks as in wallet2, a key image is
  `(spend + offset)·Hp(P)`, and spent outputs are found from block inputs and
  the pool (`unlocked` and `scan_blocks` in `core/src/send/monero_local.rs`);
  read, not checked against wallet2's source.
- A previous-hash mismatch or a height that went back resets the scan
  (`scan` in `core/src/send/monero_local.rs`); read.
- Ring size 16, decoys asked for at the last scanned block's height, and
  the fee priority mapping, against the sources of monero-wallet 0.2.0 and
  monero-daemon-rpc 0.2.0; the decoy sampler's statistics were not examined.
- Change pays the spending account's address 0, and at most one integrated
  address is paid in a transaction, against monero-wallet 0.2.0's source.
- A daemon must state that it is synchronized, on hard fork 16 and on the
  wallet's network; an `untrusted` reply is refused, and a fetched
  transaction is bound to the hash asked for
  (`core/src/api/monero_daemon_rpc.rs`); read.
- What is signed is what was reviewed: the plan is sealed, its fields are
  compared with the stored ones, `validate_monero` binds payments and fee,
  and inputs are checked unspent and unlocked again
  (`sign` in `core/src/send/monero_local.rs`, `core/src/send/stages.rs`);
  read, not checked against a source.
- Out, in, spend and reserve proofs, and the key image export file's
  decryption and per-image signature check (`core/src/send/monero_proof.rs`,
  `core/src/service/monero_proofs.rs`), against proofs generated by monerod
  and monero-wallet-rpc v0.18.5.5 on a regtest network.
- A view-only wallet's view key must match its address, and key images are
  imported only into a watch-only wallet whose keys match the file
  (`core/src/derivation/monero.rs`, `core/src/service/monero_proofs.rs`);
  read.
- Monero restore heights: a created wallet starts at the last compiled
  checkpoint, a polyseed at the checkpoint before its birthday, and a typed
  height past the estimated tip by more than 30 days is refused
  (`core/src/catalog/restore_heights.rs`, `core/src/service/wallet_import.rs`);
  read, the checkpoint data not verified.
- Sapling's parameter hashes equal zcash_proofs 0.31.0's constants and are
  verified on every load and after download
  (`core/src/send/zcash_shielded.rs`, `core/src/service/zcash_shielded.rs`).
- ZIP-321 codes are parsed by zip321 0.10.0, which refuses an unknown `req-`
  parameter; a memo that is not text is refused and further payments need
  amounts (`core/src/send/scanned_payment.rs`).
- A unified address holds Orchard and Sapling receivers and no transparent
  one, and matches a zcash-test-vectors entry
  (`core/src/service/tests/zcash_shielded.rs`).
- A payment goes to the Orchard receiver, then Sapling, and to a transparent
  one only when the address has no shielded receiver, against
  zcash_client_backend 0.25.0's source; the transparent send path refuses
  unified and Sapling recipients, so nothing is downgraded silently
  (`core/src/send/zcash_stages.rs`).
- Signing decodes the stored proposal again against the database, reviews
  it again and requires it to equal the reviewed view; the spending key
  comes from the BIP-39 seed at the account's index; the server's consensus
  branch must be the one for the next block (`sign` in
  `core/src/send/zcash_shielded.rs`, `core/src/service/send_identity.rs`,
  `core/src/service/zcash_shielded.rs`); read.
- A payment to a TEX address (ZIP-320) is two transactions broadcast in
  order, and a memo goes to shielded recipients only, at most 512 bytes
  (`core/src/send/zcash_shielded.rs`, `core/src/service/send_broadcast.rs`);
  read, not checked against the ZIPs' text.
- Built-in lightwalletd endpoints are `https://`, gRPC uses rustls with
  webpki roots, and compact blocks are checked for order and previous-hash
  continuity, a break rewinding 10 blocks (`core/data/endpoints.toml`,
  `core/src/api/grpc.rs`, `core/src/api/lightwalletd.rs`).

**Findings.**

| Id | Finding | State |
|---|---|---|
| PRIV-1 | A second output to a one-time key the wallet already held stopped the scan at that block for good ("Duplicate Monero output"), so anyone knowing an address could freeze a wallet for two fees, and a view-only wallet without key images counted both outputs; the wallet now keeps the larger while the held one is unspent, compared by output key, and scans on (`spendable_twin` and `scan_blocks` in `core/src/send/monero_local.rs`). | Fixed |
| PRIV-2 | Monero's one built-in mainnet daemon was an `http://` row, giving any party on the path the daemon's powers over fees, decoys and the payments shown; the mainnet row is now `https://` (`core/data/endpoints.toml`), Stagenet's rows are still `http://`, and the single mainnet daemon and a user-added `http://` host are recorded as "More than one Monero mainnet daemon" and "Refuse plain HTTP to a remote host". | Fixed in part; open: "Read Monero Stagenet over HTTPS" |
| PRIV-3 | A daemon's fee rate was accepted up to 1,000,000,000 piconero per unit of weight with any rounding mask, so a daemon could round a fee up to whatever the account could pay; a rate above 240,000,000 or a mask above 10,000 is now refused, wallet2's bounds (`fee_rate` and `network_rounding` in `core/src/send/monero_local.rs`). | Fixed |
| PRIV-4 | Every output whose key image is in a stored signed Monero send counts as spent, and nothing releases one that was refused, abandoned or dropped from the pool, so those funds cannot be sent short of removing the wallet and importing it again (`monero_spendable` in `core/src/service/monero_wallet.rs`, `core/src/wallet_db/sends.rs`). | Open: "Release what a signed send that will not be sent reserves" |
| PRIV-5 | Only the first recipient passed the network's address rule, so a featured address, which `docs/CHAIN-SUPPORT.md` says is refused, was accepted as a further recipient; every recipient now passes the rule before a stage builds (`core/src/service/send_stage/mod.rs`). | Fixed |
| PRIV-6 | A transaction lightwalletd returns is stored without checking that it hashes to the id asked for, at the height the server states, so a dishonest server can have a fabricated transaction stored as mined (`core/src/service/zcash_shielded.rs`); the module comment in `core/src/api/lightwalletd.rs` also says a connection checks the server's network, which runs only when an endpoint is admitted. | Open: "Bind a lightwalletd transaction to the id asked for" |
| PRIV-7 | A `monero:` code's `tx_payment_id` was dropped without a word, so a deposit to a service that still attributes by payment id arrived unattributed; such a code is now refused (`core/src/send/scanned_payment.rs`). | Fixed |
| PRIV-8 | A created Zcash wallet's birthday is extrapolated from a reference block, and one past the chain's tip is refused, not clamped, so with a clock more than a week ahead or a slow chain the shielded account cannot be created until the chain passes that height (`core/src/catalog/restore_heights.rs`, `core/src/service/zcash_shielded.rs`). | Open: "Clamp a new Zcash wallet's birthday to the tip" |
| PRIV-TD1, PRIV-TD3, PRIV-TD4, PRIV-TD7 | Monero code that repeats or hand-parses: largest-first selection in `core/src/service/monero_wallet.rs` and `core/src/send/monero_local.rs`; `transaction_keys` parsing `SignableTransaction` bytes by hand; `PrivatePlan` repeating prepared fields to compare them; base58 tables written twice and `is_mainnet: bool` in `core/src/derivation/monero.rs`. | Open: "Monero and Zcash" |
| PRIV-TD2 | Two models of an input in use: the scan cache's `pool_spent` and the key images of stored signed sends (`core/src/send/monero_local.rs`, `core/src/service/monero_wallet.rs`), the root of PRIV-4. | Open: "Release what a signed send that will not be sent reserves" |
| PRIV-TD5, PRIV-TD6 | The Zcash database is opened again, with its migration check, in each of about ten closures per sync batch, and history is read with raw SQL over zcash_client_sqlite's views with a hard-coded `EPHEMERAL_KEY_SCOPE` (`core/src/service/zcash_shielded.rs`). | Open: "Monero and Zcash" |
| PRIV-TD8 | `identity` in `core/src/send/monero_proof.rs` was kept under `#[allow(dead_code)]`; it is removed. | Fixed |
| PRIV-TD9 | Two models at rest for one kind of data: Monero's scan cache is encrypted under a key derived from the view key, and the Zcash wallet database, which holds the full viewing key and the history, is plain SQLite (`core/src/service/zcash_shielded.rs`, `core/src/service/monero_wallet.rs`). | Open: "Protect what the wallet database tells" |
| PRIV-TD10 | Address validation of further recipients was left to each network's builder; the shared stage now validates every recipient (`core/src/service/send_stage/mod.rs`). | Fixed |

**Not covered.**

- No test or build was run: an item pinned by a vector rests on reading the
  generator and the asserting test.
- `tools/zcash-fixture`, `cli/`, `tests/acceptance` and both apps.
- The cryptography inside the upstream crates (CLSAG, Bulletproofs+, the
  decoy sampler's distribution, Halo2, Groth16, shardtree), and
  librustzcash's change, anchor, expiry and note selection beyond the calls
  core makes.
- How zcash_client_sqlite treats a note stored without a tree position,
  which sizes PRIV-6.
- The data files against their stated sources:
  `core/data/monero-checkpoints.json`, the Zcash reference block and the
  Zcash address, ZIP-321 and message-signature fixtures.
- The spend and reserve proof paths of `core/src/service/monero_proofs.rs`,
  read in outline; the algorithms in `core/src/send/monero_proof.rs` were
  read in full.
- Whether an endpoint a user adds may be `http://` on a remote host, and how
  the Zcash database and the Monero scan cache are protected at rest.
- wallet2's rule for releasing an unconfirmed transfer's inputs, and the
  references for the 25-word seed, polyseed and message signatures, which
  were not read in this check.
- The advisory text for the pinned `orchard` and `halo2_gadgets` versions,
  and the RustSec database for the Monero crates.

## EVM networks, Safe multisig and ENS, 2026-12-12

Checked: 2026-12-12, read-only: the code was read against Safe.sol v1.4.1,
`@safe-global/safe-deployments` 1.37.63, `@safe-global/protocol-kit` 6.1.2
with viem, ethers' selectors and signing vectors, the OP Stack, Mantle and
Scroll gas price oracle contracts, ethereum-lists/chains, Circle's USDC
address list and the USDT0 deployments page. No test was run and nothing was
broadcast.

**Scope.** EVM transfers, fees and nonces (`core/src/send/evm.rs`,
`core/src/api/evm_json_rpc.rs`, `core/src/registry/evm.rs`), Safe multisig
(`core/src/send/safe.rs`, `core/src/api/evm_safe.rs`,
`core/src/service/multisig/safe.rs`), message signing
(`core/src/send/message/mod.rs`), ENS, EIP-681, ERC-20 approvals, ERC-721 and
ERC-1155 transfers, EVM history and the EVM rows of `core/data/tokens.toml`.
Core has no EVM dApp provider (`connects_dapps` in `core/src/registry/mod.rs`
names Cardano and Bitcoin alone), so there is no `eth_sign`, typed-data or
chain-switch surface.

**Found correct.**

- Function selectors and type hashes in `core/src/api/evm_json_rpc.rs`,
  `api/evm_nft.rs`, `api/evm_safe.rs`, `send/evm.rs` and `send/safe.rs`
  (ERC-20, ENS, ERC-721, ERC-1155, ERC-165, the rollup oracles' calls, Safe's
  `execTransaction` and reads, `DOMAIN_TYPEHASH`, `SAFE_TX_TYPEHASH`, the
  guard slot) equal those recomputed with ethers' `id()`.
- Legacy EIP-155 and type-2 signing (`core/src/send/evm.rs`): raw bytes equal
  ethers' `Wallet.signTransaction` in the vectors of
  `tests/vectors/generate-evm-legacy-vectors.cjs` and
  `generate-nft-transfer-vectors.cjs`.
- Type-2 field order, `yParity`, minimal `r` and `s`, low-s signatures and the
  checked arithmetic of `maximum_fee_wei` (`core/src/send/evm.rs`): read, not
  checked against a source.
- ERC-721 and ERC-1155 `safeTransferFrom` call data equals ethers' vectors.
  ERC-20 `transfer` and `approve` call data and the refusal of an amount past
  `u128`: read, not checked against a source.
- EIP-191 `personal_sign` (`core/src/send/message/mod.rs`) equals ethers'
  `Wallet.signMessage` in
  `tests/vectors/generate-message-signature-vectors.cjs`; EIP-712 typed data
  is refused by `check_is_message`.
- Rollup fees: `getL1FeeUpperBound` over the unsigned size and
  `getOperatorFee` over the gas limit match the OP Stack's
  `GasPriceOracle.sol`; Mantle's bound times `tokenRatio()` plus an
  unmultiplied operator fee matches mantle-v2's oracle and op-geth's
  `rollup_cost.go`; Scroll's `getL1Fee(bytes)` takes the unsigned payload
  padded by 68 bytes, an upper bound by `L1GasPriceOracle.sol`'s own
  description.
- Fee and gas rules (`core/src/api/evm_json_rpc.rs`, `core/src/send/evm.rs`):
  a maximum fee of twice the next base fee plus the tip, a 20% gas buffer
  (7.5% on Monad) with 21,000 left exact, a maximum send that subtracts gas
  and rollup fee, a prepare stage that reads `decimals()` again and refuses a
  change, a validate stage that reads nonce, rollup fee and balances again
  before signing: read, not checked against a source.
- The nonce is the greatest of the node's pending count, a local pending
  send's plus one and a signed unsent one's plus one; an override is checked
  against the latest nonce; a replacement raises both fees by a fifth
  (`next_send_nonce` in `core/src/service/send_records.rs`): read, not checked
  against a source.
- A reviewed revocation or NFT transfer is derived again and compared with the
  stored payload (`operation_fee` in `core/src/send/stages.rs`), and the sign
  stage signs the stored payload alone.
- Nine chain ids in `core/src/registry/evm.rs` (Robinhood Chain, Arc, Stable,
  MegaETH, 0G and its Galileo testnet, X Layer testnet, Sonic testnet, peaq)
  equal ethereum-lists/chains; the other 50 were read, not checked against a
  source. `eth_chainId` is asked of each endpoint before use
  (`core/src/api/network.rs`) and the chain id is inside every signature.
- Token rows: 20 USDC deployments equal Circle's published address list and 14
  USDT0 deployments equal the USDT0 deployments page. At send time a token's
  places are read from the chain and must equal the reviewed value; the
  catalog is not trusted.
- A native coin's ERC-20 face (Arc's and Stable's checked against Circle's and
  USDT0's lists; Celo's and Metis's read, not checked against a source) is no
  token deployment: discovery leaves it out (`without_native_coin_face`) and a
  custom token at it is refused, so the coin is not counted twice.
- EIP-55 (`core/src/validation/address.rs`): a mixed-case address must equal
  its checksum, read before it folds to lower case, and the `xdc` prefix is
  taken on XDC alone: read, not checked against a source.
- ENS normalization and namehash equal viem's `normalize` and `namehash`,
  cross-checked with ethers (`tests/vectors/generate-ens-vectors.cjs`). A zero
  resolver, a zero address and a malformed word are never an address, only
  `.eth` on Ethereum mainnet resolves, wildcard and CCIP names fail closed,
  and the review resolves again and refuses a changed answer.
- EIP-681 (`core/src/send/scanned_payment.rs`): `@chain_id` must equal the
  selected network, and only `/transfer` is taken, refused when its token is
  not the one selected.
- Safe singletons: all ten addresses equal `@safe-global/safe-deployments`
  1.37.63 (1.3.0 canonical, EIP-155 and zkSync, L1 and L2; 1.4.1 canonical and
  zkSync). The proxy runtime code hashes for 1.3.0 and 1.4.1 equal a hash
  recomputed over the proxy's bytecode, which was not read from its source
  in this check.
- A Safe transaction's hash, struct hash, EIP-712 domain, signatures and
  `execTransaction` call data equal protocol-kit 6.1.2's with viem
  (`core/src/send/safe.rs`).
- Safe signature rules match Safe.sol v1.4.1: `v` of 27 or 28 direct, 31 or 32
  `eth_sign`, 0 and 1 refused, owners strictly ascending, duplicates refused.
  A delegate call is refused, the proxy, singleton and version are checked,
  and the policy is read again before signing and executing.
- History and approvals (`core/src/api/blockscout.rs`,
  `core/src/service/wallet_approvals.rs`, `core/src/service/wallet_nfts.rs`):
  amounts are integer strings, a tracked token's places are core's and not the
  explorer's, a revocation is `approve(spender, 0)` bound to its review, and
  an NFT transfer reads the standard through ERC-165 and refuses the sender's
  own and the zero address: read, not checked against a source.

**Findings.**

| Id | Finding | State |
|---|---|---|
| EVM-1 | A Safe transaction read from another owner with `safeTxGas`, `baseGas`, `gasPrice`, `gasToken` or `refundReceiver` set was signed under a review of one output and a fee of zero, so one owner could have the Safe pay its tokens to a refund receiver on execution. (`core/src/send/safe.rs` `review`, `pays_refund`) | Fixed |
| EVM-2 | The new-address warning was cleared by any history row on the network, a received or zero-amount transfer from a look-alike address included; it now counts sends of a non-zero amount of the network's coin or a listed token, which no contract a stranger deploys supplies. (`core/src/service/send_preflight.rs` `paid_addresses`; `core/src/service/history_decode.rs`) | Fixed |
| EVM-3 | Executing a Safe transaction signs and broadcasts the executing owner's own transaction in one call, at a node-stated fee that no review shows and only the owner's balance bounds; its priority fee is the newest block's 25th-percentile reward from the first endpoint to answer, which "Bound the fees that have no ceiling" records for every EVM send. (`core/src/service/multisig/safe.rs` `execute_safe`; `core/src/api/evm_json_rpc.rs` `parse_fee_history`) | Open: "Review and bound the fee of a Safe execution" |
| EVM-4 | A coin or ERC-20 send to the zero address, or a token transfer to the token's own contract, was built and signed, destroying what was sent. (`core/src/service/send_stage/mod.rs` `build_send_with_review`) | Fixed |
| EVM-5 | An approval whose live `allowance()` read failed is dropped while the list calls itself complete, so an unlimited approval can go unseen and unrevoked. (`core/src/service/wallet_approvals.rs`) | Open: "Do not call an approvals list complete when a read failed" |
| EVM-6 | `personal_sign` signed any text, a 32-byte one equal to a Safe transaction hash included, and that signature is a Safe owner's once its `v` is raised by four; a message of exactly 32 bytes is now refused on EVM networks. (`core/src/send/message/mod.rs` `check_is_message`) | Fixed |
| EVM-TD1 | A broadcast EVM send the network dropped holds its nonce for good through its pending history row, which only a receipt resolves, and `replacement_draft` reads the old transaction's nonce and fees from a node, so speed-up and cancel fail exactly when no node knows it any more; later sends are signed past the gap and wait until the stored bytes are broadcast again. (`core/src/service/send_records.rs` `next_send_nonce`; `core/src/service/pending_status.rs`; `core/src/service/owned_send.rs` `replacement_draft`) | Open: "Release what a signed send that will not be sent reserves" |
| EVM-TD2 | No SDK vector covers a transaction with a non-empty EIP-2930 access list, which core encodes. (`core/src/send/evm.rs`) | Open: "Vectors that pin a layout independently" |
| EVM-TD3 | `usd-coin` on Scroll, Mantle and BNB Smart Chain is a bridged or Binance-pegged token (18 places on BNB Smart Chain) under a description that says Circle-issued. (`core/data/tokens.toml`) | Open: "Describe a bridged token as what it is" |
| EVM-TD4 | A Safe transaction's call data was reviewed as hex alone, calls to the Safe itself (owner, module, guard and threshold changes) included; a call to the Safe that carries data is now refused, and a call to another contract is still shown as hex. (`core/src/send/safe.rs` `review`) | Fixed in part; open: "Decode what a Safe transaction calls" |
| EVM-TD5 | `eth_feeHistory` is asked for four blocks and two percentiles and one sample is used, the newest block's 25th percentile, with no upper bound; the suggestion is now refused above a per-network ceiling, the tip is now the median of the four blocks, and the base fee has a per-network ceiling (`core/src/api/evm_json_rpc.rs` `parse_fee_history`). | Fixed |
| EVM-TD6 | An explorer history row's fee is gas price times gas used, without the rollup's L1 fee, and internal transactions are not listed. (`core/src/api/blockscout.rs`) | Not a defect: CHAIN-SUPPORT.md states the history fee rule |
| EVM-TD7 | EVM accounts derive at `m/44'/60'/{account}'/0/0` alone, so an account numbered at the last index, as MetaMask numbers them, or under a network's own coin type does not appear and reads as missing funds. (`core/data/chains.toml`) | Open: "Find a second EVM account" |
| EVM-TD8 | A Safe execution is not stored as a pending send of the executing wallet, so it takes no part in local nonce tracking or status polling. (`core/src/service/multisig/safe.rs` `execute_safe`) | Open: "Review and bound the fee of a Safe execution" |
| EVM-TD9 | The approvals list covers ERC-20 `approve` alone: Permit2 allowances and `setApprovalForAll` grants are absent from it. (`core/src/service/wallet_approvals.rs`) | Open: "Do not call an approvals list complete when a read failed" |
| EVM-TD10 | What decides a send (an ENS name's address, a token's places, balances, the nonce, a Safe's state) is the first endpoint's answer, with no cross-check between endpoints. (`core/src/api/http.rs` `race`) | Open: "Read what decides a send from more than one endpoint" |
| EVM-7 | A fee bump raises the fees `eth_getTransactionByHash` reports for the replaced transaction and signs them as custom fees, which no ceiling holds (`core/src/service/owned_send.rs`). | Open: "Bound the fees a ceiling still misses" |

**Not covered.**

- How spectra-apple and spectra-android render reviews, warnings and fees.
- No test was run, and the CLI acceptance suites were not read.
- The token catalog beyond the 36 of 573 EVM rows fetched from their issuers,
  `core/data/testnet-tokens.toml`, and 50 of the 59 chain ids.
- The RPC and explorer endpoint lists: which hosts core trusts was not looked
  at, and every read is the first endpoint's answer.
- The zkSync Safe proxy code hashes, peaq's precompile address, each network's
  tip floor and operator-fee activation time, and whether XDC, Kaia, Chiliz,
  Sei and the like accept type-2 transactions as assumed.
- Scroll's Galileo fee formula in detail, and gas estimation on Arbitrum,
  zkSync and Linea against live nodes.
- The parts of shared files that serve other networks
  (`core/src/send/scanned_payment.rs`, `core/src/send/message/mod.rs`,
  `core/src/validation/address.rs`).

## Solana, Sui, Aptos and NEAR, 2026-12-12

Checked: 2026-12-12, read-only: the code was read against the Associated
Token Account program's and the stake program's sources (solana-program),
Sui's gas documentation and the Sui TypeScript SDK's address rule,
aptos-core's `coin`, `primary_fungible_store` and `delegation_pool` modules,
and the vectors in `tests/vectors/` from @solana/web3.js, @solana/spl-token,
@mysten/sui, @aptos-labs/ts-sdk, @near-js/transactions and near-seed-phrase.
No test was run and no network was asked.

**Scope.** Transfers, tokens, multisig and staking on the four networks:
their modules in `core/src/derivation/`, `core/src/send/`,
`core/src/service/send_stage/`, `core/src/service/multisig/` and
`core/src/api/`, with `core/src/validation/address.rs`,
`core/src/registry/send.rs` and `core/src/service/staking_protocols.rs`.

**Found correct.**

- Solana keys derive at `m/44'/501'/{account}'/0'` and
  `m/44'/501'/{account}'` by hardened SLIP-10, and the address is the public
  key in base58 (`core/src/derivation/solana.rs`): against vectors from
  ed25519-hd-key and @solana/web3.js.
- Legacy message compilation, the System transfer, associated token account
  derivation, `CreateIdempotent` and `TransferChecked`
  (`core/src/send/solana.rs`, `core/src/send/solana_token.rs`): against
  @solana/web3.js and @solana/spl-token vectors.
- Token-2022 `TransferCheckedWithFee` and a transfer hook's extra accounts,
  in order (`core/src/send/solana_token.rs`): against @solana/spl-token's
  `addExtraAccountMetasForExecute`.
- The Token-2022 refusals (non-transferable, interest-bearing, scaled
  amount, unknown extension, paused mint, frozen account, required memo,
  confidential-only, a hook that asks for a signer) are enforced in
  `validate_transfer_mint` and `plan`, and the plan is made again and its
  message compared before signing
  (`core/src/service/send_stage/solana.rs`): read, not checked against a
  source. The transfer-fee formula and its epoch likewise.
- Closing a token account is refused while it holds tokens, has another
  owner or close authority, is frozen or holds withheld fees
  (`core/src/service/wallet_token_accounts.rs`): read, not checked against
  a source.
- Stake instructions' account lists without sysvars are accepted by the
  stake program's `main` branch (solana-program/stake). The data layouts,
  the 200-byte account, the minimum delegation, rent in the review and the
  simulation before build and before signing
  (`core/src/service/staking_protocols.rs`): read, not checked against a
  source.
- Sui keys derive at `m/44'/784'/{account}'/0'/0'` and the address is
  BLAKE2b-256 of the flag byte and public key
  (`core/src/derivation/sui.rs`): against SDK vectors.
- Sui `TransactionData` V1 for a native transfer, the intent digest, the
  signature's `flag ‖ signature ‖ public key` layout, the transaction digest
  and a coin merge (`core/src/send/sui.rs`): against @mysten/sui vectors.
- A Sui token transfer's programmable transaction pays gas from separate
  SUI coins, and its objects are prepared again and compared before signing
  (`core/src/service/send_stage/sui.rs`, `validate_owned_sui_coin` in
  `core/src/api/sui_graphql.rs`): read, not checked against a source.
- Sui MultiSig address, `MultiSigPublicKey` encoding, the combined
  signature and its bitmap, and member verification for Ed25519, secp256k1
  and secp256r1 (`core/src/derivation/sui_multisig.rs`,
  `core/src/send/sui_multisig.rs`): against @mysten/sui, which builds and
  verifies them.
- A Sui multisig session's imported transaction must encode back byte for
  byte, its sender must be the policy's address, its gas objects are read
  again before signing and executing, and the executed digest is compared
  (`core/src/service/multisig/sui.rs`): read, not checked against a source.
- Sui staking calls `0x3::sui_system::request_add_stake` and
  `request_withdraw_stake` on shared object `0x5`: against SDK vectors. The
  1 SUI minimum, the simulation and the `StakedSui` ownership check: read,
  not checked against a source.
- Aptos keys derive at `m/44'/637'/{account}'/0'/0'` and the address is
  SHA3-256 of the public key and a zero byte
  (`core/src/derivation/aptos.rs`); `RawTransaction` and `EntryFunction`
  encoding, the signing prefix, the Ed25519 authenticator and the
  transaction hash (`core/src/send/aptos.rs`): against @aptos-labs/ts-sdk
  vectors.
- `0x1::coin::transfer<T>` deposits through the paired fungible asset and
  creates the recipient's primary store, and
  `0x1::primary_fungible_store::transfer` takes the arguments core sends:
  against aptos-core's `coin.move` and `primary_fungible_store.move` on
  `main`. The framework mainnet runs was not confirmed.
- Aptos chain id, sequence, expiration, gas and balance are read again
  before signing, and the balance must cover the amount and the maximum gas
  (`core/src/service/send_stage/aptos.rs`): read, not checked against a
  source.
- Aptos MultiKey encoding, its authentication key, the MultiKey
  authenticator and bitmap, and secp256k1 over SHA3-256 with low S
  (`core/src/derivation/aptos_multikey.rs`,
  `core/src/send/aptos_multikey.rs`): against @aptos-labs/ts-sdk vectors.
- Aptos delegation calls `add_stake`, `unlock` and `withdraw`, the 10 APT
  minimum, the `get_add_stake_fee` view and the events read
  (`core/src/service/staking_protocols.rs`, `core/src/api/aptos_rest.rs`):
  against aptos-core's `delegation_pool.move`.
- NEAR keys derive at `m/44'/397'/{account}'` and an implicit account is
  the public key in hex (`core/src/derivation/near.rs`); Borsh
  `Transaction` and `SignedTransaction` for a transfer, a function call and
  a key deletion, `ft_transfer` with one yoctoNEAR and `storage_deposit`
  batched before it (`core/src/send/near.rs`): against @near-js/transactions
  and near-seed-phrase vectors.
- NEAR's nonce, the block hash's validity checked again at signing, the
  storage reserve, checked `u128` amounts, and the refusals on a storage
  refund and on deleting a key (`core/src/service/send_stage/near.rs`,
  `core/src/service/wallet_near_storage.rs`,
  `core/src/service/wallet_near_keys.rs`): read, not checked against a
  source.
- On all four, an amount that overflows is refused, a token's decimals are
  read from the network at build, and the signing key is checked against
  the sender before every signature
  (`core/src/service/send_stage/protocols.rs`): read, not checked against a
  source.

**Findings.**

| Id | Finding | State |
|---|---|---|
| ACCT-1 | A Solana token send derived the associated account from any 32-byte recipient, so tokens sent to a token account, a mint or a program's address went to an account nobody can sign for (`plan` in `core/src/send/solana_token.rs`); a native SOL send read no recipient either, and both now do (`recipient_is_a_wallet` in `core/src/send/solana.rs`). | Fixed |
| ACCT-2 | Every Sui send on the owned-send path carried a gas budget of 1,000 MIST, below the network's minimum, so the review showed a fee of 0.000001 SUI and the network refused the signed transaction (`static_fee_units` in `core/src/registry/send.rs`, `core/src/service/send_stage/sui.rs`). | Fixed |
| ACCT-3 | A Sui or Aptos recipient shorter than 64 hex digits was accepted and padded with zeros, so an address with a digit lost paid an account nobody holds (`validate_sui_address` and `validate_aptos_address` in `core/src/validation/address.rs`). | Fixed |
| ACCT-4 | An imported Aptos MultiKey session's chain id was not checked, so a member could be led to sign a transfer for another Aptos network than the wallet's (`read` in `core/src/service/multisig/aptos.rs`). | Fixed |
| ACCT-5 | A Solana token send to a recipient with no token account charges the sender that account's rent, about 0.002 SOL, while the review shows 0.000005 SOL, and a sender short of it fails at broadcast; the review and the quote now state the rent, read from the network for the account's size, and a sender short of it is refused before signing (`terms` in `core/src/send/solana_token.rs`, `core/src/registry/send.rs`). | Fixed |
| ACCT-6 | The Solana token balance sums every token account of a mint while a send spends the associated one alone, so tokens in another or a frozen account look spendable and the send is refused (`sum_token_accounts` in `core/src/api/solana_json_rpc.rs`). | Open: "Show a Solana token balance that can be sent" |
| ACCT-7 | A native SOL send ran no rent check, so a transfer that opens an account below its rent failed only after it was signed; it is now refused at build (`native_recipient_can_be_paid` in `core/src/send/solana.rs`). One the sender's balance cannot pay is still rejected by the node at broadcast, where nothing is spent. | Fixed |
| ACCT-8 | An Aptos partial unlock or withdrawal is refused unless the simulated event's amount equals the reviewed one, which share rounding usually prevents, and the message names no amount that works (`core/src/api/aptos_rest.rs`). | Open: "Say which Aptos amount can be unlocked" |
| ACCT-9 | A NEAR access-key deletion's build-time checks are not repeated before signing (`validate_near_state` in `core/src/service/send_stage/near.rs`). | Open: "Account networks" |
| ACCT-10 | The Solana stake and `CloseAccount` vectors build their instructions by hand under an SDK's name, so they prove message compilation and signing and not the instruction layouts (`tests/vectors/generate-account-staking-vectors.cjs`, `tests/vectors/generate-solana-close-accounts-vector.cjs`). | Open: "Vectors that pin a layout independently" |
| ACCT-TD1 | A Sui transfer's gas budget was written separately for the preview, a send's default and a multisig transfer, at two values; the staking budget and a coin merge's simulated budget, which price other transactions, remain their own (`core/src/registry/send.rs`, `core/src/service/send_stage/sui.rs`, `core/src/service/multisig/sui.rs`). | Fixed |
| ACCT-TD2 | `Chain::static_fee_units` serves as the fee estimate where the figure is a budget or depends on live state: Sui's budget, and Solana's fee without a new token account's rent; a Solana token payment now reads its rent and the sender's SOL; a SOL transfer now reads the sender's SOL too (`core/src/registry/send.rs`, `core/src/service/send_preview.rs`). | Fixed in part; open: "State the fee a Sui transfer is charged" |
| ACCT-11 | A Solana stake or token-account closure is checked for the payer's balance covering what it pays, not for what the fee or the transaction leaves the payer, which the network refuses between nothing and an empty account's rent-exempt minimum; both are now held to it when built and before signing (`core/src/service/staking_protocols.rs`, `core/src/service/wallet_token_accounts.rs`). | Fixed |
| ACCT-TD3, ACCT-TD4, ACCT-TD6 | Sui and Aptos addresses are parsed in three places with different leniency (`core/src/validation/address.rs`, `core/src/send/bcs.rs`, `core/src/catalog/tokens.rs`); `validate_near_state` ends in `_ => {}` (`core/src/service/send_stage/near.rs`); `decode` finds fields by an offset summed by hand (`core/src/send/aptos_multikey.rs`). | Open: "Account networks" |
| ACCT-TD5 | A NEAR transfer stores no signing payload and builds its bytes at signing, while a NEAR function call and key deletion store their message, so one network's payloads have two shapes (`PreparedPayload::Near` in `core/src/send/stages.rs`, `core/src/service/send_stage/mod.rs`). | Open: "Account networks" |
| ACCT-TD7 | Aptos delegation events are matched by the suffix of their type and not by the whole `0x1::delegation_pool::…` name (`core/src/api/aptos_rest.rs`). | Open: "Say which Aptos amount can be unlocked" |
| ACCT-TD8 | The recipient preflight has no branch for these four networks, so the read of what a Solana recipient is sits in the token builder and not in a step every send shares (`core/src/service/send_destination.rs`, `core/src/send/solana_token.rs`). | Open: "Account networks" |
| ACCT-TD9 | Two vector generators build instructions by hand under an SDK's name (`tests/vectors/generate-account-staking-vectors.cjs`, `tests/vectors/generate-solana-close-accounts-vector.cjs`). | Open: "Vectors that pin a layout independently" |
| ACCT-12 | An Aptos transfer was signed unsimulated for a fixed 10,000 gas units at a gas unit price with no ceiling, so one that aborts or runs out of gas was charged; a single-key transfer is now simulated, signed for half again its gas and refused above a price ceiling, and a MultiKey transfer and staking's gas unit price are not (`core/src/service/send_stage/aptos.rs`, `core/src/service/multisig/aptos.rs`, `core/src/service/staking_protocols.rs`). | Fixed in part; open: "Bound the fees a ceiling still misses" |
| ACCT-13 | The Solana positions read simulates a withdrawal from each stake account and fails whole when the payer cannot pay the fee or would be left below the rent-exempt minimum, so a wallet with little SOL cannot see its stakes; a token-account closure does not read again before signing whether each account can still be closed (`core/src/service/staking_protocols.rs`, `core/src/service/send_stage/solana.rs`). | Open: "Read Solana stakes for a payer short of SOL" |

**Not covered.**

- No test was run and no live or simulated request was made. The versions
  mainnet runs of the Solana stake program, the Aptos framework and Sui's
  protocol configuration were not confirmed.
- History and discovery decoding (`core/src/api/aptos_indexer.rs`,
  `core/src/api/nearblocks.rs`, `core/src/api/fastnear.rs`, and the history
  parts of `core/src/api/solana_json_rpc.rs` and
  `core/src/api/sui_graphql.rs`) was read for trust boundaries only.
- Sui address balances, which cannot be sent.
- Token-2022 confidential-transfer account states beyond the two flags
  core reads.
- Aptos dispatchable fungible-asset hooks beyond what a node's simulation
  of the transfer shows.
- What a Sui node does with a budget below the minimum.
- How the apps draw a review, and the CLI beyond its use of the same
  owned-send path.
- The multisig service tests and the derivation tests' assertions were not
  read line by line; their vector generators were.

## Tron, XRP Ledger and Stellar, 2026-12-12

Checked: 2026-12-12, read-only: the code was read against xrpl.org's pages
on transaction cost, reliable transaction submission, finality of results,
reserves and `AccountDelete`, Stellar's developer documentation (operations
and transactions, the list of operations, Horizon's timeout page) and the
text of SEP-53, and against the vectors in `tests/vectors/` from TronWeb
6.0.4, ripple-binary-codec 2.11.0, ripple-keypairs 3.1.0, xrpl 4.7.0,
@stellar/stellar-base 14.1.0 and stellar-sdk 16.1.0. No test was run and no
network was asked.

**Scope.** Tron, the XRP Ledger and Stellar: their modules in
`core/src/derivation/`, `core/src/send/`, `core/src/api/`,
`core/src/service/send_stage/` and `core/src/service/multisig/`, with
`core/src/service/wallet_closing.rs` and
`core/src/service/wallet_trust_lines.rs`. Also the fee a staged send's
review states (`core/src/service/send_stage/mod.rs`), a VeChainThor
recipient's normalization (`core/src/send/flow.rs`) and Algorand's fee
(`core/src/api/algod.rs`, `core/src/service/send_stage/algorand.rs`).

**Found correct.**

- Tron's `raw_data` protobuf, contract types 1, 2 and 31, TRC-20 call data,
  the id as SHA-256 of `raw_data` and the `r ‖ s ‖ v` signature
  (`core/src/send/tron.rs`): byte for byte against TronWeb 6.0.4 for TRX,
  TRC-20 and TRC-10 transfers.
- A Tron address is base58check over 21 bytes with prefix `0x41`, from the
  key's Keccak hash (`core/src/derivation/tron.rs`): against TronWeb's
  address for a published test phrase.
- The signing key must own the Tron transaction, and its id is computed
  locally and compared at broadcast (`core/src/send/tron.rs`,
  `core/src/api/tron_http.rs`): read, not checked against a source.
- A Tron multisig transaction must decode and encode back to the same
  bytes; signers are recovered, weighed and counted once against the
  threshold, the permission is read again before each signature and the
  broadcast, and a session lives at most 24 hours
  (`core/src/send/tron_multisig.rs`, `core/src/service/multisig/tron.rs`):
  read, not checked against a source; its vectors come from TronWeb.
- An ordinary Tron send is refused when its key meets no permission alone,
  the TRC-10 rules (canonical id, precision, funds, contract recipients)
  are enforced, and a TRC-20 send built here carries a `fee_limit` of 100
  TRX (`core/src/service/multisig/tron.rs`,
  `core/src/service/send_stage/tron.rs`): read, not checked against a
  source.
- XRP Ledger canonical field order and codes, flags of zero (no partial
  payment), the `STX\0` signing prefix and the DER secp256k1 signature
  (`core/src/send/xrp.rs`): byte for byte against ripple-binary-codec
  2.11.0 and ripple-keypairs 3.1.0, with destination tags 0 and 4294967295,
  an issued amount with `SendMax`, and `AccountDelete`.
- Issued amounts and currency codes, with "XRP" refused as an issued code
  (`core/src/registry/xrpl_amount.rs`): against a ripple-binary-codec
  fixture.
- `SendMax` as the amount times the transfer rate, rounded up only when a
  rate applies, and the freeze, authorization, deposit authorization,
  rippling, line limit and trust-line reserve checks
  (`core/src/send/xrp_issued.rs`): read, not checked against a source.
- Reserves are read from `server_state`, not written in
  (`core/src/api/xrpl_json_rpc.rs`): the values against xrpl.org's reserves
  page.
- XRP Ledger history counts balance changes in the metadata of validated
  `tesSUCCESS` payments alone, so a partial payment cannot overstate a
  receipt (`core/src/api/xrpl_json_rpc.rs`); a destination that requires a
  tag is refused without one at build and before signing, and X-addresses
  are refused (`core/src/service/send_stage/protocols.rs`,
  `core/src/derivation/xrp.rs`): read, not checked against a source.
- `AccountDelete`'s fee is the owner reserve read from the ledger, with
  the sequence rule, the object limit, the blockers and the destination's
  checks (`core/src/service/wallet_closing.rs`): against xrpl.org's
  `AccountDelete` reference.
- XRP Ledger multisig: the `SMT\0` prefix with the signer's account id,
  sorted `Signers`, an empty `SigningPubKey`, the quorum, a
  `LastLedgerSequence`, and a locally computed hash compared with the
  node's (`core/src/send/xrp_multisig.rs`,
  `core/src/service/multisig/xrp.rs`): vectors from xrpl 4.7.0; its fee is
  at least what xrpl.org's transaction cost page requires.
- Stellar XDR for a version 1 transaction, the signature payload over the
  network passphrase's hash, `PAYMENT`, `CHANGE_TRUST` and `ACCOUNT_MERGE`,
  4- and 12-character assets and text and id memos
  (`core/src/send/stellar.rs`): byte for byte against
  @stellar/stellar-base 14.1.0.
- StrKey's length, version byte and CRC-16 checksum, with muxed addresses
  refused (`core/src/derivation/stellar.rs`), and the SEP-5 path
  `m/44'/148'/x'`: read, not checked against a source.
- A SEP-29 destination that requires a memo is refused without one at
  build and before signing, memo text is held to 28 bytes, and a SEP-7
  `memo_type` other than text or id is refused
  (`core/src/send/payment_memo.rs`,
  `core/src/service/send_stage/protocols.rs`,
  `core/src/send/scanned_payment.rs`): read, not checked against a source.
- A payment and a trustline change need the medium threshold and a merge
  the high one, and the master key's weight is checked before an ordinary
  send (`core/src/service/multisig/stellar.rs`): against Stellar's list of
  operations. `AccountMerge`'s preconditions
  (`core/src/service/wallet_closing.rs`): against the same list's errors.
- Stellar asset payments and trustlines: authorization on both sides,
  liabilities, room under the limit, the reserve for a new trustline, and
  removal only when empty (`core/src/send/stellar_issued.rs`): read, not
  checked against a source.
- A Stellar multisig envelope decodes and encodes back to the same bytes,
  each signature is verified against its hint and key, no key counts
  twice, time bounds are set, signers and sequence are read again, the
  hash is compared at submission, and the destination's existence and
  reserve are checked (`core/src/send/stellar_multisig.rs`,
  `core/src/service/multisig/stellar.rs`): read, not checked against a
  source; its vectors come from @stellar/stellar-base.
- A SEP-53 message is signed as SHA-256 of the prefixed message with
  Ed25519 (`core/src/send/message/stellar.rs`): against SEP-53's text and
  stellar-sdk 16.1.0 vectors.
- The review digest covers the request, the prepared payload, the sender
  and the memo or tag (`core/src/send/stages.rs`), so what is signed is
  what was stored: read, not checked against a source.

**Findings.**

| Id | Finding | State |
|---|---|---|
| MISC-1 | A VeChainThor recipient was folded to lower case before validation on the owned-send path, so its EIP-55 checksum was never read and an address with one wrong character was paid (`normalize_address` in `core/src/send/flow.rs`). | Fixed |
| MISC-2 | Algorand's signed fee is whatever one node states as `min-fee` and `fee`, with no ceiling, and the review showed the earlier quote; the review now states the built fee; a payment's fee is now refused above 1 ALGO, and a reviewed fee the caller states above the network's is not held to it; a reviewed fee above 1 ALGO is now refused too (`params_from` in `core/src/api/algod.rs`, `prepare_algorand` in `core/src/service/send_stage/algorand.rs`). | Fixed |
| MISC-3 | An XRP Ledger `Fee`, which the ledger destroys exactly, was the node's open ledger fee read at build with no ceiling and no comparison with the reviewed fee; it is now refused above 2 XRP and stated in the review, and nothing refuses one above the quote (`fetch_fee` in `core/src/api/xrpl_json_rpc.rs`, `prepare_xrp` in `core/src/service/send_stage/xrp.rs`). | Fixed in part; open: "Refuse a built fee above the reviewed one outside EVM" |
| MISC-5 | Outside EVM and Substrate a built fee is not bounded by the reviewed one, and the review stated the quote's fee; Stellar's base fee was read with no ceiling, defaulted when absent and cut to 32 bits. Stellar's fee now has a ceiling and each review states the built fee (`core/src/service/send_stage/mod.rs`, `core/src/api/horizon.rs`, `core/src/send/stellar.rs`). | Fixed in part; open: "Refuse a built fee above the reviewed one outside EVM" |
| MISC-7 | An ordinary XRP Ledger or Stellar send never expired, its hash is the node's own, and a provisional XRP Ledger result is read as final, so a send reported failed can land later and be paid twice; both now expire (`core/src/send/xrp.rs`, `core/src/send/stellar.rs`, `core/src/service/send_stage/xrp.rs`, `core/src/service/send_stage/stellar.rs`); the provisional result is also the open item "Do not show a provisional submission as final". | Fixed in part; open: "Compute a transaction's id locally on every network" |
| MISC-8 | Native XLM to an account that does not exist, and XRP below the base reserve to a new account, are built and signed; the transaction is included, fails and pays its fee, and a new Stellar account cannot be funded at all; both are now refused before building and again before signing, from a signer-list account too (`prepare_stellar` in `core/src/service/send_stage/stellar.rs`, `prepare_xrp` in `core/src/service/send_stage/xrp.rs`). | Fixed |
| MISC-9 | The XRP Ledger's and Stellar's maximum and affordability check ignore the account's reserve, so the spendable figure is overstated and a maximum send is rejected by the ledger with its fee kept; the spendable balance and the maximum now leave the reserve out, and Stellar's what open offers sell (`core/src/service/send_preview.rs`, `core/src/api/xrpl_json_rpc.rs`, `core/src/api/horizon.rs`). | Fixed |
| MISC-10 | A Tron multisig session read from another signer may carry any `fee_limit` on a contract call while the review shows the multi-signature fee alone, so signers could approve a burn of thousands of TRX shown as about one; a `fee_limit` above an ordinary token transfer's 100 TRX is now refused and the review's fee counts all of it (`decode` in `core/src/send/tron_multisig.rs`, `core/src/service/multisig/tron.rs`). | Fixed |
| MISC-12 | TRX and TRC-20 sends run no funds or energy check and quote static fees, so the maximum to an unactivated address is rejected and a TRC-20 transfer short of energy fails on chain with its TRX burned; both are now priced from the sender's resources and the network's parameters at build, before signing and before broadcast, and refused when the TRX does not pay the amount and burn, the token call fails or its energy is worth more than the fee limit (`prepare_tron` in `core/src/service/send_stage/tron.rs`, `core/src/service/send_preview.rs`). | Fixed |
| MISC-17 | `fetch_trc20_balance_of` does not read `result.result`, so a reverted call's answer goes to the balance parser, which accepts one 32-byte word alone (`core/src/api/tron_http.rs`). | Open: "Account networks" |
| MISC-18 | A Tron multisig `TriggerSmartContract` session read from another signer may name any contract; its review shows the address as the asset and the raw amount, unchecked against the token list, so a contract that is no token reads as a token transfer (`core/src/send/tron_multisig.rs`, `core/src/service/multisig/tron.rs`). | Open: "Check a Tron multisig token transfer's contract" |
| MISC-TD1 | Two lists decide address normalization (`normalize_address` in `core/src/send/flow.rs`, `address_normalization` in `core/src/registry/address.rs`). | Open: "One address model" |
| MISC-TD2 | The check that a built fee has not passed the reviewed one is written per family, for EVM and Substrate alone (`core/src/service/send_stage/mod.rs`). | Open: "Refuse a built fee above the reviewed one outside EVM" |
| MISC-TD3 | The XRP Ledger and Stellar each have two models of a payment, the ordinary one and the multisig one (`core/src/send/xrp.rs`, `core/src/send/xrp_multisig.rs`, `core/src/send/stellar.rs`, `core/src/send/stellar_multisig.rs`). | Open: "Account networks" |
| MISC-TD4 | A Tron preview prices static figures and not the transaction the build signs; the preview now prices the transfer to the recipient entered, or the costlier recipient with none (`core/src/service/send_preview.rs`). | Fixed |
| MISC-TD6 | Horizon's adapter turned a malformed answer into a value: a fee of 100 stroops, now refused, and an empty transaction hash, which it still stores (`core/src/api/horizon.rs`). | Fixed in part; open: "Compute a transaction's id locally on every network" |
| MISC-TD10 | Reserve and destination state are read for wallet pages and multisig sessions and not for an ordinary XRP Ledger or Stellar send; an ordinary send now reads both before building and before signing (`core/src/service/send_stage/xrp.rs`, `core/src/service/send_stage/stellar.rs`). | Fixed |
| MISC-19 | A Stellar multisig session checks funds against the minimum balance without what the account's open offers sell, and the account page's spendable figure leaves it out too; the XRP Ledger's Sponsor amendment, not enabled, would change the reserve core counts; both now use the available balance, and an account root with sponsorship fields is refused (`core/src/service/multisig/stellar.rs`, `core/src/service/wallet_network_account.rs`). | Fixed in part; open: "Show what open offers sell on the Account page" |
| MISC-20 | An XRP signer-list payment's fee is the open-ledger fee for each signer and one more, which can pass the single payment's ceiling; a session's whole fee is now refused above the single payment's ceiling when built, imported, signed and submitted (`core/src/service/multisig/xrp.rs`). | Fixed |
| MISC-21 | A Stellar multisig session's funds are checked when it is built and not at a signature or the submission, and the Account page shows no line for what open offers sell; funds, the fee and the destination are now read again when a session is imported, before each signature and before the submission (`core/src/service/multisig/stellar.rs`, `core/src/service/wallet_network_account.rs`). | Fixed in part; open: "Show what open offers sell on the Account page" |
| MISC-22 | A Tron multisig session is held to the amount and the multi-sign fee when built, not to its bandwidth burn or a new recipient's activation fee, and nothing is read again at submission; an imported TRC-20 session gets no energy estimate, no check that its call succeeds and no TRX check; a session is now priced and held to the account's TRX when built, read in, before each signature and before broadcast; a TRC-20 transfer or session resting on free bandwidth, whose shared pool no node reports, now holds its bandwidth in reserve, and a quote states what a spent pool burns where a built review does not (`core/src/service/multisig/tron.rs`). | Fixed in part; open: "State on a Tron review what a spent bandwidth pool burns" |

**Not covered.**

- No test, build or binary was run: a statement that code matches a vector
  rests on reading the generator and the test's assertions.
- The apps' review screens, and the CLI acceptance suites.
- The multisig, issued-asset and account-closing vector generators for
  Tron, the XRP Ledger and Stellar were read for what they import, not
  case by case.
- `core/src/api/trongrid_v1.rs`, `core/src/api/tron_metadata_cache.rs` and
  `core/src/service/wallet_network_account.rs` were skimmed. Tron staking,
  resource delegation and TIP-191 message signing were not read.
- Tron's mainnet parameters (energy price, the largest fee limit,
  activation fees) and xrpl.js's default fee ceiling were not fetched.
- SEP-53's own test vector was not run against core.
- SLIP-10 and BIP-32 internals, and how a pending send's status is polled.

## Cardano, TON, Internet Computer and Starknet, 2026-12-12

Checked: 2026-12-12, read-only: the code was read against cardano-ledger's
Babbage UTXO rules, CIP-40, the Koios API specification, the ICP ledger's
protobuf definitions (dfinity/ic), Argent X's `ArgentSigner` source and
@ton/ton 16.3.0's wallet transfer source, and against the vectors in
`tests/vectors/` from cardano-serialization-lib 17, starknet.js 11.6.1,
@ton/ton, @ton/core, @ton/crypto, @dfinity/agent and
@emurgo/cardano-message-signing. One read-only request went to a public
Koios endpoint with a published CIP-19 sample address. No test was run.

**Scope.** Derivation, sends, multisig, staking, dApp signing and message
signing on the four networks: their modules in `core/src/derivation/`,
`core/src/send/`, `core/src/service/send_stage/`,
`core/src/service/multisig/` and `core/src/api/`, with
`core/src/service/dapp.rs`, `core/src/service/staking_cardano.rs` and
`core/src/service/staking_icp.rs`.

**Found correct.**

- Starknet's Ready key derivation, with a seed that starts with zeros and
  the key grind (`core/src/derivation/starknet.rs`): against Argent X's
  `ArgentSigner` source and vectors from starknet.js and @scure.
- The counterfactual account address (salt the public key, modulus
  2^251 − 256) and the checksum address
  (`core/src/derivation/starknet.rs`): against starknet.js vectors. That
  account class 0.4.0 is the one Ready deploys now: read, not checked
  against a source.
- `INVOKE` and `DEPLOY_ACCOUNT` version 3 hashes, resource bounds, call
  data, RFC 6979 signatures and both chain ids
  (`core/src/send/starknet.rs`): hashes and signatures against starknet.js
  11.6.1.
- A Starknet signature is refused for a key whose account is not the
  sender, for another class and for another network, submission needs the
  node's hash to equal the local one, and the balance must cover the
  amount and the largest fee (`core/src/send/starknet.rs`,
  `core/src/service/send_stage/starknet.rs`): read, not checked against a
  source.
- TON mnemonic validation and seed, with password-protected phrases
  (`core/src/derivation/ton.rs`): against @ton/crypto vectors.
- Wallet v4R2 and W5 data and state-init, wallet ids and the friendly
  address's flags and checksum (`core/src/derivation/ton.rs`,
  `core/src/derivation/ton_cell.rs`): against @ton/ton vectors.
- TON external and internal message layout, the v4 and W5 signing bodies
  and send mode 3 alone (`core/src/send/ton.rs`): cell hashes against
  @ton/ton.
- The TEP-74 transfer body (`core/src/send/ton.rs`): against @ton/core
  vectors. The 123-byte comment limit
  (`core/src/send/payment_memo.rs`): read, not checked against a source.
- TON multisig v2 order and approval bodies, the order's address, the
  code-hash check and approval bit order
  (`core/src/send/ton_multisig.rs`, `core/src/service/multisig/ton.rs`):
  the vectors use @ton/core over layouts written by hand; the layouts
  themselves read, not checked against a source.
- An ICP principal from a secp256k1 key and the account id with its CRC-32,
  with a principal's text refused as a recipient
  (`core/src/derivation/icp.rs`): the principal against @dfinity vectors,
  the account id read, not checked against a source.
- ICP request ids, the `ic-request` domain and envelope signatures for
  governance calls (`core/src/send/icp_stages.rs`,
  `core/src/send/icp_staking.rs`): against @dfinity/agent vectors.
- The ledger's `send_pb` argument fields (`core/src/send/icp_stages.rs`):
  against the ledger's protobuf definitions in dfinity/ic.
- An ICP signature is refused for a key that is not the sender and for an
  argument changed since review; a request's status is read from a
  certificate verified against the pinned root key, and a repair never
  signs a second funding transfer (`core/src/send/icp_stages.rs`,
  `core/src/api/icp_replica.rs`, `core/src/service/staking_icp.rs`): read,
  not checked against a source.
- Cardano's Icarus root, BIP32-Ed25519 child derivation and extended
  signing, CIP-1852 base, enterprise and reward addresses and CIP-1854
  cosigner keys (`core/src/derivation/cardano.rs`,
  `core/src/derivation/ed25519_extended.rs`): against
  cardano-serialization-lib vectors. Owned addresses are derived again
  within a gap of 20, not taken from Koios
  (`core/src/service/cardano_account.rs`).
- Cardano body and witness CBOR, canonical multi-asset order, the minimum
  ADA of an output, the linear fee on the signed size, conservation of
  value and of each asset, and the CIP-20 message
  (`core/src/send/cardano.rs`): bytes against cardano-serialization-lib
  17. Conway certificates and withdrawals likewise.
- Before signing, a Cardano send's lifetime is checked against the tip,
  its inputs are checked unchanged and its limits rechecked
  (`core/src/service/send_stage/cardano.rs`): read, not checked against a
  source.
- A Cardano recipient is bech32 alone, of the wallet's network and its
  type's length, with Byron and reward addresses refused
  (`core/src/validation/address.rs`): read, not checked against a source.
- Native script CBOR, its hash, the script address, witness verification,
  and an imported multisig transaction encoding back byte for byte with
  value conserved (`core/src/derivation/cardano_script.rs`,
  `core/src/send/cardano_multisig.rs`): against cardano-serialization-lib
  vectors.
- A CIP-30 transaction is hashed from the page's own bytes, its fields are
  held to an allow-list, duplicate keys, unknown certificates, votes,
  proposals and another network are refused, and the approval is bound to
  wallet, origin, request and review and reviewed again before signing
  (`core/src/send/cardano_dapp.rs`, `core/src/service/dapp.rs`): read, not
  checked against a source; witnesses against cardano-serialization-lib.
- CIP-8 `signData`'s structure and key binding
  (`core/src/send/message/cardano.rs`): against
  @emurgo/cardano-message-signing vectors. Koios's network is checked and
  a row for an address not asked for is refused
  (`core/src/api/koios.rs`): read, not checked against a source.

**Findings.**

| Id | Finding | State |
|---|---|---|
| CTIS-1 | A CIP-30 review counted a collateral input's ADA alone, so a page could name a wallet output that holds tokens as collateral, return them to its own address and take them by submitting the transaction as failed; this is refused now for every collateral input the wallet signs for (`plan` in `core/src/send/cardano_dapp.rs`). | Fixed |
| CTIS-2 | A CIP-30 review's ADA change left out reward withdrawals and deposit refunds, so a page could pay the wallet's whole reward balance to another party while the change shown was zero or positive; both are now debited, and a deregistration that does not state its refund is refused (`plan` in `core/src/send/cardano_dapp.rs`, `core/src/service/dapp.rs`). | Fixed |
| CTIS-3 | Cardano's fee and minimum-ADA parameters are Koios's answer with no bounds, and change that cannot stand joins the fee at the first input set that balances, so a wrong answer turns change into fee and an honest one can cost up to about one minimum output (`fetch_protocol_params` in `core/src/api/koios.rs`, `select` and `balance` in `core/src/send/cardano.rs`); the change rule is also the open item "Keep Cardano change out of the fee"; the three parameters are now refused above the constitution's ceilings, and change takes further inputs before it joins the fee. | Fixed |
| CTIS-4 | A TON wallet's first message was signed with an expiry of `0xFFFFFFFF`, so a deployment the network had not taken stayed valid for whoever held it, and the vectors forced the same value where the SDK does not (`build_transfer_with_body` in `core/src/send/ton.rs`, `core/src/service/send_stage/ton.rs`). | Fixed |
| CTIS-5 | A jetton send takes the sender's jetton wallet from the TON Center v3 indexer alone, without the master's `get_wallet_address`, so a wrong row sends the transfer and its 0.1 TON to another contract or moves another token (`fetch_transfer_wallet` in `core/src/api/toncenter_v3.rs`, `core/src/service/send_stage/ton.rs`). | Open: "Check a TON jetton wallet against its master" |
| CTIS-6 | Koios's `/address_utxos` and `/account_addresses` are read as one page, so past 1,000 rows token balances and the spendable set are cut short without notice (`fetch_utxos` and `fetch_account_addresses` in `core/src/api/koios.rs`). | Open: "Read every page of a wallet's outputs" |
| CTIS-7 | A Cardano native script's time bounds are merged across `any` and `atLeast` branches, so a spend the script allowed was refused and an account was called locked for good when it was not; bounds are now read per branch (`validity` in `core/src/derivation/cardano_script.rs`, `core/src/service/multisig/cardano.rs`). | Fixed |
| CTIS-8 | A CIP-30 signature covers any input the wallet's payment key controls while the review debits only inputs at the addresses the wallet lists, so an input at an enterprise address or under another stake key was spent with no debit shown; what is signed for and what is debited are now one set, and an input a script locks to the wallet's key is still not debited (`signer_for` and `holds` in `core/src/send/cardano_dapp.rs`). | Fixed in part; open: "Debit a script-locked input a CIP-30 signature unlocks" |
| CTIS-9a | The ICP ledger transfer's signed envelope is pinned by core's own output, with no vector from an independent implementation (`signed_envelope_bytes_are_pinned` in `core/src/send/icp_stages.rs`). | Open: "Vectors that pin a layout independently" |
| CTIS-9b | The ICP staking generator writes the governance Candid types and the account id formula by hand, and the Starknet generator re-implements Ready's seed step, so a wrong layout would agree with itself (`tests/vectors/generate-icp-staking-vectors.cjs`, `tests/vectors/generate-starknet-vectors.cjs`). | Open: "Vectors that pin a layout independently" |
| CTIS-9c | A Cardano multisig import co-signed a transaction that pays native assets, where the documentation says a session spends ADA alone; a transaction that moves one is now refused when read, reviewed, witnessed and submitted, and a session built here spends outputs of ADA alone (`decode` in `core/src/send/cardano_multisig.rs`, `import_cardano` in `core/src/service/multisig/cardano.rs`). | Fixed |
| CTIS-10 | A Cardano multisig import shows an output's address by its header's network bits alone, without reading its type or the wallet's network; reported from reading and not reproduced: a Byron output is co-signed and shown as a test-network address (`core/src/send/cardano_multisig.rs`). | Open: "Read a Cardano multisig recipient's address type and network" |
| CTIS-11 | A Cardano multisig session draws only on outputs of ADA alone, so an amount the account's balance covers is refused as insufficient funds when the rest sits in an output with a native asset (`core/src/service/multisig/cardano.rs`). | Open: "Say why ADA beside a native asset is not spendable from a Cardano multisig account" |
| CTIS-12 | A Cardano script's threshold counts a key once per branch that names it and the account's ignores time bounds, so the threshold shown can be too high, and a session's signed count includes a key whose branch its validity leaves out (`core/src/derivation/cardano_script.rs`, `core/src/service/multisig/cardano.rs`). | Open: "Count a Cardano script's key once across branches" |
| CTIS-TD1, CTIS-TD4, CTIS-TD6 | `derive_ton_seed` validates the normalized phrase and derives from the raw one (`core/src/derivation/ton.rs`); TON's relaxed internal message is built twice (`core/src/send/ton.rs`, `core/src/send/ton_multisig.rs`); ICP's ingress expiry is computed twice (`core/src/send/icp_staking.rs`, `core/src/send/icp_stages.rs`). | Open: "Account networks" |
| CTIS-TD2, CTIS-TD3, CTIS-TD5, CTIS-TD7, CTIS-TD8, CTIS-TD9 | Cardano's 7,200-slot lifetime is three constants; `/epoch_params` is fetched twice; there are three CBOR writers; address-shape rules sit in four places; `total_collateral` is parsed and unused; Koios's number-or-string fields are parsed per call site (`core/src/api/koios.rs`, `core/src/send/cardano.rs`, `core/src/send/cardano_dapp.rs`, `core/src/derivation/cardano_script.rs`, `core/src/send/message/cardano.rs`). | Open: "Cardano" |
| CTIS-TD10 | `satisfied` decodes each key hash from hex on every evaluation of a native script (`core/src/derivation/cardano_script.rs`). | Open: "Cardano" |

**Not covered.**

- Koios history, NFT classification and metadata parsing, the DRep and
  pool lists and the CIP-113 registry reads (`core/src/api/koios.rs`,
  `core/src/service/cip113_terms.rs`) beyond a read-through. The CIP-113
  smart-wallet address shape and registry datum order were not checked
  against the draft.
- TON history, execution-trace confirmation and jetton history
  (`core/src/api/toncenter_v2.rs`, `core/src/api/toncenter_v3.rs`), and the
  refusal of `bin` and `init` in a `ton://transfer` code.
- ICP Rosetta history and search parsing beyond a read-through;
  `core/src/staking/icp.rs` was not read.
- The most that can be sent, on all four networks.
- Spending a Cardano output that carries a reference script: the Conway
  fee for it is not modelled, and the expected result, a node's rejection,
  was not checked.
- Starknet's fee estimate against a live node, and whether account class
  0.4.0 is still Ready's default.
- No test was run: statements about tests come from reading them and
  their generators.

## Substrate and Cosmos SDK networks, 2026-12-12

Checked: 2026-12-12, read-only: the code against substrate-bip39, sp-core
and the Assets, multisig and nomination-pool pallets in polkadot-sdk,
polkadot.js (`@polkadot/util-crypto`, `@polkadot/types` 17), cosmos-sdk
v0.50.13 `x/auth`, Skip's feemarket module, cosmos/chain-registry and
Babylon's `tx.proto`, with read-only requests to the five Substrate
networks' public RPC nodes and to Cosmos REST nodes.

**Scope.** Substrate derivation, SS58, transfers, Assets, nomination pools
and pallet-multisig (`core/src/derivation/primitives.rs`,
`derivation/substrate_path.rs`, `core/src/send/polkadot.rs`,
`core/src/api/substrate_json_rpc/`, `core/src/service/send_stage/substrate.rs`,
`service/staking_substrate.rs`, `service/multisig/substrate.rs`); Cosmos SDK
addresses, transfers, fees and the Babylon registration message
(`core/src/send/cosmos.rs`, `core/src/api/cosmos_rest/`,
`core/src/service/send_stage/cosmos.rs`, `service/staking_babylon.rs`).

**Found correct.**

- The genesis hash, SS58 prefix and decimals of the five Substrate networks
  (`core/src/registry/substrate.rs`, `core/data/chains.toml`) equal what each
  network's public RPC states (`chain_getBlockHash(0)`, `system_properties`).
- The extrinsic v4 layout, the signing payload, the extension order, the zero
  tip and `ChargeAssetTxPayment` with no asset
  (`PreparedPolkadotTransaction::signing_payload` in
  `core/src/send/polkadot.rs`) are byte-equal to `@polkadot/types` 17 on
  Polkadot Asset Hub, Kusama Asset Hub, Astar and Bittensor
  (`core/src/send/tests/polkadot.rs`), and a polkadot.js signature verifies
  over core's payload. Westend: read, not checked against a source.
- A payload longer than 256 bytes is hashed with blake2b-256 and signed in
  the context `substrate`: read, not checked against a source.
- An unknown signed extension and a second fee extension are refused
  (`contract` in `core/src/api/substrate_json_rpc/metadata/mod.rs`). That
  Bittensor's four extensions are inert: read, not checked against a source.
- The nonce is `system_accountNextIndex`, and a fee above the reviewed one is
  refused before signing (`prepare_substrate` in
  `core/src/service/send_stage/substrate.rs`): read in the code.
- The keep-alive spendable balance, the recipient's existential deposit and
  `Balances.transfer_keep_alive`: read, not checked against a source.
- The hash a node returns on broadcast is compared with the blake2b-256
  computed locally, and finalized events decode as the event fixtures pin
  them (`core/src/api/substrate_json_rpc/mod.rs`).
- An Assets transfer's call and storage encoding
  (`core/src/api/substrate_json_rpc/assets.rs`, `asset_transfer_state`) match
  vectors `@polkadot/types` builds from the runtime's metadata; the minimum
  balance, blocked-recipient and remainder checks match pallet-assets'
  `can_increase` and `can_decrease`.
- A pallet-multisig account id, call hash and the `approve_as_multi` and
  `as_multi` encodings (`account_id` in
  `core/src/derivation/substrate_multisig.rs`) match vectors from
  polkadot.js's `createKeyMulti` and `@polkadot/types`.
- Nomination-pool calls (`encode_pool_call` in
  `core/src/send/polkadot_pools.rs`) match `@polkadot/types` vectors, and
  `join`, `bond_extra`, `unbond`, `withdraw_unbonded` and `claim_payout`
  match the pallet's signatures.
- The mini-secret from a phrase with an ASCII or empty passphrase
  (`derive_substrate_mini_secret` in `core/src/derivation/primitives.rs`)
  matches polkadot.js vectors and a direct run of `@polkadot/util-crypto`.
- Hard and soft junctions, numeric and text codes, names over 32 bytes and
  the refusal of `0x` and numbers past 64 bits (`chain_code` in
  `core/src/derivation/substrate_path.rs`) match 15 polkadot.js cases and
  sp-core's `DeriveJunction`.
- The SS58 checksum and one-byte prefixes match polkadot.js.
- The chain id, bech32 prefix, coin type, fee denomination and gas price
  floor of the 13 Cosmos SDK mainnets (`core/src/registry/cosmos.rs`) equal
  cosmos/chain-registry's `chain.json`. The three testnets: read, not
  checked against a source.
- Addresses on all 16 Cosmos SDK networks at accounts 0 and 1, ethsecp256k1
  on Injective and Dymension included, match CosmJS 0.39 and ethers vectors.
- `SIGN_MODE_DIRECT` bytes (`SignDoc`, `TxBody`, `AuthInfo`, `TxRaw`), the
  transaction hash, the public key type URLs, the Keccak-256 digest on
  ethsecp256k1 networks and the low-S signature (`PreparedCosmosTransfer::sign`
  in `core/src/send/cosmos.rs`) are byte-equal to CosmJS and ethers for seven
  transfers (`core/src/send/tests/cosmos.rs`).
- The chain id and denomination are the registry's at signing, the signing
  key must be the sender's, and the node's chain id is checked
  (`verify_network` in `core/src/api/cosmos_rest/mod.rs`): read in the code.
- Memo limits equal the live `auth/params` of Cosmos Hub, Terra, Kava,
  Celestia, Osmosis and Injective; the other networks' limits: read, not
  checked against a source.
- A transfer carries a `timeout_height` and is checked against it before
  signing and broadcast (`validate_cosmos_state`, `cosmos_signature_expired`
  in `core/src/service/send_stage/cosmos.rs`); a token send is refused
  (`prepare_cosmos`).
- Babylon's `MsgCreateBTCDelegation` field numbers and package match
  Babylon's `tx.proto`.

**Findings.**

| Id | Finding | State |
|---|---|---|
| SUBCOS-1 | A Cosmos SDK transfer's fee was simulated gas at a fee-market price, both a node's answers without a ceiling, a fee above the reviewed one was signed and the review kept the quote's figure, so a wrong node could have the spendable balance paid as fee; a gas price and a transfer's gas now have ceilings and the review states the built fee, a built fee above the quote is still not refused, and a Babylon registration's simulated gas is under "Bound the fees that have no ceiling" (`prepare_cosmos`, `price_transfer` in `core/src/service/send_stage/cosmos.rs`; `core/src/service/staking_babylon.rs`). | Fixed in part; open: "Refuse a built fee above the reviewed one outside EVM" |
| SUBCOS-2 | A Substrate passphrase was normalized to NFKD, which neither substrate-bip39 nor polkadot.js does, so a passphrase with an accented or compatibility character derived an account no other Substrate wallet derives (`derive_substrate_mini_secret` in `core/src/derivation/primitives.rs`). | Fixed |
| SUBCOS-3 | The two-byte SS58 prefix was encoded and decoded with another bit layout than sp-core's and a first byte of 128 or more was not refused, so an address of another network was read as this network's (`ss58_prefix_bytes`, `ss58_prefix_from_bytes` in `core/src/derivation/primitives.rs`). | Fixed |
| SUBCOS-4 | Every Substrate transaction is signed immortal, so one that never landed stays valid while its nonce is unused and can be replayed after a reaped account is funded again (`PreparedPolkadotTransaction::extensions` in `core/src/send/polkadot.rs`). | Open: "Give a Substrate transaction a mortal era" |
| SUBCOS-5 | A partial nomination-pool unbond that leaves less than `MinJoinBond` is signed, fails on chain and spends its fee; it is now refused by the pallet's own rule, the depositor's minimum included (`prepare_pool_call` in `core/src/service/staking_substrate.rs`). | Fixed |
| SUBCOS-6 | A pallet-multisig approval is priced, signed and submitted with a review fee of zero and no deposit shown, and the inner call's `MultisigExecuted` result is never read, so a transfer that failed was marked submitted; a review now states the fee and deposit, and a session is sent only once its executing approval's block reports success (`review`, `sign_substrate` in `core/src/service/multisig/substrate.rs`). | Fixed |
| SUBCOS-7 | A junction written `+5` was read as text, as polkadot.js reads it, where subkey reads the number 5 and derives another account; it is now refused (`chain_code` in `core/src/derivation/substrate_path.rs`). | Fixed |
| SUBCOS-8 | Call indices and layouts come from one node's metadata with `CheckMetadataHash` off, so a dishonest node could have had an asset transfer signed as another call of the same shape, such as an approval to the same party; every extrinsic now signs the RFC-0078 hash of the V15 metadata its call was built from, which the runtime checks against its own (`core/src/send/polkadot.rs`, `core/src/api/substrate_json_rpc/metadata/`). | Fixed |
| SUBCOS-9 | A Substrate multisig session whose executing approval is out waits for that immortal extrinsic's finalized block, so one a node dropped, or one another signatory's execution made moot, leaves the session waiting (`core/src/service/multisig/substrate.rs`). | Open: "Settle a Substrate multisig execution that never finalizes" |
| SUBCOS-10 | Bittensor's runtime carries a signed extension `CheckPqBinding` the registry did not list, so the runtime was refused and no Bittensor transfer built, reproduced with the live metadata; the registry lists it now (`core/src/registry/substrate.rs`, `core/src/api/substrate_json_rpc/metadata/mod.rs`). | Fixed |
| SUBCOS-11 | The runtime name and version hashed with the metadata are the node's `state_getRuntimeVersion` answer, not compared with the metadata's `System.Version`, and every balance read depends on the V15 metadata call (`core/src/api/substrate_json_rpc/mod.rs`). | Open: "Hold a Substrate runtime's version to its metadata" |
| SUBCOS-12 | A nomination-pool unbond past the member's `MaxUnbonding` eras is signed and fails on chain, and Unstake is offered to a depositor that can unbond nothing; both are now refused or not offered (`core/src/service/staking_substrate.rs`). | Fixed in part; open: "Refuse the pool calls that still fail" |
| SUBCOS-13 | A nomination-pool unbond that fails with `InsufficientBond` or on its reward payout is still signed, and entries slashed to nothing cannot be withdrawn to make room; each is now refused before signing, and such entries can be withdrawn (`core/src/service/staking_substrate.rs`). | Fixed |
| SUBCOS-TD1 | A fee that rises between review and build is refused on EVM and Substrate and taken as `fee.max(reviewed)` on Cosmos SDK networks (`prepare_cosmos` in `core/src/service/send_stage/cosmos.rs`). | Open: "Refuse a built fee above the reviewed one outside EVM" |
| SUBCOS-TD2 | The Cosmos SDK maximum is the spendable balance less a fee priced on one unit with no memo, so a maximum send with a memo fails as insufficient; the quote now simulates the whole spendable balance with the longest memo, so its maximum builds, and a send from it pays that fee; the quote now takes the memo entered (`preview_cosmos_send` in `core/src/service/send_stage/cosmos.rs`). | Fixed |
| SUBCOS-TD3 | Runtime metadata is fetched and decoded several times in one operation (`pinned_runtime` in `core/src/api/substrate_json_rpc/mod.rs`, `pool_call_metadata` in `substrate_json_rpc/pools.rs`, `multisig_snapshot` in `substrate_json_rpc/multisig.rs`, the asset reads). | Open: "Substrate" |
| SUBCOS-TD4, SUBCOS-TD8 | Three SCALE type walkers (`skip` in `core/src/api/substrate_json_rpc/metadata/mod.rs`, `value` in `metadata/pools.rs`, `Builder` in `core/src/send/polkadot_pools.rs`), and `action_amount` writes 10 decimals in (`core/src/service/staking_substrate.rs`). | Open: "Account networks" |
| SUBCOS-TD5 | `System.Account` is decoded at fixed offsets while other storage is decoded by the runtime's types (`decode_account_info` in `core/src/api/substrate_json_rpc/mod.rs`); a record of another length is refused. | Open: "Substrate" |
| SUBCOS-TD6 | `PolkadotRuntime`, `PreparedPolkadotTransaction` and `polkadot_context` carry Polkadot's name and serve every Substrate network (`core/src/send/polkadot.rs`, `core/src/api/substrate_json_rpc/mod.rs`). | Open: "Substrate" |
| SUBCOS-TD7 | The two-byte SS58 branch was unused for encoding and wrong (`core/src/derivation/primitives.rs`). | Fixed |
| SUBCOS-TD9 | A multisig approval did not go through the fee display and finality reading every other signing flow uses; its review now states its cost and its outcome is read from a finalized block (`sign_substrate` in `core/src/service/multisig/substrate.rs`). | Fixed |
| SUBCOS-TD10 | The comment "Fees are paid in the chain's native asset" stands above code that also encodes `ChargeAssetTxPayment` (`PreparedPolkadotTransaction::extensions` in `core/src/send/polkadot.rs`). | Not a defect: the asset id written is none, which pays in the native coin |
| SUBCOS-14 | A nomination-pool top-up or claim is signed while the pool's reward account cannot pay the member's pending rewards, and fails on chain; both are now refused and not offered. A member who unbonded everything is still offered a top-up, which fails with `FullyUnbonding`, and an unbond the pool's own staking ledger cannot take is not refused (`core/src/service/staking_substrate.rs`). | Fixed in part; open: "Refuse the pool calls that still fail" |

**Not covered.**

- Babylon's Bitcoin side: the staking, unbonding and slashing scripts,
  covenant signatures and the BIP-322 proof of possession, and the body of
  `tests/vectors/generate-babylon-staking-vectors.cjs`.
- Cosmos SDK and Substrate history parsing and display, pending-status
  polling (`core/src/service/pending_status.rs`), and how the apps and the
  CLI show a fee after a build.
- A live send on any network; Westend's live extension set; Allora's
  fee-market endpoint; the chain-registry rows of the three Cosmos SDK
  testnets.
- Bittensor's own extensions against the subtensor source, and whether
  Astar's or Bittensor's runtime differs today from the metadata fixtures.
- Every assertion of the Assets, pool and multisig tests: the generators
  were read and the fixtures seen in use.
- sr25519 signature generation (the schnorrkel crate) and its randomness.
- pallet-multisig's cancel flow and `MaxSignatories` edge cases; pool
  commission, slashing and unbonding-era arithmetic beyond the call
  encodings.
- A vesting or module account's number and sequence against a live account.

## Tezos, VeChainThor and Filecoin, 2026-12-12

Checked: 2026-12-12, read-only: the code against Taquito's operation schema
and the Octez documentation of protocol 026, thor's source
(`tx/tx_dynamic_fee.go`, `tx/transaction.go`, `runtime/resolved_tx.go`),
lotus's `cli/send.go` and the Filecoin address documentation, and against
the independent vectors in `tests/vectors/` (Taquito, `@vechain/sdk-core`,
Zondax filecoin-signing-tools, Glif's address codec, operations the networks
included). No chain endpoint was asked and no test was run.

**Scope.** Derivation, address rules, transaction encoding, signing, fees,
the checks before signing and rebroadcast for the three networks:
`core/src/derivation/tezos.rs`, `derivation/filecoin.rs`,
`core/src/send/tezos.rs`, `send/vechain.rs`, `send/filecoin.rs`,
`core/src/service/send_stage/tezos.rs`, `send_stage/vechain.rs`,
`send_stage/filecoin.rs`, `core/src/registry/tezos.rs` and the clients
`core/src/api/tezos_rpc.rs`, `api/thor_rest.rs`, `api/lotus_json_rpc.rs`,
with the recipient path in `core/src/send/flow.rs`.

**Found correct.**

- A Tezos reveal and transaction (`PreparedTezosTransfer::forge` in
  `core/src/send/tezos.rs`): the tags, the 21-byte source, the 22-byte
  destination, Zarith fields, the reveal's trailing no-proof byte and the
  32-byte branch match Taquito's operation schema and the Taquito
  LocalForger vectors, and five operations mainnet and Shadownet included
  hash to their own hashes (`core/src/send/tests/tezos.rs`). Checked for
  protocol 025; protocol 026 is checked in `audits/networks/notes.md`
  ("Tezos mainnet's protocol, 2026-12-12").
- Tezos signs Ed25519 over BLAKE2b-256 of the watermark `0x03` and the
  forged bytes, and the operation hash is the base58check of
  BLAKE2b-256 over forged bytes and signature: vectors.
- Tezos operations are forged locally, never by a node, and the signing
  key's address must be the source (`sign` in `core/src/send/tezos.rs`):
  read in the code.
- The base58 prefixes of tz1 to tz4, KT1, edpk, edsk, edsig, block and
  operation hashes (`core/src/derivation/tezos.rs`): read, not checked
  against a source. A 64-byte edsk's public half is checked.
- Tezos counters, the reveal only for an unrevealed key, and the refusal of
  an unrevealed sender's first transfer to anything but a tz address
  (`plan_transfer` in `core/src/service/send_stage/tezos.rs`): read in the
  code.
- The Tezos fee rule (100 mutez, 0.1 mutez a gas unit, 1 mutez a byte, a
  margin of 100; a burn of the storage limit at 250 mutez a byte, 257 bytes
  for a new account): read, not checked against a source.
- Before a Tezos signature the protocol and next protocol, the branch's
  age, the counter, the reveal state and the balance are read again
  (`validate_tezos_state`), and the exact batch is simulated with its real
  fees and key (`sign_staged_tezos`).
- The hash a Tezos node returns is compared with the local one, and a
  mismatch leaves the attempt uncertain (`core/src/service/send_stage/mod.rs`).
- A VeChainThor transaction's field order
  (`PreparedVechainTransfer::unsigned` in `core/src/send/vechain.rs`) matches
  thor's `tx/tx_dynamic_fee.go`; the signing hash and the id match thor's
  `tx/transaction.go`.
- VeChainThor unsigned bytes, signing hash, raw bytes, id and intrinsic gas
  match `@vechain/sdk-core` vectors and four transactions captured from
  mainnet and testnet (`core/src/send/tests/vechain.rs`); the chain tags and
  VTHO's contract are asserted against the SDK in the generator.
- VeChainThor clauses (VET as recipient and value, a token as
  `transfer(address,uint256)` on its contract), canonical RLP integers and
  the 65-byte low-S signature: vectors.
- A reverting VeChainThor simulation is refused, VTHO must cover the gas at
  the base fee and tip, which is thor's prepaid rule (`resolved_tx.go`), and
  expiry and funds are read again before signing (`require_vechain_funds`,
  `validate_vechain_state` in `core/src/service/send_stage/vechain.rs`).
- VeChainThor derives `m/44'/818'/0'/0/{account}` with a Keccak address
  (`core/data/chains.toml`), as the generator derives with the SDK's HDKey.
- A Filecoin message (`message_bytes`, `sign`, `signed_cid` in
  `core/src/send/filecoin.rs`): the DAG-CBOR array of ten, the BigInt
  encoding, the CID prefix, the signature over BLAKE2b-256 of the CID bytes
  and the signed message's CID match Zondax filecoin-signing-tools vectors
  and one mainnet and one Calibration message with the CIDs the chain gave.
- A Filecoin message's gas limit times its fee cap is held to 0.07 FIL
  (`MAX_FEE` in `core/src/service/send_stage/filecoin.rs`), which is also
  the `MaxFee` passed to `GasEstimateMessageGas`: read in the code.
- The Filecoin method (`transfer_method` in `core/src/send/filecoin.rs`):
  `InvokeEVM` with empty parameters for an `f410f` recipient or an `f0` or
  `f2` whose actor has a delegated address, method 0 otherwise, consistent
  with lotus's `cli/send.go`.
- Filecoin addresses (`decode_address` in `core/src/derivation/filecoin.rs`):
  the network prefix, protocols 0 to 4, base32 with trailing bits refused,
  the checksum, a canonical id, `f4` held to namespace 10 with a 20-byte
  subaddress and the BLS point check match Glif's vectors; the rules
  themselves: read, not checked against a source.
- A Filecoin nonce is `MpoolGetNonce`, read again before signing and first
  broadcast with the method and the balance (`validate_filecoin_state`);
  status is read by the signed CID before a rebroadcast.
- On all three networks the stored prepared payload is what is signed, a
  rebroadcast sends the same bytes, and amounts are parsed in exact integer
  arithmetic at 6, 18 and 18 decimals.

**Findings.**

| Id | Finding | State |
|---|---|---|
| TVF-F1 | A VeChainThor recipient on the owned send path was folded to lower case before its EIP-55 checksum was read, so an address with one letter corrupted was accepted and paid (`normalize_address` in `core/src/send/flow.rs`). | Fixed |
| TVF-F2 | The fee a Tezos, VeChainThor or Filecoin transaction is built with was not compared with the reviewed fee and the review kept the quote's figure, so a node could raise a VeChainThor tip to the whole VTHO balance unseen; the review now states the built fee, a built fee above the quote is still not refused, and VeChainThor's tip is under "Bound the fees that have no ceiling" (`prepare_vechain`, `prepare_tezos`, `prepare_filecoin` in `core/src/service/send_stage/`). | Fixed in part; open: "Refuse a built fee above the reviewed one outside EVM" |
| TVF-F3 | The registry knew protocol 025 alone while mainnet and Shadownet run 026, so every Tezos send and quote was refused (`core/src/registry/tezos.rs`; `current_protocol` in `core/src/service/send_stage/tezos.rs`). | Fixed |
| TVF-F4 | The quoted maximum is priced on another transfer than the one built (Tezos on an amount of 1, Filecoin on a transfer to the sender itself, VeChainThor's VTHO on an amount of 1), so a build at the maximum fails as insufficient, on Tezos for any maximum of 128 mutez or more; each now prices the transfer of the balance to the recipient entered, or the costliest recipient with none (`preview_tezos_send`, `preview_filecoin_send`, `preview_vechain_send`). | Fixed |
| TVF-F5 | A Filecoin `f0` recipient is accepted when an actor exists at the chain head, where a reorganization can reassign the id to another actor that the message then pays (`recipient_method` in `core/src/service/send_stage/filecoin.rs`). | Open: "Tighten Filecoin recipients" |
| TVF-F6 | Whether a Filecoin `f0` or `f2` recipient is an EVM actor is one node's `DelegatedAddress` field, so a node that omits it makes a send to a contract a bare method-0 credit (`actor_from` in `core/src/api/lotus_json_rpc.rs`). | Open: "Tighten Filecoin recipients" |
| TVF-F7 | A Filecoin message binds no network, so a raw key used on both Calibration and mainnet signs messages that can be replayed on the other at the same nonce (`core/src/send/filecoin.rs`). | Open: "Tighten Filecoin recipients" |
| TVF-TD1 | Two lists decide which address families carry a checksum that case holds (`normalize_address` in `core/src/send/flow.rs`, `address_normalization` in `core/src/registry/address.rs`), which is how TVF-F1 arose. | Open: "One address model" |
| TVF-TD2 | Tezos's constants sit behind one protocol hash in the registry, so each protocol change disables every Tezos send until a release (`core/src/registry/tezos.rs`). | Open: "Survive a Tezos protocol change" |
| TVF-TD3 | Each network's preview prices another message than the build does; the previews now price the transfer the build makes at the maximum (`preview_tezos_send`, `preview_filecoin_send`, `core/src/service/send_preview.rs`). | Fixed |
| TVF-TD4, TVF-TD5 | `is_actor_not_found` matches a substring of a node's error message (`core/src/api/lotus_json_rpc.rs`), and one token `Transfer` amount past 128 bits fails a whole history page (`abi_word` in `core/src/api/thor_rest.rs`). | Open: "Account networks" |

**Not covered.**

- No test or build was run; every conclusion is from reading.
- Protocol 026's encoding and constants beyond its changelog; whether
  emptying a Tezos account costs extra gas; the `revealed` field of the
  contracts RPC against its schema; the current mempool fee constants.
- The internals of `derive_slip10_ed25519_key`, `bip32::phrase_key` and
  `Ed25519Seed`, covered through the vectors alone.
- Pending-status polling for Tezos and VeChainThor; the CLI; the apps,
  beyond which core export the iOS app's send calls.
- The TzKT, Filfox and thor log JSON against their official schemas
  (`core/src/api/tzkt.rs`, `api/filfox.rs`, `api/thor_rest.rs` were read
  only).
- Whether Forest or another gateway returns `DelegatedAddress` (TVF-F6),
  and whether the import flow admits one raw key on both Filecoin networks
  (TVF-F7).
- Private-key import for Filecoin and Tezos beyond reading the key.

## Algorand and Hedera, 2026-12-12

Checked: 2026-12-12, read-only: the code against go-algorand's
`TransactionParams` handler and `checkMinBalance`, the Hiero mirror node's
REST source, Hedera's documentation of the transaction id and
`response_code.proto`, and against the independent vectors in
`tests/vectors/` (algosdk 3.9.0, the Algorand Foundation's xhd-wallet-api
2.0.0-canary.1, `@hashgraph/sdk` 2.81.0). No chain endpoint was asked and no
test was run.

**Scope.** Derivation, address rules, transaction encoding, signing, fees,
the checks before signing, submission, status and history for the two
networks: `core/src/derivation/algorand.rs`, `derivation/ed25519_extended.rs`,
`derivation/hedera.rs`, `core/src/send/algorand.rs`, `send/hedera.rs`,
`core/src/service/send_stage/algorand.rs`, `send_stage/hedera.rs`, the
clients `core/src/api/algod.rs`, `api/algorand_indexer.rs`,
`api/hedera_mirror.rs`, `api/hedera_hapi.rs`, `api/grpc.rs`, and the Hedera
key import in `core/src/service/wallet_import.rs`.

**Found correct.**

- An Algorand payment's canonical msgpack, its `TX` prefix, its id and the
  signed `{sig, txn}` map (`transaction_bytes`, `bytes_to_sign`, `txid`,
  `sign` in `core/src/send/algorand.rs`) are byte-equal to algosdk 3.9.0
  (`core/src/send/tests/algorand.rs`).
- The Algorand fee, the larger of the minimum and the per-byte fee over the
  signed size (`fee_for` in `core/src/send/algorand.rs`), matches algosdk
  vectors at a per-byte fee of 25 and of zero.
- Algorand's genesis id and hash (`core/src/registry/algorand.rs`) come from
  the registry, never from the node, and are checked again in `sign`; the
  base64 values decode to the registry's bytes. That they are mainnet's and
  TestNet's: read, not checked against a source.
- An Algorand payment's map holds `amt fee fv gen gh lv rcv snd type` alone:
  `close` and `rekey` are never set. The 1,000-round window: read, not
  checked against a source.
- A rekeyed Algorand sender is refused at build and again before signing
  and first broadcast (`require_own_signer`, `validate_algorand_state` in
  `core/src/service/send_stage/algorand.rs`).
- An Algorand sender must keep the node's `min-balance`, and a recipient
  left below its own is refused, at build and before signing
  (`require_funds`, `require_receiver_minimum`), as go-algorand's
  `checkMinBalance` requires.
- An Algorand address (`decode_address` in
  `core/src/derivation/algorand.rs`), base32 of the key and the last four
  bytes of its SHA-512/256, matches algosdk vectors; the 25-word mnemonic
  (`seed_from_mnemonic`) matches algosdk, four mnemonics it refuses included.
- ARC-52 derivation at `m/44'/283'/{account}'/0/0` with Peikert's scheme
  (`derive_child` in `core/src/derivation/ed25519_extended.rs`) matches
  xhd-wallet-api vectors, two of whose three seeds take the root rehash
  loop; the generator verifies the signature. That Pera derives this way:
  read, not checked against a source.
- An Algorand raw key is exactly 32 bytes
  (`core/src/derivation/private_key.rs`), so it cannot be confused with
  algosdk's 64-byte secret key.
- The Algorand review binds what is signed: the signing payload is
  `bytes_to_sign`, the digest covers the prepared payment, and `sign` refuses
  a key whose address is not the sender. A rebroadcast sends the same bytes
  after reading status.
- Hedera's protobuf bodies, the `Transaction` bytes and the SHA-384 hash
  (`body_bytes`, `sign` in `core/src/send/hedera.rs`) are byte-equal to
  `@hashgraph/sdk` 2.81.0 for Ed25519 and ECDSA keys
  (`core/src/send/tests/hedera.rs`); ECDSA signs Keccak-256 of the body as
  low-S `r‖s`.
- Hedera's HIP-15 checksum for both ledger ids (`checksum` in
  `core/src/derivation/hedera.rs`) matches the SDK's vectors.
- A Hedera recipient is a canonical `0.0.N` alone (`parse` in
  `core/src/derivation/hedera.rs`): an alias, an EVM address and a long-zero
  address are refused, so no account is created by a payment.
- Hedera derivation (SLIP-10 Ed25519 `m/44'/3030'/0'/0'/i'`, ECDSA
  `m/44'/3030'/0'/0/i`, EVM `m/44'/60'/0'/0/i`) and the DER prefixes match
  the SDK's `Mnemonic` vectors; a path not offered finds no account.
- Hedera's refusals run at build and again before signing and first
  broadcast (`check_recipient`, `single_key`, `validate_hedera_state` in
  `core/src/service/send_stage/hedera.rs`): a missing or deleted recipient,
  one that requires its own signature, a payment to the payer, a key-list or
  threshold payer, a balance below the amount and fee bound, and a memo over
  100 bytes or holding a zero byte.
- Every Hedera body field but the valid start comes from the prepared
  transfer the digest binds; the node account in each body is bound, so a
  wrong node account in the address book is refused by the node and
  redirects no fee.
- Of the bodies signed under one Hedera transaction id at most one takes
  effect, by Hedera's documentation of the transaction id.
- All 24 precheck codes mapped (`precheck` in
  `core/src/api/hedera_hapi.rs`) match `response_code.proto`, and a
  broadcast error is recorded as uncertain, never as a rejection
  (`core/src/service/send_stage/mod.rs`).
- A consensus node's TLS certificate is pinned to the SHA-384 of its PEM
  from the address book, with handshake signatures verified
  (`pinned_channel` in `core/src/api/grpc.rs`).
- Hedera history is net of the fee and the staking reward, and failed and
  duplicate rows are dropped (`history_entry` in
  `core/src/api/hedera_mirror.rs`); Algorand history reads the payment, the
  close amount, inner transactions and direction
  (`core/src/api/algorand_indexer.rs`). Field names: read, not checked
  against a source.

**Findings.**

| Id | Finding | State |
|---|---|---|
| ALH-F1 | An Algorand fee is the node's `min-fee` and `fee` with no ceiling, and a fee above the reviewed one was signed while the review kept the quote's figure, so one endpoint could have most of a balance paid as fee; the review now states the built fee, a built fee above the quote is still not refused, and the ceiling is under "Bound the fees that have no ceiling" (`params_from` in `core/src/api/algod.rs`, `prepare_algorand` in `core/src/service/send_stage/algorand.rs`). | Fixed in part; open: "Refuse a built fee above the reviewed one outside EVM" |
| ALH-F2 | An imported Hedera key's account id is one mirror node's answer, and the key it is compared with comes from the same answer, so a lying mirror can name its own account as the wallet's receive address (`resolve_key_account` in `core/src/service/wallet_import.rs`, `accounts_holding_key` in `core/src/api/hedera_mirror.rs`). | Open: "Confirm a Hedera account with more than one mirror" |
| ALH-F3 | Hedera's fee bound comes from the mirror's exchange rate with no ceiling and was raised above the reviewed bound while the review kept the quote's figure, which made the review and the maximum wrong; the review now states the built bound, and a bound above the quote is not refused; a rate that puts the bound above 1 HBAR is now refused (`fee_bound`, `prepare_hedera` in `core/src/service/send_stage/hedera.rs`, `tinybars_for_mills` in `core/src/api/hedera_mirror.rs`). | Fixed in part; open: "Refuse a built fee above the reviewed one outside EVM" |
| ALH-F4 | Hedera's valid start is the mirror's time and Algorand's first valid round the node's, neither checked against anything local, so a server stating a future time has a transaction signed that is refused now and can be submitted later, after the payment was sent again (`valid_start` in `core/src/service/send_stage/hedera.rs`, `prepare_algorand` in `send_stage/algorand.rs`). | Open: "Hold a validity window to the local clock" |
| ALH-F5 | Hedera status takes the first row a mirror lists for a transaction id, so a failed row ahead of a successful one would show a payment that moved as failed (`fetch_transaction_status` in `core/src/api/hedera_mirror.rs`). | Open: "Do not close a send's status on one endpoint's word" |
| ALH-F6 | After a transport error a Hedera submission moves to the next node's body, and each duplicate that reaches consensus is charged a full fee, which the module comment leaves out (`submit` in `core/src/api/hedera_hapi.rs`, the header of `core/src/send/hedera.rs`). | Open: "Comments the code does not keep" |
| ALH-F7 | An Algorand payment carries no note on a comment's word that no exchange asks for one, so a deposit to a custodian that needs a note cannot be made (`core/src/send/algorand.rs`). | Open: "Send an Algorand note" |
| ALH-TD1 | `pinned_channel` drops TLS and the certificate pin for a loopback host, a test affordance in the production path that an address-book entry naming a loopback address would reach (`core/src/api/grpc.rs`). | Open: "Refuse plain HTTP to a remote host" |
| ALH-TD2 | `transaction_bytes` reads each address with `key_of(...).unwrap_or_default()`, so a stored address that does not decode is encoded as the zero address in `txid`, `bytes_to_sign` and the signing payload; `sign` refuses it and the others do not (`core/src/send/algorand.rs`). | Open: "Account networks" |
| ALH-TD3 | An accepted Algorand or Hedera transfer that never commits stays pending, since expiry is read only on a rebroadcast (`core/src/service/pending_status.rs`). | Open: "Close a send that expired without landing" |
| ALH-TD4 | The Algorand recipient minimum is the node's `min-balance` alone, with no floor from `registry::ALGORAND_MIN_BALANCE` (`require_receiver_minimum` in `core/src/service/send_stage/algorand.rs`). | Not a defect: `docs/CHAIN-SUPPORT.md` states the minimum as the node's figure |
| ALH-TD5 | One Algorand history transaction without `genesis-hash` fails its whole page (`core/src/api/algorand_indexer.rs`), and `validate_algorand_address` does not trim as `decode_address` does (`core/src/validation/address.rs`). | Open: "Account networks" |

**Not covered.**

- The apps' review screens (the CLI's display was read), the CLI acceptance
  suites, and any test run.
- `StoredSend::validate` and resistance to a changed database,
  `resolve_send_identity`, `bip32::parse_path`, and the internals of
  `derive_slip10_ed25519_key` and `Ed25519Seed`, covered through the vectors
  alone.
- Whether Pera, Lute, HashPack and Blade use the paths stated: the SDK and
  the Foundation's reference alone were checked.
- Hedera's current fee schedule figure, and go-algorand's `MinBalance` and
  `SuggestedFee` internals.
- The status tracker's polling after expiry, and behaviour particular to
  the test networks.

## Dependency advisories, 2026-12-11

Checked: 2026-12-11, read-only: every crate name in `Cargo.lock` was looked
up on rustsec.org (the package page and each advisory's page), and each
advisory's patched and unaffected ranges were compared with the locked
version; yanked versions were read from the crates.io index for every
registry package. `cargo audit` was not run.

**Scope.** `Cargo.lock` as a whole: 815 packages under 724 names, 810 of
them from the registry. The workspace's five own packages are not in the
registry and were not looked up. Whether a crate is compiled is read from
cargo's resolved tree, not from the lock file.

**Found correct.**

- 634 of the 724 names have no RustSec page, among them the crates core's
  keys and transactions rest on: `secp256k1-sys`, `bip39`, `bip32`,
  `bitcoin`, `x25519-dalek`, `p256`, `ecdsa`, `schnorrkel`, `aes`,
  `chacha20poly1305`, `scrypt`, `pbkdf2`, `getrandom`, `zeroize`,
  `monero-wallet`, `monero-oxide`, the `zcash_*` crates, `orchard`,
  `sapling-crypto`, `starknet-crypto`, `reqwest`, `arti-client` and
  `uniffi`.
- Crates with advisories whose locked version is patched or unaffected
  include `secp256k1` 0.29.1 and 0.33.1, `ed25519-dalek` 2.2.0, `aes-gcm`
  0.10.3, `ring` 0.17.14, `hyper` 1.9.0, `tonic` 0.14.6, `prost` 0.14.4,
  `rusqlite` 0.37.0, `idna` 1.1.0, `time` 0.3.55, `bytes` 1.11.1, `keccak`
  0.1.6, `sha2` 0.10.9, `tor-circmgr` 0.41.0 and `rand` 0.5.6, 0.9.3 and
  0.10.4.
- `arrayref` 0.3.9 is the version before the malicious 0.3.10
  (RUSTSEC-2026-0260); no locked version is one RustSec marks malicious.
- Every registry package's locked version exists in the crates.io index;
  three are yanked, listed below.

**Findings.**

| Id | Finding | State |
|---|---|---|
| DEP-rustls | `rustls` 0.23.38: RUSTSEC-2026-0285, -0346, -0348, -0349 (TLS 1.3 handshake messages accepted across encryption levels, session secrets in `Debug` output, a 1 GiB allocation before authentication, a key-exchange downgrade). Compatible fix: 0.23.46. Compiled. | Open: "Dependencies with advisories" |
| DEP-rustls-webpki | `rustls-webpki` 0.103.11: RUSTSEC-2026-0098, -0099, -0104, -0382 (name constraints wrongly accepted, a panic in CRL parsing, distrusted intermediates accepted). Compatible fix: 0.103.16. Compiled. | Open: "Dependencies with advisories" |
| DEP-webpki-roots | `webpki-roots` 1.0.7: RUSTSEC-2026-0381 (bundled roots allow trust in distrusted intermediates). Compatible fix: 1.0.10. Compiled. | Open: "Dependencies with advisories" |
| DEP-serde_json | `serde_json` 1.0.149: RUSTSEC-2026-0649, -0650, -0659 (a `RawValue` from a map skips validation, a stack overflow parsing untrusted input, a non-UTF-8 error message). Compatible fix: 1.0.157. Compiled. | Open: "Dependencies with advisories" |
| DEP-h2 | `h2` 0.4.13: RUSTSEC-2026-0258 (unbounded empty DATA frames, denial of service). Compatible fix: 0.4.16. Compiled. | Open: "Dependencies with advisories" |
| DEP-tokio | `tokio` 1.51.1: RUSTSEC-2026-0386 (unsound `AsyncFd` constructors). Compatible fix: 1.51.6. Compiled. | Open: "Dependencies with advisories" |
| DEP-url | `url` 2.5.8: RUSTSEC-2026-0592 (stack overflow in `Url::origin` on nested `blob:` URLs). Compatible fix: 2.5.9. Compiled. | Open: "Dependencies with advisories" |
| DEP-libsqlite3-sys | `libsqlite3-sys` 0.35.0: RUSTSEC-2026-0459 (a C SQLite flaw reached by opening a database an attacker can write; bundled builds, which `core/Cargo.toml` selects). No compatible fix: 0.39.0 comes with `rusqlite` 0.41. Compiled. | Open: "Dependencies with advisories" |
| DEP-curve25519-dalek | `curve25519-dalek` 4.1.3: RUSTSEC-2026-0620 (wrong scalar multiplication in the AVX-512 backend, which 4.1.3 enables only on a nightly compiler for x86_64 processors with that extension). No compatible fix: patched in 5.1.0. Compiled. | Open: "Dependencies with advisories" |
| DEP-crypto-bigint | `crypto-bigint` 0.5.5: RUSTSEC-2026-0387 (timing variation in operations meant to be constant-time). No compatible fix: patched in 0.7.6, with 0.7.9 advised. Compiled. | Open: "Dependencies with advisories" |
| DEP-rsa | `rsa` 0.9.10: RUSTSEC-2023-0071 (Marvin attack, key recovery through timing). No compatible fix: patched in 0.10.0. Compiled, under Arti. | Open: "Dependencies with advisories" |
| DEP-rand | `rand` 0.8.5: RUSTSEC-2026-0097 (unsound when a custom logger draws from the thread generator, with the `log` feature). Compatible fix: 0.8.6. Compiled. | Open: "Dependencies with advisories" |
| DEP-anyhow | `anyhow` 1.0.102: RUSTSEC-2026-0190 (unsound `Error::downcast_mut`). Compatible fix: 1.0.103. Compiled. | Open: "Dependencies with advisories" |
| DEP-event-listener | `event-listener` 5.4.1: RUSTSEC-2026-0221 (a `!Send` tag can cross threads). Compatible fix: 5.4.2. Compiled. | Open: "Dependencies with advisories" |
| DEP-memmap2 | `memmap2` 0.9.10: RUSTSEC-2026-0186 (unchecked pointer offset in the range functions). Compatible fix: 0.9.11. Compiled. | Open: "Dependencies with advisories" |
| DEP-rustix | `rustix` 1.1.4: RUSTSEC-2026-0486 (the extended-attribute readers mark unwritten bytes initialized). Compatible fix: 1.1.6. Compiled. | Open: "Dependencies with advisories" |
| DEP-quinn-proto | `quinn-proto` 0.11.14: RUSTSEC-2026-0185, -0338, -0339, -0340, -0342, -0523, -0524 (remote memory exhaustion and panics in QUIC). Compatible fix: 0.11.19. In the lock file only, not compiled. | Open: "Dependencies with advisories" |
| DEP-quinn-udp | `quinn-udp` 0.5.14: RUSTSEC-2026-0538 (the receive loop can spin after a truncated datagram). Compatible fix: 0.5.16. In the lock file only, not compiled. | Open: "Dependencies with advisories" |
| DEP-chrono | `chrono` 0.4.44: RUSTSEC-2026-0543 (unmaintained). No patched version. In the lock file only, not compiled. | Open: "Dependencies with advisories" |
| DEP-bincode | `bincode` 2.0.1: RUSTSEC-2025-0141 (unmaintained). No patched version. In the lock file only, not compiled. | Open: "Dependencies with advisories" |
| DEP-paste | `paste` 1.0.15: RUSTSEC-2024-0436 (unmaintained). No patched version. Compiled. | Open: "Dependencies with advisories" |
| DEP-humantime | `humantime` 2.3.0: RUSTSEC-2026-0542 (unmaintained). No patched version. Compiled, under Arti. | Open: "Dependencies with advisories" |
| DEP-basic-toml | `basic-toml` 0.1.10: RUSTSEC-2026-0374 (unmaintained). No patched version. Not in core's resolved tree: the lock file reaches it through `askama_derive` alone, under the binding generator (`tools/uniffi-bindgen`). | Open: "Dependencies with advisories" |
| DEP-spin | `spin` 0.9.8: yanked on crates.io; no advisory applies to it. No replacement was looked up. Compiled. | Open: "Dependencies with advisories" |
| DEP-sha2 | `sha2` 0.11.2: yanked on crates.io; no advisory applies to it (`sha2` 0.10.9, also locked, is not yanked). No replacement was looked up. Compiled, under `bip32`. | Open: "Dependencies with advisories" |
| DEP-pin-project-lite | `pin-project-lite` 0.2.17: yanked on crates.io, with no message; no advisory. No replacement was looked up. Compiled. | Open: "Dependencies with advisories" |

**Not covered.**

- `cargo audit` and its filtering by target and feature: the result
  compares the ranges on rustsec.org's pages with the locked versions.
- Whether core reaches the functions an advisory names: `rustls`'s Brotli
  certificate decompression, CRL parsing in `rustls-webpki`, `Url::origin`,
  `rand`'s `log` feature, and the compiler and processor
  `curve25519-dalek`'s advisory needs.
- The five workspace packages.
- A yanked version's reason: rustsec.org carries none, and the crates.io
  index gives the flag alone.
