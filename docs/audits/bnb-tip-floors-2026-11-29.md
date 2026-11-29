# opBNB and BNB testnet tip floors — 2026-11-29

opBNB's and BNB testnet's nodes answer `eth_feeHistory` with a zero base fee
and, for many blocks, a zero lowest tip (docs/audits/endpoints-2026-11-26).
Core prices an EVM transfer at twice the next base fee plus the last block's
25th-percentile tip, so such a block priced the transfer at zero, which the
send path refuses. The readings below were taken on 2026-11-29 (UTC) without
API keys; every request was a read.

## The documented minimum

BNB Chain's opBNB documentation, "Gas and Fees", Current configuration
(<https://docs.bnbchain.org/bnb-opbnb/core-concepts/gas-and-fees/>, page dated
March 16, 2026):

| Network | Floor base price | Minimum priority price |
|---|---|---|
| opBNB Testnet | 8 wei (dynamic) | 1001 wei |
| opBNB Mainnet | 8 wei (dynamic) | 1001 wei |
| BSC Testnet | 0 | 0.1 Gwei (standard) |
| BSC Mainnet | 0 | 0.05 Gwei (standard) |

The page says the minimum priority price is preconfigured and that a
transaction may give any priority price above it. The older "Wallet Gas Price
Setting" page (<https://docs.bnbchain.org/bnb-opbnb/developers/set-gas-price/>,
dated July 2, 2024) says opBNB's priority fee "can also be as low as
0.000000001 gwei" (1 wei). The configuration table is the newer, per-network
statement; 1001 wei is above every tip seen included below.

## The networks' answers

| Reading | opBNB (`opbnb-mainnet-rpc.bnbchain.org`) | BNB testnet (`data-seed-prebsc-1-s1.bnbchain.org:8545`, `bsc-testnet-rpc.publicnode.com`) | BNB Chain (`bsc-dataseed.bnbchain.org`) |
|---|---|---|---|
| `baseFeePerGas`, last 30 blocks | 0 in every block | 0 in every block | 0 in every block |
| 25th-percentile reward, last 30 blocks | 0 in 18 | 0 in 20 | 0 in none; 50,000,000 to 57,000,000 wei |
| `eth_gasPrice`, `eth_maxPriorityFeePerGas` | 1,000,000 wei | 100,000,000 wei | — |

Transactions included in 40 consecutive blocks, deposit transactions
(type `0x7e`) left out, effective tip over the block's base fee:

- **opBNB** (blocks from 211,293,012): 137 transactions. Tips of 1 wei (26),
  2,000 wei (7), 5,243 wei (3), 10,000 wei (50), 100,000 wei (5) and
  1,000,000 wei (25) were included; 11 paid nothing. The 1 wei transactions
  call one contract, `0xa40e1d8ea266387088ab3904d982d146e2727f34`.
- **BNB testnet** (blocks from 145,520,780): 68 transactions. 32 tipped
  0.1 gwei, 5 tipped 0.05 gwei, the rest more; 24 paid nothing. In ten
  later blocks, the transactions paying nothing were BNB Chain's system calls
  to the validator contract `0x0000000000000000000000000000000000001000` (8)
  and two calls from one sender to
  `0xc45d8bd5829fb58efaea6005ede3b0ff43eb5d13`.

## Conclusion

The zero lowest tip is the share of each block's gas used by transactions
paying nothing, not a price either network includes a transfer at. Core
takes the documented minimum priority price as each network's tip floor:
1,001 wei on opBNB and 100,000,000 wei (0.1 gwei) on BNB testnet. BNB
Chain's own fee history gave a lowest tip at or above its documented
0.05 gwei in every block read, so it keeps none.
