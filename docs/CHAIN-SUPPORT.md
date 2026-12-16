# Supported chain scope

Spectra has 90 mainnets and 50 test networks. A chain entry identifies a
network; it does not promise every asset protocol or an address indexer. Chain
facts live in `registry::Chain` and `core/data/chains.toml`, provider claims in
`core/data/endpoints.toml`, and every operation refuses a missing capability
before signing or changing holdings.

The [overview](#overview) shows what each network offers, and
[rules every network shares](#rules-every-network-shares) what holds on all of
them. Then each network has its own section; networks that share one
implementation (the UTXO, EVM, Substrate and Cosmos SDK networks) share one
section, which names where each differs. A test network works as its mainnet
does, bound to its own network, and never stakes; where it differs otherwise,
its mainnet's section says so.

## Overview

A dash is a capability the network does not offer. Payment codes are the
format a receiving wallet's code is written in and a scanned one is read in;
elsewhere a code is the address alone.

| Network | Test networks | Tokens | Multisig | Staking | Memo | Signs messages | Payment code |
|---|---|---|---|---|---|---|---|
| [Bitcoin](#bitcoin) | Testnet 3, Testnet 4, Signet | Runes, BRC-20 (held only), Ordinals inscriptions | P2WSH | [Babylon](#bitcoin-staking) | OP_RETURN text | P2PKH; BIP-322 | `bitcoin:` |
| [Litecoin](#litecoin) | Testnet | — | P2WSH | — | — | P2PKH | `litecoin:` |
| [Bitcoin Cash](#bitcoin-cash) | Testnet 3 | — | P2SH | — | — | P2PKH | `bitcoincash:` |
| [BSV](#bsv) | Testnet | — | — | — | — | P2PKH | — |
| [Bitcoin Gold](#bitcoin-gold) | — | — | — | — | — | P2PKH | — |
| [Dogecoin](#dogecoin) | Testnet | — | P2SH | — | — | P2PKH | `dogecoin:` |
| [Dash](#dash) | Testnet | — | — | — | — | P2PKH | `dash:` |
| [Peercoin](#peercoin) | Testnet | — | — | — | — | P2PKH | `peercoin:` |
| [Qtum](#qtum) | — | — | — | — | — | — | `qtum:` |
| [Fractal Bitcoin](#fractal-bitcoin) | — | Runes, BRC-20 (held only), Ordinals inscriptions | — | — | — | — | — |
| [eCash](#ecash) | — | — | — | — | — | — | `ecash:` |
| [DigiByte](#digibyte) | — | — | — | — | — | — | `digibyte:` |
| [Zcash](#zcash) | Testnet | — | — | — | shielded memo | — | ZIP-321 |
| [Decred](#decred) | Testnet 3 | — | — | — | — | — | — |
| [Kaspa](#kaspa) | Testnet 10 | — | — | — | — | Schnorr | — |
| [Monero](#monero) | Stagenet | — | — | — | — | `SigV2` | `monero:` |
| [EVM networks](#evm-networks) (41) | 18 | ERC-20; ERC-721, ERC-1155 | Safe | — | — | EIP-191 | EIP-681 |
| [Solana](#solana) | Devnet | SPL, Token-2022 | — | stake accounts | — | `signMessage` | Solana Pay |
| [Tron](#tron) | Nile | TRC-10, TRC-20 | permissions | — | — | TIP-191 | — |
| [XRP Ledger](#xrp-ledger) | Testnet | trust lines | signer list | — | destination tag | — | `ripple:` |
| [Stellar](#stellar) | Testnet | credit assets | signers | — | text or ID memo | SEP-53 | SEP-7 |
| [Cardano](#cardano) | Preprod | native assets; CIP-25, CIP-68 NFTs | native script | pool and DRep | CIP-20 message | CIP-8 | — |
| [Sui](#sui) | Testnet | `Coin<T>` | `MultiSig` | system staking | — | personal message | — |
| [Aptos](#aptos) | Testnet | coins, fungible assets | `MultiKey` | delegation pools | — | — | — |
| [TON](#ton) | Testnet | jettons | multisig v2 | — | comment | — | `ton://transfer` |
| [NEAR](#near) | Testnet | NEP-141 | — | staking pools | — | — | — |
| [Internet Computer](#internet-computer) | — | — | — | NNS neurons | — | — | — |
| [Polkadot Asset Hub](#substrate-networks) | Westend Asset Hub | `Assets` pallet | `pallet-multisig` | nomination pools | — | `signRaw` | — |
| [Kusama Asset Hub](#substrate-networks) | — | — | — | — | — | `signRaw` | — |
| [Astar](#substrate-networks) | — | — | — | — | — | `signRaw` | — |
| [Bittensor](#substrate-networks) | — | — | `pallet-multisig` | — | — | `signRaw` | — |
| [Cosmos SDK networks](#cosmos-sdk-networks) (13) | 3 | — | — | — | memo | — | — |
| [Algorand](#algorand) | TestNet | — | — | — | — | — | — |
| [VeChainThor](#vechainthor) | Testnet | VIP-180 | — | — | — | — | — |
| [Filecoin](#filecoin) | Calibration | — | — | — | — | — | — |
| [Tezos](#tezos) | Shadownet | — | — | — | — | — | — |
| [Starknet](#starknet) | Sepolia | ERC-20 | — | — | — | — | — |
| [Hedera](#hedera) | Testnet | — | — | — | memo | — | — |

## Rules every network shares

### Phrases and keys

Each network restores the phrase formats its own wallets write and creates in
one every wallet for it restores: BIP-39, except on Monero, TON and Algorand,
whose sections say what they read. A phrase wallet derives along one of its
network's derivation profiles at an account index, or a custom path; each
network's section names its profiles. Every profile is checked at two accounts
against independent implementations. A BIP-39 phrase takes a derivation
passphrase, and a TON mnemonic takes it as its password; Monero's seeds and
Algorand's 25-word mnemonic take none, and neither does a mnemonic created on
TON. The setup descriptor offers the passphrase, and the custom HMAC key on
the networks whose sections name one, only on the phrase methods that read it.

Raw private-key import covers every network. A key is 64 hex digits: an
Ed25519 chain's 32-byte seed, a Substrate chain's sr25519 seed, a secp256k1
chain's validated scalar or Monero's spend key; Cardano reads its extended key
instead and Starknet its Stark key. Where a network's wallets
export another encoding Spectra also reads, its section names it; elsewhere,
Tron, TON, the XRP Ledger and the Internet Computer among them, a key is hex
alone. A keypair whose public half is not its secret's is refused.

Every network can be watched from an address, on its mainnet and test
networks; Monero is watched from its view key instead, and a Zcash account
from its unified full viewing key as well. A watched wallet cannot sign.

### Memos and destination tags

For a recipient that shares one account among many, such as an exchange's
deposit address, a payment on the XRP Ledger, Stellar, TON, a Cosmos SDK
network, Hedera, Cardano or Bitcoin carries its network's tag, memo or comment; each
section gives its form and limit. It is reviewed with the transaction and bound
into its review digest. A scanned code's tag or memo comes with its address
(XRP's `dt`, SEP-7's `memo`, a `ton://transfer` code's `text`, a Cosmos SDK,
Hedera or Cardano code's `memo`); one Spectra cannot send refuses the code: a
TON code's `bin` message body, a Solana Pay code's `reference` or `memo`, an
ARC-26 code's `xnote`, a `monero:` code's `tx_payment_id`. So does a
parameter whose percent-encoding does not decode, which may be the tag the
payee credits the payment by.

### Send review

Every recipient of a send, the first and each further one, passes its network's
address rule before anything is built. Where a network's send prices its own
transaction, the review of the built send states that fee, not the earlier
quote's, and that review's digest is what a signature approves. A signed
transaction that expired without being sent gives back the sequence, nonce or
inputs it held when the next send needs them; one that carries no expiry holds
them. A quote for a recipient the person entered prices the transfer to it
where the recipient changes the cost (Tron, Filecoin, a Cosmos SDK network,
Tezos, VeChainThor's VTHO and a Solana token payment); with none entered, or
one it cannot price, the quote is the costliest transfer, and the build prices
or refuses the recipient. A Cosmos SDK quote prices the memo entered and a
Bitcoin quote the `OP_RETURN` output it adds, none when no memo is entered; a
memo the build would refuse is priced as the longest the network takes. A send
to an address none of the user's wallets has paid warns of a new address: only
a stored send of a non-zero amount of the network's coin or of a listed token
counts as having paid one, not a payment received from the address, a transfer
of nothing to it, nor a transfer an unlisted token's contract records.

A stored transfer is read back only as it was reviewed. Each time one is
read, to show, list, sign or broadcast it, core derives from its prepared
transaction what it pays (the recipient, the amount, the asset or token,
the memo and, where the review states a fee, that the transaction cannot
cost more) and refuses the send if any differs from the review, even when
the review digest was recomputed to match. Where the prepared transaction
holds no recipient or memo (XRP Ledger, Stellar, TON, NEAR), its signer
reads them from the request the review is held to. A Substrate transfer is
not compared so, and a Sui transfer is rebuilt from its request before it
is signed.

### Tokens

A network lists every token protocol it supports in `token_standards`, and each
deployment owns its actual protocol: no caller chooses a protocol from the
first entry of a chain's list. Token precision comes from validated metadata.

A wallet on an EVM network, Solana, Sui, Aptos, NEAR, Tron, TON, the XRP
Ledger, Stellar, Cardano, Bitcoin or Fractal Bitcoin lists every token its address holds, read from the
network's endpoints that list holdings, each marked as Known Tokens tracking it
or not. An untracked token carries no name: its on-chain symbol is whoever
deployed it's to write. Adding one adds a custom token under the protocol and
places the network reports. With no such endpoint configured the list is
refused, never answered empty.

Each built-in token deployment is named by its issuer or by the bridge that
mints it, and passes fixed-block chain reads; [audits/tokens](../audits/tokens/README.md)
holds the sources. A custom token can be added on any network that hosts
tokens.

### Messages

A wallet signs a plain-text message to prove its address in its network's own
scheme, the one the overview names, and checks such a signature. Every scheme
binds the text to its purpose, so a signature over a message cannot authorize
a transaction: a Solana message that reads as a transaction is refused, and
EIP-712 typed data, which can authorize a token permit, is refused on EVM
networks rather than signed as text. So is a message of exactly 32 bytes
on EVM networks: its EIP-191 digest is the one a Safe checks, with `v`
raised by four, as an owner's signature of the transaction whose hash those
bytes are. A message is signed as text and never hex-decoded, so a hash's
`0x` text is no such signature. A network the overview gives no scheme
signs none: Aptos, NEAR and TON among them, whose message formats bind a dApp's
domain and nonce.

### Multisig accounts

A multisig account is one wallet whose spends several signers sign. Core owns
each network's scheme: it reads the policy from the network or derives the
account from it, shows the signers with their weights and thresholds, and keeps
each spend as a session (`multisig_sessions`) that survives a restart. Every
session has a review digest a signature names; every signature is verified
before it counts; what the network holds (inputs, nonces, sequences, signer
sets, deadlines) is read again before a signature and before a submission; and
data read from another signer or coordinator is decoded and encoded again,
refused unless it comes out byte for byte the same. Signatures travel between
signers as data in the network's own form, except on TON, where each approval
is a message on chain and only the order passes between signers: no
coordination service is used.

The overview names each network's scheme, and its section the details. No
network sets up or changes a signer set. No session built here spends tokens;
a Tron or Safe session read from another signer may.

### Staking

The Solana, Sui, Aptos, NEAR, Polkadot, Internet Computer and Cardano mainnets,
and Bitcoin through Babylon, expose owned live positions and real transaction preparation, signing and
explicit broadcast. Core derives each action from current ownership, stake and
unlock state. Watch-only wallets cannot sign. Unknown yield or reward amounts
remain unknown. Reviews include exact amounts, fees or fee budgets. Artifacts,
signed payloads and execution receipts survive a restart; late UI reads cannot
switch wallet identity or overwrite a newer review. Staking history
distinguishes stake, unstake, withdraw, reward claims and vote delegation.

### History and confirmation

Indexed native and token history use bounded provider pages. Exhaustion follows
the raw provider page, including pages that contain no matching transfers.
Continuation is persisted after the transaction merge; a restart can repeat a
page safely but cannot skip it. A failed refresh retains the old continuation;
a successful refresh starts at the newest page while keeping older saved rows.
Provider failures are reported; they do not produce an empty successful
history.

Submitted transfers have confirmation polling. Account chains read the exact
transaction's execution result, including failed transactions omitted by
transfer history; the UTXO networks read their transaction status. Manual
status checks bypass background poll backoff. No age, provider failure or node
acceptance alone proves success or failure. Official SDK fixtures and loopback
CLI checks exercise signing, reopen, uncertain submission, final outcomes and
refusal paths without sending real funds.

### Endpoints

Only verified keyless public endpoints are built in; failed providers are not
kept as fallbacks. A network whose section names no built-in provider for a
read needs a custom endpoint of a supported API before that read; without one
the read is refused with a sentence that says to add one, which a front end
does not word as a failure to reach the network.

Every endpoint is asked its network through its API's own client wherever the
API can say (an EVM chain id, a genesis or identity block, a Cosmos block's
chain id, a network passphrase and the like), once per process and before
anything else is sent to it: the first time a read, a send's build or a
broadcast would go there. An endpoint that names another network takes part in
nothing for the rest of the process, and a request with no other endpoint is
refused as on the wrong network. One that does not answer the question is left
out of that request and asked again by the next. A request waits for an
endpoint's answer only until another endpoint has given one. The health probe
asks afresh each time it runs. Blockscout and Routescan, TronGrid, NearBlocks,
FastNEAR, Filfox, the IC replica, Insight, Kaspa's REST API, WhatsOnChain, the
BCH REST API, and the indexers of Bitcoin Cash, Bitcoin Gold, Dash and Dogecoin
cannot be asked: they are read from unasked, as the health probe reports them,
and a broadcast goes through such an endpoint only when it is built in.
[audits/endpoints](../audits/endpoints/README.md) records every built-in
endpoint's network and each capability it claims.

## UTXO networks

Bitcoin, Litecoin, Bitcoin Cash, BSV, Bitcoin Gold, Dogecoin, Dash, Peercoin,
Qtum, Fractal Bitcoin, eCash, DigiByte, Zcash (its transparent funds), Decred
and Kaspa, and their test networks, share what this part says first; each
network's own rules follow. Cardano and Monero have sections of their own.

**Accounts.** A phrase wallet is a BIP-44 account. It stores the account's
public key, so a gap scan (twenty unused addresses past the last used one, on
the receive and the change branch) and a fresh receive address need no
password. The scan runs once on its own before a restored or watched account's
balance or history is first read, and again on request; what it finds is
stored. A branch that has not found its twenty unused addresses by index 999
fails the scan. A phrase is imported only at a path its profile's account
names: a path no account of the network's profiles holds is refused. A private
key or a watched address is the account's one address.

**Account public keys.** An account public key is watched as one wallet, in the
encodings its network's wallets write (`Chain::account_key_versions`, in the
table below), only at an account's depth: a test network's key is refused on
its mainnet. Bitcoin's three test networks and Peercoin's read the same `tpub`,
`upub` and `vpub`. No encoding names a Taproot account, so an `xpub` is read as
a P2PKH account. On Bitcoin, Litecoin, Bitcoin Cash, Dogecoin and their test
networks an account is also watched from an output descriptor of one key with
its origin, `pkh`, `sh(wpkh)`, `wpkh` or `tr` over `/<0;1>/*` or `/0/*`, of a
script its network's wallets pay (a checksum, when given, must match); the
wallet keeps it with `h` steps, `<0;1>` and a checksum. A Taproot phrase
wallet exports its account key as such a `tr` descriptor.

**Private keys.** Besides 64 hex digits, every network here but Decred and
Kaspa reads compressed WIF with its own version byte. A WIF for another network
and an uncompressed WIF are refused: an uncompressed key owns a different P2PKH
address than the compressed key Spectra signs with.

**Messages.** Bitcoin, Litecoin, Bitcoin Cash, BSV, Bitcoin Gold, Dogecoin,
Dash and Peercoin sign with `signmessage` from a P2PKH address, under each
network's own magic; Bitcoin also signs BIP-322 and Kaspa its own scheme, as
their sections say. Qtum, Fractal Bitcoin, eCash, DigiByte, Zcash and Decred
sign none.

**Balances and history.** The balance and history sum every address the account
is known to hold, each read from the network's own indexer (in the table
below). The coin listing, address by address with confirmations, covers the
networks whose indexer counts them, all but Decred and Kaspa.

**Sends.** A send spends the largest confirmed outputs it needs (on Litecoin,
every confirmed output), across addresses, each signed with its own address's key derived along its stored
path, and returns change to the wallet's own address; an output gone or changed
after review is refused at signing. A transaction on Bitcoin's format (Bitcoin,
Qtum, Fractal Bitcoin, DigiByte) is version 2 with every input signalling
replace-by-fee; Bitcoin offers the fee bumps its section names. Where a signature would not commit to an
output's amount — a P2PKH or P2SH output under Bitcoin's legacy signature hash
on Bitcoin, Litecoin, Fractal Bitcoin and DigiByte, every output on Dogecoin,
Dash, Peercoin and Decred — and on Qtum, the output is read from its
transaction, whose bytes must hash to its txid (Decred's prefix under
BLAKE-256), and an amount the indexer lists that the transaction does not pay
is refused before a build and again at signing; an output whose transaction
pays another script than its address's is not spent. A native witness output
and every output under a fork id (Bitcoin Cash, BSV, Bitcoin Gold, eCash),
ZIP-244 (Zcash) or Kaspa's signature hash, which commit the amounts they spend,
take the indexer's listing.

**Indexer identity.** An Esplora, Blockbook, Blockcypher, Chronik or UniSat
indexer on Bitcoin and its test networks, Litecoin, Qtum, Fractal Bitcoin,
eCash, DigiByte or Zcash is sent nothing until it names its network's identity
block: its genesis, or a later block where networks share one (block 1 on
Bitcoin and Fractal Bitcoin, block 896,800 on eCash). A Peercoin Blockbook is
checked by its coin name, decimals and backend chain. Every other indexer here
cannot be asked (see [Endpoints](#endpoints)), so a send or a multisig
submission goes only through a built-in one.

**Fees and dust.** Each network prices a send by its own rule for the
transaction's size, never below its static fee. Bitcoin reads its indexer's
6-block estimate (the next target above when it has none for six blocks, and 10
sat/vB when an Esplora lists no target; a failed read fails the send) and
Litecoin its 3-block one (1 sat/vB when the read fails), each rounded up to a
whole sat/vB; a reviewed rate can be given instead. A rate above 10,000 per
virtual byte, the ceiling Bitcoin Core itself sends under, is refused from
either source, as is any fee that comes to more over the size it was priced at,
whether set by a rate, a reviewed fee or a child's package; change below the
dust threshold that joins the fee is not counted. A recipient amount below the
network's dust threshold is refused, and change below it joins the fee. A spend
is priced with a change output whether or not its change stands, and a quote's
maximum is the balance less the fee of spending every coin so, with a Bitcoin
memo's `OP_RETURN` output when one is entered: a send of the maximum spends
every coin and leaves no change.

| Network | Built-in indexers | Account keys | Fee | Dust |
|---|---|---|---|---|
| Bitcoin | Esplora, Blockcypher | `xpub`, `ypub`, `zpub` | the indexer's sat/vB rate over the virtual size | 546 sat |
| Litecoin | Esplora, Blockbook, Blockcypher | `Ltub`, `Mtub`, `zpub` | the indexer's sat/vB rate over the virtual size | by script, at 30,000 litoshis per kvB: 5,460 P2PKH, 5,400 P2SH, 2,940 P2WPKH, 3,300 P2WSH, P2TR and a peg-in |
| Bitcoin Cash | Blockbook, BCH REST v2 | `xpub` | 2,000 sat per started kilobyte | 546 sat |
| BSV | WhatsOnChain | `xpub` | 1,000 sat per started kilobyte | 546 sat |
| Bitcoin Gold | Blockbook | `xpub` | 1,000 sat per started kilobyte | 546 sat |
| Dogecoin | Blockbook, Blockcypher | `dgub` | 0.01 DOGE per started kilobyte | 0.01 DOGE |
| Dash | Blockbook, Blockcypher | `xpub`, `drkp` | 2,000 duffs per started kilobyte | 546 duffs |
| Peercoin | Blockbook | `xpub`, `ypub`, `zpub` | 0.01 PPC per kB, at least 0.001 PPC | 0.01 PPC |
| Qtum | Blockbook | `xpub`, `ypub`, `zpub` | Qtum Core's 400 sat/vB | 72,800 sat |
| Fractal Bitcoin | UniSat Open API, Esplora | `xpub`, `ypub`, `zpub` | the indexer's sat/vB rate, at least 1 | 546 sat |
| eCash | Chronik | `xpub` | 1,000 sat per started kilobyte | 546 sat |
| DigiByte | Esplora, Blockbook | `xpub`, `ypub`, `zpub` | the indexer's sat/vB rate, at least 100 | 5,460 sat |
| Zcash | Blockbook | `xpub` | ZIP-317: 5,000 zatoshis per logical action, at least two | 546 zatoshis |
| Decred | Insight | `dpub` | at least dcrd's 10 atoms a byte | 6,030 atoms |
| Kaspa | Kaspa's REST API | `kpub` | at least the transaction's mass | 1,000 sompi |

A test network reads its own account-key versions (`tpub`, `upub`, `vpub`;
Litecoin testnet also `ttub`, Decred's its own `tpub`, Kaspa testnet `ktub`).
The Bitcoin Cash, Dogecoin, Dash and Decred test networks have no built-in
indexer, and one configured for them cannot be asked its network: it serves
reads, and every send and multisig submission there is refused. Zcash testnet's
transparent funds need a configured Blockbook, and Litecoin testnet's a
configured Esplora: its built-in endpoints are peer-to-peer nodes, which serve
only its MWEB history. No keyless provider of an API core reads served any of
these six test networks on 2026-12-11
([audit](../audits/endpoints/notes.md#six-utxo-test-networks-without-an-indexer-2026-12-11)).

**Multisig.** Bitcoin and Litecoin hold P2WSH `sortedmulti` accounts and
Bitcoin Cash and Dogecoin P2SH `sortedmulti` ones, each with its test networks.
The account's addresses are derived per index (BIP-67 sorted keys), so
discovery, the balance, history and receive rotation are an account's; a spend
uses its largest confirmed outputs not held by another open session, returns
change to its next change address, and signs only after the indexer confirms
each input unspent and of the amount reviewed. A cosigner signs with its phrase
added to the account wallet. Descriptor keys are `xpub` on a mainnet and `tpub`
on a test network, Litecoin's included, and the threshold may be 1. A P2WSH
spend pays the indexer's rate and a P2SH one the static fee per started
kilobyte, unless a rate is given, never above the ceiling an ordinary send's
rate is held to. An output of a session read from another
signer counts as the account's change only at an index discovery reads, the
next unused one on its branch and the nineteen after it; one further along
is shown as a payment. P2SH-wrapped, Taproot and non-sorted
multisig, and multisig on the other UTXO networks, are not offered.

### Bitcoin

**Keys.** Native SegWit `m/84'/0'/{account}'/0/0` (default), legacy
`m/44'/0'/…`, nested SegWit `m/49'/0'/…` and Taproot `m/86'/0'/…`; the test
networks the same at coin type 1.

**Messages.** Signed with `signmessage` from a P2PKH address and with a BIP-322
simple signature from a native SegWit, nested SegWit or Taproot address.

**Multisig.** A `wsh(sortedmulti(k, …))` descriptor (`<0;1>` or `/0/*` keys
with origins), up to 20 keys; a spend is a PSBT (BIP-174), finalized and
broadcast.

**Inscriptions and runes.** An output can carry Ordinals inscriptions and runes
beside its coin, which a plain spend hands to its recipient or the fee. A send
on Bitcoin, its test networks and Fractal Bitcoin spends only the outputs
UniSat's Open API (the `ordinals` capability) lists as carrying nothing else;
with no such endpoint enabled it is refused. The coins page says what each
coin carries: its inscriptions, other assets, or nothing the indexer lists.

**Coins.** A coin can be frozen, which keeps it out of every send until it is
thawed. A send can name the coins it spends, which are spent exactly (a frozen
or spent one is refused), pay further recipients after the first, carry a text
memo as an `OP_RETURN` output of at most 80 bytes, and take a fee rate in
sat/vB; the review shows the exact fee and what leaves the wallet.

**Fee bumps.** A pending send Spectra signed can be sped up or cancelled by a
replacement (BIP-125) that spends all its inputs again, adding confirmed coins
when its change cannot pay, and evicts the replaced send and every unconfirmed
transaction spending it, which an Esplora indexer lists (with only a
BlockCypher endpoint the bump is refused) together with the wallet's own
pending sends that spend it. It pays at least all their fees and 1 sat/vB of
its own size more, a higher rate than the replaced send's own, and, per weight
unit, the rate of the evicted set that pays the most among those holding every
evicted transaction their members spend, which Bitcoin Core 31's feerate
diagram asks of a replacement heavier than that set. What it evicts is read
again before it is signed and before its first broadcast, and it is refused
when its fee no longer pays for that, when it would evict more than 100
transactions or when one of them is confirmed. A speed-up pays the same
recipients; a cancel returns everything to the wallet and can only be cancelled
again. The replaced send is recorded as failed, replaced by the new one, and
each pending send of the wallet's that spends it, directly or through another,
as failed, evicted by the new one. An unconfirmed output paying the wallet can
be spent by a child (CPFP) whose fee lifts the parent and child together to the
rate given. An inscription's or a rune's send is not replaced.

**Silent payments.** A send pays an `sp1…` address (BIP-352), `tsp1…` on the
test networks: the output's key is derived at signing from every input and the
address's keys, and the review binds the address. Receiving at one is not
offered (it needs a scanning index), nor paying one from a multisig PSBT.

**Inscriptions as NFTs.** A wallet on Bitcoin, its test networks or Fractal
Bitcoin lists the inscriptions its addresses' outputs hold as NFTs, each its
id and number. Sending one spends the output holding it first and pays that
output's whole value to the recipient first, so the inscribed satoshi lands
there; the fee comes from plain coins. An output holding a second inscription
or a rune, or not yet confirmed, is refused, and signing checks again that the
inscription is where it was. So is an output holding less than the network
relays to the recipient's kind of address, by Bitcoin Core's dust rule: 294
satoshis to P2WPKH, 330 to P2WSH and Taproot, 540 to P2SH, 546 to P2PKH. Creating inscriptions is not offered.

**Runes and BRC-20.** A wallet's runes (identified `<block>:<tx>`) and BRC-20
tokens (by ticker, matched without case) are read from UniSat's Open API, each
summed over every address the wallet holds; a listing the indexer pages only
part of is refused. Their places are the indexer's: a rune's divisibility, a
BRC-20 token's decimals. A rune's send spends the wallet's confirmed outputs
holding it, largest first, never one that also holds an inscription or is
frozen, and the fee from plain coins. It pays the recipient 546 sat and the
wallet 546 sat, then an `OP_RETURN OP_13` runestone whose edict moves the
amount to the recipient and whose pointer returns every other rune those
outputs hold to the wallet's output. It carries no memo, coin choice or
further recipient, pays no silent payment address and is not replaced. A
BRC-20 token moves only by inscribing a transfer first, which Spectra does
not, so its send is refused.

**dApps.** A phrase wallet that is not a multisig account connects to
Bitcoin dApps, on Bitcoin and its test networks, through the providers they
call. The front ends inject core's provider for the wallet's network
(`dapp_provider_script`) into each https page's main frame: Sats Connect's
`BitcoinProvider.request` as `window.SpectraProviders.BitcoinProvider`,
listed in `window.btc_providers` and set as `window.BitcoinProvider` where no
other wallet set it, and Babylon's `window.btcwallet`. Each call goes to core
with the page's origin, as on [Cardano](#cardano-dapps): a page reads nothing
until the user connects its origin, the connection is core's per wallet and
origin, and the browser does not open while Tor is on. Errors are JSON-RPC's:
`-32002` for a page not connected, `-32000` when the user declines, `-32601`
for a method not offered.

| Call | Answer |
| --- | --- |
| `wallet_connect`, `getAccounts`, `getAddresses`; `btcwallet.connectWallet` | The wallet's own address, its public key and its script type, once the user approves connecting the origin; the address serves as payment and ordinals address alike |
| `wallet_getAccount`, `wallet_getNetwork`, `getInfo`; `btcwallet.getAddress`, `getPublicKeyHex`, `getNetwork` | The same, read |
| `getBalance` | The own address's confirmed, unconfirmed and total sats |
| `ord_getInscriptions`; `btcwallet.getInscriptions` | The inscriptions on the own address, refused where the Ordinals indexer pages only part of them |
| `signMessage`; `btcwallet.signMessage` | A signature from one of the wallet's addresses, in the scheme it signs ([Messages](#bitcoin)), after the user approves it; a protocol the address does not sign is refused |
| `signPsbt`; `btcwallet.signPsbt`, `signPsbts` | The PSBT, its wallet inputs signed, after the user approves its review: finalized where asked (Babylon's default) and broadcast where asked (Sats Connect's `broadcast`) |
| `wallet_disconnect`, `wallet_renouncePermissions` | The origin disconnected |

A PSBT, hex or base64, of up to 100 inputs is judged by the outputs its inputs
spend as the network gives them, each read from its transaction; a PSBT that
states another amount or script for one is refused. The wallet signs the
inputs the page names, each of which must pay one of its addresses, or, named
none, every input that does; each must be a coin the Ordinals indexer lists as
plain, so no inscription or rune leaves unreviewed. A signature hashes every
output: `SIGHASH_ALL`, Taproot's default or `ALL|ANYONECANPAY`;
`SIGHASH_NONE`, `SIGHASH_SINGLE`, a Taproot script path and an input already
finalized are refused. Its review is the wallet's BTC change, the fee, each
output to a script that is not the wallet's (an `OP_RETURN` output's data,
and whether it is a runestone), how many inputs the wallet signs and leaves,
whether others may add inputs, and whether it is finalized and broadcast. A
broadcast is refused while an input the wallet does not sign is unsigned. The
user approves a digest of the request and its review, and core reviews the
request again before signing. Signing matches bitcoinjs-lib for P2WPKH,
nested P2WPKH, P2PKH and Taproot key-path inputs.

**Test networks.** Testnet 3, Testnet 4 and Signet, each with its own Esplora
and UniSat Open API.

### Bitcoin staking

A single-key native SegWit or Taproot wallet on Bitcoin stakes through
Babylon's phase 2: the bitcoin stays on Bitcoin, locked to the wallet's key,
and a finality provider of Babylon Genesis stakes with it. A legacy or nested
SegWit address does not stake, since its signatures are part of its
transaction's id and the transaction Babylon registered would not be the one
that confirms.

**Stakes.** A stake names one finality provider from Babylon's active set ten
blocks back, those with voting power and neither jailed, slashed nor removed,
the most powerful first. Its amount lies between the minimum and maximum of
the parameters version Babylon names at its Bitcoin tip, and it runs for the
longest staking time they allow. It spends only plain coins, as a send does,
at the fee rate a send pays by default, with change to the wallet's address.
While those parameters name an allow list that has not expired, a stake is
refused.

The stake pays a Taproot output under BIP-341's unspendable internal key with
three leaves: a timelock the wallet's key alone spends once the staking time
has passed, an unbonding path that also needs a quorum of the covenant
committee, and a slashing path that needs the finality provider and that
quorum. Babylon Genesis registers it before Bitcoin sees it:
`MsgCreateBTCDelegation` carries the staking transaction, the unbonding
transaction, both slashing transactions with the wallet's signatures over them,
and a BIP-322 proof of possession binding the Bitcoin key to a Babylon Genesis
address. That address is one of the user's own Babylon Genesis wallets, chosen
for the stake: it signs the registration, pays its fee in BABY (the gas a
node's simulation of the registration uses, with two fifths more but no more
than the 10,000,000 a node's mempool admits, at the network's gas price; a
simulation of more than 10,000,000 gas is refused) and receives the stake's
rewards. Signing opens both wallets, each with its own password; the review
shows the staking and unbonding times, the unbonding fee, the slashing rate,
the registering address and the registration's fee.

**Broadcast.** A stake's first broadcast sends its registration to Babylon
Genesis and goes no further; once Babylon's covenant committee has signed the
stake, a later broadcast sends Bitcoin the very transaction Babylon
registered. Before signing, the parameters, the provider's place in the
active set, the registering account's number and sequence and its BABY
balance are read again. A registering wallet that sends another transaction
before the registration lands leaves the stake unable to register, and its
broadcast fails.

**Positions.** A position is a delegation Babylon holds for the wallet's key,
looked up from the stakes the wallet signed and its twenty newest outgoing
Bitcoin transactions, so a restored wallet finds its stakes once its history
is read. It is activating until Bitcoin confirms the stake and Babylon marks
it active, and then offers unbonding. An unbonding sends the unbonding
transaction Babylon registered, paying the parameters' unbonding fee, with the
committee's signatures Babylon holds and the wallet's; it is refused until a
quorum of the committee has signed it. The bitcoin becomes withdrawable once
its lock has passed: the unbonding time after the unbonding transaction
confirms, the staking time after the stake confirms, or the unbonding time
after a slashing transaction leaves its change. A withdrawal spends that
output through its timelock path to the wallet's address at the default fee
rate.

Scripts, the staking, unbonding, slashing and withdrawal transactions, the
wallet's signatures and the registration are checked byte for byte against
btc-staking-ts 2.8.6, and a native SegWit proof of possession against
bip322-js; a Taproot one, which bip322-js signs with auxiliary randomness, is
checked as a valid BIP-322 signature by the same key. A delegation read from
Babylon Genesis rebuilds into the same transactions, and its committee's
signatures verify against them.

**Not offered.** Claiming the BABY rewards, staking to more than one finality
provider or for a shorter time, and staking through Babylon's dApp, whose
`window.btcwallet` signs no script path ([dApps](#bitcoin)).

### Litecoin

**Keys.** Legacy `m/44'/2'/{account}'/0/0` (default), native SegWit
`m/84'/2'/…` and nested SegWit `m/49'/2'/…`; the test network the same at coin
type 1.

**Addresses.** A recipient may be `L…`, `M…` or the older `3…`, or `ltc1`
SegWit of version 0 or 1 (Taproot); an account spends version 0 alone.

**Sends.** A transparent send spends every confirmed output, in a version-1
transaction that does not signal replace-by-fee.

**Messages.** Signed with `signmessage` from a P2PKH address; a SegWit address
signs none.

**Multisig.** P2WSH `sortedmulti` as on [Bitcoin](#bitcoin); a PSBT refuses an
MWEB recipient.

#### Litecoin MWEB funds

A Litecoin wallet restored from its phrase holds the phrase's MWEB funds,
whatever path its transparent address is at: the scan key is the BIP-32 key at
`m/1000'/0'` of its seed and the spend key the one at `m/1000'/1'`, where Cake
Wallet and mwebd derive them, so a phrase restored here finds what it received
there. One wallet per phrase and network holds them; the first to sync claims
them, and a second wallet of the same phrase is refused. A key, a watched
address or another network's wallet has none. The wallet receives at its
stealth address 2 (`ltcmweb1…`, `tmweb1…` on testnet); address 0 takes change
and address 1 peg-ins, as Litecoin Core keeps them, and a scan recognizes the
first 1,000. An MWEB address is a Litecoin address for the send screen and the
address book, and never a wallet's own: a watch import refuses one, as nothing
public shows what it holds.

| What | How |
| --- | --- |
| Anchor | The block the wallet's indexer names as its tip; a Litecoin node's headers after it are checked, each by scrypt proof of work and Litecoin's retarget, the retarget window's first time read the same way |
| Scan | Over the peer-to-peer protocol (`NODE_MWEB_LIGHT_CLIENT`): the node's tip's MWEB header, proved through the block's HogEx by its merkle root; the leafset, proved by the header's leafset root; pages of 4,096 unspent outputs, proved into the output root; eight pages a batch, each kept, so a cancelled scan resumes |
| Recognition | Each output's view tag, then its key exchange with the scan key, on the device; the scan key and what it finds stay there, the cache encrypted under a key derived from it |
| Balance | Unspent outputs, less what a signed payment spends, with what broadcast payments return to the wallet; added to the wallet's LTC holding |
| History | Outputs received at addresses the wallet gives out, dated by the scan that found them; payments this device sent, confirmed once their inputs are spent; peg-ins as `shield` |
| Fees | 100 litoshis per unit of MWEB weight (3 a kernel, 18 an output, a peg-out's script a unit per 42 bytes), as Litecoin Core weighs them; a peg-out's canonical bytes at 10,000 litoshis per kB |
| Signing | Inputs, outputs with their range proofs, and the kernel, made on the device from the seed; the transaction checked as a node checks one before it is stored |
| Broadcast | The wallet's Litecoin indexers |

A payment out of MWEB funds spends the largest outputs first and pays an MWEB
address inside MWEB, or any other Litecoin address by a peg-out whose amount
and script the kernel names; its change goes to address 0, unless what is left
would not pay for its own output, when it joins the fee. Litecoin Core relays
at most 1,000 inputs in one transaction. Moving transparent LTC into MWEB is a
peg-in to address 1: a canonical transaction from the wallet's transparent
outputs pays the script its kernel makes, the amount and the kernel's fee, with
the canonical fee beside it; a send from transparent funds to any MWEB address
is the same peg-in to that address. Litecoin Core's relay rules are the
builder's: a peg-in kernel is the one its canonical output names, a transaction
with a canonical part has no other kernel, and every output, peg-in and peg-out
alike, clears the dust threshold. What is reviewed is the inputs, the
recipient, the amount, the change and the fee; signing finds each input among
the wallet's unspent outputs again and refuses a review that does not balance.

A light client reads unspent outputs only, so what was received and spent
before a wallet's first scan is not in its history, and a restored wallet's
change and peg-ins are its own outputs, not receipts. Nodes serve leafsets and
outputs only for blocks within ten of their tip, and only 32 such requests at
once, then one every two seconds, across every client they serve: requests from
here keep to that allowance per node, and one left unanswered fails the batch,
which can be run again. A chain that no longer holds the last scan's tip is
scanned again whole; the whole unspent set is a few dozen pages. The node
learns that a light client asked for its tip's outputs, nothing about which are
the wallet's; the indexer learns what the transparent address always told it.
[Dated read-only checks](../audits/endpoints/services.json) of the built-in
nodes record their service bits, heights and the activation blocks.

### Bitcoin Cash

**Keys.** `m/44'/145'/{account}'/0/0` (default) and the older
`m/44'/0'/{account}'/0/0`; the test network has `m/44'/1'/{account}'/0/0`
alone.

**Addresses.** A wallet's address is legacy Base58 (`1…`). A recipient may be
legacy or CashAddr, with or without its `bitcoincash:` or `bchtest:` prefix; a
CashAddr is a 20-byte P2PKH or P2SH, and P2SH32 and token-aware types are
refused.

**Sends.** P2PKH under BIP-143 with `SIGHASH_FORKID` at fork id 0.

**Multisig.** A `sh(sortedmulti(k, …))` descriptor, up to 15 keys; a spend is a
BCHN PSBT (`SIGHASH_ALL|FORKID`). A custom Bitcoin Cash indexer cannot prove
its network (Bitcoin Cash shares Bitcoin's genesis), so a session is submitted
only through a catalog endpoint. Schnorr multisig signatures are not offered.

### BSV

**Keys.** `m/44'/236'/{account}'/0/0`.

**Addresses.** Base58 P2PKH. A P2SH address is refused: since Genesis, BSV's
consensus refuses a transaction with a P2SH output.

**Sends.** P2PKH under BIP-143 with `SIGHASH_FORKID` at fork id 0.

### Bitcoin Gold

**Keys.** `m/44'/156'/{account}'/0/0`.

**Addresses.** An account is P2PKH; a recipient may also be `btg1` SegWit of
version 0.

**Sends.** P2PKH under BIP-143 with `SIGHASH_FORKID` at fork id 79.

### Dogecoin

**Keys.** `m/44'/3'/{account}'/0/0`.

**Addresses.** Base58 P2PKH and P2SH.

**Sends.** P2PKH under the legacy signature hash. Dogecoin Core's dust limit is
0.01 DOGE: below it an output pays that much again in fee, and below a tenth of
it an output is not relayed.

**Multisig.** A `sh(sortedmulti(k, …))` descriptor, up to 15 keys; a spend is
Dogecoin Core's partially signed transaction (legacy digest). A Dogecoin
transaction carries no amounts, so a session read from elsewhere must spend the
account's unspent outputs. A custom Dogecoin indexer cannot prove its network,
so a session is submitted only through a catalog endpoint.

### Dash

**Keys.** `m/44'/5'/{account}'/0/0`.

**Addresses.** Base58 P2PKH and P2SH.

**Sends.** P2PKH under the legacy signature hash.

### Peercoin

**Keys.** Legacy `m/44'/6'/{account}'/0/0` (default), nested SegWit
`m/49'/6'/…`, native SegWit `m/84'/6'/…` and Taproot `m/86'/6'/…`; the test
network the same at coin type 1.

**Addresses.** `P…`, `p…`, and `pc1` (`tpc1` on testnet) SegWit of version 0
or 1.

**Messages.** Signed with `signmessage` from a P2PKH address; a SegWit or
Taproot address signs none.

**Sends.** PPC has six decimal places. An ordinary version-3 transfer keeps the
actual P2PK, P2PKH, SegWit or Taproot script of each output it spends and
derives each signing key from its owned source. A transfer spends confirmed
outputs only; miner and coinstake rewards count in the balance but are not
spent until 500 confirmations (60 on testnet). Recipient and change outputs
follow Peercoin Core's 0.01 PPC wallet minimum; smaller change joins the fee.
The fee reserves the full serialized size, witness bytes included. A send
chooses the largest inputs it needs; the most-sendable amount uses a
deterministic set within the single-transaction money bound and a 100 kB
serialized-size limit. A Blockbook's coin name, precision and backend chain
must match before reads or submission.

**Not offered.** Minting, which needs an online node.

### Qtum

**Keys.** Legacy `m/44'/88'/{account}'/0/0` (default), native SegWit
`m/84'/88'/…` and nested SegWit `m/49'/88'/…`.

**Addresses.** `Q…`, `M…` and version-0 `qc` SegWit; Taproot's activation
there is unconfirmed.

**Sends.** Its Blockbook estimates no fee, so a send pays Qtum Core's minimum
relay rate. A staking reward is spent after 2,000 confirmations; pay-to-pubkey
coinstake outputs are not spent.

**Not offered.** QRC-20 tokens and multisig.

### Fractal Bitcoin

**Keys.** Bitcoin's four profiles at coin type 0, native SegWit the default.

**Addresses.** Bitcoin's, Taproot included. A Bitcoin indexer configured for
Fractal hands a Fractal send no inputs.

**Sends.** Only the outputs UniSat lists as available are spent, so none
carrying an inscription or a rune is.

**Inscriptions, runes and BRC-20.** Inscriptions are listed and sent as NFTs,
runes listed and sent and BRC-20 tokens listed, as on [Bitcoin](#bitcoin).

**Not offered.** Multisig, and Bitcoin's coin choice, memo, fee bumps and
silent payments.

### eCash

**Keys.** `m/44'/1899'/{account}'/0/0` (default) and the older
`m/44'/899'/{account}'/0/0`.

**Addresses.** CashAddr under `ecash:` alone; a legacy or `bitcoincash:` address
is refused.

**Sends.** Bitcoin Cash's digest at fork id 0. A coinbase output is spent after
100 confirmations. An output carrying an eToken is never spent, which would
burn the token, though its XEC counts in the balance.

**Not offered.** eTokens and multisig.

### DigiByte

**Keys.** Bitcoin's four profiles at coin type 20, native SegWit the
default.

**Addresses.** `D…`, `S…` and the older `3…`, and `dgb` SegWit and Taproot.

**Not offered.** Multisig.

### Zcash

**Keys.** `m/44'/133'/{account}'/0/0`, coin type 1 on testnet: a phrase
wallet's transparent address.

**Watch-only.** A unified full viewing key (ZIP-316, `uview1…`, `uviewtest1…`
on testnet) watches its account: the wallet's address and account key are the
transparent part's, and its shielded account is made view-only from the key
at the first sync. The key must hold transparent, Sapling and Orchard parts
and belong to the wallet's network, and takes no address beside it. A phrase
wallet exports its account's key behind its password, and a watched wallet the
key it was given. The phrase added to a watched wallet makes its shielded
account again from the seed, from the same restore height unless one is
given.

**Restore height.** A Zcash wallet restored from a phrase or watched by its
viewing key has one, where its scan for shielded funds starts: typed, near now
for a created wallet (a recent block of each network and librustzcash's target
spacing, 75 seconds and 25 from NU7, less a week), or Sapling's activation, the
first block a ZIP-32 key could receive at. A typed height below Sapling's activation is refused, and so
is one past the lightwalletd server's tip at the first sync.

**Transparent sends.** Spend every address the scan found, and go through a
Blockbook, the one indexer that names the consensus branch: the genesis, the
tip and the next block's branch are checked at build and again at signing. A
transparent send expires when librustzcash would have a shielded one expire,
its branch's default delta past the next block (120 blocks under NU7), and
before a later upgrade activates. A send spends the coins chosen, or else
the largest it needs, and pays further recipients after the first; its fee is
ZIP-317's for the inputs and outputs it has, so it takes no fee rate. A TEX
address (ZIP-320) takes only transparent funds, so the transparent send pays
it, the P2PKH script of its key hash; the transparent send refuses a Sapling or
unified address.

**Payment codes.** A `zcash:` code is ZIP-321, read and written by
librustzcash's `zip321`: a text memo in base64url, and further payments
(`address.1`, `amount.1`, `memo.1`) after the first, each of which needs an
amount. A code with a memo that is not text is refused.

**Test network.** Its shielded funds read a built-in lightwalletd; its
transparent funds need a configured Blockbook.

#### Zcash shielded funds

A Zcash wallet restored from its phrase holds a shielded account: the ZIP-32
account its standard path names (`m/44'/133'/account'/0/0`, coin type 1 on
testnet), so its transparent receiver at index 0 is the wallet's address. A
wallet watched by its viewing key holds that key's account, which scans and
shows what it holds and spends nothing. A wallet added from a private key,
watched by addresses or an account key, or derived along a custom path has
none. A phrase wallet's first shielded sync needs the seed, so the wallet's
password; later batches do not. The account receives at a unified address with Orchard and Sapling
receivers and no transparent one, so the wallet's public address is not tied to
it. librustzcash (`zcash_client_backend`, `zcash_client_sqlite`) does the
protocol work over a wallet database of the account's own beside Spectra's,
holding viewing keys, notes and note commitment trees and never a spending key;
it is deleted with the wallet.

| What | How |
| --- | --- |
| Scan | Compact blocks from a lightwalletd server, from the restore height, a bounded batch per call; each batch is kept, so a cancelled scan resumes |
| Trees | The server's tree state at the restore height, and the completed subtree roots of the Sapling, Orchard and Ironwood trees |
| Memos and spends | Each transaction the scan finds, read whole and decrypted on the device |
| Balance | Spendable and pending shielded ZEC, added to the wallet's ZEC holding; transparent ZEC the account can shield |
| History | Received into the shielded pools, sent out of them, and shielded, one row each; a received or sent row shows the text memo its payment carries (ZIP-302), never a binary or empty one. A TEX payment's hop to the account's own ephemeral address is no row of its own |
| Fees | ZIP-317, as librustzcash's proposal chooses inputs and change |
| Signing | Proofs on the device: Orchard needs no parameters; a Sapling spend or output needs the published Sapling parameters, downloaded once from `download.z.cash` and used only when each file matches its pinned BLAKE2b-512 hash |
| Broadcast | The network's lightwalletd servers |

Shielding moves every transparent output of the wallet into its own shielded
pool, paying no one, from the addresses librustzcash's own gap window tracks;
it is refused below 10,000 zatoshis. A shielded payment pays one or more
unified, Sapling, transparent or TEX addresses, each with a memo of up to 512
bytes for a shielded recipient, in one transaction, or in ZIP-320's two when
one is a TEX address: the first leaves the TEX payments and the second's fee
at a one-time ephemeral transparent address of the account, and the second
spends that alone to pay them. The review lists the first transaction's
recipients in the order given, then the TEX recipients. Both are reviewed and signed as one send, which
the review warns of with the value left at that address. The second is
broadcast only once the server has accepted the first, and a retry skips a
first the server already has. If the second is never mined, the value waits at
the ephemeral address until the second has expired and the wallet's check of
that address, which comes about once a day, sees it still unspent; shielding
then moves it back first, alone, before the wallet's other transparent funds.
Since NU6.3, shielded value and payments to an Orchard receiver land in the
Ironwood pool. A payment to a transparent address spends the Sapling pool first
when it covers the amount, as librustzcash prefers. The proposal is what is
reviewed: its encoding and what it pays, its memo and fee are bound into the
review digest, and signing decodes it against the database again and refuses it
if anything changed. Before signing, the server's consensus branch must be the
one librustzcash gives for the next block; a network past the upgrades this
build knows, NU7 the last, scans but does not sign. Every Zcash address form
is a valid address on its network for
the address book and the send screen. A restored wallet recovers a payment it
sent from the chain with its outgoing viewing key, which gives the receiver the
payment reached, not the whole unified address it was sent to.

A session reads one server that has said it is on the wallet's network, with
Sapling's activation where the network has it; a server on another network is
never read. lightwalletd learns the restore height, which transactions the
wallet reads whole, every transparent address of librustzcash's gap window,
asked about together, and which transactions' status is polled. An ephemeral
address is asked about alone, over a connection of its own, at the random
time librustzcash sets for it about once a day: one at most in a sync, and
only once the scan has caught up, so a server is not shown the ephemeral
addresses together or beside the wallet's others. It still sees where each
request comes from, unless Tor carries it. Every gRPC
connection goes through the same Tor kill switch, SOCKS5 proxy and
loopback-only guard as HTTP. [Dated read-only checks](../audits/endpoints/services.json)
of the built-in servers record their network, branch, trees and subtree roots,
and [a later one](../audits/networks/evidence.json) their branch under NU7 and
the blocks a created wallet's restore height is estimated from.

### Decred

**Keys.** `m/44'/42'/{account}'/0/0`, coin type 1 on testnet.

**Addresses.** A send pays the script its recipient names on the wallet's own
network: a secp256k1 pubkey hash (`Ds…`, `Ts…`) or a script hash (`Dc…`,
`Tc…`). Decred's pay-to-pubkey (`Dk…`), Ed25519 (`De…`) and Schnorr (`DS…`)
pubkey-hash addresses, and every address of the other network, are refused
before an input is read.

### Kaspa

**Keys.** `m/44'/111111'/{account}'/0/0`, on mainnet and testnet.

**Addresses.** A wallet's address is a Schnorr P2PK one (version 0). A
recipient may be a Schnorr P2PK, an ECDSA P2PK (version 1) or a P2SH (version
8) address of the wallet's own network.

**Sends.** Kaspa's version-0 transaction of Schnorr P2PK inputs. A coinbase
output is not spent, since the indexer does not say when it matures. A spend
keeps within the 100,000-gram standard limit on its KIP-9 storage mass, which
charges an output small beside the coins it spends: selection takes more coins
while the mass is over the limit, and a send no selection fits, such as less
than a tenth of a kaspa from a large coin, is refused. The fee is a sompi a
gram of rusty-kaspa's compute mass, counted over its estimated serialized
size (94 bytes, 118 an input and 52 an output), never below the static fee.

**Messages.** Signed from a Schnorr address with BIP-340 over a keyed Blake2b
hash.

## Monero

**Phrases.** Monero reads its 25-word seed in all thirteen Monero wordlists and
the 16-word Polyseed in all ten of its lists; it does not read BIP-39, which
none of its wallets restore. It creates the 25-word seed, which every Monero
wallet restores, or on request an English Polyseed with no features, which
records its birthday but Monero's own CLI and GUI do not read. An encrypted
Polyseed is refused, because Monero imports take no passphrase. Keys derive
without a path, and a path is refused.

**Keys.** A private spend key, 64 hex digits, restores a wallet as
`--generate-from-spend-key` does: the view key is the reduced hash of the spend
key, as wallet2 derives it for every seed. A key at or past the group order,
which wallet2 would reduce first, and the zero key are refused. It takes a
restore height as a phrase does, and upgrades the view-only wallet of its
address in place. A wallet's export is its spend key and its view key, whether
it came from a phrase or a key.

**Restore height.** Fixed at import: typed, from a Polyseed's birthday, for a
created wallet the newest checkpoint this build ships at or before now
(`core/data/monero-checkpoints.json`, monthly heights read off two public
daemons), or the start of the chain. A typed height more than 30 days of
blocks past the estimated tip is refused, and so is a scan from a height above
the chain.

**Daemons.** A daemon must report itself synchronized and on hard fork 16, or
scanning and sending are refused. Mainnet and Stagenet scan locally against
built-in daemons, mainnet's over HTTPS and Stagenet's three over plain HTTP:
no public Stagenet daemon offers a certificate core can verify. A
daemon's fee rate above 240,000,000 piconero per unit of weight, or one that
rounds fees to more than the network's 10,000 piconero, is refused.

**Balances.** An output is spendable once 10 blocks deep and past any timelock
and while no transaction in the daemon's pool spends it, and the balance shown
is what is spendable. Of two outputs to one one-time key, which share a key
image so that only one can ever be spent, the wallet counts one, as wallet2
does: the larger while the one it holds is unspent, else the one it holds. The balance and history are refused until the scan
reaches the chain's tip.

**History.** Each transfer is one row: what it received less what it spent, or
what left net of change and fee, with its block. At the tip a sync also reads
the daemon's pool, and a pool transaction that pays the wallet or spends its
outputs is a pending row, dated when it was first seen, until it is mined. The
chain names no counterparty; a send's row keeps the recipient Spectra recorded.

**Sends.** Up to fifteen recipients and change, in a CLSAG transaction with
Bulletproofs+ and rings of 16. Each recipient is a standard address, subaddress
or integrated address of the wallet's network whose checksum holds, at most one
of them integrated; a featured address is refused. The fee priority is Slow,
Normal (the default), Fast or Fastest: the daemon's rate for wallet2's
`unimportant`, `normal`, `elevated` and `priority`. A send spends from one
account, the one with the most unlocked funds (the lowest of equals), its
outputs largest first, leaving out outputs a signed send already uses, and
returns change to that account's address 0; a send no single account covers, or
one that needs more outputs than one transaction can spend under the relay
rule's size limit, is refused. The preview quotes Normal priority: the most it
offers is what that account's largest outputs hold, as many as one transaction
can spend, less the fee spending them can need with every ring offset as wide
as one can be, since the real ring, which fixes the exact fee, is chosen when
the transaction is built. A send that spends those outputs and would get back
no more than that bound over-reserved pays the remainder to its first recipient
instead, which the review's amount shows. The review states the exact fee and
what leaves the wallet. A build is refused until the scan reaches the tip;
signing scans again first and is refused if the scan is behind or an input was
spent since the review. A sent transaction's payment proof is its key, with its
additional keys where it carries them, and each address it paid with what
`check_tx_key` shows that address received, checked against the signed bytes.

**View-only wallets.** A view-only wallet is a primary address and its private
view key, refused unless the key is the one the address's view key was made
from (a subaddress or an integrated address is refused). It scans with the view
key alone and takes no password, but no key image is known without the spend
key: its balance is what it received, and a spend made elsewhere does not lower
it (`MoneroSyncStatus.spends_known` says so), nor does it record outgoing
transfers. It cannot send. Importing a key image file the wallet's own
software exports (monero-wallet-cli's `export_key_images`, which encrypts it
under the view key and signs it with it) gives it what was spent: each key
image whose signature holds for one of its outputs is kept, the wallet scans
again, and once every output has its key image the balance and history are
complete. A file for another wallet, one that is not a key image file, and an
import into a wallet with its spend key are refused. Importing the wallet's
phrase or spend key upgrades it in place and scans again with the spend key.

**Proofs.** Spectra makes and checks wallet2's proofs, as
monero-wallet-cli's `get_tx_proof`, `get_spend_proof` and `get_reserve_proof`
and their checks do, reading the transactions from the chain's daemon; checks
read the V1 forms too. A payment proof to the wallet's own address or
subaddress (`InProofV2`) is made with the view key; one to another address
(`OutProofV2`) needs the transaction's keys, so only a transaction this device
signed makes one. Either is refused when the transaction paid that address
nothing, and its check shows what the address received, and the
transaction's confirmations or that it is in the pool. A spend proof
(`SpendProofV1`) signs each input's ring with that input's key, so it needs
the spend key and every input to be the wallet's; an input spent before RingCT
is refused. A reserve proof (`ReserveProofV2`) needs the spend key and covers
the wallet's unspent outputs: all of them, or the fewest of one account's
largest that hold an amount, as wallet2 picks them. Its check shows what the
outputs hold and what of it has since been spent, and refuses a proof that
lists an output twice, holds an invalid key image, names an output its
transaction lacks or a transaction not yet mined, or whose keys are not the
address's.

**Subaddresses.** A wallet, from its phrase or its view key, watches its
subaddresses with wallet2's default lookahead: fifty accounts past the highest
one an output arrived in, and two hundred addresses past each account's highest
used, widened while it scans — a block is scanned again when its own outputs
widen the window. What was used is kept in the encrypted scan cache, so a
restart watches the same subaddresses. The balance sums every account; a send
spends from one account and returns change to it. The receive address is
account 0's: the primary address until an output arrives there, then the first
subaddress past the highest used or handed out. The private view key is stored
at import outside the password, so a fresh subaddress needs none.

**Messages.** wallet2's `SigV2`, signed with the spend key.

## EVM networks

Ethereum, Arbitrum One, OP Mainnet, Avalanche C-Chain, Base, Ethereum Classic,
BNB Smart Chain, HyperEVM, Polygon PoS, Linea, Scroll, Mantle, Sei, Celo,
Cronos EVM, opBNB, ZKsync Era, Sonic, Berachain, Unichain, Ink, X Layer,
Plasma, Monad, World Chain, Kaia, XDC Network, Robinhood Chain, Kava EVM,
Chiliz Chain, Stable, Arc, Manta Pacific, Metis Andromeda, Flare, Katana,
MegaETH, Merlin Chain, peaq, Somnia and 0G, and their 18 test networks. The
[table below](#evm-network-differences) gives each network's differences from
what this section says.

**Keys.** One profile, `m/44'/60'/{account}'/0/0`, and one address for every
EVM network; Ethereum Classic and Mordor derive along
`m/44'/61'/{account}'/0/0`. A private key is 64 hex digits, `0x` optional.

**Addresses.** An address written in mixed case is read with its EIP-55
checksum, wherever it is typed, scanned, resolved from ENS or kept in the
address book, and refused when the checksum fails; one written in a single case
carries none. An XDC address is also read with the `xdc` prefix its wallets
write, and stored and sent as `0x`. A payment code is EIP-681: the receive
screen writes `ethereum:<address>@<chain id>`, a scanned code pinned to another
chain id is refused, a `/transfer` code pays its `address` parameter without
reading its token amount, and any other function call is refused. A send to
the zero address, and a token sent to its own contract, are refused: nothing
comes back from either.

**Transfers.** An EIP-1559 transaction priced from `eth_feeHistory` over the
last four blocks, its block count asked for as a hex quantity, which XDC and
Somnia nodes require: the tip is the median of the four blocks' 25th-percentile
rewards, the lower of the middle two (0 for a block that sampled none), raised
to the network's floor where it has one and refused above the network's tip
ceiling; the next base fee is refused above the network's base-fee ceiling, and
the max fee is twice it plus the tip. A gas estimate is padded by a fifth (7.5%
on Monad, which charges the whole gas limit); a plain 21,000-gas transfer is
not padded. A network that takes only legacy transactions gets an EIP-155
transaction at the node's `eth_gasPrice`, which fills both reviewed fee fields,
with no access list; a zero gas price, or one above the network's ceiling, is
refused. The ceiling on a suggested tip or gas price is 500 gwei, the most
go-ethereum's own oracle suggests, except where a network's history asks more:
peaq 100,000 gwei; Chiliz Chain, Mantle, Sei and 0G Galileo 50,000; Flare and
Celo 20,000; XDC, Berachain, Arc, BNB testnet and Polygon Amoy 10,000; Kaia,
Polygon PoS, Cronos EVM, Kava EVM and Mordor 5,000; 0G 2,000; Avalanche
C-Chain, Monad and Cronos EVM Testnet 1,000
([audits/networks](../audits/networks/evm-tips.json)). The ceiling on a base
fee is ten times the highest the network's blocks have shown and at least 500
gwei: Cronos EVM 2,000,000 gwei; Flare 500,000; Ethereum Sepolia 200,000;
Ethereum, Avalanche C-Chain, HyperEVM, Polygon PoS and Cronos EVM Testnet
100,000; Chiliz Chain and Polygon Amoy 50,000; Celo, Arc and Ethereum Hoodi
5,000; Monad, peaq, 0G, Arbitrum Sepolia and OP Sepolia 2,000; Sei, Sonic and
Kaia, whose governance bounds it at 750, 1,000; every other network 500
([audits/networks](../audits/networks/evm-base-fees.json)). A rollup's data fee
is read from its oracle and added to the reviewed maximum; an oracle method a
network lacks fails the send rather than counting as zero.

**Overrides.** A send may set its nonce, fees, gas limit, calldata and access
list. Calldata or an access list needs an explicit gas limit, custom fees skip
the network's tip floor and both ceilings, and on a legacy network the two fees
must be equal and an access list is refused.

**Messages.** EIP-191 `personal_sign`; EIP-712 typed data and a message of
exactly 32 bytes are refused.

**Replacing a pending send.** A pending native send can be sped up, and any
pending send cancelled by a zero-value transfer to the wallet itself at the
same nonce. Each new fee is a fifth over the one the pending transaction
offered, as the node reports it (a legacy transaction's gas price for both),
and never below a fresh estimate or 0.1 gwei.

**Tokens.** ERC-20, under the network's registry label where it has one
(BEP-20 on BNB Smart Chain, opBNB and BNB testnet, ARC-20 on Avalanche and
Fuji). Tracked token balances, NFT transfers and approval reads need a node
that claims token balances; every built-in node does but Ethereum Classic's and
Mordor's, where a custom node is needed. On Celo, Stable, Arc, Metis and peaq
the gas coin is also an ERC-20 over the same balance (Stable's USDT0 and Arc's
USDC, 18 places as the coin, are 6 as the token). That face is the network's
coin row and never a token: discovery leaves it out of an indexer's listing,
and adding it as a custom token is refused as a duplicate. Discovery reads a
Blockscout-compatible indexer: Blockscout answers in one call, and Routescan
in pages of 1,000, up to ten, refusing a larger holder rather than cutting it
short.

**Token approvals.** A wallet lists the ERC-20 allowances it has granted, from
the indexer's `Approval` logs (up to 20 pages of 1,000, each asked for as its
`offset`, marked incomplete past that), each confirmed by a live `allowance()` read; 2⁹⁶−1 or more counts as
unlimited. An NFT approval (a log naming a token id, or `ApprovalForAll`) is
not read. Revoking is `approve(spender, 0)`, refused when the allowance is
already zero. A network with no indexer refuses the list.

**History.** A Blockscout-compatible indexer: native transactions, tracked
tokens' transfers and every ERC-721 and ERC-1155 transfer. A history row's fee
is gas price times gas used. A network with no built-in indexer takes a
configured one; without one, native transfers, tracked token balances and
transfers and submitted receipts still work, but history, token discovery, NFT
listing and token approvals do not. A confirmed send's actual fee adds the
receipt's `l1Fee` and, where the network has one, the operator fee read from
its oracle at the mined block; where that read fails, a block before the
network's pinned operator-fee activation counts none, and otherwise the total
is left unknown while the execution outcome stands.

### EVM network differences

Each network's departures from the rules above. The last column is its
built-in indexer: a Blockscout one also lists NFTs; Routescan gives NFT history
but no inventory, so listing NFTs there is refused; where there is none,
history, token discovery, NFT listing and approvals need a configured one.

| Network | Tip floor | Transactions | Rollup fee | Gas-coin ERC-20 | Built-in indexer |
|---|---|---|---|---|---|
| Ethereum, Sepolia, Hoodi | — | EIP-1559 | — | — | Blockscout |
| Arbitrum One, Arbitrum Sepolia | — | EIP-1559 | in gas | — | none |
| OP Mainnet, Base, Unichain, Ink | — | EIP-1559 | Fjord bound and operator fee (from 2025-05-09) | — | Blockscout; Base none |
| OP Sepolia, Base Sepolia, Ink Sepolia | — | EIP-1559 | Fjord bound and operator fee (from 2025-04-17) | — | Blockscout |
| World Chain | — | EIP-1559 | Fjord bound and operator fee (from 2025-11-25) | — | Blockscout |
| Celo | — | EIP-1559 | Fjord bound and operator fee (from 2025-07-09) | CELO | Blockscout |
| Celo Sepolia | — | EIP-1559 | Fjord bound | — | Blockscout |
| Manta Pacific, MegaETH | — | EIP-1559 | Fjord bound and operator fee | — | Blockscout |
| Katana | — | EIP-1559 | Fjord bound and operator fee | — | none |
| opBNB | 1,001 wei | EIP-1559 | Fjord bound | — | none |
| Metis Andromeda | — | legacy | Bedrock `getL1Fee` | METIS (`0xdead…0000`) | Blockscout |
| Robinhood Chain | — | EIP-1559 | in gas (Arbitrum Orbit) | — | none |
| Ethereum Classic, Mordor | — | legacy | — | — | Blockscout |
| Kava EVM | — | legacy | — | — | none |
| Merlin Chain | — | legacy | — | — | Blockscout |
| Avalanche C-Chain, Fuji | — | EIP-1559 | — | — | Routescan |
| Mantle | — | EIP-1559 | Fjord bound at the oracle's `tokenRatio`, and operator fee | — | Routescan |
| Scroll | — | EIP-1559 | `getL1Fee` of its oracle at `0x5300…0002`, at a signed transaction's length | — | Blockscout |
| ZKsync Era, ZKsync Era Sepolia, Flare, Somnia | — | EIP-1559 | — | — | Blockscout |
| Chiliz Chain | 1 gwei | EIP-1559 | — | — | Blockscout |
| Stable | — | EIP-1559 | — | USDT0 | none |
| Arc | — | EIP-1559 | — | USDC | none |
| peaq | — | EIP-1559 | — | PEAQ (balances precompile) | none |
| 0G | 4 gwei | EIP-1559 | — | — | none |
| 0G Galileo | 2,000 gwei | EIP-1559 | — | — | none |
| BNB testnet | 0.1 gwei | EIP-1559 | — | — | none |
| BNB Smart Chain, HyperEVM, Polygon PoS, Linea, Sei, Cronos EVM, Sonic, Berachain, X Layer, Plasma, Monad, Kaia, XDC Network | — | EIP-1559 | — | — | none |
| Polygon Amoy, HyperEVM Testnet, Linea Sepolia, Cronos EVM Testnet, Sonic Testnet, X Layer Testnet | — | EIP-1559 | — | — | none |

### ENS names

On Ethereum mainnet alone, a destination may be an ENS `.eth` name. It is
resolved on chain through the network-checked Ethereum nodes: the resolver the ENS registry
names for the name, then that resolver's `addr`. Only the form ENSIP-15
normalizes an ASCII name to is resolved, capitals lowered: labels of lowercase
letters, digits, hyphens and `$` after any leading underscores, none with `--`
as its third and fourth characters. A name in another script, with emoji, or
with a character normalization maps elsewhere (an apostrophe) is refused rather
than normalized. A name served through a parent's wildcard resolver (ENSIP-10)
has no resolver of its own, and a resolver that answers off-chain (CCIP-read,
EIP-3668) fails its call: neither resolves. The review resolves the name again
and refuses the send if its address changed. An Ethereum wallet's ENS primary
name is shown only when it is in that form and resolves back to the wallet.

### EVM NFTs

Every EVM network holds ERC-721 and ERC-1155 tokens, each one a collection's
contract and a token id, and an ERC-1155 holding a whole-number quantity of it.
None is a balance: no token id or quantity is ever scaled by decimals, and no
NFT is a holding, a price or part of the portfolio total.

| What | Source |
| --- | --- |
| The NFTs a wallet holds | A Blockscout explorer's inventory (`/api/v2/addresses/{address}/nft`), up to 20 pages of 50, marked incomplete past that |
| The standard | The contract's own ERC-165 answer |
| Ownership and quantity | `ownerOf` and ERC-1155 `balanceOf`, read live before building and again before signing |
| History | `tokennfttx` and `token1155tx`, from Blockscout or Routescan |
| Transfer | The collection's `safeTransferFrom`, from the wallet, with no value |

A network whose only explorer is Routescan (Avalanche, Fuji and Mantle) has NFT
history but no inventory, so listing a wallet's NFTs there is refused rather
than answered empty; a Blockscout endpoint added for it lists them. A transfer is refused before
anything is built when the contract reports neither standard, reports both, or
claims every interface; when the wallet does not own the ERC-721 token or holds
fewer of the ERC-1155 id than it sends; for an ERC-721 quantity other than one,
a zero quantity, the wallet's own address or the zero address. A contract
recipient must accept the token or the transfer reverts. History gives each
token its own asset (`ethereum:erc-721:0xcontract:1234`), its quantity the
amount. A contract that reports an NFT standard is never read as a fungible
token: its ERC-20 metadata read is refused, so it cannot be sent as one, and a
tracked token whose contract turns out to be a collection holding something
has its balance refused. Token images are not loaded, since a token's metadata
can point at any host. Contracts that predate ERC-165's ERC-721 interface, such
as CryptoKitties and CryptoPunks, are not NFTs here.

### Safe multisig

A Safe 1.3.0 or 1.4.1 proxy, watched as an EVM wallet, is a multisig account.
Its runtime code must be one of the four known proxies (two on ZKsync Era), it
must delegate to one of the ten official singletons (six 1.3.0, four 1.4.1)
and report that singleton's version, and its threshold must be one its owners
can meet. Its owners, threshold, nonce, modules (50 to a page, with a warning
when there are more) and guard are read from the contract; a Safe shows its
modules and guard, which can move or block funds outside the threshold. Owner
wallets sign the `SafeTx`; an EIP-712 or `eth_sign` signature from another
owner is accepted, an approved-hash or contract signature refused. An owner
wallet executes it and pays the gas. A session built here sends the coin; one
read from another owner may carry call data to another contract, shown in
hex in its review and not decoded. A call to the Safe itself that carries
data is refused, whatever its selector: changing owners, threshold, modules,
guard or fallback handler is the Safe calling itself, and any other data
reaches its fallback handler as the Safe. One with no data, which pays the
Safe or cancels a nonce, is reviewed like any other.
Safe deployment and delegate calls are not offered. Nor is a gas refund out
of the Safe: a transaction with any of `safeTxGas`, `baseGas`, `gasPrice`,
`gasToken` or `refundReceiver` set, which would pay `refundReceiver` beyond
the call its review shows, is refused when read from another owner.

## Solana

**Keys.** `m/44'/501'/{account}'/0'` (default) and the older
`m/44'/501'/{account}'`. A custom SLIP-10 HMAC key may stand in for
`ed25519 seed`. A private key is also read as a base58 or Solana-CLI JSON
keypair.

**History.** Solana's JSON-RPC, native and token transfers together.

**Transfers.** SOL is paid to a wallet's address alone, read by the rule a
token's recipient is read by. A payment that would open an account at an
address with nothing at it is refused below an empty account's rent-exempt
minimum, read from the network; an existing account takes any amount. The
sender's SOL must pay the amount and the network fee (one signature, 0.000005
SOL), and what the fee leaves and what the transfer leaves must each be nothing
or at least an empty account's rent-exempt minimum: an account already below it
can only be emptied. The recipient and the sender's SOL are read before
building and again before signing. The maximum is the balance less the fee,
which empties the account, or nothing when the fee alone would leave the
account below that minimum. A stored transfer, SOL or token, signs only while
the fee its message pays (its signatures, and any compute-unit price times
limit) is within the fee its review states; the rent a token payment carries is
not counted as fee.

**Payment codes.** A scanned Solana Pay code gives its recipient, `amount`
and `spl-token`. One that asks for a `reference` or a `memo` on the payment
is refused: a transfer here carries neither, and the payee finds the payment
by them.

**Tokens.** SPL and Token-2022. A token transfer is one `TransferChecked` from
the owner's associated account, after an idempotent create of the recipient's.
When the recipient has no account for the token, the transfer opens it with its
rent-exempt minimum, read from the network for its size (165 bytes under the
Token program; under Token-2022, 170, plus 12 for a transfer fee, 5 for a
transfer hook and 4 for a pause), and the review states that SOL as going with
the token, which the recipient keeps; a quote for that recipient adds it to the
network fee. The sender's SOL is read before building and again before signing:
it must pay the network fee (one signature, 0.000005 SOL) and that rent, and
what the fee leaves and what the payment leaves must each be nothing or at
least an empty account's rent-exempt minimum; an account opened or closed since
review, or a changed rent, refuses signing. The recipient is a wallet's
address, read from the network before building and again before signing: an
account the System program owns, or an address on the curve with nothing at it
yet. A token account or a mint, an account another program owns and an address
off the curve with nothing at it are refused, since the associated account
derived from one may be out of anyone's reach; a token account is not paid
directly. Token-2022 rules are read from the mint before building and again
before signing. A transfer fee is computed for the current epoch as the program
computes it (basis points of the amount, rounded up and capped) and stated with
`TransferCheckedWithFee`, so a fee changed after review fails the transfer
rather than withholding more; the review shows the fee and what the recipient
receives, and a fee that changes in an epoch about to start is refused near the
boundary. A transfer hook's extra accounts are resolved from its validation
account exactly as spl-transfer-hook-interface resolves them (literal, PDA,
instruction-data, account-data, external-program and pubkey-data entries,
read-only accounts kept read-only), the transfer is simulated, and the review
names the hook program. Refused before anything is built: a hook asking for a
signature, a missing or foreign validation account, a simulation the hook
fails, a paused or non-transferable mint, a frozen sending or receiving
account, a recipient account that requires a memo or accepts only confidential
transfers, a recipient without an account when new accounts start frozen, an
insufficient associated-account balance, SOL short of the fee and rent, or that
the fee or the payment would leave above nothing and below an empty account's
rent-exempt minimum, interest-bearing and scaled-amount mints (their displayed
amount is not the amount moved), and any mint extension but metadata and group
pointers and records, a mint close authority, a permanent delegate,
confidential transfer, fee and mint-and-burn configs, a permissioned burn, a
transfer fee, a transfer hook, a default account state and a pause that is not
on.

**Token accounts.** An empty token account can be closed for its rent, up to
twenty a transaction, which pays one signature's fee; one that holds tokens,
has another owner or close authority, is frozen or holds withheld transfer fees
is refused. The network takes the fee, and checks what it leaves the owner,
before the closed accounts' rent comes back, so a closure is refused when it is
built and again before it is signed when the owner's SOL does not pay the fee,
or when what the fee leaves, or what the whole transaction leaves, is above
nothing and below an empty account's rent-exempt minimum.

**Staking.** Wallet-controlled stake account creation and delegation, full
deactivation, unlocked withdrawal and simulated excess-lamport withdrawal. The
staker and withdrawer authorities are checked, and a lockup by the simulation
refusing. The review includes the stake account's rent. The payer's SOL is read
before building and again before signing, ahead of the simulation: it must pay
the network fee and, for a stake, the amount and the stake account's
rent-exempt minimum, read from the network for its 200 bytes; and what the fee
leaves, and what the whole transaction leaves (a withdrawal returns its amount
to the payer), must each be nothing or at least an empty account's rent-exempt
minimum. Rewards compound in the stake account; there is no separate claim.
Dated mainnet simulations validate current instruction layouts with zero
signatures and no broadcast.

**Messages.** Ed25519 over the message bytes; a message that reads as a Solana
transaction is refused.

## Tron

**Keys.** `m/44'/195'/{account}'/0/0`.

**Transfers.** An ordinary send signs under the owner permission, or else an
active permission covering its contract. A TRX or TRC-20 transfer is priced
from the sender's resources and the network's parameters when it is built, and
again before signing and before broadcast. Bandwidth that staked bandwidth, or
else free bandwidth, does not pay whole is burned at `getTransactionFee` a
point. Free bandwidth pays only while the network's shared pool of it lasts,
which no node reports: a quote whose bandwidth free bandwidth alone pays for
states what the transfer burns once that pool is spent. A TRC-20 transfer whose
bandwidth free bandwidth alone pays for must hold that bandwidth at
`getTransactionFee` as well as what it burns, since once the pool is spent the
bandwidth is burned before the call runs and a balance then short of the energy
lands a call that runs out of it; a TRX transfer needs no such reserve, as the
network drops one its balance then cannot pay, unsent. A TRX transfer to an
account not yet on the network burns `getCreateNewAccountFeeInSystemContract`
and, unless staked bandwidth pays for the creation, `getCreateAccountFee`. A
TRC-20 transfer's energy is a node's constant call of that transfer to that
recipient; energy that staked energy does not cover is burned at
`getEnergyFee`. A TRC-20 transfer is signed with a 100 TRX `fee_limit` and is
refused when its call fails or needs energy worth more than that. The sender is
priced as paying all of the energy: a contract's deployer shares it only from
its staked energy left when the transfer lands. A transfer whose TRX does not
pay its amount and burn is refused, and its review states the burn. A quote
prices the recipient entered; with none, the costlier one: a TRX maximum that
an account not yet on the network can receive, a TRC-20 transfer to an address
holding none of the token, and a TRC-10 transfer that activates its recipient.
A TRC-10 transfer's fee budget is its bandwidth burned at `getTransactionFee`,
or both activation fees for a recipient not yet on the network, and one to a
contract is refused where the network forbids it. A wallet's network account
shows its bandwidth and energy with their burn prices, and what a TRC-20
transfer usually burns: 64,285 energy at `getEnergyFee`.

**Tokens.** TRC-10 asset IDs and TRC-20 contracts. A TRC-10 token is a
canonical numeric asset ID, whose on-chain precision and balance are validated
before a token transfer is created or signed. `TransferAssetContract` bytes and
signatures match independent TronWeb fixtures; mainnet and Nile keep distinct
network identity. Legacy BTTOLD (TRC-10 ID `1002000`) is separate from the
redenominated TRC-20 BTT; it does not inherit BTT's market quote or conflate
their 1:1000 denomination.

**Multisig.** An account's owner and active permissions, with their weighted
keys, are read from the network; wallets holding the keys sign, and the
transaction names its permission (`Permission_id`). A session built here pays
TRX; one read from another signer's TronWeb transaction may pay a TRC-10 or
TRC-20 token. A TRC-20 transfer read so is refused when its `fee_limit` is
above the 100 TRX an ordinary token transfer is signed with. A session is
priced when it is built or read in and before every signature with a signature
from each key of its permission, and before broadcast with the signatures it
carries: the signed transaction's bandwidth, each signature adding 67 points;
`getMultiSignFee` once it carries more than one signature; a new TRX
recipient's activation fees; a TRC-20 transfer's constant call, refused when it
fails or needs energy worth more than its `fee_limit`; a TRC-10 transfer's
token balance and fee budget. One whose burn now the account's TRX does not
cover is refused. The review states the most it can cost while the network's
prices hold: its bandwidth at full price whatever staked or free bandwidth pays
now, a new recipient's creation and activation fees, and for a TRC-20 transfer
its whole `fee_limit` in place of the energy. A session that would cost more
than that, which only a raised network price or fee makes it, is neither signed
nor broadcast. An ordinary send is refused before signing when no permission
the wallet's key meets alone covers the contract. `AccountPermissionUpdate` is
not offered.

**History.** TronGrid: TRX, TRC-10 and TRC-20 transfers.

**Messages.** TIP-191 (`signMessageV2`).

## XRP Ledger

**Keys.** `m/44'/144'/{account}'/0/0`.

**Accounts.** An account exists only once it holds the network's reserve,
which the receive screen reads from the network while a wallet is empty.
Destinations are classic `r…` accounts; X-addresses, which carry the tag in
the address, are not accepted. An account keeps its reserve (the base reserve
and an owner reserve per object it owns, read from the validated ledger): the
send screen's spendable balance and maximum leave it out, and an XRP payment
whose amount and fee reach into it is refused before building and again before
signing. An XRP payment to an account that does not exist creates it, and is
refused, from a signer-list account too, unless it delivers at least the base
reserve. An account root that carries the Sponsor amendment's sponsorship
fields (not enabled on mainnet) is refused wherever its reserve is read,
rather than counted without them.

**Fees.** A transaction pays the open ledger fee a node reports. One above
2 XRP, the ceiling xrpl.js signs under by default, is refused.

**Expiry.** A payment, trust line change or account deletion is signed with a
`LastLedgerSequence` twenty ledgers past the open one, about a minute, as
xrpl.js sets it. Once the network has validated that ledger the signed
transaction is not sent again.

**Destination tags.** A payment or account deletion carries a destination tag.
A destination that sets `lsfRequireDestTag` is refused without one, read from a
verified node at build and again before signing. A scanned code's `dt` or `tag`
comes with its address.

**Closing an account.** `AccountDelete` sends everything the account holds,
less the fee of one owner reserve, to another existing account. Refused before
building and again before signing: trust lines, escrows, payment channels or
checks still held, more than 1,000 owned objects, a sequence (or minted-NFT
sequence) within 256 ledgers of the current one, and a destination that does
not exist, requires a tag the deletion lacks, or takes only payments it has
authorized.

**Issued currencies.** A trust-line token (`CODE.rIssuer`) is identified by its
code and issuer together, so two currencies with one code are two tokens in the
list, the balances, discovery and history; a code is kept as its three
characters or 40 uppercase hex digits, and keeps its case. A value has 16
significant digits at a floating exponent, which Spectra keeps at 15 places,
rounding a balance down, and a send refuses an amount the ledger cannot hold
exactly. A node's `account_lines` list every line. History is the account's
successful payments, each row from the line's or the account's own change in
the transaction (an `AccountDelete` does not appear), and a row of a listed
token is named as the list names it. Opening a trust line sets the largest
limit, with no rippling through the wallet, and locks a reserve, which the
ledger waives for an account's first two objects; it is refused when the issuer
disallows incoming trust lines. Removing an empty one frees the reserve, and is
refused while the issuer extends a limit of its own on the line. A payment is
refused before building when the sender or recipient has no line, the issuer
has not authorized it or has frozen it, the recipient's line has no room, the
recipient does not exist or does not accept the sender's deposits, the issuer
lets its currency ripple on neither line, or the balance is short. An issuer's
transfer rate is paid with `SendMax` (the amount times the rate, rounded up),
reviewed as the asset's transfer terms and read again before signing; paying
the issuer back takes none. A wallet that is an asset's issuer does not send
it.

**Multisig.** A signer list (signers, weights, quorum) is read from the
network; signer accounts' master keys sign, and the payment is multi-signed
with a `LastLedgerSequence`. Its fee is the open ledger fee once for the
transaction and once for each entry on the list, since every listed signer may
sign and the fee is fixed before the first signature; a total above 2 XRP, a
single payment's ceiling, is refused. A session, and a blob imported from
another signer, is refused when it is built or imported and again before each
signature and the submission when its fee passes that ceiling, its payment
would not create its destination or lacks a tag the destination requires, or
the account's balance above its reserve, from one read of the validated ledger,
does not cover the amount and fee. An ordinary send is refused before signing
when the master key is disabled. `SignerListSet` is not offered.

## Stellar

**Keys.** SLIP-10 `m/44'/148'/{account}'`; a custom SLIP-10 HMAC key may
stand in for `ed25519 seed`. A private key is also read as an `S…` secret
seed.

**Accounts.** An account exists only once it holds the network's reserve, which
the receive screen reads from the network while a wallet is empty. Destinations
are `G…` accounts; muxed `M…` accounts, which carry the memo in the address,
are not accepted. An account keeps its minimum balance, and what its open
offers sell is not available: the send screen's spendable balance and maximum
and the Account page's spendable figure leave both out, and an XLM payment
whose amount and fee reach into them is refused before building and again
before signing, a multisig payment when its session is built or imported and
again before each signature and the submission. A payment does not create an
account (`CREATE_ACCOUNT` is not built), so one to an account that does not
exist is refused.

**Fees.** A transaction bids, per operation, the fee Horizon reports most
recent transactions were charged. A read that states none, or more than
1 XLM, is refused.

**Expiry.** A payment, trustline change or merge is signed with time bounds
that close three minutes after signing. Past them the signed transaction is
not sent again.

**Memos.** A payment or merge carries a text memo of up to 28 bytes or an ID
memo, of XLM and credit assets alike. A destination whose SEP-29
`config.memo_required` is set is refused without one, read from a verified node
at build and again before signing. A scanned SEP-7 code's `memo` comes with its
address; a `memo_type` other than text or ID refuses the code.

**Closing an account.** `AccountMerge` sends everything the account holds, less
the fee, to another existing account. Refused before building and again before
signing: trustlines, offers, data entries or extra signers still held,
sponsoring another account's reserves, immutable authorization flags, a
sequence ahead of the ledger, and a destination that does not exist or requires
a memo the merge lacks.

**Credit assets.** A credit asset (`CODE:ISSUER`) is identified by its code and
issuer together, so two assets with one code are two tokens in the list, the
balances, discovery and history; the issuer is kept in capitals and the code
keeps its case. Amounts have seven places. An account's Horizon balances list
every trustline. Opening a trustline sets the largest limit and locks a
reserve; removing an empty one frees it, and is refused while open offers use
it. A payment is refused before building when the sender or recipient has no
trustline, the issuer has not authorized either to hold the asset, the
recipient's line has no room, the recipient does not exist, or the asset or
the XLM for the fee is short. A wallet that is an asset's issuer does not send
it.

**History.** Horizon's `payment` and `create_account` records; path payments
and merges are not listed.

**Multisig.** An account's signers, their weights and its low, medium and high
thresholds are read from the network; signer keys' wallets sign, and the
envelope carries every signature and time bounds. An ordinary send is refused
before signing when the wallet's key weight is below the operation's threshold.
`SetOptions` is not offered. A session, and an envelope imported from another
signer, is refused when it is built or imported and again before each signature
and the submission when its fee is above 1 XLM (the most a send bids for its
one operation), its destination does not exist or requires a memo the payment
lacks, or the account's available balance does not cover the amount and fee.

**Messages.** SEP-53.

## Cardano

### Cardano wallets and transfers

A Cardano phrase holds the CIP-19 base address mainstream wallets restore: the
payment key at `m/1852'/1815'/{account}'/{role}/{index}` (role 0 or 1) with its
account's stake key at `m/1852'/1815'/{account}'/2/0`, signed as CIP-1852's
extended Ed25519 key; a path of any other shape names no stake key and is
refused. The wallet stores its account's public key (CIP-5 `acct_xvk`), and its
balance, tokens, history and spends cover every base address of the account
that has held funds: on the receive (role 0) and change (role 1) chains, to
twenty unused addresses past each chain's last used one, as CIP-1852 takes
BIP-44's gap. Koios lists the addresses that have named the account's stake
key; one whose payment key the account does not derive is not the wallet's,
since any address may name any stake key. Change returns to the wallet's own
address, and each address a spend draws on witnesses it with its own payment
key.

A raw key is a validated 64-byte extended key, as 128 hex digits; it, and a
watched address, holds no account key and reads its own address alone, and a
raw key keeps its enterprise address. A phrase wallet exports only its phrase:
its payment key alone imports as the enterprise address, not the base address
that holds its funds. An account key is neither watched nor exported.

A recipient is a Shelley bech32 address of the wallet's network, `addr1…` on
mainnet and `addr_test1…` on Preprod, whose checksum holds, whose header names
the same network and whose length fits its type; a Byron address is refused.

A base address's network account shows the stake address its stake credential
names (CIP-19 type 14, or 15 for a script's) with the registration, available
rewards and pool and DRep delegation Koios reports for it; an enterprise
address has none.

A transfer spends any of the wallet's outputs, those holding native assets
included, and its change returns every asset the inputs held that the transfer
does not send: outputs of the sent asset first, then ADA alone, then other
token-bearing outputs, each largest first. Every output holds the protocol's
minimum ADA for its size, the fee is the protocol's linear fee for the signed
size, both from the latest epoch's parameters, which are refused above the
ceilings Cardano's constitution sets (1,000 lovelace a byte and 10 ADA fixed
for the fee, 6,500 lovelace a byte for minimum ADA). Change too small to stand
as an output takes the next outputs in that order until it stands, and joins
the fee, which the review states whole, only when no more outputs let it stand
or standing it would cost more fee than it holds. The most-sendable amount
keeps back the minimum ADA the change holding native assets needs. A
transaction, a staking or NFT one included, is valid for 7,200 slots; before
signing it is refused once expired, when any input changed, or when it no
longer meets the protocol's limits (minimum ADA, value and transaction size,
fee). A Koios endpoint is asked its genesis network magic (764824073 on
mainnet, 1 on Preprod) before anything is sent to it.

A transfer, a native-script spend's included, may carry a CIP-20 message of up
to 256 bytes, written under metadata label 674 as lines of at most 64 bytes
split between characters, which a cosigner's copy must carry as nothing but
that; an NFT transfer and a staking transaction carry none. A send's quoted fee
and most-sendable amount allow for the longest message. Cardano has no flag
that requires a message.

### Cardano native tokens

A native token (`Cardano Native Token`) is its policy and name, written
`POLICY.NAME` in lowercase hex (the policy alone for an empty name). Its
decimals are its CIP-68 fungible-token datum's, else the token registry's, else
none. Balances and discovery sum the wallet's outputs and leave out an asset
its metadata makes an NFT, history gives each token its own row from the
wallet's net change, and a transfer of a token carries the minimum ADA its
output needs, reviewed as ADA sent with it.

### CIP-113 programmable tokens

A CIP-113 programmable token (`CIP-113`) is a native token whose policy the
network's CIP-113 registry lists, written as a native token is. It is held at
its owner's smart wallet: the deployment's `programmableLogicBase` script as
payment credential and the wallet's own payment credential, key or script, as
stake credential, the address CIP-113 recommends. Cardano and Cardano Preprod
name their deployment in `chains.toml`
([record](../audits/networks/notes.md#cip-113-deployments-2026-12-02)).
Balances, discovery and history read the smart wallet beside the wallet's
address and count a policy only where the registry holds the node NFT named by
the policy; an asset of any other policy there is left out, and so is the smart
wallet's ADA, which only a script spend moves. A node NFT that does not sit at
the registry script, or whose datum does not name its policy, fails the read. A token's terms are its registry node's: that
its issuer's script decides every transfer, whether that script reads state the
issuer keeps, and whether a third-party script can move it without the holder.
No CIP-113 transfer is built, and a send of one is refused: each mainnet
token's transfer logic is a script of its own whose redeemer is not published.

### Cardano NFTs

Cardano and its test networks hold CIP-25 and CIP-68 NFTs. An NFT is a native
asset its Koios `asset_info` metadata makes one: a CIP-68 NFT by its name's
CIP-67 label 222, named by its reference datum's `name`; else a CIP-25 NFT, of
which exactly one is in circulation (Koios's total supply) and which its
minting transaction describes under label 721, keyed by its policy and by its name as text or hex. Its contract is
the policy id and its token id the asset name, in hex. The wallet lists those
its account's addresses hold, apart from its tokens; none is a balance, a
price or part of the portfolio total. A transfer is a native-asset transfer of
that asset alone to the recipient, carrying the minimum ADA its output needs,
reviewed as ADA sent with it; it is refused for an asset the metadata does not
make an NFT, the wallet's own address, or more than the account holds. History
gives an NFT its own row as it does a native token. CIP-68's other labels are
not NFTs: 333 is a fungible token, and 100 the reference NFT a script holds.

### Cardano multisig

A native-script address is a multisig account: its policy is cardano-cli's
native-script JSON (`sig`, `all`, `any`, `atLeast`, `after`, `before`), and its
address is an enterprise script address, with no stake credential. Phrase
wallets sign with their CIP-1854 keys (`m/1854'/1815'/0'/0/i`), a cosigner's
key found among its phrase's first twenty; the transaction carries the script
and every vkey witness. A session spends ADA alone. Building one draws only
on the script's outputs that hold ADA alone, so ADA in an output that also
holds a native asset is not spent here, and an amount only it would cover is
refused as insufficient. A transaction read from another cosigner is refused
when an output carries a native asset, an input holds one, or it mints or
burns one, and a stored session that would move one is refused before it is
reviewed, witnessed or submitted.

A script's time bounds bind only the branch they sit in, read as the
ledger's `evalTimelock` reads them: `after s` holds for a transaction whose
validity starts at or after slot s, `before s` for one whose validity ends
at or before s. A session built in slot N counts every key the script names
as able to sign and meets the bounds of each branch some transaction valid
in N could satisfy: it starts at the latest such `after` and ends at the
earliest such `before` or when its lifetime runs out, whichever is first. A
branch no transaction valid in N can satisfy is left out with its bounds.
When none can be satisfied in N, building is refused, naming the first later
slot one can be, or saying the funds can no longer be spent. A session's
threshold is the fewest signatures that satisfy the script within its
transaction's validity, and a transaction none can satisfy within its
validity is refused. The account names the first slot the script can be
spent in and the slot from which it never can be again, across all
branches: an expired branch beside one with no bound leaves it spendable.

### Cardano staking

A phrase wallet's stake key, the one its base address names (CIP-1852 role 2,
index 0), stakes everything the addresses naming it hold, and the ADA stays
spendable: a position is the registered key, with what Koios reports it
staking, its rewards, its pool and its DRep. Its actions are delegation to a
pool, vote delegation to a DRep or a predefined DRep, whole reward withdrawal,
and deregistration with its deposit's refund; a key's first delegation
registers it for the current deposit, and no action takes an amount.

A staking transaction is a Conway transaction (`reg_cert`, `unreg_cert`,
`stake_delegation`, `vote_deleg_cert`, a withdrawal from the key's reward
account) paid from the wallet's account like a transfer and witnessed by each
input address's key and then the stake key; a raw key's enterprise address and
an address whose stake credential is a script name no key and offer no
staking. Delegating to the pool or DRep the key already delegates to is
refused, as are a pool that is not registered or has announced its retirement
and a DRep that is not registered. CIP-1694 lets a key withdraw rewards only
once its vote is delegated, so a reward claim, and a deregistration while
rewards remain, is offered and built only then; a withdrawal takes the whole
reward balance, and deregistering withdraws it and refunds the deposit the
registration paid. The key's registration, delegations and rewards are read
again before signing and before the first broadcast, and a transaction that
would now certify or withdraw anything else is refused. The pool picker lists
the hundred registered pools with the most active stake, none retiring; the
DRep picker lists Always Abstain and Always No Confidence, then the hundred
active DReps with the most voting power, named by their CIP-119 metadata.
Byte-for-byte certificate, withdrawal and witness encoding is checked against
cardano-serialization-lib.

### Cardano dApps

A Cardano wallet that signs, and is not a multisig account, connects to dApps
through CIP-30 (`apiVersion` 1, no extensions), on Cardano and its test
networks. The front ends open a page in a browser of their own and inject
core's provider (`dapp_provider_script`) into each https page's main frame as
`window.cardano.spectra`; every call goes to core with the page's origin as the
browser reports it, and core decides every answer. A frame inside a page is
given no wallet, and an http page's calls are answered with CIP-30's `Refused`,
as is every call to a wallet that does not connect.

A page reads nothing until the user connects its origin to the wallet; the
connection is core's, per wallet and origin, lasts until the user disconnects
it and goes with the wallet.

While Tor is on the browser does not open, and a browser open when Tor turns on
closes (`dapp_browser_opens`). A web view's WebRTC reaches the network over UDP,
which no proxy carries, and no web view offers a switch for it, so a page could
learn the device's IP address around Tor.

| Call | Answer |
| --- | --- |
| `enable` | The API, once the user approves connecting the origin |
| `isEnabled` | Whether the origin is connected, connected or not |
| `getExtensions` | None |
| `getNetworkId` | 1 on mainnet, 0 on a testnet |
| `getUtxos` | The account's unspent outputs; with an amount, those holding an asset still short first and then the largest, until they cover it, `null` when they cannot; paginated |
| `getCollateral` | The smallest pure-ADA output that covers the amount asked, else the three largest together, `null` when those fall short; 5 ADA when no amount is given, and more than 5 ADA is refused |
| `getBalance` | The account's ADA and native assets |
| `getUsedAddresses` | Every address of the account, its own first; paginated |
| `getUnusedAddresses` | None |
| `getChangeAddress` | The wallet's own address |
| `getRewardAddresses` | Its stake key's reward address; none for an enterprise address |
| `signTx` | The vkey witness set of the wallet's keys, after the user approves its review |
| `signData` | A CIP-8 `COSE_Sign1` and `COSE_Key`, after the user approves it |
| `submitTx` | Its id, once a broadcast endpoint accepts it; no approval, and refused for whatever `signTx` refuses on reading it |

A transaction to sign is read in full or refused: its body is hashed as the
page wrote it, and every input and collateral input is looked up on Koios. Its
review is what it does to the wallet: the ADA and assets that come back to
the account's addresses less everything the wallet's keys give up, its fee, each output to an address that is not the
wallet's and whether a script holds it, the ADA of collateral the wallet loses
if a script fails (tokens on a collateral input of the wallet's must come back
to it in the collateral return, or the transaction is refused), what it mints
and burns, what its certificates and withdrawals do
to the wallet's stake key, its CIP-20 message, whether it runs scripts, the
address each of the wallet's keys signs for, and whether other keys must sign
too. What the wallet signs for and what it debits are one set: each input
and collateral input under a payment key it signs with, wherever it lies (an
enterprise address of that key or one naming another stake key included),
and each reward withdrawal and deposit refund whose credential it signs
for. An output counts as the wallet's only at an address the account lists,
and a registration's deposit counts as leaving. A Shelley deregistration
(certificate 1) of a credential the wallet signs for is refused: its refund
is the deposit the ledger recorded, which the transaction does not state;
Conway's (certificate 8) names it. The wallet signs with the payment
key of each of its addresses an input, collateral input or required signer
names, and, in a phrase wallet, with its stake key where a certificate,
withdrawal or required signer names it (a Shelley stake registration needs
none); a key only another wallet holds needs `partialSign`, and a transaction
the wallet holds no key for is refused.

The user approves a digest of the request and its review, and core reviews the
request again before signing: one whose inputs were spent or whose review
changed since is refused. Refused before any review: a transaction marked
invalid, a body field other than 0–5, 7–9, 11 and 13–18 (Conway's treasury
value and donation among them), governance votes and proposals (CIP-95, which
Spectra does not offer), pool, committee and DRep certificates, metadata other
than the one its body names, and a transaction, output or withdrawal for
another network; a Byron output names no network and is not checked. `signData` signs with the payment
key of one of the wallet's addresses or with its stake key for its reward
address, and refuses a script's address. Outside a dApp, a wallet signs a message in
the same CIP-8 form from an address whose payment credential is a key.

## Sui

**Keys.** `m/44'/784'/{account}'/0'/0'`. A private key is also read as
`suiprivkey1…` (Ed25519).

**Endpoints.** Sui is read and written through Sui GraphQL, Mysten's and ZAN's
public endpoints built in; Sui's JSON-RPC is not spoken. An endpoint is the
network whose checkpoint-zero digest it answers as its chain identifier.

**Addresses.** A recipient is the whole address, `0x` and 64 hex digits; a
shorter one is refused, not padded with zeros. A coin type's package address
may be short, as `0x2::sui::SUI`.

**Balances and transfers.** A transfer carries a gas budget of 0.01 SUI, which
its preview and review state as the fee: the most it pays. A balance, SUI's or a token's, counts the address's
coin objects and its address balance together. A transfer, coin merge or stake
spends coin objects only and pays gas with SUI coin objects, so what the
address balance holds is shown but cannot be sent from Spectra. A token is a
`Coin<T>`, moved in a programmable transaction with separate SUI gas. Coin
objects of one type can be merged: SUI's by paying gas with up to 256 of them,
any other type's with `MergeCoins` over up to 500.

**History.** Every transaction Sui GraphQL lists as affecting the address, each
coin type it moved read from the transaction's balance changes, gas aside.

**Multisig.** A `MultiSig` address whose policy is
`{"threshold", "publicKeys": [{"publicKey", "weight"}]}`, up to 10 Ed25519,
secp256k1 or secp256r1 keys; Spectra's wallets sign with Ed25519, another
member's signature is taken as data and verified, and one combined `MultiSig`
signature reaches the network.

**Staking.** System staking of at least 1 SUI, with a 0.01 SUI gas budget, and
whole withdrawal of owned `StakedSui` objects, including the chain's reward
payout in that withdrawal. No artificial unlock delay. A position's reward is unknown, as Sui GraphQL estimates none; a position
in the pool of a validator that has left the active set is inactive, named by
its pool's id, and can still be withdrawn.

**Messages.** Sui's personal message, returned as its serialized signature.

## Aptos

**Keys.** `m/44'/637'/{account}'/0'/0'`. A private key is also read as AIP-80
`ed25519-priv-0x…`.

**Addresses.** A recipient is the whole address, 64 hex digits with or
without `0x`; a shorter one is refused, not padded with zeros. A token's
type or metadata address may be short, as `0x1::aptos_coin::AptosCoin` and
`0xa`.

**Tokens.** Legacy Move coins and AIP-21 fungible assets in the primary
fungible store.

**Fees.** A transfer of APT or a token is simulated on a node before it is
built for review, with no account paying its gas (fee payer `0x0`) and at most
20,000 gas units; one that does not execute is refused with the node's VM
status. It is signed for half as much gas again as the simulation used, as the
Aptos CLI signs, and at most 20,000 units, at the node's gas unit price; a
price of zero or above 10,000 octas (a hundred times the network's minimum) is
refused. The review states the most it pays, that gas times the price, and the
APT balance must hold it, and for APT the amount too. The transfer as signed is
simulated again, paying its own gas without the sender's key, when it is built
and before it is signed or first broadcast. APT's quoted maximum is the balance
less the fee of the costliest transfer, all of it to an address holding no APT,
whose store the transfer opens; an empty account is quoted the 20,000-unit
ceiling. A MultiKey account's transfer is signed for 10,000 units at the node's
price, unsimulated.

**History.** The public address Indexer for received, submitted and orderless
transactions, with fullnode network verification.

**Multisig.** A `MultiKey` account whose policy is
`{"signaturesRequired", "publicKeys": ["ed25519-pub-0x…", …]}`, up to 32
Ed25519 or uncompressed secp256k1 (`secp256k1-pub-0x…`) keys; Spectra's
wallets sign with Ed25519, another member's signature is taken as data and
verified, and one MultiKey authenticator is submitted as BCS. A session read
from another member is refused when its transaction names another Aptos
network's chain id. The on-chain `0x1::multisig_account` is not offered.

**Staking.** Delegation-pool stake, unlock and withdrawal using actual
delegator balances and Move simulation; validator identities alone do not prove
delegation pools. A pool must be on the allowlist, and a stake must leave at
least 10 APT of shares after the add-stake fee. Existing positions are found
through the Aptos Indexer. Rewards compound in the pool.

## TON

**Phrases.** TON reads and creates ton-crypto's 24-word mnemonic, including
password-protected ones opened with the derivation passphrase; it does not read
BIP-39, which none of its wallets restore. Keys derive without a path, and a
path is refused.

**Wallet contracts.** A phrase or key holds one account per wallet contract: W5
(wallet v5r1, the default and what a created wallet uses) or v4R2, chosen at
import and found by the used-account search. W5 folds the network's global id
into its wallet id, so its testnet account is not its mainnet one; v4R2's is
the same on both. Nothing stores the version: a send signs as the version whose
account the stored address is for the key, and refuses an address no version
gives it.

**Transfers.** Send mode 3 alone, at the registry's fee of 0.007 TON rather
than a quote. A wallet's first send (seqno 0) deploys its contract with the
message, and expires a minute after it is built like any other. A wallet's network account shows its contract state (active,
uninitialized or frozen).

**Comments.** A transfer or multisig order carries a text comment of up to 123
bytes, one cell; a jetton transfer forwards it to the recipient as its forward
payload. TON has no flag that requires a comment. A scanned `ton://transfer`
code's `text` comes with its address, and a code with a `bin` message body or
an `init` is refused. Its `amount` is read in nanotons; a code naming a
`jetton` states the amount in that jetton's own units, which is not read.

**Jettons.** TEP-74 jettons move through the owner's jetton wallet, the one
row TON Center v3 indexes for the owner and the master, both checked to match.
A jetton master is identified by its raw account address, with friendly-address
network flags checked first; raw, bounceable and non-bounceable aliases cannot
create duplicate holdings. Jetton amounts use TEP-74's 120-bit integer range,
including amounts beyond 64-bit units; values outside the wire format are
refused before signing.

**History.** TON Center v2 for TON and v3 for jettons.

**Confirmation.** The external message is followed into its execution trace; a
jetton's confirmation also checks the token-delivery action.

**Multisig.** A multisig v2 contract, its code hash checked, watched as a
wallet, whose signers and threshold are read from the contract: the first
signer's wallet proposes the order, attaching 0.2 TON, and the others approve
it on chain, attaching 0.1 TON each; the approval meeting the threshold
executes it. Only the order is passed between signers. An order lasts from ten
minutes to a year, seven days by default. `update_multisig_params` and
multisigs that take orders by arbitrary number are not offered.

**Test network.** No built-in history of TON itself (its TON Center archive
answered no request on 2026-11-26); jetton history is built in.

## NEAR

**Keys.** SLIP-10 along `m/44'/397'/{account}'`, as near-seed-phrase derives. A
private key is also read as an `ed25519:…` key string. A phrase or key may hold
a named account instead of its implicit one, once a verified node lists the key
among the account's full-access keys.

**Fees.** Native, token and staking fee budgets use live protocol action and
receipt overhead and gas prices, including the protocol purchase minimum for
prepaid gas. Creating an implicit account includes its account and access-key
costs. Each transaction validates its canonical reference block against the
live protocol validity period rather than an arbitrary wall-clock timeout.
Storage reserve, funds and the reviewed budget are checked again before signing
or submitting; pending retries also check the current budget, because signed
bytes do not cap the gas price. Native and NEP-141 sends keep the local hash,
checked against official SDK vectors; a foreign node's receipt remains
uncertain.

**Tokens.** NEP-141. A transfer includes the transfer call and its attached
deposit. A send reads the recipient's NEP-145 `storage_balance_of`; when the
token has not registered it, the transaction calls `storage_deposit` with
`registration_only` and `storage_balance_bounds().min` before `ft_transfer`,
its budget covers both calls and the deposit is reviewed as part of the cost. A
contract that answers neither query is refused. A recipient named by an
account that does not exist is refused: the contract would register and
credit the name, for whoever creates it; an implicit account, named by its
key, is paid whether or not the network holds it yet. The recipient's
registration is checked again before signing or submitting. A wallet lists the token
contracts its NearBlocks inventory, holdings and history name that hold a
NEP-145 deposit while the account holds none of their token, and returns one
deposit per transaction with `storage_unregister`: empty arguments, so never
`force`, and one yoctoNEAR. A held balance or a missing deposit is refused, and
both are read again before signing or submitting.

**Access keys.** A wallet lists its account's access keys. An Ed25519
function-call key can be deleted; a full-access key is listed only.

**Staking.** Verified delegation-pool `deposit_and_stake`, `unstake` and
`withdraw` with full-access-key authority, storage and gas budgets, to a pool
listed in `lockup-whitelist.near` and not paused. Existing pools are found
through FastNEAR and the targets core keeps. Rewards compound in the pool.

**History.** NearBlocks, native and token transfers together.

## Internet Computer

**Keys.** The BIP-32 secp256k1 key at `m/44'/223'/{account}'/0/0`, as quill,
dfx and DFINITY's agent libraries derive it: its principal is the
self-authenticating one of the key's DER encoding with the uncompressed point,
and every ingress is signed with ECDSA over SHA-256.

**Addresses.** A recipient is a 64-hex account identifier; a principal or an
ICRC-1 text account is refused. ICP is the only token, and there is no test
network. Balances and history come from ICP Rosetta.

**Staking.** Controller-owned NNS neuron funding and claim, an explicit dissolve
delay and following, whole-neuron dissolve, disbursement and delayed maturity
payout. A new neuron follows the chosen known neuron on topics 0, 4 and 14. Hot keys cannot withdraw another controller's neuron. Each funding and
governance ingress is signed locally. Each successful step requires a
certificate verified against the pinned IC root key, the exact canister and
request ID, and persists that proof immediately; a transfer alone cannot
confirm the whole operation. An interrupted new-neuron setup can prepare a
recovery review only after the original transfer is proved; it keeps the same
controller, nonce and derived subaccount and never creates another funding
call, and needs a new review, signature and explicit broadcast. Pending ingress
cannot be replaced while it may still execute. A new dissolve delay is at most
two years, counted from the configuration's execution; this is the
application's bound, not a claim that every existing neuron has that maximum.
A maturity claim requires at least 1 ICP of maturity, a non-spawning neuron and
fewer than ten pending payouts. The zero-fee minting payout waits until the
time the neuron names (`finalize_disbursement_timestamp_seconds`), and is shown
apart from liquid ICP. A
principal disbursement's fee is deducted from the reviewed amount once; a full
disbursement does not subtract already-accounted neuron fees again. The review
shows the lock period.

## Substrate networks

Polkadot Asset Hub, its Westend Asset Hub test network, Kusama Asset Hub, Astar
and Bittensor. Kusama is its Asset Hub, where KSM balances now live, and Astar
its own chain.

**Keys.** A phrase derives along a Substrate path of hard (`//`) and soft (`/`)
junctions under its sr25519 root, as subkey and polkadot.js read a secret URI
(none is the root key), checked against polkadot.js; its `///password` is the
passphrase, entered as one, and salts the root composed (NFC) as polkadot.js
reads a secret URI, without BIP-39's NFKD: subkey takes the bytes as typed,
which are the same for a passphrase a keyboard composed. A junction the two read differently is refused:
`0x` hex, which polkadot.js reads as bytes, a number past 64 bits, and a
number written with a plus sign, which subkey reads as the number. On
Polkadot and Westend the HMAC override takes `uniform` alone, which
expands the root seed in schnorrkel's Uniform mode; the other networks take
none. A key whose path has a soft junction has no seed, and nor has a Uniform
root with no path, so such a wallet exports only its phrase. A private key is
a 64-hex sr25519 seed.

**Addresses.** Every network reads an address only under its own SS58 prefix (0
on Polkadot, 2 on Kusama, 5 on Astar, 42 on Westend and Bittensor), so a generic
`5…` address is refused on Polkadot.

**Transfers.** Each network uses its verified genesis and the live runtime's
V15 metadata rather than hard-coded pallet indices, and sends its coin with
`Balances.transfer_keep_alive`. Polkadot, Westend and Kusama Asset Hub pay
their fees through `ChargeAssetTxPayment`, Astar and Bittensor through
`ChargeTransactionPayment` (Bittensor's five inert extensions of its own
accepted); metadata naming another fee extension is refused. Every
transaction is immortal, tips nothing, pays in the network's coin and signs
with `CheckMetadataHash` enabled: the hash is RFC-0078's, of the metadata
its call was built from, the runtime's name and version, and the network's
SS58 prefix, symbol and decimals (DOT 10, KSM 12, WND 12, ASTR 18, TAO 9,
registry facts), so a node serving other metadata gets a signature the
runtime refuses. Staking and multisig approvals sign so too. A runtime
without V15 metadata or the extension's enabled mode is refused, as is
metadata whose transactions reach more than 2,000 types. The sender keeps the existential deposit and any freeze
its reserves do not cover, and the recipient must end at or above the
existential deposit; Bittensor refuses an amount past 64 bits. The fee is the
node's quote, quoted again before signing and on each node a broadcast goes
to, and a higher one refuses the send, as does a changed runtime (its
metadata hash included) or nonce. A
transfer is confirmed by its finalized extrinsic events.

**History.** None: no API Spectra speaks for these networks serves address
history, built in or configured. The verified nodes serve balances, transfers
and finality.

**Messages.** `signRaw`: sr25519 over the message wrapped in `<Bytes>`.

**Asset Hub assets.** On Polkadot and Westend, an `Assets` pallet asset
(`Asset Hub Asset`) is named by its `u32` ID in decimal: USDT is 1984 and USDC
1337 on Polkadot. Its decimals are its pallet metadata's, and an asset with no
metadata is refused. Each tracked asset's balance is the account's `Account`
entry, every asset read from one pinned state; nothing lists an account's
assets, so none is discovered. A transfer is `Assets.transfer`, encoded from the
runtime's metadata with its fee paid and quoted in DOT as that transfer; all of
a holding may be sent. Refused at build and again before signing: a frozen or
destroying asset, a frozen holding or one short of the amount, a remainder
below the asset's minimum balance (the runtime removes such a holding), a
recipient whose holding is blocked, less than the minimum balance to a
recipient that holds none, and an asset that cannot open an account (not
sufficient) to a recipient without DOT of its own; before signing, also an
asset whose decimals changed since the review. Kusama's `Assets` pallet is not
offered.

**Multisig.** On Polkadot Asset Hub, Westend Asset Hub and Bittensor, a
`pallet-multisig` account whose policy is `{"threshold", "signatories": [SS58
…]}`, of 2 to 100 signatories (the runtime's `MaxSignatories` read again) and a
threshold of at least 2: each signatory's wallet submits its approval, and the
approval meeting the threshold executes the call. A threshold of one and
cancelling a pending operation (`cancel_as_multi`) are not offered. Each
review states what the next approval costs its signatory: the fee, quoted
as an ordinary transfer's, and for the first approval the deposit the pallet
reserves until the operation ends (`DepositBase` + threshold ×
`DepositFactor`, read from the runtime). An approval that would cost more
than the review showed is refused, and the session then shows what it costs
now. The approval that executes the call does not mark the transfer sent:
the next signature of the session reads that approval's finalized block,
and the transfer is sent only when `MultisigExecuted` reports success. If
the call failed, the operation has ended, nothing was sent, and the session
starts again from a first approval. A runtime whose Multisig pallet lacks
that event is refused.

**Staking.** On Polkadot, Asset Hub nomination-pool join and top-up, unbond,
withdraw and claim, using live runtime metadata, pool points, migration and
slashing state; required prerequisites execute atomically. The pool directory
is read live. A member stays in one pool: another is refused until the
membership is withdrawn. Joining needs an open pool and at least the live
minimum join; an unbond is converted to pool points, and one that would leave
less than the live minimum join bonded is refused unless it unbonds everything.
The pool's depositor must leave its minimum bond (the largest of the minimum
nominator bond, the minimum create bond, the minimum join and the existential
deposit) and may unbond everything only from a destroying pool it is the only
member of, and is not offered Unstake while at or below that bond. An unbond is
refused while the member holds the runtime's `MaxUnbonding` unbonding entries,
unlocked ones counted until withdrawn: the extrinsic is immortal, so the era it
unbonds to is fixed only at inclusion, and an entry for the current unbond era
is not counted as room. A top-up, an unbond and a claim each pay out the
member's pending rewards first, and are refused, and not offered, when the
pool's reward account could not pay them and keep its existential deposit and
freezes; joining pays nothing out. While the pool nominates, an unbond that
would leave the pool's bonded stake below staking's minimum nominator bond (at
least the existential deposit), short of all of it, is refused. Unstake is
offered only where some unbond passes these checks. Withdrawal is offered once
an unbonding entry has unlocked, even one a slash left worth nothing, and is
refused for a position worth nothing at all; a claim is offered only for
pending rewards, which are claimed explicitly. Before signing the call, nonce
and runtime are built again, and a higher fee is refused. Staking is not
offered on the other networks.

## Cosmos SDK networks

Cosmos Hub, Celestia, dYdX Chain, Terra, Kava, Injective, Akash, Babylon
Genesis, Osmosis, Dymension, Saga, Allora and BandChain, and the Hub's,
Osmosis's and Injective's test networks (`provider`, `osmo-test-5` and
`injective-888`), each with its mainnet's keys, fee coin and gas price.

**Keys.** BIP-32 secp256k1 along `m/44'/{coin}'/{account}'/0/0`, at coin type
118, Terra's 330, Kava's 459, BandChain's 494 and 60 on Injective and
Dymension, whose Ethermint keys take the key's Ethereum address as the account
and sign over Keccak-256 of the sign document; the others take RIPEMD-160 of
SHA-256 of the compressed key and sign over SHA-256.

**Addresses.** Classic bech32 under the network's prefix, in one case, of 20
bytes or a module's 32; another network's prefix is refused. An address counts
as used, for the funds scan and the send destination check, while the chain
holds an account for it, which every node keeps however few blocks it does. A
sender the chain holds no account for is refused.

**Transfers.** A network sends its own coin with one bank `MsgSend`, signed in
`SIGN_MODE_DIRECT`. The gas a node's simulation of the transfer uses, with two
fifths more, is priced at the network's gas price: chain-registry's `low`
price, or a fee market's live price and a fifth more where that is higher
(Skip's `x/feemarket` on Cosmos Hub and Allora, the `txfees` base fee on
Osmosis and Injective). A Cosmos SDK network charges the whole fee, used or
not, so a price more than 100 times the network's own, a simulation of more
than 500,000 gas for a transfer, and a fee above both together are refused. A
transaction is valid for about ten minutes of blocks (its `timeout_height`),
from an account the network has, at its next sequence, with the amount and fee
in its spendable balance (vesting coins excluded); each is read again before
signing. The sign document binds the chain id a verified node's newest block
names. The public key in its `AuthInfo` is the signing key's, written at
signing: a wallet stores none. A quote prices, by the same simulation, the
transfer of the whole spendable balance with the memo entered (none when none
is), or the longest the network takes where no memo is known or the one entered
would be refused, to the recipient entered or, with none, to a 32-byte account
the transfer creates; its maximum is the spendable balance less that fee, which
a send from the quote with that memo then pays.

**Memos.** A text memo of up to the network's `max_memo_characters` bytes (512
on Cosmos Hub and its test network, Terra, Kava and BandChain, 256 elsewhere).
The Cosmos SDK has no flag that requires one. A scanned code's `memo` comes
with its address.

**History.** One node's transaction search, newest first, over the
transactions the address signed and the transfers it received (Kava's SDK 0.47
node takes the search as `events=`, the others as `query=`), each shown as what
its messages moved in the network's coin, the fee aside; a failed send is
listed at the amount its `MsgSend` asked for, and a transaction that moved
nothing net is left out. Nodes keep only recent
blocks: on 2026-11-29 the node that kept the most kept two to three weeks on
Osmosis, BandChain and Injective, one to seven months elsewhere, and every
block at Kava Labs' and Numia's (Celestia)
([audit](../audits/endpoints/notes.md#cosmos-node-retention--2026-11-29)); on
2026-11-30, about 15 months on the Hub's test network, 6 weeks on Osmosis's and
18 days on Injective's, whose PublicNode gateway searches by block height alone
and serves no history
([audit](../audits/networks/notes.md#three-cosmos-sdk-test-networks-2026-11-30)).
A read starts by asking every node, once each one's network check has ended,
for block 1, which a pruned node refuses naming its lowest block; a node synced
from a snapshot names a block it holds no block for, and keeps the next. The
read goes to the node that keeps the most blocks; one that serves neither the
block it names nor the next comes after every node that says which blocks it
keeps, and a node that fails the first page gives way to the next. Every page
of the read comes from that node, since each pages over its own index: a later
page waits for that node's network check, and a read whose node is no longer
configured starts again. Each read asks again, since a node that prunes as it
goes moves its lowest block by about a block a block.

Unless the read's node keeps the chain's first block, the wallet's history is
marked cut at the time of the first block the node keeps: the apps say history
before that date is not kept. A node that still indexes transactions older than
the blocks it keeps refuses a page holding one and names its lowest block; it
is asked again for the page's transactions from that block on (`tx.height>=`;
PublicNode's Saga gateway refuses any such range), that page ends the
direction, and the cut moves to that block. The mark holds until a read reaches
the end of the history on a node that keeps every block. A page past a node's
last ends a direction.

**Not offered.** Tokens (IBC denominations, CW-20s), staking and multisig. A
Babylon Genesis wallet signs and pays for the registration of a Bitcoin stake
([Bitcoin staking](#bitcoin-staking)) and stakes no BABY of its own.
Evidence is in [the 2026-11-24 audit](../audits/networks/notes.md#thirteen-cosmos-sdk-mainnets-2026-11-24),
and for the test networks [the 2026-11-30 one](../audits/networks/notes.md#three-cosmos-sdk-test-networks-2026-11-30).

## Algorand

**Phrases.** Algorand reads and creates its 25-word mnemonic, one account's
key, and also reads a BIP-39 phrase, whose accounts derive along ARC-52
(`m/44'/283'/{account}'/0/0`, BIP32-Ed25519 as Pera's Universal Wallet and
Lute derive it); a 25-word mnemonic takes no path or passphrase. A BIP-39
wallet exports only its phrase.

**Transfers.** One `pay` transaction in canonical msgpack, signed with Ed25519
over `TX` and its bytes. Its fee is the network's minimum or its per-byte fee
for the signed size, whichever is more, or the reviewed fee where that is
higher; either above 1 ALGO is refused, and it is valid for 1,000 rounds from
the node's last round; the network's genesis id and hash, which the node must
name beside that round, are bound in. Refused before signing: a rekeyed
sender, an amount and fee more than the balance above the account's minimum
balance, and a recipient left below its own minimum balance as the node
reports it (0.1 ALGO for an account that has opted into nothing). A scanned
ARC-26 `algorand://` code's `amount` is read in microAlgos; one naming an
`asset`, or an `xnote` the payment would have to carry, is refused.

**History.** The indexer's payments and close-outs, inner transactions
included, each known by its genesis hash and by its genesis id where it names
one (a transaction may leave it out), fees aside; no failed transfer is listed.

**Test network.** Algorand TestNet (`testnet-v1.0` and its genesis hash).

**Not offered.** Assets and notes.

## VeChainThor

**Keys.** `m/44'/818'/0'/0/{account}`.

**Transfers.** VET, VTHO or a tracked VIP-180 token moves in one clause of a
dynamic-fee transaction (type `0x51`), signed over BLAKE2b-256. Its fee is
paid in VTHO, a VET transfer's too. The gas is the clause's intrinsic gas and
what a node's simulation at the next block uses, a fifth more (at least
15,000) when code runs; the max fee is twice the base fee plus the node's
priority fee; a base fee above 10^15 wei a gas (a hundred times the network's
floor) or a priority fee above the base fee is refused, and the VTHO balance
must cover the gas at the base fee and that tip, as nodes require. VTHO's
quoted maximum is its balance less the fee of a transfer whose amount is as
wide as the balance with no zero byte; with no recipient entered, or the sender
itself, VTHO is priced to an account that does not exist yet. A transfer whose
simulation reverts is refused. A transaction refers to the best block
and expires 60 blocks later. A mixed-case address needs its EIP-55 checksum.

**History.** The node's transfer logs for VET and `Transfer` events for VTHO and
tracked tokens, fees aside; no failed transfer is listed.

**Test network.** VeChainThor's testnet (chain tag `0x27`).

**Not offered.** Fee delegation (VIP-191), several clauses, contract calls and
memos.

## Filecoin

**Keys.** An `f1` secp256k1 account at `m/44'/461'/{account}'/0/0`. On
Calibration the wallet is a `t1` account at `m/44'/1'/{account}'/0/0`, as Glif
and Zondax derive it.

**Addresses.** A wallet pays `f0`, `f1`, `f2`, `f3` and `f410f` addresses: an
`f410f` address, or an `f0` or `f2` actor a verified node resolves to one, with
`InvokeEVM`, anything else with method 0. On Calibration the same are written
under `t`. The other network's prefix, `0x…`, mixed case or a non-canonical
address is refused.

**Transfers.** The message is DAG-CBOR, signed with recoverable secp256k1 over
BLAKE2b-256 of its CID. Gas is the node's estimate, its gas limit times fee cap
the reviewed fee, at most 0.07 FIL; the nonce is the node's next, read again
before signing and broadcasting. A quote for a recipient entered estimates the
transfer of the whole balance to it at the next nonce; with none entered, one
it cannot price or no FIL, it reserves 0.07 FIL, the most any message may pay,
and its fee basis says which of the three it is. The node must name the
wallet's network and its genesis before a build, a signature, a status read or
a broadcast.

**History.** Filfox's transfer list, fees aside; no failed transfer is listed.

**Test network.** Filecoin Calibration (`calibrationnet`).

## Tezos

**Keys.** A `tz1` Ed25519 account at SLIP-10 `m/44'/1729'/{account}'/0'`, as
Temple, Kukai and Umami derive it. A private key is also read as an `edsk…`
key: the seed, or the 64-byte key whose public half is checked.

**Transfers.** One transaction operation, with a reveal before it while the
account's key is unrevealed, forged here for the current protocol (026
Ushuaia2, `PtUSHuai…`; a network running another is refused) and signed over
BLAKE2b-256 of its watermarked bytes; the operation hash computed here must be
the node's. It pays `tz1` to `tz4` and `KT1` addresses (`tz5` is refused); an
unrevealed account's first transfer must go to a `tz` address. Gas and storage
come from simulating the operation (for an unrevealed account, the protocol's
fixed reveal and transfer gas and 257 bytes of storage to an empty account,
until signing simulates the batch), its fee from the protocol's minimal-fee
rule and 100 mutez more; the reviewed fee includes the most its storage can
burn (0.06425 XTZ to an empty account). A quote prices the transfer to the
recipient entered of the balance less the fee of a one-mutez transfer, so the
maximum's amount encodes no longer than the one priced; with no recipient
entered it prices one to an empty `tz` address, which a transfer to a contract
can exceed, and its fee basis says so. Before signing, the chain id, protocol,
branch, counter and reveal state are read again and the exact batch is
simulated with the signing key; a protocol switch at the next block refuses it.
The balance is the spendable one: staked tez are not counted.

**History.** TzKT's transactions, one row per operation group, fees aside; a
failed send is listed at the amount it asked for.

**Test network.** Tezos Shadownet (chain id `NetXsqzbfFenSTS`, on mainnet's
protocol; Ghostnet is shut down). Evidence is in
[its audit](../audits/networks/notes.md#tezos-shadownet-2026-11-30).

**Not offered.** FA1.2 and FA2 tokens, staking and memos. Evidence is in
[the 2026-11-24 audit](../audits/networks/notes.md#tezos-support-evidence--2026-11-24).

## Starknet

**Keys.** Derived as Argent X derives it: the Ethereum key at
`m/44'/60'/0'/0/0` seeds a second BIP-32 tree whose
`m/44'/9004'/0'/0/{account}` key is ground into a Stark key. A private key is
the Stark key alone, up to 64 hex digits below the curve order.

**Accounts.** A Ready (Argent X) account of class 0.4.0 whose address is that
class deployed with the wallet's Stark key.

**Addresses.** Hex of at most 64 digits, with or without `0x` and its leading
zeros, below the address bound; one in mixed case must carry starknet.js's
checksum case. An address that fits in 20 bytes is refused: an account's
address is a hash, so such a value is an Ethereum address, which would pad
to an account no key controls.

**Transfers.** STRK and ERC-20 tokens in v3 invoke
transactions, hashed with Poseidon and signed with Stark ECDSA; an account not
yet deployed deploys itself in the same review, at the next nonce before the
transfer's. Resource bounds and prices carry half again the node's estimate and
are paid in STRK.

**History.** None: no API Spectra speaks for Starknet serves address history,
built in or configured. The verified nodes serve balances, transfers and
finality.

**Test network.** Starknet Sepolia (`SN_SEPOLIA`, with mainnet's STRK contract
and account class).

**Not offered.** Another account class, a guardian, a changed owner key and
memos. Evidence is in [the 2026-11-24 audit](../audits/networks/notes.md#starknet-support-evidence--2026-11-24).

## Hedera

**Accounts.** A Hedera wallet is an existing account `0.0.N`: a key alone has
none. The account is found by its key on a verified mirror node, or named at
import, and accepted only when that one key is all it holds (key lists and
threshold keys are refused); a key that holds several accounts must name one.
No phrase is created for Hedera.

**Keys.** Ed25519 SLIP-10 `m/44'/3030'/0'/0'/{account}'` (default), ECDSA
`m/44'/3030'/0'/0/{account}` and EVM `m/44'/60'/0'/0/{account}`. A private key
is read as DER, and a bare 64-hex key is tried as Ed25519 and as ECDSA against
the network.

**Transfers.** A `CryptoTransfer` of HBAR whose fee bound is ten times the
$0.0001 base fee, in tinybars at the better of the current and next exchange
rates; or the reviewed bound where that is higher; a bound above 1 HBAR, from
the rate or the review, is refused. It is valid for 120 seconds from a start
set at signing, signed for three nodes of the address book and sent over gRPC
TLS pinned to each node's certificate hash. Refused at build and again before
signing: a recipient that does not exist, is deleted or requires its own
signature, a payment to the sender itself, and a balance below the amount and
the fee bound.

**Memos.** A memo of up to 100 bytes, with no zero byte. Hedera has no flag
that requires one. A scanned code's `memo` comes with its address.

**History.** The mirror node's crypto transfers net of the fee, and staking
rewards; no failed transfer is listed.

**Test network.** Hedera Testnet (ledger id `0x01` in account checksums, and the
first record file of its 2024-02-01 reset, which a later reset replaces until
Spectra's is updated).

**Not offered.** HTS tokens, staking, contracts and account creation.

Evidence for the Algorand, VeChainThor, Filecoin, Tezos, Starknet and Hedera
test networks is in [the 2026-11-30 audit](../audits/networks/notes.md#five-account-test-networks-2026-11-30).
