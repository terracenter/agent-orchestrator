use clap::{Parser, Subcommand, ValueEnum};
use color_eyre::eyre::Result;
use serde::Serialize;

mod adapters;
mod budget;
mod capabilities;
mod certify;
mod certstore;
mod commands;
pub mod compliance;
mod config;
pub mod delegate;
mod detect;
mod discover;
pub mod event_log;
mod exec;
pub mod failover;
mod home_sandbox;
mod models;
mod models_detect;
pub mod observer;
mod policy;
mod profiles;
mod quota;
pub mod receipt;
mod route;
pub mod runtime;
pub mod score;
mod smoke;
pub mod state;

#[derive(Debug, Parser)]
#[command(about = "Real local dispatcher for Orq agents")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

// Clap command variants intentionally mirror their complete CLI argument sets.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Subcommand)]
enum Commands {
    /// Manage, discover and diagnose local agents.
    /// Without a subcommand, lists the static agent profiles catalog
    /// (compat contract for `orq agents --format json`, used by
    /// guardia-mandato-18-diagramas.sh).
    Agents {
        #[command(subcommand)]
        command: Option<AgentsSubcommand>,
        /// Output format. Only applies when no subcommand is given.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Detect local agent runners without reading secrets.
    Detect {
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Include the models exposed by each agent.
        #[arg(long)]
        models: bool,
        /// Optional models catalog JSON path. Uses bundled config when omitted.
        #[arg(long)]
        models_config: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Discover local agents/models and persist the catalog into SQLite state.
    Discover {
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Optional models catalog JSON path. Uses bundled config when omitted.
        #[arg(long)]
        models_config: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Execute a real local agent runner and emit a verifiable JSON receipt.
    Exec {
        /// Agent adapter name.
        #[arg(long, required_unless_present = "apply")]
        agent: Option<String>,
        /// Model identifier passed to the adapter.
        #[arg(long, required_unless_present = "apply")]
        model: Option<String>,
        /// Markdown/text task file to send as prompt.
        #[arg(long, required_unless_present = "apply")]
        task_file: Option<String>,
        /// Timeout in seconds.
        #[arg(long, default_value_t = 120)]
        timeout: u64,
        /// Plan execution only, emit planned receipt without running agent or spending budget.
        #[arg(long, conflicts_with = "apply", default_value_t = false)]
        plan: bool,
        /// Apply and execute a previously planned receipt file after hash verification.
        #[arg(long, conflicts_with = "plan")]
        apply: Option<String>,
        /// Allow gated agent adapters after explicit human approval.
        #[arg(long, default_value_t = false)]
        allow_gated_adapter: bool,
        /// Approve restricted model identifier.
        #[arg(long)]
        approve_model: Option<String>,
        /// Reason for explicit policy approval.
        #[arg(long)]
        approve_reason: Option<String>,
        /// Correlation id propagated from Orq legacy/Observer.
        #[arg(long)]
        correlation_id: Option<String>,
        /// Task ID associated with this execution.
        #[arg(long)]
        task_id: Option<String>,
        /// Optional policy config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        policy_config: Option<String>,
        /// Optional budget config JSON path (issue #183). Uses bundled config
        /// (no limits, gate disabled) when omitted.
        #[arg(long)]
        budget_config: Option<String>,
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Optional models catalog JSON path used to resolve cost_hint for budget
        /// gating (issue #183). Uses bundled catalog when omitted.
        #[arg(long)]
        models_config: Option<String>,
        /// Task kind used to resolve capability grants. Defaults to "unspecified" (no extra
        /// capabilities) when omitted.
        #[arg(long)]
        task_kind: Option<String>,
        /// Optional home capabilities config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        home_capabilities_config: Option<String>,
        /// Optional task capabilities config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        task_capabilities_config: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Report known/candidate models for an agent without reading secrets.
    Models {
        /// Agent adapter name.
        #[arg(long)]
        agent: Option<String>,
        /// Optional models catalog JSON path. Uses bundled config when omitted.
        #[arg(long)]
        config: Option<String>,
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Subcommand for models management (e.g. refresh, snapshot).
        #[command(subcommand)]
        command: Option<ModelsSubcommand>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Recommend an agent/model for a task kind using a routing matrix config.
    Route {
        /// Task kind defined by the routing config.
        #[arg(long)]
        task_kind: String,
        /// Optional routing config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        config: Option<String>,
        /// Allow gated agent adapters after explicit human approval.
        #[arg(long, default_value_t = false)]
        allow_gated_adapter: bool,
        /// Approve restricted model identifier.
        #[arg(long)]
        approve_model: Option<String>,
        /// Reason for explicit policy approval.
        #[arg(long)]
        approve_reason: Option<String>,
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Optional models catalog JSON path. Uses bundled config when omitted.
        #[arg(long)]
        models_config: Option<String>,
        /// Optional certificate directory for routing preferences.
        #[arg(long)]
        cert_dir: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Optional daily availability JSON path. Uses ORQ_DAILY_AVAILABILITY_PATH or default config when omitted.
        #[arg(long)]
        daily_availability_config: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Certify an agent/model/task-kind with a bounded smoke receipt.
    Certify {
        /// Agent adapter name.
        #[arg(long)]
        agent: String,
        /// Model identifier passed to the adapter.
        #[arg(long)]
        model: String,
        /// Task kind being certified.
        #[arg(long)]
        task_kind: String,
        /// Timeout in seconds.
        #[arg(long, default_value_t = 30)]
        timeout: u64,
        /// Allow gated agent adapters after explicit human approval.
        #[arg(long, default_value_t = false)]
        allow_gated_adapter: bool,
        /// Approve restricted model identifier.
        #[arg(long)]
        approve_model: Option<String>,
        /// Reason for explicit policy approval.
        #[arg(long)]
        approve_reason: Option<String>,
        /// Correlation id propagated from Orq legacy/Observer.
        #[arg(long)]
        correlation_id: Option<String>,
        /// Optional certificate output path.
        #[arg(long)]
        output: Option<String>,
        /// Optional policy config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        policy_config: Option<String>,
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Optional home capabilities config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        home_capabilities_config: Option<String>,
        /// Optional task capabilities config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        task_capabilities_config: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Manage the local SQLite state store.
    State {
        #[command(subcommand)]
        command: StateCommand,
    },
    /// Manage and report agent provider quotas.
    Quota {
        #[command(subcommand)]
        command: QuotaCommand,
    },
    /// Execute a bounded real smoke task and emit a receipt.
    Smoke {
        /// Agent adapter name.
        #[arg(long)]
        agent: String,
        /// Model identifier passed to the adapter.
        #[arg(long)]
        model: String,
        /// Timeout in seconds.
        #[arg(long, default_value_t = 30)]
        timeout: u64,
        /// Allow gated agent adapters after explicit human approval.
        #[arg(long, default_value_t = false)]
        allow_gated_adapter: bool,
        /// Approve restricted model identifier.
        #[arg(long)]
        approve_model: Option<String>,
        /// Reason for explicit policy approval.
        #[arg(long)]
        approve_reason: Option<String>,
        /// Correlation id propagated from Orq legacy/Observer.
        #[arg(long)]
        correlation_id: Option<String>,
        /// Optional policy config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        policy_config: Option<String>,
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Task kind used to resolve capability grants. Defaults to "unspecified" (no extra
        /// capabilities) when omitted.
        #[arg(long)]
        task_kind: Option<String>,
        /// Optional home capabilities config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        home_capabilities_config: Option<String>,
        /// Optional task capabilities config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        task_capabilities_config: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Audit agent compliance for workspace rules (rtk, engram, vg).
    Compliance {
        /// Optional path to log file or directory to scan for raw command usage.
        #[arg(long)]
        log: Option<String>,
        /// Project name for engram session_summary verification.
        #[arg(long)]
        project: Option<String>,
        /// Optional vault directory path for vg-sync check. Resolved only from --vault-path or ORQ_VAULT_PATH / VAULT_PATH env vars.
        #[arg(long)]
        vault_path: Option<String>,
        /// Optional kuzu db path or sync marker path. Resolved only from --kuzu-path or ORQ_KUZU_PATH / KUZU_PATH env vars.
        #[arg(long)]
        kuzu_path: Option<String>,
        /// Optional custom engram binary path (for testing or overrides). Defaults to ORQ_ENGRAM_BIN or engram.
        #[arg(long)]
        engram_bin: Option<String>,
        /// Enable only rtk-usage check.
        #[arg(long, default_value_t = false)]
        rtk_usage: bool,
        /// Enable only engram-summary check.
        #[arg(long, default_value_t = false)]
        engram_summary: bool,
        /// Enable only vg-sync check.
        #[arg(long, default_value_t = false)]
        vg_sync: bool,
        /// Optional agent name being audited.
        #[arg(long)]
        agent: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Optional agents workspace path. Uses ORQ_AGENTS_PATH or default ~/.agents when omitted.
        #[arg(long)]
        agents_path: Option<String>,
        /// Optional handoffs directory path. Uses ORQ_HANDOFFS_PATH or default ~/.agents/handoffs when omitted.
        #[arg(long)]
        handoffs_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Delegate execution to an external or autonomous agent and record verifiable receipt.
    Delegate {
        /// Task prompt or description to delegate.
        #[arg(long)]
        task: Option<String>,
        /// Target agent runner (e.g. agy, hermes, openclaw, pi).
        #[arg(long)]
        agent: Option<String>,
        /// Target model identifier.
        #[arg(long)]
        model: Option<String>,
        /// Source handoff markdown path.
        #[arg(long)]
        handoff: Option<String>,
        /// Repository directory path.
        #[arg(long)]
        repo_path: Option<String>,
        /// Agents workspace directory path.
        #[arg(long)]
        agents_dir: Option<String>,
        /// Workspace root path.
        #[arg(long)]
        workspace: Option<String>,
        /// Path to write generated handoff markdown file.
        #[arg(long)]
        write_handoff: Option<String>,
        /// Path to write generated receipt JSON file.
        #[arg(long)]
        write_receipt: Option<String>,
        /// Force overwrite existing handoff or receipt files.
        #[arg(long, default_value_t = false)]
        force: bool,
        /// Allow gated agent adapters after explicit human approval.
        #[arg(long, default_value_t = false)]
        allow_gated_adapter: bool,
        /// Approve restricted model identifier.
        #[arg(long)]
        approve_model: Option<String>,
        /// Reason for explicit policy approval.
        #[arg(long)]
        approve_reason: Option<String>,
        /// Execute the agent runner directly instead of emitting plan/command only.
        #[arg(long, default_value_t = false)]
        execute: bool,
        /// Timeout in seconds for direct execution.
        #[arg(long, default_value_t = 120)]
        timeout: u64,
        /// Correlation id propagated from caller.
        #[arg(long)]
        correlation_id: Option<String>,
        /// Task ID associated with this delegation.
        #[arg(long)]
        task_id: Option<String>,
        /// Optional policy config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        policy_config: Option<String>,
        /// Optional budget config JSON path (issue #183). Uses bundled config
        /// (no limits, gate disabled) when omitted.
        #[arg(long)]
        budget_config: Option<String>,
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Optional models catalog JSON path used to resolve cost_hint for budget
        /// gating (issue #183). Uses bundled catalog when omitted.
        #[arg(long)]
        models_config: Option<String>,
        /// Task kind used to resolve capability grants. Defaults to "unspecified" (no extra
        /// capabilities) when omitted.
        #[arg(long)]
        task_kind: Option<String>,
        /// Optional home capabilities config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        home_capabilities_config: Option<String>,
        /// Optional task capabilities config JSON path. Uses bundled config when omitted.
        #[arg(long)]
        task_capabilities_config: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Project key for automatic coordination-memory projection.
        #[arg(long, requires = "coord_issue")]
        coord_project: Option<String>,
        /// Active issue key for automatic coordination-memory projection.
        #[arg(long, requires = "coord_project")]
        coord_issue: Option<String>,
        /// Active pull request key, when one exists.
        #[arg(long, default_value = "")]
        coord_pr: String,
        /// Branch associated with the delegated work.
        #[arg(long, requires = "coord_project")]
        coord_branch: Option<String>,
        /// Explicit next action for the coordination projection.
        #[arg(long, requires = "coord_project")]
        coord_next_action: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Upsert derived coordination state backed by explicit evidence.
    CoordSet {
        #[arg(long)]
        project: String,
        #[arg(long)]
        active_issue: String,
        #[arg(long, default_value = "")]
        active_pr: String,
        #[arg(long)]
        branch: String,
        #[arg(long)]
        agent_id: String,
        #[arg(long)]
        model_id: String,
        #[arg(long)]
        runtime: String,
        #[arg(long)]
        receipt: String,
        #[arg(long)]
        status: String,
        #[arg(long)]
        next_action: String,
        #[arg(long)]
        timestamp: Option<u64>,
        #[arg(long)]
        source_evidence: String,
        #[arg(long, default_value = "")]
        handoff_id: String,
        #[arg(long, default_value = "")]
        effort: String,
        #[arg(long)]
        db_path: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Query derived coordination state.
    CoordGet {
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        active_issue: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        agent_id: Option<String>,
        #[arg(long)]
        handoff_id: Option<String>,
        #[arg(long)]
        effort: Option<String>,
        #[arg(long)]
        db_path: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Rebuild coordination memory idempotently from append-only coordination events.
    CoordRebuild {
        #[arg(long)]
        db_path: Option<String>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Emit dated agent and model discovery snapshots to SGE Observer.
    Observer {
        #[command(subcommand)]
        command: ObserverSubcommand,
    },
    /// Calculate and inspect empirical scoring, weights, and delegation penalties.
    Score {
        #[command(subcommand)]
        command: ScoreSubcommand,
    },
}

#[derive(Debug, Subcommand)]
enum ScoreSubcommand {
    /// Print documented weights, metric definitions, and formula.
    Weights {
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// List empirical execution records from SQLite store.
    List {
        /// Filter by agent adapter name.
        #[arg(long)]
        agent: Option<String>,
        /// Filter by model identifier.
        #[arg(long)]
        model: Option<String>,
        /// Filter by repository name.
        #[arg(long)]
        repo: Option<String>,
        /// Filter by task type.
        #[arg(long)]
        task_type: Option<String>,
        /// Limit number of records returned.
        #[arg(long)]
        limit: Option<usize>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Ingest and compute scores from delegate receipts into empirical history.
    #[command(name = "ingest-from-receipts")]
    IngestFromReceipts {
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Compute composite aggregate score with temporal decay for an agent/model.
    Aggregate {
        /// Agent adapter name.
        #[arg(long)]
        agent: String,
        /// Model identifier.
        #[arg(long)]
        model: String,
        /// Optional repository filter.
        #[arg(long)]
        repo: Option<String>,
        /// Optional task type filter.
        #[arg(long)]
        task_type: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
enum OutputFormat {
    Json,
    Text,
}

#[derive(Debug, Subcommand)]
enum AgentsSubcommand {
    /// Scan binaries in PATH and parse runtime into a discover snapshot.
    Discover {
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Optional models catalog JSON path. Uses bundled config when omitted.
        #[arg(long)]
        models_config: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Re-inspect a single agent runtime.
    Refresh {
        /// Agent adapter name (e.g. claude-code, hermes).
        agent: String,
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Optional models catalog JSON path. Uses bundled config when omitted.
        #[arg(long)]
        models_config: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Validate health of binaries, wrappers (rtk, vg, engram) and sandbox.
    Doctor {
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
enum ModelsSubcommand {
    /// Refresh the models catalog from a market feed.
    Refresh {
        /// Optional market feed JSON path. Uses bundled config or env when omitted.
        #[arg(long)]
        feed: Option<String>,
        /// Optional models catalog JSON path. Uses bundled config or env when omitted.
        #[arg(long)]
        catalog: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Export consolidated timestamped catalog snapshot to JSON.
    Snapshot {
        /// Optional output file path for snapshot JSON.
        #[arg(long)]
        output: Option<String>,
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Optional models catalog JSON path. Uses bundled config when omitted.
        #[arg(long)]
        models_config: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
enum ObserverSubcommand {
    /// Emit a dated snapshot of local agents/models to SGE Observer ingest endpoint.
    Emit {
        /// Observer ingestion endpoint URL. Defaults to https://sge-panel.humanbyte.net or ORQ_OBSERVER_ENDPOINT.
        #[arg(long)]
        endpoint: Option<String>,
        /// Observer host token file path. Defaults to ~/.config/sge-observer/agent-orchestrator.host-token or ORQ_OBSERVER_TOKEN_FILE.
        #[arg(long)]
        token_file: Option<String>,
        /// Build and preview event payload without performing HTTP request or requiring token.
        #[arg(long, default_value_t = false)]
        dry_run: bool,
        /// Optional output file path to write the formatted event JSON.
        #[arg(long)]
        output: Option<String>,
        /// Optional host IP address override. Defaults to 127.0.0.1.
        #[arg(long)]
        host_ip: Option<String>,
        /// Optional adapters registry JSON path. Uses bundled config when omitted.
        #[arg(long)]
        adapters_config: Option<String>,
        /// Optional models catalog JSON path. Uses bundled config when omitted.
        #[arg(long)]
        models_config: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Send an aggregated capacity snapshot (orq budget usage + RTK token savings) to SGE
    /// Observer's capacity endpoint (issue #33). Never fails the caller when Observer is
    /// unreachable -- the outcome is reported in the JSON output, not via process exit status.
    Snapshot {
        /// Observer ingestion endpoint URL. Defaults to https://sge-panel.humanbyte.net or ORQ_OBSERVER_ENDPOINT.
        #[arg(long)]
        endpoint: Option<String>,
        /// Observer host token file path. Defaults to ~/.config/sge-observer/agent-orchestrator.host-token or ORQ_OBSERVER_TOKEN_FILE.
        #[arg(long)]
        token_file: Option<String>,
        /// Build and preview the snapshot payload without performing the HTTP request or requiring a token.
        #[arg(long, default_value_t = false)]
        dry_run: bool,
        /// Optional output file path to write the formatted snapshot JSON.
        #[arg(long)]
        output: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Optional budget config JSON path (schema_version/currency/daily_limit_usd/monthly_limit_usd);
        /// uses bundled builtin (no limits, budget snapshots reported as not_reported) when omitted.
        #[arg(long)]
        budget_config: Option<String>,
        /// Skip shelling out to `rtk gain --format json` for the token savings metric.
        #[arg(long, default_value_t = false)]
        skip_rtk: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
enum QuotaCommand {
    /// Ingest or record a quota snapshot manually or from JSON.
    Record {
        /// Provider identifier (e.g., agy, claude-code, codex, hermes).
        #[arg(long)]
        provider: Option<String>,
        /// Quota scope/group (e.g., weekly, five_hour, session, daily).
        #[arg(long)]
        scope: Option<String>,
        /// Remaining quota percentage (0.0 - 100.0).
        #[arg(long)]
        remaining_pct: Option<f64>,
        /// Used quota percentage (0.0 - 100.0).
        #[arg(long)]
        used_pct: Option<f64>,
        /// Quota status (ok, quota_unknown, exceeded, warning, exhausted).
        #[arg(long)]
        status: Option<String>,
        /// Unix timestamp when the quota resets or refreshes.
        #[arg(long)]
        reset_at_unix: Option<u64>,
        /// Relative seconds until quota reset/refresh.
        #[arg(long)]
        reset_in_seconds: Option<u64>,
        /// Captured timestamp in unix seconds. Defaults to now.
        #[arg(long)]
        captured_at_unix: Option<u64>,
        /// Optional JSON metadata string or payload.
        #[arg(long)]
        metadata: Option<String>,
        /// Raw JSON string or @file.json containing single snapshot or array of snapshots.
        #[arg(long)]
        json: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Report latest quota snapshots per provider and scope.
    Report {
        /// Optional provider filter.
        #[arg(long)]
        provider: Option<String>,
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
enum StateCommand {
    /// Apply SQLite state migrations.
    Migrate {
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Report SQLite state status.
    Status {
        /// Optional state DB path. Uses ORQ_STATE_DB or default when omitted.
        #[arg(long)]
        db_path: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
}

pub async fn run_cli() -> Result<()> {
    color_eyre::install()?;

    let cli = Cli::parse();
    run_command(cli.command).await
}

async fn run_command(command: Commands) -> Result<()> {
    match command {
        Commands::Agents {
            command: None,
            format,
        } => {
            let profiles = profiles::default_profiles()?;
            print_json(format, &profiles)
        }
        Commands::Agents {
            command: Some(command),
            ..
        } => match command {
            AgentsSubcommand::Discover {
                adapters_config,
                models_config,
                db_path,
                format,
            } => {
                let report = commands::agents::run_discover(commands::agents::AgentsDiscoverArgs {
                    adapters_config,
                    models_config,
                    db_path,
                })
                .await?;
                print_json(format, &report)
            }
            AgentsSubcommand::Refresh {
                agent,
                adapters_config,
                models_config,
                db_path,
                format,
            } => {
                let report = commands::agents::run_refresh(commands::agents::AgentRefreshArgs {
                    agent,
                    adapters_config,
                    models_config,
                    db_path,
                })
                .await?;
                print_json(format, &report)
            }
            AgentsSubcommand::Doctor {
                adapters_config,
                format,
            } => {
                let report =
                    commands::agents::run_doctor(commands::agents::DoctorArgs { adapters_config })
                        .await?;
                print_doctor_report(format, &report)?;
                if report.exit_code != 0 {
                    std::process::exit(report.exit_code);
                }
                Ok(())
            }
        },
        Commands::Detect {
            adapters_config,
            models,
            models_config,
            format,
        } => {
            let report = commands::detect::run(commands::detect::DetectArgs {
                adapters_config,
                models,
                models_config,
            })
            .await?;
            print_json(format, &report)
        }
        Commands::Discover {
            adapters_config,
            models_config,
            db_path,
            format,
        } => {
            let report = discover::run(discover::DiscoverRequest {
                adapters_config: adapters_config.as_deref().map(std::path::Path::new),
                models_config: models_config.as_deref().map(std::path::Path::new),
                state_db_path: db_path.as_deref().map(std::path::Path::new),
            })
            .await?;
            print_json(format, &report)
        }
        Commands::Exec {
            agent,
            model,
            task_file,
            timeout,
            plan,
            apply,
            allow_gated_adapter,
            approve_model,
            approve_reason,
            correlation_id,
            task_id,
            policy_config,
            budget_config,
            adapters_config,
            models_config,
            task_kind,
            home_capabilities_config,
            task_capabilities_config,
            db_path,
            format,
        } => {
            let policy_config_path = policy_config.as_deref().map(std::path::Path::new);
            let policy = policy::load_config(policy_config_path).await?;
            let budget_config_path = budget_config.as_deref().map(std::path::Path::new);
            let budget = budget::load_config(budget_config_path).await?;
            let adapters_config_path = adapters_config.as_deref().map(std::path::Path::new);
            let (adapters_registry, _) = adapters::load_registry(adapters_config_path).await?;
            let models_config_path = models_config.as_deref().map(std::path::Path::new);
            let models_catalog = match models::load_catalog(models_config_path).await {
                Ok((catalog, _)) => Some(catalog),
                Err(_) => models::default_catalog().ok(),
            };
            let home_capabilities_path = home_capabilities_config
                .as_deref()
                .map(std::path::Path::new);
            let (home_capabilities, _) = home_sandbox::load_config(home_capabilities_path).await?;
            let task_capabilities_path = task_capabilities_config
                .as_deref()
                .map(std::path::Path::new);
            let (task_capabilities, _) = capabilities::load_config(task_capabilities_path).await?;

            let approval = policy::PolicyApproval {
                allow_gated_adapter,
                approve_model,
                approve_reason,
            };

            let receipt = if let Some(plan_file) = apply {
                exec::apply(exec::ApplyRequest {
                    plan_receipt_path: plan_file,
                    timeout_seconds: Some(timeout),
                    policy,
                    adapters_registry,
                    home_capabilities,
                    task_capabilities,
                    budget,
                    models_catalog,
                    state_db_path: db_path.clone(),
                })
                .await?
            } else {
                let agent = agent.ok_or_else(|| {
                    color_eyre::eyre::eyre!("missing required argument '--agent <AGENT>'")
                })?;
                let model = model.ok_or_else(|| {
                    color_eyre::eyre::eyre!("missing required argument '--model <MODEL>'")
                })?;
                let task_file = task_file.ok_or_else(|| {
                    color_eyre::eyre::eyre!("missing required argument '--task-file <TASK_FILE>'")
                })?;

                exec::run(exec::ExecRequest {
                    agent,
                    model,
                    task_file,
                    timeout_seconds: timeout,
                    plan,
                    approval,
                    correlation_id,
                    task_id,
                    policy,
                    adapters_registry,
                    task_kind: task_kind.unwrap_or_else(|| "unspecified".to_string()),
                    home_capabilities,
                    task_capabilities,
                    budget,
                    models_catalog,
                    state_db_path: db_path.clone(),
                })
                .await?
            };

            if receipt.executed {
                persist_exec_receipt(db_path.as_deref(), &receipt, "exec");
                record_exec_breaker_outcome(db_path.as_deref(), &receipt);
            }
            print_json(format, &receipt)
        }
        Commands::Models {
            agent,
            config,
            adapters_config,
            command,
            format,
        } => match command {
            Some(ModelsSubcommand::Refresh {
                feed,
                catalog,
                format: refresh_format,
            }) => {
                let summary = commands::models::run_refresh(commands::models::ModelsRefreshArgs {
                    feed,
                    catalog,
                })
                .await?;
                print_json(refresh_format, &summary)
            }
            Some(ModelsSubcommand::Snapshot {
                output,
                adapters_config: snapshot_adapters_config,
                models_config: snapshot_models_config,
                format: snapshot_format,
            }) => {
                let snapshot =
                    commands::models::run_snapshot(commands::models::ModelsSnapshotArgs {
                        output,
                        adapters_config: snapshot_adapters_config,
                        models_config: snapshot_models_config,
                    })
                    .await?;
                print_json(snapshot_format, &snapshot)
            }
            None => {
                let agent = agent.ok_or_else(|| {
                    color_eyre::eyre::eyre!("missing required argument '--agent <AGENT>'")
                })?;
                let report = commands::models::run(commands::models::ModelsArgs {
                    agent,
                    config,
                    adapters_config,
                })
                .await?;
                print_json(format, &report)
            }
        },
        Commands::Route {
            task_kind,
            config,
            allow_gated_adapter,
            approve_model,
            approve_reason,
            adapters_config,
            models_config,
            cert_dir,
            db_path,
            daily_availability_config,
            format,
        } => {
            let decision = commands::route::run(commands::route::RouteArgs {
                task_kind,
                config,
                allow_gated_adapter,
                approve_model,
                approve_reason,
                adapters_config,
                models_config,
                cert_dir,
                db_path,
                daily_availability_config,
            })
            .await?;
            print_json(format, &decision)
        }
        Commands::Certify {
            agent,
            model,
            task_kind,
            timeout,
            allow_gated_adapter,
            approve_model,
            approve_reason,
            correlation_id,
            output,
            policy_config,
            adapters_config,
            home_capabilities_config,
            task_capabilities_config,
            db_path,
            format,
        } => {
            let policy_config_path = policy_config.as_deref().map(std::path::Path::new);
            let policy = policy::load_config(policy_config_path).await?;
            let adapters_config_path = adapters_config.as_deref().map(std::path::Path::new);
            let (adapters_registry, _) = adapters::load_registry(adapters_config_path).await?;
            let home_capabilities_path = home_capabilities_config
                .as_deref()
                .map(std::path::Path::new);
            let (home_capabilities, _) = home_sandbox::load_config(home_capabilities_path).await?;
            let task_capabilities_path = task_capabilities_config
                .as_deref()
                .map(std::path::Path::new);
            let (task_capabilities, _) = capabilities::load_config(task_capabilities_path).await?;
            let approval = policy::PolicyApproval {
                allow_gated_adapter,
                approve_model,
                approve_reason,
            };
            let certificate = certify::run(certify::CertifyRequest {
                agent,
                model,
                task_kind,
                timeout_seconds: timeout,
                approval,
                correlation_id,
                output,
                policy,
                adapters_registry,
                home_capabilities,
                task_capabilities,
            })
            .await?;
            persist_exec_receipt(
                db_path.as_deref(),
                &certificate.receipt,
                &certificate.task_kind,
            );
            record_exec_breaker_outcome(db_path.as_deref(), &receipt_to_exec(&certificate.receipt));
            print_json(format, &certificate)
        }
        Commands::Quota { command } => match command {
            QuotaCommand::Record {
                provider,
                scope,
                remaining_pct,
                used_pct,
                status,
                reset_at_unix,
                reset_in_seconds,
                captured_at_unix,
                metadata,
                json,
                db_path,
                format,
            } => {
                let response = commands::quota::run_record(commands::quota::QuotaRecordArgs {
                    provider,
                    scope,
                    remaining_pct,
                    used_pct,
                    status,
                    reset_at_unix,
                    reset_in_seconds,
                    captured_at_unix,
                    metadata,
                    json,
                    db_path,
                })
                .await?;
                print_json(format, &response)
            }
            QuotaCommand::Report {
                provider,
                db_path,
                format,
            } => {
                let report = commands::quota::run_report(commands::quota::QuotaReportArgs {
                    provider,
                    db_path,
                })
                .await?;
                print_json(format, &report)
            }
        },
        Commands::State { command } => match command {
            StateCommand::Migrate { db_path, format }
            | StateCommand::Status { db_path, format } => {
                let path = db_path.as_deref().map(std::path::Path::new);
                let store = state::open(path)?;
                let status = store.status()?;
                print_json(format, &status)
            }
        },
        Commands::Smoke {
            agent,
            model,
            timeout,
            allow_gated_adapter,
            approve_model,
            approve_reason,
            correlation_id,
            policy_config,
            adapters_config,
            task_kind,
            home_capabilities_config,
            task_capabilities_config,
            db_path,
            format,
        } => {
            let policy_config_path = policy_config.as_deref().map(std::path::Path::new);
            let policy = policy::load_config(policy_config_path).await?;
            let adapters_config_path = adapters_config.as_deref().map(std::path::Path::new);
            let (adapters_registry, _) = adapters::load_registry(adapters_config_path).await?;
            let home_capabilities_path = home_capabilities_config
                .as_deref()
                .map(std::path::Path::new);
            let (home_capabilities, _) = home_sandbox::load_config(home_capabilities_path).await?;
            let task_capabilities_path = task_capabilities_config
                .as_deref()
                .map(std::path::Path::new);
            let (task_capabilities, _) = capabilities::load_config(task_capabilities_path).await?;
            let approval = policy::PolicyApproval {
                allow_gated_adapter,
                approve_model,
                approve_reason,
            };
            let receipt = smoke::run(
                agent,
                model,
                timeout,
                approval,
                correlation_id,
                policy,
                adapters_registry,
                task_kind.unwrap_or_else(|| "unspecified".to_string()),
                home_capabilities,
                task_capabilities,
            )
            .await?;
            persist_exec_receipt(db_path.as_deref(), &receipt, "smoke");
            record_exec_breaker_outcome(db_path.as_deref(), &receipt);
            print_json(format, &receipt)
        }
        Commands::Compliance {
            log,
            project,
            vault_path,
            kuzu_path,
            engram_bin,
            rtk_usage,
            engram_summary,
            vg_sync,
            agent,
            db_path,
            agents_path,
            handoffs_path,
            format,
        } => {
            let report = commands::compliance::run(compliance::ComplianceArgs {
                log,
                project,
                vault_path,
                kuzu_path,
                engram_bin,
                rtk_usage,
                engram_summary,
                vg_sync,
                agent,
                db_path,
                agents_path,
                handoffs_path,
            })
            .await?;

            print_compliance_report(format, &report)?;
            if report.exit_code != 0 {
                std::process::exit(report.exit_code);
            }
            Ok(())
        }
        Commands::CoordSet {
            project,
            active_issue,
            active_pr,
            branch,
            agent_id,
            model_id,
            runtime,
            receipt,
            status,
            next_action,
            timestamp,
            source_evidence,
            handoff_id,
            effort,
            db_path,
            format,
        } => {
            let store = state::open(db_path.as_deref().map(std::path::Path::new))?;
            let record = store.upsert_coordination(&state::CoordinationInput {
                project,
                active_issue,
                active_pr,
                branch,
                agent_id,
                model_id,
                runtime,
                receipt,
                status,
                next_action,
                timestamp,
                source_evidence,
                handoff_id,
                effort,
            })?;
            print_json(format, &record)
        }
        Commands::CoordGet {
            project,
            active_issue,
            status,
            agent_id,
            handoff_id,
            effort,
            db_path,
            format,
        } => {
            let store = state::open(db_path.as_deref().map(std::path::Path::new))?;
            let records = store.list_coordination(&state::CoordinationFilter {
                project,
                active_issue,
                status,
                agent_id,
                handoff_id,
                effort,
            })?;
            print_json(format, &records)
        }
        Commands::CoordRebuild { db_path, format } => {
            let store = state::open(db_path.as_deref().map(std::path::Path::new))?;
            let records = store.rebuild_coordination()?;
            print_json(format, &records)
        }
        Commands::Delegate {
            task,
            task_id,
            agent,
            model,
            handoff,
            repo_path,
            agents_dir,
            workspace,
            write_handoff,
            write_receipt,
            force,
            allow_gated_adapter,
            approve_model,
            approve_reason,
            execute,
            timeout,
            correlation_id,
            policy_config,
            budget_config,
            adapters_config,
            models_config,
            task_kind,
            home_capabilities_config,
            task_capabilities_config,
            db_path,
            coord_project,
            coord_issue,
            coord_pr,
            coord_branch,
            coord_next_action,
            format,
        } => {
            let output = commands::delegate::run(commands::delegate::DelegateArgs {
                task,
                task_id,
                agent,
                model,
                handoff,
                repo_path,
                agents_dir,
                workspace,
                write_handoff,
                write_receipt,
                force,
                allow_gated_adapter,
                approve_model,
                approve_reason,
                execute,
                timeout_seconds: timeout,
                correlation_id,
                policy_config,
                budget_config,
                adapters_config,
                models_config,
                task_kind,
                home_capabilities_config,
                task_capabilities_config,
                db_path: db_path.clone(),
            })
            .await?;
            persist_delegate_receipt(db_path.as_deref(), &output.receipt, "delegate")?;
            append_delegate_event(&output.receipt);
            ingest_delegate_receipts_best_effort(db_path.as_deref());
            persist_delegate_coordination(
                db_path.as_deref(),
                &output.receipt,
                coord_project,
                coord_issue,
                coord_pr,
                coord_branch,
                coord_next_action,
            )?;
            print_json(format, &output)
        }
        Commands::Score { command } => match command {
            ScoreSubcommand::Weights { format } => {
                let report = commands::score::run_weights().await?;
                print_score_weights(format, &report)?;
                Ok(())
            }
            ScoreSubcommand::List {
                agent,
                model,
                repo,
                task_type,
                limit,
                db_path,
                format,
            } => {
                let records = commands::score::run_list(commands::score::ScoreListArgs {
                    agent,
                    model,
                    repo,
                    task_type,
                    limit,
                    db_path,
                })
                .await?;
                print_json(format, &records)
            }
            ScoreSubcommand::IngestFromReceipts { db_path, format } => {
                let report =
                    commands::score::run_ingest(commands::score::ScoreIngestArgs { db_path })
                        .await?;
                print_json(format, &report)
            }
            ScoreSubcommand::Aggregate {
                agent,
                model,
                repo,
                task_type,
                db_path,
                format,
            } => {
                let agg = commands::score::run_aggregate(commands::score::ScoreAggregateArgs {
                    agent,
                    model,
                    repo,
                    task_type,
                    db_path,
                })
                .await?;
                print_json(format, &agg)
            }
        },
        Commands::Observer { command } => match command {
            ObserverSubcommand::Emit {
                endpoint,
                token_file,
                dry_run,
                output,
                host_ip,
                adapters_config,
                models_config,
                format,
            } => {
                let report = commands::observer::run_emit(commands::observer::ObserverEmitArgs {
                    endpoint,
                    token_file,
                    dry_run,
                    output,
                    host_ip,
                    adapters_config,
                    models_config,
                })
                .await?;
                print_json(format, &report)
            }
            ObserverSubcommand::Snapshot {
                endpoint,
                token_file,
                dry_run,
                output,
                db_path,
                budget_config,
                skip_rtk,
                format,
            } => {
                let report =
                    commands::observer::run_snapshot(commands::observer::ObserverSnapshotArgs {
                        endpoint,
                        token_file,
                        dry_run,
                        output,
                        db_path,
                        budget_config,
                        skip_rtk,
                    })
                    .await?;
                print_json(format, &report)
            }
        },
    }
}

fn print_score_weights(format: OutputFormat, report: &score::ScoreWeightsReport) -> Result<()> {
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(report)?);
        }
        OutputFormat::Text => {
            println!("=== Orq Composite Scoring Weights ===");
            println!("Formula: {}", report.formula);
            println!("Weights:");
            println!("  w1 (S_rec) = {:.2}", report.weights.w1);
            println!("  w2 (C_law) = {:.2}", report.weights.w2);
            println!("  w3 (Q_tech)= {:.2}", report.weights.w3);
            println!("  w4 (D_doc) = {:.2}", report.weights.w4);
            println!("  w5 (E_cost)= {:.2}", report.weights.w5);
            println!("  w6 (H_inv) = {:.2}", report.weights.w6);
            println!("--------------------------------------");
            println!("Metrics:");
            for m in &report.metrics_description {
                println!(
                    "  [{:6}] {:30} (weight: {:.2}) - {}",
                    m.code, m.name, m.weight, m.description
                );
            }
            println!("--------------------------------------");
            println!("Delegation Penalties (§3.9):");
            for p in &report.delegation_penalties {
                println!(
                    "  [{:9}] {:15} | Impact: {:+4.1} | {}",
                    p.status, p.verdict, p.impact, p.description
                );
            }
        }
    }
    Ok(())
}

fn receipt_to_exec(receipt: &receipt::ExecReceipt) -> receipt::ExecReceipt {
    receipt.clone()
}

fn print_doctor_report(format: OutputFormat, report: &runtime::DoctorReport) -> Result<()> {
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(report)?);
        }
        OutputFormat::Text => {
            println!("=== Orq Agents Doctor Report ===");
            println!("Doctor At:   {}", report.doctor_at);
            println!("Status:      {}", report.status);
            println!("Exit Code:   {}", report.exit_code);
            println!("--------------------------------");
            for c in &report.components {
                println!(
                    "[{:7}] {:20} | Status: {:7} | {}",
                    c.kind, c.name, c.health, c.details
                );
            }
        }
    }
    Ok(())
}

fn print_compliance_report(
    format: OutputFormat,
    report: &compliance::ComplianceReport,
) -> Result<()> {
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(report)?);
        }
        OutputFormat::Text => {
            println!("=== Agent Compliance Report ===");
            if let Some(ref agent) = report.agent {
                println!("Agent:       {}", agent);
            }
            println!("Status:      {:?}", report.status);
            println!("Exit Code:   {}", report.exit_code);
            println!("Summary:     {}", report.summary);
            println!("--------------------------------");
            if let Some(ref r) = report.checks.rtk_usage {
                println!(
                    "[rtk-usage]      Status: {:?} | Raw Invocations: {} | {}",
                    r.status, r.raw_invocations_count, r.message
                );
                for v in &r.violations {
                    println!(
                        "  - {}:{} | Binary: {} | Command: {}",
                        v.file, v.line, v.binary, v.raw_command
                    );
                }
            }
            if let Some(ref e) = report.checks.engram_summary {
                println!(
                    "[engram-summary] Status: {:?} | Target Date: {} | Project: {} | Summaries: {} | {}",
                    e.status, e.target_date, e.project, e.session_summaries_count, e.message
                );
            }
            if let Some(ref v) = report.checks.vg_sync {
                println!(
                    "[vg-sync]        Status: {:?} | Fresh: {} | {}",
                    v.status, v.is_fresh, v.message
                );
            }
            if let Some(ref pi) = report.checks.pi_supervision {
                println!("[pi-supervision] Status: {:?} | {}", pi.status, pi.summary);
                println!(
                    "  - [{:?}] guard_executable (Mandato 15): {}",
                    pi.guard_executable.status, pi.guard_executable.message
                );
                if !pi.guard_executable.evidence.is_empty() {
                    println!("    Evidence: {}", pi.guard_executable.evidence);
                }
                for check in &pi.checks {
                    println!("  - [{:?}] {}: {}", check.status, check.law, check.message);
                    if !check.evidence.is_empty() {
                        println!("    Evidence: {}", check.evidence);
                    }
                }
            }
        }
    }
    Ok(())
}

fn persist_exec_receipt(db_path: Option<&str>, receipt: &receipt::ExecReceipt, task_kind: &str) {
    let path = db_path.map(std::path::Path::new);
    let Ok(store) = state::open(path) else {
        return;
    };
    if let Err(err) = store.insert_receipt(receipt, task_kind) {
        eprintln!("warning: failed to persist execution receipt: {err}");
    }
}

fn persist_delegate_receipt(
    db_path: Option<&str>,
    receipt: &receipt::DelegateReceipt,
    task_kind: &str,
) -> Result<()> {
    let path = db_path.map(std::path::Path::new);
    let store = state::open(path)?;
    store.insert_delegate_receipt(receipt, task_kind)?;
    Ok(())
}

/// Dispara `score::ingest_from_delegate_receipts` tras persistir cada delegate receipt,
/// cerrando el lazo receipts -> empirical_history sin requerir `orq score
/// ingest-from-receipts` manual. No es fatal: un fallo aqui no debe invalidar una
/// delegacion que ya se persistio correctamente, igual que `persist_exec_receipt`.
fn ingest_delegate_receipts_best_effort(db_path: Option<&str>) {
    let path = db_path.map(std::path::Path::new);
    let store = match state::open(path) {
        Ok(store) => store,
        Err(err) => {
            eprintln!("warning: no se pudo abrir el store para ingest-from-receipts: {err}");
            return;
        }
    };
    if let Err(err) = score::ingest_from_delegate_receipts(&store) {
        eprintln!("warning: fallo el ingest automatico de delegate receipts: {err}");
    }
}

/// Registra el evento auditable de la delegacion en el event log JSONL
/// (issue #172). No es fatal: un fallo de disco/permiso se advierte por
/// stderr pero no aborta el comando, igual que `persist_exec_receipt`.
fn append_delegate_event(receipt: &receipt::DelegateReceipt) {
    let path = match event_log::resolve_log_path(None) {
        Ok(path) => path,
        Err(err) => {
            eprintln!("warning: no se pudo resolver la ruta del event log: {err}");
            return;
        }
    };
    let event = event_log::event_from_receipt(receipt);
    if let Err(err) = event_log::append_event(&path, &event) {
        eprintln!("warning: no se pudo registrar el evento de delegacion: {err}");
    }
}

fn persist_delegate_coordination(
    db_path: Option<&str>,
    receipt: &receipt::DelegateReceipt,
    project: Option<String>,
    active_issue: Option<String>,
    active_pr: String,
    branch: Option<String>,
    next_action: Option<String>,
) -> Result<()> {
    let (Some(project), Some(active_issue)) = (project, active_issue) else {
        return Ok(());
    };
    let branch = branch.ok_or_else(|| {
        color_eyre::eyre::eyre!(
            "--coord-branch is required when coordination projection is enabled"
        )
    })?;
    let next_action = next_action.ok_or_else(|| {
        color_eyre::eyre::eyre!(
            "--coord-next-action is required when coordination projection is enabled"
        )
    })?;
    let status = match receipt.status {
        receipt::DelegateStatus::Planned | receipt::DelegateStatus::CommandGenerated => "queued",
        receipt::DelegateStatus::Executed => "running",
        receipt::DelegateStatus::Validated => "succeeded",
        receipt::DelegateStatus::Blocked | receipt::DelegateStatus::Failed => "failed",
    };
    let input = state::CoordinationInput {
        project,
        active_issue,
        active_pr,
        branch,
        agent_id: receipt.agent.clone(),
        model_id: receipt.model.clone(),
        runtime: "orq-agent".to_string(),
        receipt: receipt.correlation_id.clone(),
        status: status.to_string(),
        next_action,
        timestamp: Some(receipt.started_at_unix),
        source_evidence: format!("delegate_receipts:{}", receipt.correlation_id),
        handoff_id: "".to_string(),
        effort: "".to_string(),
    };
    let store = state::open(db_path.map(std::path::Path::new))?;
    store.upsert_coordination(&input)?;
    Ok(())
}

fn record_exec_breaker_outcome(db_path: Option<&str>, receipt: &receipt::ExecReceipt) {
    let Some(outcome) = map_receipt_to_breaker_outcome(receipt) else {
        return;
    };
    let path = db_path.map(std::path::Path::new);
    let Ok(store) = state::open(path) else {
        return;
    };
    if let Err(err) = store.record_breaker_outcome(&receipt.agent, &receipt.model, outcome) {
        eprintln!("warning: failed to record circuit breaker outcome: {err}");
    }
}

fn map_receipt_to_breaker_outcome(receipt: &receipt::ExecReceipt) -> Option<state::BreakerOutcome> {
    match receipt.status {
        receipt::ExecStatus::Succeeded => Some(state::BreakerOutcome::Success),
        receipt::ExecStatus::TimedOut => Some(state::BreakerOutcome::TimedOut),
        receipt::ExecStatus::Failed | receipt::ExecStatus::SpawnFailed => {
            let is_auth =
                is_auth_failure(&receipt.stderr_tail) || is_auth_failure(&receipt.stdout_tail);
            if is_auth {
                Some(state::BreakerOutcome::Auth401)
            } else {
                Some(state::BreakerOutcome::AdapterError)
            }
        }
        receipt::ExecStatus::Blocked
        | receipt::ExecStatus::InvalidRequest
        | receipt::ExecStatus::Planned => None,
    }
}

fn is_auth_failure(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("401")
        || lower.contains("unauthorized")
        || lower.contains("authentication")
        || lower.contains("auth error")
        || lower.contains("auth failed")
        || lower.contains("invalid api key")
        || lower.contains("invalid_api_key")
        || lower.contains("permission_denied")
}

fn print_json<T: Serialize>(format: OutputFormat, value: &T) -> Result<()> {
    match format {
        OutputFormat::Json | OutputFormat::Text => {
            println!("{}", serde_json::to_string_pretty(value)?);
        }
    }
    Ok(())
}
