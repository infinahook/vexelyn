# Installation

## Supported target

Linux x86_64. Validated on Debian 13 (trixie), Wayland/Cutefish, Rust 1.100.
Fedora and Arch should work; package scripts for RPM/Arch are future work.

## From source (recommended)

```bash
git clone https://github.com/arbigenix/syntara.git
cd syntara
./scripts/install.sh
```

This builds the release binaries and installs to:

- `~/.local/bin/syntara`
- `~/.local/bin/syntara-server`
- `~/.local/bin/syntara-desktop`
- `~/.local/share/applications/syntara.desktop`
- `~/.local/share/icons/hicolor/scalable/apps/syntara.svg`
- `~/.config/systemd/user/syntara.service`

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
syntara start
```

This starts the server on `http://127.0.0.1:8787` and opens the Studio. On the
first start VEXELYN creates:

- `~/.local/share/syntara/syntara.db` (SQLite, WAL)
- `~/.local/share/syntara/api-token` (mode 0600)
- `~/.config/syntara/config.toml` (optional; defaults are used if absent)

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
syntara status
syntara doctor
syntara agent list
syntara agent create Researcher --role researcher
syntara provider list
syntara workflow list
syntara memory search invoice
syntara approval list
# config.toml — remote computer
[computer]
remote_host = "example.lan"
remote_user = "alice"
remote_port = 22

# config.toml
[storage]
backup_interval_hours = 24
max_backups = 10

syntara backup
syntara restore /path/to/backup.db --yes
```

Commands use the same HTTP services as the Studio and the local token file.

## Desktop entry

`VEXELYN` appears in the application menu after installation. It launches
`syntara-desktop`, which starts the server if needed and opens Chromium in
`--app` mode with a dedicated profile. If Chromium is absent it falls back to
the default browser. Electron is not used.

## Configuration

Default paths can be overridden:

```bash
export SYNTARA_DATA_DIR="$HOME/.local/share/syntara"
export SYNTARA_PORT=8787
export SYNTARA_BIND=127.0.0.1
export SYNTARA_LOG=info
export SYNTARA_APPROVAL_MODE=balanced   # strict | balanced | autonomous
export SYNTARA_AUTH_TOKEN=...           # optional, >=16 chars
```

`config.toml` structure is documented in
`crates/syntara-domain/src/config.rs` and can be printed with `syntara config`.

## Uninstall

```bash
./scripts/uninstall.sh
```

Binaries and desktop entries are removed. Data under `~/.local/share/syntara`
and `~/.config/syntara` is intentionally preserved. Delete it explicitly to
erase all local data.
