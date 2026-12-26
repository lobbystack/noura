# Test the finished app

`crates/finished-app` takes the app people download, clicks through it as they would, and compares pictures of its screens with approved ones. It finds what the other tests can't: a plugin that fails only in the package, an empty page that asks for the wrong thing, or a screen that changed when nobody meant it to.

It runs on release candidates and at night, never on a pull request. It builds none of Noura.

## Test a release candidate

Once the release's **build** jobs pass, run the workflow on its tag:

```sh
gh workflow run finished-app.yml -f tag=v0.9.0
```

The release workflow doesn't wait for the result. It publishes once **sign-linux** and **deploy-server** pass, so a fault found later needs a new version, unless someone holds back an approval those jobs ask for.

The workflow installs the `.dmg`, the `.msi` and the `.deb` from that release and runs the journeys on each system. Linux also compares the pictures. When a part fails, download the run's `finished-app-<system>` artifact. It holds a picture of the screen, its text and Noura's log for a failed journey, and a sheet with the old picture, the new one and the difference for each changed screen.

At night it does the same with the newest release.

The tests come from the release's own tag, because they know its screens. To use a corrected test, name its branch with `-f tests=<branch>`. The approved pictures come from the branch the workflow runs on.

## Approve new pictures

When a screen changed on purpose, approve what Linux drew in that run, then commit the pictures:

```sh
cd crates/finished-app
cargo run -- approve --run <run ID>
```

To approve only some, add their names, such as `orbs-empty-light`.

## Run it on your Mac

Make a test copy of any `Noura.app`. The copy has its own home folder, keychain and bundle identifier, so it leaves your Noura and your notes alone:

```sh
cd crates/finished-app
mac/copy.sh ~/Downloads/Noura.app ~/noura-test
cargo run -- run --copy ~/noura-test --plugins <folder with the .noura-plugin.zip files> --version 0.9.0
```

Your terminal needs the Accessibility and Screen Recording permissions. The copy stays behind your windows and never moves your pointer. Every part together takes about two minutes. To run less, add a name, such as `first-orb` or `pictures/dark`.

A Mac draws text differently from Linux, so its pictures compare only with ones you approved on the same Mac with `cargo run -- approve`. Git ignores those.

## Add a journey or a screen

Journeys are functions in `src/journeys.rs`, and the screens are a list in `src/gallery.rs`. Both find a control by the role and name it gives a screen reader, such as `button[name='New Orb']`. To see those names, pipe `read` into `cargo run -- try` with the same options as `run`.

After each click, a journey fails if anything on screen reports an error, so you don't need to check for that yourself.

## Why it works from outside

The tests read Noura's window through the system's accessibility tree and send mouse and keyboard input, using the [xa11y](https://crates.io/crates/xa11y) crate on all three systems. We considered a door in the app that takes commands from a test. It would ship to everyone or make the tested app differ from the one people install, and the outside route needed no change to Noura.

In CI the pointer and keyboard are real. A Mac someone is using can't spare them, so there `mac/copy.sh` signs the copy to accept a small library, `src/quiet.m`, that hands input to the copy's window. A copy is therefore signed differently from the download, and only CI tests the exact package.

## What the pictures forgive

A picture passes with up to 24 changed pixels, where a pixel counts once a color channel moves by more than 12 of 255. That forgives a smoothed edge and still catches a changed word. Only Linux compares in CI, with Mesa's software driver on a fixed Ubuntu version, because graphics drivers differ between computers.
