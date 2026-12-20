%global debug_package %{nil}

%global ansibleops_version 1.4.0
%global ansibleops_release 1

Name:           ansibleops
Version:        %{ansibleops_version}
Release:        %{ansibleops_release}%{?dist}
Summary:        AnsibleOps — modern desktop control center for Ansible and Terraform

License:        MIT
URL:            https://github.com/flytimopheev-sketch/ansibleops
Source0:        %{name}-%{ansibleops_version}.tar.gz

BuildArch:      x86_64
BuildRequires:  cargo >= 1.88
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  make
BuildRequires:  pkgconfig
BuildRequires:  libX11-devel
BuildRequires:  libxcb-devel
BuildRequires:  mesa-libGL-devel
BuildRequires:  libxkbcommon-devel
BuildRequires:  findutils

Requires:       libX11
Requires:       libxcb
Requires:       mesa-libGL
Requires:       libxkbcommon
Requires:       fontconfig
Requires:       glibc >= 2.17
Requires:       libgcc

%description
AnsibleOps is a modern desktop control center for Ansible and Terraform.
It provides playbook execution with live logs, cancellation and secret
masking, a visual playbook constructor, YAML editor, task dependency graph,
inventory and ad-hoc management, roles catalog, diff scanning of
--check --diff output, GitOps, compliance checks, scheduling, reports,
a local RPM repository, Vault, Zabbix notifications and a read-only Web API.

Features in 1.4.0:
- 6 themes: Graphite, Violet, Lavender, Sand, Midnight, Tokyo Night
- Modern CLI: --theme, --mock, --config, --inventory, --playbook, --help, --version
- justfile task runner, pre-commit hooks, cargo-deny, cargo-audit in CI
- AppStream metadata and improved desktop entry

%prep
%setup -q -n %{name}-%{ansibleops_version}

%build
export CARGO_TARGET_DIR=%{_builddir}/%{name}-%{ansibleops_version}/target
cargo build --release --locked

%install
rm -rf %{buildroot}
install -D -m 0755 target/release/ansibleops %{buildroot}%{_bindir}/ansibleops

install -D -m 0644 packaging/ansibleops.desktop %{buildroot}%{_datadir}/applications/ansibleops.desktop
install -D -m 0644 packaging/ansibleops.metainfo.xml %{buildroot}%{_datadir}/metainfo/io.github.flytimopheev-sketch.ansibleops.metainfo.xml
install -D -m 0644 logo.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/ansibleops.svg
install -D -m 0644 LICENSE %{buildroot}%{_datadir}/licenses/%{name}/LICENSE
install -D -m 0644 README.md %{buildroot}%{_datadir}/doc/%{name}/README.md
install -D -m 0644 CHANGELOG.md %{buildroot}%{_datadir}/doc/%{name}/CHANGELOG.md
install -d %{buildroot}%{_datadir}/%{name}
cp -a examples %{buildroot}%{_datadir}/%{name}/examples

%check
# %{__ldd} на EL7 падает с "fg: no job control" — вызываем ldd напрямую.
ldd %{buildroot}%{_bindir}/ansibleops
%{buildroot}%{_bindir}/ansibleops --help >/dev/null
%{buildroot}%{_bindir}/ansibleops --version

%files
%license %{_datadir}/licenses/%{name}/LICENSE
%doc %{_datadir}/doc/%{name}/README.md
%doc %{_datadir}/doc/%{name}/CHANGELOG.md
%{_bindir}/ansibleops
%{_datadir}/applications/ansibleops.desktop
%{_datadir}/metainfo/io.github.flytimopheev-sketch.ansibleops.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/ansibleops.svg
%{_datadir}/%{name}/examples

%changelog
* Sat Dec 20 2026 flytimopheev <flytimopheev@gmail.com> - 1.4.0-1
- Modern 1.4.0: 6 themes (Midnight, Tokyo Night), CLI flags, justfile,
  pre-commit, cargo-deny/audit in CI, AppStream metadata, version 1.4.0
* Sun Nov 15 2026 flytimopheev <flytimopheev@gmail.com> - 1.3.0-1
- Modern graphite-first UI, wider labeled sidebar, lighter work area
- Settings window, improved About, new tests and version 1.3.0
* Wed Oct 21 2026 flytimopheev-sketch <flytimopheev-sketch@users.noreply.github.com> - 1.2.0-1
- Initial RPM release of AnsibleOps built for RED OS 7 / EL7.
