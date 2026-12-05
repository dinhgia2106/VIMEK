# Anonymous data sharing (opt-in)

VIMEK can share anonymous, aggregated statistics about how Vietnamese is typed, so the AI
suggestion models can be improved continually. It is **off until the person agrees**, can be turned
off at any time, and never sends what was typed as running text. This document is the contract
between the client (this repository) and the collection server; everything VIMEK sends is described
here.

## Consent

- Terms version: `TERMS_VERSION = 2`. Raising it asks everyone again (Schema 2 requires explicit
  consent to `terms_version >= 2`).
- The question appears when AI suggestions are turned on (settings window or tray menu), and when
  the settings window opens while AI suggestions are already on and no answer was given yet.
- Answers: **Agree** or **No, thanks**. AI suggestions work the same either way.
- "No, thanks" is asked again later, at most `MAX_PROMPTS = 3` times in total per terms version, and
  not sooner than `PROMPT_INTERVAL_DAYS = 3` days after the previous question. After an Agree it is
  never asked again (for that terms version).
- The person can turn sharing on or off at any time in Settings > General > "Chia sẻ dữ liệu ẩn
  danh", see the next batch ("Xem dữ liệu sẽ gửi") and delete what was sent ("Xoá dữ liệu đã gửi").

Settings fields (`settings.json`, object `sharing`):

| Field | Type | Meaning |
|---|---|---|
| `enabled` | bool | Sharing is on. Effective only when `terms_version == TERMS_VERSION`. |
| `terms_version` | u32 | Terms version of the last answer (0: never answered). |
| `prompts` | u8 | Questions shown for `terms_version` without an Agree. |
| `last_prompt` | string | RFC 3339 UTC time of the last question, empty if none. |
| `excluded_apps` | string[] | Extra executables (lowercase) never collected from. |

Collection runs whenever sharing is effective, **whether or not AI suggestions are on**, with
Telex, VNI and every other method.

## What is collected, on the device

Only while the input mode is Vietnamese, and never:

- in a password field (classic `ES_PASSWORD` edit boxes, and UI Automation `IsPassword`) or terminal;
- in applications listed in `english_apps`, `sharing.excluded_apps`, or the built-in exclusion list
  (password managers, remote desktop, terminals with credentials prompts: see
  `vimek_insights::BUILTIN_EXCLUDED`).

### Tokens

A token is the text between two whitespace characters, as it appears on screen. Leading opening
brackets and quotes (`( [ { " '` and typographic quotes) are removed and break the chain before the
token; trailing sentence punctuation (`. , ; : ! ? …`, which breaks the chain after the token) and
closing brackets and quotes are removed. The remaining slice is normalized to Unicode NFC and
lowercased, then kept only if `is_admissible_token` holds:

1. Length `1..=24` characters (`MAX_TOKEN_CHARS = 24`), no whitespace.
2. Diacritic-stripped form has the same character length and consists solely of `'a'..='z'`.
3. Lossless 30-label Vietnamese orthographic round-trip: consonants carry no diacritics except `đ`;
   vowels carry at most one Vietnamese vowel quality (`ă, â, ê, ô, ơ, ư`) and one tone.
4. Structural anti-gibberish / anti-secret check: at most 3 identical consecutive base characters,
   and either length `<= 7` or at least one vowel in `{'a', 'e', 'i', 'o', 'u', 'y'}`.

Otherwise the whole token is dropped **and** breaks the n-gram chain (so `a-b`, `abc@x.com`,
`0912345678`, `https://…`, `ghp_x8Kp9`, `A1b2` never split into pieces and never bridge neighbours).

The n-gram chain also breaks at sentence punctuation, Enter, Tab, a click, navigation keys, a
window or focus change, a Backspace that reaches into an unleased previous token, and a pause of
more than `CHAIN_PAUSE_SECS = 30` seconds.

### Application categories

Each count carries the category of the foreground application, from its executable name only:
`chat`, `browser`, `office`, `code`, `other` (`vimek_insights::categorize`). The executable name,
window title and URL are never sent.

### Aggregates

| Part | Content |
|---|---|
| `ngrams` | Unigram, bigram, trigram counts per category. |
| `corrections` | `from → to` when a token was edited with Backspace and finished differently; both sides must be admissible tokens, `from` at least 2 letters. |
| `suggestions.accepted` | For a chosen AI suggestion (not undone within `UNDO_WINDOW_MS = 10000` ms): up to 2 previous tokens of context, the typed chunk (letters only, at most `MAX_INPUT_CHARS = 48`), the chosen text (admissible phrase, at most `MAX_FIELD_CHARS = 96`), and the rank (1-5). |
| `suggestions.dismissed` | Count of dismissed suggestion lists by typed-chunk length bucket (`1-4`, `5-8`, `9-16`, `17+`). |
| `suggestions.overrides` | Explicit overrides and missed recoveries (`ctx`, lowercase ASCII `input` `<= 48` chars, `committed`, `rejected`, `reason` in `telex_override`, `dismissed_typed`, `empty_miss`, `escape_restore`, `undo_repair`, `rank_override`, and `k`). |
| `habits` | Counters: tokens, keystrokes, backspaces, escape restores, tones typed mid-token or at the end, active typing seconds, characters typed, suggestions shown. |
| `settings` | Method, charset, modern tone placement, spell check, quick Telex, AI suggestions on. |

If the person backspaces into a just-accepted AI suggestion within `UNDO_WINDOW_MS = 10000` ms, the
false-positive `accepted` count is retracted and the finished replacement phrase is counted once in
`suggestions.overrides` with `reason = "undo_repair"`.

### Thresholds before sending

- `ngrams` and `corrections`: only entries counted at least `MIN_LOCAL_COUNT = 3` times, paired with
  a bounded 7-day sub-threshold carryover (`<= 4096` entries inside DPAPI-encrypted `pending.bin`,
  wiped immediately on opt-out or `/forget`) so recurring words typed once a day cross `k >= 3`
  without sending single-day running text.
- `suggestions.accepted` and `suggestions.overrides`: at least 1 (the server enforces k-anonymity
  and Hill effective install dispersion `installs >= 5` and `n_eff >= 3.5`).
- Per-entry counts in `ngrams`, `corrections`, `suggestions.accepted`, `suggestions.dismissed`, and
  `suggestions.overrides` are clamped to `MAX_CLIENT_COUNT = 500`.
- At most `MAX_NGRAMS = 3000` n-grams, `MAX_CORRECTIONS = 500`, `MAX_SUGGESTIONS = 500`, and
  `MAX_OVERRIDES = 500` per batch.
- The JSON body stays under 250 000 bytes: if needed, the least frequent n-grams are dropped first,
  then accepted suggestions, then overrides, then corrections.

## Storage and sending

- The pending aggregate is kept in `%LOCALAPPDATA%\VIMEK\insights\pending.bin`, encrypted with
  Windows DPAPI for the current user, written at most every 5 minutes and on exit.
- The install identity (`install_id`, a random UUID v4, and `token`, 32 random bytes in base64url)
  is kept in `%LOCALAPPDATA%\VIMEK\insights\identity.bin`, DPAPI-encrypted.
- A batch is sent when its period is at least `SEND_INTERVAL_HOURS = 24` hours old. On a network
  error it is kept and retried an hour later; a batch older than 7 days that could not be sent is
  dropped. Turning sharing off deletes the pending file (including any carryover) at once.

## Protocol

Base URL: `https://msnbmxzqrdvkyjaoadlc.supabase.co/functions/v1` (overridable with the
`VIMEK_INSIGHTS_URL` environment variable for testing). HTTPS only. Headers:
`Content-Type: application/json`, `X-Vimek-Token: <token>`.

### `POST /ingest`

Body (schema 2):

```json
{
  "schema": 2,
  "install_id": "3f0c8e2a-5b7d-4c1e-9a6f-2d8b7e4c1a90",
  "app_version": "1.13.0",
  "terms_version": 2,
  "period_start": "2026-12-03T00:00:00Z",
  "period_end": "2026-12-04T00:12:40Z",
  "settings": {
    "method": "telex", "charset": "unicode", "modern_tone": false,
    "spell_check": true, "quick_telex": false, "ai_suggest": true
  },
  "habits": {
    "tokens": 1840, "keystrokes": 9120, "backspaces": 610, "escape_restores": 3,
    "tone_mid": 420, "tone_end": 700, "active_seconds": 1320, "chars": 7900,
    "suggestions_shown": 140
  },
  "ngrams": [
    { "g": "t", "n": 1, "c": "chat", "k": 96 },
    { "g": "t đi", "n": 2, "c": "chat", "k": 12 },
    { "g": "m ăn chưa", "n": 3, "c": "chat", "k": 4 }
  ],
  "corrections": [
    { "from": "nghỉa", "to": "nghĩa", "c": "office", "k": 3 }
  ],
  "suggestions": {
    "accepted": [
      { "ctx": "đi vào", "input": "conga", "choice": "cổng a", "rank": 2, "k": 1 }
    ],
    "dismissed": [ { "len": "5-8", "k": 3 } ],
    "overrides": [
      {
        "ctx": "đi vào",
        "input": "conga",
        "committed": "cổng a",
        "rejected": "con gà",
        "reason": "telex_override",
        "k": 1
      }
    ]
  }
}
```

Rules the server enforces for Schema 2 (and the client respects):

- `schema` is 2 and `terms_version >= 2`; `install_id` is a UUID; `token` is 43 base64url characters.
- Body at most 256 KiB; array sizes as in the thresholds above.
- `g`, `from`, `to`, `choice`, `ctx`, `committed`, `rejected`: NFC lowercase words of `1..24`
  lowercase letters separated by single spaces, at most 8 words and at most 96 characters (`ctx` and
  `rejected` may be `""`).
- `accepted[].input`: `^\p{L}{1,48}$`. `overrides[].input`: `^[a-z]{1,24}( [a-z]{1,24}){0,7}$` and
  at most 48 characters.
- `overrides[].reason`: one of `telex_override`, `dismissed_typed`, `empty_miss`, `escape_restore`,
  `undo_repair`, `rank_override` (`undo_repair` and `rank_override` require `rejected != ""`, and
  `committed != rejected` always).
- Per-entry `k` in Schema 2 arrays is `1..=500` (`ngrams` and `corrections` emit `k >= 3` from the
  client); every `habits` counter is at most 1 000 000 000; `terms_version` is `2..=1000`;
  `period_start` and `period_end` are real calendar times in the years 2020-2100.
- The first batch of an install registers it with a hash of the token; later batches and deletion
  requests must present the same token (otherwise `401`).
- At most one batch per install every 12 hours (otherwise `429`; the client keeps the batch).

Responses: `200 {"ok":true}`, `400` invalid, `401` token mismatch, `413` too large, `429` too soon.
On `400` and `413` the client drops the batch (retrying cannot help); on `401` it drops the batch
and creates a new identity.

### `POST /forget`

Body `{"install_id": "<uuid>"}` with the token header. Deletes the install, marks server continual
aggregates dirty for refresh, and removes every batch still linked to it. `200 {"ok":true}` (also
when nothing was stored). The client then deletes its pending file and identity; a new identity is
created if sharing stays on.

## Retention on the server

- Batches stay linked to their install for `LINK_DAYS = 180` days; then the link is removed and
  the batch is anonymous. Anonymous batches are kept for model training and cannot be deleted per
  install any more, which the privacy policy states.
- Monthly and continual exports require at least `K_ANONYMITY = 5` distinct installs (`installs >= 5`),
  and Continual v2 exports additionally enforce Hill effective install dispersion `n_eff >= 3.5`.
