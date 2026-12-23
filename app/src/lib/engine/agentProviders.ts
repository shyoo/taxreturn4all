import type { ModelOption, ProviderMetaOption } from './types';

export const CUSTOM_MODEL_SENTINEL = '__custom__';

export const DEFAULT_AGENT_PROVIDERS: ProviderMetaOption[] = [
	{
		id: 'free:chatgpt',
		display_name: 'ChatGPT Web (Free Copy/Paste)',
		kind: 'free_web_prompt',
		default_model: '',
		recommended_models: [],
		requires_api_key: false,
		supports_base_url: false
	},
	{
		id: 'free:claude',
		display_name: 'Claude Web (Free Copy/Paste)',
		kind: 'free_web_prompt',
		default_model: '',
		recommended_models: [],
		requires_api_key: false,
		supports_base_url: false
	},
	{
		id: 'free:gemini',
		display_name: 'Gemini Web (Free Copy/Paste)',
		kind: 'free_web_prompt',
		default_model: '',
		recommended_models: [],
		requires_api_key: false,
		supports_base_url: false
	},
	{
		id: 'openai',
		display_name: 'OpenAI API',
		kind: 'http_api',
		default_model: 'gpt-4.1',
		recommended_models: [
			{ id: 'gpt-4.1', label: 'GPT-4.1 (Recommended)' },
			{ id: 'gpt-4.1-mini', label: 'GPT-4.1 Mini (Fast & low cost)' },
			{ id: 'gpt-4o', label: 'GPT-4o (Vision & multimodal)' },
			{ id: 'o4-mini', label: 'o4-mini (Reasoning)' }
		],
		requires_api_key: true,
		supports_base_url: false
	},
	{
		id: 'anthropic',
		display_name: 'Anthropic API',
		kind: 'http_api',
		default_model: 'claude-sonnet-4-5',
		recommended_models: [
			{ id: 'claude-sonnet-4-5', label: 'Claude Sonnet 4.5 (Recommended)' },
			{ id: 'claude-opus-4-5', label: 'Claude Opus 4.5 (Most capable)' },
			{ id: 'claude-haiku-4-5', label: 'Claude Haiku 4.5 (Fast & low cost)' }
		],
		requires_api_key: true,
		supports_base_url: false
	},
	{
		id: 'gemini',
		display_name: 'Google Gemini API',
		kind: 'http_api',
		default_model: 'gemini-2.5-flash',
		recommended_models: [
			{ id: 'gemini-2.5-flash', label: 'Gemini 2.5 Flash (Recommended)' },
			{ id: 'gemini-2.5-pro', label: 'Gemini 2.5 Pro (Most capable)' },
			{ id: 'gemini-2.0-flash', label: 'Gemini 2.0 Flash' }
		],
		requires_api_key: true,
		supports_base_url: false
	},
	{
		id: 'openai_compatible',
		display_name: 'OpenAI-Compatible Server',
		kind: 'http_api',
		default_model: '',
		recommended_models: [
			{ id: 'llama3.2-vision', label: 'Llama 3.2 Vision (Ollama)' },
			{ id: 'qwen2.5vl', label: 'Qwen 2.5 VL (Ollama)' },
			{ id: 'gemma3', label: 'Gemma 3 (Ollama)' },
			{ id: 'gpt-4o', label: 'gpt-4o (Proxy / LiteLLM)' }
		],
		requires_api_key: false,
		supports_base_url: true
	},
	{
		id: 'cli:claude',
		display_name: 'Claude Code CLI',
		kind: 'cli_subscription',
		default_model: '',
		recommended_models: [
			{ id: 'sonnet', label: 'Claude Sonnet (Alias — latest)' },
			{ id: 'opus', label: 'Claude Opus (Alias — latest)' },
			{ id: 'haiku', label: 'Claude Haiku (Alias — fast)' },
			{ id: 'claude-sonnet-5-5', label: 'Claude Sonnet 5.5' },
			{ id: 'claude-opus-5-5', label: 'Claude Opus 5.5' },
			{ id: 'claude-haiku-5-5', label: 'Claude Haiku 5.5' }
		],
		requires_api_key: false,
		supports_base_url: false
	},
	{
		id: 'cli:codex',
		display_name: 'OpenAI Codex CLI',
		kind: 'cli_subscription',
		default_model: '',
		recommended_models: [
			{ id: 'gpt-6.1-sol', label: 'GPT-6.1 Sol (Recommended)' },
			{ id: 'gpt-6.1-terra', label: 'GPT-6.1 Terra' },
			{ id: 'gpt-6-astra', label: 'GPT-6 Astra' },
			{ id: 'gpt-6-sol', label: 'GPT-6 Sol' },
			{ id: 'gpt-6-luna', label: 'GPT-6 Luna (Fast)' },
			{ id: 'gpt-5.6-terra', label: 'GPT-5.6 Terra' }
		],
		requires_api_key: false,
		supports_base_url: false
	},
	{
		id: 'cli:agy',
		display_name: 'Antigravity CLI (agy)',
		kind: 'cli_subscription',
		default_model: '',
		recommended_models: [
			{ id: 'gemini-4-neon-high', label: 'Gemini 4 Neon (High)' },
			{ id: 'gemini-4-neon-medium', label: 'Gemini 4 Neon (Medium)' },
			{ id: 'gemini-4-carbon-high', label: 'Gemini 4 Carbon (High)' },
			{ id: 'gemini-4-carbon-medium', label: 'Gemini 4 Carbon (Medium)' },
			{ id: 'gemini-4-hydrogen-high', label: 'Gemini 4 Hydrogen (High)' },
			{ id: 'gemini-4-hydrogen-medium', label: 'Gemini 4 Hydrogen (Medium)' },
			{ id: 'gemini-pro-orchestrator-neon', label: 'Orchestrator (Neon)' },
			{ id: 'gemini-pro-orchestrator', label: 'Orchestrator (Carbon)' },
			{ id: 'claude-opus-5-5-high', label: 'Claude Opus 5.5 (High)' },
			{ id: 'claude-opus-5-5-medium', label: 'Claude Opus 5.5 (Medium)' },
			{ id: 'claude-sonnet-5-5-high', label: 'Claude Sonnet 5.5 (High)' },
			{ id: 'claude-sonnet-5-5-medium', label: 'Claude Sonnet 5.5 (Medium)' }
		],
		requires_api_key: false,
		supports_base_url: false
	}
];

export function resolveProviderModels(provider: ProviderMetaOption | undefined): ModelOption[] {
	if (!provider) return [];
	if (provider.recommended_models && provider.recommended_models.length > 0) {
		return provider.recommended_models;
	}
	const fallback = DEFAULT_AGENT_PROVIDERS.find((p) => p.id === provider.id);
	return fallback?.recommended_models ?? [];
}

export function defaultModelOptionLabel(provider: ProviderMetaOption | undefined): string {
	const def = provider?.default_model?.trim();
	return def ? `Default (${def})` : 'Provider default (recommended)';
}
