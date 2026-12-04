# laravel-passkey review and passkey autofill sizing

Read-only review of `rivervo/laravel-passkey` v0.2.0 (commit cloned 2026-12-04, shallow). Nothing was built or run. Crate sources for `webauthn-rs-core` 0.6.2 and `laravel-rust` 0.2.0 were downloaded from crates.io and read to check the claims below.

**Verdict:**

* Core ceremony is sound: `webauthn-rs-core` does the heavy checks (UV, origin, RP ID hash, counter regression), the crate keeps challenges single-use, scopes verification to the owner, and has no `unsafe`, `TODO` or request-path `unwrap`. Usable for a Laravel Rust app with the caveats below.
* Not ready to adopt blind: uses the `new_unsafe_experts_only` constructor, does not explicitly regenerate the session on login (PHP does), and falls back to an empty user-handle secret. Verify the session point before any production use.
* Scope: padb's website is TanStack Start with Better Auth (ADR 0013), so this crate only matters if padb adopts Laravel Rust (`LARAVEL-RUST.md`). For autofill on padb's stack, Better Auth already ships it (`autoFill: true`), so the crate question does not block it.

## Part A - review of `src/`

Paths are relative to the crate root `/tmp/passkey-review/laravel-passkey/`.

### Good

* Challenges kept in session, pulled (consumed) before verification: `src/http.rs:160` (registration), `src/http.rs:213` (verification). Cleared on success and failure.
* Separate session keys for registration and verification: `src/http.rs:24`, `src/http.rs:27`.
* Verification lookup in a transaction with `FOR UPDATE`: `src/actions.rs:204-210`. Counter, backup flags and `last_used_at` written only after the signature checks pass: `src/actions.rs:237-247`.
* Owner check on confirm: `src/actions.rs:212-216` (`expected_user`), and confirm requires `Authenticated`: `src/http.rs:109`.
* Delete checks ownership: `src/http.rs:195-197` (403).
* UV required at registration and login: `src/actions.rs:63`, `src/actions.rs:161`. Enforced by `webauthn-rs-core` at `core.rs:546-549` (registration) and `core.rs:852-853` (authentication).
* Origin and RP ID enforced by `webauthn-rs-core`: `core.rs:485-490`, `core.rs:806-812`, `core.rs:834-835`. Cross-origin and subdomain origins off (`core.rs:217-218` via `new_unsafe_experts_only`).
* Clone detection: `webauthn-rs-core` returns `CredentialPossibleCompromise` when a non-zero counter does not increase (`core.rs:1184-1203`, `require_valid_counter_value: true` at `core.rs:215`). The crate only stores a larger counter (`src/actions.rs:237-239`), so a regression is rejected, fail-closed.
* Login options carry no `allowCredentials` (`src/actions.rs:157`, `Vec::new()`), and the test asserts `[]` at `tests/login.rs:37`.
* Registration excludes existing credentials (`src/actions.rs:48-53`, `:64`). Duplicate `credential_id` is unique in the migration (`database/migrations/2024_01_01_000000_create_passkeys_table.rs`, `credential_id` `.unique()`).
* No logging macros in `src/`, so no secrets logged. No `unsafe`, no `TODO`/`FIXME`/`XXX`, no `panic!`, `todo!` or `dbg!` in `src/`.
* Remaining `expect`s are safe: `src/user.rs:80` (HMAC accepts any key length), `src/aaguids.rs:59`, `:69` (compile-time JSON). Byte slicing in `src/webauthn.rs:176-177` is guarded by `len() >= 53`.

### Findings

* **Medium** `src/webauthn.rs:129` - uses `WebauthnCore::new_unsafe_experts_only`. Its own doc (`webauthn-rs-core` `core.rs` near line 190-200) says the invariants are undocumented and to use `webauthn-rs` instead. The crate then only does `Url::parse` on origins (`src/webauthn.rs:121-126`, `src/config.rs:94-113`), so a misconfigured origin or RP ID is accepted silently. Fix: validate origin-suffix-of-RP-ID at boot, or move to `webauthn-rs`.
* **Medium, unverified** `src/http.rs:72` - `auth.login(&user).remember(...)` with no explicit session regeneration. First-party PHP rotates the session: `passkeys-server/src/Http/Controllers/PasskeyLoginController.php:64` (`$request->session()->regenerate()`). The `Auth::login` implementation is not in the published `laravel-rust` 0.2.0 `src/` (grep found no `fn login`), so it either lives in a file I did not find or the framework does not rotate. Check the framework before use; if not rotated, this is high (session fixation).
* **Medium** `src/config.rs:130-135` - user-handle secret falls back to `APP_KEY`, then to an empty string (`unwrap_or_default`, line 134). An empty key makes the handle `HMAC("", "table|id")`, which anyone can compute. Also, rotating `APP_KEY` changes every handle, and `src/actions.rs:224-230` then rejects every existing passkey (users must re-register). Fix: refuse to boot without a secret, and document rotation.
* **Low** `src/actions.rs:224-230` - user-handle check runs only `if let Some(handle)`, so an assertion with no `userHandle` is accepted on the discoverable (no user) login path. The spec requires it there; `webauthn-rs-core` leaves it to the caller (`core.rs:1076-1084`). Impact is small because the signature still binds to the stored key. Fix: require the handle when `user` is `None`.
* **Low** `src/actions.rs:225` - handle comparison is `!=`, not constant time. Values are public (sent to the authenticator), so info only.
* **Low** `src/webauthn.rs:19-29`, `:56-64`, `src/config.rs:37-40` - no server-side challenge expiry. State has no timestamp; `timeout` is only sent to the browser. A challenge lives as long as the session (Laravel default, two hours). Fix: store `issued_at` and reject older ones.
* **Low** `src/http.rs:27`, `:38`, `:92` - login and confirm share `VERIFICATION_OPTIONS`, so a login challenge (empty allow list) can be used at `/passkeys/confirm`. Mitigated by the owner check (`src/actions.rs:212-216`) and UV. Mirrors PHP (`PasskeyConfirmationController.php:40`). Info-to-low.
* **Low** `src/http.rs:59-60`, `:112-113`, `:158-160` - input is validated before the session challenge is pulled, so a malformed request leaves the challenge unconsumed. Assertions are still single-use once verified, so impact is small. Fix: pull first, then validate.
* **Low** `src/actions.rs:103-109` - duplicate check then insert is a race. The unique index catches it, but the loser gets a database error (500) rather than the validation message.
* **Low** `src/provider.rs:198-200` - `DELETE /user/passkeys/{passkey}` has no throttle; every other passkey route does.
* **Low** `src/http.rs:190-197` - route binding loads the passkey before the ownership check, so 404 and 403 reveal whether an ID exists. Info-to-low.
* **Low** `src/actions.rs:52` - `filter_map` silently drops an undecodable credential ID from `excludeCredentials`, so the authenticator may be re-registered.
* **Low** panic in request path on misconfiguration: `webauthn-rs-core` `core.rs:305` and `:1012` `expect("Timeout too large")` when the timeout exceeds `u32::MAX` ms. `src/config.rs:121-127` only checks for zero. Reached from `login_options` and the other option routes.
* **Low** error text leaks: `error.to_string()` from `webauthn-rs` (`src/actions.rs:61`, `:71`, `:162`, `:167`) and config messages (`src/config.rs:107-109`) go into `fail` (`src/errors.rs:41-43`), returned as 500 `Misconfigured`. Whether the message reaches clients depends on the framework's production error handling. Check.
* **Info** `src/actions.rs:228-234` - "Passkey not recognized" (`:210`) vs "Unable to verify" (`:234`) reveals whether a credential ID is registered. Low practical impact.
* **Info** counter regression returns a generic "Unable to verify passkey" (`src/actions.rs:234`), with no event or log, so suspected cloning is invisible to operators. Consider a `PasskeyCloneSuspected` event.
* **Info** `src/passkeys.rs:55-59` - without an `authorize_login_using` callback, every passkey user may log in (PHP parity). Apps must opt in to blocking banned users.
* **Info** `src/http.rs:221-225` - `url.intended` is read from the session and used as a redirect target. Values are set server-side (`src/middleware.rs:44` stores `full_url()` for GET only), so low. Ensure only same-origin values reach the session.
* **Info** dependency pins: `Cargo.toml:24-33` use bare versions, which Cargo reads as caret (`webauthn-rs-core = "0.6.2"` means `>=0.6.2, <0.7`). `Cargo.lock` is committed. `laravel-rust = "0.2"` is a pre-1.0 community framework. `rust-version = "1.99"` (`Cargo.toml:5`) is unusual; confirm it is intended.
* **Info** no explicit `^` in `Cargo.toml`; that is Cargo's default, so no action unless you want the pin explicit.
* **Info** `Passkey::to_array` (`src/passkey.rs:66`) uses `unwrap_or_default` on serialisation; harmless.

### Not checked

* The `laravel-rust` framework's `Auth::login`, session driver, CSRF and production error rendering (outside this crate).
* AAGUID data licence (`resources/aaguids.json`, from `passkeydeveloper/passkey-authenticator-aaguids`).
* Rate limits beyond the `throttle` middleware configuration.

## Part B - passkey autofill sizing

### What the server must do

* Options with empty `allowCredentials` and no user: `src/actions.rs:156-158` (`None => Vec::new()`), route `src/http.rs:35-41`. Already satisfied. Test: `tests/login.rs:37`.
* Challenge stored without knowing the user: `src/http.rs:38` writes `VERIFICATION_OPTIONS` for the anonymous session. Satisfied.
* Abort and retry: each `GET /passkeys/login/options` overwrites the session challenge (`src/http.rs:38`), so an earlier assertion fails as expired (`tests/login.rs:100`). Safe; no server change.
* Gaps for autofill:
  * Throttle applies to the options route: `src/provider.rs:170-171`, default `throttle:6,1` (`src/config.rs:51`). Autofill fetches options on every mount (`passkeys-js/src/adapters/react.ts:104-133`, `vue.ts:68-90`), so a few navigations hit 429. Real UX blocker; decide the limit or exempt the route.
  * `RedirectIfAuthenticated` on the options route (`src/provider.rs:169-171`) returns a redirect to a signed-in visitor, which the JS `get()` then fails on. Edge case; check the adapters.
  * No `userHandle` requirement (`src/actions.rs:224`), which conditional UI relies on for discoverable credentials. Tightening is a hardening, not a blocker.

### What the JS client does today

* `@laravel/passkeys` 0.4.1 (`passkeys-js/package.json`), repo `laravel/passkeys`, already supports autofill, so conditional mediation is present.
  * `passkeys-js/src/passkeys.ts:129-170` `autofill()`: fetches options, calls `startAuthentication({ useBrowserAutofill: true })`, swallows `AbortError` and `NotAllowedError` (`:165-170`).
  * Adapters: `passkeys-js/src/adapters/react.ts:96-139`, `vue.ts:68-90`, `svelte.svelte.ts:63-79`.
  * README: `passkeys-js/README.md:174-178` (needs `autocomplete="... webauthn"` input).
* The mediation itself comes from `@simplewebauthn/browser` ^13. Checked 13.3.0 (`npm pack`, `esm/methods/startAuthentication.js:45-58`): sets `mediation: 'conditional'`, sets `allowCredentials = []`, and requires an `input[autocomplete$='webauthn']` (`verifyBrowserAutofillInput` defaults true).

### PHP server

* No mediation code needed. `passkeys-server/src/Actions/GenerateVerificationOptions.php:39-44` returns `[]` when no user. `PasskeyLoginController.php:27-38` is the same flow as Rust `login_options`.

### Better Auth (padb's actual stack)

* `@better-auth/passkey` 1.7.29, `dist/client.mjs`: `useBrowserAutofill: opts?.autoFill`, so `autoFill: true` on the passkey sign-in call enables conditional UI. Input needs `autocomplete="username webauthn"` (webauthn last).

### Upstream issues and PRs

* `gh` search across `laravel/passkeys`, `laravel/passkeys-server` and `rivervo/laravel-passkey` (issues and PRs, all states) for autofill, conditional, mediation: no open items. Merged: `laravel/passkeys` PR #42 (autofill loading state), #6 (React autofill race). Autofill already shipped in the JS client.

### Where a PR would go, and size

* **PHP server:** nothing.
* **JS client:** nothing; autofill exists.
* **Rust crate (only if padb adopts Laravel Rust):** S. README section on autofill (input attribute, throttle note), plus a test of the throttle decision. Optional S: require `userHandle` when `user` is `None` (`src/actions.rs:224`) with a test. Optional M: per-route throttle policy (`src/config.rs:51`, `src/provider.rs:170`).
* **padb (Better Auth, TanStack):** S. `autoFill: true` on the passkey sign-in and `autocomplete="username webauthn"` on the email input. Verify on a device, since automated conditional UI needs a virtual authenticator that I have not confirmed works.

### Tests needed

* Rust: existing `tests/login.rs:37` covers empty `allowCredentials`. Add: second options request invalidates the first challenge; options route not throttled below the chosen limit; `userHandle` required on the discoverable path (if adopted).
* padb: Playwright cannot drive the browser's autofill dropdown. Test the options call and the non-autofill fallback in Playwright, and the dropdown manually on a device.

## Summary of files read

* `laravel-passkey/src/{actions,config,errors,events,http,middleware,passkey,passkeys,provider,user,webauthn,aaguids,lib}.rs`, `Cargo.toml`, `tests/login.rs`, migration.
* `webauthn-rs-core` 0.6.2 `src/core.rs`, `src/proto.rs`, `src/internals.rs`.
* `laravel-rust` 0.2.0 `src/` (auth, session).
* `passkeys-server` `src/Actions/GenerateVerificationOptions.php`, `src/Http/Controllers/PasskeyLoginController.php`.
* `passkeys-js` `src/passkeys.ts`, adapters, `README.md`, `CHANGELOG.md`.
* `@simplewebauthn/browser` 13.3.0 `esm/methods/startAuthentication.js`; `@better-auth/passkey` 1.7.29 `dist/client.mjs`.
