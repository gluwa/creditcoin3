use std::str::FromStr;

// -------------------------------------- [ Configuration ] ------------------------------------ //

/// Configuration is read in hierarchically with the following order or priority:
///
/// 1. Cli args
/// 2. Env variables
/// 3. Config file (defaults to `config.yaml`)
struct Config {
    name: String,
    logs: std::path::PathBuf,
    secret: attestor::secret::AttestorSecret,
    p2p_secret: Option<attestor::secret::AttestorSecret>,
    rotate_peer_key: bool,
    mode: RunMode,
    chain_key: attestor_primitives::ChainKey,
    public_addr: Option<String>,
    api_port: u16,
    boot_nodes: Vec<libp2p::Multiaddr>,
    reserved_peers: Vec<libp2p::PeerId>,
    p2p_port: u16, // Defaults to 9000 if not specified
    eth_chain_family: Option<eth::ChainFamily>,
    eth_rps: Option<std::num::NonZeroU32>,
    eth_max_concurrency: Option<std::num::NonZeroUsize>,
    eth_head_poll_secs: Option<std::num::NonZeroU64>,
    eth_block_fetch_timeout_secs: Option<std::num::NonZeroU64>,
    eth_block_limits: eth::BlockLimits,
    cc3_url: attestor::secret::RpcSecret,
    start_height: Option<attestor_primitives::Height>,
    attestation_interval: Option<std::num::NonZero<attestor_primitives::Height>>,
    no_mdns: bool,
    write_ability: attestor::tasks::write_ability::Config,
}

enum RunMode {
    Attest {
        eth_url: attestor::secret::RpcSecret,
    },
    RegisterPeerKeyOnly,
}

#[derive(Debug, Default, serde::Deserialize)]
struct ConfigFile {
    #[serde(default)]
    attestor: ConfigFileAttestor,
    #[serde(default)]
    api: ConfigFileApi,
    #[serde(default)]
    p2p: ConfigFileP2P,
    #[serde(default)]
    eth: ConfigFileEth,
    #[serde(default)]
    cc3: ConfigFileCC3,
    #[serde(default)]
    attestation: ConfigAttestation,
    #[serde(default)]
    write_ability: ConfigFileWriteAbility,
}

#[derive(Debug, Default, serde::Deserialize)]
struct ConfigFileAttestor {
    name: Option<String>,
    chain_key: Option<attestor_primitives::ChainKey>,
    /// BIP39 mnemonic or raw 32-byte seed as hex (e.g. 0x398f...)
    secret: Option<String>,
    public_addr: Option<String>,
    #[serde(default = "default_logs")]
    logs: std::path::PathBuf,
}

fn default_logs() -> std::path::PathBuf {
    std::path::PathBuf::from("./logs")
}

#[derive(Debug, Default, serde::Deserialize)]
struct ConfigFileApi {
    port: Option<u16>,
}

#[derive(Debug, Default, serde::Deserialize)]
struct ConfigFileP2P {
    secret: Option<String>,
    boot_nodes: Option<Vec<libp2p::Multiaddr>>,
    reserved_peers: Option<Vec<libp2p::PeerId>>,
    port: Option<u16>,
    #[serde(default)]
    no_mdns: bool,
}

#[derive(Debug, Default, serde::Deserialize)]
struct ConfigFileEth {
    url: Option<url::Url>,
    /// `ethereum` or `op-stack`. Optional; defaults to `ethereum` for every chain ID.
    chain_family: Option<eth::ChainFamily>,
    rps: Option<std::num::NonZeroU32>,
    max_concurrency: Option<std::num::NonZeroUsize>,
    head_poll_secs: Option<std::num::NonZeroU64>,
    block_fetch_timeout_secs: Option<std::num::NonZeroU64>,
    max_block_transactions: Option<std::num::NonZeroUsize>,
    max_block_logs: Option<std::num::NonZeroUsize>,
    max_response_bytes: Option<std::num::NonZeroUsize>,
}

#[derive(Debug, Default, serde::Deserialize)]
struct ConfigFileCC3 {
    url: Option<url::Url>,
}

#[derive(Debug, Default, serde::Deserialize)]
struct ConfigAttestation {
    start_height: Option<attestor_primitives::Height>,
    interval: Option<std::num::NonZero<attestor_primitives::Height>>,
}

/// `write_ability:` section — USC cross-chain message attestation. Disabled unless `enabled: true`
/// (or `--writeability`). When on, the attestor watches the Creditcoin L1 Outbox over the
/// EVM RPC and gossips message votes on the existing p2p swarm.
#[derive(Debug, Default, serde::Deserialize)]
struct ConfigFileWriteAbility {
    #[serde(default)]
    enabled: bool,
    /// Legacy setting retained for configuration compatibility. Signing always requires the
    /// source finalized head, regardless of this value.
    block_confirmation_depth: Option<u64>,
    /// First Creditcoin L1 EVM block to scan on startup. When unset, starts at current head. Only
    /// used on a fresh start with no persisted cursor; once `state_dir` holds a cursor, it wins.
    start_block: Option<u64>,
    /// Directory for durable write-ability state (the Outbox scan cursor). Defaults to
    /// `DEFAULT_STATE_DIR` (`/data`, the mounted PVC) when unset. Must be a persistent, writable
    /// volume — the boot fails if it isn't — so the cursor survives pod restarts.
    state_dir: Option<std::path::PathBuf>,
    /// Anti-abuse cap on distinct tracked message hashes.
    max_tracked_messages: Option<usize>,
    /// TTL (seconds) for incomplete vote aggregates.
    vote_ttl_secs: Option<u64>,
    /// On-chain `IVoteValidator` (EOAValidator) address on the destination chain. Required when
    /// enabled: the authorized attestor set and threshold are read from it via the `eth` URL and
    /// hot-reloaded by the attestor-set watcher while running.
    validator_address: Option<alloy::primitives::Address>,
    /// Destination Inbox address. Required when enabled: message votes are EIP-712 signed for this
    /// Inbox and the validator, and the attestor checks the two are wired together.
    inbox_address: Option<alloy::primitives::Address>,
    /// EVM chain ID of the destination chain. Required when enabled: votes are EIP-712 bound to
    /// it, so the attestor refuses to sign if the destination RPC reports a different chain.
    destination_chain_id: Option<u64>,
    /// Optional second destination-chain RPC endpoint. When set, attestor-set updates are signed
    /// only if it reports the same validator set and update nonce as the `eth` URL.
    destination_confirm_rpc_url: Option<url::Url>,
}

impl Config {
    fn parse() -> anyhow::Result<Self> {
        // --------------------------------* Read config from file *-------------------------------

        let mut args = std::env::args();
        let mut config_path = std::env::var("ATTESTOR_CONFIG").ok();

        while let Some(arg) = args.next() {
            if arg.starts_with("--config") {
                if arg == "--config" {
                    config_path = Some(args.next().unwrap_or_default());
                } else {
                    config_path = Some(arg.trim_start_matches("--config=").to_string());
                }
            }
        }

        // We actually return an error if the user set a custom config file path but the file could
        // not be found or deserialization failed.
        //
        // If the user DID NOT provide any custom config file path then we do not care if the
        // default config file cannot be found. However, if a default config file IS present but
        // cannot be deserialized successfully, this also counts as an error.
        let config_file = match config_path {
            Some(path) => std::fs::File::open(path).map(serde_yaml::from_reader)??,
            None => std::fs::File::open("./config.yaml")
                .map(serde_yaml::from_reader)
                .unwrap_or(Ok(ConfigFile::default()))?,
        };

        let matches = Self::command(&config_file).get_matches();
        Self::from_matches(config_file, matches)
    }

    fn command(config_file: &ConfigFile) -> clap::Command {
        // -------------------------------* Read config from cli/env *-----------------------------

        clap::command!()
            .arg(
                clap::arg!(-n --name <NAME>)
                    .help("Local attestors name")
                    .long_help("Local attestors name, used for display and debug purposes")
                    .env("ATTESTOR_NAME")
                    .required(config_file.attestor.name.is_none()),
            )
            .arg(
                clap::arg!(-k --"chain-key" <KEY>)
                    .help("Source chain to attest to")
                    .env("ATTESTOR_CHAIN_KEY")
                    .required(config_file.attestor.chain_key.is_none())
                    .value_parser(clap::value_parser!(attestor_primitives::ChainKey))
            )
            .arg(
                clap::arg!(-s --secret <SECRET>)
                    .help("Secret key: BIP39 mnemonic or 0x-prefixed 32-byte hex seed")
                    .long_help(
                        "Secret key used to sign attestation votes. \
                        Either a BIP39 mnemonic phrase or a raw 32-byte seed as hex (e.g. 0x398f...). \
                        If no key is provided a random mnemonic will be used instead",
                    )
                    .env("ATTESTOR_SECRET")
                    .required(false)
                    .value_parser(clap::value_parser!(attestor::secret::AttestorSecret)),
            )
            .arg(
                clap::arg!(--"public-addr" <PORT>)
                    .help("P2P listening address")
                    .long_help(
                        "P2P listening address for libp2p networking. \
                        If not specified, a random OS-assigned ipv4 address will be used. \
                        Use this to set a fixed dns address for Kubernetes LoadBalancer services.",
                    )
                    .env("ATTESTOR_PUBLIC_ADDRESS")
                    .required(false)
                    .value_parser(clap::value_parser!(String)),
            )
            .arg(
                clap::arg!(--"api-port" <PORT>)
                    .help("Attestor api port")
                    .long_help(
                        "Attestor api port. \
                        Exposes a /metrics endpoints to query OpenTelemetry-style metrics \
                        summarizing the attestor's operational state."
                    )
                    .env("ATTESTOR_API_PORT")
                    .required(false)
                    .value_parser(clap::value_parser!(u16))
            )
            .arg(
                clap::arg!(-b --"boot-nodes" [MULTIADDR] ...)
                    .help("Existing nodes in the network")
                    .long_help(
                        "Existing nodes in the network. \
                        Used to establish a map of available peers",
                    )
                    .env("ATTESTOR_BOOT_NODES")
                    .action(clap::ArgAction::Append)
                    .required(false)
                    .value_parser(clap::value_parser!(libp2p::Multiaddr)),
            )
            .arg(
                clap::arg!(--"reserved-peers" [PEER_ID] ...)
                    .help("Trusted peer IDs with reserved inbound capacity before their first vote")
                    .long_help(
                        "Trusted libp2p peer IDs with reserved inbound capacity from startup. \
                        Configure committee peers on a public seed that has no boot nodes. \
                        This does not dial the peers or bypass vote verification.",
                    )
                    .env("ATTESTOR_RESERVED_PEERS")
                    .value_delimiter(',')
                    .action(clap::ArgAction::Append)
                    .required(false)
                    .value_parser(clap::value_parser!(libp2p::PeerId)),
            )
            .arg(
                clap::arg!(--"p2p-secret" <SECRET>)
                    .help("Separate Ed25519 networking seed/mnemonic; defaults to the attestor secret")
                    .env("ATTESTOR_P2P_SECRET")
                    .hide_env_values(true)
                    .value_parser(clap::value_parser!(String)),
            )
            .arg(
                clap::arg!(--"rotate-peer-key")
                    .help("Explicitly replace a different on-chain networking key; omit on normal restarts")
                    .action(clap::ArgAction::SetTrue),
            )
            .arg(
                clap::arg!(--"register-peer-key-only")
                    .help("Register the networking key and exit; needs CC3 RPC, no source-chain RPC or election")
                    .long_help(
                        "Register the networking key and exit after finalization. \
                        Useful for backfilling keys before enabling mandatory registration, \
                        or rotating a stopped node's key without starting attestation. \
                        Normal startup also registers the key, so this mode is optional. \
                        Needs CC3 RPC, but no source-chain RPC or election.",
                    )
                    .action(clap::ArgAction::SetTrue),
            )
            .arg(
                clap::arg!(--"p2p-port" <PORT>)
                    .help("P2P listening port")
                    .long_help(
                        "P2P listening port for libp2p networking. \
                        If not specified, defaults to 9000. \
                        Specify a fixed port for Kubernetes LoadBalancer services.",
                    )
                    .env("ATTESTOR_P2P_PORT")
                    .required(false)
                    .value_parser(clap::value_parser!(u16)),
            )
            .arg(
                clap::arg!(--"no-mdns")
                    .help("Disable mDNS local peer discovery")
                    .long_help(
                        "Disable mDNS local peer discovery. \
                        mDNS is used for discovering peers on the local network. \
                        Disabling it has no effect on global peer discovery via Kademlia. \
                        This is useful in environments where mDNS is not supported (e.g. Kubernetes) \
                        or not desired.",
                    )
                    .env("ATTESTOR_NO_MDNS")
                    .required(false)
                    .action(clap::ArgAction::SetTrue),
            )
            .arg(
                clap::arg!(--"eth-url" <URL>)
                    .help("Eth RPC url")
                    .long_help(
                        "Eth RPC url. \
                        Used to pull source chain data and generate continuity proofs. \
                        ws(s):// subscribes to newHeads; http(s):// (a node or an HTTP-only \
                        proxy such as eRPC) follows the head by polling eth_blockNumber",
                    )
                    .env("ATTESTOR_ETH_URL")
                    .required(false)
                    .value_parser(clap::value_parser!(url::Url)),
            )
            .arg(
                clap::arg!(--"eth-chain-family" <FAMILY>)
                    .help("Source chain family: `ethereum` or `op-stack`")
                    .long_help(
                        "Source chain family: `ethereum` (L1 and L1-shaped chains) or \
                        `op-stack` (Base, OP Mainnet and other OP-Stack rollups, which carry \
                        0x7e deposit transactions). Optional; defaults to ethereum for every \
                        chain id. Set op-stack explicitly for all OP-Stack chains.",
                    )
                    .env("ATTESTOR_ETH_CHAIN_FAMILY")
                    .required(false)
                    .value_parser(clap::value_parser!(eth::ChainFamily)),
            )
            .arg(
                clap::arg!(--"eth-rps" <RPS>)
                    .help("Max Eth RPC requests per second")
                    .long_help(
                        "Maximum number of Eth RPC requests per second. \
                        Requests are spaced evenly, so catching up on a range of blocks drains \
                        at this rate instead of in bursts. Set it below the provider plan's \
                        limit. Unlimited if not set",
                    )
                    .env("ATTESTOR_ETH_RPS")
                    .required(false)
                    .value_parser(clap::value_parser!(std::num::NonZeroU32)),
            )
            .arg(
                clap::arg!(--"eth-max-concurrency" <BLOCKS>)
                    .help("Max Eth blocks fetched concurrently")
                    .long_help(
                        "Maximum number of Eth blocks fetched concurrently while catching up. \
                        Each block is two RPC requests. Defaults to 10",
                    )
                    .env("ATTESTOR_ETH_MAX_CONCURRENCY")
                    .required(false)
                    .value_parser(clap::value_parser!(std::num::NonZeroUsize)),
            )
            .arg(
                clap::arg!(--"eth-head-poll-secs" <SECS>)
                    .help("Seconds between eth_blockNumber head polls")
                    .long_help(
                        "Seconds between eth_blockNumber polls of the source-chain head, and the \
                        minimum spacing of safe/finalized tag lookups under a block-tag maturity. \
                        Next to a WebSocket subscription the poll is only a liveness floor; over \
                        an HTTP eth-url (a node or an HTTP-only proxy such as eRPC) it is the only \
                        head source, so it bounds how late a new block is noticed. Lower it toward \
                        the block time on fast chains if attestation latency matters more than \
                        RPC volume. Defaults to 12",
                    )
                    .env("ATTESTOR_ETH_HEAD_POLL_SECS")
                    .required(false)
                    .value_parser(clap::value_parser!(std::num::NonZeroU64)),
            )
            .arg(
                clap::arg!(--"eth-block-fetch-timeout-secs" <SECS>)
                    .help("Deadline in seconds on each Eth RPC call of a block fetch")
                    .long_help(
                        "Deadline in seconds on each Eth RPC call of a block fetch. A call that \
                        misses it fails over to the next endpoint; a block no endpoint serves in \
                        time is retried and, if that persists, stops the attestor. Raise it for \
                        slow archive providers. HTTP endpoints also keep their own 60 s request \
                        limit, so a value above 60 only takes effect on websocket endpoints. \
                        Defaults to 60",
                    )
                    .env("ATTESTOR_ETH_BLOCK_FETCH_TIMEOUT_SECS")
                    .required(false)
                    .value_parser(clap::value_parser!(std::num::NonZeroU64)),
            )
            .arg(
                clap::arg!(--"eth-max-block-transactions" <COUNT>)
                    .help("Most transactions accepted in one source block")
                    .long_help(
                        "Most transactions, and so receipts, accepted in one source block. A \
                        block over it is refused by every endpoint alike, so attestation stops at \
                        a real block that large. Also bounds the work one reply can cost. Raise it \
                        only for a chain that produces such blocks, on every service that fetches \
                        them. Defaults to 50000",
                    )
                    .env("ATTESTOR_ETH_MAX_BLOCK_TRANSACTIONS")
                    .required(false)
                    .value_parser(clap::value_parser!(std::num::NonZeroUsize)),
            )
            .arg(
                clap::arg!(--"eth-max-block-logs" <COUNT>)
                    .help("Most logs accepted across one source block's receipts")
                    .long_help(
                        "Most logs accepted across the receipts of one source block; see \
                        --eth-max-block-transactions. On a high-gas chain cheap logs can fill a \
                        block past the default. Defaults to 500000",
                    )
                    .env("ATTESTOR_ETH_MAX_BLOCK_LOGS")
                    .required(false)
                    .value_parser(clap::value_parser!(std::num::NonZeroUsize)),
            )
            .arg(
                clap::arg!(--"eth-max-response-bytes" <BYTES>)
                    .help("Largest Eth RPC reply accepted, in bytes")
                    .long_help(
                        "Largest Eth RPC reply accepted, in bytes: an HTTP body or a websocket \
                        message. A block whose receipts need a larger reply cannot be fetched; \
                        see --eth-max-block-transactions. Also bounds the memory one reply can \
                        take. Defaults to 134217728 (128 MiB)",
                    )
                    .env("ATTESTOR_ETH_MAX_RESPONSE_BYTES")
                    .required(false)
                    .value_parser(clap::value_parser!(std::num::NonZeroUsize)),
            )
            .arg(
                clap::arg!(--"cc3-url" <URL>)
                    .help("CC3 RPC url")
                    .long_help(
                        "CC3 RPC url. \
                        Used to listen to CC3 events and storage changes",
                    )
                    .env("ATTESTOR_CC3_URL")
                    .required(config_file.cc3.url.is_none())
                    .value_parser(clap::value_parser!(url::Url)),
            )
            .arg(
                clap::arg!(--"writeability")
                    .help("Enable USC write-ability message attestation")
                    .long_help(
                        "Enable USC write-ability message attestation. \
                        When set, the attestor watches the Creditcoin L1 Outbox for this chain_key \
                        and gossips ECDSA message votes on the existing p2p swarm. \
                        Uses the cc3 RPC endpoint and a configured attestor set (write_ability section)."
                    )
                    .env("ATTESTOR_WRITEABILITY")
                    .required(false)
                    .action(clap::ArgAction::SetTrue),
            )
            .arg(
                clap::arg!(--"expose-urls-in-logs")
                    .help("Expose full RPC urls in the logs")
                    .long_help(
                        "Expose full RPC urls in the logs. \
                        By default those are masked to avoid leaking API keys. \
                        Be careful not to use this option in any public environment such as github actions!"
                    )
                    .env("ATTESTOR_EXPOSE_URLS_IN_LOGS")
                    .action(clap::ArgAction::SetTrue)
            )
            .arg(
                clap::arg!(--"start-height" <HEIGHT>)
                    .help("Initial height from which the attestor starts producing attestations")
                    .long_help(
                        "Initial height from which the attestor starts producing attestations. \
                        If no starting height is specified, attestations will be generated from \
                        that chain's configured genesis block number instead"
                    )
                    .env("ATTESTOR_START_HEIGHT")
                    .required(false)
                    .value_parser(clap::value_parser!(attestor_primitives::Height)),
            )
            .arg(
                clap::arg!(--"attestation-interval" <INTERVAL>)
                    .help("Source chain block interval at which new attestations are produced")
                    .long_help(
                        "Source chain block interval at which attestations are produced. \
                        By default this value is fetched from on-chain storage, this options overrides it"
                    )
                    .env("ATTESTOR_ATTESTATION_INTERVAL")
                    .required(false)
                    .value_parser(clap::value_parser!(std::num::NonZero<attestor_primitives::Height>)),
            )
            .arg(
                clap::arg!(--logs <FOLDER> )
                    .help("Path to the logs folder")
                    .long_help(
                        "Path to the logs folder. Attestor logs will be saved there.",
                    )
                    .required(false)
                    .env("ATTESTOR_LOGS")
                    .value_parser(clap::value_parser!(std::path::PathBuf)),
            )
            .arg(
                clap::arg!(--config <FILE> )
                    .help("Path to the attestor config")
                    .long_help(
                        "Path to the attestor config, must point to a file in valid yaml syntax",
                    )
                    .required(false)
                    .default_value("./config.yaml")
                    .env("ATTESTOR_CONFIG")
                    .value_parser(clap::value_parser!(std::path::PathBuf)),
            )
    }

    fn from_matches(config_file: ConfigFile, matches: clap::ArgMatches) -> anyhow::Result<Self> {
        // ---------------------------------* Merge Configurations *-------------------------------

        let name = match matches.get_one::<String>("name") {
            Some(name) => name.to_string(),
            None => config_file
                .attestor
                .name
                .expect("Name is set either in config or by clap"),
        };

        let logs = match matches.get_one::<std::path::PathBuf>("logs") {
            Some(logs) => logs.clone(),
            None => config_file.attestor.logs,
        };

        let chain_key = match matches.get_one::<attestor_primitives::ChainKey>("chain-key") {
            Some(chain_key) => *chain_key,
            None => config_file
                .attestor
                .chain_key
                .expect("Chain key is set either in config or by clap"),
        };

        let secret = match matches.get_one::<attestor::secret::AttestorSecret>("secret") {
            Some(secret) => secret.clone(),
            None => match &config_file.attestor.secret {
                Some(s) => attestor::secret::AttestorSecret::from_str(s)
                    .map_err(|e| anyhow::anyhow!("invalid attestor secret in config file: {e}"))?,
                // Fail fast rather than fall back to a throwaway random identity. A random
                // identity is never in the elected set and its BLS key is never registered, so
                // the node would boot, sit in `Health::Starting` reporting healthy, and attest
                // nothing forever — a silent no-op that no probe catches. A production deploy
                // that forgot the secret must crash loudly, not pretend to work.
                None => anyhow::bail!(
                    "no attestor secret configured — set --secret / ATTESTOR_SECRET or the \
                     `attestor.secret` config field (a random identity would silently never attest)"
                ),
            },
        };

        let api_port = matches
            .get_one::<u16>("api-port")
            .cloned()
            .or(config_file.api.port)
            .unwrap_or(common::constants::DEFAULT_API_PORT);

        let boot_nodes = matches
            .get_many::<libp2p::Multiaddr>("boot-nodes")
            .map(|vals| vals.cloned().collect::<Vec<_>>())
            .or(config_file.p2p.boot_nodes)
            .unwrap_or_default();

        let public_addr = matches
            .get_one::<String>("public-addr")
            .cloned()
            .or(config_file.attestor.public_addr);

        let p2p_secret = matches
            .get_one::<String>("p2p-secret")
            .map(String::as_str)
            .or(config_file.p2p.secret.as_deref())
            .map(attestor::secret::AttestorSecret::from_str)
            .transpose()?;
        let rotate_peer_key = matches.get_flag("rotate-peer-key");
        let register_peer_key_only = matches.get_flag("register-peer-key-only");

        let reserved_peers = matches
            .get_many::<libp2p::PeerId>("reserved-peers")
            .map(|vals| vals.copied().collect::<Vec<_>>())
            .or(config_file.p2p.reserved_peers)
            .unwrap_or_default();

        let p2p_port = matches
            .get_one::<u16>("p2p-port")
            .copied()
            .or(config_file.p2p.port)
            .unwrap_or(common::constants::DEFAULT_P2P_PORT);

        let expose_url = matches.get_flag("expose-urls-in-logs");

        let eth_url_raw = matches
            .get_one::<url::Url>("eth-url")
            .cloned()
            .or(config_file.eth.url);
        let mode = if register_peer_key_only {
            RunMode::RegisterPeerKeyOnly
        } else {
            let url = eth_url_raw.clone().ok_or_else(|| {
                anyhow::anyhow!(
                    "--eth-url / ATTESTOR_ETH_URL / eth.url is required when running the attestor"
                )
            })?;
            let eth_url = if expose_url {
                attestor::secret::RpcSecret::new_exposed(url)
            } else {
                attestor::secret::RpcSecret::new_opaque(url)
            };
            RunMode::Attest { eth_url }
        };

        let eth_chain_family = matches
            .get_one::<eth::ChainFamily>("eth-chain-family")
            .copied()
            .or(config_file.eth.chain_family);

        let eth_rps = matches
            .get_one::<std::num::NonZeroU32>("eth-rps")
            .copied()
            .or(config_file.eth.rps);

        let eth_max_concurrency = matches
            .get_one::<std::num::NonZeroUsize>("eth-max-concurrency")
            .copied()
            .or(config_file.eth.max_concurrency);
        let eth_head_poll_secs = matches
            .get_one::<std::num::NonZeroU64>("eth-head-poll-secs")
            .copied()
            .or(config_file.eth.head_poll_secs);
        let eth_block_fetch_timeout_secs = matches
            .get_one::<std::num::NonZeroU64>("eth-block-fetch-timeout-secs")
            .copied()
            .or(config_file.eth.block_fetch_timeout_secs);

        let limit = |arg: &str, file: Option<std::num::NonZeroUsize>, default: usize| {
            matches
                .get_one::<std::num::NonZeroUsize>(arg)
                .copied()
                .or(file)
                .map_or(default, std::num::NonZeroUsize::get)
        };
        let defaults = eth::BlockLimits::default();
        let eth_block_limits = eth::BlockLimits {
            max_transactions: limit(
                "eth-max-block-transactions",
                config_file.eth.max_block_transactions,
                defaults.max_transactions,
            ),
            max_logs: limit(
                "eth-max-block-logs",
                config_file.eth.max_block_logs,
                defaults.max_logs,
            ),
            max_response_bytes: limit(
                "eth-max-response-bytes",
                config_file.eth.max_response_bytes,
                defaults.max_response_bytes,
            ),
        };

        let cc3_url_raw = match matches.get_one::<url::Url>("cc3-url") {
            Some(url) => url.clone(),
            None => config_file
                .cc3
                .url
                .expect("CC3 url is set either in config or by clap"),
        };
        let cc3_url = if expose_url {
            attestor::secret::RpcSecret::new_exposed(cc3_url_raw.clone())
        } else {
            attestor::secret::RpcSecret::new_opaque(cc3_url_raw.clone())
        };

        let start_height = matches
            .get_one::<attestor_primitives::Height>("start-height")
            .cloned()
            .or(config_file.attestation.start_height);

        let attestation_interval = matches
            .get_one::<std::num::NonZero<attestor_primitives::Height>>("attestation-interval")
            .cloned()
            .or(config_file.attestation.interval);

        let no_mdns = matches.get_flag("no-mdns") || config_file.p2p.no_mdns;

        // Registration-only runs never start the write-ability task and may omit the eth url.
        let write_ability = match (&mode, &eth_url_raw) {
            (RunMode::Attest { .. }, Some(eth_url)) => Self::build_write_ability(
                &matches,
                config_file.write_ability,
                chain_key,
                &cc3_url_raw,
                eth_url,
            )?,
            _ => attestor::tasks::write_ability::Config::disabled(),
        };

        Ok(Config {
            name,
            logs,
            chain_key,
            secret,
            p2p_secret,
            rotate_peer_key,
            mode,
            boot_nodes,
            reserved_peers,
            public_addr,
            api_port,
            p2p_port,
            eth_chain_family,
            eth_rps,
            eth_max_concurrency,
            eth_head_poll_secs,
            eth_block_fetch_timeout_secs,
            eth_block_limits,
            cc3_url,
            start_height,
            attestation_interval,
            no_mdns,
            write_ability,
        })
    }

    /// Assemble the write-ability config from the `--writeability` flag and the `write_ability:`
    /// config-file section, reusing already-resolved top-level config to avoid redundant and
    /// error-prone duplication: the Creditcoin EVM RPC endpoint is derived from the top-level
    /// `cc3` url, and the `bytes32` write-ability chain key from the top-level `chain_key`. Outbox
    /// addresses are not configurable — they are resolved on-chain from `chain_key` at runtime.
    fn build_write_ability(
        matches: &clap::ArgMatches,
        file: ConfigFileWriteAbility,
        chain_key: attestor_primitives::ChainKey,
        cc3_url: &url::Url,
        eth_url: &url::Url,
    ) -> anyhow::Result<attestor::tasks::write_ability::Config> {
        use attestor::tasks::write_ability::{config, Config as WaConfig};

        let enabled = matches.get_flag("writeability") || file.enabled;

        let cfg = WaConfig {
            enabled,
            cc3_eth_rpc_url: Some(cc3_url.clone()),
            // The destination chain (where the Inbox + EOAValidator live) is the same chain this
            // attestor set attests block heights for — its `eth` URL. Used to read the on-chain
            // attestor set, threshold and message-vote domain from the validator.
            destination_eth_rpc_url: Some(eth_url.clone()),
            destination_confirm_rpc_url: file.destination_confirm_rpc_url,
            write_ability_chain_key: chain_key,
            block_confirmation_depth: file
                .block_confirmation_depth
                .unwrap_or(config::DEFAULT_BLOCK_CONFIRMATION_DEPTH),
            start_block: file.start_block,
            state_dir: file
                .state_dir
                .unwrap_or_else(|| config::DEFAULT_STATE_DIR.into()),
            max_tracked_messages: file
                .max_tracked_messages
                .unwrap_or(config::DEFAULT_MAX_TRACKED_MESSAGES),
            vote_ttl: file
                .vote_ttl_secs
                .map_or(config::DEFAULT_VOTE_TTL, std::time::Duration::from_secs),
            vote_validator: file.validator_address,
            destination_inbox: file.inbox_address,
            destination_chain_id: file.destination_chain_id,
        };

        // Fail the boot on a config that would silently weaken safety or prevent quorum, rather
        // than coming up subtly mis-secured (audit P2-7).
        cfg.validate()
            .map_err(|e| anyhow::anyhow!("invalid write_ability config: {e}"))?;

        Ok(cfg)
    }
}

// ---------------------------------------- [ Main loop ] -------------------------------------- //

/// Tracing filter that suppresses alloy's hourly `RPC::DEADLINE_EXCEEDED` close-frame ERROR.
///
/// The upstream ETH WS provider (Google Cloud RPC / Alchemy / similar) enforces a hard 1-hour
/// session lifetime and emits `CloseFrame { reason: "...DEADLINE_EXCEEDED..." }` on expiry.
/// Alloy reconnects internally within sub-second; the next attestation production fires on its
/// normal cadence, so the ERROR line is pure dashboard noise. Other close-frame variants
/// (e.g. `generic::unavailable` from a transient backend hiccup) stay visible — those *do*
/// indicate something worth knowing about.
#[derive(Clone, Copy)]
struct SuppressAlloyDeadlineExceeded;

impl<S> tracing_subscriber::layer::Filter<S> for SuppressAlloyDeadlineExceeded {
    fn enabled(
        &self,
        _: &tracing::Metadata<'_>,
        _: &tracing_subscriber::layer::Context<'_, S>,
    ) -> bool {
        true
    }

    fn event_enabled(
        &self,
        event: &tracing::Event<'_>,
        _: &tracing_subscriber::layer::Context<'_, S>,
    ) -> bool {
        if !event.metadata().target().starts_with("alloy_transport_ws") {
            return true;
        }
        struct V {
            matched: bool,
        }
        impl tracing::field::Visit for V {
            fn record_debug(&mut self, _: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                if !self.matched && format!("{value:?}").contains("DEADLINE_EXCEEDED") {
                    self.matched = true;
                }
            }
            fn record_str(&mut self, _: &tracing::field::Field, value: &str) {
                if !self.matched && value.contains("DEADLINE_EXCEEDED") {
                    self.matched = true;
                }
            }
        }
        let mut v = V { matched: false };
        event.record(&mut v);
        !v.matched
    }
}

/// Hourly JSON log files kept in the log directory: two days.
const LOG_FILES_KEPT: usize = 48;

#[tokio::main()]
async fn main() -> anyhow::Result<()> {
    use tracing_subscriber::filter::FilterExt as _;
    use tracing_subscriber::layer::SubscriberExt as _;
    use tracing_subscriber::util::SubscriberInitExt as _;
    use tracing_subscriber::Layer as _;

    // ------------------------------------* User-facing logs *------------------------------------

    // If the user has set a RUST_LOG env variable, we use that as the default filter.
    // Otherwise, we default to info for our own crate and warnings for alloy and subxt.
    let filter_env = std::env::var("RUST_LOG")
        .ok()
        .filter(|v| !v.is_empty())
        .map(|_| tracing_subscriber::EnvFilter::from_default_env())
        .unwrap_or_else(|| {
            tracing_subscriber::EnvFilter::new(
                "attestor=info,\
                attestor_pool=info,\
                stream_attestation=info,\
                stream_eth=info,\
                stream_cc3=info,\
                cc_client=info,\
                alloy=warn,\
                subxt=warn",
            )
        });

    // `max_level_hint()` is `None` for some filter directives; treat "no hint" as not-debug
    // rather than panicking the process at startup before logging is even initialized.
    let is_max_level_debug =
        filter_env.max_level_hint() == Some(tracing::level_filters::LevelFilter::DEBUG);
    let fmt = tracing_subscriber::fmt::layer()
        .with_target(true)
        .with_file(is_max_level_debug)
        .with_line_number(is_max_level_debug)
        .with_thread_ids(true)
        .with_filter(filter_env.and(SuppressAlloyDeadlineExceeded));

    let args = Config::parse()?;

    // -------------------------------------* Dev-facing logs *------------------------------------

    let filter_logs = tracing_subscriber::filter::Targets::new()
        .with_default(tracing_subscriber::filter::LevelFilter::OFF)
        .with_target("attestor", tracing::Level::TRACE)
        .with_target("stream_attestation", tracing::Level::TRACE)
        .with_target("attestor_pool", tracing::Level::TRACE)
        .with_target("stream_eth", tracing::Level::TRACE)
        .with_target("stream_cc3", tracing::Level::TRACE)
        .with_target("cc_client", tracing::Level::TRACE)
        .with_target("alloy", tracing::Level::WARN)
        .with_target("subxt", tracing::Level::DEBUG);
    // Hourly files, capped: the file layer records at TRACE, so an uncapped directory grows
    // without bound.
    let appender = tracing_appender::rolling::RollingFileAppender::builder()
        .rotation(tracing_appender::rolling::Rotation::HOURLY)
        .filename_prefix(format!("attestor-{}.json", args.name))
        .max_log_files(LOG_FILES_KEPT)
        .build(&args.logs)
        .map_err(|e| anyhow::anyhow!("cannot open the log directory {:?}: {e}", args.logs))?;
    let (appender, _guard) = tracing_appender::non_blocking(appender);
    let logfile = tracing_subscriber::fmt::layer()
        .json()
        .with_target(true)
        .with_file(true)
        .with_line_number(true)
        .with_writer(appender)
        .with_filter(filter_logs.and(SuppressAlloyDeadlineExceeded));

    let _ = tracing_subscriber::registry()
        .with(fmt)
        .with(logfile)
        .try_init();

    // --------------------------------------* Configuration *-------------------------------------

    // Before any Eth client is built: connections take the reply cap when they are dialled.
    eth::set_block_limits(args.eth_block_limits).map_err(|set| {
        anyhow::anyhow!("source block limits were already fixed at {set:?} before startup")
    })?;
    if args.eth_block_limits != eth::BlockLimits::default() {
        tracing::warn!(
            limits = ?args.eth_block_limits,
            "📦 source block limits changed from the defaults"
        );
    }

    let eth_url = match args.mode {
        RunMode::Attest { eth_url } => eth_url,
        RunMode::RegisterPeerKeyOnly => {
            let registration = async {
                let secret = args.secret.to_secret_uri_string();
                let controller = cc_client::signer::CC3Signer::new(secret.as_str())?.account_id();
                let keypair = attestor::peer_registry::networking_keypair(
                    args.p2p_secret.as_ref().unwrap_or(&args.secret),
                )?;
                let cc3 = std::sync::Arc::new(
                    cc_client::Client::new(args.cc3_url.as_ref().as_ref(), secret.as_str()).await?,
                );
                attestor::startup::reconcile_metadata(&cc3).await?;
                attestor::peer_registry::ensure_registered(
                    &cc3,
                    &tokio_util::sync::CancellationToken::new(),
                    args.chain_key,
                    &controller,
                    &keypair,
                    args.rotate_peer_key,
                )
                .await?;
                tracing::info!(%controller, peer_id = %keypair.public().to_peer_id(), "networking key finalized; registration-only mode complete");
                Ok::<_, anyhow::Error>(())
            };
            return tokio::select! {
                result = registration => result,
                _ = tokio::signal::ctrl_c() => Ok(()),
            };
        }
    };

    let config = attestor::ConfigBuilder::new()
        .with_name(args.name)
        .with_chain_key(args.chain_key)
        .with_p2p_secret(args.p2p_secret)
        .with_rotate_peer_key(args.rotate_peer_key)
        .with_stream(
            attestor::secret::ConfigBuilder::new()
                .with_url_eth(eth_url)
                .with_eth_chain_family(args.eth_chain_family)
                .with_url_cc3(args.cc3_url)
                .with_secret(args.secret)
                .with_eth_rps(args.eth_rps)
                .with_eth_max_concurrency(
                    args.eth_max_concurrency
                        .unwrap_or(common::constants::MAX_CONCURRENT_RPC_CALLS),
                )
                .with_eth_head_poll_interval(
                    args.eth_head_poll_secs
                        .map(|s| std::time::Duration::from_secs(s.get()))
                        .unwrap_or(stream::eth::roots::DEFAULT_HEAD_POLL_INTERVAL),
                )
                .with_eth_block_fetch_timeout(
                    args.eth_block_fetch_timeout_secs
                        .map(|s| std::time::Duration::from_secs(s.get()))
                        .unwrap_or(eth::DEFAULT_BLOCK_FETCH_TIMEOUT),
                )
                .build(),
        )
        .with_p2p(
            attestor::tasks::p2p::ConfigBuilder::new()
                .with_boot_nodes(args.boot_nodes)
                .with_reserved_peers(args.reserved_peers)
                .with_public_addr(args.public_addr)
                .with_port(args.p2p_port)
                .with_no_mdns(args.no_mdns),
        )
        .with_attestation(
            attestor::attestation::ConfigBuilder::new()
                .with_attestation_interval(args.attestation_interval)
                .with_start_height(args.start_height)
                .build(),
        )
        .with_api(
            attestor::tasks::api::ConfigBuilder::new()
                .with_port(args.api_port)
                .build(),
        )
        .with_write_ability(args.write_ability)
        .build();

    // ----------------------------------------* Main loop *---------------------------------------

    attestor::Attestor::new(config).run().await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_is_optional_and_cli_overrides_yaml() {
        for yaml_family in [
            "",
            "  chain_family: null",
            "  chain_family: ethereum",
            "  chain_family: op-stack",
        ] {
            for cli_family in [None, Some("ethereum"), Some("op-stack")] {
                let yaml = format!(
                    "attestor:\n  name: test\n  chain_key: 2\n  secret: '0x{}'\neth:\n  url: ws://localhost:8545\n{}\ncc3:\n  url: ws://localhost:9944\n",
                    "11".repeat(32), yaml_family,
                );
                let file: ConfigFile = serde_yaml::from_str(&yaml).unwrap();
                let expected = cli_family
                    .map(|v| v.parse().unwrap())
                    .or(file.eth.chain_family);
                let mut args = vec!["attestor"];
                if let Some(family) = cli_family {
                    args.extend(["--eth-chain-family", family]);
                }
                let matches = Config::command(&file).try_get_matches_from(args).unwrap();
                let config = Config::from_matches(file, matches).unwrap();
                assert_eq!(config.eth_chain_family, expected);
            }
        }
        let omitted: ConfigFile = serde_yaml::from_str("{}").unwrap();
        assert_eq!(omitted.eth.chain_family, None);
        assert!(serde_yaml::from_str::<ConfigFile>("eth: {chain_family: unsupported}").is_err());
    }

    #[test]
    fn reserved_peer_ids_are_read_from_yaml() {
        let peer = libp2p::PeerId::random();
        let config: ConfigFile =
            serde_yaml::from_str(&format!("p2p:\n  reserved_peers:\n    - {peer}\n")).unwrap();
        assert_eq!(config.p2p.reserved_peers, Some(vec![peer]));
    }

    #[test]
    fn malformed_reserved_peer_id_is_rejected() {
        assert!(serde_yaml::from_str::<ConfigFile>(
            "p2p:\n  reserved_peers:\n    - not-a-peer-id\n"
        )
        .is_err());
    }
}
