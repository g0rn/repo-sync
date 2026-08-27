# Pending fight: `SchemaVersion` and "parse, don't validate"

**Status:** not started
**Written:** 2026-08-27
**Baseline commit:** `d0ed0a5` (working tree clean, all tests green)

> **Note for a future session:** `repo-sync` is a Rust *learning* project. Do not
> implement this refactor. Guide, ask questions, and offer small snippets only.
> The sketches below are deliberately incomplete — they show shape, not solution.

---

## Where things stand

`src/config.rs` currently holds:

- `Config { schema: Option<String>, categories: BTreeMap<String, Category> }`,
  deriving `Deserialize` directly.
- `Config::from_str` parses with `toml::from_str`, then validates by hand:
  `Option::take()` → `ok_or(MissingSchema)?` → membership check against a
  `SUPPORTED_SCHEMAS: [&str; 1]` array → `InvalidSchema { schema }` on miss →
  the string is put back into `cfg` on success.
- `ConfigError` (thiserror): `Io { path, source }`, `Toml(#[from])`,
  `MissingSchema`, `InvalidSchema { schema }`.
- Tests assert on error *variants* (`matches!`), not on message text.

This works. Every failure mode has a test that proves it fires. The refactor
below is an improvement, not a repair.

## Why bother

The config file exists to be versioned — `schema = "v1"` is a promise that a
`v2` is coming. Today `schema` is a `String` that has been *checked* but is not
*constrained*: it can still hold anything, and every downstream reader has to
wonder again whether it is valid.

The payoff is the migration, not the elegance. Adding `v2` to a `String` means
grepping for every reader and hoping the grep was complete. Adding a `V2`
variant to an enum makes every incomplete `match` a compile error — the
compiler hands over the checklist.

Secondary win: the `SUPPORTED_SCHEMAS` array disappears. The variant list *is*
the list of supported versions, and it cannot drift out of sync with the parser.

## The core tension

Validation can live in exactly two places, and the choice is a real trade-off:

**A. At the serde boundary.** A `#[serde(rename = "v1")]` unit-variant enum
lets serde reject unknown versions before any hand-written code runs.

- Cheap — one attribute, no new types.
- But the failure becomes a `toml::de::Error` (`unknown variant ...`), wrapped
  in `ConfigError::Toml`. `InvalidSchema` becomes unreachable again, and the
  error wording goes back to belonging to the `toml` crate. That is the exact
  situation this project already deliberately moved away from.

**B. In an owned conversion step.** Parse into a permissive private struct,
then convert into a validated public one.

- Keeps `ConfigError::InvalidSchema` and `MissingSchema` real, with messages
  and types the library owns and callers can `match` on.
- Costs a second struct and a conversion.

**Decision: B.** This is a library whose consumers need to branch on failures,
and owning the error types was a deliberate earlier choice worth preserving.

## Target shape (sketch — not a solution)

```rust
#[derive(Deserialize)]
struct RawConfig {          // serde's shape: permissive, private
    schema: Option<String>,
    // categories, flattened as today
}

pub struct Config {         // the library's shape: validated, public
    pub schema: SchemaVersion,   // not Option, not String — cannot hold garbage
    // categories, unchanged
}

impl TryFrom<RawConfig> for Config { type Error = ConfigError; /* ... */ }
impl FromStr for SchemaVersion    { type Err   = ConfigError; /* ... */ }
```

`Config` stops deriving `Deserialize` — `RawConfig` takes that job. `from_str`
becomes roughly `toml::from_str::<RawConfig>(s)?.try_into()`.

`Category` and `Repo` stay exactly as they are and stay shared by both structs;
they have nothing to validate. So the duplication is two fields, not the whole
tree.

## Accepted trade-offs

- **Leave `SchemaVersion` exhaustive** (no `#[non_exhaustive]`). Adding `V2`
  then becomes a breaking change for consumers who `match` on it — which is
  *correct* here. A new config schema should force them to look.
- `SchemaVersion` should derive `Debug, Clone, Copy, PartialEq` (fieldless).
- The `to_owned()` inside `FromStr` is not a regression. An error that reports a
  bad value must own a copy of it. The allocation was never avoidable; this just
  moves it to the one place that genuinely needs it, on a path that only runs
  after everything already failed.

## Suggested order of work

Two steps, deliberately separate — the second one touches every existing test,
and two unknowns in flight at once is how a refactor goes bad.

1. **`SchemaVersion` + `FromStr`, in isolation.** `Config` untouched. Test it
   directly: `"v1"` → `V1`, `"pew-pew"` → `InvalidSchema`. Green before moving on.
2. **Split `RawConfig` off.** Move validation into `TryFrom`, drop
   `Deserialize` from `Config`, drop the `SUPPORTED_SCHEMAS` array, update the
   `schema` assertions in the tests that actually care about the schema.

## Open questions to answer before step 2

- Should `Config::from_str` keep its name once it no longer maps to
  `toml::from_str`? (Note: it already shadows the `FromStr::from_str`
  convention without implementing the trait.)
- Should `RawConfig` be `pub` at all, or stay private to the module?
- Does `TryFrom<RawConfig>` do *all* validation, or only the schema? Future
  candidates: duplicate repo URLs, empty categories, `folder` collisions across
  categories.

## Settled earlier — do not re-litigate

Decisions already made and reasoned through in this project:

- `from_file` takes `&Path`, not `AsRef<Path>` — one caller, and widening to
  `AsRef<Path>` later is near enough non-breaking. Deref coercion already
  handles `&PathBuf`.
- Errors carry owned data (`PathBuf`, `String`) because an error outlives the
  frame that made it.
- `thiserror` in the library, `anyhow` in `main.rs`. Never `anyhow::Error` in a
  public library signature.
- Assert on error *shape* (`matches!`, or `let`-else when the payload matters),
  never on message text — message text belongs to whoever wrote it, sometimes a
  dependency.
- `#[error(transparent)]` forwards `Display` and `source` verbatim; that is why
  wrapping `toml::de::Error` did not change any test output.
- `.clone()` on an error path is fine. `Option::take()` / `mem::take` are the
  tools when it is not.

## Still outstanding, unrelated to this fight

- `src/main.rs` still declares `mod config;` — the `lib.rs` split for the
  library + CLI shape has not happened yet.
- `main.rs` still uses a hardcoded path and `.expect()`; no argument parsing,
  no `anyhow`.
- No git logic exists yet. The plan of record is to shell out via
  `std::process::Command` before considering `git2`/`gix`.
