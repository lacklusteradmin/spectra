# Staking

The protocol evidence behind each staking flow core offers: the official
program or canister sources (with SHA-256), independent SDK fixtures, and
read-only reads or simulations on mainnet. Nothing was signed, funded or
broadcast.

[staking.json](staking.json) holds the evidence, under the key the table
names.

| Network | Evidence in staking.json | Checked |
|---|---|---|
| Solana (`solana`) | `account_staking`, `solana_simulation` | 2026-10-04 |
| Sui (`sui`) | `account_staking` | 2026-10-04 |
| Aptos (`aptos`) | `account_staking` | 2026-10-04 |
| NEAR (`near`) | `account_staking` | 2026-10-04 |
| Polkadot Asset Hub (`polkadot`) | — | not checked |
| Internet Computer (`internet-computer`) | `internet_computer` | 2026-10-04 |
| Bitcoin through Babylon Genesis (`bitcoin`) | `babylon` | 2026-12-09 |
