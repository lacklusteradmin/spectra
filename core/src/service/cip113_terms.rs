//! What a CIP-113 token's issuer can do with it, read from its network's
//! registry.
//!
//! A programmable token's issuer attaches scripts to its policy when
//! registering it: one decides every transfer, and one may act on any
//! holding without its holder. The registry node says which the issuer
//! attached; what they allow is the issuer's, and core states no more than
//! the node does.

use super::*;
use crate::registry::TokenStandard;

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// What `contract`'s issuer can do with it on `chain`, read from the
    /// network's CIP-113 registry now: sentences for a front end to
    /// translate and show beside the token. Refused for a policy the
    /// registry does not list.
    pub async fn cip113_token_terms(
        &self,
        chain: crate::registry::Chain,
        contract: String,
    ) -> Result<Vec<String>, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let contract = crate::catalog::tokens::validate_protocol_identifier(
                chain,
                TokenStandard::Cip113,
                &contract,
            )?;
            let deployment = chain
                .cip113_deployment()
                .ok_or_else(|| SpectraBridgeError::invalid("no CIP-113 deployment"))?;
            let policy = crate::registry::cardano_asset::CardanoAssetId::parse(&contract)?.policy;
            let endpoints = this
                .endpoints_for(chain, &[EndpointCapability::TokenBalance])
                .await?;
            let node = KoiosClient::new(endpoints)
                .fetch_registry_nodes(
                    chain,
                    deployment,
                    &std::collections::BTreeSet::from([policy]),
                )
                .await?
                .remove(&policy)
                .ok_or_else(|| {
                    SpectraBridgeError::refused(
                        "The CIP-113 registry on %@ does not list this token's policy.",
                        [chain.chain_display_name().to_string()],
                    )
                })?;
            Ok(node.terms().into_iter().map(str::to_string).collect())
        })
        .await
    }
}
