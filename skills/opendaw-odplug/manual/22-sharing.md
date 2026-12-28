# Sharing

Members share plugins on the [openDAW Community](https://opendaw.community), by hand with **New plugin**, or with the
command below, which an agent can run too. It takes odPlugs and WebCLAPs up to 64 MB.

## The agent key, once

1. On the Community, open Settings → Publishing → Agent keys and make a key. It is shown once.
2. In your own terminal, in this repository, run `npm run share -- key` and paste it. It is kept in
   `~/.config/opendaw/community-keys.json`, readable by you only.

The key uploads plugins in your name and opens nothing else. Never paste it into a chat, a command or a file of the
repository. When it got out, remove it in Settings and make a new one. `OPENDAW_COMMUNITY_KEY` in the environment takes the
place of the saved key for opendaw.community.

## Uploading

```
npm run build -- <folder>
npm run share -- <folder>
```

It checks the file and prints the account, name, id, version and license. A WebCLAP goes by its file:
`npm run share -- path/to/plugin.wclap.tar.gz`.

| The plugin is | What happens |
|---|---|
| new | your browser opens its filled-in page. Look at it, confirm that you built it or ported it as its license allows, and choose **Publish plugin** within 30 minutes. An agent cannot do this step. |
| yours already, with a higher version | nothing yet. With `--publish` the version is published at once. |

| Option | What it does |
|---|---|
| `--publish` | publishes a new version of your plugin |
| `--source <https address>` | the address of the source code, shown on the plugin's page. It warns when the plugin's folder has changes that are not pushed |
| `--to <address>` | another Community, like a local one at `https://localhost:8090`. It has a key of its own |
| `--no-open` | prints the address and opens no browser |

## Before you share

1. `description` and `license` are in [plugin.json](./04-plugin-json.md#license). What the file does not say, the form asks
   for, and a new version keeps what its page says.
2. A port keeps the license of its original. Put its text into `LICENSE` and the original's authors into `NOTICE.md` in the
   plugin's folder: `npm run build` packs both. Under the GPL and AGPL the source must be available, so push it first and
   give its address with `--source`.
3. You tested it in openDAW itself, see [Testing](./19-testing.md). The Community asks openDAW to draw the panel for the
   picture: when the page shows plain knobs instead of your panel, the panel failed there.
4. The id and a published version stay for good. A version is never replaced, so raise `version` for every upload.
