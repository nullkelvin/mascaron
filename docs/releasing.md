# Releasing

Every package has the same version. A tag with that number starts [release.yml](../.github/workflows/release.yml), which tests everything, waits for your OK, and publishes. A published version can't be changed or replaced, only followed by a new one.

```sh
tools/release/version.py 0.2.0     # sets the version everywhere
maker/build.sh                     # the maker for the other languages, from its Rust code
tools/release/pack.sh              # builds every package into dist/, uploads nothing
git commit -am "Version 0.2.0" && git tag 0.2.0 && git push origin main 0.2.0
```

Swift and C++ need no registry: people get them straight from the tag. That is why the maker's C code is in git, although [build.sh](../maker/build.sh) writes it.

## Once: accounts

**GitHub**, in the settings of the repository: under *Environments*, make `release` and `release-player`. In both, turn on *Required reviewers* with yourself, and allow only tags like `*.*.*`.

| Registry | What to set up |
|---|---|
| [PyPI](https://pypi.org/manage/account/publishing/) | Two *pending publishers*: owner `nullkelvin`, repository `mascaron`, workflow `release.yml`. For project `mascaron` the environment `release`, for `mascaron-player` the environment `release-player` |
| [NuGet](https://www.nuget.org/account/trustedpublishing) | A *trusted publishing* policy: the same owner, repository and workflow, environment `release`, for new packages too. In GitHub, a variable `NUGET_USER` with your NuGet name |
| [Maven Central](https://central.sonatype.com/publishing/namespaces) | The namespace `dev.mascaron`. It gives you a TXT record to add to mascaron.dev in Cloudflare. Then a user token and a signing key, see below |
| npm, crates.io, pub.dev | An account. They only accept a workflow for a package that exists, so the first version goes by hand |

The signing key for Maven Central:

```sh
gpg --quick-gen-key "Mascaron <you@example.com>" ed25519 sign never
gpg --keyserver keys.openpgp.org --send-keys THE_KEY_ID    # confirm the address in the mail you get
gpg --armor --export-secret-keys THE_KEY_ID                # this is SIGNING_KEY
```

The address in the key is public. In GitHub, add these secrets to the environment `release`: `MAVEN_CENTRAL_USERNAME` and `MAVEN_CENTRAL_PASSWORD` (the user token), `SIGNING_KEY` and `SIGNING_KEY_PASSWORD`.

## Once: the first version

The packages link to the repository and to mascaron.dev, so both should be online before.

1. By hand, for the three that need it:

   ```sh
   maker/build.sh

   npm login
   (cd players/js && npm publish)
   (cd maker/js && npm publish)

   cargo login
   (cd players/rust && cargo publish)
   (cd players/rust/egui && cargo publish)
   (cd players/rust/iced && cargo publish)
   (cd maker/core && cargo publish)

   (cd players/dart && flutter pub publish)
   (cd maker/dart && flutter pub publish)
   ```

2. Take the note "Version 0.1.0 is on its way" out of the [readme](../readme.md#install) and the same remark out of [maker/readme.md](../maker/readme.md#install), and push the tag: `git tag 0.1.0 && git push origin 0.1.0`. The workflow sees what is there already and publishes the rest.

3. Let the workflow publish those three from the next version on. Owner, repository and workflow are the same as above, the environment is `release`:

   - [crates.io](https://crates.io): in the settings of each of the four crates, *Trusted Publishing*.
   - [pub.dev](https://pub.dev/packages/mascaron/admin): for `mascaron` and `mascaron_maker`, *Automated publishing*, with the tag pattern `{{version}}`, and require the environment.
   - [npm](https://www.npmjs.com/package/mascaron/access): for `mascaron` and `mascaron-maker`, *Trusted Publisher*, and allow `npm publish`. Do this right before the second release: npm drops the setting if nothing is published within two days.

## If something fails

Run the failed jobs again. The workflow leaves out what a registry has already. If the packages themselves are wrong, fix them and release the next number.
