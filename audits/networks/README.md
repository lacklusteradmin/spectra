# Networks

Every network in `core/data/chains.toml` and when its facts were last
checked: chain identity, keys, fee rules, protocol parameters and upgrades.
Each check was read-only: nothing was signed or broadcast. "Checked" is the
newest check; the column before it lists each check with its date.

| File | What it holds |
|---|---|
| [network-facts.json](network-facts.json) | Per Cosmos SDK network: chain id, software, keys, fees, parameters, block time, and each endpoint's answers. |
| [evidence.json](evidence.json) | EVM and Substrate probes, OP Stack and Zcash sources, network identities, CIP-113 deployments, NEAR receipts, Tron TRC-10 rules. |
| [op-stack/](op-stack/) | The OP Stack networks' configurations. |
| [notes.md](notes.md) | What each check found and the registry encodes. |

| Network | What was checked | Checked |
|---|---|---|
| Bitcoin (`bitcoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Ethereum (`ethereum`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Solana (`solana`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| Dogecoin (`dogecoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| XRP Ledger (`xrp`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| Litecoin (`litecoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Bitcoin Cash (`bitcoin-cash`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| TRON (`tron`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04; TRC-10 fees and name activation (evidence.json) 2026-10-04 | 2026-11-26 |
| Stellar (`stellar`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Cardano (`cardano`) | CIP-113 deployment (evidence.json `cip113_deployments`) 2026-12-02; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-02 |
| Polkadot Asset Hub (`polkadot`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; metadata hash compiled into the runtime and core's confirmed on it (notes.md) 2026-12-12 | 2026-12-12 |
| Arbitrum One (`arbitrum`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| OP Mainnet (`optimism`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-11-26 |
| Avalanche C-Chain (`avalanche`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Sui (`sui`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| Aptos (`aptos`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| TON (`ton`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| NEAR (`near`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| Internet Computer (`internet-computer`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Monero (`monero`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Base (`base`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-11-26 |
| Ethereum Classic (`ethereum-classic`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| BSV (`bitcoin-sv`) | P2SH outputs (notes.md) 2026-12-03; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-03 |
| BNB Smart Chain (`bnb`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| HyperEVM (`hyperliquid`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Polygon PoS (`polygon`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Linea (`linea`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Scroll (`scroll`) | rollup fees (notes.md) 2026-12-03; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-03 |
| Mantle (`mantle`) | rollup fees (notes.md) 2026-12-03; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-03 |
| Zcash (`zcash`) | NU7 activation (evidence.json) 2026-11-29; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-29 |
| Bitcoin Gold (`bitcoin-gold`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Decred (`decred`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Kaspa (`kaspa`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Sei (`sei`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Celo (`celo`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-11-26 |
| Cronos EVM (`cronos`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| opBNB (`opbnb`) | tip floor (notes.md) 2026-11-29; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-29 |
| ZKsync Era (`zksync-era`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Sonic (`sonic`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Berachain (`berachain`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Unichain (`unichain`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-11-26 |
| Ink (`ink`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-11-26 |
| Dash (`dash`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| X Layer (`x-layer`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Bittensor (`bittensor`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; metadata hash compiled into the runtime and core's confirmed on it (notes.md) 2026-12-12 | 2026-12-12 |
| Plasma (`plasma`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Monad (`monad`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| World Chain (`world-chain`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-11-26 |
| Peercoin (`peercoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; protocol rules (notes.md) 2026-10-04 | 2026-11-26 |
| Kaia (`kaia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| XDC Network (`xdc`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Robinhood Chain (`robinhood-chain`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Kava EVM (`kava-evm`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Chiliz Chain (`chiliz`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Stable (`stable`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Arc (`arc`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Manta Pacific (`manta-pacific`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Metis Andromeda (`metis`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Flare (`flare`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Katana (`katana`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| MegaETH (`megaeth`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Merlin Chain (`merlin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| peaq (`peaq`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Somnia (`somnia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| 0G (`0g`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-11-26 |
| Cosmos Hub (`cosmos-hub`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Celestia (`celestia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| dYdX Chain (`dydx`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Terra (`terra`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Kava (`kava`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Injective (`injective`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Akash (`akash`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Babylon Genesis (`babylon`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Osmosis (`osmosis`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Dymension (`dymension`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Saga (`saga`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Allora (`allora`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| BandChain (`band`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Kusama Asset Hub (`kusama`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; runtime, fees, accounts (evidence.json) 2026-11-24; metadata hash compiled into the runtime and core's confirmed on it (notes.md) 2026-12-12 | 2026-12-12 |
| Astar (`astar`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; runtime, fees, accounts (evidence.json) 2026-11-24; metadata hash compiled into the runtime and core's confirmed on it (notes.md) 2026-12-12 | 2026-12-12 |
| Algorand (`algorand`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Qtum (`qtum`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Fractal Bitcoin (`fractal-bitcoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| eCash (`ecash`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| DigiByte (`digibyte`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| VeChainThor (`vechain`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Filecoin (`filecoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Tezos (`tezos`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; protocol, accounts, fees (notes.md) 2026-11-24; protocol 026 (`PtUSHuai…`): its source against 025's, constants, simulations and included operations (notes.md) 2026-12-12 | 2026-12-12 |
| Starknet (`starknet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; protocol, accounts, fees (notes.md) 2026-11-24 | 2026-11-26 |
| Hedera (`hedera`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Bitcoin Testnet 3 (`bitcoin-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Bitcoin Testnet 4 (`bitcoin-testnet-4`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Bitcoin Signet (`bitcoin-signet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Litecoin Testnet (`litecoin-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Bitcoin Cash Testnet 3 (`bitcoin-cash-testnet`) | — | not checked |
| BSV Testnet (`bitcoin-sv-testnet`) | P2SH outputs (notes.md) 2026-12-03; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-03 |
| Dogecoin Testnet (`dogecoin-testnet`) | — | not checked |
| Zcash Testnet (`zcash-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Decred Testnet 3 (`decred-testnet`) | — | not checked |
| Kaspa Testnet 10 (`kaspa-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Dash Testnet (`dash-testnet`) | — | not checked |
| Peercoin Testnet (`peercoin-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; protocol rules (notes.md) 2026-10-04 | 2026-11-26 |
| Ethereum Sepolia (`ethereum-sepolia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Ethereum Hoodi (`ethereum-hoodi`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Arbitrum Sepolia (`arbitrum-sepolia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| OP Sepolia (`optimism-sepolia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-11-26 |
| Base Sepolia (`base-sepolia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-11-26 |
| BNB Smart Chain Testnet (`bnb-testnet`) | tip floor (notes.md) 2026-11-29; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-29 |
| Avalanche Fuji C-Chain (`avalanche-fuji`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Polygon PoS Amoy (`polygon-amoy`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| HyperEVM Testnet (`hyperliquid-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Linea Sepolia (`linea-sepolia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Celo Sepolia (`celo-sepolia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-11-26 |
| Cronos EVM Testnet (`cronos-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| ZKsync Era Sepolia (`zksync-era-sepolia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Sonic Testnet (`sonic-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Ink Sepolia (`ink-sepolia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-11-26 |
| X Layer Testnet (`x-layer-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Ethereum Classic Mordor (`ethereum-classic-mordor`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| TRON Nile (`tron-nile`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04; TRC-10 fees and name activation (evidence.json) 2026-10-04 | 2026-11-26 |
| Solana Devnet (`solana-devnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| XRP Ledger Testnet (`xrp-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| Stellar Testnet (`stellar-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Cardano Preprod (`cardano-preprod`) | CIP-113 deployment (evidence.json `cip113_deployments`) 2026-12-02; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-02 |
| Sui Testnet (`sui-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| Aptos Testnet (`aptos-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| TON Testnet (`ton-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| NEAR Testnet (`near-testnet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Westend Asset Hub (`polkadot-westend`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; metadata hash compiled into the runtime and core's confirmed on it (notes.md) 2026-12-12 | 2026-12-12 |
| Monero Stagenet (`monero-stagenet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Cosmos Hub Testnet (`cosmos-hub-testnet`) | chain id, keys, fees, parameters (network-facts.json) 2026-11-30 | 2026-11-30 |
| Osmosis Testnet (`osmosis-testnet`) | chain id, keys, fees, parameters (network-facts.json) 2026-11-30 | 2026-11-30 |
| Injective Testnet (`injective-testnet`) | chain id, keys, fees, parameters (network-facts.json) 2026-11-30 | 2026-11-30 |
| 0G Galileo (`0g-galileo`) | identity, protocol, fees (notes.md) 2026-11-30 | 2026-11-30 |
| Tezos Shadownet (`tezos-shadownet`) | identity, protocol, fees (notes.md) 2026-11-30; protocol 026 read (notes.md) 2026-12-12 | 2026-12-12 |
| Algorand TestNet (`algorand-testnet`) | identity and parameters (notes.md) 2026-11-30 | 2026-11-30 |
| Hedera Testnet (`hedera-testnet`) | identity and parameters (notes.md) 2026-11-30 | 2026-11-30 |
| Starknet Sepolia (`starknet-sepolia`) | identity and parameters (notes.md) 2026-11-30 | 2026-11-30 |
| Filecoin Calibration (`filecoin-calibration`) | identity and parameters (notes.md) 2026-11-30 | 2026-11-30 |
| VeChainThor Testnet (`vechain-testnet`) | identity and parameters (notes.md) 2026-11-30 | 2026-11-30 |

## No longer supported

| Network | What was checked | Checked |
|---|---|---|
| Blast (`blast`) | shutdown: Blast's services and public endpoints (notes.md) | 2026-11-27 |
