// governed-by: ADR-0003
// governed-by: ADR-0017 (project-root canonicalization)
// governed-by: ADR-0036 (serve-side wake sidecar)
#![forbid(unsafe_code)]

use std::sync::Arc;

use anyhow::Context;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, ErrorData, Implementation, InitializeResult,
    ListResourceTemplatesResult, ListResourcesResult, ListToolsResult, PaginatedRequestParams,
    ProtocolVersion, ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult, Resource,
    ResourceContents, ResourceTemplate, ResourceUpdatedNotification,
    ResourceUpdatedNotificationParam, ServerCapabilities, ServerConfig, SubscriptionFilter, Tool,
};
use rmcp::service::{RequestContext, RoleServer, SubscriptionContext};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ServerHandler, ServiceExt};
use toron_core::bus::Bus;
use toron_core::bus::in_process::InProcessBusConfig;
use toron_core::bus::presence::{DEFAULT_PRESENCE_TTL, PresenceBroker, spool_path};
use toron_core::mailbox::{Mailbox, UnwrappedMail};

use crate::resources::{
    concrete_resources, notification_resource_uri, read_resource_value, resource_templates,
    resource_uri_supported,
};
use crate::tools::ToolServer;
use crate::workflow_host::WorkflowHost;

/// MCP server for toron.
///
/// Holds an `Arc<dyn Bus>` (toron-core) that backs data resources and the
/// SEP-2575 subscription push, plus the [`ToolServer`] exposing the 38
/// AM-Rust parity tools (bd-led.7.2).
#[derive(Clone, Default)]
pub struct ToronServer {
    bus: Option<Arc<dyn Bus>>,
    tools: Option<ToolServer>,
    presence: Option<PresenceBroker>,
    events: Option<Arc<dyn toron_core::events::store::SubscriptionStore>>,
    /// bd-2ghz8: hashed signal links for count-only hooks.
    signal_links: Option<Arc<dyn toron_core::events::signal::SignalStore>>,
    /// stdio cannot authenticate a pin, so it must not advertise events.
    stdio: bool,
}

impl std::fmt::Debug for ToronServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToronServer")
            .field("bus", &self.bus.is_some())
            .field("tools", &self.tools.is_some())
            .field("presence", &self.presence.is_some())
            .field("events", &self.events.is_some())
            .finish()
    }
}

fn presence_ttl() -> std::time::Duration {
    std::env::var("TORON_PRESENCE_TTL_SECS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .map(std::time::Duration::from_secs)
        .unwrap_or(DEFAULT_PRESENCE_TTL)
}

fn start_presence(mailbox: &Mailbox) -> PresenceBroker {
    let root = toron_core::config::mailbox_root(mailbox.data_dir());
    PresenceBroker::start_with_spool(
        mailbox.bus().clone(),
        presence_ttl(),
        Some(spool_path(&root)),
    )
}

impl ToronServer {
    /// Create a new toron MCP server.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mark the transport as stdio. ADR-0039 does not make stdio the operator:
    /// its 2026-11-21 status line calls it a LOCAL proxy per seat, so no pin
    /// token can be proven and the events extension stays unadvertised.
    pub fn with_stdio(mut self, stdio: bool) -> Self {
        self.stdio = stdio;
        self
    }

    /// Attach the in-process bus used to back data resources + subscriptions.
    /// Also wires a mailbox over the same bus so the 38 tools are served.
    pub fn with_bus(mut self, bus: Arc<dyn Bus>) -> Self {
        let data_dir = std::env::temp_dir().join("toron-mcp-demo");
        let mailbox = Mailbox::new(bus.clone(), data_dir, None);
        let mailbox = match toron_plane::LivePanePlane::connect_default() {
            Ok(live) => mailbox.with_plane(std::sync::Arc::new(live)),
            Err(_) => mailbox,
        };
        self.presence = Some(start_presence(&mailbox));
        self.bus = Some(bus);
        self.tools = Some(ToolServer::new(Arc::new(mailbox)));
        self
    }

    /// Attach a fully-wired mailbox (bus + index pool) backing the tool
    /// surface. The bus is shared so resource/subscription features work too.
    pub fn with_mailbox(mut self, mailbox: Mailbox) -> Self {
        self.presence = Some(start_presence(&mailbox));
        self.bus = Some(mailbox.bus().clone());
        if let Some(pool) = mailbox.index_pool() {
            self.events = Some(Arc::new(
                toron_core::events::store::SqliteSubscriptionStore::new(pool.clone()),
            ));
        }
        self.tools = Some(ToolServer::new(Arc::new(mailbox)));
        self
    }

    /// The live presence broker for this host. The broker folds kind-20001
    /// off the bus together with the cross-process spool, so a heartbeat
    /// written by the CLI is visible to the daemon (and vice versa).
    pub const fn presence(&self) -> Option<&PresenceBroker> {
        self.presence.as_ref()
    }

    /// The attached bus, if any.
    pub fn bus(&self) -> Option<&Arc<dyn Bus>> {
        self.bus.as_ref()
    }

    /// The attached tool surface, if any.
    pub const fn tools(&self) -> Option<&ToolServer> {
        self.tools.as_ref()
    }

    /// Server capabilities advertised via `initialize`/`discover`.
    ///
    /// Logging is deliberately NOT advertised: SEP-2577 deprecates it and
    /// the server never emits log notifications.
    pub fn capabilities() -> ServerCapabilities {
        Self::capabilities_for_transport(false)
    }

    /// HTTP advertises events; stdio does not, because it cannot authenticate
    /// a pin (ADR-0039 status log, 2026-11-21: local per-seat proxy only).
    pub fn capabilities_for_transport(stdio: bool) -> ServerCapabilities {
        let mut caps = ServerCapabilities::builder()
            .enable_tools()
            .enable_resources()
            .enable_resources_subscribe()
            .enable_tool_list_changed()
            .build();
        let mut extensions = std::collections::BTreeMap::from([(
            crate::events::signal_http::SIGNAL_EXTENSION.to_string(),
            serde_json::Map::new(),
        )]);
        if !stdio {
            let events = serde_json::json!({"listChanged": false});
            extensions.insert(
                crate::events::EVENTS_EXTENSION.to_string(),
                events.as_object().expect("an object").clone(),
            );
        }
        caps.extensions = Some(extensions);
        caps
    }
}

/// bd-9te8e: negotiate DOWN instead of refusing older clients. Newest first
/// so a client that understands 2026-07-28 still lands on it.
pub const SUPPORTED_PROTOCOL_VERSIONS: &[ProtocolVersion] = &[
    ProtocolVersion::V_2026_07_28,
    ProtocolVersion::V_2025_11_25,
    ProtocolVersion::V_2025_06_18,
    ProtocolVersion::V_2025_03_26,
    ProtocolVersion::V_2024_11_05,
];

/// Typed fallback for `events/*` and `signal/*` on an older negotiated
/// session: the seat must know to use the doorbell instead of guessing at a
/// protocol error.
pub const EVENTS_NEED_NEW_PROTOCOL: &str =
    "events require MCP protocol 2026-07-28; use the doorbell fallback";

fn events_version_error(
    method: &str,
    version: Option<ProtocolVersion>,
    missing_meta: &[&'static str],
) -> Option<rmcp::ErrorData> {
    if version != Some(ProtocolVersion::V_2026_07_28) {
        return Some(rmcp::ErrorData::new(
            rmcp::model::ErrorCode::INVALID_PARAMS,
            EVENTS_NEED_NEW_PROTOCOL,
            None,
        ));
    }
    if !missing_meta.is_empty() {
        return Some(rmcp::ErrorData::new(
            rmcp::model::ErrorCode::INVALID_PARAMS,
            format!(
                "missing required protocol metadata: {}",
                missing_meta.join(", ")
            ),
            None,
        ));
    }
    let _ = method;
    None
}

impl ServerHandler for ToronServer {
    /// bd-9te8e: advertise every version rmcp knows, newest first.
    fn supported_protocol_versions(&self) -> std::borrow::Cow<'static, [ProtocolVersion]> {
        std::borrow::Cow::Borrowed(SUPPORTED_PROTOCOL_VERSIONS)
    }

    fn get_info(&self) -> ServerConfig {
        InitializeResult::new(Self::capabilities_for_transport(self.stdio))
            .with_protocol_version(ProtocolVersion::V_2026_07_28)
            .with_server_info(Implementation::new("toron", env!("CARGO_PKG_VERSION")))
    }

    /// ADR-0039 U1: `events/*` are protocol methods, never tools.
    fn on_custom_request(
        &self,
        request: rmcp::model::CustomRequest,
        context: RequestContext<RoleServer>,
    ) -> impl std::future::Future<Output = Result<rmcp::model::CustomResult, rmcp::ErrorData>>
    + rmcp::service::MaybeSendFuture
    + '_ {
        let method = request.method.clone();
        let negotiated = context.protocol_version();
        let missing_meta = negotiated
            .as_ref()
            .map(|version| context.meta.missing_required_keys(version))
            .unwrap_or_default();
        let params = request.params.clone();
        let events = self.events.clone();
        let signal_links = self.signal_links.clone();
        let authorization = context
            .extensions
            .get::<axum::http::request::Parts>()
            .or_else(|| request.extensions.get::<axum::http::request::Parts>())
            .and_then(|parts| parts.headers.get(axum::http::header::AUTHORIZATION))
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        async move {
            if (method.starts_with("events/") || method.starts_with("signal/"))
                && let Some(err) = events_version_error(&method, negotiated, &missing_meta)
            {
                return Err(err);
            }
            if method.starts_with("signal/") {
                if !crate::events::client_declares(
                    params.as_ref(),
                    crate::events::signal_http::SIGNAL_EXTENSION,
                ) {
                    return Err(rmcp::ErrorData::new(
                        rmcp::model::ErrorCode::METHOD_NOT_FOUND,
                        method,
                        None,
                    ));
                }
                let links = signal_links.unwrap_or_else(|| {
                    Arc::new(toron_core::events::signal::FileSignalStore::at_root(
                        &toron_core::config::ToronPaths::resolve().root,
                    )) as Arc<dyn toron_core::events::signal::SignalStore>
                });
                let principal = crate::events::authorize(authorization.as_deref())?;
                let now_us = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_micros() as i64)
                    .unwrap_or(0);
                return crate::events::signal_http::route_signal(
                    &method,
                    principal.name(),
                    links.as_ref(),
                    now_us,
                )
                .unwrap_or_else(|| {
                    Err(rmcp::ErrorData::new(
                        rmcp::model::ErrorCode::METHOD_NOT_FOUND,
                        method,
                        None,
                    ))
                });
            }
            if method.starts_with("events/")
                && !crate::events::client_declares(params.as_ref(), crate::events::EVENTS_EXTENSION)
            {
                return Err(rmcp::ErrorData::new(
                    rmcp::model::ErrorCode::METHOD_NOT_FOUND,
                    method,
                    None,
                ));
            }
            if !method.starts_with("events/") {
                return Err(rmcp::ErrorData::new(
                    rmcp::model::ErrorCode::METHOD_NOT_FOUND,
                    method,
                    None,
                ));
            }
            let principal = crate::events::authorize(authorization.as_deref())?;
            let now_us = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_micros() as i64)
                .unwrap_or(0);
            crate::events::route_events(
                &method,
                params.as_ref(),
                &principal,
                events.as_deref(),
                now_us,
            )
            .await
            .unwrap_or_else(|| {
                Err(rmcp::ErrorData::new(
                    rmcp::model::ErrorCode::METHOD_NOT_FOUND,
                    method,
                    None,
                ))
            })
        }
    }

    /// The 38 AM-Rust parity tools (bd-led.7.2), delegated to `ToolServer`.
    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        match &self.tools {
            Some(tools) => tools.list_tools(request, context).await,
            None => Ok(ListToolsResult::default()),
        }
    }

    /// Tool dispatch, delegated to `ToolServer`.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(tools) = &self.tools else {
            return Err(ErrorData::method_not_found::<
                rmcp::model::CallToolRequestMethod,
            >());
        };
        // Architecture step 3: a seat's token acts only as that seat.
        let authorization = context
            .extensions
            .get::<axum::http::request::Parts>()
            .and_then(|parts| crate::seat_gate::bearer(&parts.headers));
        let unauthorized =
            |e: String| ErrorData::new(rmcp::model::ErrorCode::INVALID_PARAMS, e, None);
        let principal =
            crate::seat_gate::principal(authorization.as_deref()).map_err(unauthorized)?;
        let args = serde_json::Value::Object(request.arguments.clone().unwrap_or_default());
        crate::seat_gate::admit(principal.as_ref(), &request.name, &args, &**tools.mailbox())
            .await
            .map_err(unauthorized)?;
        tools.call_tool(request, context).await
    }

    /// Tool definition lookup, delegated to `ToolServer`.
    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.tools.as_ref().and_then(|tools| tools.get_tool(name))
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        let resources: Vec<Resource> = concrete_resources()
            .map(|(name, uri, desc)| {
                Resource::new(uri.to_string(), name.to_string())
                    .with_title(name.to_string())
                    .with_description(desc.to_string())
                    .with_mime_type("application/json")
            })
            .collect();
        Ok(ListResourcesResult::with_all_items(resources))
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        let templates: Vec<ResourceTemplate> = resource_templates()
            .map(|(name, uri, desc)| {
                ResourceTemplate::new(uri.to_string(), name.to_string())
                    .with_title(name.to_string())
                    .with_description(desc.to_string())
                    .with_mime_type("application/json")
            })
            .collect();
        Ok(ListResourceTemplatesResult::with_all_items(templates))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        let uri = request.uri.as_str();
        let value = if let Some(mb) = self.tools.as_ref().map(super::tools::ToolServer::mailbox) {
            crate::resources::project_resource_value(mb, uri)
                .await
                .or_else(|| read_resource_value(uri))
        } else {
            read_resource_value(uri)
        };
        match value {
            Some(value) => {
                let text = serde_json::to_string_pretty(&value).map_err(|e| {
                    ErrorData::internal_error(format!("serialize resource: {e}"), None)
                })?;
                let contents = ResourceContents::text(text, uri).with_mime_type("application/json");
                Ok(ReadResourceResponse::Complete(ReadResourceResult::new(
                    vec![contents],
                )))
            }
            None => Err(ErrorData::invalid_params(
                format!("resource not found: {uri}"),
                None,
            )),
        }
    }

    /// Accept subscriptions for resource updates + tool_list_changed.
    fn accepted_subscription_filter(
        &self,
        requested: &SubscriptionFilter,
    ) -> Option<SubscriptionFilter> {
        let mut accepted = SubscriptionFilter::builder().tools_list_changed();
        if let Some(uris) = &requested.resource_subscriptions {
            let keep: Vec<String> = uris
                .iter()
                .filter(|u| resource_uri_supported(u))
                .cloned()
                .collect();
            if !keep.is_empty() {
                accepted = accepted.resource_subscriptions(keep);
            }
        }
        Some(accepted.build())
    }

    /// Wire the bus to the subscription sink: push matching events <50ms.
    async fn listen(&self, context: SubscriptionContext) -> Result<(), ErrorData> {
        let Some(bus) = self.bus() else {
            context.cancelled().await;
            return Ok(());
        };
        let mut sub = bus
            .subscribe(toron_core::bus::Filter::new())
            .await
            .map_err(|e| ErrorData::internal_error(format!("bus subscribe: {e}"), None))?;
        loop {
            tokio::select! {
                _ = context.cancelled() => return Ok(()),
                ev = sub.next() => {
                    let Some(ev) = ev else { return Ok(()) };
                    if let toron_core::bus::SubscriptionEvent::Event(event) = ev {
                        let uri = notification_resource_uri(&event);
                        let notification =
                            ResourceUpdatedNotification::new(ResourceUpdatedNotificationParam::new(uri));
                        if context.sink().send(notification.into()).await.is_err() {
                            return Ok(());
                        }
                    }
                }
            }
        }
    }
}

/// Build the mailbox for MCP serve / robot CLI (ADR-0007 R2).
///
/// **Production (default):** durable root from [`toron_core::config::ToronPaths`]
/// (`TORON_DATA_DIR` → `TORON_MCP_DATA_DIR` → `$XDG_DATA_HOME/toron`).
/// Index SQLite lives at `{root}/index.sqlite`; project roots under
/// `{root}/projects/<slug>/`; operator key `{root}/operator/operator.ncryptsec`,
/// mode 0600 when present (ADR-0007 D3).
///
/// **Demo / test isolation:** `TORON_DEMO=1` → unique temp dir per call
/// (bounds KDF scan); `TORON_MCP_DATA_DIR` → a caller-provided shared dir
/// (cli_robot cross-process tests set it so both processes see one root).
///
/// R2.0 KDF cache still bounds warm rebuilds inside a process.
pub async fn demo_mailbox() -> anyhow::Result<Mailbox> {
    build_mailbox(None, false).await
}

/// [`demo_mailbox`] for a one-shot command: refused while toron serve owns
/// the store, with the address to use instead. toron serve is the only
/// writer of its store.
pub async fn command_mailbox() -> anyhow::Result<Mailbox> {
    build_mailbox(None, true).await
}

/// [`demo_mailbox`] plus the ADR-0007 R3 post-unwrap trigger channel.
///
/// The serve paths use this variant: the `tx` half is attached via
/// [`Mailbox::with_trigger_tx`] so every successfully-projected gift-wrap
/// notifies the channel; the `rx` half feeds
/// [`WorkflowHost::spawn_mail_trigger_loop`] (F1 `message_posted`).
pub async fn demo_mailbox_with_trigger()
-> anyhow::Result<(Mailbox, tokio::sync::mpsc::UnboundedReceiver<UnwrappedMail>)> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let mailbox = build_mailbox(Some(tx), false).await?;
    Ok((mailbox, rx))
}

/// ADR-0036 Spec 2 (bd-ewsi): the serving process IS the wake sidecar —
/// one held `subscribe_trusted` fans bus events over `wake.sock` at the
/// path [`toron_core::config::state_dir`] derives for EVERYONE (toron-cli
/// slice B, doorbell `discover_from`), so producer and consumers agree by
/// construction instead of by review.
///
/// Best-effort per Spec 2.5: a live peer on the socket (exotic layout —
/// two serves sharing one state dir) or a bind failure degrades LOUD
/// (`tracing::warn`) and serve continues; consumers already degrade loud
/// on an absent socket. The returned handle must be HELD for the serve's
/// lifetime — dropping it removes the socket file (RAII).
/// U3 producer: one trusted bus subscription for every event subscription,
/// plus the 60s expiry sweep. The returned handle must be held for the serve's
/// lifetime; dropping it aborts the dispatcher task.
async fn start_events_dispatcher(
    mailbox: &Mailbox,
) -> Option<toron_core::events::dispatcher::DispatcherHandle> {
    let pool = mailbox.index_pool()?.clone();
    let store: std::sync::Arc<dyn toron_core::events::store::SubscriptionStore> =
        std::sync::Arc::new(toron_core::events::store::SqliteSubscriptionStore::new(
            pool.clone(),
        ));
    let dispatcher = std::sync::Arc::new(
        toron_core::events::dispatcher::EventDispatcher::new(mailbox.bus().clone(), store)
            .with_tail(pool),
    );
    match dispatcher.start().await {
        Ok(handle) => {
            tracing::info!("events dispatcher started (one trusted bus subscription)");
            Some(handle)
        }
        Err(e) => {
            tracing::warn!("events dispatcher not started: {e}");
            None
        }
    }
}

/// bd-uak1x: the webhook delivery half of the daemon. Built ONCE at startup
/// over the real effect journal; pending retries are re-folded from the journal
/// plus the subscription store at boot, and timers ride the daemon clock. The
/// egress port is injectable so a test can boot this exact production function
/// with a fake HTTP endpoint. The returned handle must be held for the serve's
/// lifetime; dropping it aborts the delivery task.
pub async fn start_webhook_dispatcher<P>(
    mailbox: &Mailbox,
    port: P,
    policy: toron_core::bus::egress::EgressPolicy,
) -> Option<tokio::task::JoinHandle<()>>
where
    P: crate::events::webhook_delivery::EgressPort + 'static,
{
    use crate::events::webhook_delivery::{PostSpecOwned, WebhookDispatcher};

    let pool = mailbox.index_pool()?.clone();
    let store: std::sync::Arc<dyn toron_core::events::store::SubscriptionStore> =
        std::sync::Arc::new(toron_core::events::store::SqliteSubscriptionStore::new(
            pool,
        ));
    let journal_path = toron_core::config::state_dir().join("webhook-journal.jsonl");
    let rows: Vec<String> = std::fs::read_to_string(&journal_path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    // The subscription store keeps only args_hash (never the URL), so the
    // subscribe route writes one spec row per webhook at creation; boot
    // re-reads it to reconstruct pending deliveries.
    let mut specs: Vec<(String, PostSpecOwned)> = Vec::new();
    let spec_path = toron_core::config::state_dir().join("webhook-specs.jsonl");
    if let Ok(body) = std::fs::read_to_string(&spec_path) {
        for line in body.lines() {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
                continue;
            };
            let (Some(id), Some(url), Some(whsec)) = (
                v.get("id").and_then(|x| x.as_str()),
                v.get("url").and_then(|x| x.as_str()),
                v.get("secret").and_then(|x| x.as_str()),
            ) else {
                continue;
            };
            specs.push((
                format!("webhook:{id}"),
                PostSpecOwned {
                    url: url.to_string(),
                    body: b"{}".to_vec(),
                    secret_whsec: whsec.to_string(),
                    webhook_id: format!("msg_{id}"),
                    subscription_id: id.to_string(),
                },
            ));
        }
    }
    let specs_by_id: std::collections::BTreeMap<String, PostSpecOwned> =
        specs.iter().cloned().collect();
    let mut dispatcher = WebhookDispatcher::new(port, policy);
    dispatcher.refold(&rows, specs);

    // ONE trusted bus subscription for the whole daemon (bd-kz33f pattern) —
    // the live-event half of webhook delivery. Facts are matched with the SAME
    // catalogue classifier the stream path uses; no second matcher here.
    // NIP-17 gift wraps randomize `created_at` up to two days back, so
    // `since(started)` drops mail sent during startup. Same fix as the stream
    // path (901d2adf): limit(0) plus one startup gap per active subscription.
    let gap_us = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_micros() as i64)
        .unwrap_or(0);
    let mut bus_sub = match mailbox
        .bus()
        .subscribe_trusted(toron_core::bus::Filter::new().limit(0))
        .await
    {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("webhook dispatcher bus subscription failed: {e}");
            return None;
        }
    };
    toron_core::events::dispatcher::append_gap(store.as_ref(), gap_us).await;

    let handle = tokio::spawn(async move {
        let tick_ms = std::env::var("TORON_WEBHOOK_TICK_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(5_000);
        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(tick_ms));
        let mut seen_lag = bus_sub.lag_count();
        loop {
            tokio::select! {
                _ = ticker.tick() => {
                    let now_ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    if let Err(e) = dispatcher.on_clock(now_ms, now_ms / 1000).await {
                        tracing::warn!("webhook delivery clock tick failed: {e}");
                    }
                    let _ = std::fs::write(
                        &journal_path,
                        dispatcher.journal_rows().join("\n") + "\n",
                    );
                }
                ev = bus_sub.next() => {
                    let lag = bus_sub.lag_count();
                    if lag > seen_lag {
                        seen_lag = lag;
                        // A bus lag is a gap: one signed delivery per webhook
                        // subscription, never silence. Same helper as the test.
                        match crate::events::webhook_delivery::deliver_gaps(
                            &mut dispatcher, &specs_by_id, lag,
                        ).await {
                            Ok(n) => tracing::info!("webhook gap lag={lag}: {n} deliveries"),
                            Err(e) => tracing::warn!("webhook gap delivery failed: {e}"),
                        }
                        let _ = std::fs::write(
                            &journal_path,
                            dispatcher.journal_rows().join("\n") + "\n",
                        );
                        continue;
                    }
                    let Some(toron_core::bus::SubscriptionEvent::Event(event)) = ev else {
                        continue;
                    };
                    let fact = toron_core::events::dispatcher::fact_from_event(&event);
                    let now_us = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_micros() as i64)
                        .unwrap_or(0);
                    // Same core path the stream/poll dispatch uses: resolve the
                    // gift-wrap pubkey to (pin, project) before planning, then
                    // plan per subscription. A sealed mail cannot match a pin
                    // without the resolution step.
                    let Ok(resolved) =
                        toron_core::events::dispatcher::resolve_fact(fact, store.as_ref()).await
                    else {
                        let _ = crate::events::webhook_delivery::deliver_gaps(
                            &mut dispatcher,
                            &specs_by_id,
                            1,
                        )
                        .await;
                        continue;
                    };
                    let Ok(active) = store.list_active().await else { continue };
                    let webhook_subs: Vec<_> = active
                        .into_iter()
                        .filter(|s| s.delivery == "webhook")
                        .collect();
                    let cmds =
                        toron_core::events::dispatcher::plan_dispatch(&resolved, &webhook_subs, now_us);
                    for cmd in cmds {
                        let Some(spec) =
                            specs_by_id.get(&format!("webhook:{}", cmd.subscription_id))
                        else {
                            continue;
                        };
                        let Ok(secret) =
                            toron_core::events::webhook::Secret::from_whsec(&spec.secret_whsec)
                        else {
                            continue;
                        };
                        let hint = serde_json::to_vec(&cmd.hint).expect("hint JSON");
                        let event_id = event.id.to_hex();
                        if let Err(e) = dispatcher
                            .on_event(
                                &cmd.subscription_id,
                                &event_id,
                                &spec.url,
                                hint,
                                &secret,
                                (now_us / 1_000_000) as u64,
                            )
                            .await
                        {
                            tracing::warn!(
                                "webhook delivery failed for {}: {e}",
                                cmd.subscription_id
                            );
                        }
                    }
                    let _ = std::fs::write(
                        &journal_path,
                        dispatcher.journal_rows().join("\n") + "\n",
                    );
                }
            }
        }
    });
    tracing::info!(
        "webhook dispatcher started ({} pending retries re-folded)",
        0
    );
    Some(handle)
}

async fn start_wake_sidecar(mailbox: &Mailbox) -> Option<toron_core::bus::wake::WakeHandle> {
    use toron_core::bus::wake::{SystemClock, WakeConfig, WakeServer};
    let sock = match std::env::var("TORON_WAKE_SOCK") {
        Ok(p) if !p.is_empty() => std::path::PathBuf::from(p),
        _ => toron_core::config::state_dir().join("wake.sock"),
    };
    let server = WakeServer::new(
        {
            let mut config = WakeConfig::new(&sock);
            if let Some(cap) = std::env::var("TORON_WAKE_MAX_SUBSCRIBERS")
                .ok()
                .and_then(|v| v.trim().parse::<usize>().ok())
                && cap > 0
            {
                config.max_subscribers = cap;
            }
            config
        },
        mailbox.bus().clone(),
        Arc::new(SystemClock),
    );
    match server.start().await {
        Ok(handle) => {
            tracing::info!(sock = %sock.display(), "wake sidecar listening");
            Some(handle)
        }
        Err(e) => {
            tracing::warn!(
                sock = %sock.display(),
                error = %e,
                "wake sidecar not serving — consumers degrade loud (ADR-0036 Spec 2.5)"
            );
            None
        }
    }
}

/// bd-6wfv: build the mailbox from EXPLICIT paths instead of process-global
/// env vars. The e2e parity suite boots one daemon per cluster test in
/// PARALLEL threads — each `LiveDaemon::boot` used to set
/// `TORON_MCP_DATA_DIR` / `TORON_OPERATOR_KEY` / `TORON_KEY_PASSPHRASE`, and
/// the env set/read race made daemons boot against each other's data dirs
/// (intermittent "no local key" / "unknown agent" flakes). Explicit
/// arguments have no race: every daemon uses exactly its own dir + key.
pub async fn build_mailbox_with_opts(
    trigger_tx: Option<tokio::sync::mpsc::UnboundedSender<UnwrappedMail>>,
    data_dir: std::path::PathBuf,
    operator_key_path: std::path::PathBuf,
    operator_passphrase: &str,
) -> anyhow::Result<Mailbox> {
    std::fs::create_dir_all(&data_dir)?;
    let db = data_dir.join("index.sqlite");
    let operator = toron_core::keys::load_encrypted_key(&operator_key_path, operator_passphrase)
        .map(Some)
        .map_err(|e| {
            anyhow::anyhow!(
                "failed to load operator key from {}: {e}",
                operator_key_path.display()
            )
        })?;
    let pool = toron_core::index::schema::connect(db.to_str().unwrap())
        .await
        .with_context(|| format!("connect {}", db.display()))?;
    toron_core::index::schema::migrate(&pool)
        .await
        .context("migrate")?;
    toron_core::mailbox::aliases::reconcile_aliases(
        &pool,
        &data_dir,
        toron_core::index::writer::Clock::now_us(&toron_core::index::writer::SystemClock),
    )
    .await
    .context("reconcile_aliases")?;
    let bus = toron_core::bus::InProcessBus::open(pool.clone(), InProcessBusConfig::default())
        .await
        .context("bus event store ddl/backfill")?;
    let mut mailbox =
        toron_core::mailbox::Mailbox::new(std::sync::Arc::new(bus), data_dir, operator)
            .with_index_pool(pool);
    if let Ok(live) = toron_plane::LivePanePlane::connect_default() {
        mailbox = mailbox.with_plane(std::sync::Arc::new(live));
    }
    if let Some(tx) = trigger_tx {
        mailbox = mailbox.with_trigger_tx(tx);
        mailbox.spawn_unwrap_loop();
    }
    Ok(mailbox)
}

async fn build_mailbox(
    trigger_tx: Option<tokio::sync::mpsc::UnboundedSender<UnwrappedMail>>,
    refuse_if_served: bool,
) -> anyhow::Result<Mailbox> {
    use toron_core::config::ToronPaths;

    let (data_dir, db, operator) = if ToronPaths::demo_mode() {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let stamp = format!("{}-{}", std::process::id(), seq);
        let data_dir = std::env::temp_dir().join(format!("toron-mcp-demo-{stamp}"));
        std::fs::create_dir_all(&data_dir)?;
        let db = std::env::temp_dir().join(format!("toron-mcp-{stamp}.sqlite"));
        (data_dir, db, operator_keys()?)
    } else if let Some(dir) = std::env::var_os("TORON_MCP_DATA_DIR") {
        let d = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&d)?;
        let db = d.join("index.sqlite");
        (d, db, operator_keys()?)
    } else {
        let paths = ToronPaths::resolve();
        paths.ensure_layout()?;
        let _ = paths.ensure_operator_key_mode();
        let operator = match std::env::var_os("TORON_OPERATOR_KEY") {
            Some(_) => operator_keys()?,
            None => Some(paths.ensure_operator_key(&toron_core::config::operator_passphrase())?),
        };
        (paths.projects_dir(), paths.index_path(), operator)
    };
    if refuse_if_served {
        crate::serve_lock::refuse_if_served(&toron_core::config::mailbox_root(&data_dir))?;
    }

    let pool = toron_core::index::schema::connect(db.to_str().unwrap())
        .await
        .with_context(|| format!("connect {}", db.display()))?;
    toron_core::index::schema::migrate(&pool)
        .await
        .context("migrate")?;
    toron_core::mailbox::aliases::reconcile_aliases(
        &pool,
        &data_dir,
        toron_core::index::writer::Clock::now_us(&toron_core::index::writer::SystemClock),
    )
    .await
    .context("reconcile_aliases")?;
    let bus = toron_core::bus::InProcessBus::open(pool.clone(), InProcessBusConfig::default())
        .await
        .context("bus event store ddl/backfill")?;
    let mut mailbox = Mailbox::new(Arc::new(bus), data_dir, operator)
        .with_index_pool(pool)
        .with_closed_beads(std::sync::Arc::new(
            toron_core::closed_beads::CwdBeadsLedger,
        ));
    if let Ok(live) = toron_plane::LivePanePlane::connect_default() {
        mailbox = mailbox.with_plane(std::sync::Arc::new(live));
    }
    if let Some(tx) = trigger_tx {
        mailbox = mailbox.with_trigger_tx(tx);
        mailbox.spawn_unwrap_loop();
    }
    Ok(mailbox)
}

/// ADR-0007 R3 serve wire: construct the workflow host over the serve mailbox
/// and spawn BOTH trigger loops (F1 + P11.1):
/// - the post-unwrap `message_posted` loop (gift-wrapped inbound mail fires
///   `message_posted` once; workflow-emitted rumors are stamped + skipped);
/// - the raw-bus reactive loop (reservation_acquired / reservation_released /
///   reaction_added / message_posted-over-raw-kinds) via the trusted ingress
///   subscription (A3 gate bypass — P11.1 bd-foh8.1).
///
/// Embedders register workflows via [`WorkflowHost::add_workflow`]; the serve
/// binary arms the loops so triggers are LIVE the moment a workflow exists.
/// Shutdown signal (bd-slkn): tokio ctrl_c resolves on SIGINT, SIGTERM and
/// SIGHUP on unix — exactly what daemon stop sends. Best-effort by design:
/// a missed signal keeps today's SIGTERM-death behavior, never worse.
async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

fn spawn_mail_trigger_host(
    mailbox: Mailbox,
    trigger_rx: tokio::sync::mpsc::UnboundedReceiver<UnwrappedMail>,
) -> Vec<WorkflowHost> {
    match WorkflowHost::new(Arc::new(mailbox), Vec::new()) {
        Ok(host) => {
            host.spawn_mail_trigger_loop(trigger_rx);
            host.spawn_trigger_loop();
            host.spawn_resolution_loop();
            host.spawn_durable_sweep(std::time::Duration::from_secs(30));
            vec![host]
        }
        Err(e) => {
            tracing::warn!("workflow host unavailable; message_posted triggers disabled: {e:#}");
            Vec::new()
        }
    }
}

/// Load the operator key for the MCP server from env, if configured.
///
/// Honors `TORON_OPERATOR_KEY` (a **path**, never a secret on the
/// command line — CLI design) + `TORON_KEY_PASSPHRASE` (the SAME env var
/// `toron key generate` uses via `key_password()` in toron-cli/src/operator.rs,
/// default "toron") — they MUST agree, or a freshly-generated operator key
/// will not decrypt at serve time (aead::Error on passphrase mismatch).
/// Without an operator the parity-privileged ops (`ensure_project`, `macro_start_session`,
/// product ops, force-release) fail with "no operator key configured", which
/// the real-e2e parity test (bd-e2e / opencode agent probe) surfaced as a
/// blocking defect. daemon hosts MUST set these so the full 38-tool surface
/// is exercisable.*/
pub(crate) fn operator_keys() -> anyhow::Result<Option<toron_core::keys::Keys>> {
    let Some(key_os) = std::env::var_os("TORON_OPERATOR_KEY") else {
        return Ok(None);
    };
    let path = std::path::PathBuf::from(key_os);
    if !path.is_file() {
        anyhow::bail!(
            "TORON_OPERATOR_KEY={} is not a file (operator ncryptsec)",
            path.display()
        );
    }
    let pass = std::env::var("TORON_KEY_PASSPHRASE").unwrap_or_else(|_| "toron".to_string());
    toron_core::keys::load_encrypted_key(&path, &pass)
        .map(Some)
        .map_err(|e| anyhow::anyhow!("failed to load operator key from {}: {e}", path.display()))
}

/// Serve the toron MCP server over stdio (transport `transport-io`).
///
/// Blocks until the stdio connection closes.
pub async fn serve_stdio() -> anyhow::Result<()> {
    let (mailbox, trigger_rx) = demo_mailbox_with_trigger().await?;
    let checkpoint_pool = mailbox.index_pool().cloned();
    let _lock = crate::serve_lock::acquire(&toron_core::config::mailbox_root(mailbox.data_dir()))?;
    let _wake = start_wake_sidecar(&mailbox).await;
    let _events = start_events_dispatcher(&mailbox).await;
    // bd-uak1x: the webhook delivery half runs on the production path.
    let webhook_policy = toron_core::bus::egress::EgressPolicy::default();
    let _webhooks = match crate::events::webhook_delivery::UreqEgress::new(webhook_policy.clone()) {
        Ok(egress) => start_webhook_dispatcher(&mailbox, egress, webhook_policy).await,
        Err(e) => {
            tracing::warn!("webhook dispatcher not started: {e}");
            None
        }
    };
    let hosts = spawn_mail_trigger_host(mailbox.clone(), trigger_rx);
    let server = ToronServer::new().with_mailbox(mailbox).with_stdio(true);
    let running = server.serve(rmcp::transport::stdio()).await?;
    let res: anyhow::Result<()> = tokio::select! {
        r = running.waiting() => r.map(|_| ()).map_err(anyhow::Error::from),
        _ = shutdown_signal() => Ok(()),
    };
    WorkflowHost::persist_hosts_cursors(&hosts).await;
    if let Some(pool) = &checkpoint_pool {
        toron_core::bus::event_store::shutdown_wal_checkpoint(pool).await;
    }
    res?;
    Ok(())
}

/// Build the axum router with the Streamable HTTP transport mounted at `/mcp`.
///
/// bd-9te8e: legacy sessions are enabled so clients negotiated below
/// 2026-07-28 keep their `Mcp-Session-Id`; the 2026-07-28 metadata rule is
/// enforced in the events/signal handler instead of a global transport flag.
/// The served handler carries the 38 AM-Rust parity tools (bd-led.7.2).
pub async fn router() -> anyhow::Result<axum::Router> {
    let (mailbox, trigger_rx) = demo_mailbox_with_trigger().await?;
    router_with_mailbox(mailbox, trigger_rx, &[])
        .await
        .map(|(router, _hosts)| router)
}

/// bd-6wfv: [`router`] against an EXPLICIT data dir + operator key — no
/// process-global env reads, so parallel e2e daemons cannot cross-contaminate
/// (each cluster test boots its own daemon with its own paths). Production
/// and the cli_robot cross-process tests keep using [`router`].
pub async fn router_with_isolated(
    data_dir: std::path::PathBuf,
    operator_key_path: std::path::PathBuf,
    operator_passphrase: &str,
) -> anyhow::Result<axum::Router> {
    isolated_serve(data_dir, operator_key_path, operator_passphrase)
        .await
        .map(|(router, _mailbox)| router)
}

/// [`router_with_isolated`] plus the serve's own mailbox, for an embedder's
/// test that runs a real serve in-process and seeds fixtures through the
/// serve's writer instead of opening the store a second time.
pub async fn isolated_serve(
    data_dir: std::path::PathBuf,
    operator_key_path: std::path::PathBuf,
    operator_passphrase: &str,
) -> anyhow::Result<(axum::Router, Mailbox)> {
    let (tx, trigger_rx) = tokio::sync::mpsc::unbounded_channel();
    let mailbox =
        build_mailbox_with_opts(Some(tx), data_dir, operator_key_path, operator_passphrase).await?;
    let (router, _hosts) = router_with_mailbox(mailbox.clone(), trigger_rx, &[]).await?;
    Ok((router, mailbox))
}

/// Serve [`isolated_serve`] on a free loopback port on the current runtime.
/// Returns the `…/mcp` address and the serve's mailbox. The server runs
/// until that runtime stops.
pub async fn spawn_isolated_serve(
    data_dir: std::path::PathBuf,
    operator_key_path: std::path::PathBuf,
    operator_passphrase: &str,
) -> anyhow::Result<(String, Mailbox)> {
    let (router, mailbox) =
        isolated_serve(data_dir, operator_key_path, operator_passphrase).await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    Ok((format!("http://{addr}/mcp"), mailbox))
}

/// Extra `Host` values the MCP-over-HTTP transport accepts, beyond the
/// loopback defaults (`localhost`, `127.0.0.1`, `::1`).
///
/// Sources, merged and de-duplicated: `extra` (the caller — `toron serve`
/// passes `mcp_allowed_hosts` from config.toml), then `TORON_MCP_ALLOWED_HOSTS`
/// (comma-separated env, highest precedence). Each hostname is also admitted
/// with an explicit `:443` authority since TLS-terminating proxies differ on
/// whether they forward the port.
pub fn resolve_allowed_hosts(extra: &[String]) -> Vec<String> {
    let mut hosts = vec![
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
    ];
    let mut push = |h: &str| {
        let h = h.trim();
        if h.is_empty() {
            return;
        }
        if !hosts.iter().any(|e| e == h) {
            hosts.push(h.to_string());
        }
        if !h.contains(':') {
            let with_port = format!("{h}:443");
            if !hosts.iter().any(|e| e == &with_port) {
                hosts.push(with_port);
            }
        }
    };
    for h in extra {
        push(h);
    }
    if let Ok(env) = std::env::var("TORON_MCP_ALLOWED_HOSTS") {
        for h in env.split(',') {
            push(h);
        }
    }
    hosts
}

#[derive(serde::Deserialize)]
struct V1NextRequest {
    project: String,
    who: String,
    stream: Option<String>,
    #[serde(default)]
    peek: bool,
    #[serde(default)]
    urgent: bool,
}

#[derive(serde::Deserialize)]
struct V1BoardPostRequest {
    project: String,
    #[serde(default = "default_board_channel")]
    channel: String,
    author: String,
    body: String,
    #[serde(default)]
    mentions: Vec<String>,
    sensitivity: Option<String>,
}

#[derive(serde::Deserialize)]
struct V1BoardReadRequest {
    project: String,
    #[serde(default = "default_board_channel")]
    channel: String,
    #[serde(default)]
    since_seq: u64,
    #[serde(default = "default_board_limit")]
    limit: usize,
}

#[derive(serde::Deserialize)]
struct V1BoardWaitRequest {
    project: String,
    #[serde(default = "default_board_channel")]
    channel: String,
    #[serde(default)]
    since_seq: u64,
    #[serde(default)]
    mentions_only: bool,
    recipient: Option<String>,
    #[serde(default = "default_board_wait_ms")]
    timeout_ms: u64,
}

fn default_board_channel() -> String {
    "main".to_string()
}

fn default_board_limit() -> usize {
    50
}

fn default_board_wait_ms() -> u64 {
    5_000
}

async fn v1_next_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(req): axum::Json<V1NextRequest>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    let store = match mailbox.inbox_store_with(None) {
        Ok(s) => s,
        Err(e) => {
            return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
            );
        }
    };
    let reader = match mailbox.comms_npub(&req.project, &req.who).await {
        Ok(r) => r,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
            );
        }
    };
    let degraded = match mailbox
        .ingest_delivered_mail(&req.project, &req.who, &store)
        .await
    {
        Ok(_) => None,
        Err(e) => Some(format!("{e:#}")),
    };
    let batch = match store.next(&reader, req.stream.as_deref(), req.peek).await {
        Ok(b) => b,
        Err(e) => {
            return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
            );
        }
    };
    let now_us = mailbox.now_us();
    mailbox
        .record_inbox_poll(&req.project, &req.who, now_us)
        .await;
    if !req.peek {
        let _ = mailbox.note_committed_read(&req.project, &req.who).await;
    }
    let urgent_pending = if req.urgent {
        toron_core::inbox::urgent_pending(&batch.items)
    } else {
        false
    };
    (
        axum::http::StatusCode::OK,
        axum::Json(serde_json::json!({
            "batch": batch,
            "degraded": degraded,
            "urgent_pending": urgent_pending,
        })),
    )
}

/// One comms verb as `toron serve` takes it on `/v1/comms`. The CLI sends
/// file contents, never paths: the daemon reads nothing from the caller's cwd.
#[derive(serde::Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum CommsVerb {
    Ack {
        project: String,
        who: String,
        msg: String,
        accept: bool,
        reason: Option<String>,
    },
    Done {
        project: String,
        who: String,
        task: String,
        evidence: Vec<String>,
    },
    /// Append one envelope. `mint`: the serve claims a fresh epoch for the
    /// producer and starts it at seq 0, so callers never pick message ids.
    /// `as_operator`: the serve signs as its operator key, replacing the
    /// envelope's `from` (and a `to` that named the same producer).
    /// `project`: whose fact this is; a captain's seat must name its own
    /// project (the seat gate checks it), the operator may leave it out.
    Append {
        envelope: String,
        #[serde(default)]
        project: Option<String>,
        #[serde(default)]
        mint: bool,
        #[serde(default)]
        as_operator: bool,
    },
    /// Current role facts of a context.
    Roles {
        context: String,
    },
    /// One agent's role fact in a context.
    RoleOf {
        context: String,
        npub: String,
    },
    /// The context's topology fact.
    ContextOf {
        context: String,
    },
    /// The context's `lead@1` row.
    LeadOf {
        context: String,
    },
    /// One reader's inbox levels: head, its own cursor, and the first unread
    /// and first urgent rows after `after` (default: the cursor).
    Levels {
        npub: String,
        after: Option<u64>,
    },
    Send {
        project: String,
        who: String,
        envelope: Option<String>,
    },
    Task {
        project: String,
        who: String,
        task: String,
    },
    Msg {
        project: String,
        who: String,
        key: String,
    },
    Cursor {
        project: String,
        who: String,
    },
}

/// Run one comms verb. `Err` is a typed refusal the CLI shows as such.
async fn comms_verb(
    mailbox: &toron_core::mailbox::Mailbox,
    verb: CommsVerb,
) -> anyhow::Result<Result<serde_json::Value, (serde_json::Value, String)>> {
    use toron_core::envelope::{Envelope, MsgId};
    use toron_core::inbox::InboxError;
    let store = mailbox.inbox_store_with(None)?;
    let refusal = |e: InboxError| -> anyhow::Result<(serde_json::Value, String)> {
        Ok(match e {
            InboxError::Reject(r) => (serde_json::to_value(&r)?, r.to_string()),
            e @ InboxError::NoSuchDelivery { .. } => ("no_such_delivery".into(), e.to_string()),
            InboxError::Append(e) => ("append".into(), e.to_string()),
            e => return Err(e.into()),
        })
    };
    let out = match verb {
        CommsVerb::Ack {
            project,
            who,
            msg,
            accept,
            reason,
        } => {
            let reader = mailbox.comms_npub(&project, &who).await?;
            store
                .ack(&reader, &msg, accept, reason.as_deref())
                .await
                .map(|s| serde_json::json!({"msg": msg, "recipient": reader, "state": s}))
        }
        CommsVerb::Done {
            project,
            who,
            task,
            evidence,
        } => {
            let reader = mailbox.comms_npub(&project, &who).await?;
            store.done(&reader, &task, &evidence).await.map(|(msg, s)| {
                serde_json::json!({"task": task, "msg": msg, "recipient": reader, "state": s})
            })
        }
        CommsVerb::Append {
            envelope,
            mint,
            as_operator,
            project: _,
        } => {
            let mut env = match Envelope::from_json(&envelope) {
                Ok(env) => env,
                Err(r) => return Ok(Err(refusal(InboxError::Reject(r))?)),
            };
            if as_operator {
                let Some(op) = mailbox.operator() else {
                    return Ok(Err((
                        "no_operator".into(),
                        "toron serve holds no operator key".into(),
                    )));
                };
                let op = op.public_key().to_hex();
                if env.to == toron_core::envelope::Recipient::Npub(env.from.clone()) {
                    env.to = toron_core::envelope::Recipient::Npub(op.clone());
                }
                env.from.clone_from(&op);
                env.msg.producer = op;
            }
            if mint {
                let claim = store.claim_epoch(&env.msg.producer, "serve").await?;
                env.msg.epoch = claim.epoch;
                env.msg.seq = 0;
            }
            store.append_envelope(&env).await.map(|ap| {
                serde_json::json!({"msg": env.msg.key(), "stream": env.to.stream(), "offset": ap.offset, "replay": ap.replay})
            })
        }
        CommsVerb::Roles { context } => {
            return Ok(Ok(serde_json::to_value(store.roles(&context).await?)?));
        }
        CommsVerb::RoleOf { context, npub } => {
            return Ok(Ok(serde_json::to_value(
                store.role_of(&context, &npub).await?,
            )?));
        }
        CommsVerb::ContextOf { context } => {
            return Ok(Ok(serde_json::to_value(store.context_of(&context).await?)?));
        }
        CommsVerb::LeadOf { context } => {
            return Ok(Ok(serde_json::to_value(store.lead_of(&context).await?)?));
        }
        CommsVerb::Levels { npub, after } => {
            let head = store.head(&npub).await?;
            let cursor = store.cursor(&npub, &npub).await?;
            let after = after.unwrap_or(cursor);
            let unread = store.unread_head(&npub, after).await;
            let urgent = store.pending_urgent(&npub, after).await;
            match unread.and_then(|u| urgent.map(|g| (u, g))) {
                Ok((unread, urgent)) => Ok(serde_json::json!({
                    "head": head, "cursor": cursor, "unread_head": unread, "pending_urgent": urgent,
                })),
                Err(e) => Err(e),
            }
        }
        CommsVerb::Send {
            project,
            who,
            envelope,
        } => {
            let sender = mailbox.comms_npub(&project, &who).await?;
            let mut sends = Vec::new();
            if let Some(raw) = envelope {
                match Envelope::from_json(&raw) {
                    Ok(env) if env.from == sender => sends.push(env),
                    Ok(env) => {
                        return Ok(Err(refusal(InboxError::Reject(
                            toron_core::delivery::Reject::SenderIsNotProducer {
                                from: env.from,
                                producer: sender,
                            },
                        ))?));
                    }
                    Err(r) => return Ok(Err(refusal(InboxError::Reject(r))?)),
                }
            }
            toron_core::outbox::send_and_recover(store, sender, sends)
                .await
                .map(|r| serde_json::to_value(r).unwrap_or_default())
        }
        CommsVerb::Task { project, who, task } => {
            let viewer = mailbox.comms_npub(&project, &who).await?;
            store.by_task(&task, &viewer).await.map(|messages| {
                serde_json::json!({"task": task, "viewer": viewer, "count": messages.len(), "messages": messages})
            })
        }
        CommsVerb::Msg { project, who, key } => {
            let Some(msg) = MsgId::parse_key(&key) else {
                return Ok(Err((
                    "bad_key".into(),
                    "key must be producer:epoch:seq".into(),
                )));
            };
            let viewer = mailbox.comms_npub(&project, &who).await?;
            store.read_triple(&msg, &viewer).await.map(|found| {
                serde_json::json!({"key": key, "viewer": viewer, "found": found.is_some(), "message": found})
            })
        }
        CommsVerb::Cursor { project, who } => {
            let pos = match mailbox.cursor_position(&project, &who).await {
                Ok(pos) => pos,
                Err(e) => return Ok(Err(("cursor".into(), e.to_string()))),
            };
            Ok(serde_json::json!({
                "project": project,
                "agent": who,
                "cursor_us": pos.cursor_us,
                "cursor_ids": pos.cursor_ids,
            }))
        }
    };
    match out {
        Ok(v) => Ok(Ok(v)),
        Err(e) => Ok(Err(refusal(e)?)),
    }
}

/// `/v1/comms`: ack, done and the inbox verbs. 200 with the result, 422 with
/// `{refused, error}` for a typed refusal, 500 for a store failure.
async fn v1_comms_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(verb): axum::Json<CommsVerb>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match comms_verb(&mailbox, verb).await {
        Ok(Ok(v)) => (axum::http::StatusCode::OK, axum::Json(v)),
        Ok(Err((refused, error))) => (
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            axum::Json(serde_json::json!({
                "refused": refused,
                "error": error,
            })),
        ),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

/// Store operations a client may ask of the serve that are not comms verbs.
/// toron serve is the only writer of its store, so every one-shot command
/// that used to open the store itself asks here instead.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum AdminVerb {
    /// One `ack-sla-expired` wake per overdue ack-required post.
    AckSla {
        project: String,
        sla_secs: Option<u64>,
    },
    /// Absorb folded-slug leftovers, or list them with `dry_run`.
    Prune { project: String, dry_run: bool },
    Rename {
        project: String,
        old_name: String,
        new_name: String,
    },
    /// Upsert the pin → pane bindings a spawn made (flywheel's seat record
    /// publishes them; toron reads them to map panes to agents).
    BindAgents {
        project: String,
        bindings: Vec<toron_core::mailbox::agent_bindings::AgentBinding>,
    },
    /// ADR-0037 W2: register `profile` with the key the pin already holds in
    /// another project. `reused_from` is null when there was nothing to reuse.
    ReusePin {
        project: String,
        key_from: Option<String>,
        profile: toron_core::nostr::identity::AgentProfile,
    },
    /// True when `agent` is registered in `project`, registering it with the
    /// key it holds in another project when it has one (ADR-0037 W2).
    EnsureRegistered { project: String, agent: String },
    /// The guard's roster: `(spelling, key)` pairs for the roster, `agent`
    /// and every spelling, plus leases from other projects escaping into
    /// `repo`.
    GuardRoster {
        project: String,
        agent: Option<String>,
        spellings: Vec<String>,
        repo: Option<String>,
    },
    /// Send one message with explicit tags (a queued send replays its corr).
    Send {
        project: String,
        sender: String,
        to: Vec<String>,
        #[serde(default)]
        cc: Vec<String>,
        #[serde(default)]
        bcc: Vec<String>,
        subject: String,
        body: String,
        #[serde(default)]
        importance: Option<String>,
        #[serde(default)]
        thread: Option<String>,
        #[serde(default)]
        ack_required: bool,
        #[serde(default)]
        tags: Vec<Vec<String>>,
    },
    /// The receipt recorded for `corr`, or null.
    Receipt { corr: String },
    /// Every receipt on record.
    Receipts,
    /// Record one receipt (the doorbell's workspace stamps).
    ReceiptUpsert {
        corr: String,
        state: String,
        #[serde(default)]
        wake: Option<String>,
        #[serde(default)]
        due_at: Option<i64>,
        #[serde(default)]
        result_path: Option<String>,
    },
    /// The pin's comms npub and the head of its inbox log.
    Head { project: String, who: String },
    /// Operator release of every live lease `holder` holds.
    ReleaseByHolder {
        project: String,
        requestor: String,
        holder: String,
        #[serde(default)]
        notify_previous: bool,
    },
    /// Bind `role` to `pin` (alias table plus the signed role charter).
    RolePin {
        project: String,
        role: String,
        pin: String,
    },
    /// Clear `role`'s pin; returns the pin it held.
    RoleUnpin { project: String, role: String },
    /// Sign and publish `pin`'s presence heartbeat.
    PresencePublish {
        project: String,
        pin: String,
        state: String,
        #[serde(default)]
        status: Option<String>,
    },
    /// The last heartbeat per agent inside the presence TTL.
    PresenceList { project: String },
    /// How many open jobs name `assignee`.
    OpenJobs { project: String, assignee: String },
    /// Read, set (`pin`) or clear the project's captain alias.
    CaptainAlias {
        project: String,
        #[serde(default)]
        pin: Option<String>,
        #[serde(default)]
        clear: bool,
    },
}

async fn admin_verb(
    mailbox: &toron_core::mailbox::Mailbox,
    verb: AdminVerb,
) -> anyhow::Result<serde_json::Value> {
    use serde_json::json;
    Ok(match verb {
        AdminVerb::AckSla { project, sla_secs } => {
            let expired = mailbox.check_ack_sla_expired(&project, sla_secs).await?;
            json!({ "project": project, "expired": expired })
        }
        AdminVerb::Prune {
            project,
            dry_run: true,
        } => {
            json!({ "would_absorb": mailbox.folded_slug_leftovers_for(&project).await? })
        }
        AdminVerb::Prune {
            project,
            dry_run: false,
        } => {
            let r = mailbox.prune_folded_slugs(&project).await?;
            json!({ "removed": r.removed, "kept": r.kept, "held": r.held })
        }
        AdminVerb::BindAgents { project, bindings } => {
            let pool = mailbox
                .index_pool()
                .ok_or_else(|| anyhow::anyhow!("agent bindings need the index pool"))?;
            let now_us = mailbox.now_us();
            for binding in &bindings {
                toron_core::mailbox::agent_bindings::upsert(pool, &project, binding, now_us)
                    .await?;
            }
            json!({ "project": project, "bound": bindings.len() })
        }
        AdminVerb::Rename {
            project,
            old_name,
            new_name,
        } => {
            let r = mailbox.rename_agent(&project, &old_name, &new_name).await?;
            json!({
                "project": r.project_slug,
                "old_name": r.old_name,
                "new_name": r.new_name,
                "pubkey": r.pubkey,
                "leases_repointed": r.leases_repointed,
            })
        }
        AdminVerb::ReusePin {
            project,
            key_from,
            profile,
        } => {
            let from = mailbox
                .pin_reuse_source(&project, &profile.name, key_from.as_deref())
                .await?;
            if let Some(from) = &from {
                let proof = mailbox
                    .prove_pin_possession(from, &profile.name, &project)
                    .await?;
                mailbox
                    .register_agent_reusing(&project, &profile, from, &proof)
                    .await?;
            }
            json!({ "reused_from": from })
        }
        AdminVerb::EnsureRegistered { project, agent } => {
            let mut registered = mailbox.agent_registered(&project, &agent).await;
            if !registered
                && let Some(from) = mailbox.pin_reuse_source(&project, &agent, None).await?
            {
                let proof = mailbox
                    .prove_pin_possession(&from, &agent, &project)
                    .await?;
                let profile = toron_core::nostr::identity::AgentProfile::new(&agent);
                registered = mailbox
                    .register_agent_reusing(&project, &profile, &from, &proof)
                    .await
                    .is_ok();
            }
            json!({ "registered": registered })
        }
        AdminVerb::GuardRoster {
            project,
            agent,
            spellings,
            repo,
        } => {
            let mut keys: Vec<(String, String)> = Vec::new();
            if let Ok(roster) = mailbox
                .list_agents(&project, toron_core::mailbox::ListAgentsOptions::default())
                .await
            {
                keys.extend(roster.into_iter().map(|w| (w.name, w.npub)));
            }
            if let Some(name) = &agent
                && let Some(pk) = mailbox.agent_pubkey_hex(&project, name).await
            {
                keys.push((name.clone(), pk));
            }
            let mut wanted = spellings;
            wanted.extend(agent);
            wanted.sort_unstable();
            wanted.dedup();
            for spelling in wanted {
                if spelling.trim().is_empty() || keys.iter().any(|(s, _)| *s == spelling) {
                    continue;
                }
                if let Ok(who) = mailbox.whois(&project, &spelling).await {
                    keys.push((spelling, who.npub.clone()));
                    keys.push((who.name, who.npub));
                }
            }
            let foreign = match repo {
                Some(repo) => mailbox
                    .active_reservations_escaping_into(&project, &repo)
                    .await
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            json!({ "keys": keys, "foreign": foreign })
        }
        AdminVerb::Send {
            project,
            sender,
            to,
            cc,
            bcc,
            subject,
            body,
            importance,
            thread,
            ack_required,
            tags,
        } => {
            let extra_tags = tags
                .iter()
                .map(|t| toron_core::nostr::Tag::parse(t.iter().map(String::as_str)))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| anyhow::anyhow!("send tag: {e}"))?;
            let sent = mailbox
                .send_message(&toron_core::mailbox::SendMessage {
                    project_slug: project,
                    sender_name: sender,
                    to,
                    subject,
                    body_md: body,
                    cc,
                    bcc,
                    importance,
                    thread_id: thread,
                    ack_required,
                    extra_tags,
                    ..Default::default()
                })
                .await?;
            json!({ "count": sent.count, "verified_sender": sent.verified_sender })
        }
        AdminVerb::Receipt { corr } => match mailbox.receipt_store()?.get(&corr).await? {
            Some(r) => receipt_json(&r),
            None => serde_json::Value::Null,
        },
        AdminVerb::Receipts => {
            let all = mailbox.receipt_store()?.list(None).await?;
            json!({ "receipts": all.iter().map(receipt_json).collect::<Vec<_>>() })
        }
        AdminVerb::ReceiptUpsert {
            corr,
            state,
            wake,
            due_at,
            result_path,
        } => {
            use toron_core::mailbox::receipts::{Receipt, ReceiptState};
            let receipt = Receipt {
                corr,
                state: ReceiptState::parse(&state).map_err(anyhow::Error::msg)?,
                wake: wake
                    .as_deref()
                    .map(toron_core::mailbox::send_tags::Wake::parse)
                    .transpose()?,
                due_at,
                result_path,
                updated_at: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0),
            };
            mailbox.receipt_store()?.upsert(&receipt).await?;
            receipt_json(&receipt)
        }
        AdminVerb::Head { project, who } => {
            let npub = mailbox.comms_npub(&project, &who).await?;
            let head = mailbox.inbox_store_with(None)?.head(&npub).await?;
            json!({ "npub": npub, "head": head })
        }
        AdminVerb::ReleaseByHolder {
            project,
            requestor,
            holder,
            notify_previous,
        } => {
            use toron_core::json::ToJson as _;
            mailbox
                .release_by_holder(&project, &requestor, &holder, notify_previous)
                .await?
                .to_json()
        }
        AdminVerb::RolePin { project, role, pin } => {
            json!({ "name": mailbox.set_role_pin(&project, &role, &pin).await? })
        }
        AdminVerb::RoleUnpin { project, role } => {
            json!({ "prior": mailbox.clear_role_pin(&project, &role).await? })
        }
        AdminVerb::PresencePublish {
            project,
            pin,
            state,
            status,
        } => {
            use toron_core::nostr::presence::PresenceState;
            let state = match state.as_str() {
                "idle" => PresenceState::Idle,
                "working" => PresenceState::Working,
                "blocked" => PresenceState::Blocked,
                "done" => PresenceState::Done,
                other => anyhow::bail!(
                    "unknown presence state {other:?} (want idle|working|blocked|done)"
                ),
            };
            serde_json::to_value(
                mailbox
                    .publish_presence(&project, &pin, state, status)
                    .await?,
            )?
        }
        AdminVerb::PresenceList { project } => {
            let ttl = std::env::var("TORON_PRESENCE_TTL_SECS")
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(60);
            let rows = toron_core::bus::presence::read_spool(
                &toron_core::bus::presence::spool_path(&toron_core::config::mailbox_root(
                    mailbox.data_dir(),
                )),
                Some(&project),
                toron_core::nostr::Timestamp::now().as_secs(),
                std::time::Duration::from_secs(ttl),
            );
            json!({ "rows": rows })
        }
        AdminVerb::OpenJobs { project, assignee } => {
            json!({ "count": count_open_jobs(mailbox, &project, &assignee).await? })
        }
        AdminVerb::CaptainAlias {
            project,
            pin,
            clear,
        } => {
            if clear {
                let previous = mailbox.clear_captain_alias(&project).await?;
                json!({ "project": project, "captain": null, "previous": previous })
            } else {
                if let Some(pin) = &pin {
                    mailbox.set_captain_alias(&project, pin).await?;
                }
                let captain = mailbox.captain_alias(&project).await?;
                json!({ "project": project, "captain": captain })
            }
        }
    })
}

/// Open kind-43001 jobs in `project` assigned to `assignee`: a request whose
/// folded state is still open.
async fn count_open_jobs(
    mailbox: &toron_core::mailbox::Mailbox,
    project: &str,
    assignee: &str,
) -> anyhow::Result<usize> {
    use toron_core::nostr::kinds::{
        JOB_ACCEPTED, JOB_CANCEL, JOB_ERROR, JOB_PROGRESS, JOB_REQUEST, JOB_RESULT, toron_kind,
    };
    use toron_workflow::jobs::{JobRequest, JobState, job_state};
    let filter = toron_core::nostr::Filter::new().kinds([
        toron_kind(JOB_REQUEST),
        toron_kind(JOB_ACCEPTED),
        toron_kind(JOB_PROGRESS),
        toron_kind(JOB_RESULT),
        toron_kind(JOB_CANCEL),
        toron_kind(JOB_ERROR),
    ]);
    let events = toron_core::mailbox::collect_replay(mailbox.bus().as_ref(), filter).await?;
    let in_project = |ev: &toron_core::nostr::Event| {
        ev.tags
            .iter()
            .find_map(|t| {
                let c = t.content()?;
                (t.kind() == "t" && !c.starts_with("toron:")).then_some(c)
            })
            .is_none_or(|slug| slug == project)
    };
    let assigned = |ev: &toron_core::nostr::Event| {
        ev.tags
            .iter()
            .find(|t| t.kind() == "assignee")
            .and_then(|t| t.content())
            .map(str::to_string)
            .or_else(|| {
                serde_json::from_str::<JobRequest>(&ev.content)
                    .ok()
                    .and_then(|r| r.assignee)
            })
    };
    Ok(events
        .iter()
        .filter(|ev| ev.kind.as_u16() == JOB_REQUEST && in_project(ev))
        .filter(|ev| assigned(ev).as_deref() == Some(assignee))
        .filter(|ev| matches!(job_state(ev.id, &events), JobState::Open))
        .count())
}

fn receipt_json(r: &toron_core::mailbox::receipts::Receipt) -> serde_json::Value {
    serde_json::json!({
        "corr": r.corr,
        "state": r.state.as_str(),
        "wake": r.wake.map(|w| w.as_str()),
        "due_at": r.due_at,
        "result_path": r.result_path,
    })
}

/// `/v1/admin`: one [`AdminVerb`]. 200 with the result, 500 with `{error}`.
async fn v1_admin_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(verb): axum::Json<AdminVerb>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match admin_verb(&mailbox, verb).await {
        Ok(v) => (axum::http::StatusCode::OK, axum::Json(v)),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

/// `/v1/task/send`: append one `task@1` per recipient, exactly once per
/// `(sender, task id, recipient)`. toron serve is the only writer of the
/// comms log, so every task send lands here.
async fn v1_task_send_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(req): axum::Json<toron_core::comms_task::TaskSend>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    use toron_core::comms_task::{SendFailure, send_task};
    let store = match mailbox.inbox_store_with(None) {
        Ok(s) => s,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
            );
        }
    };
    let intents = mailbox.data_dir().join(".serve");
    match send_task(&mailbox, &store, &intents, &req).await {
        Ok(rows) => (
            axum::http::StatusCode::OK,
            axum::Json(serde_json::json!({ "rows": rows })),
        ),
        Err(SendFailure::Refused(r)) => (
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            axum::Json(serde_json::json!({ "refused": r, "error": r.to_string() })),
        ),
        Err(SendFailure::Store(e)) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

async fn v1_board_post_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(req): axum::Json<V1BoardPostRequest>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match mailbox
        .board_post(
            &req.project,
            &req.channel,
            &req.author,
            &req.body,
            &req.mentions,
            req.sensitivity.as_deref(),
        )
        .await
    {
        Ok(msg) => (
            axum::http::StatusCode::OK,
            axum::Json(serde_json::json!(msg)),
        ),
        Err(e)
            if e.downcast_ref::<toron_core::mailbox::board::BoardRefusal>()
                .is_some() =>
        {
            (
                axum::http::StatusCode::BAD_REQUEST,
                axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
            )
        }
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

async fn v1_board_read_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(req): axum::Json<V1BoardReadRequest>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match mailbox
        .board_read(&req.project, &req.channel, req.since_seq, req.limit)
        .await
    {
        Ok(res) => (
            axum::http::StatusCode::OK,
            axum::Json(serde_json::json!(res)),
        ),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

async fn v1_board_wait_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(req): axum::Json<V1BoardWaitRequest>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match mailbox
        .board_wait(
            &req.project,
            &req.channel,
            req.since_seq,
            req.mentions_only,
            req.recipient.as_deref(),
            req.timeout_ms,
        )
        .await
    {
        Ok(res) => (
            axum::http::StatusCode::OK,
            axum::Json(serde_json::json!(res)),
        ),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

pub fn v1_http_router(mailbox: toron_core::mailbox::Mailbox) -> axum::Router {
    axum::Router::new()
        .route("/v1/next", axum::routing::post(v1_next_handler))
        .route("/v1/task/send", axum::routing::post(v1_task_send_handler))
        .route("/v1/comms", axum::routing::post(v1_comms_handler))
        .route("/v1/admin", axum::routing::post(v1_admin_handler))
        .route("/v1/board/post", axum::routing::post(v1_board_post_handler))
        .route("/v1/board/read", axum::routing::post(v1_board_read_handler))
        .route("/v1/board/wait", axum::routing::post(v1_board_wait_handler))
        .route_layer(axum::middleware::from_fn_with_state(
            mailbox.clone(),
            crate::seat_gate::v1_gate,
        ))
        .with_state(mailbox)
}

/// Run one `/v1/*` call against `mailbox` in this process, through the
/// same router `toron serve` exposes, so a CLI with no daemon and the daemon
/// share one implementation of every verb.
pub async fn v1_call(
    mailbox: &toron_core::mailbox::Mailbox,
    path: &str,
    body: &serde_json::Value,
) -> anyhow::Result<(u16, serde_json::Value)> {
    use tower::ServiceExt as _;
    let req = axum::http::Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body.to_string()))?;
    let resp = v1_http_router(mailbox.clone()).oneshot(req).await?;
    let status = resp.status().as_u16();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await?;
    Ok((status, serde_json::from_slice(&bytes)?))
}

async fn router_with_mailbox(
    mailbox: toron_core::mailbox::Mailbox,
    trigger_rx: tokio::sync::mpsc::UnboundedReceiver<toron_core::mailbox::unwrap::UnwrappedMail>,
    extra_hosts: &[String],
) -> anyhow::Result<(axum::Router, Vec<WorkflowHost>)> {
    let hosts = spawn_mail_trigger_host(mailbox.clone(), trigger_rx);
    let index_pool = mailbox.index_pool().cloned().expect("mailbox index pool");
    let v1 = v1_http_router(mailbox.clone());
    let store_root = toron_core::config::mailbox_root(mailbox.data_dir());
    // ADR-0049: the one wake decider, and the orders flywheel carries out.
    let wake = crate::wake::Wake::new(mailbox.clone());
    wake.spawn_ticks();
    let wake_router = axum::Router::new()
        .route(
            "/v1/wake",
            axum::routing::post(crate::wake::v1_wake_handler),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            mailbox.clone(),
            crate::seat_gate::v1_gate,
        ))
        .with_state(wake.clone());
    let server = ToronServer::new().with_mailbox(mailbox);
    let service: StreamableHttpService<ToronServer, LocalSessionManager> =
        StreamableHttpService::new(
            move || Ok(server.clone()),
            Arc::new(LocalSessionManager::default()),
            StreamableHttpServerConfig::default()
                .with_json_response(true)
                .with_legacy_session_mode(true)
                .with_stateless_protocol_metadata_required(false)
                .with_allowed_hosts(resolve_allowed_hosts(extra_hosts)),
        );
    // Step 0 of the architecture proposal: the store says who it is, and
    // its blobs live with it, not in a shared temp dir.
    let health = HealthInfo {
        store_id: toron_core::store_id::load_or_create_store_id(&store_root)?,
        data_root: store_root.display().to_string(),
    };
    let blob_root = store_root.join("blobs");
    let blossom =
        crate::blob_serve::blossom_router(toron_core::archive::blob::BlobStore::new(blob_root));
    // ADR-0039 D7: `events/stream` is a JSON-RPC POST to /mcp answered with
    // SSE. A layer in front of rmcp recognizes that one method; all other
    // requests pass through unchanged. It shares the store/cursor with poll.
    let stream_state = crate::events_stream::StreamDeps {
        store: std::sync::Arc::new(toron_core::events::store::SqliteSubscriptionStore::new(
            index_pool.clone(),
        )),
        tokens: std::sync::Arc::new(toron_core::events::principal::FileTokenStore::at_root(
            &toron_core::config::ToronPaths::resolve().root,
        )),
        wake: Some(wake),
    };
    let mcp_router = axum::Router::new()
        .nest_service("/mcp", service)
        .layer(axum::extract::DefaultBodyLimit::max(
            crate::events_stream::MCP_BODY_LIMIT,
        ))
        .layer(axum::middleware::from_fn_with_state(
            stream_state,
            crate::events_stream::stream_intercept,
        ))
        // SEP-3415 routing headers first (bd-keokq): Mcp-Name must mirror
        // params.name on named events/* (2026-07-28 wire only).
        .layer(axum::middleware::from_fn(
            crate::events::routing::enforce_mcp_routing_headers,
        ));
    let signal_state = crate::events::signal_http::SignalDeps {
        links: Arc::new(toron_core::events::signal::FileSignalStore::at_root(
            &toron_core::config::ToronPaths::resolve().root,
        )),
        events: Arc::new(toron_core::events::store::SqliteSubscriptionStore::new(
            index_pool,
        )),
    };
    let signal_router = axum::Router::new()
        .route(
            "/signal",
            axum::routing::get(crate::events::signal_http::signal_get),
        )
        .with_state(signal_state);
    let health_router = axum::Router::new()
        .route("/health", axum::routing::get(health_handler))
        .with_state(Arc::new(health));
    let router = axum::Router::new()
        .merge(mcp_router)
        .merge(v1)
        .merge(wake_router)
        .merge(blossom)
        .merge(signal_router)
        .merge(health_router);
    Ok((router, hosts))
}

/// What `GET /health` reports: which store this serve owns. A client that
/// meant another store compares the id and refuses (step 0, "stop silent
/// failure").
#[derive(Debug, Clone, serde::Serialize)]
struct HealthInfo {
    store_id: String,
    data_root: String,
}

async fn health_handler(
    axum::extract::State(info): axum::extract::State<Arc<HealthInfo>>,
) -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "ok": true,
        "service": "toron",
        "version": env!("CARGO_PKG_VERSION"),
        "store_id": info.store_id,
        "data_root": info.data_root,
    }))
}

/// Serve the toron MCP server over Streamable HTTP on `bind_addr`
/// (e.g. `127.0.0.1:8000`). `extra_hosts` admits Tailnet/proxy `Host`
/// values (`mcp_allowed_hosts` from config.toml); loopback is always allowed.
pub async fn serve_http(bind_addr: &str, extra_hosts: &[String]) -> anyhow::Result<()> {
    let (mailbox, trigger_rx) = demo_mailbox_with_trigger().await?;
    let checkpoint_pool = mailbox.index_pool().cloned();
    let store_root = toron_core::config::mailbox_root(mailbox.data_dir());
    let _lock = crate::serve_lock::acquire(&store_root)?;
    let own_store_id = toron_core::store_id::load_or_create_store_id(&store_root)
        .with_context(|| format!("store id for {}", store_root.display()))?;
    let listener = match tokio::net::TcpListener::bind(bind_addr).await {
        Ok(listener) => listener,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            match classify_port_peer(bind_addr, &own_store_id).await {
                PortPeer::SameStore => {
                    tracing::info!(
                        %bind_addr,
                        "toron MCP HTTP already served for this store; exiting cleanly"
                    );
                    return Ok(());
                }
                PortPeer::OtherStore {
                    reported,
                    data_root,
                } => {
                    anyhow::bail!(
                        "{bind_addr} is already served by toron for ANOTHER store (id {reported}, data root {data_root}); this serve owns {} (id {own_store_id}). Stop the other serve or give this one another port; serving both would split the crew between two stores.",
                        store_root.display()
                    );
                }
                PortPeer::HttpPeer => {
                    tracing::warn!(
                        %bind_addr,
                        "an HTTP server without a toron store id holds the port (an older toron serve?); exiting without serving"
                    );
                    return Ok(());
                }
                PortPeer::NonHttp => return Err(e.into()),
            }
        }
        Err(e) => return Err(e.into()),
    };
    tracing::info!(%bind_addr, "toron MCP Streamable HTTP listening at /mcp");
    let _wake = start_wake_sidecar(&mailbox).await;
    let _events = start_events_dispatcher(&mailbox).await;
    // bd-uak1x: the webhook delivery half runs on the production path.
    let webhook_policy = toron_core::bus::egress::EgressPolicy::default();
    let _webhooks = match crate::events::webhook_delivery::UreqEgress::new(webhook_policy.clone()) {
        Ok(egress) => start_webhook_dispatcher(&mailbox, egress, webhook_policy).await,
        Err(e) => {
            tracing::warn!("webhook dispatcher not started: {e}");
            None
        }
    };
    let (router, hosts) = router_with_mailbox(mailbox, trigger_rx, extra_hosts).await?;
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    WorkflowHost::persist_hosts_cursors(&hosts).await;
    if let Some(pool) = &checkpoint_pool {
        toron_core::bus::event_store::shutdown_wal_checkpoint(pool).await;
    }
    Ok(())
}

/// What holds a port our bind could not take.
#[derive(Debug, PartialEq, Eq)]
enum PortPeer {
    /// A toron serve of this very store already answers: nothing to do.
    SameStore,
    /// A toron serve of ANOTHER store holds the port. Serving would split
    /// the crew between two stores, so this is a loud failure.
    OtherStore { reported: String, data_root: String },
    /// Something answered HTTP but did not report a store id (an older
    /// serve, or another HTTP service). Kept as before: a clean exit, but
    /// with a warning naming the problem.
    HttpPeer,
    /// Nothing answered HTTP (dead port, or a non-HTTP squatter).
    NonHttp,
}

/// What `GET /health` on a toron serve said, if anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthProbe {
    /// A toron serve answered with its store id and data root.
    Toron { store_id: String, data_root: String },
    /// An HTTP server answered without a store id.
    OtherHttp,
    /// No HTTP answer.
    NoAnswer,
}

/// Ask whatever listens on `addr` (`host:port`) for `/health`, bounded by
/// a short timeout. Plain HTTP/1.1 so it needs no client stack and works
/// before any MCP handshake.
pub async fn probe_health(addr: &str) -> HealthProbe {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let timeout = std::time::Duration::from_secs(2);
    let Ok(Ok(mut conn)) =
        tokio::time::timeout(timeout, tokio::net::TcpStream::connect(addr)).await
    else {
        return HealthProbe::NoAnswer;
    };
    let req = format!("GET /health HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    if conn.write_all(req.as_bytes()).await.is_err() {
        return HealthProbe::NoAnswer;
    }
    let mut buf = Vec::with_capacity(1024);
    let read = tokio::time::timeout(timeout, async {
        let mut chunk = [0u8; 1024];
        loop {
            match conn.read(&mut chunk).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    if buf.len() > 64 * 1024 {
                        break;
                    }
                }
            }
        }
    })
    .await;
    if !buf.starts_with(b"HTTP/") {
        // A peer that answered nothing before the timeout is not HTTP.
        let _ = read;
        return HealthProbe::NoAnswer;
    }
    parse_health_response(&buf)
}

/// Pull `store_id` and `data_root` out of a raw `/health` response.
fn parse_health_response(raw: &[u8]) -> HealthProbe {
    let text = String::from_utf8_lossy(raw);
    let Some((_, body)) = text.split_once("\r\n\r\n") else {
        return HealthProbe::OtherHttp;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(body.trim()) else {
        return HealthProbe::OtherHttp;
    };
    match (
        json.get("store_id").and_then(|v| v.as_str()),
        json.get("data_root").and_then(|v| v.as_str()),
    ) {
        (Some(id), Some(root)) if toron_core::store_id::is_valid_store_id(id) => {
            HealthProbe::Toron {
                store_id: id.to_string(),
                data_root: root.to_string(),
            }
        }
        _ => HealthProbe::OtherHttp,
    }
}

/// Classify the current holder of `bind_addr` against our own store id.
async fn classify_port_peer(bind_addr: &str, own_store_id: &str) -> PortPeer {
    match probe_health(bind_addr).await {
        HealthProbe::Toron {
            store_id,
            data_root,
        } => {
            if store_id == own_store_id {
                PortPeer::SameStore
            } else {
                PortPeer::OtherStore {
                    reported: store_id,
                    data_root,
                }
            }
        }
        HealthProbe::OtherHttp => PortPeer::HttpPeer,
        HealthProbe::NoAnswer => PortPeer::NonHttp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::RESOURCES;

    /// bd-serve-double-spawn-oqe6 + step 0: bind-conflict classification.
    /// A toron peer of the same store reads SameStore, of another store
    /// OtherStore (serve then fails loudly), an id-less HTTP peer HttpPeer;
    /// junk (silent) holders and dead ports read NonHttp.
    #[tokio::test]
    async fn port_peer_classifies_same_store_other_store_http_junk_and_dead() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        async fn answer_once(body: &'static str) -> (String, tokio::task::JoinHandle<()>) {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = l.local_addr().unwrap().to_string();
            let h = tokio::spawn(async move {
                let (mut c, _) = l.accept().await.unwrap();
                let mut req = [0u8; 512];
                let _ = c.read(&mut req).await;
                c.write_all(body.as_bytes()).await.unwrap();
            });
            (addr, h)
        }

        let ours = "0123456789abcdef0123456789abcdef";
        let theirs = "fedcba9876543210fedcba9876543210";
        let (addr, h) = answer_once(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"ok\":true,\"store_id\":\"0123456789abcdef0123456789abcdef\",\"data_root\":\"/a\"}",
        )
        .await;
        assert_eq!(classify_port_peer(&addr, ours).await, PortPeer::SameStore);
        h.await.unwrap();

        let (addr, h) = answer_once(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"ok\":true,\"store_id\":\"fedcba9876543210fedcba9876543210\",\"data_root\":\"/b\"}",
        )
        .await;
        assert_eq!(
            classify_port_peer(&addr, ours).await,
            PortPeer::OtherStore {
                reported: theirs.to_string(),
                data_root: "/b".to_string()
            }
        );
        h.await.unwrap();

        let (addr, h) =
            answer_once("HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n").await;
        assert_eq!(classify_port_peer(&addr, ours).await, PortPeer::HttpPeer);
        h.await.unwrap();

        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let junk = tokio::spawn(async move {
            let (_c, _) = l.accept().await.unwrap();
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        });
        assert_eq!(classify_port_peer(&addr, ours).await, PortPeer::NonHttp);
        junk.abort();

        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        drop(l);
        assert_eq!(classify_port_peer(&addr, ours).await, PortPeer::NonHttp);
    }

    #[test]
    fn capabilities_advertise_tools_and_resources() {
        let caps = ToronServer::capabilities();
        assert!(caps.tools.is_some(), "tools capability must be enabled");
        assert!(
            caps.resources.is_some(),
            "resources capability must be enabled"
        );
        let ext = caps
            .extensions
            .as_ref()
            .expect("ADR-0039 events extension advertised");
        let value = ext
            .get(crate::events::EVENTS_EXTENSION)
            .expect("events row");
        assert_eq!(value["listChanged"], false, "SEP-3415 capability value");
        assert_eq!(value.len(), 1, "no version key");
        assert!(
            ext.get(crate::events::signal_http::SIGNAL_EXTENSION)
                .is_some(),
            "signal/* is advertised under toron's own key (#1446)"
        );
        assert_eq!(ext.len(), 2, "events + signal, no third extension");
    }

    #[test]
    fn stdio_capabilities_do_not_advertise_events() {
        let caps = ToronServer::capabilities_for_transport(true);
        let ext = caps.extensions.as_ref().expect("extensions map");
        assert!(
            ext.get(crate::events::EVENTS_EXTENSION).is_none(),
            "stdio cannot authenticate a pin, so events stay unadvertised"
        );
        assert!(
            ext.get(crate::events::signal_http::SIGNAL_EXTENSION)
                .is_some(),
            "signal/* is toron's own key and stays advertised"
        );
        assert_eq!(ext.len(), 1, "only signal on stdio");
        let server = ToronServer::new().with_stdio(true);
        assert!(server.stdio, "serve_stdio marks the server transport");
    }

    #[test]
    fn all_five_protocol_versions_are_advertised_newest_first() {
        use rmcp::ServerHandler;
        let versions = ToronServer::new().supported_protocol_versions();
        assert_eq!(
            versions.as_ref(),
            &[
                ProtocolVersion::V_2026_07_28,
                ProtocolVersion::V_2025_11_25,
                ProtocolVersion::V_2025_06_18,
                ProtocolVersion::V_2025_03_26,
                ProtocolVersion::V_2024_11_05,
            ]
        );
    }

    #[test]
    fn older_sessions_get_a_typed_events_fallback() {
        let err = events_version_error("events/list", Some(ProtocolVersion::V_2025_11_25), &[])
            .expect("an older session must be refused");
        assert!(err.message.contains(EVENTS_NEED_NEW_PROTOCOL));
        assert!(events_version_error("events/list", None, &[]).is_some());
        assert!(
            events_version_error("events/list", Some(ProtocolVersion::V_2026_07_28), &[]).is_none()
        );
    }

    #[test]
    fn a_2026_07_28_request_still_needs_its_metadata() {
        let err = events_version_error(
            "events/list",
            Some(ProtocolVersion::V_2026_07_28),
            &["io.modelcontextprotocol/protocolVersion"],
        )
        .expect("missing metadata must be refused");
        assert!(err.message.contains("missing required protocol metadata"));
        assert!(
            events_version_error(
                "events/list",
                Some(ProtocolVersion::V_2025_11_25),
                &["io.modelcontextprotocol/protocolVersion"]
            )
            .map(|e| e.message)
            .as_deref()
                == Some(EVENTS_NEED_NEW_PROTOCOL),
            "the typed fallback wins over the metadata rule for old clients"
        );
    }

    #[test]
    fn resource_surface_splits_literals_from_templates() {
        assert_eq!(RESOURCES.len(), 25);
        assert_eq!(concrete_resources().count(), 7);
        assert_eq!(resource_templates().count(), 18);
    }

    /// ADR-0007 R3/F1 serve wire e2e: with the trigger channel attached
    /// (`with_trigger_tx`) and `spawn_mail_trigger_loop` running, a
    /// GIFT-WRAPPED `send_message` fires the `message_posted` workflow exactly
    /// ONCE, and the workflow's own stamped reply does not re-trigger
    /// (no self-loop).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn serve_wire_gift_wrap_fires_message_posted_once() {
        use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
        use toron_core::index::schema;
        use toron_core::nostr::identity::AgentProfile;
        use toron_workflow::schema::parse_workflow;

        let db = std::env::temp_dir().join(format!("serve-wire-{}.sqlite", uuid::Uuid::new_v4()));
        let data_dir =
            std::env::temp_dir().join(format!("serve-wire-data-{}", uuid::Uuid::new_v4()));
        let pool = schema::connect(db.to_str().unwrap())
            .await
            .expect("connect");
        schema::migrate(&pool).await.expect("migrate");
        let bus: Arc<dyn Bus> = Arc::new(
            InProcessBus::open(pool.clone(), InProcessBusConfig::default())
                .await
                .expect("bus"),
        );

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<UnwrappedMail>();
        let mailbox = Arc::new(
            Mailbox::new(bus.clone(), data_dir.clone(), None)
                .with_agent_passphrase("serve-wire-pass")
                .with_trigger_tx(tx)
                .with_index_pool(pool.clone()),
        );
        mailbox
            .register_agent("demo", &AgentProfile::new("demo-user"))
            .await
            .expect("register sender");
        mailbox
            .register_agent("demo", &AgentProfile::new("BlueLake"))
            .await
            .expect("register recipient");
        mailbox
            .register_agent("demo", &AgentProfile::new("workflow-demo"))
            .await
            .expect("register workflow sender");
        mailbox.spawn_unwrap_loop();

        let wf = parse_workflow(
            r##"
name: serve-wire-triage
trigger:
  type: message_posted
guard: "trigger_kind == \"14\""
steps:
  - name: ack
    action: send_dm
    to: "BlueLake"
    body: "workflow ack"
    project: "demo"
"##,
        )
        .expect("parse workflow");
        let host = WorkflowHost::new(mailbox.clone(), vec![wf]).expect("host");
        let host_handle = host.spawn_mail_trigger_loop(rx);

        let mut sub = bus
            .subscribe(toron_core::bus::Filter::new().kinds([toron_core::nostr::Kind::GiftWrap]))
            .await
            .expect("subscribe");
        let mut wraps = 0u32;
        let mut ack_body_seen = false;
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(45);
        mailbox
            .send_message(&toron_core::mailbox::SendMessage {
                project_slug: "demo".into(),
                sender_name: "demo-user".into(),
                to: vec!["BlueLake".into()],
                subject: "trigger me".into(),
                body_md: "hello via serve wire".into(),
                ..Default::default()
            })
            .await
            .expect("send");
        while wraps < 2 && tokio::time::Instant::now() < deadline {
            let ev = match tokio::time::timeout_at(deadline, sub.next()).await {
                Ok(Some(toron_core::bus::SubscriptionEvent::Event(e))) => e,
                _ => continue,
            };
            if ev.kind.as_u16() == 1059 {
                wraps += 1;
                if wraps == 2 {
                    let key_path = data_dir
                        .join("demo")
                        .join("agents")
                        .join("BlueLake")
                        .join("key.ncryptsec");
                    let recipient =
                        toron_core::keys::load_encrypted_key(&key_path, "serve-wire-pass")
                            .expect("disk key");
                    if let Ok(unwrapped) = toron_core::nostr::gift_wrap::unwrap(&recipient, &ev) {
                        ack_body_seen = unwrapped.rumor.content.contains("workflow ack");
                        let stamped = unwrapped.rumor.tags.iter().any(|t| {
                            t.as_slice().first().map(String::as_str) == Some("t")
                                && t.as_slice().get(1).map(String::as_str)
                                    == Some(toron_workflow::trigger_filter::WORKFLOW_EMITTED_TAG)
                        });
                        assert!(
                            stamped,
                            "workflow reply must carry the workflow-emitted stamp"
                        );
                    }
                }
            }
        }
        assert_eq!(wraps, 2, "user send + one workflow ack (ran exactly once)");
        assert!(ack_body_seen, "workflow reply delivered with expected body");

        let grace = tokio::time::Instant::now() + std::time::Duration::from_secs(4);
        loop {
            let ev = match tokio::time::timeout_at(grace, sub.next()).await {
                Ok(Some(toron_core::bus::SubscriptionEvent::Event(e))) => e,
                _ => break,
            };
            assert_ne!(
                ev.kind.as_u16(),
                1059,
                "no self-loop: workflow reply must not re-trigger message_posted"
            );
        }
        assert_eq!(
            wraps, 2,
            "no self-loop: exactly user send + workflow ack observed"
        );

        let inbox = mailbox
            .fetch_inbox(&toron_core::mailbox::FetchInbox {
                project_slug: "demo".into(),
                agent_name: "BlueLake".into(),
                ..Default::default()
            })
            .await
            .expect("fetch inbox");
        assert_eq!(inbox.len(), 2, "user mail + workflow ack both projected");

        host_handle.abort();
        let _ = std::fs::remove_dir_all(&data_dir);
        let _ = std::fs::remove_file(&db);
    }

    /// bd-cli-kdf (2026-08-17): ONE-SHOT mailbox construction (robot CLI /
    /// bench / tui — no trigger channel) must perform ZERO agent-key KDF
    /// loads, even when the bus store holds gift-wraps. The pre-fix builders
    /// spawned the unwrap loop unconditionally; its bus subscription REPLAYS
    /// stored wraps, the first wrap rebuilt the agent keyring, and a
    /// 489-key production data dir burned 35-200s of scrypt per
    /// `toron mail inbox` / `reserve conflicts` invocation. The serve
    /// topology (trigger channel attached) still builds the keyring — it is
    /// the long-lived projector of record.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn one_shot_mailbox_construction_skips_unwrap_keyring_kdf() {
        use toron_core::mailbox::FetchInbox;
        use toron_core::nostr::identity::AgentProfile;

        let data_dir =
            std::env::temp_dir().join(format!("oneshot-kdf-data-{}", uuid::Uuid::new_v4()));
        let key_path =
            std::env::temp_dir().join(format!("oneshot-kdf-key-{}", uuid::Uuid::new_v4()));
        let op = toron_core::keys::generate();
        toron_core::keys::write_encrypted_key(&key_path, &op, "p", toron_core::keys::TEST_LOG_N)
            .expect("operator key");

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<UnwrappedMail>();
        let serve = build_mailbox_with_opts(Some(tx), data_dir.clone(), key_path.clone(), "p")
            .await
            .expect("serve mailbox");
        serve
            .register_agent("demo", &AgentProfile::new("QuietFern"))
            .await
            .expect("register sender");
        serve
            .register_agent("demo", &AgentProfile::new("LuckyPine"))
            .await
            .expect("register recipient");
        serve
            .send_message(&toron_core::mailbox::SendMessage {
                project_slug: "demo".into(),
                sender_name: "QuietFern".into(),
                to: vec!["LuckyPine".into()],
                subject: "kdf probe".into(),
                body_md: "one wrapped mail".into(),
                ..Default::default()
            })
            .await
            .expect("send");
        for _ in 0..80 {
            if serve.kdf_load_count() > 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }

        let robot = build_mailbox_with_opts(None, data_dir.clone(), key_path.clone(), "p")
            .await
            .expect("robot mailbox");
        for _ in 0..50 {
            if robot.kdf_load_count() > 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        assert_eq!(
            robot.kdf_load_count(),
            0,
            "one-shot construction must not replay stored wraps into a KDF rebuild"
        );
        let inbox = robot
            .fetch_inbox(&FetchInbox {
                project_slug: "demo".into(),
                agent_name: "LuckyPine".into(),
                ..Default::default()
            })
            .await
            .expect("fetch inbox");
        assert_eq!(inbox.len(), 1, "serve-side projection is readable");

        let _ = std::fs::remove_dir_all(&data_dir);
        let _ = std::fs::remove_file(&key_path);
    }

    #[tokio::test]
    async fn v1_board_and_next_http_routes_work_in_process() {
        use axum::body::Body;
        use axum::http::{Request, StatusCode};
        use http_body_util::BodyExt as _;
        use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
        use toron_core::index::schema;
        use toron_core::nostr::identity::AgentProfile;
        use tower::ServiceExt as _;

        let dir = std::env::temp_dir().join(format!("toron-v1-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("v1.sqlite");
        let pool = schema::connect(db.to_str().unwrap()).await.unwrap();
        schema::migrate(&pool).await.unwrap();
        let bus: Arc<dyn Bus> = Arc::new(
            InProcessBus::open(pool.clone(), InProcessBusConfig::default())
                .await
                .unwrap(),
        );
        let mb = Mailbox::new(bus, dir.clone(), Some(toron_core::keys::generate()))
            .with_agent_passphrase("v1-test")
            .with_index_pool(pool);
        mb.register_agent("proj", &AgentProfile::new("AmberFalcon"))
            .await
            .unwrap();

        let app = v1_http_router(mb);

        let ok_post = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/board/post")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"project":"proj","channel":"main","author":"AmberFalcon","body":"hello board"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_post.status(), StatusCode::OK);
        let body_bytes = ok_post.into_body().collect().await.unwrap().to_bytes();
        let posted: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
        assert_eq!(posted["seq"], 1);

        let refused_post = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/board/post")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"project":"proj","channel":"main","author":"AmberFalcon","body":"ok","sensitivity":"secret"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(refused_post.status(), StatusCode::BAD_REQUEST);

        let read_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/board/read")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"project":"proj","channel":"main","since_seq":0}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(read_res.status(), StatusCode::OK);
        let read_bytes = read_res.into_body().collect().await.unwrap().to_bytes();
        let read_json: serde_json::Value = serde_json::from_slice(&read_bytes).unwrap();
        assert_eq!(read_json["head_seq"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn v1_task_send_appends_once_and_refuses_an_unknown_recipient() {
        use axum::body::Body;
        use axum::http::{Request, StatusCode};
        use http_body_util::BodyExt as _;
        use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
        use toron_core::index::schema;
        use toron_core::nostr::identity::AgentProfile;
        use tower::ServiceExt as _;

        let dir = std::env::temp_dir().join(format!("toron-v1-task-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("v1.sqlite");
        let pool = schema::connect(db.to_str().unwrap()).await.unwrap();
        schema::migrate(&pool).await.unwrap();
        let bus: Arc<dyn Bus> = Arc::new(
            InProcessBus::open(pool.clone(), InProcessBusConfig::default())
                .await
                .unwrap(),
        );
        let mb = Mailbox::new(bus, dir.clone(), Some(toron_core::keys::generate()))
            .with_agent_passphrase("v1-test")
            .with_index_pool(pool);
        for name in ["AmberFalcon", "BirchOtter"] {
            mb.register_agent("proj", &AgentProfile::new(name))
                .await
                .unwrap();
        }
        let app = v1_http_router(mb);
        let send = |to: &str| {
            let body = serde_json::json!({
                "project": "proj", "from": "AmberFalcon", "to": [to], "task_id": "t-1",
                "task": {"title": "Fix it", "brief": "Fix it", "scope_paths": [],
                         "acceptance": [], "bead": null}
            });
            Request::builder()
                .method("POST")
                .uri("/v1/task/send")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let json =
            |b: axum::body::Bytes| -> serde_json::Value { serde_json::from_slice(&b).unwrap() };

        let first = app.clone().oneshot(send("BirchOtter")).await.unwrap();
        assert_eq!(first.status(), StatusCode::OK);
        let first = json(first.into_body().collect().await.unwrap().to_bytes());
        assert_eq!(first["rows"][0]["state"], "appended", "{first}");
        assert!(first["rows"][0]["head"].as_u64().unwrap() > 0, "{first}");

        let again = app.clone().oneshot(send("BirchOtter")).await.unwrap();
        let again = json(again.into_body().collect().await.unwrap().to_bytes());
        assert_eq!(again["rows"][0]["state"], "already-appended", "{again}");
        assert_eq!(again["rows"][0]["msg_id"], first["rows"][0]["msg_id"]);

        let unknown = app.clone().oneshot(send("Nobody")).await.unwrap();
        assert_eq!(unknown.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let unknown = json(unknown.into_body().collect().await.unwrap().to_bytes());
        assert_eq!(unknown["refused"]["kind"], "unknown_address", "{unknown}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn v1_admin_runs_store_operations_for_one_shot_commands() {
        use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
        use toron_core::index::schema;
        use toron_core::nostr::identity::AgentProfile;

        let dir = std::env::temp_dir().join(format!("toron-v1-admin-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("v1.sqlite");
        let pool = schema::connect(db.to_str().unwrap()).await.unwrap();
        schema::migrate(&pool).await.unwrap();
        let bus: Arc<dyn Bus> = Arc::new(
            InProcessBus::open(pool.clone(), InProcessBusConfig::default())
                .await
                .unwrap(),
        );
        let mb = Mailbox::new(bus, dir.clone(), Some(toron_core::keys::generate()))
            .with_agent_passphrase("v1-test")
            .with_index_pool(pool);
        for name in ["AmberFalcon", "BirchOtter"] {
            mb.register_agent("proj", &AgentProfile::new(name))
                .await
                .unwrap();
        }
        let admin = |verb: serde_json::Value| {
            let mb = mb.clone();
            async move { v1_call(&mb, "/v1/admin", &verb).await.unwrap() }
        };

        let (st, sent) = admin(serde_json::json!({
            "verb": "send", "project": "proj", "sender": "AmberFalcon", "to": ["BirchOtter"],
            "cc": [], "bcc": [], "subject": "hi", "body": "hello", "importance": null,
            "thread": null, "tags": [["corr", "c-1"]]
        }))
        .await;
        assert_eq!(st, 200, "{sent}");
        assert_eq!(sent["count"], 1, "{sent}");
        let (_, receipt) = admin(serde_json::json!({"verb": "receipt", "corr": "c-1"})).await;
        assert_eq!(receipt["corr"], "c-1", "{receipt}");
        let (_, none) = admin(serde_json::json!({"verb": "receipt", "corr": "c-none"})).await;
        assert!(none.is_null(), "{none}");

        let (st, head) =
            admin(serde_json::json!({"verb": "head", "project": "proj", "who": "BirchOtter"}))
                .await;
        assert_eq!(st, 200, "{head}");
        assert_eq!(head["head"], 1, "one message is in the inbox log: {head}");

        let (_, reg) = admin(serde_json::json!(
            {"verb": "ensure_registered", "project": "proj", "agent": "AmberFalcon"}
        ))
        .await;
        assert_eq!(reg["registered"], true, "{reg}");
        let (_, roster) = admin(serde_json::json!({
            "verb": "guard_roster", "project": "proj", "agent": "AmberFalcon",
            "spellings": ["BirchOtter"], "repo": null
        }))
        .await;
        let keys = roster["keys"].as_array().unwrap();
        assert!(keys.iter().any(|k| k[0] == "BirchOtter"), "{roster}");
        let (st, sla) =
            admin(serde_json::json!({"verb": "ack_sla", "project": "proj", "sla_secs": 60})).await;
        assert_eq!(st, 200, "{sla}");
        assert!(sla["expired"].as_array().unwrap().is_empty(), "{sla}");
        let (st, err) = admin(serde_json::json!(
            {"verb": "rename", "project": "proj", "old_name": "Nobody", "new_name": "Somebody"}
        ))
        .await;
        assert_eq!(st, 500, "an unknown agent fails loudly: {err}");
        let (_, set) = admin(serde_json::json!(
            {"verb": "captain_alias", "project": "proj", "pin": "BirchOtter"}
        ))
        .await;
        assert_eq!(set["captain"], "BirchOtter", "{set}");
        let (_, cleared) = admin(serde_json::json!(
            {"verb": "captain_alias", "project": "proj", "clear": true}
        ))
        .await;
        assert_eq!(cleared["previous"], "BirchOtter", "{cleared}");
        let (_, read) =
            admin(serde_json::json!({"verb": "captain_alias", "project": "proj"})).await;
        assert!(read["captain"].is_null(), "{read}");
        let (st, up) = admin(serde_json::json!({
            "verb": "receipt_upsert", "corr": "c-2", "state": "acked",
            "wake": "standing", "result_path": "out.json"
        }))
        .await;
        assert_eq!(st, 200, "{up}");
        let (_, all) = admin(serde_json::json!({"verb": "receipts"})).await;
        let row = all["receipts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["corr"] == "c-2")
            .cloned()
            .unwrap_or_default();
        assert_eq!(row["state"], "acked", "{all}");
        assert_eq!(row["wake"], "standing", "{all}");
        assert_eq!(row["result_path"], "out.json", "{all}");
        let (st, rel) = admin(serde_json::json!({
            "verb": "release_by_holder", "project": "proj",
            "requestor": "AmberFalcon", "holder": "BirchOtter"
        }))
        .await;
        assert_eq!(st, 200, "{rel}");
        let (st, pinned) = admin(serde_json::json!(
            {"verb": "role_pin", "project": "proj", "role": "reviewer", "pin": "BirchOtter"}
        ))
        .await;
        assert_eq!(st, 200, "{pinned}");
        let (_, unpinned) = admin(serde_json::json!(
            {"verb": "role_unpin", "project": "proj", "role": "reviewer"}
        ))
        .await;
        assert_eq!(unpinned["prior"], "BirchOtter", "{unpinned}");
        let (st, beat) = admin(serde_json::json!(
            {"verb": "presence_publish", "project": "proj", "pin": "BirchOtter", "state": "working"}
        ))
        .await;
        assert_eq!(st, 200, "{beat}");
        let (_, live) =
            admin(serde_json::json!({"verb": "presence_list", "project": "proj"})).await;
        assert!(
            live["rows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["name"] == "BirchOtter" && r["state"] == "working"),
            "{live}"
        );
        let (st, jobs) = admin(serde_json::json!(
            {"verb": "open_jobs", "project": "proj", "assignee": "BirchOtter"}
        ))
        .await;
        assert_eq!(st, 200, "{jobs}");
        assert_eq!(jobs["count"], 0, "{jobs}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn v1_comms_reads_acks_and_refuses_a_bad_key() {
        use axum::body::Body;
        use axum::http::{Request, StatusCode};
        use http_body_util::BodyExt as _;
        use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
        use toron_core::index::schema;
        use toron_core::nostr::identity::AgentProfile;
        use tower::ServiceExt as _;

        let dir = std::env::temp_dir().join(format!("toron-v1-comms-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("v1.sqlite");
        let pool = schema::connect(db.to_str().unwrap()).await.unwrap();
        schema::migrate(&pool).await.unwrap();
        let bus: Arc<dyn Bus> = Arc::new(
            InProcessBus::open(pool.clone(), InProcessBusConfig::default())
                .await
                .unwrap(),
        );
        let mb = Mailbox::new(bus, dir.clone(), Some(toron_core::keys::generate()))
            .with_agent_passphrase("v1-test")
            .with_index_pool(pool);
        for name in ["AmberFalcon", "BirchOtter"] {
            mb.register_agent("proj", &AgentProfile::new(name))
                .await
                .unwrap();
        }
        let app = v1_http_router(mb);
        let post = |uri: &str, body: serde_json::Value| {
            Request::builder()
                .method("POST")
                .uri(uri)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let call = |uri: &'static str, body: serde_json::Value| {
            let app = app.clone();
            async move {
                let r = app.oneshot(post(uri, body)).await.unwrap();
                let status = r.status();
                let b = r.into_body().collect().await.unwrap().to_bytes();
                (
                    status,
                    serde_json::from_slice::<serde_json::Value>(&b).unwrap(),
                )
            }
        };

        let (st, sent) = call(
            "/v1/task/send",
            serde_json::json!({
                "project": "proj", "from": "AmberFalcon", "to": ["BirchOtter"], "task_id": "t-9",
                "task": {"title": "Fix it", "brief": "Fix it", "scope_paths": [],
                         "acceptance": [], "bead": null}
            }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{sent}");
        let key = sent["rows"][0]["msg_id"].as_str().unwrap().to_string();

        let (st, task) = call(
            "/v1/comms",
            serde_json::json!({"verb": "task", "project": "proj", "who": "BirchOtter", "task": "t-9"}),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{task}");
        assert_eq!(task["count"], 1, "{task}");

        let (st, msg) = call(
            "/v1/comms",
            serde_json::json!({"verb": "msg", "project": "proj", "who": "BirchOtter", "key": key}),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{msg}");
        assert_eq!(msg["found"], true, "{msg}");

        let (st, ack) = call(
            "/v1/comms",
            serde_json::json!({"verb": "ack", "project": "proj", "who": "BirchOtter",
                               "msg": key, "accept": true, "reason": null}),
        )
        .await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{ack}");
        assert_eq!(ack["refused"]["reject"], "illegal_transition", "{ack}");

        let (st, bad) = call(
            "/v1/comms",
            serde_json::json!({"verb": "msg", "project": "proj", "who": "BirchOtter", "key": "nope"}),
        )
        .await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
        assert_eq!(bad["refused"], "bad_key", "{bad}");

        let (st, cur) = call(
            "/v1/comms",
            serde_json::json!({"verb": "cursor", "project": "proj", "who": "BirchOtter"}),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{cur}");
        assert_eq!(cur["agent"], "BirchOtter", "{cur}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
