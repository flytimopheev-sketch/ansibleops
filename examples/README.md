# Примеры AnsibleOps

Готовые файлы для первого запуска. При первом старте AnsibleOps
автоматически подхватывает `inventory.ini` и `site.yml` из этой папки.

## Файлы

| Файл | Назначение |
|------|------------|
| `inventory.ini` | Пример инвентаря: webservers, databases, monitoring |
| `site.yml` | Минимальный playbook: ping + nginx |
| `playbooks/01-server-setup.yml` | Базовая настройка серверов, SSH-hardening, NTP |
| `playbooks/02-monitoring.yml` | Мониторинг: node_exporter, алерты |
| `playbooks/03-webserver.yml` | Веб-сервер: nginx, TLS, reverse-proxy |
| `playbooks/08-docker-install.yml` | Установка Docker (современный вариант) |
| `playbooks/docker-ce-install.yml` | Установка Docker CE (legacy) |
| `playbooks/09-k8s-baseline.yml` | K8s baseline: kubelet, containerd, sysctl |

Для Kubernetes-примера нужна отдельная группа `k8s_workers` с выделенными
RPM-совместимыми узлами, настроенные репозитории пакетов и коллекция
`ansible.posix`. Этот playbook отключает swap и меняет параметры ядра;
не запускайте его на обычных серверах. Он не присоединяет узлы к кластеру.

## Быстрый старт

```bash
# Из корня репозитория
ansible-playbook -i examples/inventory.ini examples/site.yml --check

# Или через AnsibleOps GUI: вкладка «Запуск» → укажите пути
#   Inventory: examples/inventory.ini
#   Playbook:  examples/site.yml
#   F5 — запустить, Esc — остановить

# CLI AnsibleOps с этими примерами:
ansibleops --inventory examples/inventory.ini --playbook examples/site.yml
```

## Демо-режим без Ansible

Если `ansible-playbook` не установлен, запустите AnsibleOps в демо-режиме:

```bash
ansibleops --mock
# или
ANSIBLEOPS_MOCK=1 ansibleops
```

GUI покажет фиктивный вывод и позволит ознакомиться с интерфейсом.

## Свои файлы

Замените `inventory.ini` / `site.yml` своими — укажите пути на вкладке
**Запуск** или через `--inventory` / `--playbook`. Импорт хостов также
поддерживает YAML/JSON, CSV/TSV, SSH config и Remmina (см. вкладку Запуск).
