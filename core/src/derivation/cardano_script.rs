//! A Cardano native script: the account whose address is the script's
//! hash, and whose spends carry the script and the signatures it asks for.
//! `sig` names a key hash, `all`, `any` and `atLeast` combine scripts, and
//! `after` and `before` bound the slots a spend is valid in. A bound binds
//! only the branch it sits in: under `any` or `atLeast`, a spend need meet
//! only the bounds of the branches it satisfies.
//!
//! The policy is written as cardano-cli writes a simple script:
//! `{"type": "atLeast", "required": 2, "scripts": [{"type": "sig",
//! "keyHash": "…"}, …]}`. Each cosigner's key is derived along CIP-1854
//! (`m/1854'/1815'/account'/role/index`).

use serde::{Deserialize, Serialize};

use crate::derivation::error::DerivationError;
use crate::registry::Chain;

/// How deep scripts may nest: deeper than any wallet writes.
const MAX_DEPTH: usize = 8;

/// A native script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum NativeScript {
    Sig {
        #[serde(rename = "keyHash")]
        key_hash: String,
    },
    All {
        scripts: Vec<NativeScript>,
    },
    Any {
        scripts: Vec<NativeScript>,
    },
    AtLeast {
        required: u64,
        scripts: Vec<NativeScript>,
    },
    /// Valid from this slot on (`InvalidBefore`).
    After {
        slot: u64,
    },
    /// Valid before this slot (`InvalidHereafter`).
    Before {
        slot: u64,
    },
}

fn cbor_uint(n: u64) -> Vec<u8> {
    let mut out = Vec::new();
    match n {
        0..=23 => out.push(n as u8),
        24..=0xff => out.extend([0x18, n as u8]),
        0x100..=0xffff => {
            out.push(0x19);
            out.extend((n as u16).to_be_bytes());
        }
        0x1_0000..=0xffff_ffff => {
            out.push(0x1a);
            out.extend((n as u32).to_be_bytes());
        }
        _ => {
            out.push(0x1b);
            out.extend(n.to_be_bytes());
        }
    }
    out
}

fn cbor_head(major: u8, length: usize) -> Vec<u8> {
    let mut head = cbor_uint(length as u64);
    head[0] |= major << 5;
    head
}

impl NativeScript {
    /// `text` as a native script: well formed, each key hash 28 bytes, each
    /// `atLeast` asking no more than it holds, nested at most eight deep.
    pub(crate) fn parse(text: &str) -> Result<Self, DerivationError> {
        let script: Self = serde_json::from_str(text.trim()).map_err(|_| {
            DerivationError::invalid(
                "A Cardano native script is cardano-cli's JSON: sig, all, any, atLeast, after and before.",
            )
        })?;
        script.check(0)?;
        if script.key_hashes().is_empty() {
            return Err(DerivationError::invalid(
                "A Cardano multisig script names at least one key.",
            ));
        }
        Ok(script)
    }

    fn check(&self, depth: usize) -> Result<(), DerivationError> {
        if depth > MAX_DEPTH {
            return Err(DerivationError::invalid("The script nests too deep."));
        }
        match self {
            Self::Sig { key_hash } => {
                if hex::decode(key_hash)
                    .ok()
                    .filter(|bytes| bytes.len() == 28)
                    .is_none()
                {
                    return Err(DerivationError::invalid(
                        "A script's key hash is 28 bytes of hex.",
                    ));
                }
            }
            Self::All { scripts } | Self::Any { scripts } => {
                for script in scripts {
                    script.check(depth + 1)?;
                }
            }
            Self::AtLeast { required, scripts } => {
                if *required > scripts.len() as u64 {
                    return Err(DerivationError::invalid(
                        "An atLeast script asks for more than it holds.",
                    ));
                }
                for script in scripts {
                    script.check(depth + 1)?;
                }
            }
            Self::After { .. } | Self::Before { .. } => {}
        }
        Ok(())
    }

    /// The policy in the one spelling stored: key hashes lowercase.
    pub(crate) fn canonical(&self) -> String {
        serde_json::to_string(&self.lowercase()).expect("a script serializes")
    }

    fn lowercase(&self) -> Self {
        match self {
            Self::Sig { key_hash } => Self::Sig {
                key_hash: key_hash.to_ascii_lowercase(),
            },
            Self::All { scripts } => Self::All {
                scripts: scripts.iter().map(Self::lowercase).collect(),
            },
            Self::Any { scripts } => Self::Any {
                scripts: scripts.iter().map(Self::lowercase).collect(),
            },
            Self::AtLeast { required, scripts } => Self::AtLeast {
                required: *required,
                scripts: scripts.iter().map(Self::lowercase).collect(),
            },
            other => other.clone(),
        }
    }

    /// The script in CBOR: `[0, keyhash]`, `[1, scripts]`, `[2, scripts]`,
    /// `[3, n, scripts]`, `[4, slot]`, `[5, slot]`.
    pub(crate) fn cbor(&self) -> Vec<u8> {
        let list = |scripts: &[Self]| {
            let mut out = cbor_head(4, scripts.len());
            for script in scripts {
                out.extend(script.cbor());
            }
            out
        };
        let mut out = Vec::new();
        match self {
            Self::Sig { key_hash } => {
                out.extend([0x82, 0x00]);
                let bytes = hex::decode(key_hash).expect("checked");
                out.extend(cbor_head(2, bytes.len()));
                out.extend(bytes);
            }
            Self::All { scripts } => {
                out.extend([0x82, 0x01]);
                out.extend(list(scripts));
            }
            Self::Any { scripts } => {
                out.extend([0x82, 0x02]);
                out.extend(list(scripts));
            }
            Self::AtLeast { required, scripts } => {
                out.extend([0x83, 0x03]);
                out.extend(cbor_uint(*required));
                out.extend(list(scripts));
            }
            Self::After { slot } => {
                out.extend([0x82, 0x04]);
                out.extend(cbor_uint(*slot));
            }
            Self::Before { slot } => {
                out.extend([0x82, 0x05]);
                out.extend(cbor_uint(*slot));
            }
        }
        out
    }

    /// The script's hash: Blake2b-224 of the native-script tag (0) and its
    /// CBOR.
    pub(crate) fn hash(&self) -> [u8; 28] {
        crate::derivation::primitives::blake2b::<28>(&[&[0x00], &self.cbor()])
    }

    /// The account's address on `chain`: a Shelley enterprise address of the
    /// script's hash.
    pub(crate) fn address(&self, chain: Chain) -> Result<String, DerivationError> {
        crate::derivation::cardano::script_enterprise_address(&self.hash(), !chain.is_testnet())
    }

    /// Every key hash the script names, each once, in the order named.
    pub(crate) fn key_hashes(&self) -> Vec<[u8; 28]> {
        let mut found: Vec<[u8; 28]> = Vec::new();
        self.collect_keys(&mut found);
        found
    }

    fn collect_keys(&self, found: &mut Vec<[u8; 28]>) {
        match self {
            Self::Sig { key_hash } => {
                let hash: [u8; 28] = hex::decode(key_hash)
                    .expect("checked")
                    .try_into()
                    .expect("checked");
                if !found.contains(&hash) {
                    found.push(hash);
                }
            }
            Self::All { scripts } | Self::Any { scripts } | Self::AtLeast { scripts, .. } => {
                for script in scripts {
                    script.collect_keys(found);
                }
            }
            Self::After { .. } | Self::Before { .. } => {}
        }
    }

    /// The slots a spend can be valid in, each branch's bounds read on their
    /// own and every key signing: from the first (`None` for the chain's
    /// first) to before the one from which no spend ever is again (`None`
    /// when there is none). Slots between the two may admit none. A script
    /// no slot admits a spend in reads `(None, Some(0))`.
    pub(crate) fn validity(&self) -> (Option<u64>, Option<u64>) {
        let turns = self.turns();
        let open: Vec<usize> = (0..turns.len())
            .filter(|&i| self.holds_in(turns[i]))
            .collect();
        let (Some(&first), Some(&last)) = (open.first(), open.last()) else {
            return (None, Some(0));
        };
        (
            (turns[first] > 0).then_some(turns[first]),
            turns.get(last + 1).copied(),
        )
    }

    /// The first slot from `slot` on in which a spend can be valid, every
    /// key signing; `None` when none is.
    pub(crate) fn spendable_from(&self, slot: u64) -> Option<u64> {
        std::iter::once(slot)
            .chain(self.turns().into_iter().filter(|turn| *turn > slot))
            .find(|slot| self.holds_in(*slot))
    }

    /// The validity of a spend built in slot `now`, valid until `ttl` (after
    /// `now`) at the latest: `(start, ttl)`, or `None` when no spend valid in
    /// `now` can satisfy the script. Every key the script names counts as
    /// able to sign, and every bound of a branch that can be satisfied in
    /// `now` is met: the start is the latest such `after`, the end the
    /// earliest such `before` when sooner than `ttl`. So any of those
    /// branches completes the spend, and no spend valid in `now` accepts a
    /// set of signatures this one refuses. A branch that cannot be satisfied
    /// in `now` is left out, and so are its bounds.
    pub(crate) fn spend_validity(&self, now: u64, ttl: u64) -> Option<(Option<u64>, u64)> {
        if ttl <= now || !self.holds_in(now) {
            return None;
        }
        let (mut start, mut end) = (None, ttl);
        self.meet_bounds(now, &mut start, &mut end);
        Some((start, end))
    }

    fn meet_bounds(&self, now: u64, start: &mut Option<u64>, end: &mut u64) {
        if !self.holds_in(now) {
            return;
        }
        match self {
            Self::After { slot } => *start = (*start).max(Some(*slot)),
            Self::Before { slot } => *end = (*end).min(*slot),
            Self::Sig { .. } => {}
            Self::All { scripts } | Self::Any { scripts } | Self::AtLeast { scripts, .. } => {
                for script in scripts {
                    script.meet_bounds(now, start, end);
                }
            }
        }
    }

    /// Whether a spend valid in `slot` can satisfy the script, every key
    /// signing: one valid from `slot` until the next meets every bound any
    /// spend valid in `slot` can.
    fn holds_in(&self, slot: u64) -> bool {
        self.fewest_within(Some(slot), slot.checked_add(1))
            .is_some()
    }

    /// The slots at which whether a spend can be valid may change: the
    /// chain's first and every slot a bound names, ascending.
    fn turns(&self) -> Vec<u64> {
        let mut slots = vec![0];
        self.collect_bounds(&mut slots);
        slots.sort_unstable();
        slots.dedup();
        slots
    }

    fn collect_bounds(&self, slots: &mut Vec<u64>) {
        match self {
            Self::After { slot } | Self::Before { slot } => slots.push(*slot),
            Self::Sig { .. } => {}
            Self::All { scripts } | Self::Any { scripts } | Self::AtLeast { scripts, .. } => {
                for script in scripts {
                    script.collect_bounds(slots);
                }
            }
        }
    }

    /// The fewest signatures that satisfy the script for a transaction valid
    /// from `start` until `ttl`; `None` when no keys can.
    pub(crate) fn fewest_signers(&self, start: Option<u64>, ttl: u64) -> Option<u64> {
        self.fewest_within(start, Some(ttl))
    }

    /// The fewest signatures that satisfy the script for a transaction valid
    /// from `start` (inclusive) until `ttl` (exclusive), an end open when
    /// unset; `None` when none do. As cardano-ledger's `evalTimelock` reads a
    /// bound, `after` needs a start at or after its slot and `before` an end
    /// at or before it. Counted branch by branch, as `min_signers` counts, so
    /// a key named in two branches counts in each.
    fn fewest_within(&self, start: Option<u64>, ttl: Option<u64>) -> Option<u64> {
        match self {
            Self::Sig { .. } => Some(1),
            Self::After { slot } => start.is_some_and(|start| start >= *slot).then_some(0),
            Self::Before { slot } => ttl.is_some_and(|ttl| ttl <= *slot).then_some(0),
            Self::All { scripts } => scripts
                .iter()
                .map(|script| script.fewest_within(start, ttl))
                .sum(),
            Self::Any { scripts } => scripts
                .iter()
                .filter_map(|script| script.fewest_within(start, ttl))
                .min(),
            Self::AtLeast { required, scripts } => {
                let mut needs: Vec<u64> = scripts
                    .iter()
                    .filter_map(|script| script.fewest_within(start, ttl))
                    .collect();
                needs.sort_unstable();
                (needs.len() as u64 >= *required)
                    .then(|| needs.iter().take(*required as usize).sum())
            }
        }
    }

    /// The fewest signatures that can satisfy the script, its time bounds
    /// aside: what it asks of its cosigners, as a threshold.
    pub(crate) fn min_signers(&self) -> u64 {
        match self {
            Self::Sig { .. } => 1,
            Self::After { .. } | Self::Before { .. } => 0,
            Self::All { scripts } => scripts.iter().map(Self::min_signers).sum(),
            Self::Any { scripts } => scripts.iter().map(Self::min_signers).min().unwrap_or(0),
            Self::AtLeast { required, scripts } => {
                let mut needs: Vec<u64> = scripts.iter().map(Self::min_signers).collect();
                needs.sort_unstable();
                needs.iter().take(*required as usize).sum()
            }
        }
    }

    /// Whether `signed` key hashes satisfy the script for a spend valid
    /// from `start` (inclusive) to `ttl` (exclusive).
    pub(crate) fn satisfied(&self, signed: &[[u8; 28]], start: Option<u64>, ttl: u64) -> bool {
        match self {
            Self::Sig { key_hash } => hex::decode(key_hash)
                .ok()
                .and_then(|hash| <[u8; 28]>::try_from(hash).ok())
                .is_some_and(|hash| signed.contains(&hash)),
            Self::All { scripts } => scripts.iter().all(|s| s.satisfied(signed, start, ttl)),
            Self::Any { scripts } => scripts.iter().any(|s| s.satisfied(signed, start, ttl)),
            Self::AtLeast { required, scripts } => {
                scripts
                    .iter()
                    .filter(|s| s.satisfied(signed, start, ttl))
                    .count() as u64
                    >= *required
            }
            Self::After { slot } => start.is_some_and(|start| start >= *slot),
            Self::Before { slot } => ttl <= *slot,
        }
    }
}

#[cfg(test)]
#[path = "tests/cardano_script.rs"]
mod tests;
