# Game server security

CtrlPanel runs customers' game servers as Docker containers on the host the panel is installed on. A customer controls what runs inside their container: they upload plugins and mods, edit config files, and type console commands. Treat every container as hostile. This document says how the runtime contains them, why each setting exists, and what you have to do on the host.

The container settings are built in one pure function, `runtime::spec::container`, and `tests/runtime_spec.rs` checks each property below. `tests/docker_integration.rs` creates a real container and inspects it (`cargo test --test docker_integration -- --ignored`).

## Research summary

These sources informed the settings:

- **Pterodactyl Wings** (`environment/docker/container.go`, `environment/settings.go`). Wings runs each server as an unprivileged user with `no-new-privileges`, a read-only root filesystem with a `/tmp` tmpfs, a list of dropped capabilities, `pids_limit`, memory with swap added on top, a CPU quota from the CPU percentage, capped container logs, and only the server's directory bind-mounted. Docker can't enforce disk quotas on bind mounts, so Wings measures disk use and stops servers that go over their limit.
- The **Docker Engine security docs**, the **CIS Docker Benchmark** (section 5, container runtime), and the **OWASP Docker Security Cheat Sheet** say much the same: never run privileged; drop capabilities; set `no-new-privileges`; keep the default seccomp and AppArmor profiles; limit memory, CPU, and PIDs; use a read-only root filesystem; never mount the Docker socket or sensitive host paths; publish ports only on the addresses you mean to; turn off inter-container communication; use user namespaces or rootless Docker.
- **The game images' own docs**. Each image's needs decide how far its template may relax these settings (see [Templates](#what-each-game-image-needs)).

## Container settings

| Setting | Value | Why |
| --- | --- | --- |
| Privileged | `false`, always | A privileged container is root on the host. |
| Capabilities | `cap_drop: ALL`, then only the template's `capabilities`. The `Capability` enum allows `CHOWN`, `DAC_OVERRIDE`, `FOWNER`, `FSETID`, `KILL`, `SETGID`, `SETUID`, `NET_BIND_SERVICE`, and `SYS_NICE` | Docker's default set includes `NET_RAW`, `MKNOD`, `SETFCAP`, and more. Game servers need none of them. Capabilities that reach outside the container (`SYS_ADMIN`, `NET_ADMIN`, `SYS_PTRACE`, `SYS_MODULE`, ...) can't be expressed, even by an admin. |
| `no-new-privileges` | on | setuid binaries in an image or in uploaded files can't gain privileges. |
| seccomp / AppArmor | Docker's defaults, never `unconfined` | The default profiles block about 44 syscalls, including `mount`, `kexec`, `bpf`, and keyring calls, that are used to escape containers. |
| User | `runtime_uid:runtime_gid` (default `1000:1000`), or `0:0` only when the template sets `run_as_root` | A root process inside a container is root on the host if it ever escapes, unless you use user namespaces. The itzg images skip their own user switching when started with `--user`. |
| Root filesystem | read-only when the template allows it, plus `/tmp` as a `rw,exec,nosuid,nodev` tmpfs of `tmpfs_mb` (256 MB) | Tampering with the image can't persist. All state lives in the data directory, where backups and the disk limit cover it. `/tmp` allows `exec` because JVM and Forge installers unpack native libraries there. |
| Mounts | exactly one bind mount: the server's own data directory (`<data_path>/<uuid>`) at the template's data path, `rprivate`, non-recursive. No `binds`, `volumes_from`, or devices | The container sees nothing else on the host. In particular the Docker socket is never mounted: having it is root on the host. |
| Memory | `memory = memory_reservation =` the plan's memory, `memory_swap = memory + swap_mb`, OOM killer on | Caps RAM, so one server can't starve the host, and swap is only what the plan includes. A server that runs out of memory is killed, and the console shows "ran out of memory". |
| CPU | `cpu_period = 100000`, `cpu_quota = cpu_percent × 1000` | `cpu_percent` 100 is one core, as in Wings. When no limit is set the fields are left out, because a quota confuses Java's processor detection. |
| PIDs | `pids_limit = 512` | Stops fork bombs. |
| Open files | `nofile` soft and hard limit of 32,768 | Enough for large modded servers, but bounded. |
| Logs | `json-file`, `max-size` 10 MB, `max-file` 2 | A chatty or malicious server can't fill the host disk with logs. |
| Network | the `ctrlpanel` bridge with `enable_icc=false` | Containers reach the internet to download game files and mods, but never each other. A customer can't attack a neighbour's RCON or query port across the bridge. |
| Ports | only the server's allocations, each bound to its allocation's IP. `publish_all_ports: false` | Nothing else is reachable from outside, even if the image `EXPOSE`s more (Palworld's REST API, RCON). |
| IPC, cgroup namespace | `private` | Doesn't share memory segments or cgroup views with the host or other containers. |
| Restart policy | `no` | The panel decides when a server runs. A suspended server is never brought back by Docker. |
| Name and labels | `ctrlpanel-<uuid>`, labelled `gg.ctrlpanel.managed`, `gg.ctrlpanel.server`, `gg.ctrlpanel.owner` | The name is deterministic, so a lost container ID can't orphan a container. The labels identify panel-managed containers for audits and cleanup. |

### Images, environment, and commands

- **Image allowlist.** A server runs its template's image or one of the template's alternative images. `spec::container` rejects anything else, so customers can never choose an image. Admins edit templates, and image references are validated on save.
- **Environment.** Only variables the template declares (plus its port variable) reach the container. A customer changes variables through `environment::validate_changes`, which allows only variables marked `user_editable` and checks them against the variable's rules (`required|in:...|max:...|regex:...`). No value may contain a control character. Many images write variables into config files such as `server.properties`, so a value like `"hi\nenable-rcon=true"` would otherwise inject settings.
- **No shell.** A template's startup command is split into exec arguments, and `{{KEY}}` placeholders are filled in each argument separately. A value can't add arguments or reach a shell. `$(...)`, backticks, and `;` are passed literally. Console commands go to the container's stdin, or as the single argument of the template's `console_exec` program (`docker exec`, never a shell). Line breaks are refused so one command can't smuggle in a second.

### Disk limits

Docker doesn't enforce quotas on bind mounts. So, like Wings, the panel measures each server's data directory without following symlinks:

- Starts are refused while a server is over its limit (`RuntimeError::OverDiskLimit`).
- Every five minutes the scheduler runs `disk::enforce_limits`, which stops any running server that is over its limit.
- File writes, uploads, archive extraction, and compression stop at the space left.

A game can still write past its limit between checks. On production hosts, put the data directory on **XFS with project quotas** (`mount -o prjquota`), and give each `storage/app/servers/<uuid>` its own project with a hard block limit (`xfs_quota -x -c 'project -s -p <dir> <id>'` and `limit -p bhard=<size> <id>`). The kernel then enforces the limit, and the panel's checks remain as the friendly error. The container's writable layer (for images that download into it, like Valheim's `/opt/valheim`) is outside the data directory. On overlay2 over XFS with `pquota`, set `storage-opt size` in the daemon config to cap it.

### File manager and backups

Every file operation opens the server's data directory as a `cap_std::fs::Dir` and resolves paths relative to it. `..` and absolute paths can't leave it, and neither can symlinks, including ones the game creates while running. This uses `openat2(RESOLVE_BENEATH)` where the kernel supports it. Deleting a symlink removes the link, never its target. Archive extraction rejects entries with `..` or absolute paths (zip-slip), skips links and device files, doesn't restore file modes (so no setuid files), and stops at the byte and entry budget (zip bombs). Backups are written outside the data directory. Each has a SHA-256 checksum that is checked before it is restored. `tests/runtime_files.rs` and `tests/runtime_backups.rs` cover traversal, symlink escape, zip-slip, and limits. The Files and Backups tabs (`/servers/{uuid}/files…` and `/servers/{uuid}/backups…`) pass every path to `runtime::files` unchanged and authorize each request with `ServerPolicy`, so anyone but the owner or an admin gets a `404`, and a backup is only found under its own server. Uploads stream to disk and stop at 512 MB per file or the space left; editor saves are capped at 4 MB. While a backup is restored, `runtime::backups::guard_restoring` refuses power actions, reinstalls, file changes, and other backups and restores for that server, so nothing writes into the data directory while it's replaced. `tests/server_files.rs` and `tests/server_backups.rs` repeat the traversal, symlink, and limit checks over HTTP.

### Console

The server page's live connection is a WebSocket the app itself serves at `GET /servers/{uuid}/live`, authenticated by the session cookie like any page. Browsers send cookies with cross-site WebSocket handshakes, so the handshake is refused (`403`) unless its `Origin` matches the `Host`; messages are capped at 16 KB. Commands and power actions go over that socket, or to `POST /servers/{uuid}/commands` and `POST /servers/{uuid}/power`. `ServerPolicy` authorizes the handshake and every command and power action: only the owner and admins get through, and anyone else gets a `404`. Suspended servers refuse commands and starts. Commands are limited to 30 a minute and power actions to 10 a minute. The browser renders console output as text spans: ANSI colors become theme classes and every other escape sequence is dropped. Output is never inserted as HTML.

## What each game image needs

| Template | User | Read-only root | Added capabilities | Why |
| --- | --- | --- | --- | --- |
| Minecraft: Java (`itzg/minecraft-server`) | runtime user | yes | none | Supports `--user` and keeps all state in `/data`. |
| Minecraft: Bedrock (`itzg/minecraft-bedrock-server`) | runtime user | no | none | Takes its user from `/data`'s owner. A read-only root hasn't been verified for it yet. |
| Valheim (`lloesche/valheim-server`) | root | no | `CHOWN`, `DAC_OVERRIDE`, `FOWNER`, `SETGID`, `SETUID`, `KILL` | Starts supervisord as root and drops to `PUID`/`PGID` (set to 1000). It downloads the server into `/opt/valheim` in the container layer. |
| Terraria (`jacobsmile/tmodloader1.4`) | root | no | `CHOWN`, `DAC_OVERRIDE`, `FOWNER` | Writes its config under `/terraria-server` as root, and runs the game inside tmux, so console commands use the image's `inject` program. |
| Palworld (`thijsvanloef/palworld-server-docker`) | runtime user | no | none | Supports `--user` (it ignores `PUID`/`PGID` then), but it rewrites `/home/steam` on start. |

Containers that start as root still run with every other capability dropped, `no-new-privileges`, and the default seccomp profile. User namespaces on the host (below) make root in those containers an unprivileged user on the host.

## The host

The panel's Docker access is the weakest point: **anything that can talk to the Docker socket is root on the host.** The panel process and its queue worker hold that access. A remote-code-execution bug in the panel is therefore a host compromise, which is why game servers will move to a separate node daemon (like Wings) that runs on game hosts with a narrow, authenticated API, so the web panel never holds the socket. Until then:

- **Run Docker rootless, or with `userns-remap`.** In `/etc/docker/daemon.json`, `"userns-remap": "default"` maps container root (UID 0) to an unprivileged range on the host. The runtime leaves `userns_mode` alone so the daemon's setting applies. Rootless Docker goes further: the daemon itself isn't root. Both take this from "container escape means root" to "container escape means an unprivileged user".
- **Run the panel as a dedicated user** (for example `ctrlpanel`), not root. Give that user the Docker socket (the `docker` group, or the rootless daemon's socket) and nothing else. Set the Docker settings' `runtime_uid`/`runtime_gid` to that user's IDs, so the panel owns server files without needing root to `chown` them.
- **Firewall.** Docker publishes ports with its own iptables rules, which bypass `ufw` and similar tools. Allow only the panel's HTTP(S) port and the allocation port range in the `DOCKER-USER` chain, and set the allocations' bind IP to the public address (not `0.0.0.0`) when the host has private interfaces. Never expose the Docker API over TCP.
- **Keep the default seccomp and AppArmor or SELinux** profiles active in the daemon, and don't set `--icc=true` or `--iptables=false` globally.
- **Storage.** Put the data and backup directories on their own filesystem (XFS with project quotas, see above), so a full disk can't take down the panel's database.
- Keep Docker, the kernel, and the game images updated. Pin image tags or digests in templates when you need reproducible installs.
