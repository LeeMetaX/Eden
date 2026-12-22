# Runbook: @@NAME@@

## Release

1. All sprint stories are `done` or back in `todo`; `python3 tools/nef.py status`.
2. Set the release version in `Cargo.toml` and commit, with `Cargo.lock`.
3. `python3 tools/nef.py package` locally. It runs the release gate (`verify --strict`: every docs placeholder filled, at least one goal post, no work in doing or review), the tests and a locked release build.
4. `git tag v<version> && git push origin v<version>`.
5. `.github/workflows/release.yml` repeats step 3 on GitHub and publishes the binary, `SHA256SUMS`, `RELEASE.json` and `RELEASE.md` as a GitHub release.

## Verify a release

```sh
sha256sum -c SHA256SUMS
```

`RELEASE.json` records the git commit, the lineage head hash and the goal posts the release was built against. Check the lineage head against `sdlc/lineage.jsonl` at that commit.

## Roll back

1. Mark the bad release as a pre-release or delete it: `gh release edit v<bad> --prerelease`.
2. Point users at the previous tag; its assets and checksums are unchanged.
3. Fix forward: new story, red, green, new tag. Tags are never moved.
