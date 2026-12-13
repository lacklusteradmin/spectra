//! Decode the node's SCALE contract before interpreting storage or signing.
//! The contract is the runtime's V15 metadata, the version RFC-0078's
//! metadata hash is computed over, so every call core encodes is laid out by
//! the metadata whose hash it signs. Unknown versions and extensions are
//! refused; which fee extension a network takes, and the inert ones of its
//! own, are its registry facts (`Chain::substrate`).

use super::*;
use crate::registry::SubstrateFeePayment;
mod assets;
pub use assets::AssetTransferCall;
mod multisig;
pub(crate) use multisig::decode_pending;
mod pools;
use frame_metadata::{RuntimeMetadata, RuntimeMetadataPrefixed, v15::*};
use parity_scale_codec::{Compact, Decode};
use scale_info::{PortableRegistry, TypeDef, TypeDefPrimitive, form::PortableForm};

/// The most types a transaction's format may reach. The metadata hash's
/// library walks them recursively, a level per type at worst, which a core
/// worker's stack holds for this many; the supported runtimes reach about
/// 500.
const MAX_TRANSACTION_TYPES: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolkadotExtension {
    Unit,
    SpecVersion,
    TransactionVersion,
    Genesis,
    Mortality,
    Nonce,
    AssetPayment,
    NativePayment,
    MetadataHash,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolkadotRuntime {
    pub spec_version: u32,
    pub transaction_version: u32,
    pub genesis_hash: String,
    /// RFC-0078's digest of the runtime's metadata, which `CheckMetadataHash`
    /// signs in mode 1: the runtime compares it with the hash compiled into
    /// it and refuses a signature over any other.
    pub metadata_hash: [u8; 32],
    pub transfer_pallet: u8,
    pub transfer_call: u8,
    pub existential_deposit: u128,
    pub extensions: Vec<PolkadotExtension>,
}

pub(super) struct Metadata(RuntimeMetadataV15);

fn unsupported() -> ApiError {
    ApiError::Decode("Unsupported Substrate runtime metadata contract".into())
}

impl Metadata {
    pub(super) fn decode(bytes: &[u8]) -> Result<Self, ApiError> {
        let mut input = bytes;
        let prefixed = RuntimeMetadataPrefixed::decode(&mut input).map_err(ApiError::decode)?;
        if prefixed.0 != frame_metadata::META_RESERVED || !input.is_empty() {
            return Err(unsupported());
        }
        match prefixed.1 {
            RuntimeMetadata::V15(metadata) => Ok(Self(metadata)),
            _ => Err(unsupported()),
        }
    }

    /// What `Metadata_metadata_at_version(15)` answers: an
    /// `Option<OpaqueMetadata>`, `None` where the runtime has no V15.
    pub(super) fn decode_versioned(bytes: &[u8]) -> Result<Self, ApiError> {
        let mut input = bytes;
        let opaque = Option::<Vec<u8>>::decode(&mut input).map_err(ApiError::decode)?;
        if !input.is_empty() {
            return Err(unsupported());
        }
        Self::decode(&opaque.ok_or_else(unsupported)?)
    }

    /// RFC-0078's metadata hash: the digest of the types a transaction can
    /// reach and its format, the runtime's `spec_name` and `spec_version`,
    /// and the network's SS58 prefix, token symbol and decimals, which are
    /// registry facts.
    pub(super) fn metadata_hash(
        &self,
        chain: Chain,
        spec_name: &str,
        spec_version: u32,
    ) -> Result<[u8; 32], ApiError> {
        let network = chain.substrate().ok_or_else(unsupported)?;
        self.check_transaction_types()?;
        let digest = merkleized_metadata::generate_metadata_digest(
            &RuntimeMetadata::V15(self.0.clone()),
            merkleized_metadata::ExtraInfo {
                spec_version,
                spec_name: spec_name.into(),
                base58_prefix: network.ss58_prefix,
                decimals: network.hashed_decimals,
                token_symbol: network.hashed_symbol.into(),
            },
        )
        .map_err(|_| unsupported())?;
        Ok(digest.hash())
    }

    /// Every type a transaction reaches resolves, and there are at most
    /// `MAX_TRANSACTION_TYPES` of them, which bounds how deep any walk of
    /// them recurses.
    fn check_transaction_types(&self) -> Result<(), ApiError> {
        let extrinsic = &self.0.extrinsic;
        let mut pending: Vec<u32> = [
            extrinsic.call_ty.id,
            extrinsic.address_ty.id,
            extrinsic.signature_ty.id,
        ]
        .into_iter()
        .chain(
            extrinsic
                .signed_extensions
                .iter()
                .flat_map(|e| [e.ty.id, e.additional_signed.id]),
        )
        .collect();
        let mut reached = std::collections::HashSet::new();
        while let Some(id) = pending.pop() {
            if !reached.insert(id) {
                continue;
            }
            if reached.len() > MAX_TRANSACTION_TYPES {
                return Err(unsupported());
            }
            match &self.ty(id)?.type_def {
                TypeDef::Composite(c) => pending.extend(c.fields.iter().map(|f| f.ty.id)),
                TypeDef::Variant(v) => pending.extend(
                    v.variants
                        .iter()
                        .flat_map(|v| v.fields.iter().map(|f| f.ty.id)),
                ),
                TypeDef::Sequence(s) => pending.push(s.type_param.id),
                TypeDef::Array(a) => pending.push(a.type_param.id),
                TypeDef::Tuple(t) => pending.extend(t.fields.iter().map(|f| f.id)),
                TypeDef::Compact(c) => pending.push(c.type_param.id),
                TypeDef::BitSequence(b) => {
                    pending.extend([b.bit_store_type.id, b.bit_order_type.id])
                }
                TypeDef::Primitive(_) => {}
            }
        }
        Ok(())
    }

    /// The runtime's call enum, which every extrinsic carries.
    fn runtime_call(&self) -> u32 {
        self.0.extrinsic.call_ty.id
    }

    /// The address type an extrinsic is signed with.
    fn address(&self) -> u32 {
        self.0.extrinsic.address_ty.id
    }

    fn types(&self) -> &PortableRegistry {
        &self.0.types
    }

    fn ty(&self, id: u32) -> Result<&scale_info::Type<PortableForm>, ApiError> {
        self.types().resolve(id).ok_or_else(unsupported)
    }

    fn peel(&self, mut id: u32) -> Result<u32, ApiError> {
        for _ in 0..32 {
            match &self.ty(id)?.type_def {
                TypeDef::Composite(c) if c.fields.len() == 1 => id = c.fields[0].ty.id,
                _ => return Ok(id),
            }
        }
        Err(unsupported())
    }

    fn primitive(&self, id: u32, expected: TypeDefPrimitive) -> bool {
        self.peel(id)
            .and_then(|id| self.ty(id))
            .is_ok_and(|t| matches!(&t.type_def, TypeDef::Primitive(p) if *p == expected))
    }

    fn compact(&self, id: u32, expected: TypeDefPrimitive) -> bool {
        self.peel(id).and_then(|id| self.ty(id)).is_ok_and(|t| {
            matches!(&t.type_def, TypeDef::Compact(c) if self.primitive(c.type_param.id, expected))
        })
    }

    fn unit(&self, id: u32) -> bool {
        self.peel(id)
            .and_then(|id| self.ty(id))
            .is_ok_and(|t| match &t.type_def {
                TypeDef::Composite(c) => c.fields.is_empty(),
                TypeDef::Tuple(t) => t.fields.is_empty(),
                _ => false,
            })
    }

    fn bytes(&self, id: u32, len: u32) -> bool {
        self.peel(id).and_then(|id| self.ty(id)).is_ok_and(|t| {
            matches!(&t.type_def, TypeDef::Array(a) if a.len == len && self.primitive(a.type_param.id, TypeDefPrimitive::U8))
        })
    }

    fn variants(&self, id: u32) -> Result<&[scale_info::Variant<PortableForm>], ApiError> {
        match &self.ty(self.peel(id)?)?.type_def {
            TypeDef::Variant(v) => Ok(&v.variants),
            _ => Err(unsupported()),
        }
    }

    fn option(&self, id: u32, hash: bool) -> bool {
        self.variants(id).is_ok_and(|v| {
            v.len() == 2
                && v.iter()
                    .any(|v| v.name == "None" && v.index == 0 && v.fields.is_empty())
                && v.iter().any(|v| {
                    v.name == "Some"
                        && v.index == 1
                        && v.fields.len() == 1
                        && (!hash || self.bytes(v.fields[0].ty.id, 32))
                })
        })
    }

    fn pallet(&self, name: &str) -> Result<&PalletMetadata<PortableForm>, ApiError> {
        self.0
            .pallets
            .iter()
            .find(|p| p.name == name)
            .ok_or_else(unsupported)
    }

    fn storage(&self, name: &str) -> Result<&StorageEntryMetadata<PortableForm>, ApiError> {
        let storage = self
            .pallet("System")?
            .storage
            .as_ref()
            .ok_or_else(unsupported)?;
        if storage.prefix != "System" {
            return Err(unsupported());
        }
        storage
            .entries
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(unsupported)
    }

    fn validate_account(&self, balance_type: TypeDefPrimitive) -> Result<(), ApiError> {
        let StorageEntryType::Map {
            hashers,
            key,
            value,
        } = &self.storage("Account")?.ty
        else {
            return Err(unsupported());
        };
        if hashers.as_slice() != [StorageHasher::Blake2_128Concat] || !self.bytes(key.id, 32) {
            return Err(unsupported());
        }
        let TypeDef::Composite(info) = &self.ty(value.id)?.type_def else {
            return Err(unsupported());
        };
        let names = ["nonce", "consumers", "providers", "sufficients", "data"];
        if info.fields.len() != names.len()
            || !info
                .fields
                .iter()
                .zip(names)
                .all(|(f, n)| f.name.as_deref() == Some(n))
            || !info.fields[..4]
                .iter()
                .all(|f| self.primitive(f.ty.id, TypeDefPrimitive::U32))
        {
            return Err(unsupported());
        }
        let TypeDef::Composite(data) = &self.ty(info.fields[4].ty.id)?.type_def else {
            return Err(unsupported());
        };
        let names = ["free", "reserved", "frozen", "flags"];
        if data.fields.len() != 4
            || !data.fields.iter().zip(names).all(|(f, n)| {
                f.name.as_deref() == Some(n)
                    && self.primitive(
                        f.ty.id,
                        if n == "flags" {
                            TypeDefPrimitive::U128
                        } else {
                            balance_type.clone()
                        },
                    )
            })
        {
            return Err(unsupported());
        }
        Ok(())
    }

    pub(super) fn contract(
        &self,
        chain: Chain,
    ) -> Result<(u8, u8, u128, Vec<PolkadotExtension>), ApiError> {
        let network = chain.substrate().ok_or_else(unsupported)?;
        let balance_type = match network.balance_bytes {
            8 => TypeDefPrimitive::U64,
            16 => TypeDefPrimitive::U128,
            _ => return Err(unsupported()),
        };
        self.validate_account(balance_type.clone())?;
        let extrinsic = &self.0.extrinsic;
        if extrinsic.version != 4 {
            return Err(unsupported());
        }
        let address = self.address();
        let signature = extrinsic.signature_ty.id;
        if !self.variants(address)?.iter().any(|v| {
            v.name == "Id"
                && v.index == 0
                && v.fields.len() == 1
                && self.bytes(v.fields[0].ty.id, 32)
        }) || !self.variants(signature)?.iter().any(|v| {
            v.name == "Sr25519"
                && v.index == 1
                && v.fields.len() == 1
                && self.bytes(v.fields[0].ty.id, 64)
        }) {
            return Err(unsupported());
        }
        let balances = self.pallet("Balances")?;
        let call_ty = balances.calls.as_ref().ok_or_else(unsupported)?.ty.id;
        if !self.variants(self.runtime_call())?.iter().any(|v| {
            v.name == "Balances"
                && v.index == balances.index
                && v.fields.len() == 1
                && v.fields[0].ty.id == call_ty
        }) {
            return Err(unsupported());
        }
        let call = self
            .variants(call_ty)?
            .iter()
            .find(|v| v.name == "transfer_keep_alive")
            .ok_or_else(unsupported)?;
        if call.fields.len() != 2
            || call.fields[0].name.as_deref() != Some("dest")
            || call.fields[0].ty.id != address
            || call.fields[1].name.as_deref() != Some("value")
            || !self.compact(call.fields[1].ty.id, balance_type.clone())
        {
            return Err(unsupported());
        }
        let deposit = balances
            .constants
            .iter()
            .find(|c| c.name == "ExistentialDeposit")
            .ok_or_else(unsupported)?;
        if !self.primitive(deposit.ty.id, balance_type.clone()) {
            return Err(unsupported());
        }
        let balance_bytes = network.balance_bytes;
        if deposit.value.len() != balance_bytes {
            return Err(unsupported());
        }
        let mut ed_bytes = [0u8; 16];
        ed_bytes[..balance_bytes].copy_from_slice(&deposit.value);
        let ed = u128::from_le_bytes(ed_bytes);
        let mut extensions = Vec::new();
        let mut identifiers = std::collections::HashSet::new();
        for extension in &extrinsic.signed_extensions {
            if !identifiers.insert(extension.identifier.as_str()) {
                return Err(unsupported());
            }
            let ty = extension.ty.id;
            let additional = extension.additional_signed.id;
            let unit_additional = self.unit(additional);
            let kind = match extension.identifier.as_str() {
                "AuthorizeCall"
                | "CheckNonZeroSender"
                | "CheckWeight"
                | "PrevalidateAttests"
                | "EthSetOrigin"
                | "StorageWeightReclaim"
                    if self.unit(ty) && unit_additional =>
                {
                    PolkadotExtension::Unit
                }
                own if network.inert_extensions.contains(&own)
                    && self.unit(ty)
                    && unit_additional =>
                {
                    PolkadotExtension::Unit
                }
                "CheckSpecVersion"
                    if self.unit(ty) && self.primitive(additional, TypeDefPrimitive::U32) =>
                {
                    PolkadotExtension::SpecVersion
                }
                "CheckTxVersion"
                    if self.unit(ty) && self.primitive(additional, TypeDefPrimitive::U32) =>
                {
                    PolkadotExtension::TransactionVersion
                }
                "CheckGenesis" if self.unit(ty) && self.bytes(additional, 32) => {
                    PolkadotExtension::Genesis
                }
                "CheckMortality"
                    if self.bytes(additional, 32)
                        && self.variants(ty)?.iter().any(|v| {
                            v.name == "Immortal" && v.index == 0 && v.fields.is_empty()
                        }) =>
                {
                    PolkadotExtension::Mortality
                }
                "CheckNonce" if self.compact(ty, TypeDefPrimitive::U32) && unit_additional => {
                    PolkadotExtension::Nonce
                }
                "ChargeAssetTxPayment"
                    if network.fee_payment == SubstrateFeePayment::Asset && unit_additional =>
                {
                    let TypeDef::Composite(fields) = &self.ty(ty)?.type_def else {
                        return Err(unsupported());
                    };
                    if fields.fields.len() != 2
                        || fields.fields[0].name.as_deref() != Some("tip")
                        || !self.compact(fields.fields[0].ty.id, TypeDefPrimitive::U128)
                        || fields.fields[1].name.as_deref() != Some("asset_id")
                        || !self.option(fields.fields[1].ty.id, false)
                    {
                        return Err(unsupported());
                    }
                    PolkadotExtension::AssetPayment
                }
                "ChargeTransactionPayment"
                    if network.fee_payment == SubstrateFeePayment::Native
                        && self.compact(ty, balance_type.clone())
                        && unit_additional =>
                {
                    PolkadotExtension::NativePayment
                }
                // `Mode { Disabled, Enabled }`, and the hash in the payload.
                "CheckMetadataHash"
                    if self.option(additional, true)
                        && self.variants(ty).is_ok_and(|modes| {
                            modes.len() == 2
                                && [("Disabled", 0), ("Enabled", 1)]
                                    .iter()
                                    .all(|(name, index)| {
                                        modes.iter().any(|mode| {
                                            mode.name == *name
                                                && mode.index == *index
                                                && mode.fields.is_empty()
                                        })
                                    })
                        }) =>
                {
                    PolkadotExtension::MetadataHash
                }
                _ => {
                    return Err(ApiError::Decode(format!(
                        "Unsupported Substrate signed extension: {}",
                        extension.identifier
                    )));
                }
            };
            extensions.push(kind);
        }
        for required in [
            "CheckSpecVersion",
            "CheckTxVersion",
            "CheckGenesis",
            "CheckMortality",
            "CheckNonce",
            match network.fee_payment {
                SubstrateFeePayment::Native => "ChargeTransactionPayment",
                SubstrateFeePayment::Asset => "ChargeAssetTxPayment",
            },
            "CheckMetadataHash",
        ] {
            if !identifiers.contains(required) {
                return Err(unsupported());
            }
        }
        Ok((balances.index, call.index, ed, extensions))
    }

    /// Resolve only the target extrinsic's dispatch outcome; skip every other
    /// event using the block runtime's own type registry, never byte offsets.
    pub(super) fn dispatch_outcome(
        &self,
        bytes: &[u8],
        extrinsic_index: u32,
    ) -> Result<bool, ApiError> {
        let StorageEntryType::Plain(events) = self.storage("Events")?.ty else {
            return Err(unsupported());
        };
        let TypeDef::Sequence(sequence) = &self.ty(events.id)?.type_def else {
            return Err(unsupported());
        };
        let TypeDef::Composite(record) = &self.ty(sequence.type_param.id)?.type_def else {
            return Err(unsupported());
        };
        if record.fields.len() != 3
            || record
                .fields
                .iter()
                .zip(["phase", "event", "topics"])
                .any(|(f, n)| f.name.as_deref() != Some(n))
        {
            return Err(unsupported());
        }
        let phase_ty = record.fields[0].ty.id;
        let event_ty = record.fields[1].ty.id;
        let system = self.pallet("System")?;
        let runtime_system = self
            .variants(event_ty)?
            .iter()
            .find(|v| v.name == "System" && v.index == system.index)
            .ok_or_else(unsupported)?;
        if runtime_system.fields.len() != 1 {
            return Err(unsupported());
        }
        let system_events = runtime_system.fields[0].ty.id;
        if Some(system_events) != system.event.as_ref().map(|e| e.ty.id) {
            return Err(unsupported());
        }
        let mut input = bytes;
        let count = Compact::<u32>::decode(&mut input)
            .map_err(ApiError::decode)?
            .0;
        if count > 100_000 {
            return Err(unsupported());
        }
        let mut outcome = None;
        for _ in 0..count {
            let phase_index = take_byte(&mut input)?;
            let phase = self
                .variants(phase_ty)?
                .iter()
                .find(|v| v.index == phase_index)
                .ok_or_else(unsupported)?;
            let applies = if phase.name == "ApplyExtrinsic"
                && phase.fields.len() == 1
                && self.primitive(phase.fields[0].ty.id, TypeDefPrimitive::U32)
            {
                u32::decode(&mut input).map_err(ApiError::decode)? == extrinsic_index
            } else if (phase.name == "Finalization" || phase.name == "Initialization")
                && phase.fields.is_empty()
            {
                false
            } else {
                return Err(unsupported());
            };
            let pallet_index = take_byte(&mut input)?;
            let pallet_event = self
                .variants(event_ty)?
                .iter()
                .find(|v| v.index == pallet_index)
                .ok_or_else(unsupported)?;
            if pallet_index == system.index {
                let event_index = take_byte(&mut input)?;
                let event = self
                    .variants(system_events)?
                    .iter()
                    .find(|v| v.index == event_index)
                    .ok_or_else(unsupported)?;
                if applies && (event.name == "ExtrinsicSuccess" || event.name == "ExtrinsicFailed")
                {
                    if outcome.is_some() {
                        return Err(unsupported());
                    }
                    outcome = Some(event.name == "ExtrinsicSuccess");
                }
                for field in &event.fields {
                    self.skip(field.ty.id, &mut input, 0)?;
                }
            } else {
                for field in &pallet_event.fields {
                    self.skip(field.ty.id, &mut input, 0)?;
                }
            }
            self.skip(record.fields[2].ty.id, &mut input, 0)?;
        }
        if !input.is_empty() {
            return Err(unsupported());
        }
        outcome
            .ok_or_else(|| ApiError::Decode("Finalized extrinsic has no dispatch outcome".into()))
    }

    fn skip(&self, id: u32, input: &mut &[u8], depth: usize) -> Result<(), ApiError> {
        if depth > 64 {
            return Err(unsupported());
        }
        match &self.ty(id)?.type_def {
            TypeDef::Composite(c) => {
                for f in &c.fields {
                    self.skip(f.ty.id, input, depth + 1)?;
                }
            }
            TypeDef::Tuple(t) => {
                for f in &t.fields {
                    self.skip(f.id, input, depth + 1)?;
                }
            }
            TypeDef::Variant(v) => {
                let index = take_byte(input)?;
                let variant = v
                    .variants
                    .iter()
                    .find(|v| v.index == index)
                    .ok_or_else(unsupported)?;
                for f in &variant.fields {
                    self.skip(f.ty.id, input, depth + 1)?;
                }
            }
            TypeDef::Sequence(s) => {
                let count = Compact::<u32>::decode(input).map_err(ApiError::decode)?.0;
                if count > 100_000 {
                    return Err(unsupported());
                }
                for _ in 0..count {
                    self.skip(s.type_param.id, input, depth + 1)?;
                }
            }
            TypeDef::Array(a) => {
                if a.len > 100_000 {
                    return Err(unsupported());
                }
                for _ in 0..a.len {
                    self.skip(a.type_param.id, input, depth + 1)?;
                }
            }
            TypeDef::Compact(_) => {
                Compact::<u128>::decode(input).map_err(ApiError::decode)?;
            }
            TypeDef::Primitive(p) => {
                let size = match p {
                    TypeDefPrimitive::Bool => {
                        if take_byte(input)? > 1 {
                            return Err(unsupported());
                        }
                        return Ok(());
                    }
                    TypeDefPrimitive::U8 | TypeDefPrimitive::I8 => 1,
                    TypeDefPrimitive::U16 | TypeDefPrimitive::I16 => 2,
                    TypeDefPrimitive::U32 | TypeDefPrimitive::I32 | TypeDefPrimitive::Char => 4,
                    TypeDefPrimitive::U64 | TypeDefPrimitive::I64 => 8,
                    TypeDefPrimitive::U128 | TypeDefPrimitive::I128 => 16,
                    TypeDefPrimitive::U256 | TypeDefPrimitive::I256 => 32,
                    TypeDefPrimitive::Str => {
                        Compact::<u32>::decode(input).map_err(ApiError::decode)?.0 as usize
                    }
                };
                take(input, size)?;
            }
            TypeDef::BitSequence(b) => {
                let bits = Compact::<u32>::decode(input).map_err(ApiError::decode)?.0 as usize;
                let width = match self.ty(b.bit_store_type.id)?.type_def {
                    TypeDef::Primitive(TypeDefPrimitive::U8) => 1,
                    TypeDef::Primitive(TypeDefPrimitive::U16) => 2,
                    TypeDef::Primitive(TypeDefPrimitive::U32) => 4,
                    TypeDef::Primitive(TypeDefPrimitive::U64) => 8,
                    _ => return Err(unsupported()),
                };
                take(input, bits.div_ceil(width * 8) * width)?;
            }
        }
        Ok(())
    }
}

fn take(input: &mut &[u8], size: usize) -> Result<(), ApiError> {
    if input.len() < size {
        return Err(ApiError::Decode("Truncated SCALE event".into()));
    }
    *input = &input[size..];
    Ok(())
}

fn take_byte(input: &mut &[u8]) -> Result<u8, ApiError> {
    let byte = *input.first().ok_or_else(unsupported)?;
    take(input, 1)?;
    Ok(byte)
}

#[cfg(test)]
mod tests {
    use super::*;
    use parity_scale_codec::Encode;

    fn decoded() -> Metadata {
        Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(
            Chain::Polkadot,
        ))
        .unwrap()
    }

    #[test]
    fn unsupported_extensions_and_account_layouts_are_refused() {
        let mut metadata = decoded();
        metadata.0.extrinsic.signed_extensions[0].identifier = "UnknownAuthorization".into();
        assert!(
            metadata
                .contract(Chain::Polkadot)
                .unwrap_err()
                .to_string()
                .contains("UnknownAuthorization")
        );
        let mut metadata = decoded();
        metadata.0.extrinsic.version = 5;
        assert!(metadata.contract(Chain::Polkadot).is_err());
        let mut metadata = decoded();
        let system = metadata
            .0
            .pallets
            .iter_mut()
            .find(|p| p.name == "System")
            .unwrap();
        let account = system
            .storage
            .as_mut()
            .unwrap()
            .entries
            .iter_mut()
            .find(|s| s.name == "Account")
            .unwrap();
        let StorageEntryType::Map { hashers, .. } = &mut account.ty else {
            panic!();
        };
        hashers[0] = StorageHasher::Identity;
        assert!(metadata.contract(Chain::Polkadot).is_err());
        let mut bytes = crate::api::substrate_json_rpc::tests::fixture(Chain::Polkadot).to_vec();
        bytes.push(0);
        assert!(Metadata::decode(&bytes).is_err());
    }

    /// The hashes @polkadot-api/merkleize-metadata computes over the same
    /// metadata (`substrate-metadata-hashes.json`), with each network's
    /// symbol and decimals as its runtime builds them in.
    fn hashes() -> Value {
        serde_json::from_str(include_str!(
            "../../../../tests/fixtures/substrate-metadata-hashes.json"
        ))
        .unwrap()
    }

    /// Each network's metadata hash is the one an independent implementation
    /// of RFC-0078 computes, from the registry's SS58 prefix, symbol and
    /// decimals and the runtime's name and version.
    #[test]
    fn metadata_hashes_match_polkadot_api() {
        let hashes = hashes();
        let mut networks = 0;
        for chain in Chain::all().filter(|chain| chain.is_substrate()) {
            let vector = &hashes[chain.str_id()];
            let network = chain.substrate().unwrap();
            assert_eq!(
                (
                    vector["base58Prefix"].as_u64().unwrap(),
                    vector["tokenSymbol"].as_str().unwrap(),
                    vector["decimals"].as_u64().unwrap()
                ),
                (
                    u64::from(network.ss58_prefix),
                    network.hashed_symbol,
                    u64::from(network.hashed_decimals)
                ),
                "{chain}"
            );
            let (name, version) = (
                vector["specName"].as_str().unwrap(),
                u32::try_from(vector["specVersion"].as_u64().unwrap()).unwrap(),
            );
            let fixture = crate::api::substrate_json_rpc::tests::runtime_version_fixture(chain);
            assert_eq!((fixture.0, fixture.1), (name, version), "{chain}");
            let metadata =
                Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(chain)).unwrap();
            assert_eq!(
                format!(
                    "0x{}",
                    hex::encode(metadata.metadata_hash(chain, name, version).unwrap())
                ),
                vector["metadataHash"],
                "{chain}"
            );
            // The runtime's name and version are in the hash.
            assert_ne!(
                metadata.metadata_hash(chain, name, version + 1).unwrap(),
                metadata.metadata_hash(chain, name, version).unwrap()
            );
            networks += 1;
        }
        assert_eq!(networks, 5);
    }

    /// Only V15, the metadata the hash is over, is read; a runtime that
    /// serves none is refused.
    #[test]
    fn only_v15_metadata_is_read() {
        let fixture = crate::api::substrate_json_rpc::tests::fixture(Chain::Polkadot);
        let versioned = Some(fixture.to_vec()).encode();
        assert!(Metadata::decode_versioned(&versioned).is_ok());
        assert!(Metadata::decode_versioned(&None::<Vec<u8>>.encode()).is_err());
        let mut longer = versioned.clone();
        longer.push(0);
        assert!(Metadata::decode_versioned(&longer).is_err());
        let v14 = RuntimeMetadataPrefixed(
            frame_metadata::META_RESERVED,
            RuntimeMetadata::V14(frame_metadata::v14::RuntimeMetadataV14 {
                types: decoded().0.types,
                pallets: Vec::new(),
                extrinsic: frame_metadata::v14::ExtrinsicMetadata {
                    ty: 0.into(),
                    version: 4,
                    signed_extensions: Vec::new(),
                },
                ty: 0.into(),
            }),
        );
        assert!(Metadata::decode(&v14.encode()).is_err());
    }

    /// A runtime whose `CheckMetadataHash` cannot be enabled is refused: a
    /// signature in mode 1 is all core makes.
    #[test]
    fn a_metadata_hash_extension_without_its_enabled_mode_is_refused() {
        let mut metadata = decoded();
        decoded().contract(Chain::Polkadot).unwrap();
        let mode = metadata
            .0
            .extrinsic
            .signed_extensions
            .iter()
            .find(|e| e.identifier == "CheckMetadataHash")
            .unwrap()
            .ty
            .id;
        let mode = metadata.peel(mode).unwrap();
        let TypeDef::Variant(modes) = &mut metadata.0.types.types[mode as usize].ty.type_def else {
            panic!("Mode is an enum");
        };
        modes.variants.retain(|mode| mode.name != "Enabled");
        assert!(
            metadata
                .contract(Chain::Polkadot)
                .unwrap_err()
                .to_string()
                .contains("CheckMetadataHash")
        );
    }

    /// Metadata whose transactions reach more types than any runtime does is
    /// refused before the hash's recursive walk can exhaust the stack.
    #[test]
    fn a_transaction_type_graph_past_the_bound_is_refused() {
        let mut metadata = decoded();
        let first = u32::try_from(metadata.0.types.types.len()).unwrap();
        let count = u32::try_from(MAX_TRANSACTION_TYPES).unwrap();
        for id in first..first + count {
            let next = if id + 1 < first + count { id + 1 } else { id };
            metadata.0.types.types.push(scale_info::PortableType {
                id,
                ty: scale_info::Type {
                    path: Default::default(),
                    type_params: Vec::new(),
                    type_def: TypeDef::Composite(scale_info::TypeDefComposite {
                        fields: vec![scale_info::Field {
                            name: None,
                            ty: next.into(),
                            type_name: None,
                            docs: Vec::new(),
                        }],
                    }),
                    docs: Vec::new(),
                },
            });
        }
        let (name, version, _) =
            crate::api::substrate_json_rpc::tests::runtime_version_fixture(Chain::Polkadot);
        metadata
            .metadata_hash(Chain::Polkadot, name, version)
            .unwrap();
        metadata.0.extrinsic.signed_extensions[0].additional_signed = first.into();
        assert!(
            metadata
                .metadata_hash(Chain::Polkadot, name, version)
                .is_err()
        );
    }

    fn event(index: u32, succeeded: bool) -> Vec<u8> {
        event_at(0, index, succeeded)
    }

    /// `System.ExtrinsicSuccess` or `ExtrinsicFailed` for extrinsic `index`,
    /// with `System` at pallet index `system`.
    fn event_at(system: u8, index: u32, succeeded: bool) -> Vec<u8> {
        let mut bytes = vec![0]; // ApplyExtrinsic
        bytes.extend(index.encode());
        bytes.push(system);
        bytes.push(u8::from(!succeeded));
        if !succeeded {
            bytes.push(2);
        } // DispatchError::BadOrigin
        bytes.extend([0, 0, 0, 0]); // weight two compact u64, Normal, Pays::Yes
        bytes.push(0); // empty topics
        bytes
    }

    #[test]
    fn finalized_dispatch_events_distinguish_success_failure_and_wrong_extrinsic() {
        let metadata = decoded();
        let mut bytes = Compact(2u32).encode();
        bytes.extend(event(0, true));
        bytes.extend(event(1, false));
        assert!(metadata.dispatch_outcome(&bytes, 0).unwrap());
        assert!(!metadata.dispatch_outcome(&bytes, 1).unwrap());
        assert!(metadata.dispatch_outcome(&bytes, 2).is_err());
        bytes.pop();
        assert!(metadata.dispatch_outcome(&bytes, 1).is_err());
        for chain in Chain::all().filter(|chain| chain.is_substrate()) {
            let metadata =
                Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(chain)).unwrap();
            let system = metadata.pallet("System").unwrap().index;
            let mut success = Compact(1u32).encode();
            success.extend(event_at(system, 3, true));
            assert!(metadata.dispatch_outcome(&success, 3).unwrap(), "{chain}");
        }
    }

    /// A finalized block's own `System.Events`, read from Kusama Asset Hub
    /// and Astar (`substrate-blocks.json`), resolves every extrinsic as
    /// @polkadot/types decodes its events (`substrate-transfers.json`),
    /// skipping every other event by the runtime's types.
    #[test]
    fn live_events_resolve_as_polkadot_js_reads_them() {
        let blocks: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/substrate-blocks.json"
        ))
        .unwrap();
        let vectors: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/substrate-transfers.json"
        ))
        .unwrap();
        for chain in [Chain::Kusama, Chain::Astar] {
            let block = &blocks[chain.str_id()];
            let metadata =
                Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(chain)).unwrap();
            let events = decode_hex(block["events"].as_str().unwrap()).unwrap();
            let outcomes = vectors[chain.str_id()]["block"]["outcomes"]
                .as_object()
                .unwrap();
            let count = block["extrinsicCount"].as_u64().unwrap();
            assert_eq!(outcomes.len() as u64, count, "{chain}");
            for (index, succeeded) in outcomes {
                assert_eq!(
                    metadata
                        .dispatch_outcome(&events, index.parse().unwrap())
                        .unwrap(),
                    succeeded.as_bool().unwrap(),
                    "{chain} extrinsic {index}"
                );
            }
            let past = u32::try_from(count).unwrap();
            assert!(metadata.dispatch_outcome(&events, past).is_err(), "{chain}");
        }
    }

    #[test]
    fn bittensor_contract_is_derived_from_finney_metadata() {
        let metadata = Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(
            Chain::Bittensor,
        ))
        .unwrap();
        let (pallet, call, _, extensions) = metadata.contract(Chain::Bittensor).unwrap();
        assert_eq!((pallet, call), (5, 3));
        assert!(extensions.contains(&PolkadotExtension::NativePayment));
        assert!(extensions.contains(&PolkadotExtension::MetadataHash));
        assert!(metadata.contract(Chain::Polkadot).is_err());
    }

    /// Each network's transfer call, existential deposit and extensions are
    /// read from its runtime as @polkadot/types reads them
    /// (`substrate-transfers.json`), and a runtime paying fees through the
    /// other extension is refused: Kusama Asset Hub's `ChargeAssetTxPayment`
    /// is not Astar's `ChargeTransactionPayment`.
    #[test]
    fn each_networks_contract_matches_polkadot_js() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/substrate-transfers.json"
        ))
        .unwrap();
        for chain in Chain::all().filter(|c| c.is_substrate() && !c.is_testnet()) {
            let vectors = &fixture[chain.str_id()];
            let metadata =
                Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(chain)).unwrap();
            let (pallet, call, deposit, extensions) = metadata.contract(chain).unwrap();
            assert_eq!(
                (u64::from(pallet), u64::from(call)),
                (
                    vectors["transfer"]["pallet"].as_u64().unwrap(),
                    vectors["transfer"]["call"].as_u64().unwrap()
                ),
                "{chain}"
            );
            assert_eq!(
                deposit.to_string(),
                vectors["existentialDeposit"].as_str().unwrap(),
                "{chain}"
            );
            assert_eq!(
                extensions.len(),
                vectors["extensions"].as_array().unwrap().len(),
                "{chain}"
            );
        }
        let kusama = Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(
            Chain::Kusama,
        ))
        .unwrap();
        let astar =
            Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(Chain::Astar)).unwrap();
        assert!(kusama.contract(Chain::Astar).is_err());
        assert!(astar.contract(Chain::Kusama).is_err());
        let (_, _, _, extensions) = astar.contract(Chain::Astar).unwrap();
        assert!(extensions.contains(&PolkadotExtension::NativePayment));
        assert!(!extensions.contains(&PolkadotExtension::AssetPayment));
        let (_, _, _, extensions) = kusama.contract(Chain::Kusama).unwrap();
        assert!(extensions.contains(&PolkadotExtension::AssetPayment));
    }
}
