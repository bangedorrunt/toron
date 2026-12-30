# What is core of t3code

This is the list that `beside T3CODE follow` reads to judge what a change of t3code means here. It is the other way round from "these folders are core": every folder of code of t3code is judged once as `core`, `rows` (screens and parts that PARITY.md's rows follow by name) or `left out` with the reason, so that a new, moved or renamed folder that nobody has judged is named and counts as core until somebody judges it. It lives beside PARITY.md rather than inside it because PARITY.md's table is keyed by rows, not by t3code's folders, and this list has to cover every folder whether or not a row names it.

A key ending in `/` covers everything under that folder. A key without `/` covers only that exact path, so a container whose children are judged one by one covers none that is not named: a new child of `apps`, `apps/server`, `apps/server/src`, `packages`, `packages/client-runtime`, `packages/client-runtime/src`, `packages/shared`, `packages/shared/src`, `packages/contracts` or `infra` counts as core until judged. A key ending in `/*.ts` covers only the loose `.ts` files of that folder, not its subfolders. The longest matching key wins.

| Folder or file | Judgement | Why |
| --- | --- | --- |
| apps | rows | container of the product apps; its own children are judged below, and a new app counts as core |
| apps/desktop/ | rows | desktop shell with gnome-extension and resources: the screens and parts PARITY follows by name |
| apps/docs/ | left out | Astro documentation site with Sidebar.astro and public: docs, no product state |
| apps/marketing/ | left out | marketing site with astro.config.mjs and public: no product state |
| apps/mobile/ | rows | mobile app with deps and modules: screens and parts PARITY follows by name |
| apps/mobile-nitro/ | rows | Android Nitro app with Modules and android: screens and parts PARITY follows by name |
| apps/server | rows | container of the server app; its own children are judged below, and a new child counts as core |
| apps/server/stories/ | left out | storybook fixtures, not server state |
| apps/server/src | rows | container of server code; its folders and loose files are judged one by one, and a new child counts as core |
| apps/web/ | rows | web app with components and lib: screens and parts PARITY follows by name |
| apps/web/src/i18n/translations/ | left out | de.json, en.json and es.json: translated strings, not code |
| apps/mobile/src/i18n/translations/ | left out | de.json, en.json and es.json: translated strings, not code |
| packages | rows | container of the packages; each package is judged below, and a new package counts as core |
| packages/audio-cpp/ | left out | native audio capture behind voice input; toron has no voice |
| packages/client-runtime | rows | container of the client runtime; its src children are judged one by one, and a new child counts as core |
| packages/client-runtime/benchmarks/ | left out | runtime benchmarks, not client state |
| packages/client-runtime/src | rows | container of client runtime code; folders and loose files are judged one by one, and a new child counts as core |
| packages/client-runtime/src/*.ts | rows | loose modules such as appStore.ts, clock.ts and locales.ts: UI state and helpers PARITY follows by name |
| packages/client-runtime/src/locales/ | left out | locale strings, not client state |
| packages/client-runtime/src/authorization/ | core | index.ts, remote.ts and service.ts: who may sign in to a machine and what that grants |
| packages/client-runtime/src/composerEditor/ | rows | attachmentInsertion.ts, codeBlock.ts and draftHistory.ts: composer screens and drafts PARITY follows |
| packages/client-runtime/src/connection/ | core | backgroundUse.ts, catalog.ts and compatibility.ts: how the client holds a connection to a host |
| packages/client-runtime/src/device/ | core | androidFoldScene.ts, deviceFraming.ts and deviceMotion.ts: device identity and framing carried between hosts |
| packages/client-runtime/src/environment/ | rows | descriptor.ts, endpoint.ts and index.ts: environment screen descriptors |
| packages/client-runtime/src/errors/ | rows | errorTrace.ts and git.ts: how errors are shown in the screens |
| packages/client-runtime/src/mcpApps/ | core | host.ts: the host bridge that carries MCP app state |
| packages/client-runtime/src/operations/ | core | commands.ts, index.ts and projects.ts: operations sent to a host and their results |
| packages/client-runtime/src/platform/ | rows | capabilities.ts and hostYield.ts: platform differences behind the screens |
| packages/client-runtime/src/preview/ | rows | epubLocation.ts and serverBrowserStream.ts: preview display helpers |
| packages/client-runtime/src/relay/ | core | cloudAccountService.ts, discovery.ts and dpopProof.ts: cloud accounts and signed discovery across machines |
| packages/client-runtime/src/rpc/ | core | backgroundActivity.ts, client.ts and clientGroup.ts: the RPC that carries state between page and host |
| packages/client-runtime/src/state/ | core | archivedThreads.ts and assetUrlMinter.ts: thread and asset state shared across the client |
| packages/client-runtime/src/voice-input/ | left out | controller.ts, destination.ts and environment.ts: voice capture; toron has no voice |
| packages/client-runtime/src/work-log/ | rows | attemptNodes.ts and commandArguments.ts: how a command log is shown |
| packages/client-runtime/src/zip/ | rows | boundedZip.ts and encryptedZip.ts: archive display helpers |
| packages/contracts | core | container of the wire contracts; its src is judged as one whole |
| packages/contracts/src/ | core | acpRegistry.ts, agentSessions.ts and auth.ts: types server and page both speak, so a change shifts the wire |
| packages/effect-acp/ | left out | ACP effect runtime behind provider-acp; PARITY follows the harness by name, not this adapter |
| packages/effect-codex-app-server/ | left out | Codex app-server effect runtime behind its provider; not core state |
| packages/issue-tracker-jira/ | left out | Jira client and GraphQL schema; toron has its own asks |
| packages/issue-tracker-linear/ | left out | Linear client and schema; toron has its own asks |
| packages/provider-acp/ | rows | ACP harness adapter named by PARITY rows |
| packages/provider-acp-registry/ | core | registry that resolves ACP providers and their agents, common to all harnesses |
| packages/provider-copilot/ | rows | Copilot harness named by PARITY rows |
| packages/provider-core/ | core | common provider part with Drivers and acp shared by every harness, not one harness |
| packages/provider-cursor/ | left out | Cursor harness; not kept here |
| packages/provider-fx/ | left out | internal fx harness; not kept here |
| packages/provider-kiro/ | left out | Kiro harness; not kept here |
| packages/provider-muse/ | left out | Muse harness; not kept here |
| packages/provider-opencode/ | rows | OpenCode harness named by PARITY rows |
| packages/provider-pi/ | rows | Pi harness named by PARITY rows |
| packages/provider-testing/ | left out | provider test fixtures only |
| packages/secret-provider-core/ | core | common secret-provider part shared by all secret stores |
| packages/secret-provider-definitions/ | core | secret-provider contract both server and providers speak |
| packages/secret-provider-onepassword/ | left out | 1Password integration; toron keeps its own secrets |
| packages/shared | rows | container of shared helpers; its src children are judged one by one, and a new child counts as core |
| packages/shared/src | rows | container of shared helpers; its children are judged one by one, and a new child counts as core |
| packages/shared/src/*.ts | rows | AgentScope.ts, markdown*.ts and keybindings.ts: helpers for screens and diff classification PARITY follows |
| packages/shared/src/htmlRender/ | rows | shared HTML rendering helpers behind previews and citations, not core state |
| packages/shared/src/testing/ | left out | test helpers shared between packages |
| packages/source-control-azure-devops/ | left out | Azure DevOps integration; left out |
| packages/source-control-bitbucket/ | left out | Bitbucket integration; left out |
| packages/source-control-bitbucket-data-center/ | left out | Bitbucket Data Center integration; left out |
| packages/source-control-core/ | core | common source-control part shared by all providers |
| packages/source-control-cursor-origin/ | left out | Cursor source-control integration; left out |
| packages/source-control-definitions/ | core | source-control contract shared by server and providers |
| packages/source-control-forgejo/ | left out | Forgejo integration; left out |
| packages/source-control-gitcafe/ | left out | GitCafe integration; left out |
| packages/source-control-github/ | rows | GitHub integration named by PARITY rows |
| packages/source-control-gitlab/ | rows | GitLab integration named by PARITY rows |
| packages/source-control-tanstack-source/ | left out | TanStack Source integration; left out |
| packages/source-control-testing/ | left out | test helpers for source control only |
| packages/ssh/ | left out | t3code SSH client; toron reaches machines its own way |
| packages/tailscale/ | left out | Tailscale client; left out |
| packages/terminal-ghostty/ | left out | Ghostty terminal integration; left out |
| infra | rows | container of deployed services; its children are judged below |
| infra/relay/ | core | relay service with src and migrations: carries join requests and messages between machines and page |
| infra/state-key/ | left out | state-key deployment config, not product state |
| infra/status/ | left out | status page deployment, not product state |
| infra/task-cache/ | left out | task cache deployment, not product state |
| docs/ | left out | internals, operations and user docs, no product code |
| assets/ | left out | dev, nightly and prod icons and assets |
| packaging/ | left out | AUR packaging scripts |
| patches/ | left out | patches applied to installed dependencies |
| scripts/ | left out | build and release scripts, not server state |
| skills/ | left out | t3-workflows skill definitions, not server state |
| evals/ | left out | evaluation suites, not product code |
| native/ | left out | apple-speech, browser-secret and hyprland-snap-shot: helpers for left-out features |
| oxlint-plugin-t3code/ | left out | lint rules for t3code's own repo, not product state |
| apps/server/src/assets/ | left out | AssetAccess.ts, AssetSigner.ts and AttachmentUpload.ts: signed asset access behind previews, not core state |
| apps/server/src/auth/ | core | EnvironmentAuth.ts, EnvironmentAuthPolicy.ts and McpOAuth.ts: which identities may enter an environment and what they may do |
| apps/server/src/background/ | rows | BackgroundPolicy.ts, HostPowerMonitor.ts and KeepAwake.ts: background-work policy behind the screens |
| apps/server/src/checkpointing/ | core | CheckpointDiffQuery.ts, CheckpointStore.ts and Diffs.ts: stored checkpoints and the diffs between them |
| apps/server/src/cli/ | left out | acpMcpBridge.ts, app.ts and auth.ts: t3code's own command line and service installer; toron has its own |
| apps/server/src/cloud/ | core | CliState.ts, CliTokenManager.ts and CloudLink.ts: cloud account and token state shared across machines |
| apps/server/src/desktopUpdate/ | left out | DesktopAppUpdate.ts and DesktopUpdateMarker.ts: desktop updater, not thread state |
| apps/server/src/device/ | core | AgentDeviceShim.ts, AgentDeviceTarget.ts and DeviceActions.ts: which device an agent or user is on, carried between machines |
| apps/server/src/diagnostics/ | left out | HistoryReads.ts, ProcessDiagnostics.ts and ProcessResourceMonitor.ts: diagnostics collection, not state that runs the product |
| apps/server/src/environment/ | core | DirectEndpoints.ts, PrivateNetworkListener.ts and RemoteOpenTargets.ts: endpoints carrying state between machine and page |
| apps/server/src/feedback/ | left out | FeedbackList.ts, FeedbackReport.ts and FeedbackService.ts: feedback submission, not core state |
| apps/server/src/git/ | rows | GitManager.ts, GitWorkflowService.ts and detachStackFrame.ts: git operations behind the rows PARITY follows |
| apps/server/src/guest/ | core | GuestShareService.ts, guestAttachments.ts and guestView.ts: shared-thread access and guest identity |
| apps/server/src/htmlRender/ | rows | HtmlRender.ts, headlessChrome.ts and publicProxy.ts: HTML preview rendering, not core state |
| apps/server/src/issue/ | rows | IssueService.ts, IssueTrackerConnections.ts and IssueTrackerHostLive.ts: issue lists and links PARITY follows |
| apps/server/src/mcp/ | core | AgentMcpServers.ts, CommandRelay.ts and toolkits/: the tools agents may call and how they reach the server |
| apps/server/src/mcpApps/ | rows | McpAppModelContext.ts, McpAppRequests.ts and McpAppSnapshot.ts: MCP app display and requests |
| apps/server/src/milestones/ | rows | MilestoneEvents.ts, MilestoneHub.ts and OrchestrationMilestones.ts: milestone display in a thread |
| apps/server/src/observability/ | left out | Attributes.ts, BrowserTraceCollector.ts and DefectReporter.ts: tracing and defect reports, not state |
| apps/server/src/orchestration-v2/ | core | AgentPullRequestEnds.ts, BackgroundCompaction.ts and Adapters/: the server's orchestration of turns, subagents and compaction |
| apps/server/src/peer/ | core | PeerClientPairing.ts, PeerForwarding.ts and handoff/: pairing and handoff between machines |
| apps/server/src/persistence/ | core | AuthSessions.ts, DatabaseStorage.ts and Migrations/: stored sessions and database state across restarts |
| apps/server/src/policy/ | core | ManagedPolicy.ts, managedLimits.ts and managedProviders.ts: managed limits and provider policy enforced on the server |
| apps/server/src/preview/ | left out | Manager.ts, PdfDocumentNavigation.ts and DesktopBrowserChannel.ts: preview documents and browser tabs, not core state |
| apps/server/src/process/ | left out | NonBlockingSpawner.ts, ProcessLauncher.ts and SpawnWorker.ts: t3code's own process spawner; toron runs its own |
| apps/server/src/project/ | core | AgentSessionImporter.ts, AgentSessionJson.ts and AgentSessionScanner.ts: project and agent-session state the server keeps |
| apps/server/src/provider/ | core | AcpRegistrySessions.ts, AntigravityAuth.ts and Drivers/: common provider part, not one harness |
| apps/server/src/pullRequest/ | rows | PullRequestProviderRegistry.ts, PullRequestReadCache.ts and PullRequestReviewGuideService.ts: pull-request views and guides |
| apps/server/src/relay/ | core | AgentAwarenessRelay.ts, HeldHooksWaker.ts and relayEnvironmentClient.ts: server-side relay of agent activity and hooks |
| apps/server/src/resourceTelemetry/ | left out | DesktopTelemetryReceiver.ts, HostResources.ts and Model.ts: resource telemetry, not core state |
| apps/server/src/review/ | rows | ReviewService.ts: review guides and comments behind the rows |
| apps/server/src/scheduledTasks/ | core | Schedule.ts, ScheduledTaskService.ts and RelayDeliveryProof.ts: stored tasks and when they run |
| apps/server/src/scheduling/ | core | DueHint.ts, HostTimeZone.ts and Scheduler.ts: the scheduler and due times |
| apps/server/src/secrets/ | core | SecretCheck.ts, SecretRequests.ts and SecretResolver.ts: resolving secrets for providers and MCP |
| apps/server/src/sourceControl/ | rows | AgentSourceControlEnvironment.ts, ServerSourceControlHost.ts and SourceControlDiscovery.ts: source-control screens and discovery |
| apps/server/src/speech/ | left out | CloudSpeech.ts, LocalSpeechSynthesis.ts and MathSpeech.ts: speech and read-aloud; toron has no voice |
| apps/server/src/telemetry/ | left out | AnalyticsService.ts, DelegatedTaskAnalytics.ts and FeatureUsage.ts: analytics and usage reporting, not core state |
| apps/server/src/terminal/ | core | Manager.ts, NodePtyAdapter.ts and OutputProtocol.ts: terminal sessions and output carried to the page |
| apps/server/src/testUtils/ | left out | gitConfig.setup.ts, managedServiceEnv.setup.ts and processProbe.ts: test setup helpers only |
| apps/server/src/textGeneration/ | rows | AntigravityTextGeneration.ts, ClaudeTextGeneration.ts and CodexTextGeneration.ts: title and text generation behind rows |
| apps/server/src/triage/ | rows | TriageService.ts, triagePrompt.ts and triageSession.ts: triage views and prompts |
| apps/server/src/usage/ | left out | CodexSampleUsage.ts, CodexUsageHistory.ts and UsageLimitSources.ts: usage accounting and limits display, not core state |
| apps/server/src/utils/ | rows | subscribeBeforeSnapshot.ts: small helper used by the row-level code |
| apps/server/src/vcs/ | rows | CheckoutCloner.ts, GitVcsDriver.ts and GitVcsDriverCore.ts: checkout and VCS behind the rows |
| apps/server/src/workflows/ | core | WorkflowAgentLinks.ts, WorkflowAgentThreads.ts and WorkflowAgents.ts: threads and state that workflow agents run in |
| apps/server/src/workspace/ | core | IgnorePatterns.ts, KnownWorkspaces.ts and LayoutCommandApprovalWrites.ts: which folders and files count as the workspace |
| apps/server/src/wrapped/ | rows | WrappedService.ts and modelNames.ts: Wrapped report screens |
| apps/server/src/AsarSafeFileSystem.ts | rows | layer in AsarSafeFileSystem.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/attachmentPaths.ts | rows | hasVersionedText in attachmentPaths.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/attachmentStore.test.ts | rows | attachmentStore.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/attachmentStore.ts | rows | ATTACHMENT_ID_THREAD_SEGMENT_MAX_CHARS in attachmentStore.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/bin.ts | rows | bin.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/binCli.test.ts | rows | binCli.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/binCli.ts | left out | t3code's own CLI entry; toron has its own command line |
| apps/server/src/binMain.ts | left out | t3code's own binary main; toron has its own |
| apps/server/src/bootstrap.test.ts | rows | bootstrap.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/bootstrap.ts | core | starts the server and its world state on boot |
| apps/server/src/claude-history-worker.ts | rows | claude-history-worker.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/claudeHistoryWorker.ts | rows | runClaudeHistoryWorker in claudeHistoryWorker.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/claudeModelOptions.test.ts | rows | claudeModelOptions.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/claudeModelOptions.ts | rows | compileClaudeModelSelection in claudeModelOptions.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/cliAuthFormat.ts | left out | formats CLI sign-in messages |
| apps/server/src/cliCompileCache.ts | left out | cache of compiled CLI code |
| apps/server/src/cliVersion.ts | left out | prints the t3code CLI version |
| apps/server/src/codexModelOptions.ts | rows | getCodexServiceTierOptionValue in codexModelOptions.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/compileCache.ts | left out | cache of compiled server code |
| apps/server/src/config.ts | core | holds the server configuration read at startup |
| apps/server/src/entrypoint.test.ts | rows | entrypoint.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/entrypoint.ts | rows | isEntrypoint in entrypoint.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/environmentTheme.test.ts | rows | environmentTheme.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/environmentTheme.ts | rows | MAX_THEME_FILE_BYTES in environmentTheme.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/eventStreamResponse.ts | rows | eventStreamResponse in eventStreamResponse.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/homeWidgets.test.ts | rows | homeWidgets.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/homeWidgets.ts | rows | HomeWidgetService in homeWidgets.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/http.test.ts | rows | http.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/http.ts | core | answers HTTP requests that carry state to the page |
| apps/server/src/httpClientErrors.ts | rows | UNTRUSTED_CERTIFICATE_CODES in httpClientErrors.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/httpCompression.test.ts | rows | httpCompression.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/httpConditional.ts | rows | matchesIfNoneMatch in httpConditional.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/httpCors.ts | rows | browserApiCorsAllowedMethods in httpCors.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/httpResponseErrorGuard.test.ts | rows | httpResponseErrorGuard.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/httpResponseErrorGuard.ts | rows | guardHttpResponseWriteErrors in httpResponseErrorGuard.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/imageMime.test.ts | rows | imageMime.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/imageMime.ts | rows | SAFE_IMAGE_FILE_EXTENSIONS in imageMime.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/keybindings.test.ts | rows | keybindings.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/keybindings.ts | rows | ResolvedKeybindingFromConfig in keybindings.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/launcherWatch.test.ts | rows | launcherWatch.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/launcherWatch.ts | rows | stopOnLauncherLoss in launcherWatch.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/legacyServerOwner.ts | core | decides which process owns the server after an upgrade |
| apps/server/src/loopbackClaim.ts | core | claims the loopback port so only one server owns it |
| apps/server/src/mcpServerSecrets.ts | core | holds secrets passed to MCP servers |
| apps/server/src/noCopyOnWrite.ts | left out | file-system copy-on-write check for t3code's own launcher |
| apps/server/src/os-jank.test.ts | rows | os-jank.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/os-jank.ts | left out | measures host jank for t3code's diagnostics |
| apps/server/src/outboundHttp.test.ts | rows | outboundHttp.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/outboundHttp.ts | rows | loadUndici in outboundHttp.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/processRunner.test.ts | rows | processRunner.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/processRunner.ts | rows | ProcessSpawnError in processRunner.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/rawAsset.ts | rows | rawAsset in rawAsset.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/requestUrl.ts | rows | requestUrl in requestUrl.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/rpcInitialItems.ts | core | builds the first items sent to a page over RPC |
| apps/server/src/server.ts | core | the server entry point that wires the world together |
| apps/server/src/serverActivation.ts | core | activates a server for a project or machine |
| apps/server/src/serverLifecycleEvents.ts | core | events on server start and shutdown |
| apps/server/src/serverLogger.test.ts | rows | serverLogger.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/serverLogger.ts | rows | layer in serverLogger.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/serverOwnerMachine.test.ts | rows | serverOwnerMachine.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/serverOwnerMachine.ts | core | which machine owns this server |
| apps/server/src/serverOwnership.ts | core | ownership file and lock of the server |
| apps/server/src/serverRuntimeStartup.test.ts | rows | serverRuntimeStartup.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/serverRuntimeStartup.ts | rows | ServerRuntimeStartupError in serverRuntimeStartup.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/serverRuntimeState.test.ts | rows | serverRuntimeState.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/serverRuntimeState.ts | core | runtime state kept across restarts |
| apps/server/src/serverSettings.test.ts | rows | serverSettings.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/serverSettings.ts | core | settings that change how the server runs |
| apps/server/src/serverStartup.ts | core | the startup sequence of the server |
| apps/server/src/serviceLauncher.test.ts | rows | serviceLauncher.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/serviceLauncher.ts | rows | registerServiceTask in serviceLauncher.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/settingsSecrets.ts | core | secrets stored with the server settings |
| apps/server/src/socketHeartbeat.test.ts | rows | socketHeartbeat.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/socketHeartbeat.ts | core | keepalive of the socket between server and page |
| apps/server/src/startup.raw.html | rows | startup.raw.html: server helper behind the screens and checks PARITY follows |
| apps/server/src/startupAccess.test.ts | rows | startupAccess.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/startupAccess.ts | rows | isLoopbackHost in startupAccess.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/storageCleanup.test.ts | rows | storageCleanup.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/storageCleanup.ts | left out | cleans old package storage, not thread state |
| apps/server/src/watchDirectoryReplacements.test.ts | rows | watchDirectoryReplacements.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/watchDirectoryReplacements.ts | rows | DirectoryWatchBackend in watchDirectoryReplacements.ts: server helper behind the screens and checks PARITY follows |
| apps/server/src/worktreesDirectory.ts | core | where worktree folders live and are named |
| apps/server/src/ws.test.ts | rows | ws.test.ts: test of a server helper, named by the loose-file rule |
| apps/server/src/ws.ts | core | the websocket carrying state between server and page |
| apps/server/src/zipArchive.ts | rows | openZipArchive in zipArchive.ts: server helper behind the screens and checks PARITY follows |
