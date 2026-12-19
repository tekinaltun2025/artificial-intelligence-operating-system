import type {
  A2AMessage,
  AgentConfig,
  AgentResponse,
  AgentTurnRequest,
  AmbientEvent,
  AmbientTriggerRule,
  ApprovalToken,
  AudioListResult,
  BackgroundJob,
  BluetoothListResult,
  CardAction,
  CatalogInstallItemResult,
  CatalogInstallResult,
  CatalogPackage,
  DiskInstallResult,
  DisplayListResult,
  FsListResult,
  HardwareInfoResult,
  InstalledApp,
  IpcNotificationMethod,
  IpcRequestMethod,
  JsonRpcNotification,
  JsonRpcRequest,
  JsonRpcResponse,
  KernelStats,
  LlmTestResult,
  McpServerEntry,
  McpToolDef,
  MemorySearchHit,
  MemorySearchResponse,
  MemoryStats,
  PhysicalDisk,
  RecordingStatusResult,
  RecordingStopResult,
  ScreenAnalysisResult,
  SemanticViewResult,
  SnapshotInfo,
  SurfaceCommand,
  SystemMetricsResult,
  SystemTelemetry,
  VaultEntry,
  VoiceModelStatus,
  VoiceModelsFetchResult,
  VoiceStateNotificationParams,
  WifiConnectResult,
  WifiScanResult,
} from '../types/protocol';

export type ConnectionMode = 'connecting' | 'live' | 'demo';

export type NotificationHandler = (notification: JsonRpcNotification) => void;
export type ConnectionListener = (mode: ConnectionMode, endpoint: string) => void;

export const DEFAULT_MCP_TOOLS: McpToolDef[] = [
  {
    name: 'flatpak.list_apps',
    description: 'List installed Flatpak desktop applications',
    risk_tier: 0,
  },
  {
    name: 'flatpak.install_app',
    description: 'Install a Flatpak application (Tier 1 PolicyEngine gated)',
    risk_tier: 1,
  },
  {
    name: 'screen.capture_context',
    description: 'Capture current screen context via grim/portal (Tier 1 PolicyEngine gated)',
    risk_tier: 1,
  },
  {
    name: 'notes.quick_capture',
    description: 'Append a timestamped markdown note to quick-notes.md',
    risk_tier: 0,
  },
];

export const DEFAULT_PACKAGE_CATALOG: CatalogPackage[] = [
  // 1. AI Kodlama Ajanları (8)
  {
    id: 'claude-code',
    name: 'Claude Code',
    category: 'AI Kodlama Ajanları',
    description: 'Anthropic terminal tabanlı otonom kodlama ajanı CLI aracı.',
    method: 'npm',
    source: '@anthropic-ai/claude-code',
    default_selected: true,
  },
  {
    id: 'antigravity',
    name: 'Antigravity (agy)',
    category: 'ai-agents',
    description: 'Google Antigravity ajan orkestrasyon CLI ve çalışma ortamı.',
    method: 'custom_url',
    source: 'https://antigravity.google/install.sh',
    default_selected: false,
  },
  {
    id: 'opencode',
    name: 'OpenCode',
    category: 'AI Kodlama Ajanları',
    description: 'Çoklu model destekli açık kaynak terminal kodlama ajanı.',
    method: 'npm',
    source: 'opencode-ai',
    default_selected: true,
  },
  {
    id: 'codex',
    name: 'OpenAI Codex',
    category: 'ai-agents',
    description: 'OpenAI Codex CLI yerel kod üretimi ve düzenleme ajanı.',
    method: 'npm_global',
    source: '@openai/codex',
    default_selected: false,
  },
  {
    id: 'hermes',
    name: 'Hermes',
    category: 'AI Kodlama Ajanları',
    description: 'NousResearch Hermes otonom ajan ve araç yürütme paketi.',
    method: 'pip',
    source: 'hermes-agent',
    default_selected: false,
  },
  {
    id: 'openclaw',
    name: 'OpenClaw',
    category: 'AI Kodlama Ajanları',
    description: 'Sürekli çalışan kişisel asistan ve ajan geçidi.',
    method: 'npm',
    source: 'openclaw',
    default_selected: false,
  },
  {
    id: 'herdr',
    name: 'Herdr',
    category: 'ai-agents',
    description: 'Çoklu AI kodlama ajanı terminal çalışma zamanı ve çoklayıcı.',
    method: 'curl_script',
    source: 'https://herdr.dev/install.sh',
    default_selected: false,
  },
  {
    id: 'claude-core-free',
    name: 'Claude Code Router',
    category: 'ai-agents',
    description: 'Claude Code için çoklu/ücretsiz LLM uç nokta yönlendirici CLI.',
    method: 'npm_global',
    source: '@musistudio/claude-code-router',
    default_selected: false,
  },

  // 2. Yerel LLM & Fine-Tuning (6)
  {
    id: 'ollama',
    name: 'Ollama',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Yerel GGUF/LLM modellerini tek komutla çalıştıran servis.',
    method: 'curl',
    source: 'https://ollama.com/install.sh',
    default_selected: true,
  },
  {
    id: 'lm-studio',
    name: 'LM Studio',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Yerel LLM indirme, nicemleme ve API sunucusu masaüstü paketi.',
    method: 'appimage',
    source: 'lmstudio.ai/LM_Studio.AppImage',
    default_selected: false,
  },
  {
    id: 'openwebui',
    name: 'Open WebUI',
    category: 'local-llm',
    description: 'Ollama ve OpenAI uyumlu modeller için yerel web arayüzü.',
    method: 'docker_image',
    source: 'ghcr.io/open-webui/open-webui:main',
    default_selected: false,
  },
  {
    id: 'unsloth',
    name: 'Unsloth',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Düşük VRAM tüketimli hızlı LoRA/QLoRA model ince ayarı.',
    method: 'pip',
    source: 'unsloth',
    default_selected: false,
  },
  {
    id: 'bionci',
    name: 'BionicGPT',
    category: 'local-llm',
    description: 'Açık kaynak kendi kendine barındırılan yerel AI sohbet ve RAG platformu.',
    method: 'custom_url',
    source: 'https://github.com/bionic-gpt/bionic-gpt',
    default_selected: false,
  },
  {
    id: 'tekno-router',
    name: 'LiteLLM Router',
    category: 'local-llm',
    description: 'Yerel ve bulut 100+ LLM sağlayıcı arasında OpenAI uyumlu akıllı yönlendirici.',
    method: 'pip_venv',
    source: 'litellm',
    default_selected: false,
  },

  // 3. Geliştirme & Otomasyon (5)
  {
    id: 'vscode',
    name: 'VS Code',
    category: 'Geliştirme & Otomasyon',
    description: 'Visual Studio Code geliştirme ortamı (Microsoft APT deposu).',
    method: 'apt',
    source: 'code',
    default_selected: true,
  },
  {
    id: 'chrome',
    name: 'Google Chrome (Son Sürüm)',
    category: 'dev-tools',
    description: 'Google Chrome kararlı son sürüm web tarayıcı ve DevTools.',
    method: 'deb_url',
    source: 'https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb',
    default_selected: false,
  },
  {
    id: 'magnitude',
    name: 'Magnitude',
    category: 'Geliştirme & Otomasyon',
    description: 'Görsel AI destekli uçtan uca tarayıcı test ve otomasyon çerçevesi.',
    method: 'npm',
    source: 'magnitude-test',
    default_selected: false,
  },
  {
    id: 'hex',
    name: 'GHex',
    category: 'dev-tools',
    description: 'GNOME ikili dosya ve hex düzenleyici (resmi APT paketi).',
    method: 'apt',
    source: 'ghex',
    default_selected: false,
  },
  {
    id: 'kickside',
    name: 'KickSide (Wippy)',
    category: 'dev-tools',
    description: 'KickSide kendi kendine barındırılan AI çalışma zamanı ve Wippy CLI.',
    method: 'curl_script',
    source: 'https://hub.wippy.ai/install.sh',
    default_selected: false,
  },

  // 4. Sistem & Uzak Erişim (3)
  {
    id: 'remmina',
    name: 'Remmina',
    category: 'Sistem & Uzak Erişim',
    description: 'RDP, VNC, SPICE ve SSH destekli uzak masaüstü istemcisi.',
    method: 'apt',
    source: 'remmina',
    default_selected: false,
  },
  {
    id: 'gparted',
    name: 'GParted',
    category: 'Sistem & Uzak Erişim',
    description: 'Grafiksel disk bölümleme ve dosya sistemi yönetim aracı.',
    method: 'apt',
    source: 'gparted',
    default_selected: false,
  },
  {
    id: 'tailscale',
    name: 'Tailscale',
    category: 'Sistem & Uzak Erişim',
    description: 'WireGuard tabanlı sıfır yapılandırmalı mesh VPN ağı.',
    method: 'apt',
    source: 'tailscale',
    default_selected: true,
  },
];

interface PendingRpc {
  resolve: (value: unknown) => void;
  reject: (err: Error) => void;
  timer: number;
}

function makeId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }
  return `rpc-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

export class AiosIpcClient {
  private ws: WebSocket | null = null;
  private reconnectTimer: number | null = null;
  private manuallyDisconnected = false;
  private readonly endpoint: string;
  private mode: ConnectionMode = 'connecting';
  private pending = new Map<string, PendingRpc>();
  private notificationListeners = new Set<NotificationHandler>();
  private connectionListeners = new Set<ConnectionListener>();
  private demoBatteryPercent = 84;
  private demoConfig: AgentConfig = {
    air_gapped_mode: true,
    local_llm_url: 'http://127.0.0.1:8080/v1/chat/completions',
    cloud_llm_url: '',
    wake_word_enabled: true,
  };

  constructor(endpoint?: string) {
    const envUrl =
      (import.meta as ImportMeta & { env?: Record<string, string | undefined> }).env
        ?.VITE_AIOS_WS_URL;
    this.endpoint = endpoint ?? envUrl ?? 'ws://127.0.0.1:7420/rpc';
  }

  getConnectionMode(): ConnectionMode {
    return this.mode;
  }

  getEndpoint(): string {
    return this.endpoint;
  }

  private scheduleReconnect(): void {
    if (this.manuallyDisconnected || this.reconnectTimer !== null) return;
    if (typeof window === 'undefined') return;
    this.reconnectTimer = window.setTimeout(() => {
      this.reconnectTimer = null;
      if (!this.manuallyDisconnected && (!this.ws || this.ws.readyState === WebSocket.CLOSED)) {
        this.connect();
      }
    }, 2000);
  }

  connect(): void {
    this.manuallyDisconnected = false;
    if (this.reconnectTimer !== null) {
      window.clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    if (typeof WebSocket === 'undefined') {
      this.setMode('demo');
      return;
    }
    if (this.ws && (this.ws.readyState === WebSocket.OPEN || this.ws.readyState === WebSocket.CONNECTING)) {
      return;
    }

    this.setMode('connecting');
    try {
      const socket = new WebSocket(this.endpoint);
      this.ws = socket;

      const connectTimeout = window.setTimeout(() => {
        if (socket.readyState !== WebSocket.OPEN) {
          socket.close();
          this.setMode('demo');
          this.scheduleReconnect();
        }
      }, 2500);

      socket.onopen = () => {
        window.clearTimeout(connectTimeout);
        this.setMode('live');
      };

      socket.onmessage = (event) => {
        this.handleMessage(String(event.data));
      };

      socket.onerror = () => {
        window.clearTimeout(connectTimeout);
        this.setMode('demo');
        this.scheduleReconnect();
      };

      socket.onclose = () => {
        window.clearTimeout(connectTimeout);
        this.ws = null;
        for (const [id, entry] of this.pending.entries()) {
          window.clearTimeout(entry.timer);
          entry.reject(new Error('IPC bağlantısı kapandı'));
          this.pending.delete(id);
        }
        this.setMode('demo');
        this.scheduleReconnect();
      };
    } catch {
      this.setMode('demo');
      this.scheduleReconnect();
    }
  }

  disconnect(): void {
    this.manuallyDisconnected = true;
    if (this.reconnectTimer !== null) {
      window.clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }
    this.setMode('demo');
  }

  onNotification(handler: NotificationHandler): () => void {
    this.notificationListeners.add(handler);
    return () => {
      this.notificationListeners.delete(handler);
    };
  }

  onConnectionChange(handler: ConnectionListener): () => void {
    this.connectionListeners.add(handler);
    handler(this.mode, this.endpoint);
    return () => {
      this.connectionListeners.delete(handler);
    };
  }

  async call<R = unknown>(method: IpcRequestMethod, params: Record<string, unknown> = {}): Promise<R> {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      const id = makeId();
      const payload: JsonRpcRequest = {
        jsonrpc: '2.0',
        id,
        method,
        params,
      };
      const timeoutMs =
        method === 'agent.install_catalog' ||
        method === 'agent.fetch_voice_models' ||
        method === 'agent.create_snapshot' ||
        method === 'agent.restore_snapshot' ||
        method === 'agent.disk_install' ||
        method === 'agent.install_drivers'
          ? 600_000
          : method === 'agent.analyze_screen' ||
              method === 'agent.wifi_connect' ||
              method === 'agent.bt_list' ||
              method === 'agent.bt_connect' ||
              method === 'agent.recording_stop'
            ? 45_000
            : 15_000;
      return new Promise<R>((resolve, reject) => {
        const timer = window.setTimeout(() => {
          this.pending.delete(id);
          reject(new Error(`JSON-RPC zaman aşımı (${method})`));
        }, timeoutMs);

        this.pending.set(id, {
          resolve: (val) => resolve(val as R),
          reject,
          timer,
        });
        this.ws!.send(JSON.stringify(payload));
      });
    }

    return this.simulateLocalRpc(method, params) as Promise<R>;
  }

  async submitTurn(req: AgentTurnRequest): Promise<AgentResponse> {
    return this.call<AgentResponse>('agent.turn', { ...req });
  }

  async requestApprovalToken(action: CardAction): Promise<ApprovalToken> {
    return this.call<ApprovalToken>('agent.approve', {
      action: action.tool ?? action.id,
      target: action.target ?? '*',
      tier: action.tier,
    });
  }

  async fetchVoiceModels(): Promise<VoiceModelsFetchResult> {
    return this.call<VoiceModelsFetchResult>('agent.fetch_voice_models', {});
  }

  async scanWifi(): Promise<WifiScanResult> {
    return this.call<WifiScanResult>('agent.wifi_scan', {});
  }

  async connectWifi(ssid: string, password?: string): Promise<WifiConnectResult> {
    return this.call<WifiConnectResult>('agent.wifi_connect', {
      ssid,
      password: password ?? '',
    });
  }

  async listSnapshots(): Promise<SnapshotInfo[]> {
    const res = await this.call<{ ok?: boolean; snapshots?: SnapshotInfo[] }>(
      'agent.list_snapshots',
      {},
    );
    return Array.isArray(res?.snapshots) ? res.snapshots : [];
  }

  async createSnapshot(label: string, target: string): Promise<{ ok: boolean; summary?: string }> {
    return this.call<{ ok: boolean; summary?: string }>('agent.create_snapshot', {
      label,
      target,
    });
  }

  async restoreSnapshot(id: string): Promise<{ ok: boolean; summary?: string }> {
    return this.call<{ ok: boolean; summary?: string }>('agent.restore_snapshot', { id });
  }

  async analyzeScreen(prompt = ''): Promise<ScreenAnalysisResult> {
    return this.call<ScreenAnalysisResult>('agent.analyze_screen', { prompt });
  }

  async testLlm(): Promise<LlmTestResult> {
    return this.call<LlmTestResult>('agent.test_llm', {});
  }

  async listJobs(): Promise<BackgroundJob[]> {
    const res = await this.call<{ jobs?: BackgroundJob[] }>('agent.list_jobs', {});
    return Array.isArray(res?.jobs) ? res.jobs : [];
  }

  async getMemoryStats(): Promise<MemoryStats> {
    return this.call<MemoryStats>('memory.stats', {});
  }

  async getKernelStats(): Promise<KernelStats> {
    return this.call<KernelStats>('agent.kernel_stats', {});
  }

  async readA2A(limit = 20): Promise<A2AMessage[]> {
    const res = await this.call<{ messages?: A2AMessage[] }>('agent.a2a_read', { limit });
    return Array.isArray(res?.messages) ? res.messages : [];
  }

  async postA2A(from_agent: string, to_agent: string, topic: string, payload: unknown): Promise<A2AMessage> {
    return this.call<A2AMessage>('agent.a2a_post', { from_agent, to_agent, topic, payload });
  }

  async listMcpServers(): Promise<McpServerEntry[]> {
    const res = await this.call<{ servers?: McpServerEntry[] }>('agent.mcp_list', {});
    return Array.isArray(res?.servers) ? res.servers : [];
  }

  async upsertMcpServer(entry: McpServerEntry): Promise<McpServerEntry> {
    return this.call<McpServerEntry>('agent.mcp_upsert', { ...entry });
  }

  async removeMcpServer(id: string): Promise<{ ok: boolean }> {
    return this.call<{ ok: boolean }>('agent.mcp_remove', { id });
  }

  async listTriggers(): Promise<{ rules: AmbientTriggerRule[]; events: AmbientEvent[] }> {
    const res = await this.call<{ rules?: AmbientTriggerRule[]; events?: AmbientEvent[] }>(
      'agent.list_triggers',
      {},
    );
    return {
      rules: Array.isArray(res?.rules) ? res.rules : [],
      events: Array.isArray(res?.events) ? res.events : [],
    };
  }

  async toggleTrigger(id: string, enabled: boolean): Promise<AmbientTriggerRule> {
    return this.call<AmbientTriggerRule>('agent.toggle_trigger', { id, enabled });
  }

  async createSemanticView(name: string, query: string): Promise<SemanticViewResult> {
    return this.call<SemanticViewResult>('agent.semantic_view_create', { name, query });
  }

  async recallMemory(query: string, limit = 8): Promise<MemorySearchHit[]> {
    const res = await this.call<{ hits?: MemorySearchHit[] }>('agent.recall', { query, limit });
    return Array.isArray(res?.hits) ? res.hits : [];
  }

  async listInstalledApps(): Promise<InstalledApp[]> {
    const res = await this.call<{ apps?: InstalledApp[] }>('agent.list_installed_apps', {});
    return Array.isArray(res?.apps) ? res.apps : [];
  }

  async listFiles(path?: string): Promise<FsListResult> {
    return this.call<FsListResult>('agent.fs_list', path ? { path } : {});
  }

  async saveContext(
    contextId: string,
    agentId: string,
    messages: { role: string; content: string }[],
  ): Promise<void> {
    await this.call('agent.context_save', {
      context_id: contextId,
      agent_id: agentId,
      messages,
    });
  }

  async restoreContext(
    contextId: string,
  ): Promise<{ messages?: { role: string; content: string }[] }> {
    return this.call<{ messages?: { role: string; content: string }[] }>('agent.context_restore', {
      context_id: contextId,
    });
  }

  async sendSurfaceCommand(command: SurfaceCommand): Promise<{ ok: boolean }> {
    return this.call<{ ok: boolean }>('surface.command', { ...command });
  }

  async pttStart(): Promise<void> {
    await this.call('voice.ptt_start', {});
  }

  async pttStop(): Promise<void> {
    await this.call('voice.ptt_stop', {});
  }

  async bargeIn(): Promise<void> {
    await this.call('voice.barge_in', { reason: 'user_interrupt' });
  }

  async getVoiceState(): Promise<VoiceStateNotificationParams> {
    return this.call<VoiceStateNotificationParams>('voice.get_state', {});
  }

  async getConfig(): Promise<AgentConfig> {
    return this.call<AgentConfig>('agent.get_config', {});
  }

  async setConfig(cfg: Partial<AgentConfig>): Promise<AgentConfig> {
    const result = await this.call<AgentConfig | { ok?: boolean; config?: AgentConfig }>(
      'agent.set_config',
      { ...cfg },
    );
    if (result && 'air_gapped_mode' in result) {
      return result;
    }
    if (result && 'config' in result && result.config) {
      return result.config;
    }
    return { ...this.demoConfig, ...cfg };
  }

  async getTelemetry(): Promise<SystemTelemetry> {
    return this.call<SystemTelemetry>('agent.get_telemetry', {});
  }

  async getCatalog(): Promise<CatalogPackage[]> {
    const result = await this.call<CatalogPackage[] | { packages?: CatalogPackage[] }>(
      'agent.get_catalog',
      {},
    );
    if (Array.isArray(result)) {
      return result;
    }
    if (result && Array.isArray(result.packages) && result.packages.length > 0) {
      return result.packages;
    }
    return DEFAULT_PACKAGE_CATALOG.map((pkg) => ({ ...pkg }));
  }

  async installCatalog(packages: string[], dryRun = false): Promise<CatalogInstallResult> {
    return this.call<CatalogInstallResult>('agent.install_catalog', {
      packages,
      dry_run: dryRun,
    });
  }

  async getVoiceModels(): Promise<VoiceModelStatus> {
    return this.call<VoiceModelStatus>('voice.get_models', {});
  }

  async searchMemory(query: string, limit = 5): Promise<MemorySearchHit[]> {
    const result = await this.call<MemorySearchResponse | MemorySearchHit[]>('memory.search', {
      query,
      limit,
    });
    if (Array.isArray(result)) {
      return result.slice(0, limit);
    }
    return (result?.hits ?? []).slice(0, limit);
  }

  async listBluetooth(rescan = false): Promise<BluetoothListResult> {
    return this.call<BluetoothListResult>('agent.bt_list', { rescan });
  }

  async connectBluetooth(mac: string, connect = true): Promise<{ ok: boolean; summary: string }> {
    return this.call<{ ok: boolean; summary: string }>('agent.bt_connect', { mac, connect });
  }

  async listAudioDevices(): Promise<AudioListResult> {
    return this.call<AudioListResult>('agent.audio_list', {});
  }

  async setDefaultAudio(id: number): Promise<{ ok: boolean; summary: string }> {
    return this.call<{ ok: boolean; summary: string }>('agent.audio_set_default', { id });
  }

  async listDisplays(): Promise<DisplayListResult> {
    return this.call<DisplayListResult>('agent.display_list', {});
  }

  async applyDisplay(
    output: string,
    opts: { scale?: number; mode?: string },
  ): Promise<{ ok: boolean; summary: string }> {
    return this.call<{ ok: boolean; summary: string }>('agent.display_apply', {
      output,
      ...(opts.scale !== undefined ? { scale: opts.scale } : {}),
      ...(opts.mode ? { mode: opts.mode } : {}),
    });
  }

  async setNightLight(
    enabled: boolean,
    tempK = 4000,
  ): Promise<{ ok: boolean; night_light_active: boolean; summary: string }> {
    return this.call<{ ok: boolean; night_light_active: boolean; summary: string }>(
      'agent.night_light',
      { enabled, temp_k: tempK },
    );
  }

  async getSystemMetrics(): Promise<SystemMetricsResult> {
    return this.call<SystemMetricsResult>('agent.system_metrics', {});
  }

  async unloadLocalLlms(): Promise<{ ok: boolean; unloaded: string[]; summary: string }> {
    return this.call<{ ok: boolean; unloaded: string[]; summary: string }>('agent.unload_llm', {});
  }

  async getRecordingStatus(): Promise<RecordingStatusResult> {
    return this.call<RecordingStatusResult>('agent.recording_status', {});
  }

  async startRecording(
    label = 'Toplantı',
    recordScreen = false,
  ): Promise<{ ok: boolean; active: boolean; summary: string }> {
    return this.call<{ ok: boolean; active: boolean; summary: string }>('agent.recording_start', {
      label,
      record_screen: recordScreen,
    });
  }

  async stopRecording(): Promise<RecordingStopResult> {
    return this.call<RecordingStopResult>('agent.recording_stop', {});
  }

  async listVault(): Promise<VaultEntry[]> {
    const res = await this.call<{ entries?: VaultEntry[] }>('agent.vault_list', {});
    return res.entries ?? [];
  }

  async setVaultSecret(key: string, value: string): Promise<{ ok: boolean; summary: string }> {
    return this.call<{ ok: boolean; summary: string }>('agent.vault_set', { key, value });
  }

  async deleteVaultSecret(key: string): Promise<{ ok: boolean }> {
    return this.call<{ ok: boolean }>('agent.vault_delete', { key });
  }

  async listDisks(): Promise<PhysicalDisk[]> {
    const res = await this.call<{ disks?: PhysicalDisk[] }>('agent.disk_list', {});
    return res.disks ?? [];
  }

  async installToDisk(params: {
    target: string;
    encrypt: boolean;
    tpm2: boolean;
    dry_run: boolean;
    approval_token?: ApprovalToken;
  }): Promise<DiskInstallResult> {
    return this.call<DiskInstallResult>('agent.disk_install', params);
  }

  async getHardwareInfo(): Promise<HardwareInfoResult> {
    return this.call<HardwareInfoResult>('agent.hardware_info', {});
  }

  async setPowerProfile(profile: string): Promise<{ ok: boolean; power_profile: string; summary: string }> {
    return this.call<{ ok: boolean; power_profile: string; summary: string }>(
      'agent.set_power_profile',
      { profile },
    );
  }

  async setKeyboardLayout(layout: string): Promise<{ ok: boolean; keyboard_layout: string; summary: string }> {
    return this.call<{ ok: boolean; keyboard_layout: string; summary: string }>(
      'agent.set_keyboard_layout',
      { layout },
    );
  }

  async installDrivers(): Promise<{ ok: boolean; output?: string; summary: string }> {
    return this.call<{ ok: boolean; output?: string; summary: string }>('agent.install_drivers', {});
  }

  private setMode(next: ConnectionMode): void {
    this.mode = next;
    for (const listener of this.connectionListeners) {
      listener(next, this.endpoint);
    }
  }

  private emitNotification(method: IpcNotificationMethod, params: Record<string, unknown>): void {
    const note: JsonRpcNotification = {
      jsonrpc: '2.0',
      method,
      params,
    };
    for (const listener of this.notificationListeners) {
      listener(note);
    }
  }

  private handleMessage(raw: string): void {
    const lines = raw.split('\n').filter((line) => line.trim().length > 0);
    for (const line of lines) {
      try {
        const msg = JSON.parse(line) as Partial<JsonRpcResponse & JsonRpcNotification>;
        if (typeof msg.id === 'string') {
          const entry = this.pending.get(msg.id);
          if (!entry) continue;
          window.clearTimeout(entry.timer);
          this.pending.delete(msg.id);
          if (msg.error) {
            entry.reject(new Error(`${msg.error.code}: ${msg.error.message}`));
          } else {
            entry.resolve(msg.result);
          }
        } else if (typeof msg.method === 'string') {
          for (const listener of this.notificationListeners) {
            listener(msg as JsonRpcNotification);
          }
        }
      } catch {
        // Ignore malformed non-JSON frames from bridge
      }
    }
  }

  private async simulateLocalRpc(
    method: IpcRequestMethod,
    params: Record<string, unknown>,
  ): Promise<unknown> {
    switch (method) {
      case 'voice.ptt_start':
        this.emitNotification('voice.state_changed', {
          state: 'listening',
          wake_word_enabled: this.demoConfig.wake_word_enabled,
          battery_percent: this.demoBatteryPercent,
        });
        return { ok: true };

      case 'voice.ptt_stop':
        this.emitNotification('voice.state_changed', {
          state: 'processing',
          wake_word_enabled: this.demoConfig.wake_word_enabled,
          battery_percent: this.demoBatteryPercent,
        });
        return { ok: true };

      case 'voice.barge_in':
        this.emitNotification('voice.tts_interrupted', {
          reason: String(params.reason ?? 'user_barge_in'),
          elapsed_ms: 420,
        });
        this.emitNotification('voice.state_changed', {
          state: 'idle',
          wake_word_enabled: this.demoConfig.wake_word_enabled,
          battery_percent: this.demoBatteryPercent,
        });
        return { ok: true };

      case 'voice.get_state':
        return {
          state: 'idle',
          wake_word_enabled: this.demoConfig.wake_word_enabled,
          battery_percent: this.demoBatteryPercent,
        };

      case 'agent.get_config':
        return { ...this.demoConfig };

      case 'agent.set_config': {
        const nextConfig: AgentConfig = {
          air_gapped_mode:
            typeof params.air_gapped_mode === 'boolean'
              ? params.air_gapped_mode
              : this.demoConfig.air_gapped_mode,
          local_llm_url:
            typeof params.local_llm_url === 'string' && params.local_llm_url.trim().length > 0
              ? params.local_llm_url.trim()
              : this.demoConfig.local_llm_url,
          cloud_llm_url:
            typeof params.cloud_llm_url === 'string'
              ? params.cloud_llm_url.trim()
              : params.cloud_llm_url === null
                ? ''
                : (this.demoConfig.cloud_llm_url ?? ''),
          wake_word_enabled:
            typeof params.wake_word_enabled === 'boolean'
              ? params.wake_word_enabled
              : this.demoConfig.wake_word_enabled,
        };
        const wakeChanged = nextConfig.wake_word_enabled !== this.demoConfig.wake_word_enabled;
        this.demoConfig = nextConfig;
        if (wakeChanged) {
          this.emitNotification('voice.state_changed', {
            state: 'idle',
            wake_word_enabled: nextConfig.wake_word_enabled,
            battery_percent: this.demoBatteryPercent,
          });
        }
        return { ...this.demoConfig };
      }

      case 'agent.get_telemetry':
        throw new Error('aios-bridge bağlı değil');

      case 'voice.get_models':
        return {
          whisper_ready: false,
          piper_ready: false,
          vad_ready: false,
          memory_ready: false,
        } satisfies VoiceModelStatus;

      case 'agent.get_catalog':
        return DEFAULT_PACKAGE_CATALOG.map((pkg) => ({ ...pkg }));

      case 'agent.install_catalog':
        return this.buildDemoCatalogInstall(
          Array.isArray(params.packages) ? params.packages.map((id) => String(id)) : [],
          Boolean(params.dry_run),
        );

      case 'surface.command':
        return { ok: false, error: 'aios-bridge bağlı değil' };

      case 'agent.approve':
        throw new Error('Sistem servisi (aios-bridge / os-agentd) bağlı olmadığı için Tier 2 imza alınamadı.');

      case 'agent.fetch_voice_models':
        return {
          ok: false,
          voice_models_ready: false,
          summary: 'Sistem servisi (aios-bridge / os-agentd) bağlı değil; modeller indirilemedi.',
        } satisfies VoiceModelsFetchResult;

      case 'agent.turn':
        return this.buildDemoTurnResponse(
          String(params.utterance ?? ''),
          Boolean(params.silent_mode),
        );

      case 'memory.search':
        return { hits: [] } satisfies MemorySearchResponse;

      case 'memory.stats':
        return { document_count: 0, watched_dirs: [] } satisfies MemoryStats;

      case 'agent.wifi_scan':
        return {
          ok: false,
          available: false,
          networks: [],
          error: 'Sistem servisi (aios-bridge) bağlı değil.',
        } satisfies WifiScanResult;

      case 'agent.wifi_connect':
        return {
          ok: false,
          ssid: String(params.ssid ?? ''),
          summary: 'Sistem servisi (aios-bridge) bağlı değil.',
        } satisfies WifiConnectResult;

      case 'agent.list_snapshots':
        return { ok: false, snapshots: [] };

      case 'agent.create_snapshot':
      case 'agent.restore_snapshot':
        return { ok: false, summary: 'Sistem servisi (aios-bridge) bağlı değil.' };

      case 'agent.analyze_screen':
        return {
          ok: false,
          image_path: '',
          used_vision_llm: false,
          summary: 'Sistem servisi (aios-bridge) bağlı değil.',
        } satisfies ScreenAnalysisResult;

      case 'agent.test_llm':
        return {
          ok: false,
          endpoint: '',
          latency_ms: 0,
          message: 'Sistem servisi (aios-bridge) bağlı değil.',
        } satisfies LlmTestResult;

      case 'agent.list_jobs':
        return { jobs: [] };

      case 'agent.kernel_stats':
        return {
          scheduler: {
            max_concurrency: 2,
            active_slots: 0,
            total_scheduled: 0,
            total_tokens: 0,
            per_agent_tokens: {},
          },
          contexts_count: 0,
          blackboard_count: 0,
          mcp_servers_count: 0,
          trigger_events_count: 0,
        } satisfies KernelStats;

      case 'agent.a2a_read':
        return { messages: [] };

      case 'agent.mcp_list':
        return { servers: [] };

      case 'agent.list_triggers':
        return { rules: [], events: [] };

      case 'agent.recall':
        return { hits: [] };

      case 'agent.list_installed_apps':
        return { apps: [] };

      case 'agent.fs_list':
        throw new Error('Sistem servisi (aios-bridge) bağlı değil.');

      case 'agent.context_save':
        return { ok: false };

      case 'agent.context_restore':
        return { messages: [] };

      case 'agent.semantic_view_create':
        return {
          ok: false,
          view_name: String(params.name ?? ''),
          path: '',
          linked_count: 0,
          summary: 'Sistem servisi (aios-bridge) bağlı değil.',
        } satisfies SemanticViewResult;

      case 'agent.bt_list':
        return { ok: false, devices: [], error: 'Sistem servisi bağlı değil.' } satisfies BluetoothListResult;

      case 'agent.audio_list':
        return { ok: false, sinks: [], sources: [], error: 'Sistem servisi bağlı değil.' } satisfies AudioListResult;

      case 'agent.display_list':
        return { ok: false, outputs: [], night_light_active: false, error: 'Sistem servisi bağlı değil.' } satisfies DisplayListResult;

      case 'agent.system_metrics':
        return {
          ok: false,
          cpu_load_1m: 0,
          cpu_cores: 1,
          cpu_temp_c: null,
          ram_used_mb: 0,
          ram_total_mb: 0,
          disk_used_gb: 0,
          disk_total_gb: 0,
          gpu_name: null,
          vram_used_mb: 0,
          vram_total_mb: 0,
          loaded_models: [],
        } satisfies SystemMetricsResult;

      case 'agent.recording_status':
        return { active: false } satisfies RecordingStatusResult;

      case 'agent.vault_list':
        return { ok: false, entries: [] };

      case 'agent.disk_list':
        return { ok: false, disks: [] };

      case 'agent.disk_install':
        return {
          ok: false,
          dry_run: Boolean(params.dry_run),
          target: String(params.target ?? ''),
          output: '',
          summary: 'Sistem servisi (aios-bridge) bağlı değil.',
        } satisfies DiskInstallResult;

      case 'agent.hardware_info':
        return {
          ok: false,
          gpus: [],
          recommended_drivers: [],
          power_profile: 'balanced',
          keyboard_layout: 'tr',
          timezone: 'Europe/Istanbul',
          available_tools: [],
        } satisfies HardwareInfoResult;

      default:
        return { ok: false, summary: 'Sistem servisi (aios-bridge) bağlı değil.' };
    }
  }

  private buildDemoCatalogInstall(packages: string[], dryRun: boolean): CatalogInstallResult {
    const uniqueIds = Array.from(new Set(packages.filter((id) => id.trim().length > 0)));
    const catalogById = new Map(DEFAULT_PACKAGE_CATALOG.map((pkg) => [pkg.id, pkg]));

    if (!dryRun) {
      const results: CatalogInstallItemResult[] = uniqueIds.map((id) => ({
        id,
        name: catalogById.get(id)?.name ?? id,
        status: 'failed',
        message: 'Sistem servisi (aios-bridge / os-agentd) bağlı değil.',
      }));
      return {
        ok: false,
        dry_run: false,
        installed: [],
        failed: uniqueIds,
        results,
        summary: 'Sistem servisi (aios-bridge) bağlantısı yok; gerçek kurulum başlatılamadı.',
      };
    }

    const results: CatalogInstallItemResult[] = uniqueIds.map((id) => {
      const pkg = catalogById.get(id);
      if (!pkg) {
        return { id, status: 'failed', message: 'Katalogda eşleşen paket bulunamadı.' };
      }
      return {
        id: pkg.id,
        name: pkg.name,
        status: 'simulated',
        message: `Dry-run planı (${pkg.method}: ${pkg.source})`,
      };
    });

    const installed = results.filter((i) => i.status === 'simulated').map((i) => i.id);
    const failed = results.filter((i) => i.status === 'failed').map((i) => i.id);
    return {
      ok: failed.length === 0,
      dry_run: true,
      installed,
      failed,
      results,
      summary: `${installed.length} paket için dry-run planı doğrulandı.`,
    };
  }

  private buildDemoTurnResponse(_utterance: string, silentMode: boolean): AgentResponse {
    const turnId = makeId();
    return {
      turn_id: turnId,
      surface_mode: 'ambient',
      spoken_text: silentMode
        ? ''
        : 'Sistem ajanı (aios-bridge / os-agentd) şu an bağlı değil.',
      embedded_surface: null,
      cards: [
        {
          id: `offline-turn-${Date.now()}`,
          type: 'summary',
          title: 'Sistem Ajanı Bağlantısı Bekleniyor',
          subtitle: this.endpoint,
          status: 'offline',
          body: 'aios-bridge veya os-agentd servisi henüz yanıt vermiyor. Bağlantı otomatik olarak yeniden deneniyor.',
        },
      ],
    };
  }
}
