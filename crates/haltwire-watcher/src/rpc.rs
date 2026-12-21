use alloy::{providers::Provider, transports::TransportResult};
use haltwire_core::{
    primitives::{keccak256, Address, Bytes, B256, U256, U64},
    trace::Frame,
};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    pub hash: B256,
    pub parent_hash: B256,
    pub timestamp: U64,
    pub transactions: Vec<B256>,
}

#[derive(Debug, Deserialize)]
pub struct Log {
    pub address: Address,
    pub topics: Vec<B256>,
    pub data: Bytes,
}

#[derive(Debug, Deserialize)]
pub struct Receipt {
    pub status: U64,
    pub logs: Vec<Log>,
}

fn tag(number: u64) -> String {
    format!("0x{number:x}")
}

pub async fn block<P: Provider>(p: &P, number: u64) -> TransportResult<Option<Block>> {
    p.raw_request("eth_getBlockByNumber".into(), (tag(number), false)).await
}

pub async fn receipt<P: Provider>(p: &P, hash: B256) -> TransportResult<Option<Receipt>> {
    p.raw_request("eth_getTransactionReceipt".into(), (hash,)).await
}

pub async fn trace<P: Provider>(p: &P, hash: B256) -> TransportResult<Frame> {
    let options = json!({ "tracer": "callTracer" });
    p.raw_request("debug_traceTransaction".into(), (hash, options)).await
}

pub async fn balance<P: Provider>(p: &P, who: Address, number: u64) -> TransportResult<U256> {
    p.raw_request("eth_getBalance".into(), (who, tag(number))).await
}

/// Returns zero if the pool did not exist, or had no reserves, at that block.
pub async fn spot_price<P: Provider>(p: &P, amm: Address, number: u64) -> TransportResult<U256> {
    let selector = Bytes::copy_from_slice(&keccak256("spotPrice()")[..4]);
    let call = json!({ "to": amm, "data": selector });
    let out: Bytes = match p.raw_request("eth_call".into(), (call, tag(number))).await {
        Ok(out) => out,
        // A revert (for example division by zero in an empty pool) means there is no price yet.
        Err(e) if e.is_error_resp() => return Ok(U256::ZERO),
        Err(e) => return Err(e),
    };
    Ok(if out.len() == 32 { U256::from_be_slice(&out) } else { U256::ZERO })
}

#[derive(Debug, Deserialize)]
pub struct Tx {
    pub nonce: U64,
}

pub async fn transaction<P: Provider>(p: &P, hash: B256) -> TransportResult<Option<Tx>> {
    p.raw_request("eth_getTransactionByHash".into(), (hash,)).await
}