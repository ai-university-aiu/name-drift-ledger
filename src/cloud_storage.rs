//! The storage door for gs, s3 and abfss addresses, built only with the cargo feature cloud_storage.
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;
// Import the store traits and path type - Purpose: One library reaches all three platforms
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt};
// Import the stream helper - Purpose: Read a listing item by item
use futures::StreamExt;
// Import the error type - Purpose: Report failures
use crate::error_model::{Outcome, ToolError};
// Import the storage door - Purpose: Local paths are passed on
use crate::storage_adapter::{LocalStorage, ReadResult, StorageAdapter};

// Define the platforms - Purpose: One builder each
#[derive(Debug, Clone, Copy, PartialEq)]
// List them - Purpose: Chosen by the address form
pub enum Platform {
    // gs addresses - Purpose: Google Cloud
    GoogleCloud,
    // s3 addresses - Purpose: Amazon Web Services
    AmazonWebServices,
    // abfss addresses - Purpose: Microsoft Azure
    MicrosoftAzure,
}

// Derive helpers - Purpose: Print in failures
#[derive(Debug)]
// Define a parsed address - Purpose: The parts a store needs
pub struct CloudLocation {
    // Which platform - Purpose: Chooses the builder
    pub platform: Platform,
    // Scheme and authority - Purpose: Rebuild object addresses
    pub prefix: String,
    // Bucket or container - Purpose: Store setting
    pub container: String,
    // Azure account, may be empty - Purpose: Store setting
    pub account: String,
    // Object path, may be empty - Purpose: What to read
    pub path: String,
}

// Define a function called cloud_location_parse - Purpose: None for a local path, parts for a cloud address, an error for a poor one
pub fn cloud_location_parse(location: &str) -> Outcome<Option<CloudLocation>> {
    // A text without a scheme is local - Purpose: Ordinary paths
    let Some((scheme, rest)) = location.split_once("://") else { return Ok(None) };
    // Make the refusal - Purpose: One message
    let bad = || ToolError::tool_error_input(&format!("{location} is not a gs://, s3:// or abfss:// address that can be used"));
    // Choose the platform - Purpose: Refuse other schemes
    let platform = match scheme { "gs" => Platform::GoogleCloud, "s3" => Platform::AmazonWebServices, "abfss" => Platform::MicrosoftAzure, _ => return Err(bad()) };
    // Split the authority from the path - Purpose: First slash
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    // Split an Azure authority - Purpose: container@account.dfs.core.windows.net
    let (container, account) = match authority.split_once('@') {
        // With an account - Purpose: Azure only, standard host only
        Some((container, host)) if platform == Platform::MicrosoftAzure => (container, host.strip_suffix(".dfs.core.windows.net").ok_or_else(bad)?),
        // An at sign elsewhere is refused - Purpose: No credentials in addresses
        Some(_) => return Err(bad()),
        // Plain authority - Purpose: Bucket or container
        None => (authority, ""),
    };
    // Drop one trailing slash - Purpose: Folders may be written either way
    let path = path.strip_suffix('/').unwrap_or(path);
    // Refuse empty containers and odd segments - Purpose: No guessing
    if container.is_empty() || (!path.is_empty() && path.split('/').any(|part| part.is_empty() || part == "." || part == "..")) { return Err(bad()); }
    // Return the parts - Purpose: Done
    Ok(Some(CloudLocation { platform, prefix: format!("{scheme}://{authority}"), container: container.to_string(), account: account.to_string(), path: path.to_string() }))
}

// Define the factory trait - Purpose: Tests can supply their own stores
pub trait CloudStoreFactory {
    // Open the store of one location - Purpose: Bucket or container
    fn cloud_storage_open_store(&self, location: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define the normal factory - Purpose: Standard credential variables of each platform
pub struct EnvironmentStoreFactory;

// Implement it - Purpose: The program never handles a secret itself
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Open a store - Purpose: One builder per platform
    fn cloud_storage_open_store(&self, location: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Make the failure - Purpose: Say which address
        let failed = || ToolError::tool_error_input(&format!("the store for {} could not be set up; check the standard credential settings", location.prefix));
        // Choose by platform - Purpose: Build the store
        Ok(match location.platform {
            // Google - Purpose: Honour the emulator variable used by Google's own tools
            Platform::GoogleCloud => {
                // Start from the environment - Purpose: Standard settings
                let mut builder = object_store::gcp::GoogleCloudStorageBuilder::from_env().with_bucket_name(&location.container);
                // Read the emulator host - Purpose: Local testing only
                let host = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
                // Conditional block: point at the emulator - Purpose: Unsigned requests with a placeholder token
                if !host.trim().is_empty() {
                    // Add the scheme if missing - Purpose: A host alone is common
                    let base = if host.contains("://") { host.trim().to_string() } else { format!("http://{}", host.trim()) };
                    // Make the placeholder - Purpose: No real credential is looked up
                    let placeholder = Arc::new(object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".into() }));
                    // Apply the settings - Purpose: Point at the emulator
                    builder = builder.with_base_url(&base).with_skip_signature(true).with_credentials(placeholder);
                }
                // Build - Purpose: Finish the store
                Arc::new(builder.build().map_err(|_| failed())?)
            }
            // Amazon - Purpose: Standard variables
            Platform::AmazonWebServices => Arc::new(object_store::aws::AmazonS3Builder::from_env().with_bucket_name(&location.container).build().map_err(|_| failed())?),
            // Azure - Purpose: Standard variables and the account in the address
            Platform::MicrosoftAzure => {
                // Start from the environment - Purpose: Standard settings
                let mut builder = object_store::azure::MicrosoftAzureBuilder::from_env().with_container_name(&location.container);
                // Use the account in the address - Purpose: It overrides the variable
                if !location.account.is_empty() { builder = builder.with_account(&location.account); }
                // Build - Purpose: Finish the store
                Arc::new(builder.build().map_err(|_| failed())?)
            }
        })
    }
}

// Define the cloud door - Purpose: Serves cloud and local locations
pub struct CloudStorage {
    // The store maker - Purpose: Replaceable in tests
    factory: Box<dyn CloudStoreFactory>,
    // The small runtime - Purpose: The store library is asynchronous
    runtime: tokio::runtime::Runtime,
}

// Implement the helpers - Purpose: Shared by the four operations
impl CloudStorage {
    // Make the door - Purpose: Build the runtime once
    pub fn cloud_storage_new(factory: Box<dyn CloudStoreFactory>) -> Outcome<CloudStorage> {
        // Build a single thread runtime - Purpose: Enough for one command
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| ToolError::tool_error_internal("the runtime for cloud storage could not start"))?;
        // Return the door - Purpose: Done
        Ok(CloudStorage { factory, runtime })
    }
    // Open the store and object path of a location - Purpose: Common first step
    fn cloud_storage_open(&self, parsed: &CloudLocation) -> Outcome<(Arc<dyn ObjectStore>, ObjectPath)> {
        // Parse the object path - Purpose: Refuse what the store cannot take
        let path = ObjectPath::parse(&parsed.path).map_err(|_| ToolError::tool_error_input(&format!("{}/{} has a path the store cannot accept", parsed.prefix, parsed.path)))?;
        // Return both - Purpose: Ready
        Ok((self.factory.cloud_storage_open_store(parsed)?, path))
    }
}

// Define a function called failure - Purpose: A short message that never carries a credential
fn failure(verb: &str, location: &str, error: &object_store::Error) -> ToolError {
    // Choose the reason - Purpose: Without the library's own text
    let reason = match error { object_store::Error::NotFound { .. } => "it was not found", object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing", _ => "the store could not be reached or refused the request" };
    // Build the error - Purpose: Unreadable input
    ToolError::tool_error_input(&format!("cannot {verb} {location}: {reason}"))
}

// Implement the door - Purpose: Local locations go to the local form
impl StorageAdapter for CloudStorage {
    // Read within the limit - Purpose: Ask the size first
    fn storage_adapter_read(&self, location: &str, limit: u64) -> Outcome<ReadResult> {
        // Pass local paths on - Purpose: Same behaviour as the default build
        let Some(parsed) = cloud_location_parse(location)? else { return LocalStorage.storage_adapter_read(location, limit) };
        // Open the store - Purpose: Then read
        let (store, path) = self.cloud_storage_open(&parsed)?;
        // Ask for the size - Purpose: Do not download a huge object
        let meta = self.runtime.block_on(store.head(&path)).map_err(|error| failure("read", location, &error))?;
        // Stop when too large - Purpose: The caller decides
        if meta.size > limit { return Ok(ReadResult::TooLarge); }
        // Download - Purpose: Read the bytes
        let bytes = self.runtime.block_on(async { store.get(&path).await?.bytes().await }).map_err(|error| failure("read", location, &error))?;
        // Check again - Purpose: The object may have changed
        Ok(if bytes.len() as u64 > limit { ReadResult::TooLarge } else { ReadResult::Bytes(bytes.to_vec()) })
    }
    // List an object or a folder - Purpose: A single object lists itself
    fn storage_adapter_list(&self, root: &str, excluded: &[String]) -> Outcome<Vec<String>> {
        // Pass local paths on - Purpose: Same behaviour
        let Some(parsed) = cloud_location_parse(root)? else { return LocalStorage.storage_adapter_list(root, excluded) };
        // Open the store - Purpose: Then look
        let (store, path) = self.cloud_storage_open(&parsed)?;
        // A single object lists itself - Purpose: Same as a local file
        if !parsed.path.is_empty() && self.runtime.block_on(store.head(&path)).is_ok() { return Ok(vec![root.to_string()]); }
        // Read the listing with a cap - Purpose: The walker refuses more than 200000 files
        let listed: Vec<object_store::Result<object_store::ObjectMeta>> = self.runtime.block_on(store.list((!parsed.path.is_empty()).then_some(&path)).take(200_001).collect());
        // Collect the keys - Purpose: Stop on a failure
        let mut keys = Vec::new();
        // Loop block: keep each key - Purpose: Any error ends the run
        for item in listed { keys.push(item.map_err(|error| failure("list", root, &error))?.location.to_string()); }
        // Refuse an empty folder - Purpose: A clean verdict on nothing would mislead
        if keys.is_empty() { return Err(ToolError::tool_error_input(&format!("cannot list {root}: nothing was found under it"))); }
        // Sort - Purpose: Stable reports
        keys.sort();
        // Measure the folder prefix - Purpose: Exclusions apply below the root only
        let below = if parsed.path.is_empty() { 0 } else { parsed.path.len() + 1 };
        // Drop excluded segments and rebuild addresses - Purpose: Same rules as local folders
        Ok(keys.into_iter().filter(|key| !key.get(below..).unwrap_or("").split('/').any(|part| [".git", "target", "node_modules"].contains(&part) || excluded.iter().any(|name| name == part))).map(|key| format!("{}/{key}", parsed.prefix)).collect())
    }
    // Write an object - Purpose: Save a report
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Pass local paths on - Purpose: Same behaviour
        let Some(parsed) = cloud_location_parse(location)? else { return LocalStorage.storage_adapter_write(location, bytes) };
        // Open the store - Purpose: Then write
        let (store, path) = self.cloud_storage_open(&parsed)?;
        // Upload - Purpose: Report failure
        self.runtime.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|error| failure("write", location, &error))
    }
    // Compare two locations - Purpose: Text for cloud, real paths for local
    fn storage_adapter_same_object(&self, first: &str, second: &str) -> bool {
        // Either the same text or the same local file - Purpose: Do not scan the table
        first == second || (!first.contains("://") && !second.contains("://") && LocalStorage.storage_adapter_same_object(first, second))
    }
}
