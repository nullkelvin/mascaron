# Releasing

Every package has the same version. A tag with that number starts [release.yml](../.github/workflows/release.yml), which tests everything, waits for your OK, and publishes. A published version can't be changed or replaced, only followed by a new one.

```sh
tools/release/version.py 0.2.0     # sets the version everywhere
maker/build.sh                     # the maker for the other languages, from its Rust code
tools/release/pack.sh              # builds every package into dist/, uploads nothing
git commit -am "Version 0.2.0" && git tag 0.2.0 && git push origin main 0.2.0
```

On a Mac, also run `maker/check.sh swift` before a release. [mac.yml](../.github/workflows/mac.yml) does the same, but GitHub's Macs are often busy, so nothing waits for it.

Swift and C++ need no registry: people get them straight from the tag. That is why the maker's C code is in git, although [build.sh](../maker/build.sh) writes it.

## Once: accounts

**GitHub**, in the settings of the repository: under *Environments*, make `release`. Turn on *Required reviewers* with yourself, and allow only tags like `*.*.*`.

| Registry | What to set up |
|---|---|
| [NuGet](https://www.nuget.org/account/trustedpublishing) | A *trusted publishing* policy: owner `nullkelvin`, repository `mascaron`, workflow `release.yml`, environment `release`, for new packages too. In GitHub, a variable `NUGET_USER` with your NuGet name |
| [Maven Central](https://central.sonatype.com/publishing/namespaces) | The namespace `dev.mascaron`. It gives you a TXT record to add to mascaron.dev in Cloudflare. Then a user token and a signing key, see below |
| npm, PyPI, crates.io, pub.dev | An account. The first version goes by hand, because the workflow can only be allowed for a package that exists |

The signing key for Maven Central:

```sh
gpg --quick-gen-key "Mascaron <nullkelvin@users.noreply.github.com>" rsa4096 sign never    # its password is SIGNING_KEY_PASSWORD
gpg --list-secret-keys                                       # the long line is THE_KEY_ID
gpg --keyserver hkps://keyserver.ubuntu.com --send-keys THE_KEY_ID
gpg --armor --export-secret-keys THE_KEY_ID | pbcopy         # this is SIGNING_KEY
```

The name and address in the key are public. In GitHub, add these secrets to the environment `release`: `MAVEN_CENTRAL_USERNAME` and `MAVEN_CENTRAL_PASSWORD` (the user token), `SIGNING_KEY` and `SIGNING_KEY_PASSWORD`.

## Once: the first version

The packages link to the repository and to mascaron.dev, so both should be online before.

1. By hand, for the four that need it:

   ```sh
   maker/build.sh

   npm login
   (cd players/js && npm publish)
   (cd maker/js && npm publish)

   for p in . players/python; do uv build $p --out-dir dist/pypi; done
   read -rs UV_PUBLISH_TOKEN && export UV_PUBLISH_TOKEN    # paste a PyPI token for the entire account, press Enter
   uv publish dist/pypi/*
   unset UV_PUBLISH_TOKEN                                  # and delete the token on PyPI

   cargo login
   (cd players/rust && cargo publish)
   (cd players/rust/egui && cargo publish)
   (cd players/rust/iced && cargo publish)
   (cd maker/core && cargo publish)

   (cd players/dart && flutter pub publish)
   (cd maker/dart && flutter pub publish)
   ```

2. Take the note "Version 0.1.0 is on its way" out of the [readme](../readme.md#install) and the same remark out of [maker/readme.md](../maker/readme.md#install), and push the tag: `git tag 0.1.0 && git push origin 0.1.0`. The workflow sees what is there already and publishes the rest.

3. Let the workflow publish those four from the next version on. Owner, repository and workflow are the same as above, the environment is `release`:

   - [PyPI](https://pypi.org/manage/projects/): for `mascaron` and `mascaron-player`, *Manage*, *Publishing*, add a GitHub publisher.
   - [crates.io](https://crates.io): in the settings of each of the four crates, *Trusted Publishing*.
   - [pub.dev](https://pub.dev/packages/mascaron/admin): for `mascaron` and `mascaron_maker`, *Automated publishing*, with the tag pattern `{{version}}`, and require the environment.
   - [npm](https://www.npmjs.com/package/mascaron/access): for `mascaron` and `mascaron-maker`, *Trusted Publisher*, and allow `npm publish`. Do this right before the second release: npm drops the setting if nothing is published within two days.

## The website

[mascaron.dev](https://mascaron.dev) is the folder `site`. After every change to it on `main`, [site.yml](../.github/workflows/site.yml) builds it and puts it online. The face, the web player and the languages on the page are the ones in this repository, so a change there updates the website too.

```sh
cd site && npm ci
npm start           # look at it on http://localhost:8000
npm run check       # what a pull request checks
```

The lists of languages and code samples are drawn by the page's script. After a change to them, run `site/prerender.py`: it says how at the top.

Once, to let the workflow publish:

1. In Cloudflare, under *Manage Account*, *Account API Tokens*, create a token from *Edit Cloudflare Workers*. Limit it to the zone `mascaron.dev`.
2. In the settings of the repository, under *Environments*, make `website` and allow only the branch `main`. Add the token there as the secret `CLOUDFLARE_API_TOKEN`.
3. In the same environment, add the variable `CLOUDFLARE_ACCOUNT_ID`. It is in the address of your Cloudflare dashboard.
4. Under *Actions*, *Site*, choose *Run workflow*.

After the first release, take the line "Version 0.1.0 is on its way" out of `site/public/index.html`.

## If something fails

Run the failed jobs again. The workflow leaves out what a registry has already. If the packages themselves are wrong, fix them and release the next number.
