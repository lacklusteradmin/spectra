# Open items

Engineering work that remains. Delete an item once it is done. Rule 0 and
[Funds and keys](../AGENTS.md#funds-and-keys) in `AGENTS.md` apply to all of it.

## Supported chain scope

[CHAIN-SUPPORT.md](CHAIN-SUPPORT.md) defines supported protocols, import formats,
provider coverage, staking actions and explicit exclusions. These are the gaps
in it. An absent feature is not a supported capability.

### Asset and privacy protocols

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
- [ ] **Show the memo a Zcash shielded receipt carries.** The scan reads
  each transaction it finds whole and decrypts it on the device
  ([CHAIN-SUPPORT.md](CHAIN-SUPPORT.md#zcash-shielded-funds)), but
  `shielded_history` reads only amounts and the first recipient, and
  `HistoryEntry` has no memo, so a payer's memo is never shown. Read each
  received note's text memo from the wallet database into the history row,
  render it in both apps, and prove it through the CLI on a fixture whose memo
  an independent wallet wrote.
- [ ] **Pay a TEX address from Zcash shielded funds (ZIP-320).** A TEX
  address takes only transparent funds, so a shielded send to one is refused
  ("A TEX address is paid from the wallet's transparent balance") and a
  proposal of more than one transaction is refused before it is made.
  Exchanges that refuse shielded deposits give TEX addresses. librustzcash
  pays one in two
  transactions through an ephemeral transparent address: check that flow in
  `zcash_client_backend` 0.25, review both transactions as one send,
  broadcast the second only once the first is accepted, and recover funds
  left at the ephemeral address when the second fails, proved through the
  CLI.
- [ ] **Read ZIP-321 payment codes and pay several Zcash recipients.** A
  `zcash:` code is read and written as BIP-21 (`PaymentUriFormat::Bip21`):
  its base64url `memo` and the numbered payments of a multi-payment request
  (`address.1`, `amount.1`) are not read, and a shielded send pays one
  recipient. librustzcash's `TransactionRequest` parses and builds these
  requests and pays several recipients in one proposal. Read and write
  ZIP-321 with vectors from `zcash_client_backend`, offer further recipients
  on shielded sends, and prove a multi-recipient send through the CLI.
- [ ] **Watch a Zcash wallet by its unified full viewing key, and export
  one.** A Zcash wallet added from a key or watched has no shielded account
  ([CHAIN-SUPPORT.md](CHAIN-SUPPORT.md#zcash-shielded-funds)), so it sees
  only its transparent address. Import a UFVK (ZIP-316) as a watch-only
  shielded account with a restore height, refuse one for another network,
  show a seeded wallet's own UFVK behind its password, and prove the scan of
  a watched account against the same account's seeded scan through the CLI.
- [ ] **Choose coins and pay several recipients in a Zcash transparent
  send.** `send_options_offered` offers chosen coins and further recipients
  to Bitcoin and its test networks alone, so a transparent Zcash send pays
  one recipient from coins core chooses. Its fee follows ZIP-317's
  conventional fee, so a fee rate does not apply. Offer both, with the fee
  computed per ZIP-317 for the chosen inputs and outputs, proved against
  librustzcash's builder and through the CLI.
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
  LTC testnets.** These networks currently require custom endpoints before reads
  or transfers. Verify the concrete network and every advertised capability,
  including balance, UTXOs, history, fee/status reads and submission routing.
  CLI checks must distinguish missing configuration from provider failure;
  retain no failed endpoint as a fallback.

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
  transaction spends stay reserved: later sends leave them out. Release them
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
