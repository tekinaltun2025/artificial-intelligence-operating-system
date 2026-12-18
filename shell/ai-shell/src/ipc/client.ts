import type {
  AgentConfig,
  AgentResponse,
  AgentTurnRequest,
  ApprovalToken,
  CardAction,
  CatalogInstallItemResult,
  CatalogInstallResult,
  CatalogPackage,
  IpcNotificationMethod,
  IpcRequestMethod,
  JsonRpcNotification,
  JsonRpcRequest,
  JsonRpcResponse,
  McpToolDef,
  MemorySearchHit,
  MemorySearchResponse,
  SurfaceCommand,
  SystemTelemetry,
  VoiceModelStatus,
  VoiceStateNotificationParams,
} from '../types/protocol';

export type ConnectionMode = 'connecting' | 'live' | 'demo';

export type NotificationHandler = (notification: JsonRpcNotification) => void;
export type ConnectionListener = (mode: ConnectionMode, endpoint: string) => void;

export interface DemoScenarioMeta {
  id: string;
  label: string;
  prompt: string;
  badge: string;
}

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
    category: 'AI Kodlama Ajanları',
    description: 'Çoklu ajan ve paralel görev gözetim orkestratörü.',
    method: 'cargo',
    source: 'herdr-cli',
    default_selected: false,
  },
  {
    id: 'claude-core-free',
    name: 'Claude Core Free',
    category: 'AI Kodlama Ajanları',
    description: 'Açık uçlu uyumlu uç nokta köprüsü ve ücretsiz çekirdek CLI.',
    method: 'script',
    source: 'claude-core-free',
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
    name: 'Bionci',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Yerel model değerlendirme, veri kümesi hazırlama ve ayar aracı.',
    method: 'pip',
    source: 'bionci',
    default_selected: false,
  },
  {
    id: 'tekno-router',
    name: 'Tekno Router',
    category: 'Yerel LLM & Fine-Tuning',
    description: 'Yerel ve bulut LLM uç noktaları arasında akıllı istek yönlendirici.',
    method: 'npm',
    source: 'tekno-router',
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
    name: 'Hex',
    category: 'Geliştirme & Otomasyon',
    description: 'Hızlı ikili dosya inceleme, hex düzenleyici ve geliştirici aracı.',
    method: 'cargo',
    source: 'hex',
    default_selected: false,
  },
  {
    id: 'kickside',
    name: 'Kickside',
    category: 'Geliştirme & Otomasyon',
    description: 'Proje iskeleti ve otomasyon iş akışı yardımcı CLI paketi.',
    method: 'npm',
    source: 'kickside',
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

export const DEMO_SCENARIOS: DemoScenarioMeta[] = [
  {
    id: 'bt-contract-pdf',
    label: 'Bluetooth + Sözleşme PDF',
    prompt: "Bluetooth kulaklığı bağla ve geçen haftaki sözleşme PDF'ini özetle",
    badge: 'Split %70 + Kartlar',
  },
  {
    id: 'brightness-60',
    label: 'Parlaklık %60',
    prompt: 'Ekran parlaklığını %60 yap ve sessiz profili aç',
    badge: 'Tier 0 Kontrol',
  },
  {
    id: 'tier2-delete',
    label: 'Tier 2 Dosya Silme Onayı',
    prompt: 'Eski yedek klasörünü (/home/user/Archive/2024-backups) kalıcı olarak sil',
    badge: 'Tier 2 Onay',
  },
  {
    id: 'focus-timer',
    label: 'Odak Zamanlayıcı & Medya',
    prompt: '25 dakikalık odak zamanlayıcısı başlat ve ambient sesi kıs',
    badge: 'Timer + Medya',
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
      const timeoutMs = method === 'agent.install_catalog' ? 600_000 : 15_000;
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

  async approveAction(action: CardAction, token: ApprovalToken): Promise<AgentResponse> {
    return this.call<AgentResponse>('agent.approve', {
      action,
      approval_token: token,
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

  async setConfig(cfg: AgentConfig): Promise<AgentConfig> {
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
    return { ...cfg };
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

      case 'agent.approve': {
        return {
          turn_id: makeId(),
          surface_mode: 'ambient',
          spoken_text: 'Sistem servisi (aios-bridge) bağlı olmadığı için onay yürütülemedi.',
          embedded_surface: null,
          cards: [
            {
              id: `offline-approve-${Date.now()}`,
              type: 'summary',
              title: 'Servis Bağlantısı Gerekli',
              subtitle: 'aios-bridge çevrimdışı',
              status: 'offline',
              body: 'Tier 2 onaylı işlemler yalnızca canlı os-agentd servisi bağlıyken yürütülür.',
            },
          ],
        } satisfies AgentResponse;
      }

      case 'agent.turn':
        return this.buildDemoTurnResponse(
          String(params.utterance ?? ''),
          Boolean(params.silent_mode),
        );

      case 'memory.search':
        return { hits: [] } satisfies MemorySearchResponse;

      default:
        return { ok: false };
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
