# Test network faucets

Each test network's faucet, the newest check of it, and who runs it. A faucet
is chosen in this order: the network's own, then one its docs link, then a
long-running community faucet; a network whose faucet could not be confirmed
has none in `core/data/chains.toml`. Each page was loaded live and read for
the text naming its network; nothing was submitted and no wallet connected.

[faucets.json](faucets.json) holds every row with what confirmed it and, under
`earlier`, any check a newer one replaced. `core/src/catalog/chains.rs` tests
that each test network's faucet is the one listed there.

| Network | Faucet | Operator | Checked |
|---|---|---|---|
| Bitcoin Testnet 3 (`bitcoin-testnet`) | https://coinfaucet.eu/en/btc-testnet/ | coinfaucet.eu | 2026-10-07 |
| Bitcoin Testnet 4 (`bitcoin-testnet-4`) | https://coinfaucet.eu/en/btc-testnet4/ | coinfaucet.eu | 2026-10-07 |
| Bitcoin Signet (`bitcoin-signet`) | https://alt.signetfaucet.com/ | bublina.eu.org | 2026-10-07 |
| Litecoin Testnet (`litecoin-testnet`) | https://cypherfaucet.com/ltc-testnet | CypherFaucet | 2026-10-07 |
| Bitcoin Cash Testnet 3 (`bitcoin-cash-testnet`) | https://tbch.googol.cash/ | googol.cash | 2026-10-07 |
| BSV Testnet (`bitcoin-sv-testnet`) | https://bsvfaucet.com/ | BSV Association | 2026-10-07 |
| Dogecoin Testnet (`dogecoin-testnet`) | none confirmed |  | 2026-10-07 |
| Zcash Testnet (`zcash-testnet`) | https://faucet.testnet.valargroup.dev/ | Valar Group | 2026-10-07 |
| Decred Testnet 3 (`decred-testnet`) | none confirmed | Decred project | 2026-10-07 |
| Kaspa Testnet 10 (`kaspa-testnet`) | none confirmed | Kaspa | 2026-10-07 |
| Dash Testnet (`dash-testnet`) | https://faucet.testnet.networks.dash.org/ | Dash Core Group | 2026-10-07 |
| Peercoin Testnet (`peercoin-testnet`) | https://faucet.peercoinexplorer.net/ | peercoinexplorer.net | 2026-10-07 |
| Ethereum Sepolia (`ethereum-sepolia`) | https://sepolia-faucet.pk910.de/ | pk910 PoWFaucet | 2026-10-07 |
| Ethereum Hoodi (`ethereum-hoodi`) | https://hoodi-faucet.pk910.de/ | pk910 PoWFaucet | 2026-10-07 |
| Arbitrum Sepolia (`arbitrum-sepolia`) | https://www.alchemy.com/faucets/arbitrum-sepolia | Alchemy | 2026-10-07 |
| OP Sepolia (`optimism-sepolia`) | https://console.optimism.io/faucet | OP Labs (Superchain Faucet) | 2026-10-07 |
| Base Sepolia (`base-sepolia`) | https://portal.cdp.coinbase.com/products/faucet | Coinbase Developer Platform | 2026-10-07 |
| BNB Smart Chain Testnet (`bnb-testnet`) | https://www.bnbchain.org/en/testnet-faucet | BNB Chain | 2026-10-07 |
| Avalanche Fuji C-Chain (`avalanche-fuji`) | https://core.app/tools/testnet-faucet/?subnet=c&token=c | Ava Labs (Core) | 2026-10-07 |
| Polygon PoS Amoy (`polygon-amoy`) | https://www.alchemy.com/faucets/polygon-amoy | Alchemy | 2026-10-07 |
| HyperEVM Testnet (`hyperliquid-testnet`) | https://faucet.quicknode.com/hyperliquid/testnet | QuickNode | 2026-10-07 |
| Linea Sepolia (`linea-sepolia`) | https://ethfaucet.com/networks/linea | ETH Faucet by BringID | 2026-10-07 |
| Celo Sepolia (`celo-sepolia`) | https://cloud.google.com/application/web3/faucet/celo/sepolia | Google Cloud Web3 | 2026-11-30 |
| Cronos EVM Testnet (`cronos-testnet`) | https://faucet.cronos.com/ | Cronos | 2026-10-07 |
| ZKsync Era Sepolia (`zksync-era-sepolia`) | https://www.alchemy.com/faucets/zksync-sepolia | Alchemy | 2026-10-07 |
| Sonic Testnet (`sonic-testnet`) | https://testnet.soniclabs.com/account | Sonic Labs | 2026-10-07 |
| Ink Sepolia (`ink-sepolia`) | https://console.optimism.io/faucet | OP Labs (Superchain Faucet) | 2026-10-07 |
| X Layer Testnet (`x-layer-testnet`) | https://web3.okx.com/xlayer/faucet | OKX | 2026-10-07 |
| Ethereum Classic Mordor (`ethereum-classic-mordor`) | https://faucet.etcmc-monitor.org/ | ETCMC.org | 2026-10-07 |
| TRON Nile (`tron-nile`) | https://nileex.io/join/getJoinPage | TRON | 2026-10-07 |
| Solana Devnet (`solana-devnet`) | https://faucet.solana.com/ | Solana Foundation | 2026-10-07 |
| XRP Ledger Testnet (`xrp-testnet`) | https://xrpl.org/resources/dev-tools/xrp-faucets | xrpl.org | 2026-10-07 |
| Stellar Testnet (`stellar-testnet`) | https://lab.stellar.org/account/fund | Stellar Development Foundation (Friendbot) | 2026-10-07 |
| Cardano Preprod (`cardano-preprod`) | https://docs.cardano.org/cardano-testnets/tools/faucet | Cardano docs | 2026-10-07 |
| Sui Testnet (`sui-testnet`) | https://faucet.sui.io/?network=testnet | Mysten Labs | 2026-10-07 |
| Aptos Testnet (`aptos-testnet`) | https://aptos.dev/network/faucet | Aptos Labs | 2026-10-07 |
| TON Testnet (`ton-testnet`) | https://t.me/testgiver_ton_bot | TON (Testgiver bot) | 2026-10-07 |
| NEAR Testnet (`near-testnet`) | https://docs.near.org/getting-started/faucet | NEAR | 2026-10-07 |
| Westend Asset Hub (`polkadot-westend`) | https://faucet.polkadot.io/westend?parachain=1000 | Parity | 2026-10-07 |
| Monero Stagenet (`monero-stagenet`) | https://cypherfaucet.com/xmr-stagenet | CypherFaucet | 2026-10-07 |
| Cosmos Hub Testnet (`cosmos-hub-testnet`) | https://faucet.polypore.xyz/ | Hypha (polypore.xyz), the testnet's coordinators | 2026-11-30 |
| Osmosis Testnet (`osmosis-testnet`) | https://faucet.testnet.osmosis.zone/ | Osmosis | 2026-11-30 |
| Injective Testnet (`injective-testnet`) | https://cloud.google.com/application/web3/faucet/injective/testnet | Google Cloud Web3 | 2026-11-30 |
| 0G Galileo (`0g-galileo`) | https://cloud.google.com/application/web3/faucet/0g/galileo | Google Cloud Web3 | 2026-11-30 |
| Tezos Shadownet (`tezos-shadownet`) | https://faucet.shadownet.teztnets.com/ | tacoinfra, for teztnets.com | 2026-11-30 |
| Algorand TestNet (`algorand-testnet`) | https://lora.algokit.io/testnet/fund | Algorand Foundation (AlgoKit Lora) | 2026-11-30 |
| Hedera Testnet (`hedera-testnet`) | https://portal.hedera.com/faucet | Hedera | 2026-11-30 |
| Starknet Sepolia (`starknet-sepolia`) | https://faucet.starknet.io/ | Starknet Foundation | 2026-11-30 |
| Filecoin Calibration (`filecoin-calibration`) | https://beryx.io/faucet | Zondax (Beryx) | 2026-11-30 |
| VeChainThor Testnet (`vechain-testnet`) | https://faucet.vecha.in/ | vecha.in | 2026-11-30 |
