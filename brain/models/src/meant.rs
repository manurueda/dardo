//! What a service means when it refuses a request. They agree on little: that
//! nobody has paid comes as 400, 402, 403 and 429. So its words decide, and its
//! number only where they say nothing.

use dardo_providers::{Provider, Trouble, Where};
use dardo_text::text::prefix;

/// So much of the name of a model is shown.
pub const MAX_MODEL: usize = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meant {
    /// It is none of their keys, or it may not do this. Or it got none.
    Key,
    /// Nothing is left to pay with.
    Money,
    /// All that one gets there for now is used up.
    Limit,
    /// They have no such model, or not for this user.
    Model,
    /// They have it, and the user has to switch it on there first.
    NotOn,
    /// The model takes no pictures.
    Pictures,
    /// The model has no room for all that it was told.
    Room,
    /// The computer has too little memory free for it.
    Memory,
    /// Somebody answers there who offers no models.
    Address,
    /// They have too much to do, or a problem of their own.
    Busy,
}

const MONEY: &[&str] = &[
    "insufficient_quota",
    "credit balance",
    "credit_balance",
    "insufficient balance",
    "insufficient_balance",
    "insufficient credit",
    "insufficient_credit",
    "out of credits",
    "billing_not_configured",
    "exceeded_current_quota",
    "arrearage",
    // ByteDance and Alibaba, of a debt.
    "overdue",
    // Sarvam, of a seat with a budget of its own.
    "budget_exhausted",
    "spend limit",
    "spend_limit",
    "spending limit",
    // Grok, of a team that never paid.
    "any credits",
    // What they allow themselves: a budget, or what one key may use.
    "budget_exceeded",
    "budget has been exceeded",
    "key_usage_limit_exceeded",
    "project_usage_limit_exceeded",
    // Gateways made from New API, as OrcaRouter is.
    "insufficient_user_quota",
    "pre_consume_token_quota_failed",
    // OVHcloud, of a project without a means of payment.
    "resource tag 'discovery' is forbidden",
    // Vercel, Google, Fireworks, Novita, SiliconFlow, OpenCode and Venice, most of them with the
    // number of a wrong key.
    "valid credit card",
    "billing to be enabled",
    "not on a paid plan",
    "not enough balance",
    "balance is insufficient",
    "no payment method",
    "subscription is inactive",
];
const MODEL: &[&str] = &[
    "model_not_found",
    "modelnotfound",
    "model not found",
    "model not exist",
    "model is not exist",
    "unknown model",
    "invalid model",
    "invalid_model",
    "no such model",
    // They have it, and not for this user: Alibaba, MiniMax, Perplexity and Z.ai.
    "access to model denied",
    "model access denied",
    "plan not support model",
    "requires usage tier",
    "not yet include access",
    "(1220)",
    // Tencent, of what one key may use.
    "permission to access the model",
    // DeepSeek, and then it names those that there are.
    "supported api model names",
    "not a valid model",
    "deploymentnotfound",
    "no endpoints found",
    // Bedrock, and Requesty of what a team may use.
    "model identifier is invalid",
    "provider blocked by policy",
    // SambaNova, with the number 503. It does not come back by waiting.
    "model_not_available",
    "model_no_serving_capacity",
    // Nobody loaded one: mlx-serve, LM Studio, TabbyAPI, FastFlowLM, Unsloth Studio and Jan.
    "no model loaded",
    "unknown engine route",
    "no default model",
    "no models loaded",
    "no models are currently loaded",
    "no model is loaded",
    "no running model",
    // Hetzner. Of a key it says "unauthorized" and no more.
    "inference error: unauthorized",
    // Merge, of what an account or a key may use.
    "model_not_allowed",
    "vendor_access_required",
];
/// ByteDance and Tencent, of a model, and Alibaba, of all that it has.
const NOT_ON: &[&str] = &[
    "has not activated the model",
    "modelnotopen",
    "servicenotopen",
    "product is not activated",
    "commodity has not purchased",
    "make sure you are eligible for using the model",
    // It has a service for each model that the user switched on, and none before that.
    "model does not match the service",
    // What they give to try a model is used up, and the rest waits until the user lets it be paid
    // on the same page. ByteDance also stops at a limit that stands there.
    "free trial quota",
    "free tier of the model",
    "set inference limit",
];
/// Of the computer that a model runs on, and not of what fits into one question.
const MEMORY: &[&str] = &[
    "memory guard",
    "memory ceiling",
    "system memory",
    "insufficient memory",
    "insufficient_memory",
    "not enough memory",
    "out of memory",
    "failed to allocate",
    // LM Studio.
    "insufficient system resources",
    // Docker Model Runner, and mlx-serve, which has a sentence for each time.
    "not enough gpu memory",
    "not enough free memory",
    "out of gpu memory",
    "fit in gpu memory",
];

/// Of a model.
const IS_NOT_THERE: &[&str] = &[
    "' not found",
    "\" not found",
    "does not exist",
    "is not found",
    "not have access",
    "no access to",
    "not support this model",
    "n't have access",
    "is not supported when",
    "is not installed",
    // Bedrock, OpenRouter, Groq, Hugging Face, OpenCode, Venice, Cloudflare and Ollama.
    "not available for this account",
    "not available in your region",
    "decommissioned",
    "blocked at the project level",
    "not supported by any provider",
    "is not supported for format",
    "only available to pro users",
    "requires a workers paid plan",
    "requires a subscription",
];
const ROOM: &[&str] = &[
    "context length",
    "context_length",
    "context size",
    "context_size",
    "context window",
    "context_window",
    "prompt is too long",
    // Z.ai, Kimi, Alibaba and ByteDance.
    "prompt too long",
    "token length too long",
    "model token limit",
    "range of input length",
    "exceed max message tokens",
    "maximum prompt length",
    "max_prompt_tokens",
    "input token count",
    // Groq, of one that is larger than all that a minute holds.
    "request too large for model",
    // Anthropic, Liquid, Interfaze, Cloudflare and Tencent, with the number 413. A network in
    // between has no such word.
    "request_too_large",
    "payload_too_large",
    "request is too large",
    "request body is too large",
    // Venice.
    "request payload is too large",
    // Bedrock, DeepInfra, OpenRouter and Z.ai in China.
    "input is too long",
    "maximum input length",
    "maximum allowed input length",
    "prompt exceeds max length",
    // OpenCode, Amazon's Nova, and Together of what Hugging Face's program runs.
    "configured input limit",
    "context limit",
    "input tokens exceed",
    "`max_new_tokens` must be",
    // LiteRT-LM, behind whatever else it says of it, and MLX-VLM.
    "contextlimitreached",
    "max_kv_size",
];
const KEY: &[&str] = &[
    "incorrect api key",
    "invalid api key",
    "invalid_api_key",
    "api key not valid",
    "api_key_invalid",
    "invalid x-api-key",
    "authentication_error",
    "unauthenticated",
    "unauthorized",
    // NanoGPT, which then hears no more for a while.
    "api key was rejected",
];
const LIMIT: &[&str] = &[
    "rate limit",
    "rate_limit",
    "usage limit",
    "usage_limit",
    "quota_exceeded",
    "resource_exhausted",
    "too many requests",
    // OpenRouter and Vercel, of a budget: money is there, and more of it brings nothing.
    "in-flight requests",
    "key limit exceeded",
    "budget limit exceeded",
    "budget exceeded",
];
const BUSY: &[&str] = &[
    "overloaded",
    "server_error",
    "server error",
    "internal error",
    // LiteLLM, of whoever runs the model.
    "apiconnectionerror",
    // Grok, Reka, MiniMax and ByteDance.
    "at capacity",
    "at_capacity",
    "under high load",
    "server overload",
    "currently being loaded",
    // Featherless, Lyceum and Mistral.
    "capacity_exhausted",
    "capacity exhausted",
    "not enough capacity",
    "temporarily unavailable",
    // OpenRouter, Chutes and Cloudflare.
    "rate-limited upstream",
    "maximum capacity",
    "capacity temporarily exceeded",
    // Cerebras, beside the number for a limit.
    "experiencing high traffic",
    // SambaNova, in the middle of a reply.
    "stream_idle_timeout",
    // Alibaba, Tencent and Sarvam, of all who ask at once.
    "system capacity",
    "service is busy",
    "model_rate_limit_exceeded_error",
];
/// Words that mean something else elsewhere: Alibaba and SambaNova write OpenAI's for no
/// money beside these when too much came at once, and Interfaze beside a wrong key. What
/// Alibaba gave to try one that nobody can pay for does not come back.
const FIRST: &[(&str, Meant)] = &[
    ("free allocated quota", Meant::Money),
    ("allocated quota exceeded", Meant::Limit),
    ("error-code#token-limit", Meant::Limit),
    ("rate limit exceeded", Meant::Limit),
    ("api key provided is not valid", Meant::Key),
];

/// They read what stands in a question, and on the screen, before a model does.
const RULES: &[&str] = &[
    "usage guidelines",
    "usage policy",
    "usage policies",
    "content policy",
    "content_policy",
    // Kimi, Alibaba, Z.ai, ByteDance and MiniMax. Never "sensitive" alone: names of models are.
    "high risk",
    "inappropriate content",
    "sensitive content",
    "sensitive information",
    "new_sensitive",
    "flagged as sensitive",
    "sensitivecontentdetected",
    // StepFun and Tencent, with the number 451.
    "censorship_blocked",
    "triggered a security policy",
    // DeepSeek.
    "content exists risk",
    // Azure, OpenRouter and Google.
    "content_filter",
    "input was flagged",
    "terms of use and policies",
];

/// Whether they do not answer to that. Another question may be all right.
pub fn is_against_their_rules(said: &str) -> bool {
    let said = said.to_lowercase();
    RULES.iter().any(|word| said.contains(word))
}

impl Meant {
    /// `code`: the number of HTTP, if there is one. `said`: what the service said of
    /// it. `None`: it is something else.
    pub fn of(code: Option<u16>, said: &str) -> Option<Meant> {
        let said = said.to_lowercase();
        let names = |words: &[&str]| words.iter().any(|word| said.contains(word));
        let is_about_a_model = said.contains("model");
        if takes_no_pictures(&said) {
            return Some(Meant::Pictures);
        }
        if let Some((_, meant)) = FIRST.iter().find(|(words, _)| said.contains(words)) {
            return Some(*meant);
        }
        if names(MEMORY) {
            return Some(Meant::Memory);
        }
        if names(ROOM) {
            return Some(Meant::Room);
        }
        // StepFun, beside the word for a limit. Google says the same of a limit, with 429.
        let is_unpaid = code == Some(402) && said.contains("check your plan and billing");
        if names(MONEY) || is_unpaid {
            return Some(Meant::Money);
        }
        // Kimi and Perplexity: the key is good, and it may not use that one.
        let is_not_for_it = code == Some(403) && said.contains("not allow");
        if names(NOT_ON) {
            return Some(Meant::NotOn);
        }
        if names(MODEL) || is_about_a_model && (names(IS_NOT_THERE) || is_not_for_it) {
            return Some(Meant::Model);
        }
        // ngrok.ai, of the key that the user left there for a maker. Its own is good.
        if said.contains("upstream provider rejected the api key") {
            return None;
        }
        if names(KEY) {
            return Some(Meant::Key);
        }
        // Theirs is used up, and not what this user may have of it. Some say it with the
        // word for a limit.
        if names(BUSY) {
            return Some(Meant::Busy);
        }
        if names(LIMIT) {
            return Some(Meant::Limit);
        }
        let Some(code) = code else {
            // Who passes questions on has a word for the one behind it that broke off. Beside a
            // number it says nothing: that one may have refused.
            return said.contains("upstream_error").then_some(Meant::Busy);
        };
        match code {
            401 => Some(Meant::Key),
            402 => Some(Meant::Money),
            // STACKIT says nothing of a key that it does not know, and the door of Regolo no more
            // than this.
            403 if said.is_empty() || said.contains("request forbidden\n") => Some(Meant::Key),
            // Any other is about a country, or comes from a network in between.
            403 if names(&["key", "permission", "auth", "token"]) => Some(Meant::Key),
            404 | 410 if is_about_a_model => Some(Meant::Model),
            404 | 405 => Some(Meant::Address),
            429 => Some(Meant::Limit),
            // The model behind it was not done in time.
            408 | 500..=599 => Some(Meant::Busy),
            _ => None,
        }
    }

    /// Whether another model could do it.
    pub fn is_about_the_model(self) -> bool {
        matches!(self, Meant::Model | Meant::Pictures | Meant::Room | Meant::Address)
    }

    /// What the user hears of it. `model`: the one that was asked.
    pub fn trouble(self, provider: &Provider, model: &str, choose_in: Where) -> Trouble {
        let Provider { id, name: of, .. } = *provider;
        let model = prefix(model, MAX_MODEL).to_owned();
        match self {
            Meant::Key => provider.bad_key(),
            // Nobody pays a server of their own: whoever runs a LiteLLM gave the key a budget.
            Meant::Money if provider.is_their_own() => Trouble::NoMore { of, wait: None },
            Meant::Money => Trouble::NoMoney { of },
            Meant::Limit => Trouble::NoMore { of, wait: None },
            // Where everybody finds somebody, the address is right.
            Meant::Model | Meant::Address => Trouble::NoModel {
                of,
                id,
                model,
                choose_in,
            },
            Meant::NotOn => Trouble::NotOn {
                of,
                model,
                page: provider.switch_on,
            },
            Meant::Pictures => Trouble::Blind { id, model, choose_in },
            Meant::Room => Trouble::NoRoom { id, model, choose_in },
            Meant::Memory if provider.is_their_own() => Trouble::NoMemory { of, model },
            Meant::Memory | Meant::Busy => Trouble::Busy { of },
        }
    }
}

/// None at all: that one is too large, or of another kind, is something else.
fn takes_no_pictures(said: &str) -> bool {
    let names = |words: &[&str]| words.iter().any(|word| said.contains(word));
    let pictures = ["image", "multimodal", "support vision", "vision is", "vision input"];
    let about_pictures = names(&pictures) && !names(&["format", "media type", "mime"]);
    let none = [
        "not support",
        "n't support",
        "that support",
        "only supported by certain models",
        "not enabled for this model",
        "not a multimodal",
        "is missing data",
        "cannot read images",
        "at most 0 ",
        "takes no image",
        "unknown variant",
    ];
    // Alibaba's, SambaNova's, Z.ai's and SiliconFlow's say nothing of a picture. The last is
    // Osaurus.
    let of_a_part = [
        "content must be a string",
        "unexpected item type in content",
        "allowed values for text only models",
        "allowed values: ['text']",
        "is not a vlm",
        "no local vision runtime",
    ];
    about_pictures && names(&none) || names(&of_a_part)
}

#[cfg(test)]
mod tests {
    use dardo_providers::find;

    use super::*;

    /// In their words, or in such words.
    #[test]
    fn what_a_service_says_tells_what_is_the_matter() {
        for (code, said, meant) in [
            (
                401,
                "Incorrect API key provided: [redacted]. You can find your API key at … (invalid_api_key)",
                Meant::Key,
            ),
            (
                400,
                "Incorrect API key provided. You can obtain an API key from …",
                Meant::Key,
            ),
            (
                400,
                "API key not valid. Please pass a valid API key. (INVALID_ARGUMENT)",
                Meant::Key,
            ),
            (
                400,
                "Invalid content type. image_url is only supported by certain models.",
                Meant::Pictures,
            ),
            (
                400,
                "Image input modality is not enabled for this model",
                Meant::Pictures,
            ),
            (401, r#"{"detail":"Unauthorized"}"#, Meant::Key),
            (403, "This API key has insufficient permissions", Meant::Key),
            (
                429,
                "You exceeded your current quota, please check your plan and billing details. (insufficient_quota)",
                Meant::Money,
            ),
            (402, "Insufficient Balance", Meant::Money),
            (
                403,
                "Your newly created team doesn't have any credits or licenses yet.",
                Meant::Money,
            ),
            (
                429,
                "Too much spent this month. (project_spend_limit_exceeded)",
                Meant::Money,
            ),
            (
                429,
                "The service is temporarily at capacity. (resource_exhausted)",
                Meant::Busy,
            ),
            (
                400,
                "This model's maximum prompt length is 1000 but the request contains 1200 tokens.",
                Meant::Room,
            ),
            (
                402,
                "This request requires more credits, or fewer max_tokens.",
                Meant::Money,
            ),
            (
                400,
                "Your credit balance is too low to access the Anthropic API.",
                Meant::Money,
            ),
            (
                429,
                "Your account is suspended due to insufficient balance (exceeded_current_quota_error)",
                Meant::Money,
            ),
            (
                429,
                "You exceeded your current quota, please check your plan and billing details. (RESOURCE_EXHAUSTED)",
                Meant::Limit,
            ),
            (
                429,
                "Rate limit reached for requests (rate_limit_exceeded)",
                Meant::Limit,
            ),
            (429, "slow down", Meant::Limit),
            (
                404,
                "The model `gpt-x` does not exist or you do not have access to it. (model_not_found)",
                Meant::Model,
            ),
            (
                404,
                "models/gemini-x is not found for API version v1beta (NOT_FOUND)",
                Meant::Model,
            ),
            (404, r#"model "qwen9" not found, try pulling it first"#, Meant::Model),
            (404, "No endpoints found for some/model.", Meant::Model),
            (403, "Project `p` does not have access to model `gpt-x`", Meant::Model),
            (400, "Unknown Model, please check the model code. (1211)", Meant::Model),
            (404, "No endpoints found that support image input", Meant::Pictures),
            (
                400,
                "messages[1]: unknown variant `image_url`, expected `text`",
                Meant::Pictures,
            ),
            (
                400,
                "At most 0 image(s) may be provided in one prompt.",
                Meant::Pictures,
            ),
            (
                500,
                "image input is not supported - hint: you may need the mmproj",
                Meant::Pictures,
            ),
            (400, "messages[1].content must be a string", Meant::Pictures),
            (
                500,
                "this model is missing data required for image input",
                Meant::Pictures,
            ),
            (
                400,
                "This model's maximum context length is 4096 tokens. However, you requested 9000 tokens.",
                Meant::Room,
            ),
            (
                400,
                "the request exceeds the available context size, try increasing it (exceed_context_size_error)",
                Meant::Room,
            ),
            (
                400,
                "Please reduce the length of the messages. (context_length_exceeded)",
                Meant::Room,
            ),
            (400, "prompt is too long: 215000 tokens > 200000 maximum", Meant::Room),
            (404, "404 page not found", Meant::Address),
            (405, "Method Not Allowed", Meant::Address),
            // Merge, of a key that is good.
            (403, "Not for this key. (model_not_allowed)", Meant::Model),
            (403, "Not for this account. (vendor_access_required)", Meant::Model),
            (400, "Too much for it. (context_window_exceeded)", Meant::Room),
            // Theirs is used up: Featherless and Lyceum.
            (429, "No room for one more. (capacity_exhausted)", Meant::Busy),
            (429, "inference capacity exhausted", Meant::Busy),
            (429, "inference service temporarily rate limited", Meant::Limit),
            // STACKIT has no word for a key that it does not know, and the door of Regolo only these.
            (403, "", Meant::Key),
            (
                403,
                "<html><body><h1>403</h1>\nRequest forbidden\n</body></html>\n\n",
                Meant::Key,
            ),
            // Hetzner says the first of a model that it does not have, and the second of a key.
            (401, "inference error: Unauthorized - unauthorized", Meant::Model),
            (401, "unauthorized", Meant::Key),
            // A good key, and what it may spend is spent: LLM Gateway, OrcaRouter, and LiteLLM,
            // which Regolo and Mammouth run.
            (
                401,
                "Unauthorized: LLMGateway API key reached its usage limit. (api_key_usage_limit_exceeded)",
                Meant::Money,
            ),
            (
                401,
                "Unauthorized: LLMGateway project reached its usage limit. (project_usage_limit_exceeded)",
                Meant::Money,
            ),
            (
                403,
                "Member has reached their total spend budget. (member_budget_exceeded)",
                Meant::Money,
            ),
            (
                403,
                "token quota is not enough (pre_consume_token_quota_failed)",
                Meant::Money,
            ),
            (
                429,
                "Budget has been exceeded! Current cost: 5.1, Max budget: 5.0 (429)",
                Meant::Money,
            ),
            (529, "Overloaded (overloaded_error)", Meant::Busy),
            (502, "<html>Bad Gateway</html>", Meant::Busy),
            // Kimi, whose word behind it is no help, Z.ai, Alibaba and ByteDance.
            (
                400,
                "Your request exceeded model token limit: 1000 (invalid_authentication_error)",
                Meant::Room,
            ),
            (400, "Input token length too long", Meant::Room),
            (400, "Prompt too long (1261)", Meant::Room),
            (400, "Range of input length should be [1, 1000]", Meant::Room),
            (
                400,
                "Total tokens of image and text exceed max message tokens. (OutofContextError)",
                Meant::Room,
            ),
            // ByteDance, Alibaba, and Sarvam of a seat with a budget of its own.
            (
                403,
                "The request failed because your account has an overdue balance. (AccountOverdueError)",
                Meant::Money,
            ),
            (
                429,
                "Your account [1] has exhausted its free trial quota for the [m] model. (QuotaExceeded)",
                Meant::NotOn,
            ),
            (
                403,
                "The free tier of the model has been exhausted. (AllocationQuota.FreeTierOnly)",
                Meant::NotOn,
            ),
            (
                429,
                "No more for this seat. (seat_budget_exhausted_error)",
                Meant::Money,
            ),
            // Alibaba and Interfaze have another meaning for that word.
            (
                429,
                "Allocated quota exceeded, please increase your quota limit. (insufficient_quota)",
                Meant::Limit,
            ),
            (
                401,
                "The API key provided is not valid (insufficient_quota)",
                Meant::Key,
            ),
            // The key is good, and that model is not for it: Kimi, Perplexity, Alibaba, MiniMax, Z.ai and OrcaRouter.
            (
                403,
                "model \"m\" is not allowed by the model access policy bound to this API key",
                Meant::Model,
            ),
            (
                403,
                "This API key is not allowed to access non-ZDR models.",
                Meant::Model,
            ),
            (
                403,
                "Your organization's API access settings do not allow the model `m`.",
                Meant::Model,
            ),
            (402, "The model 'm' requires usage tier 2 or higher.", Meant::Model),
            (
                403,
                "Access to model denied. Please make sure you are eligible for using the model.",
                Meant::NotOn,
            ),
            (403, "Model access denied.", Meant::Model),
            (400, "your current token plan not support model (2061)", Meant::Model),
            (
                429,
                "Your current subscription plan does not yet include access to glm-5.4 (1311)",
                Meant::Model,
            ),
            (403, "This token has no access to model m", Meant::Model),
            (403, "You do not have permission to access glm-5.4 (1220)", Meant::Model),
            // All that they have is in use, and not all that this user may have.
            (
                429,
                "upstream model is overloaded, please try again later (rate_limit_error)",
                Meant::Busy,
            ),
            (
                429,
                "The service is currently unable to handle additional requests due to server overload. (ServerOverloaded)",
                Meant::Busy,
            ),
            (429, "The model is full right now. (model_at_capacity)", Meant::Busy),
            // Cerebras.
            (
                429,
                "We're experiencing high traffic right now! (queue_exceeded)",
                Meant::Busy,
            ),
            (
                503,
                "Too many requests. Your requests are being throttled due to system capacity limits.",
                Meant::Busy,
            ),
            (
                429,
                "Too many ask at once. (model_rate_limit_exceeded_error)",
                Meant::Busy,
            ),
            (413, "The body is too large. (request_too_large)", Meant::Room),
            // Venice.
            (413, "The request payload is too large.", Meant::Room),
            (
                429,
                "The server cluster is currently under high load (2064)",
                Meant::Busy,
            ),
            (
                400,
                "The error info is [Unexpected item type in content]",
                Meant::Pictures,
            ),
        ] {
            assert_eq!(Meant::of(Some(code), said), Some(meant), "{code} {said}");
        }
    }

    /// As real ones said it, or as it stands in their code.
    #[test]
    fn a_server_of_the_users_says_what_it_lacks() {
        for (code, said, meant) in [
            // Nobody loaded one: mlx-serve, LM Studio, TabbyAPI, FastFlowLM and Jan.
            (503, "No default model configured (503)", Meant::Model),
            (
                400,
                "No models loaded. Please load a model in the developer page or use the 'lms load' command.",
                Meant::Model,
            ),
            (503, "No models are currently loaded.", Meant::Model),
            (400, "No model is loaded; name one in 'model'.", Meant::Model),
            (503, "No running model sessions available", Meant::Model),
            // Another one is there.
            (400, "model 'nobody-4b' not found", Meant::Model),
            (
                400,
                "model \"nobody-4b\" not found. To see available models, call GET /v1/models",
                Meant::Model,
            ),
            // Strata.
            (
                400,
                "this server was started without the vision encoder (run setup again and choose 'vision'), so it \
                 cannot read images",
                Meant::Pictures,
            ),
        ] {
            assert_eq!(Meant::of(Some(code), said), Some(meant), "{code} {said}");
        }
        assert_eq!(Meant::of(Some(400), "tool 'move' not found"), None);
    }

    /// Another try helps nobody then: a program has to go, or a smaller model to come.
    #[test]
    fn a_computer_without_the_memory_for_a_model_is_no_busy_one() {
        let told = |id: &str, code, said| {
            let meant = Meant::of(Some(code), said).expect(said);
            meant.trouble(find(id).unwrap(), "m", Where::Here).to_string()
        };
        for (id, code, said) in [
            (
                "omlx",
                507,
                "Model 'm' (1.74GB) does not fit under the dynamic memory ceiling (1.47GB). Close other apps to \
                 free RAM",
            ),
            (
                "omlx",
                400,
                "oMLX prefill memory guard rejected this prompt: Prefill would require ~1.19 GB peak but the \
                 prefill limit is 1.14 GB",
            ),
            (
                "lmstudio",
                400,
                "Model loading was stopped due to insufficient system resources. Under the current settings, this \
                 model requires approximately 117.52 GB of memory",
            ),
            (
                "exo",
                400,
                "Insufficient memory to create instance. Required: 5.1GB, Available: 3.9GB",
            ),
            (
                "strata",
                400,
                "not enough GPU/system memory to grow the context cache for this request; start a shorter \
                 conversation or lower --ctx",
            ),
            (
                "ollama",
                500,
                "llama-server process has terminated: error loading model: failed to allocate buffer",
            ),
        ] {
            let name = find(id).unwrap().name;
            let says =
                format!("“m” needs more memory than {name} has free. Close other programs, or take a smaller model.");
            assert_eq!(told(id, code, said), says);
        }
        // The user can do nothing about the memory of a company.
        let busy = "Groq is busy, or has a problem of its own. Try again in a minute.";
        assert_eq!(told("groq", 500, "CUDA out of memory"), busy);
    }

    /// MiniMax, Z.ai, Alibaba, Kimi, ByteDance, StepFun, `CompactifAI`, Azure, OpenRouter and
    /// Google.
    #[test]
    fn what_stands_on_the_screen_may_be_against_their_rules() {
        for said in [
            "input new_sensitive (1026)",
            "The input or the output is unsafe or sensitive content. (1301)",
            "It may contain inappropriate content. (data_inspection_failed)",
            "It was considered high risk (content_filter)",
            "The input image may contain sensitive information.",
            "The input image may contain real person. (InputImageSensitiveContentDetected.PrivacyInformation)",
            "It is blocked. (censorship_blocked)",
            "Not allowed there. (content_policy_violation)",
            "The response was filtered (content_filter)",
            "Your chosen model requires moderation and your input was flagged",
            "Rejected in accordance with our terms of use and policies.",
        ] {
            assert!(is_against_their_rules(said), "{said}");
        }
        assert!(!is_against_their_rules("The name of a model is case-sensitive."));
    }

    /// An error in the middle of a reply has none.
    #[test]
    fn without_a_number_only_the_words_count() {
        for (said, meant) in [
            ("rate_limit_error", Some(Meant::Limit)),
            ("overloaded_error", Some(Meant::Busy)),
            // Lyceum, LLM Gateway and OrcaRouter.
            ("inference service temporarily unavailable", Some(Meant::Busy)),
            ("the one behind it broke off (upstream_error)", Some(Meant::Busy)),
            ("insufficient_quota", Some(Meant::Money)),
            (r#"{"reason":"max_prompt_tokens"}"#, Some(Meant::Room)),
            // Osaurus, and LiteLLM when nobody answers behind it.
            (
                "Request is blocked by local MLX runtime policy for m: The configured architecture has no local vision runtime.",
                Some(Meant::Pictures),
            ),
            (
                "Model 'm' is not installed or registered with any provider.",
                Some(Meant::Model),
            ),
            (
                "litellm.APIConnectionError: APIConnectionError: OpenAIException - Connection error.",
                Some(Meant::Busy),
            ),
            // OVHcloud, of a project without a means of payment.
            ("Resource tag 'discovery' is forbidden", Some(Meant::Money)),
            ("went wrong", None),
            ("", None),
        ] {
            assert_eq!(Meant::of(None, said), meant, "{said}");
        }
    }

    /// Of those who pass on the models of others. Their numbers call half of this a wrong key.
    #[test]
    fn a_good_key_is_not_called_wrong_for_something_else() {
        for (code, said, meant) in [
            // Vercel, Google, Novita, SiliconFlow, OpenCode, Venice and Fireworks.
            (
                403,
                "This requires a valid credit card on file to service requests.",
                Meant::Money,
            ),
            (
                403,
                "This API method requires billing to be enabled. (403)",
                Meant::Money,
            ),
            (403, "not enough balance (NOT_ENOUGH_BALANCE)", Meant::Money),
            (403, "Sorry, your account balance is insufficient (30001)", Meant::Money),
            (401, "No payment method (CreditsError)", Meant::Money),
            (
                401,
                "Authentication failed - Pro subscription is inactive.",
                Meant::Money,
            ),
            (
                402,
                "Account is not on a paid plan or has exceeded usage limits.",
                Meant::Money,
            ),
            // OpenRouter and Vercel, of a budget that is there again tomorrow or next week.
            (
                402,
                "This would exceed your credits given your in-flight requests.",
                Meant::Limit,
            ),
            (
                403,
                "Key limit exceeded (daily limit). Manage it using https://a.example/keys",
                Meant::Limit,
            ),
            (403, "Org member budget limit exceeded (weekly limit).", Meant::Limit),
            (
                402,
                "Project budget exceeded. (quota_for_entity_exceeded)",
                Meant::Limit,
            ),
            // Bedrock, OpenRouter, Groq, Hugging Face, OpenCode, Venice, Requesty, Cloudflare and Ollama.
            (400, "The provided model identifier is invalid.", Meant::Model),
            (
                403,
                "m is not available for this account. Explore other models.",
                Meant::Model,
            ),
            (403, "This model is not available in your region.", Meant::Model),
            (
                400,
                "The model `m` has been decommissioned. (model_decommissioned)",
                Meant::Model,
            ),
            (403, "The model `m` is blocked at the project level.", Meant::Model),
            (
                400,
                "The model 'm' is not supported by any provider you have enabled.",
                Meant::Model,
            ),
            (
                401,
                "Model m is not supported for format openai (ModelError)",
                Meant::Model,
            ),
            (401, "This model is only available to Pro users", Meant::Model),
            (403, "Provider blocked by policy", Meant::Model),
            (403, "This model requires a Workers Paid plan. (5035)", Meant::Model),
            (
                403,
                "this model requires a subscription, upgrade for access",
                Meant::Model,
            ),
            (410, "m was deprecated. See the model catalog. (5028)", Meant::Model),
            // Groq: more than one request may hold there, so that no waiting helps.
            (
                413,
                "Request too large for model `m` on tokens per minute (TPM)",
                Meant::Room,
            ),
            // OpenRouter, Chutes and Cloudflare.
            (
                429,
                "m is temporarily rate-limited upstream. Please retry shortly",
                Meant::Busy,
            ),
            (
                429,
                "Infrastructure is at maximum capacity, try again later",
                Meant::Busy,
            ),
            (
                429,
                "Capacity temporarily exceeded, please try again. (3040)",
                Meant::Busy,
            ),
            (408, "Your request timed out (408)", Meant::Busy),
            // NanoGPT, once it has heard a wrong key too often.
            (
                429,
                "This API key was rejected repeatedly. (authentication_rate_limited)",
                Meant::Key,
            ),
            // SambaNova, whose limit has the word of OpenAI's for no money.
            (429, "Rate limit exceeded (insufficient_quota)", Meant::Limit),
            (
                400,
                "not part of the allowed values for text only models",
                Meant::Pictures,
            ),
            (
                503,
                "It has no deployment behind it (model_not_available)",
                Meant::Model,
            ),
            (
                503,
                "Nobody serves it for your plan (model_no_serving_capacity)",
                Meant::Model,
            ),
            // Bedrock, OpenRouter, DeepInfra, Z.ai in China, Cloudflare and SiliconFlow.
            (400, "Input is too long for requested model.", Meant::Room),
            (
                400,
                "Input length 1200 exceeds the maximum allowed input length of 1000 tokens.",
                Meant::Room,
            ),
            (
                400,
                "Requested input length 300 exceeds maximum input length 262",
                Meant::Room,
            ),
            (400, "Prompt exceeds max length (1261)", Meant::Room),
            (413, "Request is too large (3006)", Meant::Room),
            (400, "The model is not a VLM (Vision Language Model).", Meant::Pictures),
            // OpenCode, Amazon's Nova, and Together of what Hugging Face's program runs.
            (400, "Number of input tokens exceeds maximum length.", Meant::Room),
            (400, "Too large for the model's configured input limit.", Meant::Room),
            (
                400,
                "Input tokens exceed the model context limit. (server_error)",
                Meant::Room,
            ),
            (
                400,
                "`inputs` tokens + `max_new_tokens` must be <= 262144.",
                Meant::Room,
            ),
        ] {
            assert_eq!(Meant::of(Some(code), said), Some(meant), "{code} {said}");
        }
    }

    #[test]
    fn anything_else_is_said_as_it_is() {
        for (code, said) in [
            (400, "max_tokens is too large"),
            (400, "Image format is not supported: image/webp"),
            (400, "Unknown parameter: 'temperature' with this model"),
            (403, "Country, region, or territory not supported"),
            // The key of ngrok.ai is good, and the one that the user left there for a maker is not.
            (
                401,
                "[ERR_NGROK_27211] Upstream provider rejected the API key. (authentication_error)",
            ),
            // The word of who passes it on says nothing of what the one behind it said.
            (400, "Unsupported value: temperature (upstream_error)"),
            // A network in between, and what a model may think.
            (403, "Request forbidden by administrative rules."),
            (400, "thinking.budget_tokens: Input should be at least 1024"),
            (413, "Payload Too Large"),
        ] {
            assert_eq!(Meant::of(Some(code), said), None, "{code} {said}");
        }
    }
}
