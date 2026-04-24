# Skill: Rust VSA Backend Development

This skill provides a step-by-step procedure for implementing new features (Vertical Slices) in the VSA-based Rust project.

## 🎯 Goal
Implement a complete, production-ready vertical slice (endpoint) with validation, documentation, and testing.

**Engineering targets** (align with `.cursor/rules/vsa-rust-backend.mdc`):
- **AI-friendly**: one file per endpoint so DTOs + OpenAPI + handler + `execute` (+ tests) load in one context; copy the blueprint structure before editing; keep domain in `*_kernel` and adapters in `infrastructure/`.
- **Fast iteration builds**: prefer `cargo check -p <member-crate>` while editing a feature; keep heavy deps scoped to the crates that need them; avoid unnecessary churn in shared crates (`infrastructure/http`, `app_state`) that many members depend on.

## 🛠 Procedure

### Step 1: Analyze Domain Impact
Before writing code, identify if new Domain Entities or Value Objects are needed.
- If it's a cross-cutting value object (e.g., a new common ID type), put it in `features/shared_kernel`.
- If it's domain-specific (e.g., `OrderNumber`), put it in `features/{domain}_kernel`.

### Step 2: Implement the slice (one file per endpoint)
Create **`features/{domain}/{action}.rs`**. Keep request DTOs, response DTOs, HTTP handler, and `execute` in this single module (no separate `request.rs` / `response.rs`).

Typical layout top to bottom:

1. **DTOs**
   - Request: `Deserialize` + `validify::Validify` for validation.
   - Response: `Serialize` + `utoipa::ToSchema` where exposed in OpenAPI.
   - Query/path params: `utoipa::IntoParams` when applicable.
2. **Handler**
   - `#[utoipa::path(...)]` with `request_body`, `responses`, tags, `security` as needed.
   - Axum `handler` using `ValidJson<T>`, `ValidQuery<T>`, or `ValidPath<T>` (and `State` / other extractors).
   - Return typed JSON helpers (e.g. `JsonResponse::ok`) consistent with existing slices.
3. **Business logic**
   - `execute`: **by default** take concrete adapters (`&PgPool`, `&JetStream`, etc.) like sibling slices; introduce traits or pure helpers only when you need extra testability or multiple implementations.
   - Use domain types from the relevant `*_kernel`; map domain errors to `rootcause` / HTTP responses like sibling endpoints.
   - In the same file, do **not** `use rootcause::Result` if you also derive `Validify` or `TryFromMultipart` (macros need `std::result::Result`). Use `rootcause::Result<T>` in signatures instead.

### Step 3: Register module and routes
In **`features/{domain}/lib.rs`**:
1. Add `pub(crate) mod {action};`.
2. Attach the handler to **`routing()`** or **`public_routing()`** (or both) via `utoipa_axum::routes!`, matching whether the endpoint needs auth.

### Step 3.5 (Optional): Implement a Worker
If the feature requires background processing:
1. Create `features/{domain}_worker/`.
2. Create modules for each message/event being handled (e.g., `user_created.rs`).
3. Use the same `execute` pattern to reuse business logic from the main feature if applicable.

### Step 4: Add Integrated Tests
In the **same** `{action}.rs` file, add a `mod tests` block:
- Use **`#[tokio::test]`** and shared helpers such as `shared_kernel::testing::app_state::build()` (see `features/user/create.rs`).
- Test success paths and expected business errors (e.g., `UserNotFound`).
- Verify side effects (DB changes, Events published).

## 🚑 Troubleshooting
- **Dependency Missing**: If using a new crate, add it to `[workspace.dependencies]` in the root `Cargo.toml` first, then reference it in the member's `Cargo.toml`.
- **API Doc error**: Ensure all types used in `#[utoipa::path]` derive `ToSchema`.
- **Validation fail**: Ensure the extractor used is the `Valid*` variant (e.g., `ValidJson`).
- **`Validify` / `TryFromMultipart` errors after merging DTOs into the slice file**: Remove `use rootcause::Result` and use `rootcause::Result<T>` in `execute` (and similar) return types so `Result` in derive expansions stays `std::result::Result`.

## 📜 Template
Reference `features/user/create.rs` as the ultimate blueprint for any new Slice.
