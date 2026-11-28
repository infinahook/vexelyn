Name:           vexelyn
Version:        0.41.2
Release:        1%{?dist}
Summary:        Local-first autonomous AI workspace
License:        Apache-2.0
URL:            https://github.com/arbigenix/vexelyn
Requires:       bubblewrap
Recommends:     chromium
Recommends:     python3

%description
VEXELYN is a local-first AI agent workspace: agents, missions, workflows,
scheduler, memory, knowledge, Vault, audit, tools, browser, computer use,
connectors, MCP and plugins.

%install
install -Dm755 %{_repo}/target/release/vexelyn %{buildroot}/usr/bin/vexelyn
install -Dm755 %{_repo}/target/release/vexelyn-server %{buildroot}/usr/bin/vexelyn-server
install -Dm755 %{_repo}/target/release/vexelyn-desktop %{buildroot}/usr/bin/vexelyn-desktop
install -Dm644 %{_repo}/packaging/vexelyn.desktop %{buildroot}/usr/share/applications/vexelyn.desktop
install -Dm644 %{_repo}/web/assets/logo.svg %{buildroot}/usr/share/icons/hicolor/scalable/apps/vexelyn.svg
install -Dm644 %{_repo}/README.md %{buildroot}/usr/share/doc/vexelyn/README.md
install -Dm644 %{_repo}/LICENSE %{buildroot}/usr/share/licenses/vexelyn/LICENSE
install -Dm755 %{_repo}/plugins/hello/server.py %{buildroot}/usr/share/vexelyn/plugins/hello/server.py
install -Dm644 %{_repo}/plugins/hello/plugin.json %{buildroot}/usr/share/vexelyn/plugins/hello/plugin.json

%files
/usr/bin/vexelyn
/usr/bin/vexelyn-server
/usr/bin/vexelyn-desktop
/usr/share/applications/vexelyn.desktop
/usr/share/icons/hicolor/scalable/apps/vexelyn.svg
/usr/share/doc/vexelyn/README.md
/usr/share/licenses/vexelyn/LICENSE
/usr/share/vexelyn/plugins/hello/server.py
/usr/share/vexelyn/plugins/hello/plugin.json

%changelog
* Sat Nov 29 2026 ArbiGenix <arbigenix@users.noreply.github.com> - 0.41.2-1
- VEXELYN 0.41.2 compact sources and dark scrollbars

* Sat Nov 28 2026 ArbiGenix <arbigenix@users.noreply.github.com> - 0.41.1-1
- VEXELYN 0.41.1 CI browser test hardening

* Sat Nov 28 2026 ArbiGenix <arbigenix@users.noreply.github.com> - 0.41.0-1
- VEXELYN 0.41.0 Terminal and live execution console

* Sat Nov 28 2026 ArbiGenix <arbigenix@users.noreply.github.com> - 0.40.3-1
- VEXELYN 0.40.3 Chat tools and witness

* Sat Nov 28 2026 ArbiGenix <arbigenix@users.noreply.github.com> - 0.40.2-1
- VEXELYN 0.40.2 CI browser selection patch

* Sat Nov 28 2026 ArbiGenix <arbigenix@users.noreply.github.com> - 0.40.1-1
- VEXELYN 0.40.1 CI test isolation patch

* Sat Nov 28 2026 ArbiGenix <arbigenix@users.noreply.github.com> - 0.40.0-1
- VEXELYN 0.40.0 autonomous orchestration base
