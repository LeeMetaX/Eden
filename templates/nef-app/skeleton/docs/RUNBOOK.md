# Runbook: @@NAME@@

## Release

1. All sprint stories are `done` or back in `todo`; `python3 tools/nef.py status`.
2. Set the release version in `Cargo.toml` and commit, with `Cargo.lock`.
3. `python3 tools/nef.py package` locally. It runs the release gate (`verify --strict`: every docs placeholder filled, at least one goal post, no work in doing or review), the tests and a locked release build.
4. Merge to the default branch, then on GitHub: Actions > release > Run workflow. It creates the tag `v<version>` itself, and stops if that tag is already on another commit: raise the version in `Cargo.toml`. From a clone, `git tag v<version> && git push origin v<version>` does the same.
5. `.github/workflows/release.yml` repeats step 3 on GitHub and publishes the binary, `SHA256SUMS`, `RELEASE.json` and `RELEASE.md` as a GitHub release.

Do not create the release or its tag on GitHub's Releases page. The workflow then stops because the release exists, and with immutable releases on, files cannot be added and that version cannot be used again.

## Verify a release

```sh
sha256sum -c SHA256SUMS
```

`RELEASE.json` records the git commit, the lineage head hash and the goal posts the release was built against. Check the lineage head against `sdlc/lineage.jsonl` at that commit.

## Roll back

1. Mark the bad release as a pre-release or delete it: `gh release edit v<bad> --prerelease`.
2. Point users at the previous tag; its assets and checksums are unchanged.
3. Fix forward: new story, red, green, new tag. Tags are never moved.
