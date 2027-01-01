# Releasing

Every package has the same version. A tag with that number starts [release.yml](../.github/workflows/release.yml), which tests everything and publishes. A published version can't be changed or replaced, only followed by a new one.

```sh
tools/release/version.py 0.2.0
maker/build.sh
tools/release/pack.sh
git commit -am "Version 0.2.0" && git tag 0.2.0 && git push origin main 0.2.0
```

The first line sets the version everywhere. `build.sh` makes the maker for the other languages from its Rust code. `pack.sh` builds every package that you have the tools for into `dist`, and uploads nothing.

On a Mac, also run `maker/check.sh swift` before a release. [mac.yml](../.github/workflows/mac.yml) does the same, but GitHub's Macs are often busy, so nothing waits for it.

Swift and C++ need no registry: people get them straight from the tag. That is why the maker's C code is in git, although [build.sh](../maker/build.sh) writes it.

## Updates from Renovate

[Renovate](../.github/renovate.json5) looks for new versions on Monday mornings, UTC. The [Dependency Dashboard](https://docs.renovatebot.com/key-concepts/dashboard/) lists what it found. For the maker's libraries the rest goes by itself: once a day, [renovate.yml](../.github/workflows/renovate.yml) merges the pull requests that passed all checks, builds the maker again and releases the next patch version, with whatever else is on `main`.

Everything else waits for you: actions, the website's tool, the other languages' packages, the Rust widgets, the Rust the maker is built with, and big steps of the maker's libraries. Big are major versions, and in Rust also steps like 0.18 to 0.19. After you merge a big step for the maker, the check on `main` fails until the next run builds and releases it. *Actions*, *Renovate*, *Run workflow* does that at once.

The checks build every package, but can't try the sign-in and the upload. If those break, the release stops there: see *If something fails*.

To pause it, disable the workflow *Renovate* under *Actions*. Renovate itself needs the [Mend Renovate](https://github.com/apps/renovate) app installed on this repository. The config file is already here, so the app should skip its onboarding pull request.



## Once: accounts

**GitHub**, in the settings of the repository: under *Environments*, make `release`, and allow only tags like `*.*.*`. Leave *Required reviewers* off, because Renovate's releases go out by themselves.

| Registry | What to set up |
|---|---|
| [NuGet](https://www.nuget.org/account/trustedpublishing) | A *trusted publishing* policy: owner `nullkelvin`, repository `mascaron`, workflow `release.yml`, environment `release`, for new packages too. In GitHub, a variable `NUGET_USER` with your NuGet name |
| [Maven Central](https://central.sonatype.com/publishing/namespaces) | The namespace `dev.mascaron`. It gives you a TXT record to add to mascaron.dev in Cloudflare. Then a user token and a signing key, see below |
| npm, PyPI, crates.io, pub.dev | An account. The first version goes by hand, because the workflow can only be allowed for a package that exists |

The signing key for Maven Central:

```sh
gpg --quick-gen-key "Mascaron <nullkelvin@users.noreply.github.com>" rsa4096 sign never
gpg --list-secret-keys
gpg --keyserver hkps://keyserver.ubuntu.com --send-keys THE_KEY_ID
gpg --armor --export-secret-keys THE_KEY_ID | pbcopy
```

The password that you choose is `SIGNING_KEY_PASSWORD`, the long line in the list is `THE_KEY_ID`, and the last line copies `SIGNING_KEY`. The name and address in the key are public. In GitHub, add these secrets to the environment `release`: `MAVEN_CENTRAL_USERNAME` and `MAVEN_CENTRAL_PASSWORD` (the user token), `SIGNING_KEY` and `SIGNING_KEY_PASSWORD`.

## A new package

npm, PyPI, crates.io and pub.dev let the workflow publish only what exists already. So the first version of a package goes there by hand, before the tag:

| Registry | In the folder of the package |
|---|---|
| npm | `npm login`, `npm publish` |
| PyPI | `uv build . --out-dir dist/pypi`, `uv publish dist/pypi/*` with a token for the entire account |
| crates.io | `cargo login` with a token for `publish-new`, `cargo publish` |
| pub.dev | `dart pub publish`, then move the package to the publisher `mascaron.dev`. `flutter pub publish` hangs in some versions. The Dart maker needs `maker/build.sh` before |

Delete the tokens afterwards. Then let the workflow publish the package from the next version on. Owner, repository and workflow are the same as above, the environment is `release`:

- [PyPI](https://pypi.org/manage/projects/): *Manage*, *Publishing*, add a GitHub publisher.
- [crates.io](https://crates.io): in the settings of the crate, *Trusted Publishing*.
- [pub.dev](https://pub.dev/publishers/mascaron.dev/packages): in the *Admin* tab of the package, *Automated publishing*, with the tag pattern `{{version}}`, for `push` and `workflow_dispatch` events, and require the environment.
- [npm](https://www.npmjs.com/settings/nullkelvin/packages): in the settings of the package, *Trusted Publisher*, and allow `npm publish`. Do this right before the second release: npm drops the setting if nothing is published within two days.

## The website

[mascaron.dev](https://mascaron.dev) is the folder `site`. After every change to it on `main`, [site.yml](../.github/workflows/site.yml) builds it and puts it online. The face, the web player and the languages on the page are the ones in this repository, so a change there updates the website too.

```sh
cd site && npm ci
npm start
```

That shows it on http://localhost:8000. `npm run check` does what a pull request checks.

The lists of languages and code samples are drawn by the page's script. After a change to them, run `site/prerender.py`: it says how at the top.

Once, to let the workflow publish:

1. In Cloudflare, under *Manage Account*, *Account API Tokens*, create a token from *Edit Cloudflare Workers*. Limit it to the zone `mascaron.dev`.
2. In the settings of the repository, under *Environments*, make `website` and allow only the branch `main`. Add the token there as the secret `CLOUDFLARE_API_TOKEN`.
3. In the same environment, add the variable `CLOUDFLARE_ACCOUNT_ID`. It is in the address of your Cloudflare dashboard.
4. Under *Actions*, *Site*, choose *Run workflow*.

## If something fails

Run the failed jobs again. The workflow leaves out what a registry has already. If the packages themselves are wrong, fix them and release the next number.
