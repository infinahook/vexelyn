# Installation

## Supported target

Linux x86_64. Validated on Debian 13 (trixie), Wayland/Cutefish, Rust 1.100.
Fedora and Arch should work; package scripts for RPM/Arch are future work.

## From source (recommended)

```bash
git clone https://github.com/arbigenix/vexelyn.git
cd vexelyn
./scripts/install.sh
```

This builds the release binaries and installs to:

- `~/.local/bin/vexelyn`
- `~/.local/bin/vexelyn-server`
- `~/.local/bin/vexelyn-desktop`
- `~/.local/share/applications/vexelyn.desktop`
- `~/.local/share/icons/hicolor/scalable/apps/vexelyn.svg`
- `~/.config/systemd/user/vexelyn.service`

Optional service (starts the server at login):

```bash
./scripts/install.sh --enable-service
```

### Build dependencies (Debian/Ubuntu)

```bash
sudo apt install build-essential pkg-config libssl-dev bubblewrap libsqlite3-dev \
  libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev \
  libxi-dev libgl1-mesa-dev libegl1-mesa-dev libfontconfig1-dev \
  libdbus-1-dev libsecret-1-dev curl ca-certificates chromium
# optional Computer Use (isolated Xvfb desktop)
sudo apt install xvfb openbox xdotool imagemagick xterm
```

Rust is installed with rustup if absent.

## First run

```bash
vexelyn start
```

This starts the server on `http://127.0.0.1:8787` and opens the Studio. On the
first start VEXELYN creates:

- `~/.local/share/vexelyn/vexelyn.db` (SQLite, WAL)
- `~/.local/share/vexelyn/api-token` (mode 0600)
- `~/.config/vexelyn/config.toml` (optional; defaults are used if absent)

## Configure a model

### Ollama (local, no API key)

```bash
ollama serve
ollama pull llama3.2
```

In the Studio: **Providers → Ajouter**, type `ollama`, base URL
`http://127.0.0.1:11434/v1`, model `llama3.2`. No key is required. Test.

### OpenAI-compatible API

1. **Vault → Initialiser** and choose a passphrase.
2. **Providers → Ajouter**, type `openai` or `openai_compatible`.
3. Paste the API key. It is encrypted in the Vault and the provider stores only
   `vault://<id>`.
4. Test the connection and choose a default model.

Anthropic is supported without streaming. AWS Bedrock and Google Vertex require
custom endpoints/config in this version.

## CLI

```bash
vexelyn status
vexelyn doctor
vexelyn agent list
vexelyn agent create Researcher --role researcher
vexelyn provider list
vexelyn workflow list
vexelyn memory search invoice
vexelyn approval list
# config.toml — remote computer
[computer]
remote_host = "example.lan"
remote_user = "alice"
remote_port = 22

# config.toml
[storage]
backup_interval_hours = 24
max_backups = 10

vexelyn backup
vexelyn restore /path/to/backup.db --yes
```

Commands use the same HTTP services as the Studio and the local token file.

## Desktop entry

`VEXELYN` appears in the application menu after installation. It launches
`vexelyn-desktop`, which starts the server if needed and opens Chromium in
`--app` mode with a dedicated profile. If Chromium is absent it falls back to
the default browser. Electron is not used.

## Configuration

Default paths can be overridden:

```bash
export VEXELYN_DATA_DIR="$HOME/.local/share/vexelyn"
export VEXELYN_PORT=8787
export VEXELYN_BIND=127.0.0.1
export VEXELYN_LOG=info
export VEXELYN_APPROVAL_MODE=balanced   # strict | balanced | autonomous
export VEXELYN_AUTH_TOKEN=...           # optional, >=16 chars
```

`config.toml` structure is documented in
`crates/vexelyn-domain/src/config.rs` and can be printed with `vexelyn config`.

## Uninstall

```bash
./scripts/uninstall.sh
```

Binaries and desktop entries are removed. Data under `~/.local/share/vexelyn`
and `~/.config/vexelyn` is intentionally preserved. Delete it explicitly to
erase all local data.
