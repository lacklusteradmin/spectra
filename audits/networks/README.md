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
| [evm-tips.json](evm-tips.json) | Per EVM network: the tips and gas prices its fee history shows, how far back it could be read, and the ceiling core holds a suggestion to. |
| [notes.md](notes.md) | What each check found and the registry encodes. |

| Network | What was checked | Checked |
|---|---|---|
| Bitcoin (`bitcoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Ethereum (`ethereum`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Solana (`solana`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| Dogecoin (`dogecoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| XRP Ledger (`xrp`) | payment and reserve rules (notes.md) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-12-15 |
| Litecoin (`litecoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Bitcoin Cash (`bitcoin-cash`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| TRON (`tron`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04; TRC-10 fees and name activation (evidence.json) 2026-10-04 | 2026-11-26 |
| Stellar (`stellar`) | payment and reserve rules (notes.md) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Cardano (`cardano`) | fee parameter ceilings (notes.md) 2026-12-15; CIP-113 deployment (evidence.json `cip113_deployments`) 2026-12-02; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Polkadot Asset Hub (`polkadot`) | nomination-pool unbond rule (notes.md) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; metadata hash compiled into the runtime and core's confirmed on it (notes.md) 2026-12-12 | 2026-12-15 |
| Arbitrum One (`arbitrum`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| OP Mainnet (`optimism`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-12-15 |
| Avalanche C-Chain (`avalanche`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Sui (`sui`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| Aptos (`aptos`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| TON (`ton`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| NEAR (`near`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; network identity (evidence.json) 2026-10-04 | 2026-11-26 |
| Internet Computer (`internet-computer`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Monero (`monero`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Base (`base`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-12-15 |
| Ethereum Classic (`ethereum-classic`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| BSV (`bitcoin-sv`) | P2SH outputs (notes.md) 2026-12-03; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-03 |
| BNB Smart Chain (`bnb`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| HyperEVM (`hyperliquid`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Polygon PoS (`polygon`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Linea (`linea`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Scroll (`scroll`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; rollup fees (notes.md) 2026-12-03; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Mantle (`mantle`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; rollup fees (notes.md) 2026-12-03; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Zcash (`zcash`) | NU7 activation (evidence.json) 2026-11-29; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-29 |
| Bitcoin Gold (`bitcoin-gold`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Decred (`decred`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Kaspa (`kaspa`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Sei (`sei`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Celo (`celo`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-12-15 |
| Cronos EVM (`cronos`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| opBNB (`opbnb`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; tip floor (notes.md) 2026-11-29; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| ZKsync Era (`zksync-era`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Sonic (`sonic`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Berachain (`berachain`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Unichain (`unichain`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-12-15 |
| Ink (`ink`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-12-15 |
| Dash (`dash`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| X Layer (`x-layer`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Bittensor (`bittensor`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; metadata hash compiled into the runtime and core's confirmed on it (notes.md) 2026-12-12 | 2026-12-12 |
| Plasma (`plasma`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Monad (`monad`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| World Chain (`world-chain`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-12-15 |
| Peercoin (`peercoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; protocol rules (notes.md) 2026-10-04 | 2026-11-26 |
| Kaia (`kaia`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| XDC Network (`xdc`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Robinhood Chain (`robinhood-chain`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Kava EVM (`kava-evm`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Chiliz Chain (`chiliz`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Stable (`stable`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Arc (`arc`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Manta Pacific (`manta-pacific`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Metis Andromeda (`metis`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Flare (`flare`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Katana (`katana`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| MegaETH (`megaeth`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Merlin Chain (`merlin`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| peaq (`peaq`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Somnia (`somnia`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| 0G (`0g`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, fees, transaction types, rollup fees (evidence.json) 2026-11-24 | 2026-12-15 |
| Cosmos Hub (`cosmos-hub`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Celestia (`celestia`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| dYdX Chain (`dydx`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Terra (`terra`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Kava (`kava`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Injective (`injective`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Akash (`akash`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Babylon Genesis (`babylon`) | registration gas (notes.md) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-12-15 |
| Osmosis (`osmosis`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Dymension (`dymension`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Saga (`saga`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Allora (`allora`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| BandChain (`band`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; chain id, keys, fees, parameters (network-facts.json) 2026-11-24 | 2026-11-26 |
| Kusama Asset Hub (`kusama`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; runtime, fees, accounts (evidence.json) 2026-11-24; metadata hash compiled into the runtime and core's confirmed on it (notes.md) 2026-12-12 | 2026-12-12 |
| Astar (`astar`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; runtime, fees, accounts (evidence.json) 2026-11-24; metadata hash compiled into the runtime and core's confirmed on it (notes.md) 2026-12-12 | 2026-12-12 |
| Algorand (`algorand`) | fee rules (notes.md) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Qtum (`qtum`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Fractal Bitcoin (`fractal-bitcoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| eCash (`ecash`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| DigiByte (`digibyte`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| VeChainThor (`vechain`) | fee rules (notes.md) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Filecoin (`filecoin`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-11-26 |
| Tezos (`tezos`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; protocol, accounts, fees (notes.md) 2026-11-24; protocol 026 (`PtUSHuai…`): its source against 025's, constants, simulations and included operations (notes.md) 2026-12-12 | 2026-12-12 |
| Starknet (`starknet`) | every endpoint's network identity (../endpoints/identity.json) 2026-11-26; protocol, accounts, fees (notes.md) 2026-11-24 | 2026-11-26 |
| Hedera (`hedera`) | exchange-rate history (notes.md) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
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
| Ethereum Sepolia (`ethereum-sepolia`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Ethereum Hoodi (`ethereum-hoodi`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Arbitrum Sepolia (`arbitrum-sepolia`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| OP Sepolia (`optimism-sepolia`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-12-15 |
| Base Sepolia (`base-sepolia`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-12-15 |
| BNB Smart Chain Testnet (`bnb-testnet`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; tip floor (notes.md) 2026-11-29; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Avalanche Fuji C-Chain (`avalanche-fuji`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Polygon PoS Amoy (`polygon-amoy`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| HyperEVM Testnet (`hyperliquid-testnet`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Linea Sepolia (`linea-sepolia`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Celo Sepolia (`celo-sepolia`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-12-15 |
| Cronos EVM Testnet (`cronos-testnet`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| ZKsync Era Sepolia (`zksync-era-sepolia`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Sonic Testnet (`sonic-testnet`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Ink Sepolia (`ink-sepolia`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26; OP Stack configuration (op-stack/) 2026-10-04 | 2026-12-15 |
| X Layer Testnet (`x-layer-testnet`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
| Ethereum Classic Mordor (`ethereum-classic-mordor`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; every endpoint's network identity (../endpoints/identity.json) 2026-11-26 | 2026-12-15 |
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
| 0G Galileo (`0g-galileo`) | suggested tips and gas prices (evm-tips.json) 2026-12-15; identity, protocol, fees (notes.md) 2026-11-30 | 2026-12-15 |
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
