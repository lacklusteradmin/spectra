//! A prepared transaction as rows: each field by its name, with its exact
//! value. An artifact carries these for the details panel, which lists them
//! rather than a serialization that would lead with the payload enum's tag.
//!
//! The rows are written straight from the typed content by a serde
//! [`Serializer`]: a record's fields keep the order they were prepared in,
//! and an integer past `u64` — a NEAR amount in yoctoNEAR, a wei value —
//! keeps every digit.

use serde::Serialize;
use serde::ser::{
    SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant, SerializeTuple,
    SerializeTupleStruct, SerializeTupleVariant, Serializer,
};

/// One field of a prepared transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize, uniffi::Record)]
pub struct PreparedField {
    /// The field's path in the prepared transaction: `gas_limit`,
    /// `inputs.0.txid`.
    pub name: String,
    /// The value exactly as prepared: integers in the chain's base unit, a
    /// byte string as `0x` hex, `—` for nothing.
    pub value: String,
}

/// The fields of `prepared`, in the order they were prepared. The payload
/// enum's variant (`Evm`, `Near`) names the family, which the page already
/// shows, so the rows start at its fields.
pub(crate) fn prepared_fields<T: Serialize>(
    prepared: &T,
) -> Result<Vec<PreparedField>, serde_json::Error> {
    let mut rows = Rows::default();
    prepared.serialize(&mut rows)?;
    let mut rows = rows.rows;
    // Strip a record's one key while what it holds is a record too.
    while let Some(Segment::Key(first)) = rows.first().and_then(|row| row.path.first())
        && rows.iter().all(|row| {
            row.path.first() == Some(&Segment::Key(first.clone()))
                && matches!(row.path.get(1), Some(Segment::Key(_)))
        })
    {
        for row in &mut rows {
            row.path.remove(0);
        }
    }
    Ok(rows
        .into_iter()
        .map(|row| PreparedField {
            name: row
                .path
                .iter()
                .map(Segment::to_string)
                .collect::<Vec<_>>()
                .join("."),
            value: row.value,
        })
        .collect())
}

#[derive(Clone, PartialEq)]
enum Segment {
    Key(String),
    Index(usize),
}

impl std::fmt::Display for Segment {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Segment::Key(key) => formatter.write_str(key),
            Segment::Index(index) => write!(formatter, "{index}"),
        }
    }
}

struct Row {
    path: Vec<Segment>,
    value: String,
    /// The value when it was written as a `u8`: an element of a byte string.
    byte: Option<u8>,
}

#[derive(Default)]
struct Rows {
    path: Vec<Segment>,
    rows: Vec<Row>,
}

const NOTHING: &str = "—";

impl Rows {
    fn leaf(&mut self, value: impl Into<String>) -> Result<(), serde_json::Error> {
        let value = value.into();
        self.rows.push(Row {
            path: self.path.clone(),
            value: if value.is_empty() {
                NOTHING.into()
            } else {
                value
            },
            byte: None,
        });
        Ok(())
    }

    fn nested<T: ?Sized + Serialize>(
        &mut self,
        segment: Segment,
        value: &T,
    ) -> Result<(), serde_json::Error> {
        self.path.push(segment);
        value.serialize(&mut *self)?;
        self.path.pop();
        Ok(())
    }

    fn compound(&mut self, list: bool, variant: Option<&'static str>) -> Compound<'_> {
        if let Some(variant) = variant {
            self.path.push(Segment::Key(variant.into()));
        }
        Compound {
            start: self.rows.len(),
            count: 0,
            list,
            variant: variant.is_some(),
            key: None,
            rows: self,
        }
    }
}

/// A list or record being written. A list whose every element was a `u8`
/// is a byte string — calldata, a script, a key — and reads as hex.
struct Compound<'a> {
    rows: &'a mut Rows,
    start: usize,
    count: usize,
    list: bool,
    variant: bool,
    key: Option<Segment>,
}

impl Compound<'_> {
    fn element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), serde_json::Error> {
        self.count += 1;
        self.rows.nested(Segment::Index(self.count - 1), value)
    }

    fn field<T: ?Sized + Serialize>(
        &mut self,
        key: &str,
        value: &T,
    ) -> Result<(), serde_json::Error> {
        self.rows.nested(Segment::Key(key.into()), value)
    }

    fn end(self) -> Result<(), serde_json::Error> {
        let written = &self.rows.rows[self.start..];
        if written.is_empty() {
            self.rows.leaf(NOTHING)?;
        } else if self.list
            && written.len() == self.count
            && let Some(bytes) = written
                .iter()
                .map(|row| row.byte)
                .collect::<Option<Vec<_>>>()
        {
            self.rows.rows.truncate(self.start);
            self.rows.leaf(format!("0x{}", hex::encode(bytes)))?;
        }
        if self.variant {
            self.rows.path.pop();
        }
        Ok(())
    }
}

impl<'a> Serializer for &'a mut Rows {
    type Ok = ();
    type Error = serde_json::Error;
    type SerializeSeq = Compound<'a>;
    type SerializeTuple = Compound<'a>;
    type SerializeTupleStruct = Compound<'a>;
    type SerializeTupleVariant = Compound<'a>;
    type SerializeMap = Compound<'a>;
    type SerializeStruct = Compound<'a>;
    type SerializeStructVariant = Compound<'a>;

    fn serialize_bool(self, value: bool) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_i8(self, value: i8) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_i16(self, value: i16) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_i32(self, value: i32) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_i64(self, value: i64) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_i128(self, value: i128) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_u8(self, value: u8) -> Result<(), Self::Error> {
        self.leaf(value.to_string())?;
        if let Some(row) = self.rows.last_mut() {
            row.byte = Some(value);
        }
        Ok(())
    }
    fn serialize_u16(self, value: u16) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_u32(self, value: u32) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_u64(self, value: u64) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_u128(self, value: u128) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_f32(self, value: f32) -> Result<(), Self::Error> {
        self.serialize_f64(f64::from(value))
    }
    fn serialize_f64(self, value: f64) -> Result<(), Self::Error> {
        self.leaf(serde_json::Number::from_f64(value).map_or(NOTHING.into(), |n| n.to_string()))
    }
    fn serialize_char(self, value: char) -> Result<(), Self::Error> {
        self.leaf(value.to_string())
    }
    fn serialize_str(self, value: &str) -> Result<(), Self::Error> {
        self.leaf(value)
    }
    fn serialize_bytes(self, value: &[u8]) -> Result<(), Self::Error> {
        self.leaf(if value.is_empty() {
            NOTHING.into()
        } else {
            format!("0x{}", hex::encode(value))
        })
    }
    fn serialize_none(self) -> Result<(), Self::Error> {
        self.leaf(NOTHING)
    }
    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<(), Self::Error> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<(), Self::Error> {
        self.leaf(NOTHING)
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<(), Self::Error> {
        self.leaf(NOTHING)
    }
    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<(), Self::Error> {
        self.leaf(variant)
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        self.nested(Segment::Key(variant.into()), value)
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Compound<'a>, Self::Error> {
        Ok(self.compound(true, None))
    }
    fn serialize_tuple(self, _: usize) -> Result<Compound<'a>, Self::Error> {
        Ok(self.compound(true, None))
    }
    fn serialize_tuple_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, Self::Error> {
        Ok(self.compound(true, None))
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, Self::Error> {
        Ok(self.compound(true, Some(variant)))
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Compound<'a>, Self::Error> {
        Ok(self.compound(false, None))
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Compound<'a>, Self::Error> {
        Ok(self.compound(false, None))
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Compound<'a>, Self::Error> {
        Ok(self.compound(false, Some(variant)))
    }
}

macro_rules! list {
    ($trait:ident, $method:ident) => {
        impl $trait for Compound<'_> {
            type Ok = ();
            type Error = serde_json::Error;
            fn $method<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
                self.element(value)
            }
            fn end(self) -> Result<(), Self::Error> {
                Compound::end(self)
            }
        }
    };
}
list!(SerializeSeq, serialize_element);
list!(SerializeTuple, serialize_element);
list!(SerializeTupleStruct, serialize_field);
list!(SerializeTupleVariant, serialize_field);

macro_rules! record {
    ($trait:ident) => {
        impl $trait for Compound<'_> {
            type Ok = ();
            type Error = serde_json::Error;
            fn serialize_field<T: ?Sized + Serialize>(
                &mut self,
                key: &'static str,
                value: &T,
            ) -> Result<(), Self::Error> {
                self.field(key, value)
            }
            fn end(self) -> Result<(), Self::Error> {
                Compound::end(self)
            }
        }
    };
}
record!(SerializeStruct);
record!(SerializeStructVariant);

impl SerializeMap for Compound<'_> {
    type Ok = ();
    type Error = serde_json::Error;
    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), Self::Error> {
        // A key reads as the one value it writes.
        let mut written = Rows::default();
        key.serialize(&mut written)?;
        self.key = Some(Segment::Key(match written.rows.as_slice() {
            [row] => row.value.clone(),
            _ => return Err(serde::ser::Error::custom("a map key that is not one value")),
        }));
        Ok(())
    }
    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        let key = self
            .key
            .take()
            .ok_or_else(|| serde::ser::Error::custom("a map value without its key"))?;
        self.rows.nested(key, value)
    }
    fn end(self) -> Result<(), Self::Error> {
        Compound::end(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::send::stages::PreparedPayload;
    use std::collections::BTreeMap;

    fn field(name: &str, value: &str) -> PreparedField {
        PreparedField {
            name: name.into(),
            value: value.into(),
        }
    }

    #[derive(Serialize)]
    enum Payload {
        Evm {
            chain_id: u64,
            nonce: u64,
            to: String,
            value_wei: u128,
            data: Vec<u8>,
            access_list: Vec<String>,
            path: Vec<u32>,
        },
        Utxo {
            script: Vec<u8>,
            inputs: Vec<Input>,
            change: Option<u64>,
            rbf: bool,
            hash: [u8; 2],
        },
    }

    #[derive(Serialize)]
    struct Input {
        txid: String,
        vout: u32,
    }

    #[test]
    fn a_transfer_reads_as_its_fields_in_order_with_bytes_as_hex() {
        let payload = Payload::Evm {
            chain_id: 11155111,
            nonce: 3,
            to: "0x000000000000000000000000000000000000dead".into(),
            value_wei: u128::MAX,
            data: vec![0xa9, 5, 0],
            access_list: Vec::new(),
            path: vec![44, 60],
        };
        assert_eq!(
            prepared_fields(&payload).unwrap(),
            vec![
                field("chain_id", "11155111"),
                field("nonce", "3"),
                field("to", "0x000000000000000000000000000000000000dead"),
                // Past u64, every digit.
                field("value_wei", &u128::MAX.to_string()),
                field("data", "0xa90500"),
                field("access_list", "—"),
                // Small integers that are not bytes stay a list.
                field("path.0", "44"),
                field("path.1", "60"),
            ]
        );
    }

    #[test]
    fn lists_read_by_index_and_nothing_as_a_dash() {
        let payload = Payload::Utxo {
            script: Vec::new(),
            inputs: vec![
                Input {
                    txid: "ab".into(),
                    vout: 1,
                },
                Input {
                    txid: String::new(),
                    vout: 0,
                },
            ],
            change: None,
            rbf: true,
            hash: [1, 2],
        };
        assert_eq!(
            prepared_fields(&payload).unwrap(),
            vec![
                field("script", "—"),
                field("inputs.0.txid", "ab"),
                field("inputs.0.vout", "1"),
                field("inputs.1.txid", "—"),
                field("inputs.1.vout", "0"),
                field("change", "—"),
                field("rbf", "true"),
                field("hash", "0x0102"),
            ]
        );
    }

    #[test]
    fn a_map_reads_by_its_keys_and_a_list_root_keeps_its_indices() {
        let map = BTreeMap::from([(3u32, 7u32), (5, 0)]);
        assert_eq!(
            prepared_fields(&map).unwrap(),
            vec![field("3", "7"), field("5", "0")]
        );
        // One key over a list is not stripped: its rows would be bare indices.
        let wrapped = BTreeMap::from([("calls", vec!["a", "b"])]);
        assert_eq!(
            prepared_fields(&wrapped).unwrap(),
            vec![field("calls.0", "a"), field("calls.1", "b")]
        );
    }

    /// A NEAR amount is 10^24 yoctoNEAR per NEAR and is stored as text; its
    /// row reads it exactly, after the payload's variant.
    #[test]
    fn a_near_payload_reads_its_amount_exactly() {
        let near = PreparedPayload::Near {
            public_key: [0; 32],
            nonce: 9,
            block_hash: [0xff; 32],
            amount: 10u128.pow(24),
            token_contract: None,
            fee_budget: 1,
            registration_deposit: None,
        };
        let fields = prepared_fields(&near).unwrap();
        assert_eq!(
            fields[0],
            field("public_key", &format!("0x{}", "00".repeat(32)))
        );
        assert_eq!(
            fields[2],
            field("block_hash", &format!("0x{}", "ff".repeat(32)))
        );
        assert_eq!(fields[3], field("amount", "1000000000000000000000000"));
        assert_eq!(fields[4], field("token_contract", "—"));
    }
}
