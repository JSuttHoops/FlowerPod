# Contributing to FlowerPod

Keep each pull request focused on one change. Coding agents are welcome. Review the diff and try the result yourself. If you used an agent, please consider listing the model and version in your pull request. It’s optional and helps other contributors trace how the change was made.

## Reproduce the problem

For playback bugs, include the episode timestamp and the steps that triggered the problem. For feed bugs, share a public feed URL or a small example with the same structure. Check a second publisher that uses the same format.

Keep private feed URLs, subscriptions, OPML files, downloaded episodes and personal logs out of issues and commits.

## Test your change

Test every function you add or change, including failure cases. Add a regression test for each fix. From a [prepared checkout](docs/testing.md#standalone-checkout), run the following checks.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --features store
python -m unittest discover -s tools -p "test_*.py" -v
```

For phone changes, [test in the emulator](docs/testing.md#windows-emulator-workspace) or on a handset. Check that a failed refresh leaves the library intact. For player changes, try pausing, seeking and resuming. For interface changes, include a screenshot or short recording and try **Reduce motion**.

In your pull request, explain what changed, where you tested it and what you couldn’t verify.

## Write for a new listener

Update the README when setup or behavior changes. Use plain language and check the steps from a fresh checkout. If the architecture changes, a small Mermaid diagram in the [design notes](docs/design.md) can help explain how the parts connect.
