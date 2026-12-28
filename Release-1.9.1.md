# Your Brain 1.9.1

Includes the thought/document conversions and contextual Alt+F4 closing from [1.9.0](Release-1.9.0.md).

## Accurate OpenRouter capacity errors

The old rewrite message treated every HTTP 429 as the same rate limit and suggested switching Gemma models. Live synthetic tests reproduced 429 responses from both free Gemma models with `limit_source: upstream_provider_shared_pool` and provider Google AI Studio, while the tested key had an unused daily free-model allowance. A small 512-token output request failed in the same way. This was shared provider throttling, not excessive requests by this app or an exhausted personal daily quota.

The app now distinguishes shared upstream capacity, daily free-model exhaustion, account token-capacity limits and unknown HTTP 429 responses. It explains that a first request can fail and that both Gemma models may share the same provider. Numeric Retry-After guidance is shown when supplied. Provider errors inside HTTP 200 responses are classified too; partial results with an embedded error cannot be accepted.

Small documents now request an output allowance based on the target's character count, from 2,048 to 32,768 tokens, instead of always requesting the maximum. Open context documents do not inflate that output budget. Incomplete output remains blocked. The smaller allowance is an efficiency improvement; it cannot fix a saturated provider pool.

No raw upstream error details, API keys or note contents are displayed or logged by the error handler. There are no automatic retries, model substitutions or paid fallbacks. Free capacity may remain unavailable; this update reports that condition accurately rather than promising it can bypass the provider limit.

## Validation and download

Regression tests cover shared-pool classification, account quota errors, Retry-After, nested generation errors, redaction, and output-budget sizing. Live calls used synthetic text, not user notes. Existing conversion, storage and sync tests remain included.

The release ZIP contains the Windows installer, portable Windows package and signed Android ARM64 APK, with installation instructions and checksums. Windows binaries remain unsigned. Android carries version 1.9.1; the AI UI is a Windows feature.

References: [OpenRouter limits](https://openrouter.ai/docs/api_reference/limits) and [error handling](https://openrouter.ai/docs/api_reference/errors-and-debugging).
