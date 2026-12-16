# Open items

Engineering work that remains. Delete an item once it is done. Rule 0 and
[Funds and keys](../AGENTS.md#funds-and-keys) in `AGENTS.md` apply to all of it.

## Fund safety before release

What the pre-release audit of 2026-12-12 found and this repository does not
yet do. Each item was read from the code by the audit and again by a second
pass that compared every finding with the code as it stands; "reported"
marks one the second pass could not settle from the code alone.

### Fees

- [ ] **Refuse a built fee above the reviewed one outside EVM.** A built
  send's review states the fee its stage priced, which the apps show before
  signing. Nothing refuses a built fee above the quoted one outside EVM, and
  the one-call path (`execute_owned_send`, the CLI's `send broadcast`, in
  `core/src/service/send_review.rs`) signs without showing it: a review made
  without a quote states no network fee at all
  (`staged_send_review` in `core/src/service/send_preflight.rs`). Refuse it
  in every stage that prices its own transaction, once each network's quote
  is shown to be a bound and not a lower estimate. VeChainThor's review
  states gas × (base + tip) while the signed ceiling is gas × (2·base + tip)
  (`core/src/service/send_stage/vechain.rs`).
- [ ] **Warn of a fee out of proportion to the amount.** No review warning
  compares the fee with the amount sent or with the network's usual fee
  (`ReviewWarning` in `core/src/send/stages.rs`). Add one, decided in core:
  the quote and the build are two reads of one server, so a server wrong at
  both is caught only by the person reading the figure, and the UTXO
  ceiling of 10,000 per virtual byte still admits a fee of many times a
  small payment.
- [ ] **Bound the fees a ceiling still misses.** An EVM fee history is one
  endpoint's answer, held only by the tip and base-fee ceilings
  (`core/src/api/evm_json_rpc.rs`). A fee bump raises the fees
  `eth_getTransactionByHash` reports and signs them as custom fees, which no
  ceiling holds (`core/src/service/owned_send.rs`). The tip ceilings of the
  networks not re-sampled on 2026-12-16 still rest on one block's samples, not
  the four-block median the tip now is: the median would tighten Mantle, Sei,
  Celo, Cronos EVM, Berachain, Arc, Polygon Amoy, BNB testnet, Cronos EVM
  Testnet and 0G Galileo and raise Polygon PoS and Monad
  (`audits/networks/evm-tips.json`). Avalanche, Flare and peaq serve little
  fee history, so their ceilings rest on thin data. An Aptos MultiKey transfer
  is signed for a fixed 10,000 gas units, unsimulated, at a gas unit price
  with no ceiling (`core/src/service/multisig/aptos.rs`), and Aptos staking's
  gas unit price has none either (`core/src/service/staking_protocols.rs`).
- [ ] **Review and bound the fee of a Safe execution.** Executing a Safe
  transaction signs the executing owner's own transaction in the same call,
  at a fee the session's review shows as zero
  (`core/src/service/multisig/safe.rs`). It needs an export that quotes the
  executing transaction's fee for the owner named and a submission that
  refuses above the quote, shown in both apps. The executing transaction is
  not stored as a pending send of the executor either, so nothing tracks its
  nonce or polls its status.
- [ ] **State on a Tron review what a spent bandwidth pool burns.** No node
  answer carries the network's shared pool of free bandwidth, so a send whose
  bandwidth free bandwidth alone pays for is priced at no bandwidth burn, and
  its quote states what it burns once the pool is spent
  (`bandwidth_burn_if_pool_spent` in `core/src/send/tron.rs`). The built
  send's review does not: it has no place for a note (`SendArtifactReview` in
  `core/src/send/stages.rs`), which is an FFI field and a row in both apps. A
  TRC-20 transfer short of the bandwidth it holds in reserve is refused with a
  sentence that names the sum as the network fee. A contract's dynamic energy
  factor can rise between the check before signing and inclusion, so a TRC-20
  call can need more energy than was reserved; an endpoint that serves
  `estimateenergy` would bound a call that forwards or reads its remaining
  energy, and neither built-in endpoint does.
- [ ] **Price a changeless spend without its change output.** `select`
  (`core/src/service/send_stage/utxo.rs`) prices every spend with a change
  output, so a spend whose change does not stand, a maximum among them, pays
  that output's weight too (31 vB for P2WPKH, 43 for P2TR); changing it also
  changes fee bumps and CPFP (`core/src/service/send_stage/fee_bump.rs`).
- [ ] **State the fee a Sui transfer is charged.** A Sui quote and review
  state the transfer's gas budget, 0.01 SUI, as its fee
  (`Chain::static_fee_units` in `core/src/registry/send.rs`); the transfer is
  not dry-run, so what it is charged (computation and storage less the rebate)
  is not stated. It needs a dry-run in the quote and the build, and the budget
  stated beside the fee as the signed ceiling: an FFI field and a row in both
  apps.
- [ ] **Read Solana stakes for a payer short of SOL.** The positions read
  simulates a withdrawal from each stake account
  (`core/src/service/staking_protocols.rs`); when the payer cannot pay the fee
  or would be left below the rent-exempt minimum the simulation fails and the
  read ends with "Unable to determine Solana staking execution", so a wallet
  with little SOL cannot see its stakes. A token-account closure reads the
  owner's SOL again before signing but not whether each account can still be
  closed (`core/src/service/send_stage/solana.rs`). A stake account's 200-byte
  size is written twice (`fetch_stake_rent`, the `CreateAccountWithSeed`
  space), and a position's rent reserve is read from the account's `Meta`,
  which the stake program no longer uses.
- [ ] **Show what open offers sell on the Account page.** The Account page
  shows no line for
  what open offers sell, so its spendable figure can be less than balance
  less reserve with no reason on screen; the line is an FFI field and a
  row in both apps. Under the XRP Ledger's Sponsor amendment, not enabled,
  the reserve is (OwnerCount + SponsoringOwnerCount − SponsoredOwnerCount)
  × increment + ((no `Sponsor` ? 1 : 0) + SponsoringAccountCount) × base;
  core refuses an account root that carries those fields
  (`owner_count_of` in `core/src/api/xrpl_json_rpc.rs`).
- [ ] **Refuse the pool calls that still fail.** A member who unbonded
  everything and has not withdrawn is offered a top-up, which fails with
  `FullyUnbonding` (`core/src/service/staking_substrate.rs`). An unbond also
  fails when the pool's own staking ledger is at `MaxUnlockingChunks` or has
  unapplied slashes from an earlier era, which core does not read. The most
  that can be unbonded is not shown: it is a `StakingPosition` field and a row
  in both apps.
- [ ] **Read a fee bump's evicted set from more than the indexer's word.**
  The fee and weight of each transaction spending the replaced send are
  Esplora's (`fetch_descendants` in `core/src/api/utxo.rs`), and with only
  a BlockCypher endpoint the bump is refused. A replaced send that left the
  mempools without being replaced fails a bump with the indexer's raw 404
  and stays pending. Where the replaced send's inputs became unconfirmed
  in a reorganization, the minimum holds only if the node orders that
  cluster optimally (`replacement_minimum_fee` in
  `core/src/service/send_stage/fee_bump.rs`).
- [ ] **Prove Kaspa's mass against an SDK.** The size and mass a fee is
  counted over follow rusty-kaspa's source
  (`core/src/service/send_stage/utxo.rs`); `kaspa-wasm` 0.13.0 in
  `tests/vectors/` exposes no mass function. Generate vectors with a
  release that does.

### Transactions that can outlive their review

- [ ] **Release what a signed send that will not be sent reserves.** A
  signed artifact's reservations (`send_reservations`,
  `core/src/wallet_db/sends.rs`) are deleted only with the wallet, except
  that an expired holder's are freed when the next send asks for the same
  resource (`release_expired_reservations` in
  `core/src/service/send_stage/mod.rs`). A signed transaction that carries
  no expiry and is never broadcast therefore blocks what it holds for good,
  and there is no operation that discards one:
  - on a UTXO network coin selection does not leave reserved outpoints out
    (`core/src/service/send_stage/utxo.rs` filters frozen coins only), so
    later sends pick the same coins and are refused at signing; a Monero
    send's reserved outputs are never released; the coins of a Bitcoin
    stake that cannot register are held the same way;
  - on an EVM network `next_send_nonce`
    (`core/src/service/send_records.rs`) counts past the unsent artifact's
    nonce, so the next send is signed with a gap and waits until the first
    is broadcast; a broadcast send the network dropped holds its nonce the
    same way through its pending history row, which only a receipt resolves,
    and speeding it up or cancelling it reads the old transaction from a
    node (`replacement_draft` in `core/src/service/owned_send.rs`), which
    fails once no node knows it;
  - a Substrate transaction is immortal (see below).
  Artifacts are never pruned, and `send_list` skips an invalid row whose
  reservations still hold.
- [ ] **Give a Substrate transaction a mortal era.** Every Substrate
  transaction is signed immortal (`core/src/send/polkadot.rs`): one that
  never landed stays valid while its nonce is unused, and can be replayed
  after a reaped account is funded again.
- [ ] **Compute a transaction's id locally on every network.** An XRP
  Ledger, Stellar, Decred or Kaspa send takes its id from the node it was
  submitted to (`send_stage/xrp.rs` and `send_stage/stellar.rs` return no
  hash; `core/src/send/account_utxo.rs`; `core/src/api/horizon.rs` stores an
  answer without one as an empty id). A node can point the record at
  another transaction, and a submission whose answer is lost leaves a record
  with no id to poll (`core/src/service/pending_status.rs`), so the person
  cannot tell whether it landed.
- [ ] **Do not show a provisional submission as final.** An XRP Ledger
  `submit` answers `tesSUCCESS` or `terQUEUED` for a transaction not yet in
  a validated ledger (`core/src/api/xrpl_json_rpc.rs`). Check what the
  stored send's status says between that answer and validation.
- [ ] **Hold a validity window to the local clock.** Hedera's valid start
  is the mirror node's time and Algorand's first round the node's
  (`core/src/service/send_stage/hedera.rs`, `send_stage/algorand.rs`),
  neither compared with the device's clock nor bound into the review. A
  server stating a future time has a transaction signed that is refused
  now and valid later, after the person has sent again.
- [ ] **Close a send that expired without landing.** An accepted Algorand
  or Hedera transfer that never commits stays Pending: expiry is consulted
  only when it is broadcast again
  (`core/src/service/pending_status.rs`).
- [ ] **Do not mark a replaced send failed on a node's acceptance.** When a
  node accepts a Bitcoin replacement the original is marked failed at once
  (`core/src/service/send_stage/fee_bump.rs`); if the original confirms
  instead, history shows a payment that went through as failed. Reported:
  whether a later history merge corrects it was not traced.
- [ ] **Make the signed stage durable before broadcast.** The wallet
  database runs in WAL mode with `synchronous = NORMAL`
  (`core/src/wallet_db/connection.rs`): a power loss just after a broadcast
  can roll back the signed stage, its reservation and the pending record,
  and the wallet forgets a transaction the network holds.
- [ ] **Name the artifact a failed one-call send leaves.** The one-call
  path returns a broadcast error without the id of the signed artifact that
  now holds the nonce or sequence
  (`core/src/service/send_execution.rs`), and nothing but a message stands
  between an uncertain send and a second one to the same recipient.

### What a signer approves

- [ ] **Debit a script-locked input a CIP-30 signature unlocks.** An input
  under a payment key the wallet signs with is debited
  (`core/src/send/cardano_dapp.rs`); one a native script locks to the
  wallet's key, or a Plutus script that checks it among the required
  signers, is signed for with no debit shown, since core cannot tell whose
  funds it holds.
- [ ] **Check a Tron multisig token transfer's contract.** A
  `TriggerSmartContract` session read from another signer may name any
  contract (`core/src/send/tron_multisig.rs`); its review shows the address
  as the asset and the raw amount, with no check against the token list and
  no decimals (`core/src/service/multisig/tron.rs`), so a contract that is
  no token reads as a token transfer. The review's fee leaves out bandwidth.
- [ ] **Read a Cardano multisig recipient's address type and network.** An
  imported transaction's output address is shown by its header's network
  bits alone (`address` in `core/src/send/cardano_multisig.rs`). Reported,
  not reproduced: a Byron output is co-signed and shown as a test-network
  address.
- [ ] **Say why ADA beside a native asset is not spendable from a Cardano
  multisig account.** A session draws only on outputs that hold ADA alone
  (`core/src/service/multisig/cardano.rs`), so an amount the account's
  balance covers is refused as insufficient funds when the rest sits in an
  output with a token.
- [ ] **Decode what a Safe transaction calls.** A session read from another
  owner shows a call to another contract as its address, native value and
  call data in hex (`core/src/service/multisig/safe.rs`), so an ERC-20
  `approve` or `transfer` is "0 to the token contract" and a hex string,
  with no recipient, amount or warning.
- [ ] **Settle a Substrate multisig execution that never finalizes.** A
  session whose executing approval is out waits for that extrinsic's
  finalized block (`settle_substrate` in
  `core/src/service/multisig/substrate.rs`). The extrinsic is immortal, so
  one a node dropped, or one made moot by another signatory executing
  first, leaves the session waiting; reading the outcome also takes a
  signature request, where a refresh would do.
- [ ] **Hold a Substrate runtime's version to its metadata.** The runtime
  name and version that go into the metadata hash come from
  `state_getRuntimeVersion` and are not compared with the metadata's own
  `System.Version` (`pinned_runtime` in
  `core/src/api/substrate_json_rpc/mod.rs`): a mismatch is refused by the
  chain at submission, not by core at build. Balance reads go through the
  same runtime read, so a runtime upgrade that drops V15 metadata, or an
  endpoint that does not answer `Metadata_metadata_at_version`, stops them
  too; the built-in endpoints other than each network's first were not
  checked for it.
- [ ] **Count a Cardano script's key once across branches.** The
  threshold counts branch by branch (`min_signers`, `fewest_within` in
  `core/src/derivation/cardano_script.rs`), so a key two branches name
  counts twice and the threshold shown is too high; `min_signers`, the
  account's, ignores time bounds; and a session's signed count includes a
  key whose branch its validity leaves out.
- [ ] **Key a stored send's review digest.** A transfer's payload is held
  to its view (`validate_transfer` in `core/src/send/stages.rs`), but the
  digest is unkeyed: a row whose view, request and payload are rewritten
  together passes, and so does a token's `token_decimals` rewritten with
  its raw amount where signing does not read decimals again (ERC-20,
  VeChain, Starknet, Cardano assets, runes, TRC-20). A Substrate transfer's
  call is not compared, a send built with no review fee has no fee bound,
  and the token paths of the comparison have no tamper test (runes,
  jettons, NEAR, Tron, Aptos, Solana, VeChain and Starknet tokens, Cardano
  assets). A MAC under a key derived from the device key, checked at sign,
  would cover the first two.

### Recipients

- [ ] **Tighten Filecoin recipients.** An `f0` id address is accepted at
  the chain head, where a reorganization can reassign it; whether a
  recipient is an EVM actor is one node's `DelegatedAddress`
  (`core/src/service/send_stage/filecoin.rs`,
  `core/src/api/lotus_json_rpc.rs`); a message binds no network, so a key
  used on both can be replayed. Reported for the last two.
- [ ] **Check a TON jetton wallet against its master.** The sender's jetton
  wallet address comes from the TON Center v3 indexer alone
  (`core/src/api/toncenter_v3.rs`,
  `core/src/service/send_stage/ton.rs`); core never calls
  `get_wallet_address`. A wrong row sends the transfer and its 0.1 TON to
  another contract.
- [ ] **Read scanned codes as their standards state.** In
  `core/src/send/scanned_payment.rs`: BIP-21's `req-` parameters are not
  recognized; any URL's path segment that passes the address rule is taken
  as the recipient (`https://example.com/pay?amount=5` on NEAR pays
  `example.com`); `ethereum:…?value=1e18` on VeChainThor reads as 1 VET;
  `web+stellar:` reads `destination` whatever the operation; a repeated
  parameter's first value is taken and keys are case-sensitive; SEP-7's
  `network_passphrase` and a TON code's `exp` are ignored, and an
  `asset_code` without an issuer reads as XLM; `amount` is read on every
  network, where [CHAIN-SUPPORT.md](CHAIN-SUPPORT.md) says a code elsewhere
  is the address alone.
- [ ] **One address model.** The Bitcoin parser used for validation accepts
  `bcrt` and any witness version, and the build refuses them later
  (`core/src/derivation/bitcoin.rs`, `core/src/derivation/utxo_address.rs`);
  two lists decide address normalization (`core/src/send/flow.rs`,
  `core/src/registry/address.rs`); outside EVM no burn address or token
  contract is refused as a recipient; an EVM address in one case carries no
  checksum and no note says so.

### Answers taken from one server

- [ ] **Confirm a Hedera account with more than one mirror.** An imported
  key's account id is the first mirror node's answer, and the key it is
  compared with comes from the same answer
  (`core/src/service/wallet_import.rs`). The one built-in mirror host also
  serves the address book the consensus nodes' hosts and certificate pins
  come from (`core/src/api/hedera_hapi.rs`), so a mirror can direct a
  submission to its own host and answer that it was accepted. A second
  mirror of the same operator is not independent.
- [ ] **Pin Babylon's staking parameters and statuses.** The parameters a
  Bitcoin stake is built from, the finality provider's status and the
  delegation's status are the first REST node's answer
  (`core/src/service/staking_babylon.rs`); any status but pending starts
  the Bitcoin broadcast. No ceiling holds the slashing rate, and the review
  shows neither the covenant committee nor where slashed coins go.
- [ ] **Do not close a send's status on one endpoint's word.** A
  transaction's final status is the first endpoint's answer, and ten
  endpoint APIs are read without the network identity check the others get
  (`core/src/api/`). A record marked failed is no longer polled, which is
  what leads a person to pay again. Hedera's status takes the first row for
  an id (`core/src/api/hedera_mirror.rs`).
- [ ] **Read what decides a send from more than one endpoint.** An ENS
  name's address, a token's decimals, balances, the nonce and a Safe's
  state are the first endpoint's answer (`core/src/api/http.rs`,
  `core/src/api/evm_json_rpc.rs`). An ENS answer sets the recipient; it is
  shown and resolved again at review.
- [ ] **Bind a lightwalletd transaction to the id asked for.** A
  transaction the server returns is stored without checking that it hashes
  to the id requested (`core/src/service/zcash_shielded.rs`,
  `core/src/api/lightwalletd.rs`), and a session does not check the
  server's network, though the module's comment says it does.
- [ ] **More than one Monero mainnet daemon.** Mainnet has one built-in
  daemon (`core/data/endpoints.toml`), read without checking proof of work:
  it can show payments that do not exist, choose decoys and withhold
  transactions, and when it is down there is no Monero.
- [ ] **Read every page of a wallet's outputs.** Koios's `/address_utxos`
  and `/account_addresses` are read as one page
  (`core/src/api/koios.rs`): past 1,000 rows balances and the spendable set
  are cut short. BlockCypher's unspent read has no limit or paging
  (`core/src/api/blockcypher.rs`). Reported for BlockCypher's page size.
- [ ] **Do not call an approvals list complete when a read failed.** An
  approval whose allowance read failed is dropped while the list reports
  itself complete (`core/src/service/wallet_approvals.rs`), so an unlimited
  approval can go unrevoked. The list covers ERC-20 `approve` alone, not
  Permit2 or `setApprovalForAll`.
- [ ] **Guard the plain-coin list against a lagging Ordinals indexer.**
  Reported: nothing checks that the indexer has seen an output's block
  before listing it as plain (`core/src/service/send_stage/utxo.rs`,
  `core/src/api/unisat_open_api.rs`), so an inscription or rune not yet
  indexed could be spent as fee.

### Transport and privacy

- [ ] **Read Monero Stagenet over HTTPS.** Its three daemons are
  `http://` rows (`core/data/endpoints.toml`): none of the public Stagenet
  daemons asked on 2026-12-12 offers a certificate core's roots verify
  ([check](../audits/endpoints/notes.md#monero-stagenets-daemons-over-https-2026-12-12)).
  Change a row when a daemon does.
- [ ] **Refuse plain HTTP to a remote host.** An endpoint a user adds may
  be `http://` on any host (`core/src/service/endpoint_directory.rs`), a
  mainnet Monero daemon included, and gRPC goes in the clear to any
  `http://` host (`core/src/api/grpc.rs`), whose `pinned_channel` also drops
  TLS and the certificate pin for a loopback host, which a Hedera
  address-book entry naming one would reach.
- [ ] **Close the HTTP client's gaps.** In `core/src/api/http.rs`: a
  blocked client that fails to build falls back to a direct one, where the
  comment says it fails closed; no redirect policy is set and proxies are
  not turned off; a response body has no size limit, and an error body is
  shown to the person as written (`core/src/api/error.rs`). An EVM batch
  response's ids are sorted, not checked to be the ones asked
  (`core/src/api/evm_json_rpc.rs`).
- [ ] **Hold requests to the stored Tor setting before the store opens.**
  A request made before the store is open, or after it fails to open, does
  not go through Tor (`core/src/api/tor.rs`,
  `core/src/service/funds_scan.rs`, `core/src/service/network_balance.rs`):
  a funds scan then sends a seed's candidate addresses directly. Stream
  isolation is described in `core/src/api/tor.rs` and not set up. Reported
  for whether an app screen reaches a scan that early.
- [ ] **Say what leaves the device for prices.** CoinGecko is sent the list
  of coins held, and the fiat rate table comes from jsDelivr's `@latest`
  (`core/src/api/price.rs`).

### Keys and local data

- [ ] **Wallet password strength.** A password of four characters is
  accepted (`MIN_WALLET_PASSWORD_CHARS`), and its key is PBKDF2-HMAC-SHA256
  at 210,000 iterations (`core/src/secrets/wallet.rs`); the envelope
  records no KDF parameters. In the apps the result is sealed again under
  the device key; the CLI's `FileSecretStore` keeps the device key beside
  the ciphertext (`core/src/secrets/backends.rs`), so there the password is
  the only protection. Decide the minimum and whether a memory-hard
  function replaces PBKDF2.
- [ ] **A store that cannot be read.** `discard_state` deletes the seeds of
  every wallet a store names without checking that the store is unreadable:
  any path but the bound store's is accepted
  (`core/src/service/state.rs`), so a call before the store opens deletes a
  sound store's seeds. Core exports no way to list an unreadable store's
  wallets (`stored_wallet_ids` in `core/src/wallet_db/connection.rs`), so a
  front end cannot offer a reveal first.
- [ ] **Bind a sealed seed to its wallet.** The seed envelope is encrypted
  without associated data (`core/src/secrets/seed_envelope.rs`):
  ciphertexts under one device key can be swapped between wallets. Signing
  notices; `reveal_seed_phrase` does not.
- [ ] **Clear secrets from memory.** `bip39` is built without `zeroize`
  (`core/Cargo.toml`), and records that carry a phrase or key as a plain
  `String` derive `Debug` and `Clone` (`core/src/derivation/import.rs`,
  `derivation/funds_finder.rs`, `service/wallet_copy.rs`,
  `service/wallet_keys.rs`, `send/mod.rs`).
- [ ] **Redact more key forms in diagnostics.** The sanitizer knows
  extended private keys, 64 hex digits and English BIP-39 words
  (`core/src/diagnostics/sanitizer.rs`), and no other form a key or phrase
  is written in.
- [ ] **Protect what the wallet database tells.** A Zcash unified full
  viewing key is stored in the clear (`core/src/wallet_db/zcash.rs`), the
  Zcash wallet database is plain SQLite beside an encrypted Monero scan
  cache, and the CLI's data directory takes default permissions
  (`cli/src/ctx.rs`); only `secrets/` is 0700.
- [ ] **Mint the device key once across processes.** The lock around
  minting is in-process (`core/src/secrets/device_key.rs`): two processes
  on first use each mint one, and the loser's sealed seeds cannot be read.
- [ ] **Decide what core checks at the FFI for secrets.** A wallet without
  a password reveals and exports on the app's word alone, the secret
  crosses the boundary as a plain `String`
  (`core/src/service/wallet_keys.rs`, `core/src/service/wallet_import.rs`),
  and `payment_request_uri` takes its address from the app.

### What a wallet shows

- [ ] **Show a Solana token balance that can be sent.** The balance sums
  every token account of a mint (`core/src/api/solana_json_rpc.rs`); a send
  spends the associated one alone, so tokens in another or a frozen account
  look spendable and the send is refused.
- [ ] **Leave eCash token outputs out of the balance.** The balance counts
  the XEC on outputs that carry tokens, which no send spends
  (`core/src/api/chronik.rs`).
- [ ] **Find a second EVM account.** EVM derives
  `m/44'/60'/{account}'/0/0` alone (`core/data/chains.toml`); an account at
  `m/44'/60'/0'/0/{index}`, as MetaMask numbers them, does not appear and
  reads as missing funds.
- [ ] **Describe a bridged token as what it is.** `usd-coin` on Scroll,
  Mantle and BNB Smart Chain carries the "Circle-issued" description
  (`core/data/tokens.toml`), for bridged and Binance-pegged tokens.

### Availability

- [ ] **Replace the built-in endpoints that do not answer.** Reported on
  2026-12-15: Ethereum Classic's one built-in endpoint answers
  `eth_chainId` with a backend error, and ZKsync Era Sepolia's answers
  chain id 312, not 300 (`core/data/endpoints.toml`).
- [ ] **Survive a Tezos protocol change.** Tezos's constants sit behind one
  protocol hash (`core/src/registry/tezos.rs`): the next protocol disables
  every Tezos send until a release, as 026 did.
- [ ] **Clamp a new Zcash wallet's birthday to the tip.** A created
  wallet's extrapolated birthday past the chain tip is refused
  (`core/src/service/zcash_shielded.rs`,
  `core/src/catalog/restore_heights.rs`), so with a clock a week ahead the
  shielded account cannot be created.
- [ ] **Say which Aptos amount can be unlocked.** A partial unlock or
  withdrawal is refused unless the simulated event's amount matches
  exactly, the event matched by its suffix (`core/src/api/aptos_rest.rs`),
  and the message does not name the amount that works.
- [ ] **Send an Algorand note.** No note is sent
  (`core/src/send/algorand.rs`, whose comment says no exchange asks for
  one), so a deposit that needs one cannot be made.
- [ ] **Price a Cardano input that carries a reference script.** Reported:
  the Conway fee for spending such an output is not modelled
  (`core/src/send/cardano.rs`); a node would reject the transaction.

### Dependencies

- [ ] **Dependencies with advisories.** `Cargo.lock` holds 23 crates with
  37 RustSec advisories and three yanked versions (checked against
  rustsec.org on 2026-12-11), and `cargo-audit` is not part of the checks.
  With advisories: `rustls`, `rustls-webpki`, `webpki-roots`, `serde_json`,
  `quinn-proto`, `quinn-udp`, `h2`, `tokio`, `url`, `libsqlite3-sys`,
  `curve25519-dalek`, `crypto-bigint`, `rsa`, `rand` 0.8.5, `anyhow`,
  `event-listener`, `memmap2`, `rustix`; unmaintained: `chrono`, `paste`,
  `bincode`, `humantime`, `basic-toml`; yanked: `spin` 0.9.8, `sha2`
  0.11.2, `pin-project-lite` 0.2.17. `quinn-proto`, `quinn-udp`, `chrono`
  and `bincode` are in the lock file only, not compiled. A compatible fix
  does not exist for `curve25519-dalek`, `crypto-bigint` and `rsa`, and
  `libsqlite3-sys` needs a newer `rusqlite`. Add `cargo audit` to
  `make lint`, update what can be, and record a decision for the rest.
- [ ] **Pin the CryptoNight crate.** `cuprate-cryptonight-mirror` runs over
  Monero view keys and is required by a caret range (`core/Cargo.toml`);
  the lock file holds its checksum until `cargo update`.

### Other

- [ ] **An EVM send's nonce.** A nonce the caller sets above the account's
  next is signed as given (`core/src/service/send_stage/evm.rs` refuses
  only one below it), and the transaction waits until the gap fills. Decide
  whether to refuse it.
- [ ] **Write a Decred witness's null block height as zero.** The witness
  writes `0xFFFFFFFF` for `block_height` under a comment that calls it the
  sentinel (`core/src/send/decred.rs`); dcrd's null is 0. The network
  accepts either.
- [ ] **Replay between Bitcoin Cash, BSV and eCash.** Reported: the three
  sign with one fork id (`core/src/registry/utxo.rs`), so a coin from
  before their splits under one key could be replayed across them.

### Tests that prove less than they say

- [ ] **Vectors that pin a layout independently.** Both sides of these
  build the layout by hand, so a wrong one would agree with itself:
  `generate-account-staking-vectors.cjs`,
  `generate-solana-close-accounts-vector.cjs`,
  `generate-icp-staking-vectors.cjs`, `generate-starknet-vectors.cjs`
  (`tests/vectors/`). `generate-derivation-profile-vectors.cjs` and
  `generate-account-utxo-vectors.cjs` enter version bytes, prefixes and
  Bitcoin Gold's fork id by hand. Decred's and the static-fee networks' fee
  tests assert core's own constants
  (`core/src/service/tests/send_stage_utxo.rs`). An ICP ledger transfer's
  signed envelope is pinned by core's own output
  (`signed_envelope_bytes_are_pinned` in `core/src/send/icp_stages.rs`). No
  vector carries a non-empty EIP-2930 access list.

## Supported chain scope

[CHAIN-SUPPORT.md](CHAIN-SUPPORT.md) defines supported protocols, import formats,
provider coverage, staking actions and explicit exclusions. These are the gaps
in it. An absent feature is not a supported capability.

### Asset and privacy protocols

- [ ] **Fill a scanned token amount.** A `ton://transfer` code with a
  `jetton` and an EIP-681 `/transfer` code state their amount in the token's
  smallest units, and the scanner (`read_scanned_payment` in
  `core/src/send/scanned_payment.rs`) is not told the token's decimals, so it
  leaves the amount for the payer. Read the decimals in core, from the token
  the wallet holds.
- [ ] **Attach a Solana Pay reference and memo.** A Solana Pay code that asks
  for a `reference` or a `memo` is refused
  ([CHAIN-SUPPORT.md](CHAIN-SUPPORT.md#solana)), which is most merchants'
  codes. Add the reference keys and the Memo instruction to the transfer,
  with vectors from `@solana/pay`.
- [ ] **Send CIP-113 programmable tokens on Cardano.** Spectra shows a
  wallet's CIP-113 tokens and their issuers' terms
  ([CHAIN-SUPPORT.md](CHAIN-SUPPORT.md#cip-113-programmable-tokens)) and refuses to send
  one. A transfer spends from the smart wallet with the protocol-parameters UTxO and
  the registry's nodes as reference inputs, running the global, transfer and
  token's own transfer logic as zero-amount withdrawals, with execution units,
  collateral and the script data hash. Each token's own transfer logic takes
  its substandard's redeemer and reference inputs: mainnet's five registered
  policies each name a script of their own that none of the Cardano
  Foundation's published modules compiles to, and the KYC modules also need an
  attestation the issuer's service signs per transfer
  ([record](../audits/networks/notes.md#cip-113-deployments-2026-12-02)).
  Build transfers for a substandard once an issuer on mainnet publishes it,
  refuse a policy the registry does not list and a transfer its logic rejects,
  prove the transaction bytes against the reference implementation and the
  transfer and refusal paths through the CLI.
- [ ] **Send BRC-20 tokens on Bitcoin.** Spectra lists a wallet's BRC-20
  balances ([CHAIN-SUPPORT.md](CHAIN-SUPPORT.md#bitcoin)) and refuses to send
  one: a transfer first inscribes a `transfer` JSON inscription to the
  wallet (a commit transaction to a Taproot script, then its reveal), and only
  then sends that inscription as an NFT is sent. Build the commit and reveal
  with their script path spend, prove the bytes against an independent
  inscriber's, check the inscribed transfer is valid in the indexer before
  sending it, and drive both steps through the CLI.
- [ ] **Read a rune's divisibility from its etching.** A rune's places are the
  Ordinals indexer's answer, so an indexer stating the wrong divisibility would
  scale what a person types by a power of ten. Read the etching transaction its
  id names (block and index) from the network's own indexer, decode its
  runestone's divisibility and refuse a mismatch, with vectors from an
  independent runestone decoder.
- [ ] **Spend Sui address balances.** Sui holds an address's funds in coin
  objects and in its address balance (the balance accumulator), and mainnet
  addresses already hold SUI and tokens in the latter. Spectra shows both but
  builds transactions from coin objects alone, so a send, merge or stake
  cannot reach what the address balance holds. Build the withdrawal from the
  address balance, and gas paid from it, as `@mysten/sui` does; prove the bytes
  and digests against SDK vectors, select between coin objects and the address
  balance in core, simulate before review, and drive the send, merge and
  stake paths through the CLI.
- [ ] **Sign a Monero view-only wallet's send on a cold device.** A view-only
  wallet imports key images, so its balance is complete, but it cannot send.
  In wallet2's offline flow the view-only wallet exports its outputs
  (`export_outputs`) to a cold wallet holding the spend key, which returns
  their key images; the view-only wallet writes an unsigned transaction
  (`transfer` to `unsigned_monero_tx`), the cold wallet signs it
  (`sign_transfer`) and the view-only wallet broadcasts it (`submit_transfer`).
  Implement each step with the official wallet's files on regtest as
  reference, and drive them through the CLI.
- [ ] **Follow Monero's FCMP++ and Carrot hard fork.** A daemon not on hard
  fork 16 is refused, so once mainnet forks, scanning and sending stop.
  Sending needs FCMP++ membership proofs in place of CLSAG rings, and scanning
  needs Carrot addressing. No mainnet height is set as of 2026-12-09; the
  stressnet forked on 2026-10-05. Both depend on `monero-wallet`
  (monero-oxide) supporting them; test against the stressnet before
  mainnet.

### Multisig accounts

Every network with a multisig scheme has its multisig account and sessions
([CHAIN-SUPPORT.md](CHAIN-SUPPORT.md#multisig-accounts)): a policy core reads and
checks itself, a review digest a signature is given for, signatures verified
before they count, and sessions that survive a restart. None depends on a
coordination service that needs an API key; signatures travel between
cosigners as data, as PSBTs do. What remains:

- [ ] **Set up and change multisig signer sets.** Every multisig account is
  spent from, never created or changed: deploying a Safe and changing its
  owners or threshold, Tron's `AccountPermissionUpdate` (which replaces the
  whole permission set for a fee), XRP's `SignerListSet`, Stellar's
  `SetOptions` signers and thresholds, and TON's `update_multisig_params`
  order. Each needs a review as strict as a send's — on most of these
  networks a wrong signer set locks the account — and should state what
  the account can no longer do afterwards. Policies that derive the account
  (UTXO descriptors, Sui, Aptos MultiKey, Cardano scripts, Substrate
  signatories) change only by moving the funds to a new account, which is a
  spend.
- [ ] **Spend tokens from multisig accounts.** Sessions pay the network's own
  coin only. ERC-20 from a Safe, TRC-10/TRC-20 from a Tron account, issued
  currencies and Stellar assets, Cardano native assets and TON jettons each
  need their transfer encoded in the session, decoded back on review and
  checked against the token's identity, as single-key sends already do.
- [ ] **Cancel a pending Substrate multisig operation.** A `pallet-multisig`
  operation whose first approval is on chain keeps its depositor's deposit
  reserved until it executes or the depositor cancels it (`cancel_as_multi`).
  Discarding the session here leaves it pending; offer the cancel to the
  depositor's wallet, with the timepoint read from the chain.

### History and provider coverage

- [ ] **Add built-in EVM history and token-discovery providers.** Arbitrum,
  Base, Polygon, Arbitrum Sepolia, Plasma, BNB, HyperEVM, Linea, Sei, Cronos,
  opBNB, Sonic, Berachain, X Layer, Monad, Kaia, XDC Network, Robinhood Chain,
  Kava EVM, Stable, Arc, Katana, peaq and 0G currently require a custom
  Blockscout-compatible address indexer. Add only independently verified
  keyless sources for the concrete network, including the corresponding test
  networks where coverage is absent. Verify network identity, paginated
  native/token history, discovery and failure reporting; an ordinary RPC does
  not supply complete address history. Robinhood Chain's and Arc's Blockscout
  instances answer non-browser clients with a Cloudflare challenge, and 0G's
  `chainscan.0g.ai/open/api` speaks a variant of the Etherscan API
  (`timestamp`, hex `gas` and `gasUsed`, `addresstokenbalance`) that the
  Blockscout adapter does not read ([audit](../audits/networks/notes.md#sixteen-evm-mainnets-2026-11-24)).
  Arbitrum's, Base's, Polygon's and Arbitrum Sepolia's Blockscout instances
  began answering every client with a Cloudflare challenge, and Routescan
  stopped serving Plasma ([audit](../audits/endpoints/notes.md#every-built-in-endpoint-2026-11-26)).
- [ ] **Implement Substrate address-history adapters** for Polkadot/Westend,
  Kusama Asset Hub, Astar and Bittensor. Their current Substrate RPC path
  supports balances, transfers and submitted finality, but no complete
  address history (Subscan needs an API key). A custom RPC cannot fill the gap:
  add an independently verified indexer API, registry capabilities, pagination
  and durable merge/continuation handling. Prove received and externally
  submitted transactions through CLI fixtures, not only local submissions.
- [ ] **Restore verified default providers for BCH, DOGE, ZEC, DCR, DASH and
  LTC testnets.** These networks require custom endpoints before reads or
  transfers: on 2026-12-11 no keyless provider of an API core reads for them
  served any of them ([audit](../audits/endpoints/notes.md#six-utxo-test-networks-without-an-indexer-2026-12-11)).
  BitPay's Bitcore API answers for the Litecoin and Dogecoin testnets
  (Dogecoin's heights one below the chain's), and Dash Core Group's Insight
  for Dash testnet, but core has no Bitcore adapter and its Insight adapter
  reads Decred's dcrdata alone. TestnetScan's Litecoin testnet Esplora had its
  node down, dcrdata's testnet answered 503, and no Bitcoin Cash testnet3
  indexer or Zcash testnet Blockbook (which the transparent builder needs for
  the consensus branch) was found. Add an adapter for a provider that answers
  or check again for one in an API core reads; verify the concrete network and
  every advertised capability, including balance, UTXOs, history, fee/status
  reads and submission routing, and retain no failed endpoint as a fallback.

### Test networks

- [ ] **Add test networks for the EVM chains whose own code no test network
  exercises.** Today's EVM test networks run paths the Sepolia networks
  already cover. Stable's and Arc's coin is the balance behind a 6-place
  ERC-20, peaq's behind its balances precompile and Metis's behind
  `0xdead…0000` (`Chain::evm_native_coin_contract`, a fact of one concrete
  network: each test network names its own address or none). Metis also
  takes only legacy transactions and prices its rollup fee with Bedrock's
  oracle (`evm_legacy_transactions`, `evm_rollup_fee_model`, which a test
  network takes from its mainnet). Monad's gas buffer is 750 basis points
  rather than 2,000 (`evm_gas_buffer_bps`, which names Monad alone). opBNB
  has a documented tip floor (`evm_min_priority_fee_wei`, measured on each
  concrete network) and Fjord's fee oracle. For each test network, verify
  its chain id, keyless RPC nodes, fee behaviour and the fact above live,
  and its faucet, as [the 0G Galileo audit](../audits/networks/notes.md#0g-galileo-2026-11-30)
  did.

### Staking and governance

- [ ] **Extend staking beyond the seven supported mainnets and enable supported
  testnets.** Only SOL, SUI, APT, NEAR, DOT, ICP and ADA mainnets currently
  have adapters; all testnets are refused. Add other staking integrations one
  protocol at a time, with owned positions, exact action prerequisites,
  preparation/signing, explicit broadcast, final execution proof and durable
  recovery. Prove the whole action lifecycle and wrong-owner/network refusal
  through the CLI before enabling a network in the registry.
- [ ] **Read Sui staking rewards and departed validators.** Sui GraphQL
  reports neither a stake's reward estimate nor the validator of a pool that
  left the active set, so a Sui position's reward is unknown and such a
  position is named by its pool's id. Compute the reward from the pool's
  exchange rates at the stake's activation epoch and now, and read a departed
  pool's validator from the system state's inactive validators, checked
  against `@mysten/sui`'s staking reads.
- [ ] **Stake bitcoin through Babylon's dApp.** A Bitcoin wallet stakes
  through Babylon natively ([CHAIN-SUPPORT.md](CHAIN-SUPPORT.md#bitcoin-staking)),
  but not through Babylon's own dApp: `window.btcwallet` signs no Taproot
  script path, so the dApp's slashing and unbonding PSBTs are refused, and
  the Genesis account it registers from needs Babylon's `window.bbnwallet`.
  Sign those script paths only against the transactions rebuilt from the
  page's parameters, as the native stake builds them, and answer `bbnwallet`
  from a Babylon Genesis wallet the user picks.
- [ ] **Free the coins of a Bitcoin stake that can no longer register.** A
  stake whose registering Babylon Genesis wallet sends another transaction
  before the registration lands fails at broadcast, and the coins its staking
  transaction spends stay reserved: later sends select them and are refused
  at signing. Release them
  once Babylon holds no delegation for the stake and Bitcoin has not seen its
  transaction, proved through the CLI.
- [ ] **Claim Babylon staking rewards.** A Bitcoin stake's BABY rewards
  accrue to the Babylon Genesis wallet that registered it, which cannot claim
  them: offer the `incentive` module's `MsgWithdrawReward` from that wallet,
  with its pending rewards read from Babylon's `incentive` API, checked
  against Babylon's own client.
- [ ] **Sign Bitcoin dApps' marketplace PSBTs.** A Bitcoin dApp's PSBT is
  signed only with a hash of every output and only over the wallet's plain
  coins, so a listing that signs an inscribed or rune-holding coin with
  `SINGLE|ANYONECANPAY` is refused. Review such a listing by what the coin
  carries and the payment its signed output fixes, read from the Ordinals
  indexer, and prove the signature against bitcoinjs-lib before allowing it.
- [ ] **Sign Cardano governance for dApps (CIP-95).** A dApp connects to a
  Cardano wallet through CIP-30 alone
  ([CHAIN-SUPPORT.md](CHAIN-SUPPORT.md#cardano-dapps)): a transaction with
  governance votes or proposals, or with DRep or committee certificates, is
  refused, and `signData` signs with no DRep key. CIP-95 adds the wallet's
  DRep key (CIP-105, `m/1852'/1815'/0'/3/0`), its public key and registered
  stake keys as reads, and those fields to `signTx`. Derive and show the DRep
  key, review each vote and proposal as the user casts it, prove the
  witnesses against cardano-serialization-lib and the flow through the CLI
  before advertising the extension.
- [ ] **Implement Peercoin minting if it is brought into product scope.**
  Minting is explicitly excluded today. It needs an online node and its own
  authority, key-access, process-lifetime and recovery model; a staking catalog
  entry alone is not an implementation. Resolve those requirements in core
  and prove the lifecycle through the CLI before exposing the action.

## Code to consolidate

One fact written in more than one place, or a comment the code does not
keep. None changes what a transaction pays today.

- [ ] **Bitcoin scripts, addresses and fees.** Two address parsers
  (`core/src/derivation/bitcoin.rs`, `derivation/utxo_address.rs`) and three
  script builders (`core/src/send/bitcoin_wire.rs`, `send/bitcoin.rs`,
  `derivation/utxo_address.rs`); the Taproot tweak by hand and by
  rust-bitcoin; a multisig session priced in `f64` beside the exact
  `fee_for_vsize`, which lives in `send_stage/litecoin.rs`, and its coin
  selection beside `select`; size estimates one or two bytes short above
  16 keys (`core/src/send/psbt.rs`, `send/p2sh_multisig.rs`); a flat 546
  dust for every Bitcoin script in the registry beside the per-script rule
  an inscription uses; Signet identified by the genesis block every signet
  shares; `Network::Bitcoin` written into Babylon's code; Taproot
  recipients refused on Qtum and Bitcoin Gold on a comment's word;
  Peercoin's 0.01 PPC minimum kept for version 3; Bitcoin Cash's and Dash's
  static fees at twice the minimum relay fee.
- [ ] **Cardano.** Three CBOR writers (`core/src/send/cardano.rs`,
  `derivation/cardano_script.rs`, `send/message/cardano.rs`); the
  7,200-slot lifetime in three constants; `/epoch_params` fetched twice
  (`core/src/api/koios.rs`); address-shape rules in four places;
  `total_collateral` parsed and unused (`core/src/send/cardano_dapp.rs`);
  Koios's number-or-string fields parsed per call site; a native script's
  key hashes decoded from hex on every evaluation
  (`core/src/derivation/cardano_script.rs`).
- [ ] **Account networks.** XRP Ledger and Stellar single-key and multisig
  builders kept apart; TON's relaxed internal message built in
  `send/ton.rs` and `send/ton_multisig.rs`, and `derive_ton_seed`
  validating a normalized phrase while deriving from the raw one; ICP's
  ingress expiry computed twice; Sui and Aptos addresses parsed in three
  places and `core/src/send/bcs.rs` still padding short ones for callers
  that validate first; offsets summed by hand in
  `core/src/send/aptos_multikey.rs`; three SCALE walkers and
  `action_amount`'s 10 decimals written in
  (`core/src/service/staking_substrate.rs`); NEAR's key deletion not read
  again before signing, its match ending in `_ => {}`
  (`core/src/service/send_stage/near.rs`); `is_actor_not_found` matching a
  substring (`core/src/api/lotus_json_rpc.rs`); `fetch_trc20_balance_of`
  not reading `result.result` (`core/src/api/tron_http.rs`); one odd row
  failing a whole history page (`core/src/api/thor_rest.rs`,
  `api/algorand_indexer.rs`); `validate_algorand_address` not trimming, and
  an Algorand address that does not decode written as the zero address in
  a transaction's bytes (`key_of(...).unwrap_or_default()` in
  `core/src/send/algorand.rs`; `sign` refuses it); a NEAR transfer's bytes
  built at signing while a function call's and a key deletion's are stored
  (`PreparedPayload::Near` in `core/src/send/stages.rs`); no recipient
  preflight branch for Solana, Sui, Aptos or NEAR
  (`core/src/service/send_destination.rs`), so the read of a Solana
  recipient sits in the token builder.
- [ ] **Substrate.** Runtime metadata fetched and decoded several times in
  one operation (`pinned_runtime`, `pool_call_metadata`,
  `multisig_snapshot` under `core/src/api/substrate_json_rpc/`);
  `System.Account` decoded at fixed offsets beside storage decoded by the
  runtime's types (`decode_account_info`); `PolkadotRuntime`,
  `PreparedPolkadotTransaction` and `polkadot_context` named for one
  network and serving all (`core/src/send/polkadot.rs`).
- [ ] **Monero and Zcash.** Largest-first selection in
  `service/monero_wallet.rs` and `send/monero_local.rs`;
  `transaction_keys` parsing `SignableTransaction` bytes by hand;
  `PrivatePlan` repeating prepared fields; base58 tables written twice; the
  Zcash database reopened per closure and read with raw SQL over
  zcash_client_sqlite's views (`core/src/service/zcash_shielded.rs`).
- [ ] **The send pipeline.** Two EVM nonce guards (`reserve_nonce`,
  `send_reservations`); `SubmissionOutcome::Rejected` read and never
  produced; the history kind mapped from `WalletOperation` in one long
  match at broadcast; password protection known from two sources;
  `paid_addresses` reading all history on every preflight;
  `scanned_payment.rs` as one long match with a loose default arm, and
  `payment_memo.rs` stating each rule twice; four generations of `rand` in
  the lock file.
- [ ] **Comments the code does not keep.** `core/src/api/http.rs` ("catalog
  already HTTPS-only", the blocked client failing closed),
  `core/src/api/grpc.rs`, `core/src/api/network.rs`,
  `core/src/api/esplora.rs` (the fee fallback),
  `core/src/api/lightwalletd.rs` (the network check),
  `core/src/api/tor.rs` (stream isolation),
  `core/src/service/send_stage/protocols.rs`,
  `core/src/service/send_broadcast.rs`, `core/src/service/funds_scan.rs`,
  `core/src/store/settings.rs` (Orbot's port), `core/src/send/stages.rs`,
  `core/src/send/mod.rs` (`fee_amount` as Cardano's), `core/src/send/hedera.rs`
  (a duplicate's fee), `core/src/send/algorand.rs` (notes).
