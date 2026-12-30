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
| new | your browser opens its filled-in page. Look at it, confirm that you built it or ported it as its license allows, and choose **Publish plugin** within 30 minutes. An agent cannot do this step. Only one upload waits for each account: the next one replaces it, so publish one plugin before you upload another. |
| yours already, with a higher version | nothing yet: the Community measures it beside the versions before and the command prints the result. Look at it, then publish with `--publish --changes "what is new"`. |

| Option | What it does |
|---|---|
| `--publish` | publishes a new version of your plugin, needs `--changes` |
| `--changes "<text>"` | what is new, up to 1000 characters. People read it before they update their projects |
| `--compatible` | says that the version is backwards compatible: projects made with an earlier version keep working with it. Leave it out when you are not sure |
| `--source <https address>` | the source shown on the plugin's page: for a port the original's repository, else your own. It warns when the plugin's folder has changes that are not pushed |
| `--to <address>` | another Community, like a local one at `https://localhost:8090`. It has a key of its own |
| `--no-open` | prints the address and opens no browser |

## A new version

1. A setting that an earlier version has must stay. A version without it is refused, and the answer names what is missing. See
   [Migrations](./15-migrations.md).
2. The Community opens projects made with your last five versions in the new one and measures the sound, up to some minutes. The
   result refuses nothing, but people see it when they update. Check it before you publish: a sound you did not mean to change
   shows here. `/plugin-compare` in openDAW does the same with two files on your computer and plays both sounds.
3. Whether it is backwards compatible is for the author to say, the measurement does not answer it. An agent asks the user.

## Without the command

Any program can make the same calls. Each carries the key as `Authorization: Bearer <key>`:

| Call | What it does |
|---|---|
| `GET /api/agent/me` | says whose key it is: `{handle, scope}` |
| `POST /api/agent/plugins/check?source=<https address>` | takes the file as the body (`Content-Type: application/octet-stream`), checks it and publishes nothing. `action` is `new` or `update`, `upload` names the checked file for 30 minutes, and `problem` says why openDAW could not draw the panel, the page has no picture then |
| `GET /api/agent/plugins/<upload>/measurement` | how a new version compares with the ones before: `state` is `running` until it is `done` (or `unavailable`), then `versions` lists `{version, status, reason}` with `same`, `different` or `broken` |
| `POST /api/agent/plugins` | publishes a checked new version that is measured: `{"upload": "<upload>", "changes": "what is new", "compatible": true}`, answers `{path, url}` |

For a new plugin the check answers `confirm`, the address where you publish it yourself. Errors come as `{"error": "…"}` in
plain words, with status 401 for a missing or removed key, 400 when `changes` is missing, 409 for a version that is on the site
already or still measured, 422 for a file that cannot be read or would break projects, 429 for more than 6 checks a minute, and 503 while openDAW's studio, which draws the picture of the panel,
does not answer. After a 503 nothing was uploaded: try again in a few minutes.

## Before you share

1. `description` and `license` are in [plugin.json](./04-plugin-json.md#license). What the file does not say, the form asks
   for, and a new version keeps what its page says.
2. A port keeps the license of its original. Put its text into `LICENSE` and the original's authors into `NOTICE.md` in the
   plugin's folder: `npm run build` packs both. Under the GPL and AGPL the port's source must be available too: push
   it first and name its address in `NOTICE.md`, beside the original's.
3. The source of a port points to the original's repository, at the version you ported, not to the port:
   `--source https://github.com/lemus-dev/lemus/tree/ro-mono-303-v0.5.1` for Ro Mono 303. A plugin of your own points to your
   repository.
4. You tested it in openDAW itself, see [Testing](./19-testing.md). The Community asks openDAW to draw the panel for the
   picture. When your panel fails there, the page has no picture and the check says why. Fix it before you publish.
5. The id and a published version stay for good. A version is never replaced, so raise `version` for every upload.
