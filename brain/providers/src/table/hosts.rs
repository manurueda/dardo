//! Those who run or pass on the models of others.

use super::{BY_ITSELF, CHAT, LOW, NONE, NOT_ENABLED, ROW, key, key_in, low, off};
use crate::provider::{At, Chat, Provider, Speaks, Thinking};

/// Some models refuse to be without ("Reasoning is mandatory"): the lowest effort
/// is one that all of them take.
const OPENROUTER: &[Thinking] = &[
    off(r#"{"reasoning": {"enabled": false}}"#),
    low(r#"{"reasoning": {"effort": "low", "exclude": true}}"#),
];
/// The three that OpenAI's models know, for one whose name does not say which it is.
const OPENAI: &[Thinking] = &[
    off(r#"{"reasoning": {"effort": "none"}}"#),
    low(r#"{"reasoning": {"effort": "low"}}"#),
    BY_ITSELF,
];
const BEDROCK: &[Thinking] = &[
    off(r#"{"reasoning_effort": "none"}"#),
    low(r#"{"reasoning_effort": "low"}"#),
    BY_ITSELF,
];
/// Of its models some take the one and some the other.
const TOGETHER: &[Thinking] = &[
    off(r#"{"reasoning": {"enabled": false}, "chat_template_kwargs": {"enable_thinking": false}}"#),
    BY_ITSELF,
];
/// It puts a prompt of its own before ours unless one asks it not to.
const VENICE: &[Thinking] = &[low(r#"{"venice_parameters": {"include_venice_system_prompt": false}}"#)];
/// Whether its models think is not said.
const PERHAPS: &[Thinking] = &[BY_ITSELF];

pub const HOSTS: &[Provider] = &[
    // openrouter.ai/docs/api/reference/authentication
    Provider {
        id: "openrouter",
        name: "OpenRouter",
        company: "OpenRouter",
        passes_on: true,
        at: At::Web("https://openrouter.ai/api/v1"),
        key: key(
            "openrouter",
            "OpenRouter",
            &["OPENROUTER_API_KEY"],
            "https://openrouter.ai/keys",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: OPENROUTER,
            header: Some(("x-openrouter-title", "Dardo")),
            ..CHAT
        }),
        start: Some("anthropic/claude-haiku-5.5"),
        ..ROW
    },
    // vercel.com/docs/ai-gateway/authentication-and-byok
    Provider {
        id: "vercel",
        name: "Vercel AI Gateway",
        company: "Vercel",
        passes_on: true,
        at: At::Web("https://ai-gateway.vercel.sh/v1"),
        key: key(
            "vercel",
            "Vercel AI Gateway",
            &["AI_GATEWAY_API_KEY"],
            "https://vercel.com/d?to=%2F%5Bteam%5D%2F%7E%2Fai-gateway%2Fapi-keys&title=AI+Gateway+API+Keys",
        ),
        start: Some("anthropic/claude-haiku-5.5"),
        ..ROW
    },
    // docs.aws.amazon.com/bedrock/latest/userguide/inference-chat-completions.html
    Provider {
        id: "bedrock",
        also: &["amazon", "aws"],
        name: "Amazon Bedrock",
        company: "Amazon",
        at: At::Theirs("https://bedrock-runtime.<region>.amazonaws.com/openai/v1"),
        key: key(
            "bedrock",
            "Amazon Bedrock",
            &["AWS_BEARER_TOKEN_BEDROCK"],
            "https://console.aws.amazon.com/bedrock/home#/api-keys/long-term/create",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: BEDROCK,
            temperature: false,
            longest: "max_completion_tokens",
            ..CHAT
        }),
        start: Some("global.openai.gpt-6-luna"),
        ..ROW
    },
    // learn.microsoft.com/en-us/azure/ai-foundry/openai/api-version-lifecycle. The
    // model is the name that the user gave to it there.
    Provider {
        id: "azure",
        also: &["foundry"],
        name: "Microsoft Foundry",
        company: "Microsoft",
        at: At::Theirs("https://<resource>.openai.azure.com/openai/v1"),
        key: key_in(
            "api-key",
            "azure",
            "Azure OpenAI",
            &["AZURE_OPENAI_API_KEY"],
            "https://learn.microsoft.com/en-us/azure/ai-foundry/openai/how-to/create-resource",
        ),
        speaks: Speaks::Responses(OPENAI),
        ..ROW
    },
    // docs.cloud.google.com/vertex-ai/generative-ai/docs/start/express-mode/overview
    Provider {
        id: "vertex",
        name: "Google Vertex AI",
        company: "Google",
        at: At::Web("https://aiplatform.googleapis.com/v1/publishers/google"),
        key: key_in(
            "x-goog-api-key",
            "vertex",
            "Vertex AI",
            &["GOOGLE_API_KEY"],
            "https://console.cloud.google.com/expressmode",
        ),
        speaks: Speaks::Gemini,
        start: Some("gemini-3-flash-preview"),
        ..ROW
    },
    // inference-docs.cerebras.ai/capabilities/image-inputs.md
    Provider {
        id: "cerebras",
        name: "Cerebras",
        company: "Cerebras",
        at: At::Web("https://api.cerebras.ai/v1"),
        key: key(
            "cerebras",
            "Cerebras",
            &["CEREBRAS_API_KEY"],
            "https://cloud.cerebras.ai",
        ),
        speaks: Speaks::Chat(Chat { thinking: NONE, ..CHAT }),
        start: Some("qwen-3.8-27b"),
        ..ROW
    },
    // console.groq.com/docs/vision
    Provider {
        id: "groq",
        name: "Groq",
        company: "Groq",
        at: At::Web("https://api.groq.com/openai/v1"),
        key: key("groq", "Groq", &["GROQ_API_KEY"], "https://console.groq.com/keys"),
        speaks: Speaks::Chat(Chat { thinking: NONE, ..CHAT }),
        start: Some("qwen/qwen3.8-27b"),
        ..ROW
    },
    // docs.together.ai/docs/serverless/models.md
    Provider {
        id: "together",
        name: "Together AI",
        company: "Together AI",
        at: At::Web("https://api.together.ai/v1"),
        key: key(
            "together",
            "Together AI",
            &["TOGETHER_API_KEY"],
            "https://api.together.ai/settings/projects/~current/api-keys",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: TOGETHER,
            ..CHAT
        }),
        start: Some("Qwen/Qwen3.5-9B"),
        ..ROW
    },
    // docs.fireworks.ai/guides/querying-vision-language-models
    Provider {
        id: "fireworks",
        name: "Fireworks",
        company: "Fireworks AI",
        at: At::Web("https://api.fireworks.ai/inference/v1"),
        key: key(
            "fireworks",
            "Fireworks",
            &["FIREWORKS_API_KEY"],
            "https://docs.fireworks.ai/getting-started/quickstart",
        ),
        speaks: Speaks::Chat(Chat { thinking: LOW, ..CHAT }),
        start: Some("accounts/fireworks/models/kimi-k3"),
        ..ROW
    },
    // huggingface.co/docs/inference-providers/tasks/chat-completion
    Provider {
        id: "huggingface",
        also: &["hf"],
        name: "Hugging Face",
        company: "Hugging Face",
        passes_on: true,
        at: At::Web("https://router.huggingface.co/v1"),
        key: key(
            "huggingface",
            "Hugging Face",
            &["HF_TOKEN"],
            "https://huggingface.co/settings/tokens/new?ownUserPermissions=inference.serverless.write&tokenType=fineGrained",
        ),
        speaks: Speaks::Chat(Chat { thinking: NONE, ..CHAT }),
        start: Some("moonshotai/Kimi-K3"),
        ..ROW
    },
    // docs.api.nvidia.com/nim/reference: a field that it does not know is an error.
    Provider {
        id: "nvidia",
        name: "NVIDIA",
        company: "NVIDIA",
        at: At::Web("https://integrate.api.nvidia.com/v1"),
        key: key("nvidia", "NVIDIA", &["NVIDIA_API_KEY"], "https://build.nvidia.com"),
        speaks: Speaks::Chat(Chat {
            thinking: NONE,
            usage: false,
            ..CHAT
        }),
        start: Some("nvidia/nemotron-3.5-super-vl-120b-a12b"),
        ..ROW
    },
    // developers.cloudflare.com/workers-ai/configuration/open-ai-compatibility
    Provider {
        id: "cloudflare",
        name: "Cloudflare Workers AI",
        company: "Cloudflare",
        at: At::Theirs("https://api.cloudflare.com/client/v4/accounts/<account>/ai/v1"),
        key: key(
            "cloudflare",
            "Cloudflare",
            &["CLOUDFLARE_API_KEY"],
            "https://dash.cloudflare.com/?to=/:account/settings/api-tokens",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: LOW,
            longest: "max_completion_tokens",
            ..CHAT
        }),
        start: Some("@cf/qwen/qwen3.8-27b"),
        ..ROW
    },
    // docs.sambanova.ai/docs/en/models/sambacloud-models.md: a field that it does
    // not know is an error.
    Provider {
        id: "sambanova",
        name: "SambaNova",
        company: "SambaNova",
        at: At::Web("https://api.sambanova.ai/v1"),
        key: key(
            "sambanova",
            "SambaNova",
            &["SAMBANOVA_API_KEY"],
            "https://cloud.sambanova.ai/apis",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: PERHAPS,
            usage: false,
            ..CHAT
        }),
        start: Some("MiniMax-M3.1-Flash"),
        ..ROW
    },
    // docs.deepinfra.com/chat/vision
    Provider {
        id: "deepinfra",
        name: "DeepInfra",
        company: "DeepInfra",
        at: At::Web("https://api.deepinfra.com/v1/openai"),
        key: key(
            "deepinfra",
            "DeepInfra",
            &["DEEPINFRA_API_KEY"],
            "https://deepinfra.com/dash/keys",
        ),
        speaks: Speaks::Chat(Chat { thinking: NONE, ..CHAT }),
        start: Some("Qwen/Qwen3-VL-235B-A22B-Instruct"),
        ..ROW
    },
    // docs.siliconflow.com/en/api-reference/chat-completions/chat-completions.md
    Provider {
        id: "siliconflow",
        name: "SiliconFlow",
        company: "SiliconFlow",
        at: At::Web("https://api.siliconflow.com/v1"),
        key: key(
            "siliconflow",
            "SiliconFlow",
            &["SILICONFLOW_API_KEY"],
            "https://cloud.siliconflow.com/account/ak",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: NOT_ENABLED,
            usage: false,
            ..CHAT
        }),
        start: Some("zai-org/GLM-4.6V"),
        ..ROW
    },
    // docs.tokenfactory.nebius.com/api-reference/introduction.md
    Provider {
        id: "nebius",
        name: "Nebius",
        company: "Nebius",
        at: At::Web("https://api.tokenfactory.nebius.com/v1"),
        key: key(
            "nebius",
            "Nebius",
            &["NEBIUS_API_KEY"],
            "https://tokenfactory.nebius.com/project/api-keys",
        ),
        speaks: Speaks::Chat(Chat { thinking: NONE, ..CHAT }),
        start: Some("nvidia/Nemotron-3.5-Super-VL"),
        ..ROW
    },
    // docs.novita.ai/guides/llm-vision.md
    Provider {
        id: "novita",
        name: "Novita",
        company: "Novita AI",
        at: At::Web("https://api.novita.ai/openai/v1"),
        key: key(
            "novita",
            "Novita",
            &["NOVITA_API_KEY"],
            "https://novita.ai/settings/key-management",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: PERHAPS,
            ..CHAT
        }),
        start: Some("zai-org/glm-4.5v"),
        ..ROW
    },
    // docs.venice.ai/guides/features/vision
    Provider {
        id: "venice",
        name: "Venice",
        company: "Venice",
        at: At::Web("https://api.venice.ai/api/v1"),
        key: key(
            "venice",
            "Venice",
            &["VENICE_API_KEY"],
            "https://venice.ai/settings/api",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: VENICE,
            longest: "max_completion_tokens",
            ..CHAT
        }),
        start: Some("qwen3-vl-235b-a22b"),
        ..ROW
    },
    // docs.requesty.ai/quickstart.md
    Provider {
        id: "requesty",
        name: "Requesty",
        company: "Requesty",
        passes_on: true,
        at: At::Web("https://router.requesty.ai/v1"),
        key: key(
            "requesty",
            "Requesty",
            &["REQUESTY_API_KEY"],
            "https://app.requesty.ai/api-keys",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: PERHAPS,
            ..CHAT
        }),
        start: Some("anthropic/claude-sonnet-5-6"),
        ..ROW
    },
    // creator.poe.com/docs/external-applications/openai-compatible-api: a key spends
    // the points of the plan.
    Provider {
        id: "poe",
        name: "Poe",
        company: "Poe",
        passes_on: true,
        at: At::Web("https://api.poe.com/v1"),
        key: key("poe", "Poe", &["POE_API_KEY"], "https://poe.com/api/keys"),
        speaks: Speaks::Chat(Chat {
            thinking: PERHAPS,
            ..CHAT
        }),
        start: Some("Claude-Sonnet-4.6"),
        ..ROW
    },
    // docs.nano-gpt.com/api-reference/endpoint/chat-completion.md
    Provider {
        id: "nanogpt",
        also: &["nano-gpt"],
        name: "NanoGPT",
        company: "NanoGPT",
        passes_on: true,
        at: At::Web("https://api.nano-gpt.com/api/v1"),
        key: key(
            "nanogpt",
            "NanoGPT",
            &["NANOGPT_API_KEY"],
            "https://nano-gpt.com/api/keys",
        ),
        speaks: Speaks::Chat(Chat { thinking: NONE, ..CHAT }),
        start: Some("meta/muse-ember-1.1"),
        ..ROW
    },
    // opencode.ai/docs/zen
    Provider {
        id: "opencode",
        also: &["opencode-zen"],
        name: "OpenCode Zen",
        company: "OpenCode",
        passes_on: true,
        at: At::Web("https://opencode.ai/inference/openai/v1"),
        key: key(
            "opencode",
            "OpenCode",
            &["OPENCODE_API_KEY"],
            "https://opencode.ai/console",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: PERHAPS,
            ..CHAT
        }),
        start: Some("qwen3.8-omni-flash"),
        ..ROW
    },
    // docs.parasail.io/parasail-docs/guides/multi-modal.md
    Provider {
        id: "parasail",
        name: "Parasail",
        company: "Parasail",
        at: At::Web("https://api.parasail.io/v1"),
        key: key(
            "parasail",
            "Parasail",
            &["PARASAIL_API_KEY"],
            "https://www.saas.parasail.io/keys",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: PERHAPS,
            ..CHAT
        }),
        start: Some("parasail-qwen25-vl-72b-instruct"),
        ..ROW
    },
    // chutes.ai/docs/inference/chat-completions
    Provider {
        id: "chutes",
        name: "Chutes",
        company: "Chutes",
        at: At::Web("https://llm.chutes.ai/v1"),
        key: key(
            "chutes",
            "Chutes",
            &["CHUTES_API_KEY"],
            "https://chutes.ai/account/access/",
        ),
        speaks: Speaks::Chat(Chat {
            thinking: PERHAPS,
            ..CHAT
        }),
        start: Some("Qwen/Qwen3.6-27B-TEE"),
        ..ROW
    },
    // docs.ollama.com/cloud/faq.md: the plan at ollama.com, without an Ollama on this
    // computer.
    Provider {
        id: "ollama-cloud",
        name: "Ollama's cloud",
        company: "Ollama",
        at: At::Web("https://ollama.com/v1"),
        key: super::OLLAMA_KEY,
        speaks: Speaks::Chat(Chat {
            thinking: super::own::OLLAMA,
            ..CHAT
        }),
        start: Some("gemma4:31b"),
        ..ROW
    },
];
