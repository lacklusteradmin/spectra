//! A wallet service opened as a front end opens one, over a throwaway
//! database and an in-memory secret store, whose networks read only the
//! loopback nodes a test names.

use super::*;
use crate::api::endpoint::EndpointApi;
use crate::derivation::import::WalletImportCommit;
use crate::secrets::backends::InMemorySecretStore;

/// The service and its database, removed on drop.
pub(crate) struct OpenService {
    pub service: Arc<WalletService>,
    _database: crate::test_support::TempPath,
}

impl std::ops::Deref for OpenService {
    type Target = WalletService;
    fn deref(&self) -> &WalletService {
        &self.service
    }
}

/// A catalog service, as the CLI and the app construct one, with its state
/// opened.
pub(crate) async fn open() -> OpenService {
    let database = crate::test_support::temp_path("state.db");
    let service = WalletService::new_catalog().unwrap();
    service.set_secret_store(Arc::new(InMemorySecretStore::new()));
    service.opened(database.string()).await.unwrap();
    OpenService {
        service,
        _database: database,
    }
}

impl OpenService {
    /// Import `commit`'s one wallet; its id.
    pub(crate) async fn import(&self, commit: WalletImportCommit) -> String {
        self.import_wallets(commit).await.unwrap().wallets[0]
            .id
            .clone()
    }

    /// The wallet's address on `chain`.
    pub(crate) async fn address(&self, wallet: &str, chain: Chain) -> String {
        self.app_state()
            .await
            .wallets
            .iter()
            .find(|w| w.id == wallet)
            .and_then(|w| w.address_on(chain))
            .unwrap()
            .to_string()
    }

    /// `url`, speaking `api` with `capabilities`, among `chain`'s endpoints,
    /// which are the user's own alone: no catalog endpoint is contacted.
    pub(crate) async fn use_endpoint(
        &self,
        chain: Chain,
        api: EndpointApi,
        capabilities: &[EndpointCapability],
        url: &str,
    ) {
        for update in [
            crate::store::state::AppSettingUpdate::AddCustomEndpoint {
                capabilities: capabilities.to_vec(),
                chain_id: chain,
                api,
                endpoint: url.into(),
            },
            crate::store::state::AppSettingUpdate::CustomEndpointsOnly {
                chain_id: chain,
                value: true,
            },
        ] {
            self.apply_state_command(StateCommand::SetAppSetting { update })
                .await
                .unwrap();
        }
    }
}
