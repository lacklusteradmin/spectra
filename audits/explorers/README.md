# Block explorers

Each network's built-in explorer and the newest check of its address page:
the page was fetched with a browser user agent, following redirects, for an
address the CLI derived on that network, and a page refused by bot protection
was opened in a browser where it allowed it. Transaction pages have not been
checked.

[explorers.json](explorers.json) holds each checked URL and its result.

| Network | Explorer | Address page | Checked |
|---|---|---|---|
| Bitcoin (`bitcoin`) | Mempool | 200 | 2026-10-07 |
| Bitcoin Cash (`bitcoin-cash`) | Blockchair | 401 (not confirmed live: bot protection refused the probe and a browser alike) | 2026-10-07 |
| BSV (`bitcoin-sv`) | WhatsOnChain | 403 (not confirmed live: bot protection refused the probe and a browser alike) | 2026-10-07 |
| Litecoin (`litecoin`) | LitecoinSpace | 200 | 2026-10-07 |
| Dogecoin (`dogecoin`) | Dogechain | 200 | 2026-10-07 |
| Solana (`solana`) | Solscan | 403 (renders the account in a browser) | 2026-10-07 |
| TRON (`tron`) | TronScan | 403 (not confirmed live: bot protection refused the probe and a browser alike) | 2026-10-07 |
| XRP Ledger (`xrp`) | XRP Explorer | 200 | 2026-10-07 |
| Cardano (`cardano`) | Cardano Explorer | 200 | 2026-10-07 |
| Sui (`sui`) | Suiscan | 200 | 2026-10-07 |
| Aptos (`aptos`) | Aptos Explorer | 200 | 2026-10-07 |
| TON (`ton`) | Tonviewer | 200 | 2026-10-07 |
| NEAR (`near`) | NearBlocks | 200 | 2026-10-07 |
| Polkadot Asset Hub (`polkadot`) | Subscan | 200 | 2026-10-07 |
| Stellar (`stellar`) | Stellar Expert | 200 | 2026-10-07 |
| Monero (`monero`) | Monero Explorer | no address page: Monero's chain does not show addresses | 2026-10-07 |
| Internet Computer (`internet-computer`) | ICP Dashboard | 200 | 2026-10-07 |
| Ethereum (`ethereum`) | Etherscan | 200 | 2026-10-07 |
| Ethereum Classic (`ethereum-classic`) | Blockscout | 200 | 2026-10-07 |
| Arbitrum One (`arbitrum`) | Arbiscan | 403 (not confirmed live: bot protection refused the probe; the same /address/ route answered 200 on etherscan.io, basescan.org, polygonscan.com and the other Etherscan-family explorers above) | 2026-10-07 |
| OP Mainnet (`optimism`) | Optimism Etherscan | 403 (not confirmed live: bot protection refused the probe; the same /address/ route answered 200 on etherscan.io, basescan.org, polygonscan.com and the other Etherscan-family explorers above) | 2026-10-07 |
| BNB Smart Chain (`bnb`) | BscScan | 403 (not confirmed live: bot protection refused the probe; the same /address/ route answered 200 on etherscan.io, basescan.org, polygonscan.com and the other Etherscan-family explorers above) | 2026-10-07 |
| Avalanche C-Chain (`avalanche`) | Snowtrace | 202 (not confirmed live: bot protection refused the probe; the same /address/ route answered 200 on etherscan.io, basescan.org, polygonscan.com and the other Etherscan-family explorers above) | 2026-10-07 |
| HyperEVM (`hyperliquid`) | Hyperliquid Explorer | 200 | 2026-10-07 |
| Base (`base`) | BaseScan | 200 | 2026-10-07 |
| Linea (`linea`) | LineaScan | 200 | 2026-10-07 |
| Scroll (`scroll`) | ScrollScan | 200 | 2026-10-07 |
| Mantle (`mantle`) | MantleScan | 200 | 2026-10-07 |
| Polygon PoS (`polygon`) | PolygonScan | 200 | 2026-10-07 |
| Zcash (`zcash`) | Zcash Explorer | 200 (replaced: the former explorer did not answer; this one serves its transaction and address pages (200 for a mined transaction and for this address)) | 2026-10-07 |
| Bitcoin Gold (`bitcoin-gold`) | BTG Explorer | 200 (replaced: the former explorer did not answer; this one serves its transaction and address pages (200 for a mined transaction and for this address)) | 2026-10-07 |
| Decred (`decred`) | dcrdata | 200 | 2026-10-07 |
| Kaspa (`kaspa`) | Kaspa Explorer | 403 (not confirmed live: bot protection refused the probe and a browser alike) | 2026-10-07 |
| Sei (`sei`) | Seitrace | 521 (the explorer itself was down at the time of the check (its transaction pages too)) | 2026-10-07 |
| Celo (`celo`) | CeloScan | 200 | 2026-10-07 |
| Cronos EVM (`cronos`) | CronoScan | 200 | 2026-10-07 |
| opBNB (`opbnb`) | opBNBScan | 200 | 2026-10-07 |
| ZKsync Era (`zksync-era`) | zkSync Explorer | 200 | 2026-10-07 |
| Sonic (`sonic`) | SonicScan | 200 | 2026-10-07 |
| Berachain (`berachain`) | BeraScan | 403 (not confirmed live: bot protection refused the probe; the same /address/ route answered 200 on etherscan.io, basescan.org, polygonscan.com and the other Etherscan-family explorers above) | 2026-10-07 |
| Unichain (`unichain`) | UniScan | 200 | 2026-10-07 |
| Ink (`ink`) | Ink Explorer | 200 | 2026-10-07 |
| Dash (`dash`) | Dash Insight | 404 (renders the address and its transactions in a browser; the server answers 404 to every deep link, the transaction page included, and the page script routes it) | 2026-10-07 |
| X Layer (`x-layer`) | OKX X Layer Explorer | 200 | 2026-10-07 |
| Bittensor (`bittensor`) | Taostats | 200 | 2026-10-07 |
| Plasma (`plasma`) | PlasmaScan | 200 | 2026-10-07 |
| Monad (`monad`) | Monadscan | 200 | 2026-10-07 |
| World Chain (`world-chain`) | Worldscan | 200 | 2026-10-07 |
| Kaia (`kaia`) | KaiaScan | — | not checked |
| XDC Network (`xdc`) | XDCScan | — | not checked |
| Robinhood Chain (`robinhood-chain`) | Blockscout | — | not checked |
| Kava EVM (`kava-evm`) | Kavascan | — | not checked |
| Chiliz Chain (`chiliz`) | Chiliz Explorer | — | not checked |
| Stable (`stable`) | Stablescan | — | not checked |
| Arc (`arc`) | Arc Explorer | — | not checked |
| Manta Pacific (`manta-pacific`) | Manta Pacific Explorer | — | not checked |
| Metis Andromeda (`metis`) | Metis Explorer | — | not checked |
| Flare (`flare`) | Flare Explorer | — | not checked |
| Katana (`katana`) | Katanascan | — | not checked |
| MegaETH (`megaeth`) | MegaETH Etherscan | — | not checked |
| Merlin Chain (`merlin`) | Merlin Scan | — | not checked |
| peaq (`peaq`) | Subscan | — | not checked |
| Somnia (`somnia`) | Somnia Explorer | — | not checked |
| 0G (`0g`) | 0G Chainscan | — | not checked |
| Kusama Asset Hub (`kusama`) | Subscan | — | not checked |
| Astar (`astar`) | Subscan | — | not checked |
| Algorand (`algorand`) | Allo | — | not checked |
| VeChainThor (`vechain`) | VeChain Explorer | — | not checked |
| Filecoin (`filecoin`) | Filfox | — | not checked |
| Tezos (`tezos`) | TzKT | — | not checked |
| Starknet (`starknet`) | Voyager | — | not checked |
| Hedera (`hedera`) | HashScan | — | not checked |
| Bitcoin Testnet 3 (`bitcoin-testnet`) | Mempool | 200 | 2026-10-07 |
| Bitcoin Testnet 4 (`bitcoin-testnet-4`) | Mempool | 200 | 2026-10-07 |
| Bitcoin Signet (`bitcoin-signet`) | Mempool | 200 | 2026-10-07 |
| Litecoin Testnet (`litecoin-testnet`) | LitecoinSpace | 200 | 2026-10-07 |
| Bitcoin Cash Testnet 3 (`bitcoin-cash-testnet`) | Loping | 429 (rate limited at the time of the check) | 2026-10-07 |
| BSV Testnet (`bitcoin-sv-testnet`) | WhatsOnChain | 403 (not confirmed live: bot protection refused the probe and a browser alike) | 2026-10-07 |
| Dogecoin Testnet (`dogecoin-testnet`) | Blockexplorer.one | 200 | 2026-10-07 |
| Zcash Testnet (`zcash-testnet`) | Zcash Explorer | 200 | 2026-10-07 |
| Decred Testnet 3 (`decred-testnet`) | dcrdata | 503 (the explorer itself was down at the time of the check (its transaction pages too)) | 2026-10-07 |
| Dash Testnet (`dash-testnet`) | Dash Insight | 404 (renders the address page in a browser; same 404-then-route as mainnet) | 2026-10-07 |
| Ethereum Sepolia (`ethereum-sepolia`) | Etherscan | 200 | 2026-10-07 |
| Ethereum Hoodi (`ethereum-hoodi`) | Etherscan | 403 (not confirmed live: bot protection refused the probe; the same /address/ route answered 200 on etherscan.io, basescan.org, polygonscan.com and the other Etherscan-family explorers above) | 2026-10-07 |
| Arbitrum Sepolia (`arbitrum-sepolia`) | Arbiscan | 403 (not confirmed live: bot protection refused the probe; the same /address/ route answered 200 on etherscan.io, basescan.org, polygonscan.com and the other Etherscan-family explorers above) | 2026-10-07 |
| OP Sepolia (`optimism-sepolia`) | Optimism Etherscan | 200 | 2026-10-07 |
| Base Sepolia (`base-sepolia`) | BaseScan | 403 (not confirmed live: bot protection refused the probe; the same /address/ route answered 200 on etherscan.io, basescan.org, polygonscan.com and the other Etherscan-family explorers above) | 2026-10-07 |
| BNB Smart Chain Testnet (`bnb-testnet`) | BscScan | 403 (not confirmed live: bot protection refused the probe; the same /address/ route answered 200 on etherscan.io, basescan.org, polygonscan.com and the other Etherscan-family explorers above) | 2026-10-07 |
| Avalanche Fuji C-Chain (`avalanche-fuji`) | Snowtrace | 403 (not confirmed live: bot protection refused the probe; the same /address/ route answered 200 on etherscan.io, basescan.org, polygonscan.com and the other Etherscan-family explorers above) | 2026-10-07 |
| Polygon PoS Amoy (`polygon-amoy`) | PolygonScan | 200 | 2026-10-07 |
| HyperEVM Testnet (`hyperliquid-testnet`) | Hyperliquid Explorer | 200 | 2026-10-07 |
| Linea Sepolia (`linea-sepolia`) | LineaScan | 200 | 2026-10-07 |
| Celo Sepolia (`celo-sepolia`) | Blockscout | 200 | 2026-10-07 |
| Cronos EVM Testnet (`cronos-testnet`) | Cronos Explorer | 200 | 2026-10-07 |
| ZKsync Era Sepolia (`zksync-era-sepolia`) | zkSync Explorer | 200 | 2026-10-07 |
| Sonic Testnet (`sonic-testnet`) | SonicScan | 200 | 2026-10-07 |
| Ink Sepolia (`ink-sepolia`) | Ink Explorer | 200 | 2026-10-07 |
| X Layer Testnet (`x-layer-testnet`) | OKX X Layer Explorer | 200 | 2026-10-07 |
| Ethereum Classic Mordor (`ethereum-classic-mordor`) | Blockscout | 200 | 2026-10-07 |
| TRON Nile (`tron-nile`) | TronScan | 403 (not confirmed live: bot protection refused the probe and a browser alike) | 2026-10-07 |
| Solana Devnet (`solana-devnet`) | Solscan | 403 (not confirmed live: bot protection refused the probe; the mainnet account page rendered in a browser, and the cluster parameter is the one the transaction page already uses) | 2026-10-07 |
| XRP Ledger Testnet (`xrp-testnet`) | XRP Explorer | 200 | 2026-10-07 |
| Stellar Testnet (`stellar-testnet`) | Stellar Expert | 200 | 2026-10-07 |
| Cardano Preprod (`cardano-preprod`) | Cardano Explorer | 200 | 2026-10-07 |
| Sui Testnet (`sui-testnet`) | Suiscan | 200 | 2026-10-07 |
| Aptos Testnet (`aptos-testnet`) | Aptos Explorer | 200 | 2026-10-07 |
| TON Testnet (`ton-testnet`) | Tonviewer | 200 | 2026-10-07 |
| NEAR Testnet (`near-testnet`) | NearBlocks | 200 | 2026-10-07 |
| Westend Asset Hub (`polkadot-westend`) | Subscan | 200 | 2026-10-07 |
| Monero Stagenet (`monero-stagenet`) | Monero Explorer | no address page: Monero's chain does not show addresses | 2026-10-07 |
| Cosmos Hub Testnet (`cosmos-hub-testnet`) | Mintscan | — | not checked |
| Osmosis Testnet (`osmosis-testnet`) | Mintscan | — | not checked |
| Injective Testnet (`injective-testnet`) | Mintscan | — | not checked |
| 0G Galileo (`0g-galileo`) | 0G Chainscan | — | not checked |
| Tezos Shadownet (`tezos-shadownet`) | TzKT | — | not checked |
| Algorand TestNet (`algorand-testnet`) | Lora | — | not checked |
| Hedera Testnet (`hedera-testnet`) | HashScan | — | not checked |
| Starknet Sepolia (`starknet-sepolia`) | Voyager | — | not checked |
| Filecoin Calibration (`filecoin-calibration`) | Filfox | — | not checked |
| VeChainThor Testnet (`vechain-testnet`) | VeChain Explorer | — | not checked |
| Peercoin (`peercoin`) | Peercoin Blockbook | 200 | 2026-10-07 |
| Cosmos Hub (`cosmos-hub`) | Mintscan | — | not checked |
| Celestia (`celestia`) | Mintscan | — | not checked |
| dYdX Chain (`dydx`) | Mintscan | — | not checked |
| Terra (`terra`) | Mintscan | — | not checked |
| Kava (`kava`) | Mintscan | — | not checked |
| Injective (`injective`) | Mintscan | — | not checked |
| Akash (`akash`) | Mintscan | — | not checked |
| Babylon Genesis (`babylon`) | Mintscan | — | not checked |
| Osmosis (`osmosis`) | Mintscan | — | not checked |
| Dymension (`dymension`) | ezstaking.app | — | not checked |
| Saga (`saga`) | Mintscan | — | not checked |
| Allora (`allora`) | Allora Explorer | — | not checked |
| BandChain (`band`) | Mintscan | — | not checked |
| Peercoin Testnet (`peercoin-testnet`) | Peercoin Testnet Blockbook | 200 | 2026-10-07 |
| Qtum (`qtum`) | Qtum.info | — | not checked |
| Fractal Bitcoin (`fractal-bitcoin`) | Fractal Mempool | — | not checked |
| eCash (`ecash`) | eCash Explorer | — | not checked |
| DigiByte (`digibyte`) | DigiExplorer | — | not checked |
