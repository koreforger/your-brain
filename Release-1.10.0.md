# Your Brain 1.10.0

## Ordered AI model fallback

AI rewriting now includes five models:

1. NVIDIA Nemotron 3.5 Lightning (free)
2. OpenRouter Free Router
3. Z.ai GLM 5.3 (free)
4. Google Gemma 4 31B (free)
5. Google Gemma 4 26B A4B (free)

Open **Application settings → AI rewriting** to enable or disable models, move them up or down, or remove them. New installations start with the order above. Existing settings retain the previously selected model at the front and add the other defaults; the prompt and saved key are preserved. Use **Restore five default models** to apply the new default order.

Each rewrite tries enabled models once each in list order, stopping at the first complete, nonempty answer that differs from the original. A failed, unavailable, timed-out, empty, unchanged or incomplete answer advances to the next model. Requests run sequentially, not in parallel. The request timeout is 90 seconds per model. If all fail, the review shows the attempted models and their errors. The original document remains unchanged until you accept a proposal.

The review shows the current model, attempt history and the actual model that answered, including models chosen by Free Router. You can choose a different starting model and prompt for one sequence; remaining enabled models follow in saved order. Closing the review stops further attempts and ignores the pending result. It cannot retract text already sent or guarantee cancellation of the request already in flight.

## Add your own models

Expand **Add an OpenRouter model**, search the live text-chat catalog by name or exact model ID, and add a model to the list. Free models are shown first. Duplicate entries are prevented; lists support up to twenty models with at least one enabled.

Paid models are hidden until **Include paid models in search** is selected. Adding one requires an explicit per-model charge opt-in. Catalog token prices and any per-request fee are displayed. Prices may change, and each attempted paid model can incur charges even if its rewrite is not accepted. The backend refuses paid custom models without the saved opt-in. Free requests include zero-price routing limits for input tokens, output tokens and per-request fees.

Custom model availability and price are checked against the OpenRouter catalog when used. Model parameters are adapted to the catalog: required reasoning uses a low effort, unsupported optional parameters are omitted, and output is capped to the model's published limit. GLM's required reasoning is handled separately from models that can disable it.

All models in a sequence receive the same saved target and open-context snapshot. Pending edits save before the snapshot. The API key stays in Windows Credential Manager; the ordered list, enabled states and per-model permissions stay in local AI settings. Existing review, revision-conflict and one-step Undo behaviour is retained.

## Validation and release package

Tests cover sequential order, disabled entries, first-success stopping, exhaustion, cancellation, settings migration, catalog filtering, paid permission enforcement, output parameters and router model identification. Browser checks with synthetic data cover reorder/save, custom additions, explicit paid opt-in, attempt history, acceptance without changing context, exhaustion and closing during generation.

A live synthetic smoke test with zero-price routing limits received an upstream 429 from Gemma, then a complete fact-preserving answer from NVIDIA Lightning at zero cost and stopped before trying the next model. Free-provider availability is still not guaranteed.

The release contains one ZIP with Windows x64 installer and portable package, signed Android ARM64 APK, instructions and checksums. These AI controls are Windows features; Android uses version 1.10.0 and the shared core. Windows binaries remain unsigned. No workspace database schema change is introduced.
