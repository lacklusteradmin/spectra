# Tokens

Every contract deployment in `core/data/tokens.toml` and
`core/data/testnet-tokens.toml`: where its identity comes from and when it was
last checked. A deployment is listed when its issuer names the exact
identifier on the exact network, or the official list of the bridge that mints
it does. "Checked" is the newest check of any kind: a source read, a re-read
of an earlier source or an on-chain read.

| File | What it holds |
|---|---|
| [sources.json](sources.json) | Every identity check of every deployment, newest first: the sources, verbatim excerpts, who mints it, and re-reads of earlier sources. |
| [reads.json](reads.json) | Every on-chain read at a fixed block: chain ID, bytecode, decimals, name, symbol, supply. |
| [excluded.json](excluded.json) | Every candidate left out, and why. |
| [evidence.json](evidence.json) | Bridge mappings and registries, the CoinGecko and CoinPaprika cross-check, the offline CLI check, the 2026-10-04 set-aside list, TRC-10 metadata. |
| [notes.md](notes.md) | What each check found and decided. |

## In the catalog

| Token | Network | Contract | Source | Checked |
|---|---|---|---|---|
| ETH | Starknet | `0x049d3657…9e004dc7` | [raw.githubusercontent.com](https://raw.githubusercontent.com/starknet-io/starknet-addresses/51b31a7854442e020508f2fc625078f65eb279d8/bridged_tokens/mainnet.json) | 2026-11-30 |
| POL | Ethereum | `0x455e53cb…4affc3f6` | [polygon.technology](https://polygon.technology/blog/polygon-2-0-milestone-pol-contracts-are-live-on-ethereum-mainnet) | 2026-11-30 |
| MNT | Ethereum | `0x3c3a81e8…c06bf354` | [raw.githubusercontent.com](https://raw.githubusercontent.com/mantlenetworkio/mantle/main/packages/sdk/src/utils/contracts.ts) | 2026-11-30 |
| CRO | Ethereum | `0xa0b73e1f…4c34450b` | [crypto.com](https://crypto.com/price/cronos) | 2026-11-30 |
| OKB | Ethereum | `0x75231f58…4342a86c` | [raw.githubusercontent.com](https://raw.githubusercontent.com/okx/xlayer-docs/be3e9444a50468aee5cf2c79b023df025007b817/developer/network-information/zkevm-contracts.mdx) | 2026-11-30 |
| 1INCH | Ethereum | `0x11111111…4120c302` | [1inch.com](https://1inch.com/tokens/bsc/1inch) | 2026-11-30 |
| 1INCH | Base | `0xc5fecc3a…1e111cbe` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/data/1INCH/data.json) | 2026-11-30 |
| 1INCH | Polygon PoS | `0x9c2c5fd7…f142394f` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| 1INCH | BNB Smart Chain | `0x11111111…4120c302` | [1inch.com](https://1inch.com/tokens/bsc/1inch) | 2026-11-30 |
| 1INCH | Avalanche C-Chain | `0xd5012815…8b28f267` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ava-labs/avalanche-bridge-resources/97e5c9339712704c7bdbc2de6df40315db5c5c7c/avalanche_contract_address.json) | 2026-11-30 |
| 2Z | Solana | `J6pQQ3FAcJ…h7feMfvd` | [doublezero.xyz](https://doublezero.xyz/journal/doublezero-launches-mainnet-beta-a-high-performance-global-network-for-distributed-systems-underpinned-by-2z-token) | 2026-12-01 |
| AAVE | Ethereum | `0x7fc66500…3e2ddae9` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/638316332f5dbf5ac7ad16383bcd9b6d7ff6c4bf/tokenlist.json) | 2026-11-30 |
| AAVE | Arbitrum One | `0xba5ddd1f…ce967196` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/638316332f5dbf5ac7ad16383bcd9b6d7ff6c4bf/tokenlist.json) | 2026-11-30 |
| AAVE | Base | `0x63706e40…d17f814b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/638316332f5dbf5ac7ad16383bcd9b6d7ff6c4bf/tokenlist.json) | 2026-11-30 |
| AAVE | OP Mainnet | `0x76fb31fb…950c9278` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/638316332f5dbf5ac7ad16383bcd9b6d7ff6c4bf/tokenlist.json) | 2026-11-30 |
| AAVE | Polygon PoS | `0xd6df932a…2b21c90b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/638316332f5dbf5ac7ad16383bcd9b6d7ff6c4bf/tokenlist.json) | 2026-11-30 |
| AAVE | Avalanche C-Chain | `0x63a72806…e5d386d9` | [raw.githubusercontent.com](https://raw.githubusercontent.com/bgd-labs/aave-address-book/6258193f6ddf06225a889aac7c356be3e31432c0/tokenlist.json) | 2026-11-30 |
| AAVE | Starknet | `0x02f5eb9a…580905d9` | [raw.githubusercontent.com](https://raw.githubusercontent.com/starknet-io/starknet-addresses/51b31a7854442e020508f2fc625078f65eb279d8/bridged_tokens/mainnet.json) | 2026-11-30 |
| AERO | Base | `0x3f5bf3ed…04a3a4ee` | [app.aero.xyz](https://app.aero.xyz/docs/security/) | 2026-11-30 |
| AIOZ | Ethereum | `0x626e8036…433cbf18` | [aioz.network](https://aioz.network/blog/aioz-network-proof-of-assets) | 2026-12-01 |
| AIOZ | BNB Smart Chain | `0x33d08d8c…9fc3741d` | [aioz.network](https://aioz.network/blog/aioz-network-proof-of-assets) | 2026-12-01 |
| APE | Ethereum | `0x4d224452…5d594381` | [docs.apechain.com](https://docs.apechain.com/ape-oft) | 2026-11-30 |
| APE | Solana | `C1MHyoTJpR…kEArFP1f` | [docs.apechain.com](https://docs.apechain.com/ape-oft) | 2026-11-30 |
| APE | Arbitrum One | `0x7f9fbf9b…828a1e98` | [docs.apechain.com](https://docs.apechain.com/ape-oft) | 2026-11-30 |
| APE | Polygon PoS | `0xb7b31a6b…3be70930` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| APE | BNB Smart Chain | `0x8f86a15e…daa82b79` | [docs.apechain.com](https://docs.apechain.com/ape-oft) | 2026-11-30 |
| APE | HyperEVM | `0xab113295…1265bbb0` | [docs.apechain.com](https://docs.apechain.com/ape-oft) | 2026-11-30 |
| APE | Robinhood Chain | `0x8f86a15e…daa82b79` | [docs.apechain.com](https://docs.apechain.com/ape-oft) | 2026-11-30 |
| APEPE | Polygon PoS | `0xa3f75166…6dd63d3a` | [apepe.gitbook.io](https://apepe.gitbook.io/ape-and-pepe/introducing-apepe/tokenomics.md) | 2026-11-30 |
| ARB | Ethereum | `0xb50721bc…45234ad1` | [docs.arbitrum.foundation](https://docs.arbitrum.foundation/deployment-addresses) | 2026-11-30 |
| ARB | Arbitrum One | `0x912ce591…e49e6548` | [docs.arbitrum.foundation](https://docs.arbitrum.foundation/deployment-addresses) | 2026-11-30 |
| ARKM | Ethereum | `0x6e2a43be…82b8b050` | [hub.snapshot.org](https://hub.snapshot.org/graphql) | 2026-12-01 |
| ASTER | BNB Smart Chain | `0x000ae314…734f556a` | [docs.asterdex.com](https://docs.asterdex.com/usdaster-token/overview.md) | 2026-11-30 |
| ATH | Ethereum | `0xbe0ed413…e6c5226b` | [docs.aethir.com](https://docs.aethir.com/aethir-tokenomics/token-overview) | 2026-12-01 |
| ATH | Arbitrum One | `0xc87b37a5…5a9d056c` | [docs.aethir.com](https://docs.aethir.com/aethir-tokenomics/token-overview) | 2026-12-01 |
| AUSD | Ethereum | `0x00000000…69a9012a` | [docs.agora.finance](https://docs.agora.finance/developer/contract-deployments.md) | 2026-11-30 |
| AUSD | Arbitrum One | `0x00000000…69a9012a` | [docs.agora.finance](https://docs.agora.finance/developer/contract-deployments.md) | 2026-11-30 |
| AUSD | Avalanche C-Chain | `0x00000000…69a9012a` | [docs.agora.finance](https://docs.agora.finance/developer/contract-deployments.md) | 2026-11-30 |
| AUSD | Base | `0x00000000…69a9012a` | [docs.agora.finance](https://docs.agora.finance/developer/contract-deployments.md) | 2026-11-30 |
| AUSD | Katana | `0x00000000…69a9012a` | [docs.agora.finance](https://docs.agora.finance/developer/contract-deployments.md) | 2026-11-30 |
| AUSD | Mantle | `0x00000000…69a9012a` | [docs.agora.finance](https://docs.agora.finance/developer/contract-deployments.md) | 2026-11-30 |
| AUSD | Monad | `0x00000000…69a9012a` | [docs.agora.finance](https://docs.agora.finance/developer/contract-deployments.md) | 2026-11-30 |
| AUSD | Polygon PoS | `0x00000000…69a9012a` | [docs.agora.finance](https://docs.agora.finance/developer/contract-deployments.md) | 2026-11-30 |
| AUSD | Solana | `AUSD1jCcCy…N4N2UEB9` | [docs.agora.finance](https://docs.agora.finance/developer/contract-deployments.md) | 2026-11-30 |
| AXL | Ethereum | `0x467719ad…45a5e5f3` | [api.axelarscan.io](https://api.axelarscan.io/api/getAssets) | 2026-12-01 |
| AXL | BNB Smart Chain | `0x8b1f4432…c96f1f65` | [api.axelarscan.io](https://api.axelarscan.io/api/getAssets) | 2026-12-01 |
| AXL | Polygon PoS | `0x6e4e6241…63358940` | [api.axelarscan.io](https://api.axelarscan.io/api/getAssets) | 2026-12-01 |
| AXL | Avalanche C-Chain | `0x44c78426…ce194c5d` | [api.axelarscan.io](https://api.axelarscan.io/api/getAssets) | 2026-12-01 |
| AXL | Arbitrum One | `0x23ee2343…e2c6810f` | [api.axelarscan.io](https://api.axelarscan.io/api/getAssets) | 2026-12-01 |
| AXL | OP Mainnet | `0x23ee2343…e2c6810f` | [api.axelarscan.io](https://api.axelarscan.io/api/getAssets) | 2026-12-01 |
| AXL | Base | `0x23ee2343…e2c6810f` | [api.axelarscan.io](https://api.axelarscan.io/api/getAssets) | 2026-12-01 |
| AXL | HyperEVM | `0xc4dc7171…66f11a79` | [raw.githubusercontent.com](https://raw.githubusercontent.com/axelarnetwork/axelar-configs/c16445b9d552fecd329ec93b99d01d7d3a5228f4/registry/mainnet/interchain/squid.tokenlist.json) | 2026-12-01 |
| AXS | Ethereum | `0xbb0e17ef…0327b28b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/config/data/ccip/v1_2_0/mainnet/tokens.json) | 2026-11-30 |
| AXS | Polygon PoS | `0x61bdd9c7…f2af5b7b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| AXS | BNB Smart Chain | `0x715d400f…d4d2f8a0` | [support.roninchain.com](https://support.roninchain.com/hc/en-us/articles/14036930487067-AXS-Not-Showing-in-MetaMask-Wallet) | 2026-11-30 |
| BABYDOGE | BNB Smart Chain | `0xc7486730…a902e8de` | [babydoge.com](https://babydoge.com/transparency/) | 2026-12-01 |
| BABYDOGE | Ethereum | `0xac57de9c…db0d460b` | [babydoge.com](https://babydoge.com/transparency/) | 2026-12-01 |
| BABYDOGE | Solana | `7dUKUopcNW…ufqhxann` | [babydoge.com](https://babydoge.com/transparency/) | 2026-12-01 |
| BABYDOGE | Base | `0x58ecef26…c475af33` | [babydoge.com](https://babydoge.com/transparency/) | 2026-12-01 |
| BABYDOGE | TON | `0:960e3e3d…c7b8e63f` | [babydoge.com](https://babydoge.com/transparency/) | 2026-12-01 |
| BAT | Ethereum | `0x0d8775f6…0d2887ef` | [basicattentiontoken.org](https://basicattentiontoken.org/faq/) | 2026-11-30 |
| BAT | Solana | `EPeUFDgHRx…Huux1Tpz` | [basicattentiontoken.org](https://basicattentiontoken.org/faq/) | 2026-11-30 |
| BAT | Polygon PoS | `0x3cef98bb…e967d219` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| BAT | Avalanche C-Chain | `0x98443b96…a4690588` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ava-labs/avalanche-bridge-resources/97e5c9339712704c7bdbc2de6df40315db5c5c7c/avalanche_contract_address.json) | 2026-11-30 |
| BEAM | Ethereum | `0x62d0a845…42b0bfce` | [raw.githubusercontent.com](https://raw.githubusercontent.com/BuildOnBeam/beam-docs/6804bb25d5da10aea9f620188e793e06f9eae5ca/pages/token/distribution.mdx) | 2026-11-30 |
| BEAM | BNB Smart Chain | `0x62d0a845…42b0bfce` | [raw.githubusercontent.com](https://raw.githubusercontent.com/BuildOnBeam/beam-docs/6804bb25d5da10aea9f620188e793e06f9eae5ca/pages/token/distribution.mdx) | 2026-11-30 |
| BEAM | Avalanche C-Chain | `0x62d0a845…42b0bfce` | [raw.githubusercontent.com](https://raw.githubusercontent.com/BuildOnBeam/beam-docs/6804bb25d5da10aea9f620188e793e06f9eae5ca/pages/token/distribution.mdx) | 2026-11-30 |
| BEAM | Base | `0x2a66d514…cbcd322a` | [raw.githubusercontent.com](https://raw.githubusercontent.com/BuildOnBeam/beam-docs/6804bb25d5da10aea9f620188e793e06f9eae5ca/pages/token/distribution.mdx) | 2026-11-30 |
| BGB | Ethereum | `0x54d22527…8ff90581` | [bitget.com](https://www.bitget.com/asia/activity-hub/BGB/intro) | 2026-11-30 |
| BONK | Solana | `DezXAZ8z7P…B1pPB263` | [web.archive.org](https://web.archive.org/web/20230201025341/https://www.bonkcoin.com/) | 2026-11-30 |
| BP | Solana | `BPxxfRCXkU…6fVBjPCy` | [learn.backpack.exchange](https://learn.backpack.exchange/blog/backpack-token-ticker-bp) | 2026-11-30 |
| BTT | TRON | `TAFjULxiVg…aGaqnVp4` | [medium.com](https://medium.com/@BitTorrent/launch-of-bttc-mainnet-and-btt-redenomination-plan-2eacfe26d22) | 2026-11-30 |
| BTTOLD | TRON | `1002000` | [medium.com](https://medium.com/@BitTorrent/launch-of-bttc-mainnet-and-btt-redenomination-plan-2eacfe26d22) | 2026-11-30 |
| BTW | BNB Smart Chain | `0x444045b0…fa35acaa` | [docs.bitway.com](https://docs.bitway.com/resources/btw-bitway-token.md) | 2026-11-30 |
| BTW | Ethereum | `0x3a63de35…2c16d25d` | [docs.bitway.com](https://docs.bitway.com/resources/btw-bitway-token.md) | 2026-11-30 |
| BUSD | Berachain | `0xfcbd14dc…c26d0dce` | [docs.berachain.com](https://docs.berachain.com/developers/deployed-contracts) | 2026-11-30 |
| CAKE | Ethereum | `0x152649ea…d6d4c898` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pancakeswap/pancake-developer/d620e1d0975fee8b55d9ada49fe8b68cc35dc234/docs/pages/contracts/cake/index.md) | 2026-11-30 |
| CAKE | Solana | `4qQeZ5LwSz…sWZp89HL` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pancakeswap/pancake-developer/d620e1d0975fee8b55d9ada49fe8b68cc35dc234/docs/pages/contracts/cake/index.md) | 2026-11-30 |
| CAKE | Base | `0x3055913c…942013a1` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pancakeswap/pancake-developer/d620e1d0975fee8b55d9ada49fe8b68cc35dc234/docs/pages/contracts/cake/index.md) | 2026-11-30 |
| CAKE | BNB Smart Chain | `0x0e09fabb…9e81ce82` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pancakeswap/pancake-developer/d620e1d0975fee8b55d9ada49fe8b68cc35dc234/docs/pages/contracts/cake/index.md) | 2026-11-30 |
| CAKE | Arbitrum One | `0x1b896893…d2c1ba2c` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pancakeswap/pancake-developer/d620e1d0975fee8b55d9ada49fe8b68cc35dc234/docs/pages/contracts/cake/index.md) | 2026-11-30 |
| CAKE | Linea | `0x0d1e753a…625befbe` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pancakeswap/pancake-developer/d620e1d0975fee8b55d9ada49fe8b68cc35dc234/docs/pages/contracts/cake/index.md) | 2026-11-30 |
| CAKE | opBNB | `0x2779106e…2ae22d1c` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pancakeswap/pancake-developer/d620e1d0975fee8b55d9ada49fe8b68cc35dc234/docs/pages/contracts/cake/index.md) | 2026-11-30 |
| CAKE | ZKsync Era | `0x3a287a06…f031cecd` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pancakeswap/pancake-developer/d620e1d0975fee8b55d9ada49fe8b68cc35dc234/docs/pages/contracts/cake/index.md) | 2026-11-30 |
| CAKE | Monad | `0xf59d81cd…031017a3` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pancakeswap/pancake-developer/d620e1d0975fee8b55d9ada49fe8b68cc35dc234/docs/pages/contracts/cake/index.md) | 2026-11-30 |
| CAKE | Aptos | `0x159df6b7…:cakeoft` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pancakeswap/pancake-developer/d620e1d0975fee8b55d9ada49fe8b68cc35dc234/docs/pages/contracts/cake/index.md) | 2026-11-30 |
| CBBTC | Ethereum | `0xcbb7c000…0eed33bf` | [coinbase.com](https://www.coinbase.com/cbbtc) | 2026-11-30 |
| CBBTC | Solana | `cbbtcf3aa2…qgw4iMij` | [coinbase.com](https://www.coinbase.com/cbbtc) | 2026-11-30 |
| CBBTC | Arbitrum One | `0xcbb7c000…0eed33bf` | [coinbase.com](https://www.coinbase.com/cbbtc) | 2026-11-30 |
| CBBTC | Base | `0xcbb7c000…0eed33bf` | [coinbase.com](https://www.coinbase.com/cbbtc) | 2026-11-30 |
| CBETH | Ethereum | `0xbe989514…1ea49704` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/data/cbETH/data.json) | 2026-11-30 |
| CBETH | Arbitrum One | `0x1debd73e…eae7732f` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_uniswap_labs.json) | 2026-11-30 |
| CBETH | Base | `0x2ae3f1ec…cf0dec22` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/data/cbETH/data.json) | 2026-11-30 |
| CBETH | OP Mainnet | `0xaddb6a04…78dcf3b2` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/data/cbETH/data.json) | 2026-11-30 |
| CBETH | Polygon PoS | `0x4b4327db…f35385f5` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| CETUS | Sui | `0x6864a6f9…s::cetus` | [cetus-1.gitbook.io](https://cetus-1.gitbook.io/cetus-docs/tokenomics/cetus) | 2026-11-30 |
| COMP | Ethereum | `0xc00e94cb…a7f26888` | [raw.githubusercontent.com](https://raw.githubusercontent.com/compound-finance/comet/f766f51583c23acc33b2a7824654ef2029a96804/deployments/mainnet/usdt/roots.json) | 2026-11-30 |
| COMP | Arbitrum One | `0x354a6da3…5c6c91de` | [raw.githubusercontent.com](https://raw.githubusercontent.com/compound-finance/comet/f766f51583c23acc33b2a7824654ef2029a96804/deployments/arbitrum/usdt/roots.json) | 2026-11-30 |
| COMP | Base | `0x9e1028f5…976840e0` | [raw.githubusercontent.com](https://raw.githubusercontent.com/compound-finance/comet/f766f51583c23acc33b2a7824654ef2029a96804/deployments/base/usds/roots.json) | 2026-11-30 |
| COMP | OP Mainnet | `0x7e7d4467…ad4910ee` | [raw.githubusercontent.com](https://raw.githubusercontent.com/compound-finance/comet/f766f51583c23acc33b2a7824654ef2029a96804/deployments/optimism/usdt/roots.json) | 2026-11-30 |
| COMP | Polygon PoS | `0x8505b9d2…837aef5c` | [raw.githubusercontent.com](https://raw.githubusercontent.com/compound-finance/comet/f766f51583c23acc33b2a7824654ef2029a96804/deployments/polygon/usdt/roots.json) | 2026-11-30 |
| COMP | Avalanche C-Chain | `0xc3048e19…906e2437` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ava-labs/avalanche-bridge-resources/97e5c9339712704c7bdbc2de6df40315db5c5c7c/avalanche_contract_address.json) | 2026-11-30 |
| COMP | Mantle | `0x52b7d885…82a3f17f` | [raw.githubusercontent.com](https://raw.githubusercontent.com/compound-finance/comet/f766f51583c23acc33b2a7824654ef2029a96804/deployments/mantle/usde/roots.json) | 2026-11-30 |
| COW | Ethereum | `0xdef1ca1f…15f497ab` | [raw.githubusercontent.com](https://raw.githubusercontent.com/cowprotocol/docs/7d3d3ba29515eb8778bd5b8e060202373c704798/docs/governance/token.md) | 2026-12-01 |
| COW | Arbitrum One | `0xcb8b5cd2…f5c87a04` | [raw.githubusercontent.com](https://raw.githubusercontent.com/cowprotocol/docs/7d3d3ba29515eb8778bd5b8e060202373c704798/docs/governance/token.md) | 2026-12-01 |
| COW | Base | `0xc694a91e…9b6dae69` | [raw.githubusercontent.com](https://raw.githubusercontent.com/cowprotocol/docs/7d3d3ba29515eb8778bd5b8e060202373c704798/docs/governance/token.md) | 2026-12-01 |
| COW | BNB Smart Chain | `0x5bfdaa3f…a02595b0` | [raw.githubusercontent.com](https://raw.githubusercontent.com/cowprotocol/docs/7d3d3ba29515eb8778bd5b8e060202373c704798/docs/governance/token.md) | 2026-12-01 |
| CRV | Ethereum | `0xd533a949…a034cd52` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/e29763d1e46a3f6b972ac692fc496a4f39dc6e20/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRV | Arbitrum One | `0x11cdb42b…fa034978` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/e29763d1e46a3f6b972ac692fc496a4f39dc6e20/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRV | OP Mainnet | `0x0994206d…0605fb53` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/e29763d1e46a3f6b972ac692fc496a4f39dc6e20/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRV | Base | `0x8ee73c48…67dd0415` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/e29763d1e46a3f6b972ac692fc496a4f39dc6e20/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRV | Avalanche C-Chain | `0xeebc562d…fae42a1b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/e29763d1e46a3f6b972ac692fc496a4f39dc6e20/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRV | BNB Smart Chain | `0x9996d027…b3d7355b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/e29763d1e46a3f6b972ac692fc496a4f39dc6e20/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRV | Celo | `0x75184c28…ae067fdc` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/d2065d3c28ea4a3006d147bd16508a9bb1e016ad/data/CRV/data.json) | 2026-11-30 |
| CRV | Mantle | `0xe265fc71…20eb8f75` | [raw.githubusercontent.com](https://raw.githubusercontent.com/mantlenetworkio/mantle-token-lists/3e0c8212bf12d6848dc6bd01be60b920bb576a5e/data/CRV/data.json) | 2026-11-30 |
| CRV | Polygon PoS | `0x172370d5…33a610af` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/e29763d1e46a3f6b972ac692fc496a4f39dc6e20/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRV | Sonic | `0x5af79133…40ebee35` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/e29763d1e46a3f6b972ac692fc496a4f39dc6e20/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRV | X Layer | `0x3d532082…d5246f89` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/curve-js/fdf70ea6af581790699a797e522360d27400c105/src/constants/coins/xlayer.ts) | 2026-11-30 |
| CRVUSD | Ethereum | `0xf939e0a0…57ac1b4e` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/182d2cdefe5d902dcfc13774b91a562a6f47f394/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRVUSD | Arbitrum One | `0x498bf2b1…3f99c1e5` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/182d2cdefe5d902dcfc13774b91a562a6f47f394/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRVUSD | Base | `0x417ac0e0…be60af93` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/182d2cdefe5d902dcfc13774b91a562a6f47f394/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRVUSD | OP Mainnet | `0xc52d7f23…2bddcbf6` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/182d2cdefe5d902dcfc13774b91a562a6f47f394/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRVUSD | Polygon PoS | `0xc4ce1d6f…ee6cb5d6` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/182d2cdefe5d902dcfc13774b91a562a6f47f394/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRVUSD | Sonic | `0x7fff4c4a…b2ccd270` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/182d2cdefe5d902dcfc13774b91a562a6f47f394/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CRVUSD | ZKsync Era | `0x43cd37cc…bfd62b86` | [raw.githubusercontent.com](https://raw.githubusercontent.com/curvefi/docs/182d2cdefe5d902dcfc13774b91a562a6f47f394/docs/user/cross-chain/supported-chains.md) | 2026-11-30 |
| CVX | Ethereum | `0x4e3fbd56…da5b9d2b` | [docs.convexfinance.com](https://docs.convexfinance.com/convexfinance/faq/contract-addresses.md) | 2026-12-01 |
| CVX | Arbitrum One | `0xaafcfd42…520829c5` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_uniswap_labs.json) | 2026-12-01 |
| CVX | Polygon PoS | `0x4257ea76…9fd72683` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-12-01 |
| DAI | Ethereum | `0x6b175474…95271d0f` | [chainlog.sky.money](https://chainlog.sky.money/api/mainnet/active.json) | 2026-11-30 |
| DAI | Base | `0x50c57259…917db0cb` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/d2065d3c28ea4a3006d147bd16508a9bb1e016ad/data/DAI/data.json) | 2026-11-30 |
| DAI | Polygon PoS | `0x8f3cf7ad…39c6a063` | [raw.githubusercontent.com](https://raw.githubusercontent.com/maticnetwork/polygon-token-list/28c3afa156d3ffb95cd553b4c4ef6e48ee7e3756/src/tokens/defaultTokens.json) | 2026-11-30 |
| DAI | Arbitrum One | `0xda10009c…c9000da1` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_arb_whitelist_era.json) | 2026-11-30 |
| DAI | OP Mainnet | `0xda10009c…c9000da1` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/optimism.tokenlist.json) | 2026-11-30 |
| DAI | Avalanche C-Chain | `0xd586e7f8…279d8d70` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ava-labs/avalanche-bridge-resources/97e5c9339712704c7bdbc2de6df40315db5c5c7c/avalanche_contract_address.json) | 2026-11-30 |
| DAI | Linea | `0x4af15ec2…f36b00d5` | [raw.githubusercontent.com](https://raw.githubusercontent.com/Consensys/linea-token-list/5b7fb76ba5e3db3ffc879f38ca8f0b82fa678ac9/json/linea-mainnet-token-shortlist.json) | 2026-11-30 |
| DAI | Scroll | `0xca77eb3f…9f764f97` | [raw.githubusercontent.com](https://raw.githubusercontent.com/scroll-tech/token-list/6eeaa26b136fb47fa2e895a50409d963af2adcdf/data/DAI/data.json) | 2026-11-30 |
| DAI | Unichain | `0x20cab320…19573f81` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/d2065d3c28ea4a3006d147bd16508a9bb1e016ad/data/DAI/data.json) | 2026-11-30 |
| DAI | Celo | `0xac177de2…d1f41abe` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/d2065d3c28ea4a3006d147bd16508a9bb1e016ad/data/DAI/data.json) | 2026-11-30 |
| DBR | Solana | `DBRiDgJAMs…R1DXnUu5` | [docs.debridge.com](https://docs.debridge.com/home/monetization/debridge-points) | 2026-12-01 |
| DEEP | Sui | `0xdeeb7a46…ep::deep` | [raw.githubusercontent.com](https://raw.githubusercontent.com/MystenLabs/sui-docs/8f3ae4dca1f0c29ac241069f2308ec58182a52e1/content/sui/onchain-finance/deepbook/deepbookv3/contract-information.mdx) | 2026-11-30 |
| DOGS | TON | `0:afc49cb8…99c1bf0c` | [dogs.dev](https://dogs.dev/_next/static/chunks/app/page-991366a266bc1d29.js) | 2026-11-30 |
| DRV | Ethereum | `0xb1d1eae6…a1de71be` | [raw.githubusercontent.com](https://raw.githubusercontent.com/derivexyz/drv-oft-config/9a3b74e53a08255d09ab47b7ed887997ad6a1f7f/deployments/ethereum-mainnet/MyOFTUpgradeable.json) | 2026-11-30 |
| DRV | Arbitrum One | `0x77b7787a…90abb135` | [raw.githubusercontent.com](https://raw.githubusercontent.com/derivexyz/drv-oft-config/9a3b74e53a08255d09ab47b7ed887997ad6a1f7f/deployments/arbitrum-mainnet/MyOFTUpgradeable.json) | 2026-11-30 |
| DRV | Base | `0x9d0e8f5b…b645d083` | [raw.githubusercontent.com](https://raw.githubusercontent.com/derivexyz/drv-oft-config/9a3b74e53a08255d09ab47b7ed887997ad6a1f7f/deployments/base-mainnet/MyOFTUpgradeable.json) | 2026-11-30 |
| DRV | OP Mainnet | `0x33800de7…72bba100` | [raw.githubusercontent.com](https://raw.githubusercontent.com/derivexyz/drv-oft-config/9a3b74e53a08255d09ab47b7ed887997ad6a1f7f/deployments/optimism-mainnet/MyOFTUpgradeable.json) | 2026-11-30 |
| EIGEN | Ethereum | `0xec53bf91…b9061f83` | [raw.githubusercontent.com](https://raw.githubusercontent.com/Layr-Labs/eigenlayer-contracts/29b57bf1010366d840b55213634efe72f66b6358/README.md) | 2026-11-30 |
| EIGEN | Arbitrum One | `0x606c3e50…6f96c248` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_uniswap_labs.json) | 2026-11-30 |
| ENA | Ethereum | `0x57e114b6…181e6061` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | Solana | `72QvBVwpxq…QBMNTwD1` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | Arbitrum One | `0x58538e6a…839c0133` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | TON | `0:05859159…e6506e1e` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | BNB Smart Chain | `0x58538e6a…839c0133` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | ZKsync Era | `0x686b311f…f64cc25f` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | OP Mainnet | `0x58538e6a…839c0133` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | Base | `0x58538e6a…839c0133` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | Mantle | `0x58538e6a…839c0133` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | Linea | `0x58538e6a…839c0133` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | Scroll | `0x58538e6a…839c0133` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | X Layer | `0x58538e6a…839c0133` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| ENA | Avalanche C-Chain | `0x58538e6a…839c0133` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#avalanche.tokens) | 2026-11-30 |
| ENA | HyperEVM | `0x58538e6a…839c0133` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#hyperliquid.tokens) | 2026-11-30 |
| ENS | Ethereum | `0xc1836021…ce7f9d72` | [basics.ensdao.org](https://basics.ensdao.org/ens-token) | 2026-11-30 |
| ETHFI | Ethereum | `0xfe0c3006…9f9cc0eb` | [github.com](https://github.com/etherfi-protocol/ethfi-wormhole/blob/4e3ad2912f98f6f967b9043f2774aba19f714f8b/utils/constants.sol) | 2026-11-30 |
| ETHFI | Arbitrum One | `0x7189fb5b…118fdc27` | [github.com](https://github.com/etherfi-protocol/ethfi-wormhole/blob/4e3ad2912f98f6f967b9043f2774aba19f714f8b/utils/constants.sol) | 2026-11-30 |
| ETHFI | Base | `0x6c240dda…a1ea2aa2` | [github.com](https://github.com/etherfi-protocol/ethfi-wormhole/blob/4e3ad2912f98f6f967b9043f2774aba19f714f8b/utils/constants.sol) | 2026-11-30 |
| ETHFI | Scroll | `0x056a5fa5…07d8bd81` | [github.com](https://github.com/etherfi-protocol/ethfi-wormhole/blob/4e3ad2912f98f6f967b9043f2774aba19f714f8b/utils/constants.sol) | 2026-11-30 |
| ETHFI | OP Mainnet | `0xe0080d2f…df26fd3f` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata) | 2026-11-30 |
| EURC | Ethereum | `0x1abaea1f…4b1bc33c` | [developers.circle.com](https://developers.circle.com/stablecoins/eurc-contract-addresses.md) | 2026-11-30 |
| EURC | Solana | `HzwqbKZw8H…7uBEDKtr` | [developers.circle.com](https://developers.circle.com/stablecoins/eurc-contract-addresses.md) | 2026-11-30 |
| EURC | Avalanche C-Chain | `0xc891eb4c…505c2acd` | [developers.circle.com](https://developers.circle.com/stablecoins/eurc-contract-addresses.md) | 2026-11-30 |
| EURC | Base | `0x60a3e35c…db1adb42` | [developers.circle.com](https://developers.circle.com/stablecoins/eurc-contract-addresses.md) | 2026-11-30 |
| EURC | Cronos EVM | `0xa6de01a2…52c554c8` | [developers.circle.com](https://developers.circle.com/stablecoins/eurc-contract-addresses.md) | 2026-11-30 |
| EURC | Plasma | `0x3ee196e7…57fafd2c` | [developers.circle.com](https://developers.circle.com/stablecoins/eurc-contract-addresses.md) | 2026-11-30 |
| EURC | Arc | `0xbef5f6d5…c6fe21c1` | [docs.arc.io](https://docs.arc.io/arc/references/contract-addresses) | 2026-11-30 |
| EURC | Stellar | `EURC:GDHU6…Y4ITNPP2` | [developers.circle.com](https://developers.circle.com/stablecoins/eurc-contract-addresses) | 2026-11-30 |
| EURC | World Chain | `0x1c60ba0a…5ce2380b` | [developers.circle.com](https://developers.circle.com/stablecoins/eurc-contract-addresses) | 2026-11-30 |
| EURCV | Ethereum | `0x5f7827fd…15385ff2` | [sgforge.com](https://www.sgforge.com/product/coinvertible/) | 2026-11-30 |
| EURCV | Solana | `DghpMkatCi…udXeGG52` | [sgforge.com](https://www.sgforge.com/product/coinvertible/) | 2026-11-30 |
| EURCV | XRP Ledger | `4555524356…YA3ut4UL` | [sgforge.com](https://www.sgforge.com/wp-content/uploads/2026/10/2026-09-30_WhitePaper-EURCV-FR.xhtml) | 2026-11-30 |
| FDUSD | Ethereum | `0xc5f0f7b6…95e16409` | [firstdigitallabs.com](https://www.firstdigitallabs.com/fdusd) | 2026-11-30 |
| FDUSD | Solana | `9zNQRsGLjN…3SSZh54u` | [firstdigitallabs.com](https://www.firstdigitallabs.com/fdusd) | 2026-11-30 |
| FDUSD | Arbitrum One | `0x93c9932e…6f1669fe` | [firstdigitallabs.com](https://www.firstdigitallabs.com/fdusd) | 2026-11-30 |
| FDUSD | Sui | `0xf16e6b72…d::fdusd` | [firstdigitallabs.com](https://www.firstdigitallabs.com/fdusd) | 2026-11-30 |
| FDUSD | TON | `0:f412fa64…7c1db090` | [firstdigitallabs.com](https://www.firstdigitallabs.com/fdusd) | 2026-11-30 |
| FDUSD | BNB Smart Chain | `0xc5f0f7b6…95e16409` | [firstdigitallabs.com](https://www.firstdigitallabs.com/fdusd) | 2026-11-30 |
| FET | Ethereum | `0xaea46a60…ef41ad85` | [raw.githubusercontent.com](https://raw.githubusercontent.com/fetchai/fetch-ethereum-bridge-v1/7ab886f55c7fc0476be5f64cf491b06066a95ae1/ethereum/scripts/deployment_manifest.json) | 2026-11-30 |
| FET | Polygon PoS | `0x7583fedd…710a8905` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| FF | Ethereum | `0xfa1c09fc…81b3f949` | [raw.githubusercontent.com](https://raw.githubusercontent.com/falconfinance/docs/4fd7ccba39a2ecf7bf4668797afea229eb5a7a27/resources/smart-contracts.md) | 2026-11-30 |
| FF | BNB Smart Chain | `0xac23b90a…a23d4db2` | [raw.githubusercontent.com](https://raw.githubusercontent.com/falconfinance/docs/4fd7ccba39a2ecf7bf4668797afea229eb5a7a27/resources/smart-contracts.md) | 2026-11-30 |
| FLOKI | Ethereum | `0xcf0c122c…e62b6a2e` | [floki.com](https://floki.com) | 2026-11-30 |
| FLOKI | BNB Smart Chain | `0xfb5b838b…5363d37e` | [floki.com](https://floki.com) | 2026-11-30 |
| FLUID | Ethereum | `0x6f40d4a6…ecd303eb` | [gov.fluid.io](https://gov.fluid.io/raw/985/1) | 2026-12-01 |
| FLUID | Arbitrum One | `0x61e030a5…fe3449cd` | [raw.githubusercontent.com](https://raw.githubusercontent.com/Instadapp/fluid-contracts-public/404d73f91e6806f881f8dabeb30494f93f9e99b7/deployments/arbitrum/Dex_FLUID_ETH.json) | 2026-12-01 |
| FLUID | Base | `0x61e030a5…fe3449cd` | [raw.githubusercontent.com](https://raw.githubusercontent.com/Instadapp/fluid-contracts-public/404d73f91e6806f881f8dabeb30494f93f9e99b7/deployments/base/Dex_FLUID_ETH.json) | 2026-12-01 |
| FLUID | Plasma | `0x61e030a5…fe3449cd` | [raw.githubusercontent.com](https://raw.githubusercontent.com/Instadapp/fluid-contracts-public/404d73f91e6806f881f8dabeb30494f93f9e99b7/deployments/deployments.md) | 2026-12-01 |
| FLUID | Solana | `DuEy8wWrzC…nEAzpCHQ` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/3b4eceb12b22fdca7bba4d374c8b00d3a0b7c91f/src/config/data/ccip/v1_2_0/mainnet/tokens.json) | 2026-12-01 |
| FLUID | Polygon PoS | `0xf50d05a1…f6ee7dee` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/defaultTokens.json) | 2026-12-01 |
| GALA | Ethereum | `0xd1d2eb1b…62c87cae` | [news.gala.com](https://news.gala.com/gala-games/galav2-contract-audits-and-details/) | 2026-11-30 |
| GEOD | Solana | `7JA5eZdCzz…ocV1mKHu` | [docs.geodnet.com](https://docs.geodnet.com/geod-token/geod-token-introduction.md) | 2026-11-30 |
| GEOD | Polygon PoS | `0xac0f6637…72549adb` | [docs.geodnet.com](https://docs.geodnet.com/geod-token/geod-token-introduction.md) | 2026-11-30 |
| GHO | Ethereum | `0x40d16fc0…28ae6c2f` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/638316332f5dbf5ac7ad16383bcd9b6d7ff6c4bf/src/GhoEthereum.sol) | 2026-11-30 |
| GHO | Arbitrum One | `0x7dff7269…9f7c8b33` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/638316332f5dbf5ac7ad16383bcd9b6d7ff6c4bf/src/GhoArbitrum.sol) | 2026-11-30 |
| GHO | Avalanche C-Chain | `0xfc421ad3…05799e73` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/638316332f5dbf5ac7ad16383bcd9b6d7ff6c4bf/src/GhoAvalanche.sol) | 2026-11-30 |
| GHO | Base | `0x6bb7a212…e8da10ee` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/638316332f5dbf5ac7ad16383bcd9b6d7ff6c4bf/src/GhoBase.sol) | 2026-11-30 |
| GHO | Ink | `0xfc421ad3…05799e73` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/6258193f6ddf06225a889aac7c356be3e31432c0/src/GhoInk.sol) | 2026-11-30 |
| GHO | Plasma | `0xb77e872a…23b4bbf3` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/6258193f6ddf06225a889aac7c356be3e31432c0/src/GhoPlasma.sol) | 2026-11-30 |
| GHO | Monad | `0xfc421ad3…05799e73` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/6258193f6ddf06225a889aac7c356be3e31432c0/src/GhoMonad.sol) | 2026-11-30 |
| GHO | Mantle | `0xfc421ad3…05799e73` | [raw.githubusercontent.com](https://raw.githubusercontent.com/aave-dao/aave-address-book/6258193f6ddf06225a889aac7c356be3e31432c0/src/GhoMantle.sol) | 2026-11-30 |
| GLM | Ethereum | `0x7dd9c5cb…d5da6429` | [raw.githubusercontent.com](https://raw.githubusercontent.com/golemfactory/golem-docs/f7dcd1e7c120cc0973631abcd20ac934e8cc6b1e/src/pages/docs/golem/payments/index.md) | 2026-12-01 |
| GLM | Polygon PoS | `0x0b220b82…64a2b5bf` | [raw.githubusercontent.com](https://raw.githubusercontent.com/golemfactory/golem-docs/f7dcd1e7c120cc0973631abcd20ac934e8cc6b1e/src/pages/docs/golem/payments/layer-2-payments.md) | 2026-12-01 |
| GMX | Solana | `9wX6Qz1Y5Y…rRkmYUSX` | [docs.gmx.io](https://docs.gmx.io/docs/tokenomics/gmx-token) | 2026-11-30 |
| GMX | Arbitrum One | `0xfc5a1a6e…0e35ad0a` | [docs.gmx.io](https://docs.gmx.io/docs/tokenomics/gmx-token) | 2026-11-30 |
| GMX | Avalanche C-Chain | `0x62edc069…5011c661` | [docs.gmx.io](https://docs.gmx.io/docs/tokenomics/gmx-token) | 2026-11-30 |
| GNO | Ethereum | `0x6810e776…e5386b96` | [raw.githubusercontent.com](https://raw.githubusercontent.com/gnosischain/documentation/dc939d255cc1cc1fcc48c03e36f3f3885a66f919/docs/about/tokens/gno.md) | 2026-11-30 |
| GNO | Arbitrum One | `0xa0b862f6…4deb6cf1` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_arb_whitelist_era.json) | 2026-11-30 |
| GNO | Polygon PoS | `0x5ffd62d3…7df024a8` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| GOMINING | Ethereum | `0x7ddc52c4…0f421989` | [docs.gomining.com](https://docs.gomining.com/en/product/gomining-token/about) | 2026-11-30 |
| GOMINING | BNB Smart Chain | `0x7ddc52c4…0f421989` | [docs.gomining.com](https://docs.gomining.com/en/product/gomining-token/about) | 2026-11-30 |
| GOMINING | Solana | `3KzAE8dPyJ…EAus2RAf` | [gomining.com](https://gomining.com/token) | 2026-11-30 |
| GOMINING | TON | `0:f495a8a4…c9afc4c3` | [gomining.com](https://gomining.com/token) | 2026-11-30 |
| GRASS | Solana | `Grass7B4Rd…UJr3XXjs` | [grassfoundation.io](https://www.grassfoundation.io/_next/static/chunks/1861-c091bb94a9a0713e.js) | 2026-11-30 |
| GRT | Ethereum | `0xc944e90c…5cda44a7` | [raw.githubusercontent.com](https://raw.githubusercontent.com/graphprotocol/docs/413669deb851687d545fb936f47fc77baa4cd6f5/website/src/pages/en/resources/getting-grt.mdx) | 2026-11-30 |
| GRT | Arbitrum One | `0x96230633…ea7e88c7` | [raw.githubusercontent.com](https://raw.githubusercontent.com/graphprotocol/docs/413669deb851687d545fb936f47fc77baa4cd6f5/website/src/pages/en/resources/getting-grt.mdx) | 2026-11-30 |
| GRT | Polygon PoS | `0x5fe2b58c…499f5531` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| GT | Ethereum | `0xe66747a1…3b454759` | [gate.com](https://www.gate.com/announcements/article/49375) | 2026-11-30 |
| HNT | Solana | `hntyVP6YFm…du1oxWux` | [raw.githubusercontent.com](https://raw.githubusercontent.com/helium/docs/ddd6129ccfec219cbfa4659abe2428afd7edd29c/docs/tokens/hnt-token.mdx) | 2026-11-30 |
| HTX | TRON | `TUPM7K8REV…nR2DdoJ6` | [htxdao.com](http://www.htxdao.com/en-us/) | 2026-11-30 |
| ICNT | Ethereum | `0xe5e0b733…0c825661` | [docs.icn.global](https://docs.icn.global/icn-protocol-smart-contracts) | 2026-12-01 |
| ICNT | Base | `0xe0cd4cac…17b6601d` | [docs.icn.global](https://docs.icn.global/icn-protocol-smart-contracts) | 2026-12-01 |
| IMX | Ethereum | `0xf57e7e7c…346e79ff` | [raw.githubusercontent.com](https://raw.githubusercontent.com/immutable/zkevm-bridge-contracts/288d4f9791dcafb55a766afd590ffb631d2cc685/README.md) | 2026-11-30 |
| IO | Solana | `BZLbGTNCSF…GEwr646K` | [cloud.io.net](https://cloud.io.net/) | 2026-12-01 |
| JASMY | Ethereum | `0x7420b4b9…f9bc03ec` | [web.archive.org](https://web.archive.org/web/20251117003408id_/https://www.jasmy.co.jp/images/company/Jasmy-Whitepaper.pdf) | 2026-11-30 |
| JST | TRON | `TCFLL5dx5Z…LVmWZZy9` | [docs.justlend.org](https://docs.justlend.org/governance/tokenomics) | 2026-11-30 |
| JTO | Solana | `jtojtomepa…2v2f9mCL` | [raw.githubusercontent.com](https://raw.githubusercontent.com/jito-foundation/jito-omnidocs/8c4542309562b3703121873c32aa1b93258f3dc5/governance/amended-and-restated-memorandum-of-association.md) | 2026-11-30 |
| JUP | Solana | `JUPyiwrYJF…dZNsDvCN` | [docs.jup.ag](https://docs.jup.ag/user-docs/more/jup-token/faq.md) | 2026-11-30 |
| KAITO | Base | `0x98d0baa5…e8537553` | [drive.google.com](https://drive.google.com/file/d/1BKSiifN4-SUHunc6AtotRlTtixtsL6pd/view) | 2026-12-01 |
| KCS | Ethereum | `0xf34960d9…23a28811` | [kucoin.com](https://www.kucoin.com/announcement/en-kucoin-token) | 2026-11-30 |
| KITE | Ethereum | `0x118b70df…8c8ea0c0` | [docs.gokite.ai](https://docs.gokite.ai/kite-chain/3-developing/smart-contracts-list.md) | 2026-11-30 |
| KITE | BNB Smart Chain | `0x90456725…372e16be` | [docs.gokite.ai](https://docs.gokite.ai/kite-chain/3-developing/smart-contracts-list.md) | 2026-11-30 |
| KITE | Avalanche C-Chain | `0x90456725…372e16be` | [docs.gokite.ai](https://docs.gokite.ai/kite-chain/3-developing/smart-contracts-list.md) | 2026-11-30 |
| KNTQ | HyperEVM | `0x00000000…9542c2d6` | [kinetiq.xyz](https://kinetiq.xyz/docs/contracts-and-audits) | 2026-12-01 |
| KNTQ | Base | `0xb80194e3…e7c3e7dd` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/3b4eceb12b22fdca7bba4d374c8b00d3a0b7c91f/src/config/data/ccip/v1_2_0/mainnet/tokens.json) | 2026-12-01 |
| LBTC | Ethereum | `0x8236a870…a5634494` | [docs.lombard.finance](https://docs.lombard.finance/learn/transparency/smart-contracts) | 2026-11-30 |
| LBTC | Solana | `LBTCgU4b3w…Et1TPDsY` | [docs.lombard.finance](https://docs.lombard.finance/learn/transparency/smart-contracts) | 2026-11-30 |
| LBTC | Base | `0xecac9c5f…515c11c1` | [docs.lombard.finance](https://docs.lombard.finance/learn/transparency/smart-contracts) | 2026-11-30 |
| LBTC | BNB Smart Chain | `0xecac9c5f…515c11c1` | [docs.lombard.finance](https://docs.lombard.finance/learn/transparency/smart-contracts) | 2026-11-30 |
| LBTC | Sui | `0x3e8e9423…tc::lbtc` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lombard-finance/sui-move-contracts/d78ebeffcfad1d3d6af0e182d5a62cd5029d1b69/README.md) | 2026-11-30 |
| LBTC | Avalanche C-Chain | `0xecac9c5f…515c11c1` | [docs.lombard.finance](https://docs.lombard.finance/learn/transparency/smart-contracts) | 2026-11-30 |
| LBTC | Monad | `0xecac9c5f…515c11c1` | [docs.lombard.finance](https://docs.lombard.finance/learn/transparency/smart-contracts) | 2026-11-30 |
| LDO | Ethereum | `0x5a98fcbe…3bef1b32` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/855c90a504f360aa23ad401740000090ea28ff82/docs/deployed-contracts/index.md) | 2026-11-30 |
| LDO | Arbitrum One | `0x13ad51ed…d85efa60` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_uniswap_labs_default.json) | 2026-11-30 |
| LDO | OP Mainnet | `0xfdb79469…2596735f` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/d2065d3c28ea4a3006d147bd16508a9bb1e016ad/data/LDO/data.json) | 2026-11-30 |
| LDO | Polygon PoS | `0xc3c7d422…f2a58756` | [raw.githubusercontent.com](https://raw.githubusercontent.com/maticnetwork/polygon-token-list/28c3afa156d3ffb95cd553b4c4ef6e48ee7e3756/src/tokens/defaultTokens.json) | 2026-11-30 |
| LEO | Ethereum | `0x2af5d2ad…bd912ca3` | [support.bitfinex.com](https://support.bitfinex.com/hc/en-us/articles/360023617554-Unus-Sed-LEO-Token-Conversion) | 2026-11-30 |
| LINEA | Ethereum | `0x1789e004…8bafbb04` | [docs.linea.build](https://docs.linea.build/network/overview/tokenomics) | 2026-11-30 |
| LINEA | Linea | `0x1789e004…8bafbb04` | [docs.linea.build](https://docs.linea.build/network/overview/tokenomics) | 2026-11-30 |
| LINK | Ethereum | `0x51491077…ecf986ca` | [docs.chain.link](https://docs.chain.link/resources/link-token-contracts.md) | 2026-11-30 |
| LINK | Solana | `LinkhB3afb…hQAfQ23L` | [docs.chain.link](https://docs.chain.link/resources/link-token-contracts.md) | 2026-11-30 |
| LINK | Arbitrum One | `0xf97f4df7…58539fb4` | [docs.chain.link](https://docs.chain.link/resources/link-token-contracts.md) | 2026-11-30 |
| LINK | Avalanche C-Chain | `0x5947bb27…413227a3` | [docs.chain.link](https://docs.chain.link/resources/link-token-contracts.md) | 2026-11-30 |
| LINK | BNB Smart Chain | `0x404460c6…62adbb75` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/content/resources/link-token-contracts.mdx) | 2026-11-30 |
| LINK | HyperEVM | `0x1ac2ee68…dd70de59` | [docs.chain.link](https://docs.chain.link/resources/link-token-contracts.md) | 2026-11-30 |
| LINK | Base | `0x88fb150b…f8c6e196` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/content/resources/link-token-contracts.mdx) | 2026-11-30 |
| LINK | OP Mainnet | `0x350a791b…38ffa7f6` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/content/resources/link-token-contracts.mdx) | 2026-11-30 |
| LINK | Polygon PoS | `0xb0897686…3120e0f1` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/content/resources/link-token-contracts.mdx) | 2026-11-30 |
| LINK | Scroll | `0x548c6944…d258d3ac` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/content/resources/link-token-contracts.mdx) | 2026-11-30 |
| LINK | ZKsync Era | `0x52869bae…d8d8b534` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/content/resources/link-token-contracts.mdx) | 2026-11-30 |
| LINK | Celo | `0xd07294e6…085c2ae0` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/content/resources/link-token-contracts.mdx) | 2026-11-30 |
| LINK | Metis Andromeda | `0xd2fe54d1…2c7c0353` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/content/resources/link-token-contracts.mdx) | 2026-11-30 |
| LINK | Robinhood Chain | `0x492641f6…817bce34` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/content/resources/link-token-contracts.mdx) | 2026-11-30 |
| LINK | 0G | `0x76159c2b…9914c1bb` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/e72fe55c846a60fa29ec14bb16460ab9a0f7920b/src/config/data/ccip/v1_2_0/mainnet/tokens.json) | 2026-11-30 |
| LISTA | BNB Smart Chain | `0xfceb31a7…379edc46` | [docs.bsc.lista.org](https://docs.bsc.lista.org/for-developer/lista-governance/smart-contract.md) | 2026-12-01 |
| LISTA | Ethereum | `0x11632069…2dd1933b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lista-dao/lista-token/28a3c02844dc2e66fbc21f342e59b333bce98c2e/scripts/foundry/eth/deploy_listaRevenueDistributor.sol) | 2026-12-01 |
| LIT | Ethereum | `0x232ce3bd…df784ee2` | [raw.githubusercontent.com](https://raw.githubusercontent.com/elliottech/lighter-ts/fbe43cd2feb85df9e3186937ed23170097452a93/src/fallbacks/mainnet/assetMetas.json) | 2026-11-30 |
| LPT | Ethereum | `0x58b6a8a3…733ab239` | [raw.githubusercontent.com](https://raw.githubusercontent.com/livepeer/docs/6255d6c47958ee06fce2cb8e4207c8460fcbc3af/network/reference/contracts.mdx) | 2026-12-01 |
| LPT | Arbitrum One | `0x289ba170…1cb8a839` | [raw.githubusercontent.com](https://raw.githubusercontent.com/livepeer/docs/6255d6c47958ee06fce2cb8e4207c8460fcbc3af/network/reference/contracts.mdx) | 2026-12-01 |
| MANA | Ethereum | `0x0f5d2fb2…908cc942` | [raw.githubusercontent.com](https://raw.githubusercontent.com/decentraland/decentraland-transactions/0556256413b82523d4319baae2d1cc3ec577cb2f/src/contracts/manaToken.ts) | 2026-11-30 |
| MANA | Polygon PoS | `0xa1c57f48…33606fd4` | [raw.githubusercontent.com](https://raw.githubusercontent.com/decentraland/decentraland-transactions/0556256413b82523d4319baae2d1cc3ec577cb2f/src/contracts/manaToken.ts) | 2026-11-30 |
| MET | Solana | `METvsvVRap…z3n6mWQL` | [raw.githubusercontent.com](https://raw.githubusercontent.com/MeteoraAg/docs/4ae0386ba751864de4892ec79f65d1280f719cf7/protocol/met/tokenomics.mdx) | 2026-12-01 |
| MORPHO | Ethereum | `0x58d97b57…4969c2b2` | [docs.morpho.org](https://docs.morpho.org/developers/contracts/addresses.md) | 2026-11-30 |
| MORPHO | Arbitrum One | `0x40bd670a…0d40df48` | [docs.morpho.org](https://docs.morpho.org/developers/contracts/addresses.md) | 2026-11-30 |
| MORPHO | Base | `0xbaa5cc21…262a0842` | [docs.morpho.org](https://docs.morpho.org/developers/contracts/addresses.md) | 2026-11-30 |
| MORPHO | Katana | `0x1e5efca3…53eb9e4e` | [docs.morpho.org](https://docs.morpho.org/developers/contracts/addresses.md) | 2026-11-30 |
| NEXO | Ethereum | `0xb62132e3…8d815206` | [nexo.com](https://nexo.com/loyalty) | 2026-11-30 |
| NEXO | Arbitrum One | `0xc5acda26…49bd3de4` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_uniswap_labs.json) | 2026-11-30 |
| NEXO | Polygon PoS | `0x41b3966b…eae9a48e` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| NFT | TRON | `TFczxzPhnT…RRz6cPNq` | [foundation.ainft.com](https://foundation.ainft.com/) | 2026-11-30 |
| NIGHT | Cardano | `0691b2fecc…49474854` | [raw.githubusercontent.com](https://raw.githubusercontent.com/midnightntwrk/midnight-node/bd8aeb5b125cf5777a2cc13c5a631f063b420836/res/mainnet/cnight-config.json) | 2026-11-30 |
| NMR | Ethereum | `0x1776e1f2…3cb46671` | [raw.githubusercontent.com](https://raw.githubusercontent.com/numerai/docs/5bf294adbac78d0cde497a7d1589694ee9951169/SUMMARY.md) | 2026-12-01 |
| NOT | TON | `0:2f956143…3ac33ffc` | [not.ams3.cdn.digitaloceanspaces.com](https://not.ams3.cdn.digitaloceanspaces.com/docs/Notcoin%20White%20Paper%20-%2009%20September%202025.pdf) | 2026-11-30 |
| ONDO | Ethereum | `0xfaba6f8e…77269be3` | [docs.ondo.foundation](https://docs.ondo.foundation/ondo-token) | 2026-11-30 |
| OP | OP Mainnet | `0x42000000…00000042` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/master/data/OP/data.json) | 2026-11-30 |
| ORCA | Solana | `orcaEKTdK7…U1kektZE` | [docs.orca.so](https://docs.orca.so/governance/tokenomics.md) | 2026-11-30 |
| OUSD | Ethereum | `0x9f6f3991…d3ac4436` | [joinopenstandard.com](https://joinopenstandard.com/blog/ousd-is-live) | 2026-11-30 |
| OUSD | Base | `0xb2000000…c7415344` | [joinopenstandard.com](https://joinopenstandard.com/blog/ousd-is-live) | 2026-11-30 |
| OUSD | Solana | `ousd2mJsPE…kKiatYHB` | [joinopenstandard.com](https://joinopenstandard.com/blog/ousd-is-live) | 2026-11-30 |
| PAXG | Ethereum | `0x45804880…6ecbaf78` | [raw.githubusercontent.com](https://raw.githubusercontent.com/paxosglobal/paxos-gold-contract/master/README.md) | 2026-11-30 |
| PAXG | Base | `0xe904aea5…d19e98ef` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/paxg/mainnet.md) | 2026-11-30 |
| PAXG | Solana | `5GgRAEmv8Z…oqJ3wSwW` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/paxg/mainnet.md) | 2026-11-30 |
| PENDLE | Ethereum | `0x80850712…1b8da827` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/1-core.json) | 2026-11-30 |
| PENDLE | Arbitrum One | `0x0c880f67…b9a8c9e8` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/42161-core.json) | 2026-11-30 |
| PENDLE | Base | `0xa99f6e67…029eeb3e` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/8453-core.json) | 2026-11-30 |
| PENDLE | BNB Smart Chain | `0xb3ed0a42…2f7ed507` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/56-core.json) | 2026-11-30 |
| PENDLE | OP Mainnet | `0xbc7b1ff1…796e66e1` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/10-core.json) | 2026-11-30 |
| PENDLE | Sonic | `0xf1ef7d2d…2871a74b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/146-core.json) | 2026-11-30 |
| PENDLE | Berachain | `0xff9c599d…fb88aef6` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/80094-core.json) | 2026-11-30 |
| PENDLE | HyperEVM | `0xd6eb8113…a85a205a` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/999-core.json) | 2026-11-30 |
| PENDLE | Monad | `0x5e49e1f8…186f2e0e` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/143-core.json) | 2026-11-30 |
| PENDLE | Robinhood Chain | `0x5e49e1f8…186f2e0e` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/4663-core.json) | 2026-11-30 |
| PENDLE | X Layer | `0x5e49e1f8…186f2e0e` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/196-core.json) | 2026-11-30 |
| PENDLE | Mantle | `0xd27b1891…8d2f5729` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/5000-core.json) | 2026-11-30 |
| PENDLE | Plasma | `0x17bac5f9…6c831f24` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pendle-finance/pendle-core-v2-public/82e69f0b2279c85f250a87cb0fe16a2b432ebb72/deployments/9745-core.json) | 2026-11-30 |
| PENGU | Ethereum | `0x6418c0dd…233e8847` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list) | 2026-11-30 |
| PENGU | Solana | `2zMMhcVQEX…gnBouauv` | [web.archive.org](https://web.archive.org/web/20260205055438/https://pudgypenguins.com/pengu) | 2026-11-30 |
| PENGU | BNB Smart Chain | `0x6418c0dd…233e8847` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list) | 2026-11-30 |
| PEPE | Ethereum | `0x69825081…d2311933` | [pepe.vip](https://pepe.vip) | 2026-11-30 |
| PEPE | Arbitrum One | `0x25d887ce…0faebb00` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) | 2026-11-30 |
| PEPE | BNB Smart Chain | `0x25d887ce…0faebb00` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) | 2026-11-30 |
| PIEVERSE | Ethereum | `0x0e63b9c2…760225a9` | [raw.githubusercontent.com](https://raw.githubusercontent.com/Pieverse-Eng/purr-cli/00015844655800dd0fd14dbaff0c2074d2e6c119/README.md) | 2026-11-30 |
| PIEVERSE | BNB Smart Chain | `0x0e63b9c2…760225a9` | [raw.githubusercontent.com](https://raw.githubusercontent.com/Pieverse-Eng/purr-cli/00015844655800dd0fd14dbaff0c2074d2e6c119/README.md) | 2026-11-30 |
| PUMP | Solana | `pumpCmXqMf…8H7H9Dfn` | [pump.fun](https://pump.fun/pump-token) | 2026-11-30 |
| PYTH | Solana | `HZ1JovNiVv…eACQBCt3` | [raw.githubusercontent.com](https://raw.githubusercontent.com/pyth-network/documentation/f16fd68dc3ec27648d28047493a3c5a5f8979d71/pages/home/pyth-token/pyth-token-addresses.mdx) | 2026-11-30 |
| PYUSD | Ethereum | `0x6c3ea903…0e23a0e8` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/mainnet.md) | 2026-11-30 |
| PYUSD | Solana | `2b1kV6DkPA…sFu24GXo` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/mainnet.md) | 2026-11-30 |
| PYUSD | Arbitrum One | `0x46850ad6…96696984` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/mainnet.md) | 2026-11-30 |
| PYUSD | Stellar | `PYUSD:GDQE…7JZTU2V5` | [token-metadata.paxos.com](https://token-metadata.paxos.com/.well-known/stellar.toml) | 2026-11-30 |
| PYUSD | Polygon PoS | `0x99af3eea…15240750` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/mainnet.md) | 2026-11-30 |
| PYUSD | X Layer | `0x87b4a817…b07506b4` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/mainnet.md) | 2026-11-30 |
| PYUSD | Stable | `0x28f1f38a…e2ab0e9f` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/mainnet.md) | 2026-11-30 |
| QNT | Ethereum | `0x4a220e60…48254675` | [raw.githubusercontent.com](https://raw.githubusercontent.com/quantnetwork/overledger-treasury-community/46d9ce04c5704039f9c98159b20bc6a047417881/Code/Testing/InteractionScriptsMainNet/1ApproveQNTTransfer.js) | 2026-11-30 |
| QNT | Arbitrum One | `0xc7557c73…3c7eff85` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_uniswap_labs.json) | 2026-11-30 |
| QNT | Polygon PoS | `0x36b77a18…7a42e28e` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| RAIN | Arbitrum One | `0x25118290…5864099d` | [whitepaper.rain.one](https://whitepaper.rain.one/) | 2026-11-30 |
| RAY | Solana | `4k3Dyjzvzp…Y3QrkX6R` | [docs.raydium.io](https://docs.raydium.io/ray.md) | 2026-11-30 |
| RENDER | Solana | `rndrizKT3M…d4EkHBof` | [know.rendernetwork.com](https://know.rendernetwork.com/general-render-network/stay-safe-1) | 2026-11-30 |
| RETH | Ethereum | `0xae78736c…74fc6393` | [raw.githubusercontent.com](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/f5ebf7e5b387bd3b10d8ecdeeb37dc6c387688b3/docs/en/protocol/contracts-integrations.md) | 2026-11-30 |
| RETH | Arbitrum One | `0xec70dcb4…0ba5ffa8` | [raw.githubusercontent.com](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/f5ebf7e5b387bd3b10d8ecdeeb37dc6c387688b3/docs/en/protocol/contracts-integrations.md) | 2026-11-30 |
| RETH | OP Mainnet | `0x9bcef72b…758eb81d` | [raw.githubusercontent.com](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/f5ebf7e5b387bd3b10d8ecdeeb37dc6c387688b3/docs/en/protocol/contracts-integrations.md) | 2026-11-30 |
| RETH | Base | `0xb6fe221f…5e73624c` | [raw.githubusercontent.com](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/f5ebf7e5b387bd3b10d8ecdeeb37dc6c387688b3/docs/en/protocol/contracts-integrations.md) | 2026-11-30 |
| RETH | Unichain | `0x94cac393…e8bd036a` | [raw.githubusercontent.com](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/e691f2d51143051737963db2d6fdcc9b09061d93/docs/en/protocol/contracts-integrations.md) | 2026-11-30 |
| RETH | Polygon PoS | `0x0266f4f0…089c74d1` | [raw.githubusercontent.com](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/e691f2d51143051737963db2d6fdcc9b09061d93/docs/en/protocol/contracts-integrations.md) | 2026-11-30 |
| RETH | ZKsync Era | `0x32fd44bb…7c464806` | [raw.githubusercontent.com](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/e691f2d51143051737963db2d6fdcc9b09061d93/docs/en/protocol/contracts-integrations.md) | 2026-11-30 |
| RETH | Scroll | `0x53878b87…bef6c0dd` | [raw.githubusercontent.com](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/e691f2d51143051737963db2d6fdcc9b09061d93/docs/en/protocol/contracts-integrations.md) | 2026-11-30 |
| RETH | Starknet | `0x0319111a…3208c610` | [raw.githubusercontent.com](https://raw.githubusercontent.com/rocket-pool/docs.rocketpool.net/e691f2d51143051737963db2d6fdcc9b09061d93/docs/en/protocol/contracts-integrations.md) | 2026-11-30 |
| RLUSD | Ethereum | `0x8292bb45…f06317ed` | [docs.ripple.com](https://docs.ripple.com/products/stablecoin/overview/token-addresses.md) | 2026-11-30 |
| RLUSD | XRP Ledger | `524C555344…9xJ8m5De` | [docs.ripple.com](https://docs.ripple.com/products/stablecoin/overview/token-addresses.md) | 2026-11-30 |
| RLUSD | Base | `0x8d58c0c6…d0f98258` | [docs.ripple.com](https://docs.ripple.com/products/stablecoin/overview/token-addresses.md) | 2026-11-30 |
| RSR | Ethereum | `0x320623b8…e78b5d70` | [raw.githubusercontent.com](https://raw.githubusercontent.com/reserve-protocol/gitbook-docs/9a63687f2302914f3f6f82415459e1083635612c/core-components/rsr-reserve-rights.md) | 2026-12-01 |
| RSR | Base | `0xab36452d…6072f64a` | [raw.githubusercontent.com](https://raw.githubusercontent.com/reserve-protocol/dtf-interface/e4699c050510c8c5b2f6714f19d39aefbf1e9d08/docs/protocol/rsr.md) | 2026-12-01 |
| RSR | Arbitrum One | `0xca5ca908…dbd2e594` | [raw.githubusercontent.com](https://raw.githubusercontent.com/reserve-protocol/register/accb4b74d6fc4e4c87170209973269052f52f27b/src/utils/addresses.ts) | 2026-12-01 |
| RSR | BNB Smart Chain | `0x23f72a3d…9327bfee` | [raw.githubusercontent.com](https://raw.githubusercontent.com/reserve-protocol/dtf-interface/e4699c050510c8c5b2f6714f19d39aefbf1e9d08/docs/protocol/rsr.md) | 2026-12-01 |
| SAFE | Ethereum | `0x5afe3855…e1c1eeee` | [safefoundation.org](https://safefoundation.org/token) | 2026-11-30 |
| SAND | Ethereum | `0x3845bada…3903a5d0` | [raw.githubusercontent.com](https://raw.githubusercontent.com/thesandboxgame/sandbox-smart-contracts/cef77fc29d12593fa70fa3a9c6d7e329c666dcc4/packages/deploy/deployments/mainnet/Sand.json) | 2026-11-30 |
| SAND | Base | `0xac531eb2…09002dcf` | [raw.githubusercontent.com](https://raw.githubusercontent.com/thesandboxgame/sandbox-smart-contracts/cef77fc29d12593fa70fa3a9c6d7e329c666dcc4/packages/deploy/deployments/base/OFTSand.json) | 2026-11-30 |
| SAND | Polygon PoS | `0xbbba073c…f3695683` | [raw.githubusercontent.com](https://raw.githubusercontent.com/thesandboxgame/sandbox-smart-contracts/cef77fc29d12593fa70fa3a9c6d7e329c666dcc4/packages/deploy/deployments/polygon/PolygonSand.json) | 2026-11-30 |
| SAND | BNB Smart Chain | `0xac531eb2…09002dcf` | [raw.githubusercontent.com](https://raw.githubusercontent.com/thesandboxgame/sandbox-smart-contracts/cef77fc29d12593fa70fa3a9c6d7e329c666dcc4/packages/deploy/deployments/bscMainnet/OFTSand.json) | 2026-11-30 |
| SCR | Scroll | `0xd29687c8…0e217b1b` | [gov.scroll.io](https://gov.scroll.io/proposals/32195966105875256982966851806785706747970993241469507520936106720258197550754) | 2026-11-30 |
| SENT | Ethereum | `0x56a3ba04…babdaf76` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/cdk-contracts-tooling/f5141ea76d3101fcaf556074936e09b92bdedad3/networks/mainnet/mainnet/rollups/24-Sentient.json) | 2026-11-30 |
| SHIB | Ethereum | `0x95ad61b0…0b64c4ce` | [shib.io](https://shib.io/_next/static/chunks/77046-9bdd5a8a3361c361.js) | 2026-11-30 |
| SKY | Ethereum | `0x56072c95…aded9279` | [chainlog.sky.money](https://chainlog.sky.money/api/mainnet/active.json) | 2026-11-30 |
| SNEK | Cardano | `279c909f34…534e454b` | [web.archive.org](https://web.archive.org/web/20241203165615/https://www.snek.com/) | 2026-11-30 |
| SNX | Ethereum | `0xc011a73e…e0af2a6f` | [docs.synthetix.io](https://docs.synthetix.io/about-synthetix/snx-token) | 2026-11-30 |
| SNX | OP Mainnet | `0x8700daec…3d7599b4` | [docs.synthetix.io](https://docs.synthetix.io/about-synthetix/snx-token) | 2026-11-30 |
| SNX | Polygon PoS | `0x50b728d8…11fef68a` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-11-30 |
| SOFID | Ethereum | `0x0cb6d03b…4678092e` | [sofi.com](https://www.sofi.com/crypto/sofiusd/) | 2026-11-30 |
| SOFID | Solana | `APhcqtzE73…UrQHEHfS` | [sofi.com](https://www.sofi.com/crypto/sofiusd/) | 2026-11-30 |
| SOON | Solana | `4eDf52YYzL…M66M4XHe` | [bridge.soo.network](https://bridge.soo.network/assets/index-mDKhCBP_.js) | 2026-11-30 |
| SOON | BNB Smart Chain | `0xb9e1fd5a…6954a721` | [bridge.soo.network](https://bridge.soo.network/assets/index-mDKhCBP_.js) | 2026-11-30 |
| SOON | Base | `0xb9e1fd5a…6954a721` | [bridge.soo.network](https://bridge.soo.network/assets/index-mDKhCBP_.js) | 2026-11-30 |
| SOON | HyperEVM | `0xf6f58c4a…55460ac8` | [bridge.soo.network](https://bridge.soo.network/assets/index-mDKhCBP_.js) | 2026-11-30 |
| SPX | Ethereum | `0xe0f63a42…25b2c56c` | [spx6900.com](https://www.spx6900.com/about) | 2026-11-30 |
| SPX | Solana | `J3NKxxXZcn…QVsv3KFr` | [spx6900.com](https://www.spx6900.com/about) | 2026-11-30 |
| SPX | Base | `0x50da645f…6819bb2c` | [spx6900.com](https://www.spx6900.com/about) | 2026-11-30 |
| SPX | Sui | `0xee60b254…in::coin` | [spx6900.com](https://www.spx6900.com/about) | 2026-11-30 |
| STETH | Ethereum | `0xae7ab965…12d7fe84` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/855c90a504f360aa23ad401740000090ea28ff82/docs/deployed-contracts/index.md) | 2026-11-30 |
| SUN | TRON | `TSSMHYeV2u…EL1NvU3S` | [docs.sun.io](https://docs.sun.io/sun-ai/sun-cli/command-guide) | 2026-11-30 |
| SUSDE | Ethereum | `0x9d39a5de…797a3497` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | Solana | `Eh6XEPhSwo…mwQoN2sN` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | Arbitrum One | `0x211cc4dd…5e5fe5d2` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | Base | `0x211cc4dd…5e5fe5d2` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | ZKsync Era | `0xad17da2f…1ce36da8` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | Aptos | `0xb30a694a…560fce69` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | OP Mainnet | `0x211cc4dd…5e5fe5d2` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | Mantle | `0x211cc4dd…5e5fe5d2` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | Berachain | `0x211cc4dd…5e5fe5d2` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | Linea | `0x211cc4dd…5e5fe5d2` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | Scroll | `0x211cc4dd…5e5fe5d2` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | X Layer | `0x211cc4dd…5e5fe5d2` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDE | Avalanche C-Chain | `0x211cc4dd…5e5fe5d2` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#avalanche.tokens) | 2026-11-30 |
| SUSDE | Monad | `0x211cc4dd…5e5fe5d2` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#monad.tokens) | 2026-11-30 |
| SUSDE | Plasma | `0x211cc4dd…5e5fe5d2` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#plasma.tokens) | 2026-11-30 |
| SUSDE | HyperEVM | `0x211cc4dd…5e5fe5d2` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#hyperliquid.tokens) | 2026-11-30 |
| SUSDE | BNB Smart Chain | `0x211cc4dd…5e5fe5d2` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| SUSDS | Ethereum | `0xa3931d71…fec27fbd` | [chainlog.sky.money](https://chainlog.sky.money/api/mainnet/active.json) | 2026-11-30 |
| SUSDS | Arbitrum One | `0xddb46999…416d7610` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sky-ecosystem/spells-mainnet/c16b7547f87b308a6c811bb7010176100454507c/src/test/addresses_arbitrum.sol) | 2026-11-30 |
| SUSDS | OP Mainnet | `0xb5b2dc7f…784229e0` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sky-ecosystem/spells-mainnet/c16b7547f87b308a6c811bb7010176100454507c/src/test/addresses_optimism.sol) | 2026-11-30 |
| SUSDS | Base | `0x5875eee1…7675467a` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sky-ecosystem/spells-mainnet/c16b7547f87b308a6c811bb7010176100454507c/src/test/addresses_base.sol) | 2026-11-30 |
| SUSDS | Avalanche C-Chain | `0xb94d9613…a911b5c1` | [forum.skyeco.com](https://forum.skyeco.com/t/skylink-bridge-to-avalanche/27825) | 2026-11-30 |
| SUSDS | Unichain | `0xa06b10db…c13691b5` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sky-ecosystem/spells-mainnet/349afbb269473421fb8550e700c98db88b45fdde/archive/2025-05-29-DssSpell/DssSpell.sol) | 2026-11-30 |
| SUSHI | Ethereum | `0x6b359506…09c90fe2` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sushi-labs/sushi/76d9cd5c1159804449e305339a00ff73331068b5/src/evm/config/tokens/tokens/SUSHI.ts) | 2026-12-01 |
| SUSHI | Polygon PoS | `0x0b3f868e…0fdda50a` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sushi-labs/sushi/76d9cd5c1159804449e305339a00ff73331068b5/src/evm/config/tokens/tokens/SUSHI.ts) | 2026-12-01 |
| SUSHI | Arbitrum One | `0xd4d42f0b…0d85c61a` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sushi-labs/sushi/76d9cd5c1159804449e305339a00ff73331068b5/src/evm/config/tokens/tokens/SUSHI.ts) | 2026-12-01 |
| SUSHI | OP Mainnet | `0x3eaeb77b…0f60112b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sushi-labs/sushi/76d9cd5c1159804449e305339a00ff73331068b5/src/evm/config/tokens/tokens/SUSHI.ts) | 2026-12-01 |
| SUSHI | Avalanche C-Chain | `0x37b60851…722e4f76` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sushi-labs/sushi/76d9cd5c1159804449e305339a00ff73331068b5/src/evm/config/tokens/tokens/SUSHI.ts) | 2026-12-01 |
| SUSHI | Robinhood Chain | `0x0bb40d7f…e697d85f` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sushi-labs/sushi/76d9cd5c1159804449e305339a00ff73331068b5/src/evm/config/tokens/tokens/SUSHI.ts) | 2026-12-01 |
| SUSHI | Base | `0x7d49a065…98b2afba` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/data/SUSHI/data.json) | 2026-12-01 |
| SUSHI | Katana | `0x17bff452…eb62b0ab` | [raw.githubusercontent.com](https://raw.githubusercontent.com/katana-network/tokenlist/1268feb88218bc944cf79d680bfd2f046eeef1cf/tokenlist.json) | 2026-12-01 |
| SYRUP | Ethereum | `0x643c4e15…3ef52d66` | [raw.githubusercontent.com](https://raw.githubusercontent.com/maple-labs/address-registry/dcfa876d95a2f2dd0158f0597f2882e324b5e876/MapleAddressRegistryETH.md) | 2026-12-01 |
| SYRUP | Base | `0x688aee02…6a9e9a2f` | [raw.githubusercontent.com](https://raw.githubusercontent.com/maple-labs/address-registry/dcfa876d95a2f2dd0158f0597f2882e324b5e876/MapleAddressRegistryBASEL2.md) | 2026-12-01 |
| TRAC | Ethereum | `0xaa7a9ca8…8d0f0a6f` | [raw.githubusercontent.com](https://raw.githubusercontent.com/OriginTrail/neuroweb-docs/eb8a05808d3ebad41f7732990200c4733729b0af/ethereum-neuroweb-trac-bridge.md) | 2026-12-01 |
| TRAC | Base | `0xa81a52b4…c835ba23` | [raw.githubusercontent.com](https://raw.githubusercontent.com/OriginTrail/dkg/6c8781015f3fd7250f0c1ebd0c361be4915f0fab/docs/general/contract-addresses.md) | 2026-12-01 |
| TRUMP | Solana | `6p6xgHyF7A…i2jfGiPN` | [gettrumpmemes.com](https://gettrumpmemes.com/) | 2026-11-30 |
| TRUMP | TRON | `TXZQuyCasx…CF6gHBnv` | [gettrumpmemes.com](https://gettrumpmemes.com/) | 2026-11-30 |
| TURBO | Ethereum | `0xa3592316…1ad920d3` | [turbotoken.io](https://turbotoken.io/assets/turbo-constants-U5KaqAaT.js) | 2026-12-01 |
| TURBO | Solana | `2Dyzu65QA9…J7auq5wm` | [turbotoken.io](https://turbotoken.io/assets/turbo-constants-U5KaqAaT.js) | 2026-12-01 |
| TURBO | Robinhood Chain | `0x134a73b9…b7b3967f` | [turbotoken.io](https://turbotoken.io/assets/turbo-constants-U5KaqAaT.js) | 2026-12-01 |
| TUSD | Ethereum | `0x00000000…cd22b376` | [tusd.io](https://tusd.io/transparency) | 2026-11-30 |
| TUSD | TRON | `TUpMhErZL2…S4GjC1F4` | [tusd.io](https://tusd.io/transparency) | 2026-11-30 |
| TUSD | Avalanche C-Chain | `0x1c20e891…ed9b59eb` | [tusd.io](https://tusd.io/transparency) | 2026-11-30 |
| TUSD | BNB Smart Chain | `0x40af3827…121d11c9` | [tusd.io](https://tusd.io/transparency) | 2026-11-30 |
| TWT | BNB Smart Chain | `0x4b0f1812…05508003` | [trustwallet.com](https://trustwallet.com/blog/company/trust-wallet-token-twt-litepaper) | 2026-11-30 |
| U | BNB Smart Chain | `0xce24439f…8b666666` | [u.tech](https://u.tech/ecosystem/multichain/) | 2026-11-30 |
| U | Ethereum | `0xce24439f…8b666666` | [u.tech](https://u.tech/ecosystem/multichain/) | 2026-11-30 |
| U | Robinhood Chain | `0xce24439f…8b666666` | [u.tech](https://u.tech/ecosystem/multichain/) | 2026-11-30 |
| U | TRON | `TFNirp6Pbq…ZkoCoeFJ` | [u.tech](https://u.tech/ecosystem/multichain/) | 2026-11-30 |
| UB | Ethereum | `0x6944e1df…de01bcc8` | [raw.githubusercontent.com](https://raw.githubusercontent.com/unibaseio/ub-contract/46b2970fd9851509b6cecab5511dc97421ace8f9/README.md) | 2026-11-30 |
| UB | BNB Smart Chain | `0x40b8129b…1cdb6fde` | [raw.githubusercontent.com](https://raw.githubusercontent.com/unibaseio/ub-contract/46b2970fd9851509b6cecab5511dc97421ace8f9/README.md) | 2026-11-30 |
| UNI | Ethereum | `0x1f9840a8…4201f984` | [unpkg.com](https://unpkg.com/@uniswap/default-token-list@22.34.0/build/uniswap-default.tokenlist.json) | 2026-11-30 |
| UNI | Unichain | `0x8f187aa0…7ce9ea21` | [unpkg.com](https://unpkg.com/@uniswap/default-token-list@22.34.0/build/uniswap-default.tokenlist.json) | 2026-11-30 |
| UNI | Arbitrum One | `0xfa7f8980…72f1f7f0` | [unpkg.com](https://unpkg.com/@uniswap/default-token-list@22.34.0/build/uniswap-default.tokenlist.json) | 2026-11-30 |
| UNI | OP Mainnet | `0x6fd9d7ad…0e816691` | [unpkg.com](https://unpkg.com/@uniswap/default-token-list@22.34.0/build/uniswap-default.tokenlist.json) | 2026-11-30 |
| UNI | Polygon PoS | `0xb33eaad8…7fb5180f` | [unpkg.com](https://unpkg.com/@uniswap/default-token-list@22.34.0/build/uniswap-default.tokenlist.json) | 2026-11-30 |
| UNI | Base | `0xc3de830e…114a3c83` | [unpkg.com](https://unpkg.com/@uniswap/default-token-list@22.34.0/build/uniswap-default.tokenlist.json) | 2026-11-30 |
| UNI | BNB Smart Chain | `0xbf5140a2…a02ce9b1` | [unpkg.com](https://unpkg.com/@uniswap/default-token-list@22.34.0/build/uniswap-default.tokenlist.json) | 2026-11-30 |
| UNI | Avalanche C-Chain | `0x8ebaf22b…89ba8580` | [unpkg.com](https://unpkg.com/@uniswap/default-token-list@22.34.0/build/uniswap-default.tokenlist.json) | 2026-11-30 |
| UNI | Celo | `0xee571697…da2f2a0e` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/optimism.tokenlist.json) | 2026-11-30 |
| UNI | Linea | `0x636b22bc…a8201fa3` | [raw.githubusercontent.com](https://raw.githubusercontent.com/Consensys/linea-token-list/e60831eaccf1d0deb27ba3f1e2157583f4ad618a/json/linea-mainnet-token-shortlist.json) | 2026-11-30 |
| UNI | Scroll | `0x434cda25…719233e8` | [raw.githubusercontent.com](https://raw.githubusercontent.com/scroll-tech/token-list/6eeaa26b136fb47fa2e895a50409d963af2adcdf/data/UNI/data.json) | 2026-11-30 |
| UNI | Starknet | `0x049210ff…0d4f48ee` | [raw.githubusercontent.com](https://raw.githubusercontent.com/starknet-io/starknet-addresses/51b31a7854442e020508f2fc625078f65eb279d8/bridged_tokens/mainnet.json) | 2026-11-30 |
| USAT | Ethereum | `0x07041776…a72a8b68` | [usat.io](https://usat.io/supported-protocols/) | 2026-11-30 |
| USAT | Celo | `0xd2ab3c9a…4267f771` | [usat.io](https://usat.io/supported-protocols/) | 2026-11-30 |
| USAT | Avalanche C-Chain | `0x9a5926fd…b80f0a6b` | [usat.io](https://usat.io/supported-protocols/) | 2026-11-30 |
| USD0 | Ethereum | `0x73a15fed…8190acf5` | [docs.usual.money](https://docs.usual.money/resources-and-ecosystem/fact-sheets/usual-products/usd0.md) | 2026-11-30 |
| USD1 | Ethereum | `0x8d0d000e…76f08b0d` | [docs.worldlibertyfinancial.com](https://docs.worldlibertyfinancial.com/usd1-token/contract-addresses.md) | 2026-11-30 |
| USD1 | Solana | `USD1ttGY1N…iQzvEmuB` | [docs.worldlibertyfinancial.com](https://docs.worldlibertyfinancial.com/usd1-token/contract-addresses.md) | 2026-11-30 |
| USD1 | TRON | `TPFqcBAaaU…muoLR6Rc` | [docs.worldlibertyfinancial.com](https://docs.worldlibertyfinancial.com/usd1-token/contract-addresses.md) | 2026-11-30 |
| USD1 | Aptos | `0x5fabd1b1…855437d2` | [docs.worldlibertyfinancial.com](https://docs.worldlibertyfinancial.com/usd1-token/contract-addresses.md) | 2026-11-30 |
| USD1 | BNB Smart Chain | `0x8d0d000e…76f08b0d` | [docs.worldlibertyfinancial.com](https://docs.worldlibertyfinancial.com/usd1-token/contract-addresses.md) | 2026-11-30 |
| USD1 | Mantle | `0x111111d2…ed1cdb61` | [docs.worldlibertyfinancial.com](https://docs.worldlibertyfinancial.com/usd1-token/contract-addresses.md) | 2026-11-30 |
| USD1 | Monad | `0x111111d2…ed1cdb61` | [docs.worldlibertyfinancial.com](https://docs.worldlibertyfinancial.com/usd1-token/contract-addresses.md) | 2026-11-30 |
| USDC | Ethereum | `0xa0b86991…3606eb48` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Solana | `EPjFWdd5Au…ZwyTDt1v` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Arbitrum One | `0xaf88d065…268e5831` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Avalanche C-Chain | `0xb97ef9ef…d9c48a6e` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Sui | `0xdba34672…dc::usdc` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Aptos | `0xbae20765…80b46f3b` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | NEAR | `17208628f8…e36133a1` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Base | `0x833589fc…bda02913` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | HyperEVM | `0xb88339cb…32ba630f` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Polygon PoS | `0x3c499c54…3d5c3359` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Linea | `0x17621186…821ee1ff` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses) | 2026-11-30 |
| USDC | Scroll | `0x06efdbff…95f663a4` | [raw.githubusercontent.com](https://raw.githubusercontent.com/scroll-tech/token-list/6eeaa26b136fb47fa2e895a50409d963af2adcdf/data/USDC/data.json) | 2026-11-30 |
| USDC | Mantle | `0x09bc4e0d…190d0df9` | [raw.githubusercontent.com](https://raw.githubusercontent.com/mantlenetworkio/mantle-token-lists/d50e51f87ac99baff81d21f9cc4785a05c1a08fa/data/USDC/data.json) | 2026-11-30 |
| USDC | Celo | `0xceba9300…8b32118c` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Cronos EVM | `0x3d7f2c47…49999d2d` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Ink | `0x2d270e68…2161eaed` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | OP Mainnet | `0x0b2c639c…d097ff85` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Sonic | `0x29219dd4…d4038894` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Unichain | `0x078d782b…0ef57ad6` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | X Layer | `0xb6ceceab…92933061` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | ZKsync Era | `0x1d17cbcf…a16538d4` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Plasma | `0x2d661c89…84f5f67f` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Monad | `0x754704bc…5aafb603` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | World Chain | `0x79a02482…b4cd24d1` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | BNB Smart Chain | `0x8ac76a51…32cd580d` | [raw.githubusercontent.com](https://raw.githubusercontent.com/bnb-chain/bcfusion/26b36d15803eb30edfa1db08290c0fd8d247c42c/README.md) | 2026-11-30 |
| USDC | Sei | `0xe15fc38f…2bf42392` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | XDC Network | `0xfa2958cb…49ca8eb1` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses) | 2026-11-30 |
| USDC | Polkadot Asset Hub | `1337` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| USDC | Stellar | `USDC:GA5ZS…34K4KZVN` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses) | 2026-11-30 |
| USDC | XRP Ledger | `5553444300…4z2XuWhE` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses) | 2026-11-30 |
| USDC | Starknet | `0x033068f6…e93b35fb` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses) | 2026-11-30 |
| USDD | Ethereum | `0x4f8e5de4…61becd1a` | [docs.usdd.io](https://docs.usdd.io/developers/deployment-addresses.md) | 2026-11-30 |
| USDD | TRON | `TXDk8mbtRb…T8XWv9Hz` | [docs.usdd.io](https://docs.usdd.io/developers/deployment-addresses.md) | 2026-11-30 |
| USDD | BNB Smart Chain | `0x45e51bc2…895d66ba` | [docs.usdd.io](https://docs.usdd.io/developers/deployment-addresses.md) | 2026-11-30 |
| USDE | Ethereum | `0x4c9edd58…ff1e68b3` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | Solana | `DEkqHyPN7G…iCwjEonT` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | Arbitrum One | `0x5d3a1ff2…1a52ef34` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | Aptos | `0xf37a8864…d3b9c2e9` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | TON | `0:086fa2a6…baed9dcc` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | BNB Smart Chain | `0x5d3a1ff2…1a52ef34` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | ZKsync Era | `0x39fe7a0d…f0b3db0d` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | OP Mainnet | `0x5d3a1ff2…1a52ef34` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | Base | `0x5d3a1ff2…1a52ef34` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | Mantle | `0x5d3a1ff2…1a52ef34` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | Berachain | `0x5d3a1ff2…1a52ef34` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | Linea | `0x5d3a1ff2…1a52ef34` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | Scroll | `0x5d3a1ff2…1a52ef34` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | X Layer | `0x5d3a1ff2…1a52ef34` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | MegaETH | `0x5d3a1ff2…1a52ef34` | [docs.megaeth.com](https://docs.megaeth.com/developer-docs/overview-1/contracts.md) | 2026-11-30 |
| USDE | Avalanche C-Chain | `0x5d3a1ff2…1a52ef34` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#avalanche.tokens) | 2026-11-30 |
| USDE | Manta Pacific | `0x5d3a1ff2…1a52ef34` | [docs.ethena.fi](https://docs.ethena.fi/technical-design/key-addresses.md) | 2026-11-30 |
| USDE | Monad | `0x5d3a1ff2…1a52ef34` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#monad.tokens) | 2026-11-30 |
| USDE | Plasma | `0x5d3a1ff2…1a52ef34` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#plasma.tokens) | 2026-11-30 |
| USDE | HyperEVM | `0x5d3a1ff2…1a52ef34` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#hyperliquid.tokens) | 2026-11-30 |
| USDE | Robinhood Chain | `0x5d3a1ff2…1a52ef34` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#robinhood.tokens) | 2026-11-30 |
| USDE | Ink | `0x5d3a1ff2…1a52ef34` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata#ink.tokens) | 2026-11-30 |
| USDF | Ethereum | `0xfa2b947e…7c24cec2` | [docs.falcon.finance](https://docs.falcon.finance/resources/smart-contracts/) | 2026-11-30 |
| USDF | BNB Smart Chain | `0xb3b02e4a…ec1ee9d2` | [docs.falcon.finance](https://docs.falcon.finance/resources/smart-contracts/) | 2026-11-30 |
| USDF | XDC Network | `0x8210c063…3773c44b` | [docs.falcon.finance](https://docs.falcon.finance/resources/smart-contracts/) | 2026-11-30 |
| USDF | Base | `0x8210c063…3773c44b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/3b4eceb12b22fdca7bba4d374c8b00d3a0b7c91f/src/config/data/ccip/v1_2_0/mainnet/tokens.json) | 2026-11-30 |
| USDG | Ethereum | `0xe3431676…8795491d` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/usdg/mainnet.md) | 2026-11-30 |
| USDG | Solana | `2u1tszSeqZ…MWGWjGWH` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/usdg/mainnet.md) | 2026-11-30 |
| USDG | Robinhood Chain | `0x5fc5360d…16f1d168` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/usdg/mainnet) | 2026-11-30 |
| USDG | Ink | `0xe3431676…8795491d` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/usdg/mainnet.md) | 2026-11-30 |
| USDG | X Layer | `0x4ae46a50…933d2dc8` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/usdg/mainnet.md) | 2026-11-30 |
| USDG | Mantle | `0x063c1d1e…2c49c086` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/usdg/mainnet.md) | 2026-11-30 |
| USDG | Arbitrum One | `0x004b5068…984b9bbc` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/usdg/mainnet.md) | 2026-11-30 |
| USDGO | Solana | `72puLt71H9…7p8gxigu` | [usdgo.com](https://www.usdgo.com/en/addresses) | 2026-11-30 |
| USDGO | Ethereum | `0x4cf5920d…cf03ecf5` | [usdgo.com](https://www.usdgo.com/en/transparency) | 2026-11-30 |
| USDS | Ethereum | `0xdc035d45…e407384f` | [chainlog.sky.money](https://chainlog.sky.money/api/mainnet/active.json) | 2026-11-30 |
| USDS | Solana | `USDSwr9Apd…R81vTwcA` | [wormhole.com](https://wormhole.com/blog/sky-formerly-maker-expands-usds-to-solana-with-wormhole-ntt) | 2026-11-30 |
| USDS | Arbitrum One | `0x6491c05a…749b876b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sky-ecosystem/spells-mainnet/c16b7547f87b308a6c811bb7010176100454507c/src/test/addresses_arbitrum.sol) | 2026-11-30 |
| USDS | OP Mainnet | `0x4f13a96e…1f20edc3` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sky-ecosystem/spells-mainnet/349afbb269473421fb8550e700c98db88b45fdde/archive/2025-05-29-DssSpell/DssSpell.sol) | 2026-11-30 |
| USDS | Avalanche C-Chain | `0x86ff09db…06d1d470` | [forum.skyeco.com](https://forum.skyeco.com/t/skylink-bridge-to-avalanche/27825) | 2026-11-30 |
| USDS | Base | `0x820c137f…168921dc` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sky-ecosystem/spells-mainnet/c16b7547f87b308a6c811bb7010176100454507c/src/test/addresses_base.sol) | 2026-11-30 |
| USDS | Unichain | `0x7e10036a…52313f9c` | [raw.githubusercontent.com](https://raw.githubusercontent.com/sky-ecosystem/spells-mainnet/349afbb269473421fb8550e700c98db88b45fdde/archive/2025-05-29-DssSpell/DssSpell.sol) | 2026-11-30 |
| USDT | Ethereum | `0xdac17f95…3d831ec7` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT | Solana | `Es9vMFrzaC…8BenwNYB` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT | TRON | `TR7NHqjeKQ…SzgjLj6t` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT | Avalanche C-Chain | `0x9702230a…4df4a8c7` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT | Aptos | `0x357b0b74…ffc9dc2b` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT | TON | `0:b113a994…c3621dfe` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT | NEAR | `usdt.tether-token.near` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT | BNB Smart Chain | `0x55d39832…b3197955` | [raw.githubusercontent.com](https://raw.githubusercontent.com/bnb-chain/bcfusion/26b36d15803eb30edfa1db08290c0fd8d247c42c/README.md) | 2026-11-30 |
| USDT | Celo | `0x48065fbb…87483d5e` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT | opBNB | `0x9e5aac1b…09ca96f3` | [raw.githubusercontent.com](https://raw.githubusercontent.com/bnb-chain/opbnb-bridge-tokens/21699c666d8a337b54d8e181b4fb6088f4172f9d/data/USDT/data.json) | 2026-11-30 |
| USDT | Kaia | `0xd077a400…943e4fdb` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT | Kava EVM | `0x919c1c26…5769109c` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT | Polkadot Asset Hub | `1984` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| USDT0 | Arbitrum One | `0xfd086bc7…b69fcbb9` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | OP Mainnet | `0x01bff417…5dbc1071` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | HyperEVM | `0xb8ce59fc…4f625ebb` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | Polygon PoS | `0xc2132d05…04b58e8f` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | Mantle | `0x779ded0c…be713736` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | Sei | `0x9151434b…f660ecc5` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | Berachain | `0x779ded0c…be713736` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | Unichain | `0x9151434b…f660ecc5` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | Ink | `0x0200c290…f58470c1` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | X Layer | `0x779ded0c…be713736` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | Plasma | `0xb8ce59fc…4f625ebb` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USDT0 | Flare | `0xe7cd86e1…750fc82d` | [docs.usdt0.to](https://docs.usdt0.to/technical-documentation/deployments) | 2026-11-30 |
| USDT0 | MegaETH | `0xb8ce59fc…4f625ebb` | [docs.usdt0.to](https://docs.usdt0.to/technical-documentation/deployments) | 2026-11-30 |
| USDT0 | Monad | `0xe7cd86e1…750fc82d` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| USELESS | Solana | `Dz9mQ9NzkB…iW8Mbonk` | [theuselesscoin.com](https://theuselesscoin.com/assets/index-D482JUrY.js) | 2026-12-01 |
| VIRTUAL | Ethereum | `0x44ff8620…a091bf73` | [whitepaper.virtuals.io](https://whitepaper.virtuals.io/info-hub/important-links-and-resources/virtuals-protocol-contract-addresses.md) | 2026-11-30 |
| VIRTUAL | Solana | `3iQL8BFS2v…T2Zfyr9y` | [whitepaper.virtuals.io](https://whitepaper.virtuals.io/info-hub/important-links-and-resources/virtuals-protocol-contract-addresses.md) | 2026-11-30 |
| VIRTUAL | Base | `0x0b3e3284…e24e7e1b` | [whitepaper.virtuals.io](https://whitepaper.virtuals.io/info-hub/important-links-and-resources/virtuals-protocol-contract-addresses.md) | 2026-11-30 |
| VIRTUAL | Robinhood Chain | `0xc6911796…cd3d9c31` | [whitepaper.virtuals.io](https://whitepaper.virtuals.io/info-hub/important-links-and-resources/virtuals-protocol-contract-addresses.md) | 2026-11-30 |
| VIRTUAL | Arc | `0x8c4252c8…ebf842b7` | [whitepaper.virtuals.io](https://whitepaper.virtuals.io/info-hub/important-links-and-resources/virtuals-protocol-contract-addresses.md) | 2026-11-30 |
| VSN | Ethereum | `0x699ccf91…899bf753` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/3b4eceb12b22fdca7bba4d374c8b00d3a0b7c91f/src/config/data/ccip/v1_2_0/mainnet/tokens.json) | 2026-12-01 |
| VSN | Arbitrum One | `0x6fbbbd8b…f87db74b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/smartcontractkit/documentation/3b4eceb12b22fdca7bba4d374c8b00d3a0b7c91f/src/config/data/ccip/v1_2_0/mainnet/tokens.json) | 2026-12-01 |
| VVV | Base | `0xacfe6019…88cc21bf` | [raw.githubusercontent.com](https://raw.githubusercontent.com/veniceai/api-docs/adcb88c7627130a0e001b6374a790b4b42f860fe/overview/vvv-diem.mdx) | 2026-11-30 |
| W | Ethereum | `0xb0ffa800…d87b2b91` | [raw.githubusercontent.com](https://raw.githubusercontent.com/wormhole-foundation/connect-w/62f8216d726513240240bee3b20b8ffd1a436daa/src/deployments/W-Wormhole.json) | 2026-11-30 |
| W | Solana | `85VBFQZC9T…GjstQAmQ` | [raw.githubusercontent.com](https://raw.githubusercontent.com/wormhole-foundation/connect-w/62f8216d726513240240bee3b20b8ffd1a436daa/src/deployments/W-Wormhole.json) | 2026-11-30 |
| W | Arbitrum One | `0xb0ffa800…d87b2b91` | [raw.githubusercontent.com](https://raw.githubusercontent.com/wormhole-foundation/connect-w/62f8216d726513240240bee3b20b8ffd1a436daa/src/deployments/W-Wormhole.json) | 2026-11-30 |
| W | Base | `0xb0ffa800…d87b2b91` | [raw.githubusercontent.com](https://raw.githubusercontent.com/wormhole-foundation/connect-w/62f8216d726513240240bee3b20b8ffd1a436daa/src/deployments/W-Wormhole.json) | 2026-11-30 |
| W | OP Mainnet | `0xb0ffa800…d87b2b91` | [raw.githubusercontent.com](https://raw.githubusercontent.com/wormhole-foundation/connect-w/62f8216d726513240240bee3b20b8ffd1a436daa/src/deployments/W-Wormhole.json) | 2026-11-30 |
| WAL | Sui | `0x356a26eb…wal::wal` | [raw.githubusercontent.com](https://raw.githubusercontent.com/MystenLabs/walrus/2bd352b6a668bf6d73416536f9b2ed9beed61e84/docs/content/network-reference.mdx) | 2026-11-30 |
| WBETH | Ethereum | `0xa2e33566…ae27e2e1` | [binance.com](https://www.binance.com/en/earn/ethereum-staking) | 2026-11-30 |
| WBETH | BNB Smart Chain | `0xa2e33566…ae27e2e1` | [binance.com](https://www.binance.com/en/earn/ethereum-staking) | 2026-11-30 |
| WBT | Ethereum | `0x925206b8…bb734f59` | [docs.whitechain.io](https://docs.whitechain.io/learn/general/get-wbt.md) | 2026-11-30 |
| WBT | TRON | `TFptbWaARr…mhPx82Bt` | [docs.whitechain.io](https://docs.whitechain.io/learn/general/get-wbt.md) | 2026-11-30 |
| WBTC | Ethereum | `0x2260fac5…3bc2c599` | [docs.wbtc.network](https://docs.wbtc.network/resources/contract-addresses) | 2026-11-30 |
| WBTC | Sei | `0x0555e30d…230d2b9c` | [wbtc.network](https://wbtc.network/ecosystem) | 2026-11-30 |
| WBTC | Monad | `0x0555e30d…230d2b9c` | [wbtc.network](https://wbtc.network/ecosystem) | 2026-11-30 |
| WBTC | Avalanche C-Chain | `0x0555e30d…230d2b9c` | [wbtc.network](https://wbtc.network/ecosystem) | 2026-11-30 |
| WBTC | Sonic | `0x0555e30d…230d2b9c` | [wbtc.network](https://wbtc.network/ecosystem) | 2026-11-30 |
| WBTC | Berachain | `0x0555e30d…230d2b9c` | [wbtc.network](https://wbtc.network/ecosystem) | 2026-11-30 |
| WBTC | BNB Smart Chain | `0x0555e30d…230d2b9c` | [wbtc.network](https://wbtc.network/ecosystem) | 2026-11-30 |
| WBTC | Unichain | `0x0555e30d…230d2b9c` | [wbtc.network](https://wbtc.network/ecosystem) | 2026-11-30 |
| WBTC | OP Mainnet | `0x68f180fc…bf0a2095` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/optimism.tokenlist.json) | 2026-11-30 |
| WBTC | Arbitrum One | `0x2f2a2543…aefc5b0f` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_arb_whitelist_era.json) | 2026-11-30 |
| WBTC | Polygon PoS | `0x1bfd6703…47d9bfd6` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/defaultTokens.json) | 2026-11-30 |
| WBTC | Linea | `0x3aab2285…9d05a9b4` | [raw.githubusercontent.com](https://raw.githubusercontent.com/Consensys/linea-token-list/e60831eaccf1d0deb27ba3f1e2157583f4ad618a/json/linea-mainnet-token-shortlist.json) | 2026-11-30 |
| WBTC | Scroll | `0x3c1bca5a…aca60cf1` | [raw.githubusercontent.com](https://raw.githubusercontent.com/scroll-tech/token-list/6eeaa26b136fb47fa2e895a50409d963af2adcdf/data/WBTC/data.json) | 2026-11-30 |
| WBTC | Solana | `5XZw2LKTyr…UsPDuVqQ` | [wbtc.network](https://wbtc.network/transparency) | 2026-11-30 |
| WBTC | TRON | `TYhWwKpw43…f2au7SMi` | [wbtc.network](https://wbtc.network/transparency) | 2026-11-30 |
| WBTC | Kava EVM | `0xb5c4423a…fcae6992` | [wbtc.network](https://wbtc.network/transparency) | 2026-11-30 |
| WBTC | 0G | `0x0555e30d…230d2b9c` | [wbtc.network](https://wbtc.network/ecosystem) | 2026-11-30 |
| WBTC | Mantle | `0xcabae6f6…09aebfa2` | [raw.githubusercontent.com](https://raw.githubusercontent.com/mantlenetworkio/mantle-token-lists/d50e51f87ac99baff81d21f9cc4785a05c1a08fa/data/WBTC/data.json) | 2026-11-30 |
| WBTC | Celo | `0x8ac2901d…e3995b2d` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/optimism.tokenlist.json) | 2026-11-30 |
| WEETH | Ethereum | `0xcd5fe23c…e359b7ee` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | Arbitrum One | `0x35751007…d2cf4dbe` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | Base | `0x04c0599a…976c150a` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | OP Mainnet | `0x5a7facb9…6e73cbff` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | BNB Smart Chain | `0x04c0599a…976c150a` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | Avalanche C-Chain | `0xa3d68b74…9044914b` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | Linea | `0x1bf74c01…5e0b8aa6` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | HyperEVM | `0xa3d68b74…9044914b` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | Ink | `0xa3d68b74…9044914b` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | Katana | `0x98939894…07dc19a7` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | Monad | `0xa3d68b74…9044914b` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | Plasma | `0xa3d68b74…9044914b` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | Stable | `0x60a08269…c7f75009` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WEETH | Unichain | `0x7dcc39b4…7fef80f7` | [etherfi.gitbook.io](https://etherfi.gitbook.io/etherfi/developers/contracts-and-integrations/deployed-contracts.md) | 2026-11-30 |
| WETH | Ethereum | `0xc02aaa39…3c756cc2` | [raw.githubusercontent.com](https://raw.githubusercontent.com/gnosis/canonical-weth/master/README.md) | 2026-11-30 |
| WETH | Arbitrum One | `0x82af4944…523fbab1` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_arb_whitelist_era.json) | 2026-11-30 |
| WETH | OP Mainnet | `0x42000000…00000006` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/specs/81d5093b8636112365ebad826f746716008ce3f9/specs/protocol/predeploys.md) | 2026-11-30 |
| WETH | Base | `0x42000000…00000006` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/specs/81d5093b8636112365ebad826f746716008ce3f9/specs/protocol/predeploys.md) | 2026-11-30 |
| WETH | Unichain | `0x42000000…00000006` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/specs/81d5093b8636112365ebad826f746716008ce3f9/specs/protocol/predeploys.md) | 2026-11-30 |
| WETH | Ink | `0x42000000…00000006` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/specs/81d5093b8636112365ebad826f746716008ce3f9/specs/protocol/predeploys.md) | 2026-11-30 |
| WETH | World Chain | `0x42000000…00000006` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/specs/81d5093b8636112365ebad826f746716008ce3f9/specs/protocol/predeploys.md) | 2026-11-30 |
| WETH | Polygon PoS | `0x7ceb23fd…f1b9f619` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/defaultTokens.json) | 2026-11-30 |
| WETH | Linea | `0xe5d7c2a4…af5cf34f` | [raw.githubusercontent.com](https://raw.githubusercontent.com/Consensys/linea-token-list/e60831eaccf1d0deb27ba3f1e2157583f4ad618a/json/linea-mainnet-token-shortlist.json) | 2026-11-30 |
| WETH | Scroll | `0x53000000…00000004` | [raw.githubusercontent.com](https://raw.githubusercontent.com/scroll-tech/scroll-documentation/762fb923680aaea700ced619a88483a7005c4f9b/src/content/docs/en/developers/scroll-contracts.mdx) | 2026-11-30 |
| WETH | ZKsync Era | `0x5aea5775…239d9a91` | [raw.githubusercontent.com](https://raw.githubusercontent.com/zksync-association/docs/06542fc7e7ceb4b79e13a1dd00ce4190dc242dcf/docs/zk-nation/zksync-governance-contract-addresses.md) | 2026-11-30 |
| WETH | Mantle | `0xdeaddead…dead1111` | [raw.githubusercontent.com](https://raw.githubusercontent.com/mantlenetworkio/mantle-token-lists/d50e51f87ac99baff81d21f9cc4785a05c1a08fa/data/WETH/data.json) | 2026-11-30 |
| WETH | Avalanche C-Chain | `0x49d5c2bd…6bc10bab` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ava-labs/avalanche-bridge-resources/97e5c9339712704c7bdbc2de6df40315db5c5c7c/avalanche_contract_address.json) | 2026-11-30 |
| WETH | Celo | `0xd221812d…6167d9af` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/optimism.tokenlist.json) | 2026-11-30 |
| WIF | Solana | `EKpQGSJtjM…dM65zcjm` | [web.archive.org](https://web.archive.org/web/20250203211012/https://dogwifcoin.org/) | 2026-11-30 |
| WIN | TRON | `TLa2f6VPqD…ay5wYjU7` | [raw.githubusercontent.com](https://raw.githubusercontent.com/wink-link/winklink-doc/bf292c1fcc43a37850da132be793da30aeff3b83/docs/vrf.md) | 2026-12-01 |
| WLD | Ethereum | `0x163f8c24…60318753` | [whitepaper.world.org](https://whitepaper.world.org/designing-for-scale/2025-04-28) | 2026-11-30 |
| WLD | OP Mainnet | `0xdc6ff44d…dc6226f1` | [whitepaper.world.org](https://whitepaper.world.org/designing-for-scale/2025-04-28) | 2026-11-30 |
| WLD | World Chain | `0x2cfc85d8…30863003` | [docs.world.org](https://docs.world.org/world-chain/reference/useful-contracts.md) | 2026-11-30 |
| WLFI | Ethereum | `0xda5e1988…847cbef6` | [docs.worldlibertyfinancial.com](https://docs.worldlibertyfinancial.com/wlfi-token/contract-addresses) | 2026-11-30 |
| WLFI | Solana | `WLFinEv6yp…Ge7oC16g` | [docs.worldlibertyfinancial.com](https://docs.worldlibertyfinancial.com/wlfi-token/contract-addresses.md) | 2026-11-30 |
| WLFI | BNB Smart Chain | `0x47474747…0fb1deea` | [docs.worldlibertyfinancial.com](https://docs.worldlibertyfinancial.com/wlfi-token/contract-addresses) | 2026-11-30 |
| WSTETH | Ethereum | `0x7f39c581…935e2ca0` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/855c90a504f360aa23ad401740000090ea28ff82/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | Unichain | `0xc02fe731…54a92001` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/855c90a504f360aa23ad401740000090ea28ff82/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | Arbitrum One | `0x5979d7b5…a4800529` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/5e7d7806f3679c4bd1832c855facffea97f27975/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | OP Mainnet | `0x1f32b1c2…4a194ebb` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/5e7d7806f3679c4bd1832c855facffea97f27975/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | Base | `0xc1cba3fc…2f0ee452` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/5e7d7806f3679c4bd1832c855facffea97f27975/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | Polygon PoS | `0x03b54a6e…93b3bccd` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/5e7d7806f3679c4bd1832c855facffea97f27975/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | Linea | `0xb5bedd42…a568fc8f` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/5e7d7806f3679c4bd1832c855facffea97f27975/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | Scroll | `0xf610a9df…7d7cda32` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/5e7d7806f3679c4bd1832c855facffea97f27975/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | ZKsync Era | `0x703b52f2…849fe867` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/5e7d7806f3679c4bd1832c855facffea97f27975/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | Mantle | `0x458ed78e…e5242a83` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/5e7d7806f3679c4bd1832c855facffea97f27975/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | BNB Smart Chain | `0x26c5e015…52e9611c` | [raw.githubusercontent.com](https://raw.githubusercontent.com/lidofinance/docs/5e7d7806f3679c4bd1832c855facffea97f27975/docs/deployed-contracts/index.md) | 2026-11-30 |
| WSTETH | Starknet | `0x00579127…9139e38b` | [raw.githubusercontent.com](https://raw.githubusercontent.com/starknet-io/starknet-addresses/51b31a7854442e020508f2fc625078f65eb279d8/bridged_tokens/mainnet.json) | 2026-11-30 |
| XAUT | Ethereum | `0x68749665…22782f38` | [tether.to](https://tether.to/en/supported-protocols/) | 2026-11-30 |
| XAUT0 | Solana | `AymATz4TCL…JPzLpU9P` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| XAUT0 | Arbitrum One | `0x40461291…f10d7159` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| XAUT0 | Avalanche C-Chain | `0x2775d510…eed1dd32` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| XAUT0 | TON | `0:3547f2ee…add74ac6` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| XAUT0 | BNB Smart Chain | `0x21caef8a…7696a3bf` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| XAUT0 | HyperEVM | `0xf4d92352…ebe37949` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| XAUT0 | Polygon PoS | `0xf1815bd5…14045d14` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| XAUT0 | Celo | `0xaf37e8b6…c30847ff` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| XAUT0 | Ink | `0xf50258d3…65b50dac` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| XAUT0 | Stable | `0xb8ce59fc…4f625ebb` | [docs.usdt0.to](https://docs.usdt0.to/technical-documentation/deployments) | 2026-11-30 |
| XAUT0 | Monad | `0x01bff417…5dbc1071` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| XAUT0 | Plasma | `0x1b64b902…46d4d193` | [docs.usdt0.to](https://docs.usdt0.to/api/deployments) | 2026-11-30 |
| YFI | Ethereum | `0x0bc529c0…7f6ad93e` | [raw.githubusercontent.com](https://raw.githubusercontent.com/yearn/yearn-devdocs/622dd935f431d144a2dbe6306cabb9cc9e56b875/docs/developers/addresses/core-contracts.md) | 2026-12-01 |
| YFI | Polygon PoS | `0xda537104…465260b6` | [raw.githubusercontent.com](https://raw.githubusercontent.com/yearn/yearn-devdocs/622dd935f431d144a2dbe6306cabb9cc9e56b875/docs/developers/addresses/core-contracts.md) | 2026-12-01 |
| YFI | Base | `0x9eaf8c1e…ad3cb239` | [raw.githubusercontent.com](https://raw.githubusercontent.com/yearn/yearn-devdocs/622dd935f431d144a2dbe6306cabb9cc9e56b875/docs/developers/addresses/core-contracts.md) | 2026-12-01 |
| YFI | Arbitrum One | `0x82e3a8f0…085b1582` | [tokenlist.arbitrum.io](https://tokenlist.arbitrum.io/ArbTokenLists/arbed_arb_whitelist_era.json) | 2026-12-01 |
| ZAMA | Ethereum | `0xa12cc123…c249f4f3` | [raw.githubusercontent.com](https://raw.githubusercontent.com/zama-ai/protocol-apps/742216376d821cedbb9c8a2e89f0a1cb0beb147c/docs/addresses/mainnet/ethereum.md) | 2026-12-01 |
| ZAMA | BNB Smart Chain | `0x6907a598…e787519f` | [raw.githubusercontent.com](https://raw.githubusercontent.com/zama-ai/protocol-apps/742216376d821cedbb9c8a2e89f0a1cb0beb147c/docs/addresses/mainnet/bsc.md) | 2026-12-01 |
| ZAMA | HyperEVM | `0x43cdd2cc…50ebbb01` | [raw.githubusercontent.com](https://raw.githubusercontent.com/zama-ai/protocol-apps/742216376d821cedbb9c8a2e89f0a1cb0beb147c/docs/addresses/mainnet/hyper_evm.md) | 2026-12-01 |
| ZAMA | Solana | `4Zp52aF4hZ…rQDqeTKh` | [raw.githubusercontent.com](https://raw.githubusercontent.com/zama-ai/protocol-apps/742216376d821cedbb9c8a2e89f0a1cb0beb147c/docs/addresses/mainnet/solana.md) | 2026-12-01 |
| ZBCN | Solana | `ZBCNpuD7YM…ewNRm9RU` | [cdn.prod.website-files.com](https://cdn.prod.website-files.com/68caaf537569afdf5b2312c1/6ada4b107563c3ffdca87ad2_Zebec_MiCA_White_Paper_October_2026.pdf) | 2026-11-30 |
| ZEN | Base | `0xf43eb8de…ea179229` | [raw.githubusercontent.com](https://raw.githubusercontent.com/HorizenOfficial/horizen-docs/9f50d3be6a72551e9561d1b1e2bc34accac01579/docs/vela/reference/token-addresses.md) | 2026-12-01 |
| ZK | ZKsync Era | `0x5a7d6b2f…907eaf3e` | [docs.zknation.io](https://docs.zknation.io/zk-token/zk-token) | 2026-11-30 |
| ZRO | Ethereum | `0x6985884c…f13271cd` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) | 2026-11-30 |
| ZRO | Arbitrum One | `0x6985884c…f13271cd` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) | 2026-11-30 |
| ZRO | Base | `0x6985884c…f13271cd` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) | 2026-11-30 |
| ZRO | BNB Smart Chain | `0x6985884c…f13271cd` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO,ETHFI,PEPE) | 2026-11-30 |
| ZRO | Polygon PoS | `0x6985884c…f13271cd` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO) | 2026-11-30 |
| ZRO | OP Mainnet | `0x6985884c…f13271cd` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO) | 2026-11-30 |
| ZRO | Avalanche C-Chain | `0x6985884c…f13271cd` | [metadata.layerzero-api.com](https://metadata.layerzero-api.com/v1/metadata/experiment/ofts/list?symbols=ZRO) | 2026-11-30 |
| ZRX | Ethereum | `0xe41d2489…4699f498` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xProject/protocol/2c8e51e36ccbafa39f7c9003f4087710665acb02/docs/basics/addresses.rst) | 2026-12-01 |
| ZRX | OP Mainnet | `0xd1917629…fa3c2f33` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/data/ZRX/data.json) | 2026-12-01 |
| ZRX | Base | `0x3bb4445d…bc9779d0` | [raw.githubusercontent.com](https://raw.githubusercontent.com/ethereum-optimism/ethereum-optimism.github.io/69f8dd4e2b8b785c3f493576a95b284cd6385f4e/data/ZRX/data.json) | 2026-12-01 |
| ZRX | Polygon PoS | `0x5559edb7…ca6be3d5` | [raw.githubusercontent.com](https://raw.githubusercontent.com/0xPolygon/polygon-token-list/ba9ffe887764cccdf5a0fc437011ec4eb8511dab/src/tokens/mappedTokens.json) | 2026-12-01 |
| 币安人生 | BNB Smart Chain | `0x924fa68a…e7744444` | [four.meme](https://four.meme/token/0x924fa68a0fc644485b8df8abfa0a41c2e7744444) | 2026-11-30 |
| CHZ | Ethereum | `0x3506424f…f8e3b4af` | [chiliz.com](https://www.chiliz.com/chain/) | 2026-11-30 |
| METIS | Ethereum | `0x9e32b13c…53d6ed8e` | [raw.githubusercontent.com](https://raw.githubusercontent.com/MetisProtocol/metis-sequencer-contract/65a020ac07a9b12692d3ab4cc79a35f7496927ec/ts-src/utils/address.ts) | 2026-11-30 |
| MANTA | Manta Pacific | `0x95cef134…1ac544e5` | [docs.manta.network](https://docs.manta.network/docs/mantaToken/) | 2026-11-30 |
| KAT | Katana | `0x7f1f4b4b…e5abdc2d` | [docs.katana.network](https://docs.katana.network/katana/technical-reference/contract-addresses/) | 2026-11-30 |
| MEGA | MegaETH | `0x28b7e77f…c1c29861` | [docs.megaeth.com](https://docs.megaeth.com/developer-docs/overview-1/contracts.md) | 2026-11-30 |
| MERL | Merlin Chain | `0x5c46bff4…8bc87378` | [docs.merlinchain.io](https://docs.merlinchain.io/merlin-docs/developers/builder-guides/general-contracts/bridged-tokens.md) | 2026-11-30 |
| STABLE | Stable | `0x00000000…00001003` | [docs.stable.xyz](https://docs.stable.xyz/llms-full.txt) | 2026-11-30 |
| INJ | Ethereum | `0xe28b3b32…5aceca30` | [raw.githubusercontent.com](https://raw.githubusercontent.com/InjectiveLabs/injective-lists/c2daff92a75a3eec62b59b0a61af65ba1c332cb6/src/data/tokens/erc20.ts) | 2026-11-30 |
| VTHO | VeChainThor | `0x00000000…65726779` | [docs.vechain.org](https://docs.vechain.org/developer-resources/built-in-contracts) | 2026-11-30 |
| STRK | Ethereum | `0xca14007e…b0d42766` | [raw.githubusercontent.com](https://raw.githubusercontent.com/starknet-io/starknet-addresses/51b31a7854442e020508f2fc625078f65eb279d8/bridged_tokens/mainnet.json) | 2026-11-30 |
| tVTHO | VeChainThor Testnet | `0x00000000…65726779` | [docs.vechain.org](https://docs.vechain.org/developer-resources/built-in-contracts) | 2026-11-30 |
| tUSDC | Ethereum Sepolia | `0x1c7d4b19…379c7238` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Arbitrum Sepolia | `0x75faf114…ce46aa4d` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Base Sepolia | `0x036cbd53…8f3dcf7e` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Avalanche Fuji C-Chain | `0x54258902…1a31bc65` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Polygon PoS Amoy | `0x41e94eb0…fb0e7582` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | HyperEVM Testnet | `0x2b3370ee…6457d8ab` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Solana Devnet | `4zMMC9srt5…gZJDncDU` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Sui Testnet | `0xa1ec7fc0…dc::usdc` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Aptos Testnet | `0x69091fba…daf52832` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | NEAR Testnet | `3e2210e118…4afcb8af` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Linea Sepolia | `0xfece4462…0e16d9b7` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Celo Sepolia | `0x01c5c012…739bc44e` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Cronos EVM Testnet | `0xeb33dc5f…6ab59794` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | ZKsync Era Sepolia | `0xae045de5…f5a7f853` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Sonic Testnet | `0x0ba30458…fd30bc51` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | Ink Sepolia | `0xfabab97d…326300ac` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tUSDC | X Layer Testnet | `0xdec90b78…a2d4b9b3` | [developers.circle.com](https://developers.circle.com/stablecoins/usdc-contract-addresses.md) | 2026-11-30 |
| tPYUSD | Ethereum Sepolia | `0xcac524bc…5b1b3bb9` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/testnet.md) | 2026-11-30 |
| tPYUSD | Arbitrum Sepolia | `0x637a1259…438ab1b1` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/testnet.md) | 2026-11-30 |
| tPYUSD | Polygon PoS Amoy | `0x4549bb98…65e8f54c` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/testnet.md) | 2026-11-30 |
| tPYUSD | X Layer Testnet | `0xba4966f3…75fd89aa` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/testnet.md) | 2026-11-30 |
| tPYUSD | Solana Devnet | `CXk2AMBfi3…MgzeUynM` | [docs.paxos.com](https://docs.paxos.com/guides/stablecoin/pyusd/testnet.md) | 2026-11-30 |

## No longer in the catalog

| Token | Network | Contract | Last state | Checked |
|---|---|---|---|---|
| aerodrome-finance | Base | `0x940181a9…8fd98631` | Replaced by Aero's AERO, which holders upgrade to one way since 2026-10-21 (notes.md). | 2026-11-27 |
| blast | Blast | `0xb1a5700f…6e88e2ad` | Removed with the Blast network, which shut down on 2026-11-04 (../networks/notes.md). | 2026-10-05 |
| dai | ZKsync Era | `0x4b9eb6c0…398cb656` | Removed from core/data/tokens.toml on 2026-11-30: no issuer or bridge page names it. | 2026-11-30 |
| pepe | Avalanche C-Chain | `0xa659d083…6727be6d` | Removed at the user's request: no issuer or official bridge source names it. | 2026-10-05 |
| zksync | Ethereum | `0x66a5cfb2…a649c0a5` | Removed from core/data/tokens.toml on 2026-11-30: no issuer or bridge page names it. | 2026-11-30 |
| usdt0 (native face) | Stable | `0x779ded0c…be713736` | Not a catalog token: the network coin's ERC-20 face, checked against its issuer's page. | 2026-11-24 |
| usd-coin (native face) | Arc | `0x36000000…00000000` | Not a catalog token: the network coin's ERC-20 face, checked against its issuer's page. | 2026-11-24 |
| curve-dao-token | Ink | `0xac73671a…d1c2ccb3` | Removed from core/data/tokens.toml on 2026-11-30: no issuer or bridge list names it, and 1 CRV is in circulation. | 2026-11-30 |
