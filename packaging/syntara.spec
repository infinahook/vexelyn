Name:           syntara
Version:        0.39.10
Release:        1%{?dist}
Summary:        Local-first autonomous AI workspace
License:        Apache-2.0
URL:            https://github.com/arbigenix/syntara
Requires:       bubblewrap
Recommends:     chromium
Recommends:     python3

%description
VEXELYN is a local-first AI agent workspace: agents, missions, workflows,
scheduler, memory, knowledge, Vault, audit, tools, browser, computer use,
connectors, MCP and plugins.

%install
install -Dm755 %{_repo}/target/release/syntara %{buildroot}/usr/bin/syntara
install -Dm755 %{_repo}/target/release/syntara-server %{buildroot}/usr/bin/syntara-server
install -Dm755 %{_repo}/target/release/syntara-desktop %{buildroot}/usr/bin/syntara-desktop
install -Dm644 %{_repo}/packaging/syntara.desktop %{buildroot}/usr/share/applications/syntara.desktop
install -Dm644 %{_repo}/web/assets/logo.svg %{buildroot}/usr/share/icons/hicolor/scalable/apps/syntara.svg
install -Dm644 %{_repo}/README.md %{buildroot}/usr/share/doc/syntara/README.md
install -Dm644 %{_repo}/LICENSE %{buildroot}/usr/share/licenses/syntara/LICENSE
install -Dm755 %{_repo}/plugins/hello/server.py %{buildroot}/usr/share/syntara/plugins/hello/server.py
install -Dm644 %{_repo}/plugins/hello/plugin.json %{buildroot}/usr/share/syntara/plugins/hello/plugin.json

%files
/usr/bin/syntara
/usr/bin/syntara-server
/usr/bin/syntara-desktop
/usr/share/applications/syntara.desktop
/usr/share/icons/hicolor/scalable/apps/syntara.svg
/usr/share/doc/syntara/README.md
/usr/share/licenses/syntara/LICENSE
/usr/share/syntara/plugins/hello/server.py
/usr/share/syntara/plugins/hello/plugin.json

%changelog
* Sat Nov 28 2026 ArbiGenix <arbigenix@users.noreply.github.com> - 0.39.10-1
- VEXELYN 0.39.10
