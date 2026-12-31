# Contributing to satz-wit

Read the [Code of Conduct](CODE_OF_CONDUCT.md).
Use the bug, feature or accessibility form in Issues to discuss substantial
changes. Send vulnerabilities through [private reporting](SECURITY.md).

## Try a change

1. Start from `master` and build the [example](README.md).
   Inspect `.githooks/commit-msg` before enabling it. Check
   `git config --get core.hooksPath` and existing hooks first. In a clone
   without custom hooks run `git config --local core.hooksPath .githooks`.
2. Reproduce the problem with a failing test, make the smallest fix, then
   simplify it with the tests passing. Review the [design](DESIGN.md)
   and [accessibility checks](ACCESSIBILITY.md).
3. Run `cargo fetch --locked` in the root and in `generate` to prepare both
   lockfiles for offline work. From the root, run `just lint` for rustfmt,
   Clippy and Rustdoc. Run `just test` to test the library and examples,
   build the Wasm guest and verify the generated bindings.

To run these checks without just, build and test the [example](README.md)
and run the following Cargo commands.

```sh
cargo fmt --all --check
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo test --locked --lib
cargo test --locked --lib --no-default-features --features build
cargo test --locked --lib --all-features
cargo test --locked --doc --all-features
cargo run --locked --manifest-path generate/Cargo.toml -- --check
```

Document public items and add runnable examples for new behavior.
Check for missing documentation and broken links with each feature combination.
The all-features build matches the API reference on docs.rs.

```sh
cargo rustdoc --locked --lib --no-default-features -- -D warnings -D missing-docs
cargo rustdoc --locked --lib -- -D warnings -D missing-docs
cargo rustdoc --locked --lib --no-default-features --features build -- -D warnings -D missing-docs
cargo rustdoc --locked --lib --all-features -- -D warnings -D missing-docs
```

For an intentional interface change, edit `plugin.wit` and regenerate
bindings with `cargo run --locked --manifest-path generate/Cargo.toml`.
Review the diff, rerun the tests and explain any guest migration.
The [Lint workflow](.github/workflows/lint.yml) also runs actionlint.
The [Test workflow](.github/workflows/test.yml) runs the full suite and a
publication dry run on pull requests. Pull requests and pushes to `master`
both run the library tests under coverage and require at least 80% line
coverage on handwritten library code. On `master` and pull requests from
this repository, the workflow uploads the report to
[Codecov](https://app.codecov.io/gh/satz-rs/satz-wit) using the
`CODECOV_TOKEN` repository secret. The report excludes generated
`src/bindings.rs`. Fork and Dependabot pull requests still run the
coverage check without uploading.

## Sign off and open a pull request

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/).
Make each commit one reviewable change. By signing off you certify the
[Developer Certificate of Origin](https://developercertificate.org/) (DCO)
and contribute under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).

```sh
git commit -s -m "fix(metadata): reject duplicate exports"
```

Use `type(scope)!: description` for commits and pull request titles.
Allowed types are `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`,
`ci`, `chore`, `style` and `revert`. The scope is optional and accepts
lowercase letters, digits and hyphens. If a custom hook exists, preserve it and
call `.githooks/commit-msg "$1"` from the existing commit message hook.

The local hook checks the first line offline. On GitHub, Semantic Pull
Request checks the title, including edits. Cocogitto checks the commit
history on pull requests and branch pushes. It skips merge commits so
GitHub's generated merge messages pass. Individual commits and squash
commits still need a conventional subject.

Describe the effect for plugin authors, link the issue and list checks run or
skipped. Flag breaking changes with `!` or a `BREAKING CHANGE:` footer.
Explain how existing guests can migrate.

## Maintainer setup

After the [commit workflow](.github/workflows/commit-messages.yml) runs on
a pull request, open **Settings → Rules → Rulesets** in GitHub. Create a
branch rule for the default branch and require pull requests and the
**Conventional Commits** status check from GitHub Actions. Apply it without
bypasses. When squashing, use the pull request title as the commit subject.

Pin actions to full commits. Review changes to permissions, dependencies,
hooks and [CODEOWNERS](.github/CODEOWNERS). Protect release tags.
Before the first push to the default branch, grant the release GitHub App
write access to contents and pull requests. Configure `APP_ID` and
`APP_PRIVATE_KEY` as Actions secrets.

## Releases

Each push to `master` runs [Release PR](.github/workflows/release-pr.yml).
When changes qualify for a release, release-plz opens or updates the release
pull request. To retry, choose **Actions → Release PR → Run workflow** and
select `master`.

Review the version and changelog.
Keep the generated branch and `chore(release): vX.Y.Z` title. Run
`cargo publish --locked --package satz-wit --registry crates-io --dry-run`
to check packaging without uploading.

Before merging the release pull request, confirm the repository, signing
identity and publishing rights. Protect the `crates-io` environment and
store a scoped `CARGO_REGISTRY_TOKEN` there.

Merging creates a tag and a draft GitHub release. The tag workflow runs
independently of branch and pull request tests. It extracts `plugin.wit`
from the Rust package, attests both files and signs the
interface. The release includes `plugin.wit` and `plugin.wit.sigstore.json`.
Actions downloads them again to verify the signature and provenance.

Publishing a stable GitHub release triggers a crates.io lookup. If the
version is missing, the protected job runs `cargo publish` for the
`satz-wit` version named by the tag. An existing version skips publication.
An unexpected registry response stops the workflow.

### Retry a release step

Under **Actions**, open **Release artifacts** or **Publish crate**, select
**Run workflow** and choose the release tag. Both workflows reject branches.
From the repository, set `TAG` to the release tag and run the command
for the step you need.

```sh
gh workflow run artifacts.yml --ref "$TAG"
gh workflow run publish.yml --ref "$TAG"
```

**Release artifacts** verifies the interface and signature, adds missing
files and stops on a mismatch. A verified draft becomes public, which
starts **Publish crate** automatically. Repairing an already public release
leaves it published. **Publish crate** accepts only a published stable
release and skips versions already on crates.io.

## Verify a release

Set `TAG` to the release tag, including the leading `v`, and `COMMIT` to
the full commit ID you reviewed. Run these commands in an empty directory.

```sh
repo=satz-rs/satz-wit
workflow="$repo/.github/workflows/artifacts.yml"
gh release download "$TAG" -R "$repo" -p plugin.wit -p plugin.wit.sigstore.json
cosign verify-blob --bundle plugin.wit.sigstore.json \
  --certificate-identity "https://github.com/$workflow@refs/tags/$TAG" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com plugin.wit
gh attestation verify plugin.wit -R "$repo" --signer-workflow "$workflow" --source-digest "$COMMIT"
```

For reproducible builds, pin Git dependencies to a reviewed commit with
`rev` and commit the guest lockfile. Record the tag, source commit and
checksums for each release. Verify signatures and provenance against that
commit and compare the standalone WIT with the copy in the crate. Repeat
those checks and test host compatibility before upgrading or rolling back.
