# Test the finished app

`crates/finished-app` takes the app people will install, clicks through it as they would, and compares pictures of its screens with approved ones. It finds what the other tests can't: a plugin that fails only in the package, an empty page that asks for the wrong thing, or a screen that changed when nobody meant it to.

It runs on a commit before you tag it, and at night on `main`. It never runs on a pull request.

## Test a commit before you tag it

```sh
gh workflow run finished-app.yml -f commit=<full commit ID>
```

The workflow builds the packages with `release.yml`'s own steps, without its secrets, and publishes nothing. It then installs the `.dmg`, the `.msi` and the `.deb` and runs the journeys on each system. Linux also compares the pictures. The build takes most of the time, as it does in a release.

When a part fails, download the run's `finished-app-<system>` artifact. A failed journey leaves a picture of the screen, its text and Noura's log. A changed screen leaves a sheet with the old picture, the new one and the difference.

A failure at night shows only as a failed run.

## Approve new pictures

When a screen changed on purpose, approve what Linux drew in that run, then commit the pictures:

```sh
cd crates/finished-app
cargo run -- approve --run <run ID>
```

To approve only some, add their names, such as `orbs-empty-light`. An approved picture says how a screen looks today, not that it can't be better. When you improve the screen, approve it again.

To test the same packages with the new pictures or a corrected test, add the branch that holds them. The packages of a commit stay for 14 days, so this builds nothing:

```sh
gh workflow run finished-app.yml -f commit=<full commit ID> -f tests=<branch>
```

## Run it on your Mac

Make a test copy of any `Noura.app`. The copy has its own home folder, keychain and bundle identifier, so it leaves your Noura and your notes alone:

```sh
cd crates/finished-app
mac/copy.sh ~/Downloads/Noura.app ~/noura-test
cargo run -- run --copy ~/noura-test --plugins <folder with the .noura-plugin.zip files> --version 0.9.0
```

Your terminal needs the Accessibility and Screen Recording permissions. The copy stays behind your windows and never moves your pointer. Every part together takes about three minutes. To run less, add a name, such as `chat` or `pictures/dark`.

A Mac draws text differently from Linux, so its pictures compare only with ones you approved on the same Mac with `cargo run -- approve`. Git ignores those.

## Add a journey or a screen

Journeys are functions in `src/journeys.rs`, and the screens are a list in `src/gallery.rs`. Journeys find a control by the role and name it gives a screen reader, such as `button[name='New Orb']`. Pictures also run in French, so their steps count controls instead. To see the names, pipe `read` into `cargo run -- try` with the same options as `run`.

After each click, a journey fails if anything on screen reports an error, so you don't need to check for that yourself.

Chat and Orbs talk to `src/model.rs`, a stand-in for a model that speaks Ollama's protocol on this computer and answers from a script. To make it do something new, add a line to the script.

## Why it works from outside

The tests read Noura's window through the system's accessibility tree and send mouse and keyboard input, using the [xa11y](https://crates.io/crates/xa11y) crate on all three systems. We considered a door in the app that takes commands from a test. It would ship to everyone or make the tested app differ from the one people install, and the outside route needed no change to Noura.

In CI the pointer and keyboard are real. A Mac someone is using can't spare them, so there `mac/copy.sh` signs the copy to accept a small library, `src/quiet.m`, that hands input to the copy's window. A copy is therefore signed differently from the download, and only CI tests the exact package.

## What the pictures forgive

A picture passes with up to 24 changed pixels, where a pixel counts once a color channel moves by more than 12 of 255. That forgives a smoothed edge and still catches a changed word. Only Linux compares in CI, with Mesa's software driver on a fixed Ubuntu version, because graphics drivers differ between computers.

While it's pictured, Noura believes it's April 7, 2026, so the calendar and tasks look the same every day. On Linux that takes `libfaketime`, and on a Mac the copy's library. The update server's certificate isn't valid on that day, so a Mac skips the General page of Settings, which would report an error.

## What it doesn't cover yet

- **Downloading a plugin**: the app takes plugins only from GitHub, and only the files its build names. Before a tag, those aren't there. A runner can stand in for GitHub with its own certificate and hosts file, as `github.py` and `network.sh` in the plugin release check do. The journey could then add each plugin in Settings.
- **Two computers that sync**: this needs a sync server on the runner, two copies of Noura open at once, where the tests now drive one, and a browser with a virtual passkey to sign in.
- **Updating from the last version**: the app installs only an update signed with the release key, which exists only in the `release` environment. A test before the tag can install the new package over the old one and check that the workspace, plugins and settings survive. The updater itself can be tested only with a signed release.
- **A plugin built in Chat**: the stand-in model would need a finished plugin to install, such as a small one the workflow builds beside the others. It would copy the plugin into the workspace with a command and call `install_plugin`. The journey would then use the plugin, restart and use it again.
- **Screens in the middle of something**: no picture shows an answer in Chat, a waiting approval, a graph with notes, or a menu.
