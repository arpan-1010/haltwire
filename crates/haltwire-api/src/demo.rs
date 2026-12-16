use anyhow::{bail, ensure, Context, Result};
use haltwire_core::primitives::{keccak256, Address, U256};
use serde::Serialize;
use serde_json::{json, Value};

pub struct DemoConfig {
    pub rpc_url: String,
    pub vault_a: Address,
    pub attacker_a: Address,
    pub vault_b: Address,
    pub attacker_price: Address,
}

impl DemoConfig {
    /// None unless DEMO_MODE=1.
    pub fn from_env() -> Result<Option<Self>> {
        if std::env::var("DEMO_MODE").as_deref() != Ok("1") {
            return Ok(None);
        }
        let addr = |name: &str| -> Result<Address> {
            std::env::var(name).with_context(|| format!("set {name}"))?.parse().map_err(Into::into)
        };
        Ok(Some(Self {
            rpc_url: std::env::var("RPC_URL").unwrap_or_else(|_| "http://127.0.0.1:8545".into()),
            vault_a: addr("VAULT_A")?,
            attacker_a: addr("ATTACKER_A")?,
            vault_b: addr("VAULT_B")?,
            attacker_price: addr("ATTACKER_PRICE")?,
        }))
    }
}

#[derive(Clone, Copy)]
pub enum Scenario {
    Reentrancy,
    Operator,
    Price,
}

impl Scenario {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "reentrancy" => Some(Self::Reentrancy),
            "operator" => Some(Self::Operator),
            "price" => Some(Self::Price),
            _ => None,
        }
    }
}

#[derive(Serialize)]
pub struct Step {
    pub name: String,
    pub tx: String,
    pub ok: bool,
}

pub fn calldata(signature: &str, args: &[U256]) -> String {
    let mut data = keccak256(signature)[..4].to_vec();
    for arg in args {
        data.extend_from_slice(&arg.to_be_bytes::<32>());
    }
    format!("0x{}", data.iter().map(|b| format!("{b:02x}")).collect::<String>())
}

fn eth(n: u64) -> U256 {
    U256::from(n) * U256::from(1_000_000_000_000_000_000u64)
}

async fn rpc(client: &reqwest::Client, url: &str, method: &str, params: Value) -> Result<Value> {
    let reply: Value = client
        .post(url)
        .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if let Some(error) = reply.get("error") {
        bail!("{method}: {}", error["message"].as_str().unwrap_or("rpc error"));
    }
    Ok(reply["result"].clone())
}

struct Ctx<'a> {
    client: &'a reqwest::Client,
    url: &'a str,
    from: String,
}

impl Ctx<'_> {
    async fn send(&self, name: &str, to: Address, value: U256, data: String) -> Result<Step> {
        let tx = json!({
            "from": self.from,
            "to": to,
            "value": format!("0x{value:x}"),
            "data": data,
            // A fixed limit lets a failing transaction still be mined, like in the lab scripts.
            "gas": format!("0x{:x}", 3_000_000u64),
        });
        let hash = rpc(self.client, self.url, "eth_sendTransaction", json!([tx])).await?;
        let hash = hash.as_str().context("no transaction hash")?.to_string();
        let receipt = rpc(self.client, self.url, "eth_getTransactionReceipt", json!([hash])).await?;
        Ok(Step { name: name.to_string(), tx: hash, ok: receipt["status"] == "0x1" })
    }
}

pub async fn run(client: &reqwest::Client, cfg: &DemoConfig, scenario: Scenario) -> Result<Vec<Step>> {
    let chain = rpc(client, &cfg.rpc_url, "eth_chainId", json!([])).await?;
    let id = u64::from_str_radix(chain.as_str().unwrap_or("").trim_start_matches("0x"), 16)?;
    ensure!(id == 31337, "demo mode only runs on a local Anvil chain (chain id 31337), found {id}");

    let accounts = rpc(client, &cfg.rpc_url, "eth_accounts", json!([])).await?;
    let from = accounts[0].as_str().context("node has no unlocked accounts")?.to_string();
    let ctx = Ctx { client, url: &cfg.rpc_url, from };

    let mut steps = Vec::new();
    match scenario {
        Scenario::Reentrancy => {
            steps.push(ctx.send("fund vault", cfg.vault_a, eth(10), calldata("deposit()", &[])).await?);
            steps.push(ctx.send("reentrancy attack", cfg.attacker_a, eth(1), calldata("attack()", &[])).await?);
        }
        Scenario::Operator => {
            let balance = rpc(client, &cfg.rpc_url, "eth_getBalance", json!([cfg.vault_b, "latest"])).await?;
            let balance = U256::from_str_radix(balance.as_str().unwrap_or("0x0").trim_start_matches("0x"), 16)?;
            let thief: Address = "0x000000000000000000000000000000000000dead".parse()?;
            let args = [U256::from_be_slice(thief.as_slice()), balance * U256::from(60u64) / U256::from(100u64)];
            let data = calldata("operatorWithdraw(address,uint256)", &args);
            steps.push(ctx.send("operator drain (60%)", cfg.vault_b, U256::ZERO, data).await?);
        }
        Scenario::Price => {
            let data = calldata("attack(uint256,uint256,uint256)", &[eth(200), eth(20), eth(50)]);
            steps.push(ctx.send("price manipulation", cfg.attacker_price, U256::ZERO, data).await?);
        }
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calldata_starts_with_the_function_selector() {
        let expected: String = keccak256("attack()")[..4].iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(calldata("attack()", &[]), format!("0x{expected}"));
    }

    #[test]
    fn calldata_appends_one_word_per_argument() {
        let data = calldata("f(uint256,uint256)", &[U256::from(1u64), U256::from(2u64)]);
        assert_eq!(data.len(), 2 + 8 + 128);
        assert!(data.ends_with("02"));
    }
}