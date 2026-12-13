//! `pallet-multisig` as the pinned runtime declares it: the calls an
//! approval makes, the deposit it reserves, the `Multisigs` record of an
//! operation in flight, and the `MultisigExecuted` event that tells what its
//! call came to, each checked against the runtime's own types before a byte
//! is encoded or read.
use super::*;
use crate::api::substrate_json_rpc::multisig::{ApprovalOutcome, MultisigPallet, PendingMultisig};

impl Metadata {
    fn balance_type(chain: Chain) -> Result<TypeDefPrimitive, ApiError> {
        match chain.substrate_balance_bytes() {
            Some(8) => Ok(TypeDefPrimitive::U64),
            Some(16) => Ok(TypeDefPrimitive::U128),
            _ => Err(unsupported()),
        }
    }

    fn sequence_of_accounts(&self, id: u32) -> bool {
        self.peel(id).and_then(|id| self.ty(id)).is_ok_and(
            |t| matches!(&t.type_def, TypeDef::Sequence(s) if self.bytes(s.type_param.id, 32)),
        )
    }

    fn named_fields(&self, id: u32, names: &[&str]) -> Option<Vec<u32>> {
        let TypeDef::Composite(composite) = &self.ty(id).ok()?.type_def else {
            return None;
        };
        (composite.fields.len() == names.len()
            && composite
                .fields
                .iter()
                .zip(names)
                .all(|(field, name)| field.name.as_deref() == Some(*name)))
        .then(|| composite.fields.iter().map(|field| field.ty.id).collect())
    }

    /// `Timepoint { height: u32, index: u32 }`.
    fn timepoint(&self, id: u32) -> bool {
        self.named_fields(id, &["height", "index"])
            .is_some_and(|fields| {
                fields
                    .iter()
                    .all(|field| self.primitive(*field, TypeDefPrimitive::U32))
            })
    }

    /// `Weight { ref_time: Compact<u64>, proof_size: Compact<u64> }`.
    fn weight(&self, id: u32) -> bool {
        self.named_fields(id, &["ref_time", "proof_size"])
            .is_some_and(|fields| {
                fields
                    .iter()
                    .all(|field| self.compact(*field, TypeDefPrimitive::U64))
            })
    }

    fn balance_constant(
        &self,
        pallet: &PalletMetadata<PortableForm>,
        name: &str,
        balance_type: &TypeDefPrimitive,
        balance_bytes: usize,
    ) -> Result<u128, ApiError> {
        let constant = pallet
            .constants
            .iter()
            .find(|c| c.name == name)
            .ok_or_else(unsupported)?;
        if !self.primitive(constant.ty.id, balance_type.clone())
            || constant.value.len() != balance_bytes
        {
            return Err(unsupported());
        }
        let mut word = [0u8; 16];
        word[..balance_bytes].copy_from_slice(&constant.value);
        Ok(u128::from_le_bytes(word))
    }

    /// The runtime's Multisig pallet: its `as_multi` and `approve_as_multi`
    /// calls laid out as the encoder writes them, reachable from the
    /// runtime's call enum, and its deposit and signatory constants.
    pub(crate) fn multisig_pallet(&self, chain: Chain) -> Result<MultisigPallet, ApiError> {
        let balance_type = Self::balance_type(chain)?;
        let balance_bytes = chain.substrate_balance_bytes().ok_or_else(unsupported)?;
        let pallet = self.pallet("Multisig")?;
        let calls = pallet.calls.as_ref().ok_or_else(unsupported)?.ty.id;
        let runtime_call = self.runtime_call();
        if !self.variants(runtime_call)?.iter().any(|v| {
            v.name == "Multisig"
                && v.index == pallet.index
                && v.fields.len() == 1
                && v.fields[0].ty.id == calls
        }) {
            return Err(unsupported());
        }
        let call = |name: &str, last: [&str; 2]| -> Result<u8, ApiError> {
            let call = self
                .variants(calls)?
                .iter()
                .find(|v| v.name == name)
                .ok_or_else(unsupported)?;
            let names = [
                "threshold",
                "other_signatories",
                "maybe_timepoint",
                last[0],
                last[1],
            ];
            let fields: Vec<u32> = call.fields.iter().map(|f| f.ty.id).collect();
            let timepoint = self.variants(fields.get(2).copied().ok_or_else(unsupported)?);
            let laid_out = call.fields.len() == names.len()
                && call
                    .fields
                    .iter()
                    .zip(names)
                    .all(|(field, name)| field.name.as_deref() == Some(name))
                && self.primitive(fields[0], TypeDefPrimitive::U16)
                && self.sequence_of_accounts(fields[1])
                && timepoint.is_ok_and(|variants| {
                    variants.len() == 2
                        && variants
                            .iter()
                            .any(|v| v.name == "None" && v.index == 0 && v.fields.is_empty())
                        && variants.iter().any(|v| {
                            v.name == "Some"
                                && v.index == 1
                                && v.fields.len() == 1
                                && self.timepoint(v.fields[0].ty.id)
                        })
                })
                && if last[0] == "call" {
                    self.peel(fields[3]).is_ok_and(|id| id == runtime_call)
                } else {
                    self.bytes(fields[3], 32)
                }
                && self.weight(fields[4]);
            if !laid_out {
                return Err(unsupported());
            }
            Ok(call.index)
        };
        let as_multi = call("as_multi", ["call", "max_weight"])?;
        let approve_as_multi = call("approve_as_multi", ["call_hash", "max_weight"])?;
        // An approval that executes is submitted only where its result can
        // be read back.
        self.executed_event(pallet)?;
        let max_signatories = pallet
            .constants
            .iter()
            .find(|c| c.name == "MaxSignatories")
            .filter(|c| self.primitive(c.ty.id, TypeDefPrimitive::U32) && c.value.len() == 4)
            .ok_or_else(unsupported)?;
        self.multisigs_layout(&balance_type)?;
        Ok(MultisigPallet {
            index: pallet.index,
            as_multi,
            approve_as_multi,
            deposit_base: self.balance_constant(
                pallet,
                "DepositBase",
                &balance_type,
                balance_bytes,
            )?,
            deposit_factor: self.balance_constant(
                pallet,
                "DepositFactor",
                &balance_type,
                balance_bytes,
            )?,
            max_signatories: u32::from_le_bytes(
                max_signatories
                    .value
                    .as_slice()
                    .try_into()
                    .map_err(|_| unsupported())?,
            ),
        })
    }

    /// `Multisigs`: a double map from the account (`Twox64Concat`) and the
    /// call hash (`Blake2_128Concat`) to `{when, deposit, depositor,
    /// approvals}`.
    fn multisigs_layout(&self, balance_type: &TypeDefPrimitive) -> Result<(), ApiError> {
        let StorageEntryType::Map {
            hashers,
            key,
            value,
        } = &self.named_storage("Multisig", "Multisigs")?.ty
        else {
            return Err(unsupported());
        };
        let TypeDef::Tuple(keys) = &self.ty(key.id)?.type_def else {
            return Err(unsupported());
        };
        let fields = self
            .named_fields(value.id, &["when", "deposit", "depositor", "approvals"])
            .ok_or_else(unsupported)?;
        if hashers.as_slice() != [StorageHasher::Twox64Concat, StorageHasher::Blake2_128Concat]
            || keys.fields.len() != 2
            || !keys.fields.iter().all(|field| self.bytes(field.id, 32))
            || !self.timepoint(fields[0])
            || !self.primitive(fields[1], balance_type.clone())
            || !self.bytes(fields[2], 32)
            || !self.sequence_of_accounts(fields[3])
        {
            return Err(unsupported());
        }
        Ok(())
    }

    /// `MultisigExecuted { approving, timepoint, multisig, call_hash, result }`
    /// as the pallet's event enum declares it, `result` a
    /// `Result<(), DispatchError>`: the variant, and the error's type.
    fn executed_event<'a>(
        &'a self,
        pallet: &'a PalletMetadata<PortableForm>,
    ) -> Result<(&'a scale_info::Variant<PortableForm>, u32), ApiError> {
        let events = pallet.event.as_ref().ok_or_else(unsupported)?.ty.id;
        let executed = self
            .variants(events)?
            .iter()
            .find(|v| v.name == "MultisigExecuted")
            .ok_or_else(unsupported)?;
        let names = ["approving", "timepoint", "multisig", "call_hash", "result"];
        let fields: Vec<u32> = executed.fields.iter().map(|f| f.ty.id).collect();
        if fields.len() != names.len()
            || !executed
                .fields
                .iter()
                .zip(names)
                .all(|(field, name)| field.name.as_deref() == Some(name))
            || !self.bytes(fields[0], 32)
            || !self.timepoint(fields[1])
            || !self.bytes(fields[2], 32)
            || !self.bytes(fields[3], 32)
        {
            return Err(unsupported());
        }
        let result = self.variants(fields[4])?;
        let error = result
            .iter()
            .find(|v| v.name == "Err" && v.index == 1 && v.fields.len() == 1)
            .map(|v| v.fields[0].ty.id);
        match error {
            Some(error)
                if result.len() == 2
                    && result.iter().any(|v| {
                        v.name == "Ok"
                            && v.index == 0
                            && v.fields.len() == 1
                            && self.unit(v.fields[0].ty.id)
                    }) =>
            {
                Ok((executed, error))
            }
            _ => Err(unsupported()),
        }
    }

    /// What extrinsic `extrinsic_index`, an approval by `approving` of
    /// `account`'s operation on `call_hash`, came to, read from its block's
    /// `System.Events` (`events`): failed, recorded, or executed with the
    /// result `MultisigExecuted` gives. Every other event is skipped by the
    /// runtime's own types.
    pub(crate) fn approval_outcome(
        &self,
        events: &[u8],
        extrinsic_index: u32,
        account: &[u8; 32],
        call_hash: &[u8; 32],
        approving: &[u8; 32],
    ) -> Result<ApprovalOutcome, ApiError> {
        if !self.dispatch_outcome(events, extrinsic_index)? {
            return Ok(ApprovalOutcome::Failed);
        }
        let pallet = self.pallet("Multisig")?;
        let (executed, error) = self.executed_event(pallet)?;
        let StorageEntryType::Plain(records) = &self.storage("Events")?.ty else {
            return Err(unsupported());
        };
        let TypeDef::Sequence(sequence) = &self.ty(records.id)?.type_def else {
            return Err(unsupported());
        };
        let TypeDef::Composite(record) = &self.ty(sequence.type_param.id)?.type_def else {
            return Err(unsupported());
        };
        // `dispatch_outcome` checked the record is `{phase, event, topics}`.
        let [phase_ty, event_ty, topics_ty] = [0, 1, 2].map(|i| record.fields[i].ty.id);
        let runtime_events = self.variants(event_ty)?;
        let pallet_events = runtime_events
            .iter()
            .find(|v| v.name == "Multisig" && v.index == pallet.index && v.fields.len() == 1)
            .map(|v| v.fields[0].ty.id)
            .filter(|id| Some(*id) == pallet.event.as_ref().map(|e| e.ty.id))
            .ok_or_else(unsupported)?;
        let mut input = events;
        let count = Compact::<u32>::decode(&mut input)
            .map_err(ApiError::decode)?
            .0;
        let mut result = None;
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
            } else if phase.fields.is_empty() {
                false
            } else {
                return Err(unsupported());
            };
            let pallet_index = take_byte(&mut input)?;
            let runtime_event = runtime_events
                .iter()
                .find(|v| v.index == pallet_index)
                .ok_or_else(unsupported)?;
            if !(applies && pallet_index == pallet.index) {
                for field in &runtime_event.fields {
                    self.skip(field.ty.id, &mut input, 0)?;
                }
                self.skip(topics_ty, &mut input, 0)?;
                continue;
            }
            let event_index = take_byte(&mut input)?;
            let event = self
                .variants(pallet_events)?
                .iter()
                .find(|v| v.index == event_index)
                .ok_or_else(unsupported)?;
            if event.index != executed.index {
                for field in &event.fields {
                    self.skip(field.ty.id, &mut input, 0)?;
                }
                self.skip(topics_ty, &mut input, 0)?;
                continue;
            }
            let approver = <[u8; 32]>::decode(&mut input).map_err(ApiError::decode)?;
            <(u32, u32)>::decode(&mut input).map_err(ApiError::decode)?;
            let multisig = <[u8; 32]>::decode(&mut input).map_err(ApiError::decode)?;
            let hash = <[u8; 32]>::decode(&mut input).map_err(ApiError::decode)?;
            let succeeded = match take_byte(&mut input)? {
                0 => true,
                1 => {
                    self.skip(error, &mut input, 0)?;
                    false
                }
                _ => return Err(unsupported()),
            };
            self.skip(topics_ty, &mut input, 0)?;
            // One approval executes at most one operation, and its own.
            if result.is_some()
                || multisig != *account
                || hash != *call_hash
                || approver != *approving
            {
                return Err(unsupported());
            }
            result = Some(succeeded);
        }
        if !input.is_empty() {
            return Err(unsupported());
        }
        Ok(result.map_or(ApprovalOutcome::Approved, ApprovalOutcome::Executed))
    }

    /// The `Multisigs` key of `account`'s operation on `call_hash`.
    pub(crate) fn multisigs_key(
        &self,
        account: &[u8; 32],
        call_hash: &[u8; 32],
    ) -> Result<String, ApiError> {
        let mut key = self.storage_prefix("Multisig", "Multisigs")?;
        key.extend(xxhash_rust::xxh64::xxh64(account, 0).to_le_bytes());
        key.extend(account);
        key.extend(crate::derivation::primitives::blake2b::<16>(&[call_hash]));
        key.extend(call_hash);
        Ok(format!("0x{}", hex::encode(key)))
    }
}

/// A `Multisigs` record, laid out as `multisigs_layout` checked: a
/// `balance_bytes` deposit, the rest fixed.
pub(crate) fn decode_pending(
    bytes: &[u8],
    balance_bytes: usize,
) -> Result<PendingMultisig, ApiError> {
    let mut input = bytes;
    let height = u32::decode(&mut input).map_err(ApiError::decode)?;
    let index = u32::decode(&mut input).map_err(ApiError::decode)?;
    if input.len() < balance_bytes + 32 {
        return Err(unsupported());
    }
    let mut word = [0u8; 16];
    word[..balance_bytes].copy_from_slice(&input[..balance_bytes]);
    input = &input[balance_bytes..];
    let depositor = <[u8; 32]>::decode(&mut input).map_err(ApiError::decode)?;
    let approvals = Vec::<[u8; 32]>::decode(&mut input).map_err(ApiError::decode)?;
    if !input.is_empty() || approvals.is_empty() {
        return Err(unsupported());
    }
    Ok(PendingMultisig {
        height,
        index,
        deposit: u128::from_le_bytes(word),
        depositor,
        approvals,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../../tests/fixtures/substrate-multisig.json"
        ))
        .unwrap()
    }

    fn unhex(value: &Value) -> Vec<u8> {
        hex::decode(value.as_str().unwrap().trim_start_matches("0x")).unwrap()
    }

    /// Each runtime's pallet, deposit, `Multisigs` key and record are
    /// polkadot.js's reading of the same metadata.
    #[test]
    fn pallets_keys_and_records_match_polkadot_js() {
        let fixture = fixture();
        for (chain, runtime) in [
            (Chain::Polkadot, "polkadot-asset-hub"),
            (Chain::Bittensor, "bittensor"),
        ] {
            let vector = &fixture["runtimes"][runtime];
            let metadata =
                Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(chain)).unwrap();
            let pallet = metadata.multisig_pallet(chain).unwrap();
            let number = |value: &Value| {
                value
                    .as_u64()
                    .map(u128::from)
                    .unwrap_or_else(|| value.as_str().unwrap().parse().unwrap())
            };
            assert_eq!(
                pallet,
                MultisigPallet {
                    index: vector["multisig"]["pallet_index"].as_u64().unwrap() as u8,
                    as_multi: vector["multisig"]["calls"]["as_multi"].as_u64().unwrap() as u8,
                    approve_as_multi: vector["multisig"]["calls"]["approve_as_multi"]
                        .as_u64()
                        .unwrap() as u8,
                    deposit_base: number(&vector["multisig"]["deposit_base"]),
                    deposit_factor: number(&vector["multisig"]["deposit_factor"]),
                    max_signatories: vector["multisig"]["max_signatories"].as_u64().unwrap() as u32,
                }
            );
            let storage = &vector["storage"];
            let account: [u8; 32] = unhex(&storage["multisig_account"]).try_into().unwrap();
            let hash: [u8; 32] = unhex(&storage["call_hash"]).try_into().unwrap();
            assert_eq!(
                metadata.multisigs_key(&account, &hash).unwrap(),
                storage["key"].as_str().unwrap()
            );
            let input = &storage["value"]["input"];
            let record = unhex(&storage["value"]["hex"]);
            let pending =
                decode_pending(&record, chain.substrate_balance_bytes().unwrap()).unwrap();
            assert_eq!(
                (pending.height, pending.index),
                (
                    input["when"]["height"].as_u64().unwrap() as u32,
                    input["when"]["index"].as_u64().unwrap() as u32
                )
            );
            assert_eq!(pending.deposit, number(&input["deposit"]));
            assert_eq!(pending.depositor.to_vec(), unhex(&input["depositor"]));
            assert_eq!(pending.approvals.len(), 1);
            assert_eq!(pending.approvals[0].to_vec(), unhex(&input["approvals"][0]));
            let mut longer = record.clone();
            longer.push(0);
            assert!(decode_pending(&longer, chain.substrate_balance_bytes().unwrap()).is_err());
        }
        let westend = Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(
            Chain::PolkadotWestend,
        ))
        .unwrap();
        westend.multisig_pallet(Chain::PolkadotWestend).unwrap();
        let polkadot = Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(
            Chain::Polkadot,
        ))
        .unwrap();
        assert!(polkadot.multisig_pallet(Chain::Bittensor).is_err());
    }

    /// A block's events as polkadot.js encodes them under each runtime: the
    /// approval that completes a round executed a call that succeeded, one
    /// that failed (the extrinsic itself succeeding), failed itself, or was
    /// only recorded. An execution of another operation, or by another
    /// signatory, is refused rather than read as this one's.
    #[test]
    fn approval_outcomes_read_as_polkadot_js_encodes_them() {
        let fixture = fixture();
        for chain in [Chain::Polkadot, Chain::Bittensor] {
            let vector = &fixture["runtimes"][if chain == Chain::Polkadot {
                "polkadot-asset-hub"
            } else {
                "bittensor"
            }]["events"];
            let metadata =
                Metadata::decode(crate::api::substrate_json_rpc::tests::fixture(chain)).unwrap();
            let bytes32 = |value: &Value| -> [u8; 32] { unhex(value).try_into().unwrap() };
            let (account, hash, approving) = (
                bytes32(&vector["multisig_account"]),
                bytes32(&vector["call_hash"]),
                bytes32(&vector["approving"]),
            );
            let index = vector["extrinsic_index"].as_u64().unwrap() as u32;
            for (name, block) in vector["blocks"].as_object().unwrap() {
                let events = unhex(&block["hex"]);
                let expected = match block["outcome"].as_str().unwrap() {
                    "executed" => ApprovalOutcome::Executed(true),
                    "refused" => ApprovalOutcome::Executed(false),
                    "failed" => ApprovalOutcome::Failed,
                    "approved" => ApprovalOutcome::Approved,
                    other => panic!("{other}"),
                };
                let read = |account, hash, approving| {
                    metadata.approval_outcome(&events, index, account, hash, approving)
                };
                assert_eq!(
                    read(&account, &hash, &approving).unwrap(),
                    expected,
                    "{chain} {name}"
                );
                // Extrinsic 0 opened another round and executed nothing.
                assert_eq!(
                    metadata
                        .approval_outcome(&events, 0, &account, &hash, &approving)
                        .unwrap(),
                    ApprovalOutcome::Approved,
                    "{chain} {name}"
                );
                if let ApprovalOutcome::Executed(_) = expected {
                    assert!(read(&account, &[0xee; 32], &approving).is_err());
                    assert!(read(&[0xee; 32], &hash, &approving).is_err());
                    assert!(read(&account, &hash, &account).is_err());
                }
                let mut longer = events.clone();
                longer.push(0);
                assert!(
                    metadata
                        .approval_outcome(&longer, index, &account, &hash, &approving)
                        .is_err()
                );
            }
        }
    }
}
