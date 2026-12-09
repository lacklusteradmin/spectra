//! Runes, ord's fungible tokens on Bitcoin: the id a rune is known by, and
//! the runestone a transfer of one carries. A runestone is an output
//! `OP_RETURN OP_13 <payload>`, its payload LEB128 integers: tagged fields,
//! then edicts that move amounts of runes to outputs. Every rune its inputs
//! hold that no edict moves goes to the output its pointer names, or to the
//! first output that is not an `OP_RETURN` when it names none. A runestone
//! the protocol cannot read (a cenotaph) burns every rune its inputs hold,
//! so core writes only the one form a transfer needs.

/// A rune's id: the block it was etched in and its transaction's index
/// there, written `<block>:<tx>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct RuneId {
    pub block: u64,
    pub tx: u32,
}

impl RuneId {
    /// `text` as a rune's id: two canonical decimals, the block past the
    /// genesis block's zero.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let (block, tx) = text.trim().split_once(':')?;
        let canonical = |t: &str| {
            !t.is_empty()
                && t.bytes().all(|b| b.is_ascii_digit())
                && (t == "0" || !t.starts_with('0'))
        };
        if !canonical(block) || !canonical(tx) {
            return None;
        }
        let id = Self {
            block: block.parse().ok()?,
            tx: tx.parse().ok()?,
        };
        (id.block > 0).then_some(id)
    }
}

impl std::fmt::Display for RuneId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.block, self.tx)
    }
}

/// The tag after which a runestone's integers are edicts.
const BODY: u128 = 0;
/// The tag of the output that receives every rune no edict moves.
const POINTER: u128 = 22;

/// The runestone of a transfer: `amount` of `rune`, in its smallest unit,
/// to output `output`, and every other rune the inputs hold to output
/// `pointer`. Its payload is at most 46 bytes, one direct push.
pub(crate) fn transfer_runestone(rune: RuneId, amount: u128, output: u32, pointer: u32) -> Vec<u8> {
    let mut payload = Vec::new();
    for n in [
        POINTER,
        u128::from(pointer),
        BODY,
        u128::from(rune.block),
        u128::from(rune.tx),
        amount,
        u128::from(output),
    ] {
        super::leb128::write(n, &mut payload);
    }
    let mut script = vec![0x6a, 0x5d, payload.len() as u8];
    script.extend(payload);
    script
}

#[cfg(test)]
#[path = "tests/runes.rs"]
mod tests;
