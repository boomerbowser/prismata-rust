# M-0: the repository and the crate names

A walkthrough of plan entry M-0's remaining steps, for a person with
Meridian's accounts. Written 2 December 2026, after Meridian created
`boomerbowser/prismata-rust` on GitHub.

**Where things stand (read on 2 December 2026):**

- **The repository** `github.com/boomerbowser/prismata-rust` exists. It is
  public and empty: no commits, no default branch, no licence, created
  17:13 UTC.
- **Crate names:** all 24 names design 01 §2 uses were unclaimed on crates.io:
  `prismata`, `prismata-core`, `prismata-motion`, `prismata-scene`,
  `prismata-text`, `prismata-render`, `prismata-a11y`, `prismata-ui`,
  `prismata-charts`, `prismata-media`, `prismata-commerce`, `prismata-editor`,
  `prismata-blocks`, `prismata-platform`, `prismata-sound`, `prismata-shell`,
  `prismata-embed`, `prismata-bevy`, `prismata-egui`, `prismata-iced`,
  `prismata-codegen`, `prismata-testkit`, `prismata-catalogue` and
  `cargo-prismata`. Checked one by one against the registry's API.

**The order matters.** crates.io allocates names first come, first served, and
has no reservation mechanism other than publishing. Its usage policy forbids a
crate that "exists only to reserve a name for a prolonged period of time"
without "genuine functionality, purpose, or significant development activity
on the corresponding repository". So the repository gets its history first,
and the names second, each pointing at it.

---

## Part 1 · The repository

### 1.1 Decide visibility

The repository is public, like `prismata`, `prismata-react` and
`prismata-preview`. Pushing this folder publishes Meridian's brief and rulings
verbatim (`docs/requirements.md`), the plan's sizing and team, and the spike
findings. If any of that should not be public before 0.1.0, make the repository
private first (Settings → General → Danger Zone → Change visibility) and make
it public at the alpha. crates.io names will point at a private repository
until then, which the policy allows as long as development is happening.

### 1.2 The first push

This planning folder becomes the repository's start (plan §5). Build output
stays out. From `~/Development/prismata/prismata-rust`:

```bash
cat > .gitignore <<'EOF'
target/
.DS_Store
EOF
```

```bash
git init -b main
```

```bash
git add .gitignore README.md HANDOFF.md docs proposal spikes tools
```

```bash
git status --short | head -100
```

Check that no `target/` path is listed, then:

```bash
git commit -m "Prismata Rust: design proposal, development plan and spikes S-06, S-07"
```

```bash
git remote add origin https://github.com/boomerbowser/prismata-rust.git
```

```bash
git push -u origin main
```

### 1.3 The licence files

D-5 ruled `MIT OR Apache-2.0`. Add `LICENSE-MIT` and `LICENSE-APACHE` at the
root in the next commit (GitHub's "Add file → Create new file", type
`LICENSE-MIT` and choose the template; the same for Apache-2.0), naming Meridian
Digital as the copyright holder. GitHub shows a dual licence correctly when
both files are present.

### 1.4 Settings

| Setting | Where | Value | Why |
|---|---|---|---|
| Description | About (gear icon) | "Prismata Rust: Meridian's design system as a hosted Rust component library" | Shown on crates.io too |
| Topics | About | `rust`, `design-system`, `ui`, `wgpu`, `prismata` | Discoverability |
| Merge methods | Settings → General → Pull Requests | Allow rebase merging only; untick merge commits and squash | `main` is linear (plan §8) |
| Delete head branches | same | On | Short branches |
| Ruleset for `main` | Settings → Rules → Rulesets → New branch ruleset | Target the default branch; require a pull request with 1 approval; require linear history; block force pushes; restrict deletions. Add "require status checks" once CI exists (F-01) | Plan §8 |
| Environment `release` | Settings → Environments | Required reviewer: a Meridian maintainer; deployment branches and tags: `v*` tags only | Guards crates.io trusted publishing (Part 2.7) |
| Actions | Settings → Actions → General | Allow GitHub-authored and verified actions; workflow permissions read-only by default | `id-token: write` is granted per job, only in the release workflow |

This session can do 1.2 to 1.4 with `gh`, which is signed in as `boomerbowser`,
if Meridian says so. The rest of M-0 needs a person.

---

## Part 2 · The crate names

### 2.1 What a placeholder is

Each name is claimed by publishing version `0.0.0` of a crate that says what it
will be, links to the repository, carries the licence and contains nothing
else. When F-01 creates the real workspace, the real `0.1.0-alpha` replaces it
under the same name.

```toml
# reserve/prismata-core/Cargo.toml
[package]
name = "prismata-core"
version = "0.0.0"
edition = "2024"
license = "MIT OR Apache-2.0"
description = "Reserved for Prismata Rust: tokens, recipes and arithmetic with no renderer. Not usable yet; see the repository."
repository = "https://github.com/boomerbowser/prismata-rust"
readme = "README.md"
```

```rust
// reserve/prismata-core/src/lib.rs
//! Reserved for Prismata Rust's core crate. Development happens at
//! <https://github.com/boomerbowser/prismata-rust>; nothing is published here yet.
#![no_std]
```

The placeholders belong in the repository (a `reserve/` folder), committed and
published from it, never from a temporary folder. This session can write the
24 placeholder folders when asked. Publishing them is Meridian's step.

### 2.2 Which names, and when

Two ways to do it (Meridian's choice):

- **All 24 now.** Every name is protected from today. Each placeholder names
  the plan entry that will fill it, and the repository shows active
  development. The risk is the policy's "prolonged period": some crates
  (`prismata-bevy`, `cargo-prismata`) will not have content for months. The
  repository's activity is the answer the policy accepts.
- **The base now, the rest as each is built.** `prismata`, `prismata-core`,
  `prismata-motion` and `prismata-codegen` get content within the foundation's
  first weeks (F-00 to F-04). The other twenty are claimed by the F or C entry
  that creates each one. A stranger could take one meanwhile.

**Recommended: all 24 now, after the first push.** The names are the library's
public identity, and losing one to someone else cannot be undone.

### 2.3 The account

1. Sign in at crates.io with the GitHub account that should own the crates
   (`boomerbowser`, or a Meridian account), and verify the email address on
   the account page. crates.io will not accept a publish without a verified
   email.
2. Decide on a second owner now, so that one person's absence cannot lock the
   names (2.6).

### 2.4 The token

At crates.io → Account Settings → API Tokens → New Token:

- **Scopes:** `publish-new` (and `publish-update` for the later alphas).
- **Crates:** restrict it to the pattern `prismata*`, and add `cargo-prismata`.
- **Expiry:** a few days. The token exists only for the first publish.

Then, in a terminal on the publishing machine, paste it when asked:

```bash
cargo login
```

Do not paste the token into a chat or a file. `cargo login` stores it in
`~/.cargo/credentials.toml`; `cargo logout` removes it.

### 2.5 Publish

From the repository, for each placeholder:

```bash
cargo publish --dry-run --manifest-path reserve/prismata-core/Cargo.toml
```

```bash
cargo publish --manifest-path reserve/prismata-core/Cargo.toml
```

crates.io limits how quickly new names can be published. If it answers
"too many requests", wait as long as the message says and continue. Publish
`prismata` and `prismata-core` first. A placeholder published by mistake can be
deleted by its owner within 72 hours (crates.io usage policy).

### 2.6 A second owner

```bash
cargo owner --add <second-github-username> --manifest-path reserve/prismata-core/Cargo.toml
```

The person must have signed in to crates.io once. A GitHub team can be added
as an owner instead (`github:<org>:<team>`), but that needs a GitHub
organisation; `boomerbowser` is a user account. A team can publish and yank
but cannot change owners, so keep at least two named people.

### 2.7 After the first publish: trusted publishing

crates.io can then take releases from GitHub Actions with no stored token. The
first publish of each crate must use a token, which is why 2.4 comes first.
For each crate: crates.io → the crate → Settings → Trusted Publishing → Add →
GitHub, with owner `boomerbowser`, repository `prismata-rust`, workflow
`release.yml`, environment `release`. The release workflow (plan §10, F-01)
then uses `rust-lang/crates-io-auth-action` with `permissions: id-token:
write`. Once it works, revoke the token from 2.4.

### 2.8 Record it

Tell this session when the names are published. It records the date and the
owners in `docs/requirements.md` and closes M-0 in `handoff-entries.md`. Core's
registry record (`core/tokens/libraries.json`, `package` still `null`) changes
through plan entry P-2, in core's own review, not from here.
