# BSD — Sidekick

- Pemilik: pemilik proyek · Penyusun: maintainer · Versi 1.3 · 2026-12-01 · Status: draft 1.3; bagian v1.3 (§9): tujuh butir dijawab pemilik 01-12 (PRD K20, K21), rincian `claim` dan batasan job CI disetujui (K22), sembilan butir lagi lewat K23, U62, U64, U75, dan U76 lewat K24 (02-12), U77 lewat K25 (02-12), PRD Q45 lewat K26 (02-12), bawaan `worker.disableSleep` mati lewat K27 (03-12); selisih dengan build v1.3 dicatat di butirnya (§9); kontrak yang berubah di 1.3.1 dan 1.3.2 serta rancangan v1.3.3 (PRD K28; Q46–Q55 dijawab lewat PRD K29; dibangun di 1.3.3) di §10; warna kuota (PRD K30) tidak mengubah kontrak (§10.7); kontrak 1.3.4 dan rancangan v1.3.5 (PRD K31; Q58–Q65 dijawab lewat PRD K32, 05-12; belum ada kode) di §11; v1.3.6 (PRD K33, 05-12; diperluas lewat PRD K34, 05-12) tidak mengubah kontrak, catatannya di §9.8, §11.3, dan §11.6; rancangan kontrak v1.4 (PRD K35, 07-12: lingkup disetujui pemilik; PRD K36, 07-12 ±18:3x WITA: Q68–Q73 dijawab pemilik; rincian teknis tetap usul penyusun sampai ringkasan disetujui; nama kunci, field, berkas, dan perintah usul penyusun, belum ditinjau, belum ada kode) di §12; usulan yang tidak ditanyakan belum ditinjau pemilik
- Disusun bersama agen LLM (Claude Fable 5.2).

## 0. Tanpa backend
Sidekick tidak punya server, database, atau akun. Semua data lokal di Mac pengguna, berupa berkas teks. Kontrak
"backend" = antarmuka CLI `sidekick` dan tiga berkas di bawah.

Lokasi: `~/Library/Application Support/Sidekick/` (bisa diganti env `SIDEKICK_HOME`).

## 1. `config.json` (ditulis app S6/S7, dibaca CLI)
| Field | Tipe | Wajib | Contoh | Catatan |
|---|---|---|---|---|
| `version` | int | ya | 1 | skema |
| `role` | `"host"`\|`"worker"` | ya | `"host"` | |
| `workers[]` | array | ya (host) | | satu objek per worker; urutan = prioritas saat beban sama |
| `workers[].name` | string `[a-z0-9-]` | ya | `"macbook"` | unik; dipakai `--on` |
| `workers[].kind` | string | tidak | `"MacBook Pro"` | ikon & diagram |
| `workers[].tags` | string[] | tidak | `["render"]` | R18 |
| `workers[].cable` / `.lan` / `.vpn` | string | `.lan` ya | `"macbook-lan"` | alias `~/.ssh/config` |
| `workers[].cableHostOverride` | string\|null | tidak | `"<cable-ip>"` | hasil R14 |
| `dataRoot` | path | ya | `"/Volumes/Work"` | R12 |
| `share.url` | string | tidak | `"smb://host.local/Work"` | mount worker |
| `forwardPorts` | int[] | tidak | `[20128]` | R4 |
| `pollSeconds` | int 10–300 | ya | 30 | |
| `tools.exclude` | string[] | tidak | `["docker","nginx"]` | R10 |
| `notify.longJobSeconds` | int | ya | 60 | R9 |
Validasi: CLI menolak config host tanpa minimal satu worker ber-`lan`, nama worker ganda, atau tanpa `dataRoot`; path dinormalisasi `realpath`.
Tidak ada rahasia di berkas ini (TRD §4).

## 2. `state/switch` dan keluaran `sidekick status --json`
- `state/switch/<nama>`: per worker, satu baris `on`|`off`, + baris kedua alasan (`manual`|`unreachable <iso8601>`).
- `status --json`:
```json
{"ts":"2026-11-27T13:45:00+08:00",
 "workers":[{"name":"macbook","kind":"MacBook Pro","switch":"on","reason":null,"path":"cable",
   "ssd":true,"ports":{"20128":200},"load":2.09,"memFreePct":72,"diskFree":"54Gi","busy":true}],
 "jobs":[{"id":"…","cmd":"npx hyperframes render .","dir":"…","startedAt":"…","machine":"macbook"}]}
```

## 3. `state/jobs.jsonl` (riwayat, R8)
Satu objek per baris; dua baris per job (mulai, selesai) dengan `id` sama — app menggabungkan.
| Field | Tipe | Catatan |
|---|---|---|
| `id` | string (uuid v4) | |
| `event` | `"start"`\|`"end"` | |
| `ts` | ISO 8601 dengan zona | |
| `cmd` | string | apa adanya; README memperingatkan rahasia di argumen |
| `dir` | path | folder sumber |
| `machine` | nama worker \| `"host"` | tempat jalan |
| `pick` | string | alasan pilihan: `on`, `tag:<t>`, `idle-load`, `all-busy`, `all-off` (daftar ini tidak lengkap: nilai yang juga ditulis kode, dan `vpn-large` untuk v1.3.5, ada di §11.1 dan §11.4; sejak K32 juga `vpn-slow`, §11.4) |
| `fallback` | bool | `true` bila seharusnya worker tapi jalan di host |
| `exit` | int\|null | hanya di `end` |
| `durationMs` | int\|null | hanya di `end` |
| `status` | `"ok"`\|`"failed"`\|`"interrupted"`\|`"pull-failed"` | hanya di `end` |
Retensi: CLI memangkas ke 1000 job terakhir saat berkas > 1 MB. Ditulis dengan `>>` satu baris (atomik untuk baris
< PIPE_BUF).

## 4. Kontrak CLI
| Perintah | Keluaran | Kode keluar |
|---|---|---|
| `sidekick run [--on <nama>] [--tag <t>] <cmd…>` | stdout/stderr perintah | kode perintah; 3 = di luar `dataRoot`; 2 = salah pakai. Lewat jalur `vpn` sejak v1.3.5: §11.4 |
| `sidekick switch <nama> on\|off` | `macbook: on` | 0; 2 nama tak dikenal |
| `sidekick check [<nama>]` | satu baris per worker, mis. `macbook on cable` | 0 bila ≥1 on, 1 semua off |
| `sidekick status --json` | §2 | 0 |
| `sidekick tools [sync] [--json] [<nama>]` | selisih per worker per kategori; `--json` = `{"workers":[{"name","state","missing":{brew,cask,npm,uv}\|null}]}` (null = off/tak terjangkau) | 0 |
| `sidekick config set < baru.json` | `saved <path>` | 0; 2 config tidak sah (berkas lama tidak disentuh). Tulis `config.json.baru`, validasi = aturan §1, salin lama ke `config.json.bak`, `mv` atomik. Satu-satunya jalan app menulis config (S6/S7) |
| `sidekick ssh-test <alias>` | `{"alias","ok","error","fix"}`, ssh BatchMode, tanpa config | 0 tersambung, 1 gagal (fix `(user) …` dari pesan ssh; untuk nama yang tidak ter-resolve `fix`-nya diubah di v1.3.5, §11.6) |
| `SIDEKICK_CONFIG=<berkas> sidekick doctor --json` | doctor membaca draf, bukan config tersimpan (S7 sebelum simpan) | 0/1 |
| `sidekick find-cable <nama>` | HostName baru | 0 ketemu, 1 tidak |
| `sidekick find-vpn <nama>` | alias VPN; baca IP Tailscale worker lewat jalur hidup, pakai Host yang HostName-nya sama atau tambah `<nama>-vpn` (backup `~/.ssh/config.bak-sidekick`), isi `workers[].vpn` lewat `config set` | 0 tersimpan, 1 tidak terjangkau/tanpa Tailscale. `doctor` memberi baris `warn` (lulus, `"warn":true` + fix) bila worker tanpa jalur VPN. Baris ini ditulis saat rilis 1.3.4 dan tidak memuat argumen kedua serta kode keluar 2; lengkapnya §11.1 |

## 5. Migrasi
- Dari skrip lama pemilik (kirim job, saklar, samakan alat): pembungkus tipis memanggil `sidekick` dengan argumen
  sama; berkas status saklar lama dibaca sekali sebagai nilai awal `state/switch/<nama>`.
- Skema naik versi → CLI menulis `config.json.bak-v<n>` sebelum mengubah.

## 6. Perubahan v1.0
### 6.1 `jobs.jsonl`, baris mulai
Empat field opsional baru: `label` (string atau null), `kind` (`"run"` atau `"external"`), `quiet` (bool), `path`
(`cable`/`lan`/`vpn`, null di host; isi baris "Mesin" di pesan Telegram). Baris lama
tanpa ketiganya tetap sah. `status --json` → `jobs[]` ikut membawa `label` dan `kind`.

### 6.2 `state/running.json` (di worker, ditulis host)
```json
{"ts":"2026-11-29T13:00:00+08:00","jobs":[{"id":"…","label":"bruno: render","cmd":"npx hyperframes render .","since":"…"}]}
```
Ditulis utuh dan atomik setiap job mulai atau selesai. App mode worker membacanya; berkas tidak ada = tidak ada job.
Sejak K31 (v1.3.5) juga ditulis ulang tiap siklus status, dan `sidekick awake` di worker menghitung isinya (§11.3).

### 6.3 `config.json`, kunci baru (semua opsional, `version` tetap 1)
| Kunci | Tipe | Bawaan | Kebutuhan |
|---|---|---|---|
| `telegram.chatId` | string | tidak ada | R25 |
| `telegram.summaryTime` | `"HH:MM"` | `"21:00"` | R26 |
| `telegram.lang` | `"en"` atau `"id"` | `"en"` | U12 |
| `tools.versions[]` | `{check, fix?}` | kosong | R29 |
| `files[]` | `{path, from?}` | kosong | R30 |
| `parity.auto` | bool | `false` | R31 |
| `board.exclude[]` | string | kosong | U15 |
| `web.port` | int 1024–65535 | tidak ada | R37 |

### 6.4 `state/board.json`
```json
{"ts":"…","host":{"title":"Mac mini","kind":"mini"},
 "sources":[{"name":"hermes-kanban","ok":true,"error":null,"cards":14,"since":null}],
 "cards":[{"id":"hermes-kanban:t_1a2b","source":"hermes-kanban","harness":"Hermes","agent":"design",
   "machine":"host","title":"…","state":"decide","since":"…","reason":"needs_input","exit":null,"open":["hermes","kanban","show","t_1a2b"]}],
 "workers":[{"name":"macbook","title":"MacBook Pro","kind":"laptop","switch":"on","path":"cable","busy":true,"up":"up"}],
 "usage":null}
```
`state` salah satu `decide`, `working`, `done`, `stuck`. `since` = awal keadaan itu; untuk `done` = jam selesai.
`reason` kode tetap (teks dirakit UI, dua bahasa): `needs_input` (decide), `blocked`, `silent` (tanpa kabar:
transkrip 2 jam, heartbeat Kanban 10 menit; `since` = catatan terakhir), `failed` (job Sidekick), atau null. `exit`
= kode keluar job gagal (angka, null kalau tidak tercatat), selain itu null. `host`/`workers[]`: `title` = nama model
(`workers[].kind` di config, host dari system_profiler), `kind` = gambar `mini`|`laptop`|`studio` (ditebak dari
title), `up` = `up` (terjangkau), `off` (dimatikan manual), `down` (tak terjangkau). `sources[].since` = jam pertama
gagal baca (dibawa dari `board.json` sebelumnya selama masih gagal), null kalau `ok`. `source` salah satu
`sidekick`, `hermes-kanban`, `orca`, `hermes-chat`, `claude-code`, `omp`, `codex`, `opencode`, `antigravity`; sumber
yang tidak ada di mesin tidak muncul di `sources[]`. `open` larik argv atau null. `usage` berisi
`{"since","rows":[{provider,model,requests,input,cached,output}]}` kalau 9router ada. `input` = token prompt dikurangi
`cached` (dari `tokens.cached_tokens`), jadi `input + cached` = `promptTokens`. Kolom `cost` tidak dibawa. Kalau
berkas ada tetapi gagal dibaca (mis. kolom berganti nama), `usage` = `{"since":null,"rows":null,"error":"…"}`:
panel menampilkan "tidak tersedia", papan tetap jalan.

### 6.5 `config.json` tambahan yang sudah dipakai kode
`syncExclude[]` (daftar kecuali sinkron job, bawaan `node_modules` dan `.DS_Store`) sudah dibaca CLI tetapi belum
tercatat di §1; dicatat di sini supaya dokumen sama dengan kode.

### 6.6 Kontrak CLI tambahan
| Perintah | Keluaran | Kode keluar |
|---|---|---|
| `sidekick claim <worker\|host> --label <t> [--cmd <t>] [--quiet] [--pid <n>]` | id job | 0; 1 worker terkunci atau off; 2 salah pakai |
| `sidekick release <id> [--exit <n>]` | (kosong) | 0; 2 id tak dikenal |
| `sidekick watch [install\|uninstall\|--once]` | log ke `~/Library/Logs/Sidekick/watch.log` | 0; 1 sudah ada `watch` lain |
| `sidekick telegram set` | token dibaca dari stdin, tanpa gema | 0; 2 token ditolak |
| `sidekick telegram link` | chat id dari pesan pribadi pertama | 0; 1 belum ada pesan |
| `sidekick telegram test` | (kosong) | 0; 1 gagal |
| `sidekick tools [sync] [--json] [<nama>]` | `missing` (bentuk v0.1: `{brew,cask,npm,uv: [nama]}`) + `older`/`newer` (`[{kind,name,host,worker}]`, `kind` termasuk `agent`) | 0; `sync` 1 bila sesudah sync masih ada selisih selain brew/cask yang lebih baru (dicetak ke stderr) |
| `sidekick files [sync] [--json] [<nama>]` | `{workers:[{name,state,files:[{path,state}]}]}`; `state`: `same`, `differs`, `synced`, `missing`, `no-source` (tidak ada di host) | 0; 2 path tidak sah |
| `sidekick board --json` | §6.4 tanpa `usage` | 0 |
| `sidekick usage --json` | isi `usage` §6.4 | 0; 1 sumber tidak ada |

### 6.7 Status mode worker (melengkapi §2)
`status --json` di mode worker sekarang: `{ts, role, cpuPct, load, memFreeBytes, memFreePct, diskFree, diskFreeBytes,
iface, ssd, ports, jobs[]}`, dengan `jobs[]` = `{cmd, elapsed}`. v1.0 menambah `label` dan `id` di tiap job, sumbernya
`state/running.json` (§6.2). Butir ini juga menutup dua celah dokumen: status `rejected` pada `end` (sudah ditulis
kode untuk folder di luar `dataRoot`) dan status `pull-failed`.

### 6.8 Sumber luar (baca-saja, bukan milik Sidekick)
| Sumber | Lokasi bawaan | Cara buka |
|---|---|---|
| Kanban Hermes | `~/.hermes/kanban.db` | sqlite `mode=ro`, cadangan `immutable=1` |
| Chat Hermes | `~/.hermes/profiles/<nama>/state.db` | sama |
| Claude Code | `~/.claude/projects/**/*.jsonl` | baca 200 baris terakhir |
| omp | `~/.omp/agent/sessions/**/*.jsonl` | sama |
| Codex | `~/.codex/sessions/**/rollout-*.jsonl` | sama |
| OpenCode | `~/.local/share/opencode/opencode.db` | sqlite `mode=ro` |
| Antigravity | `~/.gemini/antigravity-cli/conversations/*.db` | sqlite `immutable=1` (mode `ro` gagal saat `-wal` kosong) |
| 9router | `~/.9router/db/data.sqlite`, tabel `usageHistory` | sqlite `mode=ro` |

Sidekick tidak pernah menulis ke sumber ini. Lokasi bisa diganti di config; adaptor mati sendiri kalau berkasnya tidak ada.

### 6.10 `state/watch/` (milik `watch`, T13)
| Berkas | Isi |
|---|---|
| `pid` | symlink ke pid `watch` yang jalan (satu instans; pid mati = boleh diambil alih) |
| `seen` | satu baris `<id> s` atau `<id> e` per kejadian job yang sudah diproses; berkas tidak ada = jalan pertama, semua job lama dianggap terkirim |
| `outbox/<epoch>-<pid>-<n>.info\|fail` | satu pesan per berkas, dihapus setelah Telegram menjawab `ok`; `.info` dibuang setelah 1 jam, `.fail` setelah 24 jam |
| `problems` | kunci masalah yang sedang terjadi (`<worker>:off`, `:ssd`, `:port<n>`); pesan hanya untuk kunci baru |
| `parity`, `parity-at` | `<worker> <jumlah selisih\|off>` dari cek per jam, dan waktu cek terakhir (epoch) |
| `summary-day` | tanggal ringkasan harian terakhir yang diantre |
`watch install` menulis `~/Library/LaunchAgents/io.github.sidekick.watch.plist` (KeepAlive, log ke
`~/Library/Logs/Sidekick/watch.log`); `watch --once` = satu siklus lalu keluar (tes dan diagnosa). App menyimpan config
dengan mempertahankan kunci yang tidak ia sunting (`telegram`, `files`, `parity`, `tools.versions`, `board`, `web`).

### 6.9 Keychain
Layanan `io.github.sidekick`, akun `telegram-bot-token`. Satu-satunya rahasia yang disimpan Sidekick; tidak pernah
masuk `config.json`, `jobs.jsonl`, atau log.

## 7. Perubahan v1.1 (`clean`)
Semua butir di bagian ini rancangan; belum ada di kode (baseline `cd0f309`). Tanda: PRD §16.

### 7.1 `config.json`, kunci baru (semua opsional, `version` tetap 1)
| Kunci | Tipe | Bawaan | Kebutuhan | Status |
|---|---|---|---|---|
| `clean.auto` | bool | `false` | R42 | `[USUL]` U28: mati untuk pemasangan baru, dinyalakan di mesin pemilik saat integrasi (pola `parity.auto`) |
| `clean.thresholdGB` | angka > 0 | 20 | R42 | TERBUKA PRD Q8; angka dari teks K12 |
| `clean.minHours` | int 1–168 | 6 | R42 | `[USUL]` U20 |
| `clean.notifyGB` | angka ≥ 0 | 1 | R43 | `[USUL]` U20 |
| `clean.whitelist[]` | path mutlak atau `~/…` | kosong | R41 | tambahan pengguna atas isi tetap blok (§7.4) |
| `clean.purge` | bool | `false` | R40 | `[USUL]` U24; tidak dibaca sampai T-12 lulus |
Validasi di `load_conf` seperti `web.port` dan `telegram.*` (`cli/sidekick:81`–`86`): nilai di luar tipe atau rentang
→ `config set` exit 2, berkas lama tidak disentuh. Ambang berlaku untuk disk sistem tiap mesin (PRD Q13 untuk
`dataRoot`). App mempertahankan kunci yang tidak ia sunting (`app/Sources/Model.swift:328`), jadi app v1.0 tidak
menghapus `clean`.

### 7.2 Keluaran `sidekick clean check --json` dan `state/clean/<mesin>.json`
```json
{"ts":"2026-11-30T16:00:00+08:00","thresholdGB":20,
 "machines":[{"name":"host","state":"ok","mole":"1.75.0","diskFreeBytes":49300000000,"below":false,
   "checkedAt":"2026-11-30T16:00:00+08:00","partial":false,
   "auto":{"bytes":1200000000,"items":140},
   "report":{"bytes":3400000000,"items":9,"groups":[{"kind":"deps","bytes":3100000000,"items":6},
     {"kind":"not-ignored","bytes":300000000,"items":3}]},
   "last":{"ts":"2026-11-30T09:10:00+08:00","trigger":"auto","freedBytes":900000000,"exit":0}}]}
```
Angka `auto`, `report`, dan `last` di atas contoh bentuk, bukan hasil ukur.
- `name`: `host` atau nama worker. `state`: `ok`; `busy` (mesin sibuk, isi = pemeriksaan terakhir); `off` (worker
  dimatikan atau tak terjangkau, semua isian lain null); `no-mole`; `failed` (dry-run gagal atau kena batas waktu).
- `mole`: versi dari `mo --version`, null kalau tidak ada. `below`: `diskFreeBytes` < ambang.
- `partial`: true kalau dry-run keluar bukan 0 tetapi daftar tetap terbaca (pindai tidak tuntas, TRD §13.2 butir 9).
- `auto`: yang akan dihapus `clean run`. `report`: yang ditahan daftar lindung; `kind` salah satu `deps`
  (`node_modules`, venv, vendor, dan pola golongan lapor lain), `not-ignored` (di bawah akar `purge_paths` tetapi tidak
  di-ignore git atau bukan di dalam repo), `large` (baris Large files Mole). `deps` dan `large` berasal dari
  keluaran layar `mo purge --dry-run` dan `mo clean --dry-run`, bukan dari berkas berformat tetap: keduanya tidak
  muncul di `groups` sampai TRD T-12 lulus (IPD T29).
- `last`: pembersihan terakhir di mesin itu, null kalau belum pernah. `trigger`: `auto` atau `manual`. `freedBytes` =
  selisih `diskFreeBytes` sesudah dan sebelum, minimal 0. Sejak 28-12 (U146, U147): `error` (teks, hanya kalau `exit`
  bukan 0); `autoFailed` (hanya `true`, selain itu tidak ada): ada pembersihan otomatis yang gagal dan sejak itu belum
  ada yang berhasil; dan, di worker, `work` = `{"removed","bytes","kept"}`: folder kerja yang dibuang, ukurannya, dan
  yang tinggal (tidak ada kalau pemeriksaannya putus; daftar berkas terbuka tidak terbaca = semua folder di `kept`).
- `state/clean/<mesin>.json` = satu objek `machines[]`, ditulis utuh lalu `mv`. App membaca berkas ini.
Sumber angka (temuan penyusun): `mo clean --dry-run` menulis `~/.config/mole/clean-list.txt`, satu path per baris
dengan ukuran sesudah `#` dan baris penutup `# Items: N` (`mole:bin/clean.sh:49`); pada dry-run 15:39 jumlah baris
path tanpa yang bertanda `counted under` = 217 = `Items`. `[USUL]` U29: `run` menolak jalan (exit 1) kalau kedua
angka itu tidak sama.

### 7.3 `state/clean/` lainnya
| Berkas | Isi |
|---|---|
| `lock` | symlink ke pid pembersihan yang jalan, pola `state/watch/pid` (`cli/sidekick:1092`); satu pembersihan pada satu waktu |
| `at-<mesin>` | epoch percobaan otomatis terakhir, pola `parity-at` (`cli/sidekick:974`) |
| `request-<mesin>` | permintaan dari app (TRD §13.3 U27), isi `check` atau `run`; dihapus `watch` saat dikerjakan |

### 7.4 Berkas Mole yang disentuh
| Berkas (di mesin yang dibersihkan) | Akses | Catatan |
|---|---|---|
| `~/.config/mole/whitelist` | tulis, hanya blok bertanda | baris `# >>> sidekick` sampai `# <<< sidekick`; Mole melewati baris berawalan `#` (`mole:lib/core/base.sh:495`). Salinan `whitelist.sidekick-bak` dibuat sekali sebelum tulisan pertama |
| `~/.config/mole/clean-list.txt` | baca | ditulis Mole tiap dry-run |
| `~/.config/mole/purge_paths` | baca | akar pindai milik pengguna; Sidekick tidak menulisnya |
| `~/Library/Logs/mole/operations.log` | baca (uji dan diagnosa) | catatan REMOVED dan SKIPPED Mole |

### 7.5 `jobs.jsonl`
Tidak ada field baru. Tiap `clean run` dicatat lewat `claim`/`release` yang ada (§6.6): baris mulai dengan
`label` `sidekick: clean`, `kind` `external`, `quiet` `true`, `machine` nama worker atau `host`, `cmd` `mo clean`
(ditambah `mo purge` kalau tahap itu jalan); baris selesai dengan `exit`, `durationMs`, `status`. Karena `quiet`,
aturan yang ada memberi tahu hanya saat gagal: Telegram di `watch_jobs` (`cli/sidekick:924`), notifikasi macOS di app
(`app/Sources/Model.swift:173`). Pesan untuk ≥ `notifyGB` dan AFD A12 diantre `watch_clean` lewat `queue` (`cli/sidekick:903`).
Ukuran yang dibebaskan disimpan di `last.freedBytes` (§7.2), bukan di `jobs.jsonl`.

### 7.6 Kontrak CLI tambahan
| Perintah | Keluaran | Kode keluar |
|---|---|---|
| `sidekick clean check [host\|<worker>] [--json]` | satu baris per mesin, atau §7.2; pembersihan terakhir yang gagal tampil dengan sebabnya. Tanpa nama = semua mesin. Tidak menghapus apa pun | 0; 1 ada mesin `no-mole` atau `failed`; 2 nama tak dikenal atau salah pakai |
| `sidekick clean run [host\|<worker>]` | per mesin: ukuran yang dibebaskan dan sisa disk. Tanpa nama = semua mesin, satu per satu | 0 selesai, termasuk tidak ada yang perlu dibersihkan; 1 gagal; 4 tidak dijalankan karena mesin sibuk atau off; 2 salah pakai |
| `sidekick clean run --all <mesin>` (R47, usulan) | daftar golongan lapor, lalu meminta nama mesin diketik | seperti `run`; 2 kalau stdin bukan terminal atau nama tidak cocok |
- Exit 1 pada `run` berarti salah satu: Mole tidak ketemu, blok daftar lindung tidak tertulis, daftar dry-run tidak
  lolos cek §7.2, `mo` keluar bukan 0, atau batas waktu. Pada tiga sebab pertama `mo` tidak dijalankan tanpa
  `--dry-run`. Sejak 28-12 juga: folder kerja worker tidak bisa diperiksa, walau Mole berhasil (U147).
- `[USUL]` U30: kode 4 baru, supaya `watch` dan bot bisa membedakan coba lagi nanti dari gagal. `claim` tetap 1 untuk
  worker terkunci (§6.6).
- `doctor` menambah satu baris `mole` per mesin: host dengan perbaikan `brew install mole`, worker dengan perbaikan
  `sidekick tools sync <worker>` (pola baris `tool versions`, `cli/sidekick:1232`).
- Peran: `clean` hanya untuk peran host (`cli/sidekick:1339`). Tidak ada alat MCP baru.

## 8. Perubahan v1.2 (aksi papan dan login web)
Semua butir di bagian ini rancangan; belum ada di kode (baseline `697628b`). Tanda: PRD §23. §0 tetap berlaku untuk
data: tidak ada database dan tidak ada akun buatan Sidekick. Yang baru: saat `web.login` menyala, server web punya
titik tulis (§8.4).

### 8.1 `config.json`, kunci baru (semua opsional, `version` tetap 1)
| Kunci | Tipe | Bawaan | Kebutuhan | Status |
|---|---|---|---|---|
| `web.login` | bool | `false` | R55 | `[USUL]` U35; butuh `web.port` |
| `web.sessionMinutes` | int 5–720 | 30 | R56 | `[USUL]` U36; batas mutlak 12 jam tidak bisa diatur |
| `board.staleDays` | int 1–365 | 7 | R53 | `[USUL]` U34; TERBUKA PRD Q17 |
| `board.bots` | objek `{"<profil>": "<username>"}` | kosong | R52 | `[USUL]` U40; username `[A-Za-z0-9_]{5,32}`, tanpa `@` |
Validasi di `load_conf` seperti `web.port` (`cli/sidekick:82`–`83`): nilai di luar tipe atau rentang → `config set`
exit 2, berkas lama tidak disentuh. App mempertahankan subkunci `web` dan `board` yang tidak ia sunting
(`app/Sources/Model.swift:326`–`331`), jadi app v1.1 tidak menghapusnya.

### 8.2 `state/board.json`, field baru (semua opsional; app dan halaman lama mengabaikannya)
```json
{"id":"hermes-kanban:t_1a2b","source":"hermes-kanban","state":"decide","reason":"needs_input","since":"…",
 "ask":"Pilih palet A atau B?","actions":["answer","close"],"answered":false,"stale":true,
 "chat":"https://t.me/example_bot?text=t_1a2b%20","open":["hermes","kanban","show","t_1a2b"]}
```
Isi di atas contoh bentuk. Field lain kartu tetap seperti §6.4.
- `ask`: hanya kartu `hermes-kanban` berstatus `blocked`. Isinya `payload.reason` kejadian `blocked` terakhir, karakter
  kendali jadi spasi, paling panjang 1000 karakter; null kalau tidak tercatat.
- `answered`: true kalau ada komentar berpenulis `owner` yang lebih baru dari blokir terakhir (R51).
- `actions`: larik dari `answer`, `resume`, `close`. `needs_input` yang belum dijawab → `["answer","close"]`; yang sudah
  dijawab → `["resume","close"]`; `stuck` dengan alasan `blocked` → `["resume","close"]`. Kartu lain, dan semua kartu
  kalau CLI `hermes` tidak ketemu → `[]`.
- `stale`: true kalau kartu punya `actions` dan `since` lebih tua dari `board.staleDays`.
- `chat`: tautan Telegram kalau `agent` kartu ada di `board.bots`, selain itu null. Teks = id tugas dan satu spasi.
- `reason` baru untuk `state` `stuck` (R63): `triage` (status tugas `triage`) dan `waiting-bot` (status `ready` dan
  kejadian `unblocked` terakhirnya lebih tua dari 10 menit). Field atas baru `hermes` (bool): CLI ketemu.
- Tanpa `web.login`, salinan di `state/web/board.json` ditulis tanpa `ask`, `actions`, dan `chat` (AC41). Dengan
  `web.login`, salinan itu dihapus; server membaca `state/board.json` dan hanya memberikannya kepada sesi yang sah.
- Kalau kueri tambahan ke DB Kanban gagal (skema Hermes bukan kontrak), kartu tetap tampil tanpa `ask` dan dengan
  `actions: []`.

### 8.3 Berkas state baru
| Berkas | Isi |
|---|---|
| `state/actions.jsonl` | catatan aksi (R58), satu baris per kejadian, mode 600, ditulis `>>` (pola `jobs.jsonl`, §3); dipangkas ke 2000 baris terakhir saat > 1 MB (pola `prune`, `cli/sidekick:219`) |
| `state/watch/login-fails` | satu epoch per login gagal dalam 15 menit terakhir; 5 baris atau lebih = terkunci sampai baris tertua berumur 15 menit. Percobaan yang ditolak selama terkunci tidak ditambahkan |
| `state/watch/denied-last` | epoch `login-denied` terakhir yang dicatat; POST tanpa tailnet/Origin asing hanya menambah satu baris per menit |
| `state/watch/web.log` | log server (sudah ada, `cli/sidekick:1262`); tidak pernah memuat badan permintaan atau cookie |
| (tidak ada berkas sesi) | sesi hanya di memori server; server mulai ulang = semua sesi hilang |

Baris `actions.jsonl`:
```json
{"ts":"2026-11-30T21:00:00+08:00","via":"web","actor":"user@example.com","action":"answer","id":"hermes-kanban:t_1a2b","result":"ready","chars":42}
```
- `via`: `web`, `app`, atau `cli` (env `SIDEKICK_VIA`, bawaan `cli`). `actor`: isi header `Tailscale-User-Login` untuk
  `web`, selain itu `local`. Keduanya keterangan, bukan bukti: proses lokal bisa mengisinya sendiri.
- `action`: `login`, `login-failed` (401), `login-locked` (429), `login-denied` (403), `logout`, `answer`, `resume`,
  `close`. `login-locked` dan `login-denied` dicatat paling banyak sekali per menit, supaya catatan tidak bisa
  dibanjiri sampai baris lama terpangkas.
- `result`: lihat §8.5; null untuk kejadian login. `chars`: panjang teks, bukan isinya.
- Tidak pernah ada: sandi, isi jawaban, dan nama akun yang diketik pada login yang gagal (orang kadang mengetik sandi
  di kolom nama).
Saat terkunci, `watch` mengantre satu pesan Telegram dengan kunci `web:login` di `state/watch/problems` (§6.10), jadi
pesan tidak berulang selama masih terkunci.

### 8.4 Endpoint HTTP (hanya saat `web.login` menyala)
Server di 127.0.0.1:`web.port`, dibuka lewat `tailscale serve`. Badan dan jawaban JSON. Sesi = cookie
`__Host-sidekick`. CSRF = header `X-Sidekick-CSRF` berisi token dari `GET /session`, ditambah `Origin` yang sama
dengan `Host` dan `Content-Type: application/json`. Badan paling besar 8 kB.
| Metode dan jalur | Syarat | Badan | Jawaban |
|---|---|---|---|
| `GET /` | tidak ada | tidak ada | 200 `index.html`, tanpa data papan |
| `GET /session` | tidak ada | tidak ada | 200 `{"user":null}` atau `{"user":"<akun>","csrf":"<token>"}` |
| `POST /login` | header `Tailscale-User-Login`; belum terkunci | `{"user":"…","password":"…"}` | 204 dan `Set-Cookie`; 401 akun atau sandi salah; 429 dan `Retry-After` saat terkunci; 403 bukan lewat `tailscale serve` atau `Origin` asing; 400 badan salah bentuk |
| `POST /logout` | sesi, CSRF | tidak ada | 204, cookie dihapus |
| `GET /board.json` | sesi | tidak ada | 200 isi `state/board.json`; 401 |
| `POST /action` | sesi, CSRF, header `Tailscale-User-Login` | `{"action":"answer"\|"resume"\|"close","id":"hermes-kanban:t_…","text":"…"}` | 200 `{"result":"ready"\|"todo"\|"closed"}`; 409 `{"result":"changed"\|"children","children":n}`; 502 `{"result":"partial"\|"failed"}`; 503 `{"result":"no-hermes"}`; 400 id atau teks tidak sah; 401; 403 |
| jalur lain | tidak ada | tidak ada | 404; metode lain pada jalur di atas 405 |
- Semua jawaban membawa `Cache-Control: no-store`. 401 pada `/login` sama persis untuk akun salah dan sandi salah.
- `text` wajib untuk `answer` (1–2000 karakter), opsional untuk `close`, ditolak untuk `resume`.
- Satu aksi pada satu waktu; aksi kedua menunggu. Kode jawaban `/action` diturunkan dari kode keluar CLI (§8.5).

### 8.5 Kontrak CLI tambahan
| Perintah | Keluaran | Kode keluar |
|---|---|---|
| `sidekick board answer <id-kartu> [--json]` | teks jawaban dari stdin. Satu baris hasil, atau `{"id","action","result"}` | 0 `ready` atau `todo`; 1 `failed`, `partial`, atau `no-hermes`; 2 id atau teks tidak sah; 4 `changed` |
| `sidekick board resume <id-kartu> [--json]` | sama, tanpa stdin | sama |
| `sidekick board close <id-kartu> [--json]` | alasan dari stdin, boleh kosong | 0 `closed`; 1; 2; 4 `changed` atau `children` |
| `sidekick board [--json]` | §6.4 ditambah field §8.2 | 0 |
- `<id-kartu>` = `id` kartu di `board.json`, harus cocok `hermes-kanban:t_[a-z0-9]{1,32}`.
- Sebelum memanggil `hermes`, CLI membaca ulang tugas itu dari `~/.hermes/kanban.db` (mode ro). `changed` = tugas tidak
  lagi `blocked`, atau aksinya tidak berlaku untuk kartu itu (`resume` pada `needs_input` yang belum dijawab, PRD Q26).
  `children` = `close` pada tugas yang masih punya anak belum selesai (`[USUL]` U33). `partial` = komentar tertulis,
  `unblock` atau `archive` gagal. DB tidak terbaca = `failed`, `hermes` tidak dipanggil.
- Argv yang dijalankan, tanpa shell, satu per satu, masing-masing dengan batas waktu 30 dtk:
  - `answer`: `hermes kanban --board default comment --author owner -- <t_id> <teks>`, lalu
    `hermes kanban --board default unblock -- <t_id>`.
  - `resume`: `hermes kanban --board default unblock -- <t_id>`.
  - `close`: `comment` seperti di atas kalau alasan diisi, lalu `hermes kanban --board default archive -- <t_id>`.
  `--` di depan id baru dicek pada `show` (TRD §14.2 butir 1); untuk `comment`, `unblock`, `archive` = TRD T-18.
  Lingkungan proses `hermes` dipatok supaya ia menulis ke DB yang sama dengan yang dibaca: TRD §14.3 U46.
- `result` `ready` atau `todo` dibaca dari status tugas sesudah `unblock`, bukan dari teks keluaran `hermes`.
- Kode 4 memakai arti yang sama dengan §7.6 (`[USUL]` U30): tidak dijalankan, bukan gagal.
- Peran: tiga subperintah aksi hanya untuk peran host. `board --json` tetap untuk semua peran
  (`cli/sidekick:1532`). Tidak ada alat MCP baru.
- `doctor` menambah dua baris di host: `hermes` (FAIL kalau `~/.hermes/kanban.db` ada tetapi CLI tidak ketemu) dan
  `web login` (hanya saat `web.login` menyala: Ruby dengan WEBrick ada dan `GET /session` menjawab 200; perbaikan
  `sidekick watch install`). Baris `tailscale serve` yang ada tidak berubah (`cli/sidekick:1399`–`1400`).

### 8.6 Sumber luar (melengkapi §6.8)
| Sumber | Akses | Dipakai untuk |
|---|---|---|
| `~/.hermes/kanban.db`, tabel `task_events` kolom `kind`, `payload`, `created_at` | sqlite `mode=ro` | `ask` (kejadian `blocked`), `waiting-bot` (kejadian `unblocked`) |
| tabel `task_comments` kolom `author`, `created_at` | sama | `answered` |
| tabel `task_links` kolom `parent_id`, `child_id` | sama | cek anak sebelum `close` |
| CLI `hermes kanban` | proses anak | satu-satunya jalan tulis ke Kanban; Sidekick tetap tidak pernah membuka DB itu dalam mode tulis |
| `/usr/bin/dscl . -authonly <akun>` | proses anak, sandi lewat stdin | cek sandi; tidak menulis apa pun |

Keychain (§6.9) tidak berubah: sandi Mac tidak pernah disimpan, jadi tidak ada entri baru.

## 9. Perubahan v1.3 (kuota model dan worker)
Semua butir di bagian ini rancangan terhadap baseline `8967875`. Dibangun 02-12 dan 03-12 di cabang `v1.3`, yang
digabung ke `main` 03-12 (keadaannya: TRD §15.7); dirilis 03-12 sebagai v1.3.0. Yang berubah di 1.3.1 dan 1.3.2: §10.1. Tempat build berbeda dari teks di sini diberi
catatan build, daftar lengkapnya TRD §15.7.
Tanda: PRD §30. §0 tetap berlaku: tidak
ada database dan tidak ada akun buatan Sidekick. Contoh JSON di bagian ini contoh bentuk, bukan hasil ukur.

### 9.1 `config.json`, kunci baru (semua opsional, `version` tetap 1)
| Kunci | Tipe | Bawaan | Kebutuhan | Status |
|---|---|---|---|---|
| `quota.auto` | bool | `true` | R69, R83 | fitur menyala: risiko endpoint tidak resmi diterima pemilik (PRD K20). Mati = `watch` dan app tidak membaca berkala; `sidekick quota` dengan tangan tetap jalan |
| `quota.minutes` | int 5–1440 | 5 | R83 | `[USUL]` U51 |
| `quota.lowPct` | int 0–99 | 10 | R88 | angka pemilik (PRD K20). `[USUL]` U59, U74: satu ambang untuk tanda di tampilan dan pesan Telegram; 0 = keduanya mati. Pesan memakai nilai di config host; tanda di app worker memakai config worker |
| `quota.exclude[]` | nama sumber | kosong | R71 | `[USUL]` U70: sumber yang tidak dibaca di mesin itu, supaya pengguna bisa menahan token satu CLI atau mematikan satu sumber yang rusak tanpa mematikan semuanya. PRD K26 memakainya untuk `claude` di kedua Mac pemilik; kuncinya sendiri tidak ditanyakan |
| `quota.keychain` | bool | `false` | R66 | U67, disetujui pemilik (PRD K23); dinyalakan `quota --keychain` sesudah butir terbaca |
| `quota.claudeConfigDir` | teks: jalur mutlak atau berawalan `~/` | tidak ada | R66 | U80 (TRD §15.3): keputusan maintainer saat membangun, dicatat lewat PRD K26, bukan keputusan pemilik. Folder config Claude Code yang bukan bawaan. Diisi: butir Keychain yang dicari bernama `Claude Code-credentials-` ditambah 8 hex pertama sha256 jalur mutlak folder itu tanpa `/` di akhir, dan `.credentials.json` dicari di folder itu; tempat bawaan tidak dibaca. Kosong = tempat bawaan. Tidak punya isian di app; app v1.3 mempertahankannya saat menyimpan. Tidak dipakai di mesin pemilik |
| `workers[].maxJobs` | int 1–8 | 2 | R78 | bawaan 2 = keputusan pemilik (PRD K20); bentuk kuncinya `[USUL]` U63. Hanya di config host |
| `queue.waitMinutes` | int 0–1440 | 60 | R86 | U72, disetujui pemilik (PRD K21). 0 = tanpa antre, perilaku v1.2. Hanya di config host |
| `worker.keepAwake` | bool | `false` | R77 | U62, disetujui pemilik (PRD K24); hanya dibaca di config berperan worker; hanya menahan tidur saat charger terpasang; tidak digabung dengan `worker.disableSleep` (`[USUL]` U78). Sejak K31 (v1.3.5): selama ada job di baterai app worker menambah satu penahan (TRD U95) |
| `worker.disableSleep` | bool | `false` di 1.3.0; `true` sejak 1.3.1 (§10.1) | R89 | U77, disetujui pemilik (PRD K25): `true` = otomatis, `false` = mati. Bawaan `false` sejak PRD K27 (03-12), yang mengganti bawaan `true` di K25; kunci yang tidak ada = `false`. App hanya menulis kunci ini saat `true` (TRD §15.7 butir 16). Hanya dibaca di config berperan worker; juga dengan `true` tidak berbuat apa-apa selama aturan sudo R91 belum dipasang (§9.8) |
Validasi di `load_conf` seperti `web.port` (`cli/sidekick:84`–`96`): nilai di luar tipe atau rentang → `config set`
exit 2, berkas lama tidak disentuh. `quota.claudeConfigDir` hanya diperiksa bentuknya: bukan jalur mutlak dan bukan
berawalan `~/` → exit 2. `quota.*` dibaca di tiap mesin dari config mesin itu sendiri. App v1.2
mempertahankan kunci tingkat atas yang tidak ia kenal (`app/Sources/Model.swift:330`), jadi `quota`, `queue`, dan
`worker` tidak hilang; `workers[].maxJobs` HILANG kalau Pengaturan disimpan dari app v1.2 (TRD §15.2 butir 16) dan
worker itu kembali ke bawaan 2, jadi app dan CLI v1.3 dirilis bersama.

### 9.2 Keluaran `sidekick quota --json`, `state/quota.json`, dan `~/.sidekick/quota.json`
```json
{"ts":"2026-12-01T14:00:00+08:00","minutes":5,"lowPct":10,
 "machines":[{"name":"host","state":"ok","ts":"2026-12-01T14:00:00+08:00",
   "sources":[{"name":"codex","state":"ok","plan":"example","checkedAt":"2026-12-01T14:00:00+08:00",
       "okAt":"2026-12-01T14:00:00+08:00","retryAt":null,"error":null,"limited":false,
       "windows":[{"name":"5h","usedPct":12,"resetAt":"2026-12-01T17:00:00+08:00"},
                  {"name":"7d","usedPct":64,"resetAt":"2026-12-05T09:00:00+08:00"}],
       "credits":{"balance":0}},
     {"name":"claude","state":"login","plan":null,"checkedAt":"2026-12-01T14:00:00+08:00","okAt":null,
       "retryAt":null,"error":null,"limited":null,"windows":[],"credits":null}]}]}
```
- `machines[].name`: `host` atau nama worker; di mesin berperan worker hanya ada satu isian bernama `local`, karena
  worker tidak tahu nama yang diberikan host. `machines[].state`: `ok`; `off` (worker dimatikan atau tak terjangkau,
  isi = pembacaan terakhir); `none` (berkas hasil worker belum pernah ada). `machines[].ts` = jam berkas hasil mesin
  itu ditulis.
- `sources[].name`: `codex`, `claude`, `openrouter`. Nama `9router` tidak ada: sumber itu tidak dibangun (PRD K20).
  Sumber yang loginnya tidak ada di mesin itu, dan sumber di `quota.exclude`, tidak muncul (R69).
- `sources[].state`: `ok`; `login` (token kosong, kedaluwarsa menurut `expiresAt`, atau dijawab 401 atau 403);
  `permit` (tidak ada token berlaku dari berkas, butir Keychain ada, `quota.keychain` belum menyala); `error`.
- `error`: null, atau salah satu `timeout`, `network`, `http <kode>`, `shape` (field yang dipakai tidak ada atau
  bertipe lain). Tidak pernah memuat badan jawaban.
- `checkedAt` = percobaan terakhir; `okAt` = sukses terakhir. Saat `error`, `windows`, `credits`, `plan`, dan
  `limited` tetap berisi nilai `okAt`. `retryAt` = paling cepat dicoba lagi (terisi sesudah 429), selain itu null.
- `windows[]`: `name` `5h`, `7d`, atau `7d <model>`; `usedPct` angka 0–100 persen TERPAKAI; `resetAt` ISO 8601
  dengan zona, atau null. `limited`: provider menyatakan batas tercapai; null kalau provider tidak menyebutnya.
- `credits`: `{"balance": angka}` atau null. Satuannya mengikuti provider dan tidak dinormalisasi; untuk Codex
  satuannya tidak diketahui.
- `state/quota.json` (host) = dokumen di atas, ditulis utuh lalu `mv`, mode 600. `~/.sidekick/quota.json` (tiap
  worker, ditulis CLI di worker) = satu objek `{ts, sources}`; host mengambilnya dan memberinya nama worker.

Pemetaan dari jawaban provider (`[USUL]` U66: hanya field ini yang diteruskan):
Sumber keempat (U138) `antigravity`: kredensial `~/.gemini/oauth_creds.json` (`access_token`, `expiry` ISO atau
`expires_at` epoch ms), permintaan `POST <base>/v1internal:retrieveUserQuota` dengan badan `{}`; jawaban
`buckets[]` → satu jendela per bucket (`name` = `modelId` tanpa `models/`, `usedPct` = `1 − remainingFraction`
dibulatkan, `resetAt` dari `resetTime`). 401 = `login`; 403 = `error` `http 403` (akun tanpa lisensi Cloud Code).

| Field | `codex` (HASIL-SPIKE, terlihat) | `claude` (terlihat 02-12 pada satu akun; TRD T-24) |
|---|---|---|
| `plan` | `plan_type` | null |
| `windows[].name` | dari `limit_window_seconds`: 18000 = `5h`, 604800 = `7d`, nilai lain ditulis dalam jam | `limits[]` (10-12, dipakai lebih dulu): `five_hour` = `5h`, `weekly_all` = `7d`, `weekly_scoped` = `7d <nama model>`; tanpa `limits`, pakai `five_hour`/`seven_day`/`seven_day_{opus,sonnet,cowork,oauth_apps}` (`seven_day_breakdown` diabaikan karena tidak punya `utilization`) |
| `usedPct` | `used_percent` | `percent_precise` atau `percent` dari `limits[]`; tanpa `limits`: `utilization` (skala 0–100) |
| `resetAt` | `reset_at` (epoch) | `resets_at` (ISO 8601 UTC, juga `+00:00`) |
| `limited` | `rate_limit.limit_reached` | null |
| `credits.balance` | `credits.balance` (teks angka) | null |
Tidak diteruskan: email, id akun dan id pengguna, `model_usage`, `rate_limit_upsell`, `spend_control`, `limits[]`,
`extra_usage`, dan semua field lain. Pada salinan spike `model_usage.<model>.available_at` sama dengan `reset_at`
jendela 7 hari, jadi tidak membawa kabar tambahan. `openrouter`: hanya `credits.balance`, di build diambil dari
`data.limit_remaining` menurut dokumen publik provider itu; bentuk jawabannya belum dilihat (TRD T-28).
Catatan build: `expiresAt` login Claude dalam milidetik (TRD T-24); nilai di atas 1e11 dibaca begitu.

### 9.3 `state/board.json` dan `status --json`, field baru (semua opsional; app dan halaman lama mengabaikannya)
- `board.json.quota`: dokumen §9.2, atau null (`quota.auto` mati atau belum pernah dibaca). Hanya `watch` yang
  menulisnya, seperti `usage` (`cli/sidekick:1339`–`1341`).
- Web: tidak ada endpoint baru. `GET /board.json` (§8.4) membawa `quota` untuk sesi yang sah. U53 (PRD K23): salinan
  publik `state/web/board.json` ditulis tanpa `quota` (pola `cli/sidekick:1395`).
- `status --json` → `workers[]` menambah `maxJobs` (int), `running` (jumlah slot terisi), dan `waiting` (jumlah job
  antre yang kandidatnya memuat worker itu). `busy` tetap ada dan tetap berarti ada slot terisi (`running` ≥ 1),
  supaya pemicu `clean` di `watch` tidak berubah (TRD §15.2 butir 24); penuh = `running` sama dengan `maxJobs`.
  Job eksklusif (`clean`, `parity`) mengisi semua slot, jadi worker terbaca penuh selama job itu jalan; jumlah job
  yang sebenarnya = isi `jobs[]` untuk mesin itu.
- `status --json` dan `board.json` menambah `queue[]` (`[USUL]` U71), urut dari yang paling lama menunggu:
  ```json
  "queue":[{"id":"…","kind":"run","label":"render","cmd":"npx hyperframes render .","workers":["macbook"],
            "since":"2026-12-01T14:00:00+08:00","pos":1}]
  ```
  `kind`: `run`, atau `external` untuk `claim --wait`; `claim` tanpa `--wait` tidak pernah masuk antrean (PRD K21).
  `workers` = kandidat yang ditunggu (satu nama untuk `--on` dan `claim --wait`, selain itu semua yang cocok).
  `since` = jam masuk antre. `pos` = urutan di seluruh antrean, mulai 1.
  Kosong = `[]`. Salinan publik `state/web/board.json` ikut memuatnya: isinya sekelas dengan kartu `working` yang
  sudah ada di sana. Job antre bukan kartu dan tidak masuk `cards[]`: empat nilai `state` di §6.4 tidak berubah.
- `cards[].reason` (§6.4) menambah `expired` untuk `state` `stuck` (`[USUL]` U72): job Sidekick yang batas tunggunya
  lewat hari ini; `machine` = worker yang ditunggu. Halaman web v1.2 menulis alasan yang tidak ia kenal sebagai
  tanpa kabar (`cli/web/index.html:421`–`422`); halaman ikut dirilis bersama CLI, jadi teksnya diubah di rilis yang
  sama.
- `board.json.workers[]` menambah `running`, `maxJobs`, `waiting` (sekarang hanya `busy`, `cli/sidekick:1030`).
  Catatan build: juga `reason`, supaya halaman web bisa menulis worker terkunci; dan `board.json` menambah
  `waitMinutes` (nilai `queue.waitMinutes`), dipakai teks batas tunggu di tampilan.
- `workers[].reason` menambah nilai `locked` (U64, PRD K24; teruji 02-12, TRD T-26), dan baris kedua `state/switch/<nama>` (§2)
  menambah `locked <iso8601>`. App v1.2 menampilkan alasan selain `unreachable` sebagai dimatikan
  (`app/Sources/Model.swift:35`), jadi nilai ini baru ditulis CLI yang dirilis bersama app v1.3.
- `status --json` → `workers[]` menambah `awake` (U77, PRD K25): isi `~/.sidekick/awake.json` worker itu (§9.6),
  dibaca lewat ssh metrik yang sama, atau null kalau berkasnya tidak ada atau worker off. Di mesin berperan worker,
  `status --json` (§6.7) menambah `awake` yang sama. Tidak masuk `board.json`.
- Kesehatan dan statistik tidak masuk `board.json` dan tidak disajikan di web. Untuk kesehatan itu sama dengan
  yang disetujui di PRD K23; untuk statistik tetap rancangan penyusun.

### 9.4 `state/health/<worker>.json` dan keluaran `sidekick health --json`
```json
{"name":"macbook","state":"ok","checkedAt":"2026-12-01T14:00:00+08:00",
 "thermal":{"source":"script","level":"Nominal","cpuW":5.0},
 "battery":{"pct":80,"ac":true},"diskFreeBytes":50000000000,"load":2.0,
 "bootAt":"2026-12-01T08:00:00+08:00","macos":"27.2.1","app":"1.3.0",
 "autoUpdate":true,"fileVault":true,"keepAwake":false,"sleepDisabled":false,"sleepAuto":false,
 "warn":["autoUpdate"]}
```
- `state`: `ok`; `off` (isi = pembacaan terakhir); `locked`; `failed` (pembaca gagal atau kena batas waktu).
  Catatan build: `off`, `locked`, dan `failed` sama-sama membawa nilai pembacaan terakhir, dengan `warn[]` kosong.
  `checkedAt` untuk `off` dan `locked` = jam data itu; untuk `failed` = jam percobaan, jadi jam data terakhirnya
  tidak dibawa (diminta desainer, DBD §14; TERBUKA di maintainer).
- `thermal.source`: `script` (pembaca suhu terpasang; `level` salah satu Nominal, Moderate, Heavy, Trapping,
  Sleeping; `cpuW` daya CPU dalam watt) atau `pmset` (`level` `Nominal` kalau `pmset -g therm` tidak mencatat
  peringatan, selain itu `warning`; `cpuW` null). Keluaran `pmset -g therm` saat ada perlambatan belum pernah
  terlihat (TRD T-31).
- `battery`: null di Mac tanpa baterai. `bootAt` dari `kern.boottime`. `app`: versi app Sidekick di worker, null
  kalau tidak terpasang. `autoUpdate`: `AutomaticallyInstallMacOSUpdates` menyala. `fileVault`: dari `fdesetup
  status`. `keepAwake`: ada proses `caffeinate -s` milik app Sidekick di worker. Catatan build (`[USUL]`, TRD §15.7
  butir 10): yang dicek adanya proses `caffeinate` berbendera `-s`, milik siapa pun. Sejak perbaikan 03-12 yang
  dihitung hanya opsi `caffeinate` sendiri, bukan argumen perintah yang dijalankannya. Jumlah inti (`cores`, diminta
  desainer) belum dibawa.
- `sleepDisabled` (R90, PRD K25): baris `SleepDisabled` di `pmset -g` worker bernilai 1, siapa pun yang
  memasangnya; dibaca pembaca kesehatan sendiri, tanpa app worker dan tanpa sudo. Bentuk keluaran saat nilainya 0
  belum terlihat (TRD T-35); sampai itu baris yang tidak ada dibaca false. `sleepAuto` (`[USUL]` U79): Sidekick yang sedang memegangnya, yaitu `awake.json` (§9.6)
  lebih muda dari 10 menit dengan `reason` `on` atau `push` (§9.6). Sejak K31 (v1.3.5) juga `job` (§11.3).
- `warn[]`: butir yang lewat ambang (U56, disetujui pemilik lewat PRD K23): `disk` (sisa di bawah
  `clean.thresholdGB`), `thermal` (`level` Heavy, Trapping, atau Sleeping), `battery` (`pct` di bawah 20 dan `ac`
  false), `autoUpdate` (true), `rebooted` (`bootAt` lebih baru dari pembacaan sebelumnya). U76 (PRD K24): dengan
  `thermal.source` `pmset` tingkat Heavy tidak ada, jadi `thermal` masuk `warn[]` saat `level` `warning`.
  Butir baru (PRD K25): `sleepDisabled` (true), selama aktif dan juga saat dipasang di luar Sidekick (sejak 1.3.2 hanya kalau `sleepAuto` false, §10.1). `[USUL]` U79:
  butir ini hanya mengirim Telegram kalau `sleepAuto` false; semua butir lain mengirim seperti biasa.
  Butir `clean` (U147, 28-12): pembersihan otomatis worker itu gagal dan sejak itu belum ada yang berhasil
  (`last.autoFailed` di `state/clean/<worker>.json`, §7.2).
- `health --json` = `{"ts","workers":[…]}`. Berkas ditulis utuh lalu `mv`. App host membaca berkasnya.

### 9.5 Keluaran `sidekick stats --json`
```json
{"since":"2026-11-25T09:00:00+08:00","until":"2026-12-01T14:00:00+08:00",
 "workers":[{"name":"macbook","jobs":100,"ok":98,"failed":2,"seconds":36000,
   "longest":{"label":"ci: build","seconds":1800,"day":"2026-11-30"},
   "days":[{"day":"2026-11-30","jobs":40,"seconds":14400,"failed":1}]}]}
```
Dihitung dari `jobs.jsonl` (§3) saat diminta; tidak ada berkas baru dan tidak ada field baru di `jobs.jsonl`.
`since` = job tertua yang masih ada di berkas sesudah pemangkasan (§3). `seconds` = jumlah `durationMs` job yang
`machine`-nya worker itu; itulah angka untuk butir waktu host yang dihemat di K19, ditampilkan dengan nama jumlah
durasi job di worker (U58, PRD K23).
`failed` memakai aturan yang sama dengan notifikasi (`cli/sidekick:1167`).

### 9.6 Berkas state baru dan yang berubah
| Berkas | Isi |
|---|---|
| `state/quota.json` | §9.2 |
| `~/.sidekick/quota.json` (di worker) | §9.2, satu mesin; di samping `running.json` (§6.2) |
| `state/health/<worker>.json`, `state/health/at` | §9.4; epoch pembacaan terakhir, pola `parity-at` (§6.10) |
| `state/health/<worker>.seen` (catatan build) | epoch terakhir worker itu menjawab ssh dengan kunci host; adanya berkas ini = syarat pernah menyala untuk `locked` (U64, TRD §15.7 butir 5). Bentuk `state/switch/<nama>` (§2) tidak diubah |
| `state/watch/quota-at` (catatan build) | epoch terakhir `watch` melepas `quota` ke latar, pola `parity-at` (§6.10) |
| `state/running/<id>` (§2; catatan build) | menambah `slot`: nama kunci yang dipegang job itu (TRD U63), supaya `release` melepas tepat slot itu. Berkas dari v1.2 tanpa field ini dibaca sebagai slot pertama |
| `state/lock/<nama>.<k>` | slot job ke-2 sampai `maxJobs`; symlink ke pid seperti kunci yang ada. Slot pertama tetap `state/lock/<nama>` |
| `state/queue/<urut>-<id>` | satu tiket per job antre (`[USUL]` U71): objek `queue[]` §9.3 ditambah `pid` penunggu. `<urut>` = jam masuk dan pid, pola nama kotak keluar (`cli/sidekick:1186`). Dihapus saat job mendapat slot, kedaluwarsa, atau penunggunya mati. Catatan build: namanya jam masuk 10 digit, pid 5 digit, lalu id, dipisah `-`; umur tiket dibaca dari mtime berkasnya |
| `state/watch/quota-low` | satu baris per jendela yang sudah diberitahukan (`[USUL]` U74): mesin, sumber, jendela, dan `resetAt` saat pesan dikirim |
| `state/watch/problems` (§6.10) | kunci baru `<worker>:locked` dan `<worker>:health:<butir>`; pesan hanya untuk kunci baru. `<worker>:health:battery` juga dipasang saat `awake.reason` worker itu `battery` (U79), dan `<worker>:health:sleepDisabled` hanya saat `sleepAuto` false |
| `state/claim-busy.log` | U75 (PRD K24): satu baris per `claim` tanpa `--exclusive` yang keluar 1 karena penuh atau karena giliran `run`: jam, worker, alasan (`full` atau `turn`), label. Hanya untuk pengukuran TRD T-34. Catatan build: empat kolom itu dipisah TAB; `claim --exclusive` yang ditolak tidak dicatat |
| `~/.sidekick/switch.json` (di worker, ditulis host) | U77 (PRD K25): `{"switch":"on"}` atau `{"switch":"off"}`, ditulis utuh lalu `mv` (pola `running.json`, §6.2) tiap siklus status selama saklar menyala, dan sekali saat `switch off`. Umurnya dibaca dari mtime di worker; tidak ada atau lebih tua dari 10 menit = mati |
| `~/.sidekick/awake.json` (di worker, ditulis `sidekick awake`) | U77: `{"ts","want":0\|1,"sleepDisabled":true\|false,"rule":true\|false,"reason"}`. `reason`: `on` (dipegang Sidekick), `off` (saklar mati), `stale` (keadaan saklar tua atau tidak ada), `battery` (di bawah 20% tanpa charger), `disabled` (setelan mati; juga saat kunci `worker.disableSleep` tidak ada, bawaan sejak PRD K27), `no-rule` (aturan belum dipasang), `quit` (app worker ditutup), `push` (catatan build 03-12, TRD U57: app worker ditutup oleh `app push`; nilai tidak diubah), `failed` (sudo ditolak atau nilai tidak berubah). `sleepDisabled` = nilai yang terbaca sesudah diterapkan. Sejak K31 (v1.3.5): `on` hanya saat tersambung listrik, ada `reason` baru `job` dan `on-battery`, dan dua field baru (§11.3) |
| `~/.sidekick/push` (di worker, ditulis `app push`) | catatan build 03-12 (TRD U57): berkas kosong, ditaruh sebelum app worker ditutup. `awake off` yang menemukannya lebih muda dari 2 menit menghapusnya; kalau setelan menyala dan aturan terpasang, ia juga tidak mengubah `disablesleep` dan menulis `reason` `push` (selain itu `disabled` atau `no-rule` seperti biasa). `app push` menghapusnya lagi di akhir, juga kalau app tidak kembali jalan |
Tidak ada berkas yang memuat token, kunci API, email, atau id akun.

`state/jobs.jsonl` (§3), field baru, semua opsional (`[USUL]` U71, U72):
- Baris mulai: `queuedAt` (ISO, jam masuk antre) dan `waitMs` (int), hanya kalau job itu sempat antre. `ts` baris
  mulai = jam job benar-benar mulai, jadi `durationMs` di baris selesai tidak memuat waktu tunggu.
- `status` menambah nilai `expired`: batas tunggu lewat, perintah tidak dijalankan. Satu baris saja, bentuknya
  seperti baris `rejected` (`cli/sidekick:262`): `event` `end`, `machine` null, `exit` null, `durationMs` 0, ditambah
  `waitMs`, `label`, dan `kind`. Catatan build: juga `workers` (kandidat yang ditunggu; kartu Macet memakai yang
  pertama sebagai `machine`), dan `claim --wait` yang kedaluwarsa menulis baris yang sama dengan `kind` `external`. `watch` dan app menghitung status ini sebagai gagal (`cli/sidekick:1167`,
  `app/Sources/Model.swift:125`); app v1.2 menampilkannya sebagai Job gagal. App dan halaman v1.3 menampilkannya
  sebagai kedaluwarsa dengan warna `warn`, bukan `fail` (DBD D-35, PRD K24).
- `pick` (§3): `all-busy` hanya masih ditulis kalau `queue.waitMinutes` 0. Nilai lain tidak berubah.

### 9.7 Kontrak CLI tambahan
| Perintah | Keluaran | Kode keluar |
|---|---|---|
| `sidekick quota [--json] [--keychain]` | satu baris per mesin, sumber, dan jendela, atau §9.2. Di bawah `quota.minutes` sejak `checkedAt`: isi berkas, tanpa permintaan HTTP. `--keychain`: membaca butir Keychain sekali dan menyalakan `quota.keychain` | 0, termasuk saat ada sumber `login`, `permit`, atau `error`; 2 salah pakai |
| `sidekick quota set openrouter` | kunci API dari stdin, tanpa gema (pola `telegram set`, §6.6) | 0; 2 kunci ditolak |
| `sidekick health [<worker>] [--json]` | satu baris per worker, atau §9.4 | 0; 1 ada worker `failed`; 2 nama tak dikenal |
| `sidekick health updates <worker>` | keluaran `softwareupdate -l` di worker; tidak memasang apa pun | 0; 1 gagal; 2 nama tak dikenal; 4 worker sibuk atau off |
| `sidekick health settings <worker>` (catatan build; R75, PRD K23) | membuka panel Software Update di Pengaturan Sistem pada layar worker, lewat ssh (cara yang teruji di TRD T-29). Tidak mencetak apa pun dan tidak mengubah setelan. Worker yang sedang memegang job tidak ditolak | 0; 1 gagal membuka; 2 nama tak dikenal; 4 worker off atau terkunci |
| `sidekick stats [<worker>] [--json]` | §9.5 | 0; 2 nama tak dikenal |
| `sidekick app push <worker>` (U57, PRD K23) | menyalin bundel app yang terpasang di host ke worker; bundel lama disimpan di sampingnya sebagai `Sidekick.app.old`, satu generasi saja (ditimpa pada `app push` berikutnya). Catatan build (`[USUL]`, TRD U57): kalau app sedang jalan di worker, ia ditutup lalu dibuka lagi dengan bundel baru; semua slot worker dipegang selama menyalin. Catatan build 03-12: sebelum menutup app ia menaruh penanda `~/.sidekick/push` (§9.6), supaya penutupan itu tidak melepas `disablesleep`; app yang tidak kembali jalan dalam 10 dtk → `awake off` dari bundel baru | 0; 1 gagal, atau tidak ada app terpasang di host; 2 nama tak dikenal; 4 worker sibuk, terkunci, atau off |
| `sidekick awake [--json]` (U77, PRD K25) | di worker: menentukan nilai `disablesleep` yang dimaui, menerapkannya sekali, dan mencetak isi `awake.json` (§9.6). Tanpa `worker.disableSleep` `true` di config (bawaan mati, PRD K27; sejak 1.3.1 bawaannya menyala, §10.1): `disabled`, tanpa sudo | 0, termasuk `no-rule`, `disabled`, `stale`, dan `battery`; 1 `failed`; 2 salah pakai atau peran host |
| `sidekick awake off` | melepas: `disablesleep 0` kalau setelan otomatis dan aturan ada; `reason` `quit`. Dengan setelan mati (bawaan di 1.3.0, PRD K27; sejak 1.3.1 pilihan pengguna, §10.1) tidak mengubah apa pun. Dengan penanda `app push` yang masih muda (§9.6): nilai tidak diubah, `reason` `push` | 0; 1 `failed` |
| `sidekick awake rule` | mencetak satu baris aturan sudo untuk akun itu (§9.8); tidak memasang apa pun | 0; 2 id akun tidak terbaca |
- Peran: `quota` untuk semua peran (seperti `usage`, `cli/sidekick:1676`). `health`, `stats`, `app push` hanya host.
  `awake` hanya worker; itu perintah pertama yang ditolak di host. Catatan build: `awake rule` jalan di peran apa
  pun, karena hanya mencetak.
- `sidekick switch <worker> off` (§4) menambah satu ssh sekali coba untuk menulis `switch.json` di worker (U77),
  dilepas ke latar supaya perintahnya tidak menunggu worker yang tak terjangkau.
  Gagal tidak mengubah kode keluar atau teksnya: worker yang tak terjangkau melepas sendiri sesudah 10 menit.
- Kontrak yang BERUBAH dari §4 dan §6.6 (PRD K20, K21, K22; cara kerjanya U71–U73 di TRD §15.3):
  | Perintah | v1.2 | v1.3 |
  |---|---|---|
  | `sidekick run …` saat semua slot kandidat terisi | jalan di host, `pick` `all-busy` | menunggu giliran, lalu jalan di worker. Kode keluar baru 4 = batas tunggu lewat, perintah tidak dijalankan |
  | `sidekick run …` saat semua kandidat mati | jalan di host, `pick` `all-off` | sama, juga kalau itu terjadi selagi antre |
  | `sidekick claim <worker> …` saat semua slot terisi | exit 1 seketika | tidak berubah (K21): exit 1 seketika, tanpa tiket. Yang berubah hanya kapan worker penuh: sesudah `maxJobs` job, bawaan 2. Juga exit 1 kalau slot yang kosong sedang ditunggu job antre yang lebih tua (K22) |
  | `sidekick claim <worker> … --wait` (baru, K21) | | menunggu giliran, lalu mencetak id. Exit 1 = batas tunggu lewat, worker mati, atau pid pemilik mati |
  | `sidekick claim <worker> … --exclusive` (baru; dipakai `clean` dan `parity`) | | mengambil semua slot worker itu kalau semuanya kosong dan tidak ada job antre untuknya; selain itu exit 1 seketika |

  `claim host` dan `release` tidak berubah. `queue.waitMinutes` 0 dan `maxJobs` 1 = kontrak v1.2 seutuhnya; dengan
  `queue.waitMinutes` 0, `claim --wait` tidak menunggu.
  Antrean tidak punya perintah sendiri: isinya dibaca dari `status --json`.
- Kode 4 memakai arti yang sama dengan §7.6: tidak dijalankan, bukan gagal. `run` meneruskan kode keluar perintahnya
  (§4), jadi perintah yang sendiri keluar 4 tidak terbedakan dari batas tunggu lewat lewat kode saja; pembedanya
  `status` `expired` di `jobs.jsonl` dan teks di stderr. Kode 2 dan 3 sudah punya sifat yang sama sejak v0.1.
- `doctor` tidak berubah: CLI yang belum login dan worker tanpa app bukan prasyarat yang gagal. Tidak ada alat MCP
  baru; deskripsi alat `run` dan teks `usage` yang menjanjikan jatuh ke host diubah (`cli/sidekick:1602`, `21`).
- Env hanya untuk tes: `SIDEKICK_QUOTA_API_CODEX`, `SIDEKICK_QUOTA_API_CLAUDE`, `SIDEKICK_QUOTA_API_OPENROUTER`
  (alamat dasar pengganti), `SIDEKICK_SUHU` (jalur pembaca suhu), `SIDEKICK_AWAKE_RULE` (jalur berkas aturan tidur
  worker), `SIDEKICK_QUEUE_POLL` (jeda cek antrean dalam
  detik, supaya tes tidak menunggu 2 dan 30 detik), `SIDEKICK_APP` dan `SIDEKICK_APP_REMOTE` (bundel sumber dan
  folder tujuan `app push`; catatan build), `SIDEKICK_CLOCK` yang sudah ada.

Pesan Telegram baru (isi; kata finalnya DBD D-31), lewat kotak keluar yang ada (§6.10), kelas `fail`:
- Kuota hampir habis (R88): mesin, sumber, jendela, persen sisa, waktu reset. Satu pesan per jendela per reset.
- Batas tunggu lewat (R86): label atau perintah, worker yang ditunggu, lama menunggu. Satu pesan per job, lewat
  jalur job gagal yang ada (`cli/sidekick:1167`); job `--quiet` ikut terkirim, karena job gagal memang selalu
  dikirim (`cli/sidekick:1218`).
- Tidur worker dilepas karena baterai (R90): worker dan persen baterai. Satu pesan per kejadian, lewat kunci butir
  `battery` yang ada; tidak dijamin terkirim (TRD §15.6).
- Tidur dimatikan di luar Sidekick (R90, `[USUL]` U79): worker. Satu pesan selama keadaannya sama. Kata final
  keduanya: DBD D-36.

### 9.8 Sumber luar dan Keychain (melengkapi §6.8 dan §6.9)
| Sumber | Akses | Dipakai untuk |
|---|---|---|
| `~/.codex/auth.json`: `auth_mode`, `tokens.access_token`, `tokens.account_id` | baca | sumber `codex` |
| `~/.claude/.credentials.json`: `claudeAiOauth.accessToken`, `.expiresAt` | baca | sumber `claude`. Dengan `quota.claudeConfigDir`: berkas bernama sama di folder itu |
| Keychain, layanan `Claude Code-credentials` (JSON yang sama) | cek ada: `security find-generic-password -s` tanpa `-w`; baca isi dengan `-w`, hanya sesudah `quota.keychain` | sumber `claude`. Dengan `quota.claudeConfigDir`: layanan `Claude Code-credentials-<8 hex>` (§9.1) |
| `GET https://chatgpt.com/backend-api/wham/usage` | header TRD §15.2 butir 1 | sumber `codex` |
| `GET https://api.anthropic.com/api/oauth/usage` | header TRD §15.2 butir 2 | sumber `claude` |
| `/usr/local/sbin/sidekick-suhu` di worker | `sudo -n`, tanpa argumen | `thermal` |
| `pmset -g` dan `pmset -g batt` di worker | baca, tanpa sudo | `sleepDisabled`, pengaman baterai (R90) |
| `/usr/bin/pmset -a disablesleep 0` dan `… 1` di worker | `sudo -n`, dua argv persis; hanya dari `sidekick awake` di worker itu | R89 |
| K33 (v1.3.6). `ioreg -r -k AppleClamshellState -d1` di worker | baca, tanpa sudo; hanya dari `sidekick awake` | keadaan lid (R122) |
| K33 (v1.3.6). `pmset sleepnow` di worker | tanpa sudo; hanya dari `sidekick awake`, satu kali per job terakhir yang selesai di baterai dengan lid tertutup (§11.3). K34: satu kali per pelepasan `disablesleep` dari 1 ke 0 di baterai dengan lid tertutup, apa pun sebabnya | R122 |
Sidekick tidak pernah menulis ke sumber kuota di atas, tidak membaca `refresh_token`, `id_token`, atau `OPENAI_API_KEY`, dan
tidak membaca DB 9router untuk kuota. Keychain milik Sidekick (§6.9) menambah satu akun kalau pengguna mengisinya:
layanan `io.github.sidekick`, akun `openrouter-api-key` (U49, PRD K23). Butir Keychain Claude Code untuk folder
config bukan bawaan bernama `Claude Code-credentials-<8 hex>` (TRD T-24). Butir seperti itu hanya dicari kalau
`quota.claudeConfigDir` diisi (U80), dan hanya untuk folder yang ditunjuk; Sidekick tidak menyisir Keychain. PRD
Q45 dijawab lewat K26: di mesin pemilik sumber `claude` dimatikan dan kunci itu tidak dipakai.

Yang dipasang tombol Aktifkan pembacaan suhu di worker (sama dengan skrip RENCANA): `/usr/local/sbin/sidekick-suhu`
(milik root, mode 755) dan `/etc/sudoers.d/sidekick-suhu` (mode 440). Mundur: `sudo rm` kedua berkas itu.
Catatan build 03-12 (TRD `[USUL]` U65, §15.7 butir 11): sebelum menulis, kedua pemasang (suhu dan aturan tidur)
menolak dengan exit 5, tanpa memasang apa pun, kalau jalur yang mereka tulisi sudah ada tetapi bukan milik root atau
bisa ditulis grup atau akun lain. Exit lain pemasang aturan tidur menurut kode: 3 baris aturan tidak cocok pola, 4
uji `sudo -n` sesudah pasang gagal (berkasnya dihapus lagi).

Yang dipasang tombol aturan tidur worker (R91, PRD K25): satu berkas, `/etc/sudoers.d/sidekick-awake` (milik root,
mode 440), berisi satu baris yang dicetak `sidekick awake rule`:
`#<uid> ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep 0, /usr/bin/pmset -a disablesleep 1`. Tidak ada skrip
dan tidak ada daemon. Akun ditulis sebagai id angka, bukan nama (TRD §15.4 butir 12). Mundur: `sudo rm` berkas itu,
lalu `sudo pmset -a disablesleep 0` kalau nilainya masih 1.

## 10. Perubahan 1.3.1, 1.3.2, dan v1.3.3
§10.1 = kontrak yang sudah dirilis (kode pada `d12986d`) dan mengganti butir §9 yang disebut. §10.2 sampai §10.6 =
rancangan untuk v1.3.3 (PRD K28; cara kerjanya TRD §16.3), belum ada kodenya. Contoh JSON = contoh bentuk.
PRD Q46–Q55 dijawab pemilik 04-12 (PRD K29): butir di bawah yang dulu menunggu jawaban itu kini bertanda K29.

### 10.1 Yang berubah di 1.3.1 dan 1.3.2
- `worker.disableSleep` (§9.1): bawaan `true` sejak 1.3.1; kunci yang tidak ada = `true`; hanya `false` tertulis
  yang mematikan. App menulis nilai pilihan pengguna apa adanya, `true` maupun `false`. Ini mengganti bawaan
  `false` (PRD K27) dan kalimat app hanya menulis kunci itu saat `true`.
- `sidekick awake` (§9.7): `reason` `disabled` hanya saat kunci itu `false`. Tanpa kunci dan tanpa aturan R91:
  `no-rule`, tanpa sudo.
- `warn[]` (§9.4): `sleepDisabled` masuk hanya kalau `sleepDisabled` true dan `sleepAuto` false (1.3.2). Field
  `sleepDisabled` dan `sleepAuto` sendiri tidak berubah. Ini mengganti kalimat selama aktif di §9.4.
- `sidekick usage` (§6.6): tanpa `--json` mencetak tabel, satu baris per provider dan model, urut menurut jumlah
  permintaan: `PROVIDER`, `MODEL`, `REQUESTS`, `INPUT`, `CACHED`, `OUTPUT` (token dalam k atau M), lalu satu baris
  `total`. `--json` tidak berubah. Kode keluar tidak berubah.
- `sidekick app push` (§9.7): menutup app worker, menunggu PID lama hilang (paling lama 15 dtk), membuka app, lalu
  menunggu PID baru (paling lama 10 dtk). Ini mengganti jeda tetap 2 dtk. Keluaran dan kode keluar tidak berubah.
- Folder kerja job di worker (TRD §3): `~/.sidekick/work/<nama>-<hash8>` untuk slot pertama dan
  `~/.sidekick/work/<nama>-<hash8>-<k>` untuk slot ke-k. Bukan kontrak untuk pemanggil; dicatat karena menentukan
  apa yang tertinggal di worker sesudah `pull-failed`. Sejak K31 (v1.3.5) hanya `pull-failed` yang meninggalkan
  folder itu; kirim gagal dan run terputus tidak lagi (§11.4).

### 10.2 `config.json`, kunci baru v1.3.3 (semua opsional, `version` tetap 1)
| Kunci | Tipe | Bawaan | Kebutuhan | Status |
|---|---|---|---|---|
| `update.auto` | bool | `true` | R93, R95 | pengecekan otomatis sekali sehari. Mati = `watch` dan app tidak memeriksa sendiri; butir menu dan `update --check` tetap jalan. Bawaan `true` disetujui pemilik (PRD Q53, K29). Dibaca di tiap mesin dari config mesin itu |
| `update.syncWorkers` | bool | `true` | R99 | disetujui pemilik (PRD Q50, K29; sebelum itu `[USUL]`). Menyala = host menyalin bundelnya ke tiap worker yang app-nya lebih tua, juga sesudah host dipasang dengan tangan. Mati = host tidak pernah menjalankan `app push` sendiri. Hanya di config host |
App 1.3.2 mempertahankan kunci tingkat atas yang tidak ia kenal saat menyimpan Pengaturan
(`app/Sources/Model.swift:403`–`411`, dibaca pada `d12986d`), jadi `update` tidak hilang di mesin yang app-nya
belum diperbarui.

### 10.3 Keluaran `sidekick update --check --json` dan `state/update.json`
```json
{"checkedAt":"2026-12-04T09:00:00+08:00","okAt":"2026-12-04T09:00:00+08:00","error":null,
 "current":"1.3.2","cli":"1.3.2","latest":"1.3.3","available":true,
 "publishedAt":"2026-12-05T02:00:00Z","url":"https://github.com/<pemilik>/<repo>/releases/tag/v1.3.3",
 "notes":"…","blocked":null,"devCli":false}
```
- `current`: versi bundel di `/Applications/Sidekick.app`, yaitu yang akan diganti; tanpa bundel itu, versi CLI
  yang menjawab. `cli`: versi CLI yang menjawab. Keduanya bisa berbeda di mesin yang CLI-nya dari repo.
- `latest`: `tag_name` tanpa awalan `v`, sesudah lulus validasi bentuk; null kalau belum pernah berhasil.
- `available`: `latest` lebih baru dari `current`, dibandingkan angka per angka.
- `notes`: `body` rilis sebagai teks, dipotong 2000 karakter. `url`: halaman rilis itu.
- `error`: null, atau `timeout`, `network`, `http <kode>`, `shape`. Saat `error`, field lain tetap berisi nilai
  `okAt` (pola §9.2).
- `blocked`: null, atau sebab `sidekick update` akan menolak di mesin itu: `git` (CLI dari repo), `not-writable`,
  `no-app`. Dengan itu app bisa menulis sebabnya tanpa mencoba memasang. K29 (PRD Q55): mesin tanpa tukar satu
  langkah tidak ditolak, jadi tidak ada sebab untuk itu. Job yang sedang jalan juga bukan sebab: pemasangan
  menunggu (§10.5).
- `devCli` (K29, PRD Q47; nama field rancangan penyusun): true kalau CLI di PATH atau CLI yang dipakai `watch` di
  mesin itu berasal dari repo git (TRD U88). App memakainya untuk kalimat bahwa CLI itu tidak ikut diperbarui;
  tombol pasang tetap ada.
- Berkas ditulis utuh lalu `mv`. Tidak memuat token: pengecekan tidak memakainya.

### 10.4 Berkas state baru
| Berkas | Isi |
|---|---|
| `state/update.json` | §10.3; di tiap mesin |
| `state/update/<versi>/` | zip, `SHA256SUMS`, dan bundel yang dibuka selama pemasangan; mode 700; dihapus sesudah berhasil maupun gagal |
| `state/update/sync.json` (host) | `{"ts","target":"1.3.3","workers":[{"name","app","state","reason","since"}]}`. `target` = versi bundel terpasang di host. `state`: `same`, `newer`, `pushed`, `pending`, `failed`. `reason` untuk `pending`: `busy`, `locked`, `off`; `since` = jam pertama tertunda. Dibaca kartu worker. K29 (PRD Q49): `pending` ber-`reason` `locked` atau `off` tidak menahan pesan R104 (TRD U89) |
| `state/update/told` (host) | versi terakhir yang sudah diberitahukan lewat Telegram (R104) |
| `~/Library/Logs/Sidekick/update.log` | keluaran tahap tukar dan buka ulang, yang jalan terlepas dari app |
| `/Applications/Sidekick.app.old` | bundel sebelum pembaruan terakhir, satu generasi; berkas yang sama yang ditulis `app push` di worker |
Pembaruan tidak masuk `board.json` dan tidak disajikan di web. `app push` yang dijalankan penyelarasan tercatat di
`jobs.jsonl` seperti `app push` biasa (label `sidekick: app push`).

### 10.5 Kontrak CLI tambahan
| Perintah | Keluaran | Kode keluar |
|---|---|---|
| `sidekick update --check [--json]` (R101) | satu baris versi sekarang dan terbaru, atau §10.3. Selalu mengirim satu permintaan | 0 sudah terbaru; 10 ada pembaruan; 1 gagal memeriksa; 2 salah pakai |
| `sidekick update --check --auto` | sama, tetapi tidak mengirim permintaan kalau `update.auto` mati atau pengecekan terakhir lebih muda dari 24 jam (1 jam sesudah gagal): isi berkas. Dipakai `watch` dan app | sama |
| `sidekick update [--force]` (R101) | memeriksa, lalu memasang rilis terbaru ke `/Applications/Sidekick.app`, lalu di host satu putaran `update sync`. Satu baris per tahap. K29 (PRD Q52): selama ada job `run` yang berjalan atau antre di mesin itu, ia menunggu dan menulis sebabnya; `--force` tidak menunggu (TRD U90). K29 (PRD Q55): tukar satu langkah, atau dua pemindahan kalau itu tidak tersedia; jalan yang dipakai ditulis di keluaran | 0 terpasang, atau sudah terbaru; 1 gagal (unduhan, sha256, periksa bundel, tukar, atau app tidak kembali jalan; app lama utuh atau dikembalikan); 2 salah pakai; 4 tidak dijalankan: CLI dari repo git, tujuan tidak bisa ditulis, atau tidak ada app terpasang; 130 diputus selagi menunggu (pola antre, `cli/sidekick:244`), bundel tidak berubah |
| `sidekick update sync [--json]` (R99) | satu baris per worker, atau isi `sync.json` | 0, termasuk saat ada yang tertunda; 1 ada `app push` yang gagal; 2 salah pakai atau peran worker |
- Peran: `update --check` untuk semua peran; `update sync` hanya host; `update` (pasang) di host dan di worker.
  K29 (PRD Q54): di worker hanya dari Terminal; app worker tidak memanggilnya.
- `update sync` (K29, PRD Q50): `watch` dan `sidekick update` menjalankannya hanya kalau `update.syncWorkers` tidak
  `false`; diketik sendiri ia selalu jalan (rancangan penyusun; K29 hanya menyebut bisa dimatikan).
- Kode 10 dipilih K28; di `cli/sidekick` pada `d12986d` tidak ditemukan perintah yang keluar dengan kode itu (dicari
  `die`, `exit`, dan `return` berangka 10; `run` tetap meneruskan kode perintahnya). Kode 4 memakai arti §7.6:
  tidak dijalankan, bukan gagal.
- Kontrak yang BERUBAH: `app push` sekarang juga dijalankan tanpa klik, oleh `update sync` (PRD K28 mengganti
  bagian K23). Perintahnya sendiri tidak berubah.
- Env hanya untuk tes: `SIDEKICK_UPDATE_API` (URL penuh pengganti untuk permintaan rilis), `SIDEKICK_UPDATE_DL` (alamat dasar
  unduhan pengganti), dan `SIDEKICK_APP` yang sudah ada (bundel tujuan). K29 (PRD Q48): selama `SIDEKICK_UPDATE_API`
  terpasang, rilis ber-`prerelease` true tidak diabaikan; host kedua alamat pengganti tetap harus ada di daftar izin
  (§10.6).

Pesan Telegram baru, lewat kotak keluar yang ada (§6.10), kelas `info`:
- Versi baru terpasang di semua mesin (R104): versi dan nama mesin. Satu pesan per versi. K29 (PRD Q49): dikirim
  saat host dan semua worker yang sedang menyala selaras; worker yang tertinggal disebut namanya di pesan itu, dan
  tidak ada pesan kedua saat ia menyusul. Kata final: DBD D-37.

### 10.6 Sumber luar (melengkapi §9.8)
| Sumber | Akses | Dipakai untuk |
|---|---|---|
| `GET https://api.github.com/repos/<pemilik>/<repo>/releases/latest` | tanpa token; yang dibaca `tag_name`, `draft`, `prerelease`, `published_at`, `html_url`, `body`, dan `digest` aset zip | pengecekan |
| `https://github.com/<pemilik>/<repo>/releases/download/v<versi>/Sidekick-<versi>.zip` dan `…/SHA256SUMS` | GET; dijawab 302 ke host aset (TRD §16.2 butir 3) | pemasangan |
Daftar host yang diizinkan (K29, PRD Q46): `api.github.com`, `github.com`, `release-assets.githubusercontent.com`,
`objects.githubusercontent.com`. Hanya `https`, dan pengalihan hanya diikuti ke daftar itu.
Nama aset `Sidekick-<versi>.zip` dan `SHA256SUMS`, serta bentuk baris `<64 hex>  <nama>`, sekarang kontrak dengan
versi yang sudah terpasang di mesin pengguna: `tools/release.sh` yang mengubahnya mematahkan pembaru di versi lama.
Begitu juga tag berbentuk `v<angka>.<angka>.<angka>` dan pengenal bundel `io.github.sidekick`. Dmg tidak dipakai
pembaru.

### 10.7 Warna kuota (PRD K30): tidak ada kontrak yang berubah
- Tidak ada kunci config, field, berkas state, perintah, atau pesan baru. `quota.json` dan bagian `quota` di
  `board.json` (§9.2) tetap; app dan halaman web menghitung warna dari `windows[].usedPct` yang sudah ada.
- `quota.lowPct` (§9.1) tetap satu ambang untuk tanda di tampilan dan pesan Telegram. Warna pita tidak memakainya:
  ambangnya tetap di kode, sisa di atas 70, 30 sampai 70, dan di bawah 30 (TRD U91).
- Halaman web tetap satu berkas (`cli/web/index.html`); yang bertambah dua variabel warna dan kelas di sel jendela
  (TRD U92). Server web dan `board.json` publik tidak berubah.

## 11. Perubahan 1.3.3, 1.3.4, dan v1.3.5
§11.1 = kontrak yang sudah dirilis (kode pada `a4b5500`). §11.2 sampai §11.6 = rancangan v1.3.5 (PRD K31; cara
kerjanya TRD §18.3), belum ada kodenya. Nama field dan kunci baru rancangan penyusun, kecuali yang disebut K31.
PRD K32 (05-12) menjawab Q58 sampai Q65 dengan usulnya (keputusan maintainer atas izin umum pemilik, bukan
jawaban pemilik per butir); kontrak yang berubah karenanya bertanda K32.

### 11.1 Yang dirilis di 1.3.3 dan 1.3.4
- §10.2 sampai §10.6 dibangun di 1.3.3. Selisihnya dengan rancangan tidak dibandingkan penyusun butir demi butir.
- `sidekick find-vpn <nama> [<ip atau nama>]` (1.3.4, PRD R109): argumen kedua, kalau diberi, dipakai tanpa
  membaca worker (gunanya saat semua jalur mati); yang bukan angka dan titik diterjemahkan lewat `tailscale ip -4`. Alamat yang ditulis ke `~/.ssh/config` hanya
  yang berbentuk empat kelompok angka. Host yang HostName-nya sudah alamat itu dipakai apa adanya; kalau tidak
  ada, ditambah `Host <nama>-vpn` dengan `User`, `IdentityFile`, dan `IdentitiesOnly` dari alias LAN, sesudah
  cadangan `~/.ssh/config.bak-sidekick`. Alias itu dicoba dengan ssh, lalu `workers[].vpn` disimpan lewat
  `config set`. Keluaran: nama alias. Kode keluar: 0 tersimpan atau sudah ada dan menjawab; 1 tidak terjangkau,
  tanpa alamat Tailscale, Host bernama sama beralamat lain, alias tidak menjawab, atau berkas tidak bisa
  dicadangkan, ditulis, atau disimpan; 2 worker tidak dikenal.
  Ini melengkapi baris `find-vpn` di §4.
- `sidekick doctor` (1.3.4, PRD R110): tiga macam baris. `ok`, `FAIL`, dan `warn`. `warn` lulus: teks
  `warn  <target> <cek>` diikuti `fix:`; di `--json` `{"target","check","ok":true,"fix":"…","warn":true}`.
  Kode keluar 0 kalau tidak ada `FAIL`. Baris `warn` yang ada: `vpn path` (worker tanpa `workers[].vpn`) dan
  `vpn path <alias>` (alias vpn tidak menjawab selagi jalur lain hidup).
- `pick` di `jobs.jsonl` (§3): kode juga menulis `sync-failed` (kirim ke worker gagal, job jalan di host),
  `claim` (job luar), dan `local` (`run` di peran worker). Ketiganya sudah ada sebelum 1.3.4 dan belum tercatat
  di §3.

### 11.2 `config.json`, kunci baru v1.3.5 (opsional, `version` tetap 1)
| Kunci | Tipe | Bawaan | Kebutuhan | Status |
|---|---|---|---|---|
| `run.vpnMaxMB` | int 0–102400 | 50 | R114 | ambang K31; nama kunci usulan penyusun (diminta K31). `run` lewat jalur `vpn` hanya dikirim kalau ukuran kiriman di bawah nilai ini. 1 MB = 1 048 576 byte. 0 = tanpa batas (perilaku 1.3.4). K32: 0 hanya mematikan batas ukuran; batas waktu kirim 120 dtk (§11.4) tetap berlaku, kecuali PRD Q66 dijawab dengan usulnya. Hanya di config host. Nilai lain ditolak `config set` dengan kode 2 |
| `run.minDiskGB` | int 0–1000 | 15 | U148 | usulan 27-12, ditinjau lewat PR. Worker dengan sisa disk di bawah nilai ini tidak menerima job; tanpa worker lain, atau yang lain sibuk dan `queue.waitMinutes` 0, `run` keluar 4 dan tercatat `rejected`. 0 = tanpa batas. Hanya di config host |

App 1.3.4 mempertahankan kunci tingkat atas yang tidak ia kenal saat menyimpan Pengaturan (§10.2), jadi `run`
tidak hilang di mesin yang app-nya belum diperbarui.

### 11.3 Tidur worker: `awake.json`, dokumen kesehatan, dan `status --json`
- `~/.sidekick/awake.json` (§9.6), nilai `reason` baru:
  - `job`: memakai baterai dan ada job berjalan di worker itu; `want` 1.
  - `on-battery`: memakai baterai tanpa job; `want` 0. Tidur seperti biasa.
  - `on` sekarang berarti saklar menyala dan tersambung listrik (sebelum K31: saklar menyala saja).
  - `battery` tidak berubah: di bawah 20% tanpa charger, juga selagi ada job; pelepasan di siklus kedua.
  - Urutan pemeriksaan: `disabled`, `no-rule`, `push`, `quit`, `stale`, `off`, `battery`, `on`, `job`,
    `on-battery`.
  - Dua field baru, diisi di semua cabang, juga `disabled` dan `no-rule` (TRD U95 memakainya tanpa aturan R91):
    `ac` (true tersambung listrik, false memakai baterai, null tidak terbaca) dan `jobs` (jumlah job di
    `running.json` yang masih muda; 0 kalau berkas itu tua atau tidak ada). Field lain tidak berubah.
- `~/.sidekick/running.json` (§6.2): sekarang juga ditulis ulang host tiap siklus status, lewat ssh yang sama
  dengan `switch.json`. `awake` menganggap daftar job kosong kalau berkas itu lebih tua dari 10 menit.
- Dokumen kesehatan (§9.4) menambah `sleepReason`: `reason` dari `awake.json` worker kalau berkas itu lebih muda
  dari 10 menit, selain itu null. `sleepAuto` true untuk `on`, `push`, dan `job`. Untuk worker `off` dan `locked`
  nilainya nilai pembacaan terakhir, seperti field lain. `warn[]` tidak mendapat butir baru.
- `status --json` → `workers[].awake` (§9.3) tidak berubah bentuk; `reason` membawa nilai baru.
- Telegram: tidak ada pesan baru. Kunci `<worker>:health:battery` tetap hanya untuk `reason` `battery`.
  K32 (PRD Q59): tetap tidak ada pesan atau kunci baru, tetapi pesan kunci `<worker>:off` mendapat baris kedua
  kalau `sleepReason` worker itu `on-battery`. Kata kerja penyusun (kata final DBD D-39g). EN:
  `Last seen on battery with no job, so it may be asleep.` ID:
  `Terakhir terlihat pakai baterai tanpa job, mungkin sedang tidur.` Baris pertama tidak berubah.
  K32 (PRD Q63): kunci `<worker>:ssd` tidak dipasang selama `path` worker itu `vpn`, jadi pesan SSD terputus
  tidak terkirim di jalur itu. Field `ssd` di `status --json` tidak berubah.
- Campuran versi: host 1.3.4 tidak mengenal `job` dan menulis `sleepAuto` false untuknya.
- K33 (v1.3.6, PRD R122; TRD U109): bentuk dan nilai di atas tidak berubah. Pada siklus `awake` yang `reason`-nya
  `on-battery` sesudah `job`, dengan lid tertutup, `awake.json` ditulis seperti biasa (`reason` `on-battery`,
  `want` 0), lalu `awake` memanggil `pmset sleepnow` satu kali. Tidak ada nilai `reason`, field, pesan, atau kunci
  baru; host membaca worker itu seperti worker `on-battery` lain, dan sesudah ia tidur seperti worker tak
  terjangkau (kunci `<worker>:off`).
- K34 (PRD Q67 dijawab; TRD U109): syaratnya bukan lagi urutan `reason`, melainkan nilai. Siklus `awake` yang
  membaca `SleepDisabled` 1, menerapkan 0, dan mendapati `ac` false serta lid tertutup memanggil `pmset sleepnow`
  satu kali sesudah `awake.json` ditulis. `reason` di berkas itu alasan siklus tersebut: `on-battery`, `battery`,
  `stale`, `off`, atau `quit`. `ac` true atau null, lid terbuka, `failed`, dan `push` → tidak dipanggil. Bentuk
  `awake.json`, dokumen kesehatan, dan `status --json` tetap; tidak ada nilai, field, pesan, atau kunci baru.

### 11.4 `run` lewat jalur `vpn` dan folder kerja
- `jobs.jsonl` `pick` (§3) menambah `vpn-large`: kandidat yang terpilih berjalur `vpn` dan ukuran kiriman tidak di
  bawah `run.vpnMaxMB`; job jalan di host dengan `fallback` true. Kandidat lain yang bukan `vpn` tidak dicoba
  (bawaan aman PRD Q64; dengan usulnya: dicoba dulu). Kalau PRD Q62 dijawab dengan usulnya: juga `vpn-slow`.
  K32 MENGGANTI dua kalimat terakhir ini. Kandidat lain yang bukan `vpn` dicoba dulu dengan aturan pilih yang
  ada, dan `vpn-large` baru ditulis kalau tidak ada yang tersisa (Q64; TRD U106); dengan `--on` kandidatnya satu
  (Q60). `pick` juga menambah `vpn-slow`: kiriman lewat `vpn` dihentikan batas waktu 120 dtk, job jalan di host
  dengan `fallback` true (Q62; TRD U105).
- Pesan satu baris di stderr, kata kerja penyusun:
  `sidekick: <n> MB to send over vpn (limit <m> MB, run.vpnMaxMB), running on this Mac`. Ukuran tidak terbaca:
  `sidekick: cannot measure the folder for vpn, running on this Mac`, dengan `pick` yang sama.
  K32, untuk `vpn-slow`, kata kerja penyusun:
  `sidekick: sending over vpn took more than 120 s, running on this Mac`.
- Kode keluar `run` tidak berubah: kode perintahnya sendiri, 2 salah pakai, 3 di luar `dataRoot`, 4 batas antre
  lewat, 130 diputus. `vpn-large` bukan kegagalan.
- Folder kerja (§10.1), sesudah K31:

  | Akhir run | Folder kerja di worker | `status` di `jobs.jsonl` |
  |---|---|---|
  | selesai, hasil tertarik | dihapus seperti sekarang (nama di `syncExclude` ditinggal) | `ok` atau `failed` |
  | kirim gagal | dihapus seluruhnya; job jalan di host | job host; `pick` `sync-failed` |
  | diputus di host (INT, TERM, HUP) selagi job jalan | proses job dihentikan, hasil sebagian ditarik (PRD Q65), lalu dihapus seluruhnya | `interrupted` |
  | ssh putus, hasil tertarik | dihapus seluruhnya | `interrupted` |
  | hasil belum tertarik | DISIMPAN, dengan pesan letaknya | `pull-failed`, atau `interrupted` kalau ssh juga putus |
  | worker tak terjangkau saat folder tanpa hasil harus dihapus | dihapus pada kontak berikut (§11.5) | menurut baris di atas |

  Dihapus seluruhnya = bawaan aman PRD Q61 (kata K31 apa adanya); dengan usul Q61 nama di `syncExclude`
  ditinggal, seperti sesudah job selesai. K32 (Q61): usul itu yang berlaku. Di tabel ini dihapus seluruhnya
  dibaca: dihapus seperti baris pertama, nama di `syncExclude` ditinggal; folder yang hanya berisi nama itu tetap
  ada. K32 (Q62) menambah satu akhir run: kiriman lewat `vpn` dihentikan batas waktu → dihapus dengan cara yang
  sama; job host, `pick` `vpn-slow`.

### 11.5 Berkas state baru (host)
| Berkas | Isi |
|---|---|
| `state/path/<worker>` | jalur terakhir yang menjawab (`cable`, `lan`, atau `vpn`) dan jamnya. Ditulis tiap pencarian jalur yang berhasil; dibaca perintah yang tidak mengukur sendiri (TRD U100) |
| `state/cleanup/<worker>` | satu baris per folder kerja yang belum sempat dihapus. Hanya baris berbentuk `.sidekick/work/<nama>` dengan huruf, angka, titik, garis bawah, dan tanda hubung yang dijalankan; baris lain dibuang. Dikosongkan sesudah berhasil. K32 (Q61): yang dijalankan atas tiap baris adalah pembersihan §11.4 (nama di `syncExclude` ditinggal), bukan penghapusan seluruh folder |
Keduanya boleh dihapus kapan saja. Tidak masuk `board.json`.

### 11.6 Kontrak CLI yang berubah
| Perintah | Yang berubah | Kode keluar |
|---|---|---|
| `sidekick awake [--json]` | `reason` baru `job` dan `on-battery`; field baru `ac` dan `jobs` (§11.3). K33 (v1.3.6): pada perpindahan `job` → `on-battery` dengan lid tertutup, sesudah menulis `awake.json` dan mencetak keluarannya, memanggil `pmset sleepnow` satu kali (tanpa sudo); keluaran tidak berubah. `awake off` tidak memanggilnya. K34: berlaku pada setiap pelepasan `disablesleep` dari 1 ke 0 dengan `ac` false dan lid tertutup, apa pun `reason`-nya; `awake off` sekarang juga memanggilnya dalam keadaan itu, kecuali bertanda `push` | tidak berubah: 0 termasuk dua nilai itu; 1 `failed`; 2 salah pakai atau peran host. Hasil `pmset sleepnow` tidak mengubah kode keluar |
| `sidekick health --json` | field `sleepReason` (§11.3) | tidak berubah |
| `sidekick run …` | lewat `vpn`: ukur dulu, lalu worker atau host (§11.4); pembersihan folder kerja. K32: kandidat lain yang bukan `vpn` dicoba sebelum host, dan kiriman lewat `vpn` dibatasi 120 dtk (`vpn-slow`) | tidak berubah; `vpn-slow` bukan kegagalan |
| `sidekick ssh-test <alias>` | `fix` saat nama tidak ter-resolve, kata kerja penyusun. Host ada → `(user) <hostname> does not resolve from this network; away from the LAN use the worker's Tailscale path: sidekick find-vpn <worker>`. `ssh-test` tidak membaca config, jadi `<worker>` tertulis apa adanya; `find-vpn` sendiri yang meminta alamat kalau semua jalur mati. Host tidak ada → saran menambah Host seperti sekarang. Bentuk `{"alias","ok","error","fix"}` tetap | tidak berubah: 0 tersambung, 1 gagal |
| `sidekick doctor [--json]` | baris `ssh` worker memakai aturan yang sama, dengan nama worker terisi; worker yang sudah punya `workers[].vpn` dan tetap tidak menjawab di semua jalur → `fix` menyebut worker itu mati, tidur, atau Tailscale-nya putus, tanpa saran Host. Di jalur `vpn`: baris `mount` jadi `warn`, dan alamat di `fix` baris `mount` serta `port` memakai nama atau alamat Tailscale host, bukan `.local`; tidak terbaca → `fix` menyebut mount saat worker kembali ke LAN | 0 kalau tidak ada `FAIL` (worker jauh tanpa mount tidak lagi membuat 1); 1 ada `FAIL` |
| `sidekick tools`, `health`, `quota`, `files`, `clean`, `app push`, `update sync`, `remount`, `release` | memakai `state/path/<worker>` yang masih muda; satu kegagalan sesaat diulang sekali sebelum worker dilewati | tidak berubah |
| `sidekick check`, `status`, `doctor`, `run`, `claim` | tetap mencoba urutan penuh `cable`, `lan`, `vpn`; toleransi yang sama | tidak berubah |
| `sidekick usage` | baris judul dicetak di luar perataan tabel, jadi lebar kolom mengikuti isi. `--json` tidak berubah | tidak berubah |
`fix` yang berawalan `(user)` tetap berarti butuh tangan pemilik. `state/switch/<nama>` (§2) tidak berubah
bentuk; `unreachable` baru ditulis sesudah percobaan ulang gagal.

## 12. Perubahan v1.4 (mesin di papan, papan di worker, kirim otomatis, kerja berat)
Rancangan penyusun untuk lingkup PRD K35; Q68–Q73 dijawab pemilik 07-12 lewat PRD K36, dan bagian yang
terdampak di bawah mengikuti jawaban itu. Cara kerjanya TRD §19.3. Belum ada kode (baseline `55525a4`). Semua
nama kunci, field, berkas, dan perintah di bagian ini usul penyusun, belum ditinjau pemilik. §0 tetap berlaku.
Peta kebutuhan → kontrak: U110, U111, U112 §12.2; U113 §12.2–§12.3, §12.6; U114, U115 §12.3, §12.6; U116
§12.5 (tidak ada data baru; isinya kontrak tim di luar repo); U117 §12.5; U118, U119, U120, U121 §12.1,
§12.3–§12.5; U122, U123, U124 §12.1, §12.3, §12.5.

### 12.1 `config.json`, kunci baru (semua opsional, `version` tetap 1)
| Kunci | Tipe | Bawaan | Kebutuhan | Catatan |
|---|---|---|---|---|
| `board.toWorkers` | bool | `true` | U113 | host; false = papan tidak disalin ke worker (PRD Q71) |
| `auto.patterns` | string[] | `npx hyperframes render`, `npx remotion render`, `ffmpeg`, `blender -b` (PRD K36 Q70) | U118 | subset empat pola bawaan untuk seluruh proyek; pola lain hanya lewat `auto.projects`, bukan ditebak apakah tes/render. Nama program literal tanpa wildcard, lalu kata argumen awal. `*` hanya di akhir kata argumen proyek; karakter lain: huruf, angka, titik, garis bawah, tanda hubung, titik dua, spasi. Maksimum 50 pola; ditanam saat `auto on` |
| `auto.projects` | object | `{}` | U118 | tambahan pola per direktori proyek fisik dalam `dataRoot`, termasuk tes/build/e2e (`npm test`, `npm run build`, `npx playwright test`). Kunci path mutlak valid, nilai string[] dengan aturan pola yang sama; maksimum 50 proyek. Berlaku pada proyek dan turunannya (pilih root paling dalam), bukan proyek lain. Jalankan `auto on` ulang setelah perubahan |
| `heavy.cpuPct` | int 10–3200 | 100 | U124 | 100 = satu inti penuh (PRD Q69) |
| `heavy.minutes` | int 0–1440 | 5 | U124 | 0 = mati |
| `heavy.exclude` | string[] | kosong | U124 | nama program persis, tanpa jalur |
Nilai di luar tipe atau rentang → `config set` keluar 2, berkas lama tidak disentuh (pola §8.1). Tidak ada rahasia
di kunci ini. Nyala atau matinya kirim otomatis bukan kunci config: penanda di §12.3 (PRD Q68).

### 12.2 `state/board.json` dan `board --json`, field baru (opsional; app dan halaman 1.3.x mengabaikannya)
Perubahan di §12.2 dan §12.4 bersifat ADITIF: tidak ada field lama yang berubah arti, dihapus, atau diwajibkan.
`workers[]`, `host`, `cards`, `sources`, `queue`, `usage`, dan `quota` tetap seperti §6.4 dan §9.3; `machines[]`
dan `machinesAt` baru, dan pembaca lama mengabaikan kunci yang tidak ia kenal. Objek utuh di bawah ini adalah
contoh `state/board.json` yang valid sebagai satu JSON (bukan fragmen); `sidekick board --json` mengeluarkan objek
yang sama tanpa `usage` dan `quota`:
```json
{"ts":"2026-12-07T17:06:07+08:00","lang":"id","staleDays":7,"waitMinutes":60,
 "host":{"title":"Mac mini","kind":"mini"},
 "sources":[{"name":"claude-code","ok":true,"error":null,"cards":0,"since":null}],
 "cards":[],
 "workers":[{"name":"macbook","title":"MacBook Air","kind":"laptop","switch":"on","reason":null,"path":"cable",
   "busy":true,"running":1,"maxJobs":2,"waiting":0,"up":"up"}],
 "queue":[],
 "usage":null,"quota":null,
 "machinesAt":"2026-12-07T17:06:07+08:00",
 "truncated":false,
 "machines":[
  {"name":"host","title":"Mac mini","kind":"mini","role":"host","up":"up","switch":null,"reason":null,"path":null,
   "load":3.88,"cpuPct":27,"memFreePct":50,"running":null,"maxJobs":null,"waiting":null,
   "jobs":[],"heavy":[{"name":"node","cpuPct":180,"since":"2026-12-07T16:40:00+08:00","pgid":4122}]},
  {"name":"macbook","title":"MacBook Air","kind":"laptop","role":"worker","up":"up","switch":"on","reason":null,
   "path":"cable","load":3.26,"cpuPct":10,"memFreePct":68,"running":1,"maxJobs":2,"waiting":0,
   "jobs":[{"id":"8f0c…","label":"render","cmd":"npx hyperframes render .","since":"2026-12-07T17:04:12+08:00",
     "kind":"run","auto":true}],"heavy":[]}]}
```
- Host selalu indeks 0, lalu worker menurut config. `up`, `switch`, `reason`, `path`, `running`, `maxJobs`,
  `waiting` sama artinya dengan `workers[]` (§6.4, §9.3). Angka null untuk mesin yang tidak terbaca.
- `jobs[]`: job berjalan di mesin itu dari `status --json`; `cmd` dipotong 120 huruf.
- `heavy[]`: hanya di host dan hanya dari `watch`; `board --json` yang dipanggil langsung menulis `[]`. `name`
  tanpa jalur dan tanpa argumen; `pgid` untuk membedakan kelompok.
- `truncated`: true bila kartu dipotong karena batas ukuran kiriman (TRD U113); pembaca lama mengabaikannya.
- `workers[]` dan `host` lama tetap ditulis tanpa perubahan. `status --json` berubah ADITIF: `jobs[].auto`
  opsional; job host juga boleh memuat `pid`/`pgid` opsional untuk atribusi C3 (§12.4). Field lama tetap.
- Salinan publik `state/web/board.json` (tanpa `web.login`) ikut memuat `machines[]`, termasuk `heavy`: isinya
  sekelas dengan kartu `working` yang sudah ada di sana.

### 12.3 Berkas baru
| Berkas | Di | Isi |
|---|---|---|
| `state/board-worker.json` | host | daftar izin (allowlist), bukan daftar larangan: hanya field yang disebut yang ikut. Atas: `ts, lang, staleDays, waitMinutes, host{title,kind}, sources[]{name,ok,error,cards,since}, workers[], queue[], machinesAt, machines[]`; kartu: `id, source, harness, agent, machine, title, state, since, reason, exit`; mesin: semua field §12.2 termasuk `jobs[]` dan `heavy[]`. Jadi isi pertanyaan (`ask`), aksi (`actions`, `chat`, `open`, `answered`, `stale`), kuota (`quota`), 9router (`usage`), dan field baru apa pun tetap di host sampai ditambahkan ke daftar; `readOnly:true`. Maksimum 512 kartu dan min(262144 byte, ARG_MAX/4) sesudah escaping; potong ujung urutan papan, `truncated:true`. Mesin/antrean tetap utuh; bagian wajib tak muat → gagal kirim, log. Mode 600, direktori 700, tulis utuh lalu rename; dihapus saat `board.toWorkers:false` |
| `state/board-sent/<worker>` | host | penanda waktu kiriman terakhir ke worker itu |
| `~/.sidekick/board.json` | worker | salinan tersaring, mode 600 di direktori 700; ssh status yang sama dibatasi `cap 20`, penanda sukses hanya setelah pengakuan. Dibaca app DAN web worker (statis/login), tanpa aksi; `board.toWorkers:false` mencabut pada kontak berikut untuk worker 1.3.x/1.4, termasuk salinan web 1.4 |
| `state/heavy/<pgid>` | host | identitas UID/PID/PGID, nama, epoch pertama/terakhir tinggi, CPU, hitungan sampel berturut/rendah; aturan reset/penggunaan ulang PID TRD U122 |
| `state/heavy.jsonl` | host | objek JSON per interval selesai: `name`, `since`, `until`, `seconds`, `cpuPct`, `uid`, `pid`, `pgid`; kelompok aktif dibaca dari `state/heavy/` juga. Retensi minimal 8 hari, tidak dipotong 2000 baris yang dapat menghilangkan minggu berjalan |
| `~/.sidekick/shims/<program>` | host | skrip `sh` buatan `auto on`, mode 755, pemilik akun itu; memuat pola dan jalur MUTLAK `sidekick` serta jalur MUTLAK program asli yang dicari saat itu |
| `state/logs/<id>.log` (diubah, K39 U127) | host | log job `run` (sudah ada); berhenti tumbuh di 52428800 byte, lalu baris `sidekick: log cut at 50 MB; the last 1 MB of this stream follows` + 1 MB terakhir tiap aliran saat job selesai. Retensi 30 hari tidak berubah |
| `~/.sidekick/shims/.on` | host | penanda kosong: ada = kirim otomatis menyala. Dibuat `auto on` paling akhir, dihapus `auto off` |
Semua boleh dihapus kapan saja, kecuali shim selagi foldernya masih di PATH shell yang sedang jalan (TRD §19.8).
Akibat menghapus `heavy.jsonl`: laporan mingguan kehilangan riwayatnya.

### 12.4 `jobs.jsonl`
Baris mulai menambah `auto` (bool, opsional): true untuk job dari `run --auto`. Baris tanpa field itu = false.
`pick` tidak mendapat nilai baru: job otomatis yang mulai memakai `idle-load`, `on`, `tag:<t>` atau `all-off`;
`all-busy` hanya memicu antre, kegagalan kirim/VPN tidak mulai di host. `status --json` → `jobs[]` membawa `auto`.
Dengan PRD K36 Q72: job otomatis yang menemukan semua slot terisi ANTRE seperti `run` — tiket di `state/queue/`,
`queuedAt` dan `waitMs` ditulis saat mulai, `pick` hasil pemilihan akhir (`idle-load`/`on`/`tag:<t>`), bukan
`all-busy` yang hanya alasan masuk antrean; `fallback:false`. Habis waktu → exit 4, stderr
`sidekick: queue expired`, event end `status:expired` melalui `qexpired`, TANPA event start. Antrean 0 →
langsung 4 (`sidekick: queue disabled`), tanpa event start/end karena tidak pernah antre. Program sendiri bisa
keluar 3/4: kode saja tidak membedakan. Semua worker mati/off → host `all-off`, `fallback:true`; kegagalan
kirim/VPN saat worker hidup → exit 1 tanpa mulai, BUKAN host (TRD U119). `run` manual tetap seperti sebelumnya.
T98 menambah `pid`/`pgid` opsional untuk job host di start/end dan `state/running/`, diteruskan status; field
lama tetap. Retensi job minimal 8 hari dan pasangan start untuk job yang beririsan jendela dipertahankan agar
laporan mingguan tidak kehilangan data akibat batas 2000 baris lama; data hilang/rusak dilaporkan sebagai
`skipped`/cakupan tak lengkap, bukan nol pekerjaan. Lokasi/bentuk tiket tetap `state/queue/` (R85).

### 12.5 Kontrak CLI
| Perintah | Keluaran | Kode keluar |
|---|---|---|
| `sidekick auto on` | validasi `auto.patterns`/`auto.projects`, cari jalur mutlak asli, siapkan generasi shim lalu cabut `.on` sebelum publikasi; penanda dibuat atomik paling akhir. Gagal publikasi → pulihkan shim dan biarkan C2 off (TRD U118); program tak ditemukan dilewati dengan peringatan | 0; 1 gagal tulis/publikasi atau kunci operasi sibuk; 2 bukan host atau pola tidak valid |
| `sidekick auto off` | serialkan dengan `auto on`, hapus penanda atomik; shim tetap meneruskan program asli, termasuk shell yang sudah meng-cache jalurnya. Job yang sudah mulai tidak dibatalkan | 0; 1 gagal hapus/kunci sibuk; 2 bukan host |
| `sidekick auto status [--json]` | field `enabled`, `patterns`, `projects`, `shimDir`, `onPath`, `shims` (array objek `name`,`path`,`state`); `enabled` = penanda ada; state `ok`, `missing` (program asli hilang/tak ditemukan), `stale` (shim tak cocok pola/jalur sekarang) | 0 |
| `sidekick run --auto [--label <t>] -- <perintah>` | antrean §12.4; folder di luar `dataRoot`/ber-`.sidekick-local` menjalankan program asli jalur mutlak di tempat, tanpa log. `--auto` menerima nama program, resolusi lokal dari shim; argv remote tidak memakai jalur host | kode program; 1 gagal kirim/VPN (tanpa mulai/host); 2 argumen/config; 4 antrean expired/disabled (program belum jalan). Kode 3/4 program diteruskan; bedakan stderr dan event per ID, bukan kode saja |
| `sidekick run …` | memasang `SIDEKICK_JOB=<id>` di lingkungan perintah, di host dan worker | tidak berubah |
| `sidekick board [--json]` | menambah `machines[]`, `machinesAt`, `truncated` (§12.2) | tidak berubah |
| `sidekick board answer\|resume\|close` di peran worker | tidak berubah: ditolak | 2 |
| `POST /action` `{"action":"switch","worker":"<nama>","to":"on"\|"off"}` (K37, U125) | syarat sama dengan §8.4 (sesi, CSRF, `Tailscale-User-Login`, Origin). Nama `[a-z0-9-]{1,40}`, `to` on/off, lain 400. Menjalankan `sidekick switch <nama> <to>` tanpa shell; satu baris `actions.jsonl` (`action` switch, `id` nama worker, `result` on/off/failed). Worker tak dikenal atau server di peran worker = CLI keluar 2 → 400 | 200 `{"result":"on"\|"off"}`; 400; 401; 403; 502 |
| `sidekick web url [--json]` (K38, U126) | baca-saja: `tailscale status --json` (BackendState) dan `tailscale serve status --json` (kunci `Web` yang handler `/`-nya proxy ke `http://127.0.0.1:<web.port>`), lalu GET `127.0.0.1:<port>/`. JSON `{state, url, port, command}`; `state` `ready`\|`down`\|`off`\|`notailscale`; `url` null kecuali ready/down, `:443` dibuang; `command` = `tailscale serve --bg --https=<port> http://127.0.0.1:<port>`. Teks: url saja. Tidak pernah menjalankan `tailscale serve` | 0 (JSON, semua keadaan); teks 0 ready, 1 lain; 2 tanpa `web.port` |
| `sidekick stats [--json]` | objek `week` berfield `since`, `until`, `sidekickSeconds`, `hostHeavySeconds`, `heavyOverlapSeconds`, `sharePct`, `autoJobs`, `jobs`, `runningJobs`, `skipped`; aturan interval TRD U117, bukan jumlah baris. `sharePct` = 100×sidekickSeconds/(sidekickSeconds+hostHeavySeconds), null bila penyebut nol; teks menyebut job/group-seconds dan cakupan tak lengkap | tidak berubah |
Variabel lingkungan yang dibaca shim: `SIDEKICK_AUTO` (`0` = lewati) dan `SIDEKICK_JOB` (terisi = lewati). Berkas
penanda per proyek, dibaca `run --auto`: `.sidekick-local` di folder kerja, isi diabaikan.

### 12.6 Kompatibilitas mundur
- `board.json` 1.4 dibaca app dan halaman 1.3.x tanpa perubahan; `board.json` 1.3.x dibaca app 1.4 sebagai tanpa
  `machines[]`, dan blok Mesin dirakit dari `workers[]` tanpa angka.
- Worker 1.3.x mengabaikan cache di app lama, tetapi shell-nya menerima tulis/hapus dari host 1.4. Host 1.3.x
  tidak menulis/mencabut cache: app worker 1.4 kosong bila belum ada, atau menampilkan cache lama dengan umur.
- `board.toWorkers:false`: host 1.4 mencabut cache pada kontak ssh berikut, baik worker 1.3.x maupun 1.4;
  worker offline menunggu terjangkau. Salinan web/UI 1.4 ikut dikosongkan. Downgrade host wajib membersihkan
  cache/salinan web lebih dulu bila data harus dicabut; host lama tidak menghapusnya otomatis.
- CLI 1.3.6 tidak mengenal `run --auto` dan `auto`: dengan penanda masih ada, perintah yang cocok pola gagal
  sesudah mundur, jadi `auto off` wajib sebelum mundur (IPD). Kalau terlewat, hapus `~/.sidekick/shims/.on`.
- Kunci `auto` dan `heavy` diabaikan CLI 1.3.6 dan dipertahankan app 1.3.6 saat menyimpan Pengaturan.
- `jobs.jsonl` dengan `auto` dibaca 1.3.x tanpa perubahan. Antrean job otomatis memakai `state/queue/` yang sudah
  dikenal 1.3.x; host 1.3.x tidak pernah menulis tiket dari jalur otomatis karena tidak punya jalur itu.

### 12.7 `sessions[]` di `board.json` dan `board --json` (v1.4 U128; hanya host)
Kontrak target. Contoh sintetis (potongan snapshot host):

```json
{
  "ts": "2026-12-09T14:00:00+08:00",
  "sessions": [{"profile": "default", "title": "Sesi uji", "messages": 301,
                "link": null, "since": "2026-12-09T13:59:00+08:00"}]
}
```

| Field | Tipe | Sumber dan aturan |
|---|---|---|
| `profile` | string | `default` untuk akar `~/.hermes`, nama folder untuk `profiles/*`. Discovery dinamis, tanpa daftar nama. Dedup berdasarkan realpath berkas DB, akar didahulukan. |
| `title` | string | `sessions.title`; null atau kosong menjadi `""`. Jangan isi dari nama chat. Render sebagai teks di app/web. |
| `messages` | integer | `sessions.message_count`; hanya nilai `> 300` ikut. Jumlah pesan bukan ukuran konteks model. |
| `link` | string atau null | URL asli HTTPS dengan host tepat `t.me`, tanpa userinfo atau port eksplisit, hanya jika bukti tujuan tersedia. Jangan rangkai dari `chat_id`, `thread_id`, `@handle`, atau judul saja. Proyeksi kandidat tidak membawa URL asli, jadi tanpa sumber bukti, nilainya null. Validasi sebelum render (TRD §19.9). |
| `since` | string ISO 8601 dengan offset | Aktivitas dari `sessions.last_activity_at` (REAL epoch detik, nullable), fallback `sessions.started_at` (REAL epoch detik) hanya jika null. Filter sebelum konversi atau pembulatan ke detik untuk serialisasi. |

- Syarat lain: `source='telegram'`, `ended_at IS NULL`, flag `archived` dan `hidden` masing-masing 0 (null dianggap 0).
  Aktivitas harus ada dan berada di `[NOW - 172800, NOW]`, kedua ujung inklusif. Nilai dari masa depan tidak ikut.
  Urutkan pesan terbanyak sesudah filter; jangan batasi top-20. Aturan lengkap: TRD §19.9.
- Snapshot host baru mengirim array kosong bila Hermes tidak ada atau tidak ada sesi layak. Pembaca menerima
  snapshot lama tanpa kunci. DB hilang, terkunci, rusak atau skema tak cocok hanya menghilangkan hasil sumber itu;
  papan lain tetap tersedia. Baca metadata `sessions` dari DB yang sudah ada secara read-only (`mode=ro`),
  tanpa membaca isi pesan, membuat DB, migrasi, mengubah Hermes, atau menjalankan `/new`, hapus, maupun pemadatan.
- Di web, hanya sesi login host menerima daftar lewat rute papan yang sudah ada. `state/board-worker.json`,
  `~/.sidekick/board.json`, payload SSH dan salinan web publik tidak membawa kunci `sessions` maupun nilai atau
  metadata baru fitur ini. Allow-list worker BSD §12.3 tetap; jangan menyalin nilai tersebut melalui field lain.
- Jejak: PRD K40/U128/AC109, TRD T-56 (dijalankan 09-12), AFD S24, DBD D-46, IPD T105.

### 12.8 `sidekick update back` (v1.4 U129)

- Perintah: `sidekick update back`, tanpa opsi. Undo satu langkah ke `<bundle>.old` yang ditinggalkan pemasang
  (`update`) atau pengirim app (`push app`) terakhir. `<bundle>` = app yang sedang berjalan atau `/Applications/Sidekick.app`.
- Kode keluar: 0 = undo selesai; 1 = tidak ada app, `.old` tanpa `CFBundleShortVersionString` terbaca, atau
  pemindahan gagal (app dikembalikan); 4 = tidak ada `<bundle>.old`.
- Langkah dan log (`~/Library/Logs/Sidekick/update.log`, log yang sama dengan `update`): `going back: Sidekick <kini> to <lama>`;
  buang sisa `<bundle>.new`; app sekarang → `<bundle>.new`; `<bundle>.old` → app (gagal → app lama dikembalikan, keluar 1);
  `<bundle>.new` dihapus; `now Sidekick <lama>; the newer app was removed`.
- App yang sedang jalan: `osascript -e 'quit app "Sidekick"'`, ditunggu paling lama 15 dtk, lalu `open <bundle>`.
  `open` yang menolak hanya menulis satu baris saran; perintah tetap keluar 0.
- Sisi app: tombol `Back to the old version…` di Pengaturan (hanya peran host, hanya saat `<bundle>.old` ada),
  dialog `Go back to the old Sidekick?` → `Go back`, tahap `Going back…`; keluaran dibaca dari log yang sama (A46).

### 12.9 Item login cadangan dan ikon Dock (v1.4 U130, U131)

- Item login: `SMAppService.mainApp.register()` tetap dicoba lebih dulu. Bila menolak (build ad-hoc memberi
  `Invalid argument`; galat lain diperlakukan sama), Sidekick menulis `~/Library/LaunchAgents/io.github.sidekick.login.plist`:
  `Label = io.github.sidekick.login`, `ProgramArguments = [/usr/bin/open, -a, <bundle>]`, `RunAtLoad = true`,
  tanpa `KeepAlive`. Saklar mati: `unregister()` lalu hapus berkas itu. Status saklar = `SMAppService` aktif
  **atau** berkas agen ada. Catatan sekali: `macOS refused the login item, so Sidekick registered a login agent instead.`
  Menunggu persetujuan macOS tanpa agen: `macOS is waiting for your approval in System Settings > General > Login Items.`
- Ikon Dock: `Info.plist` tetap `LSUIElement = true`; `applicationDidFinishLaunching` meminta `.regular`, jadi app
  masuk Dock dan Cmd-Tab sementara ikon menu bar tetap. `applicationShouldHandleReopen` membuka Ringkasan bila tidak
  ada jendela terlihat. Berlaku semua peran; `shortcut:` kebijakan ini global sampai ada kunci config untuk worker.

### 12.10 Papan lebar di halaman web dan Segarkan app (v1.4 U132, U133)

- Halaman web (`cli/web/index.html`): `matchMedia('(min-width: 1000px)')` menentukan tata letak. Lebar ≥1000 px:
  `.cols` empat kolom, bar tab tidak dibuat, tiap kolom `role=region` dengan `aria-labelledby` judulnya sendiri.
  Lebar <1000 px: `role=tabpanel` dan tab seperti sebelumnya. `select()` tidak menyentuh tab yang tidak ada.
  Tidak ada perubahan format `board.json`; tata letak hanya pembacaan.
- `Store.refresh(force:)`: tanpa argumen perilakunya sama seperti dulu. `force: true` (dari tombol Segarkan dan ⌘R)
  memanggil `loadBoard(direct: true, fresh: true)` — lewati salinan `state/board.json` dan panggil `sidekick board --json`
  — serta memuat ulang kuota tanpa menunggu `quota.minutes`. Pembaruan (`update.json`) tetap dibaca tiap poll.
- Tombol Segarkan berada di toolbar `MainWindow` (semua halaman); toolbar halaman Ringkasan, Papan (`Board.swift`)
  dan Kuota (`Quota.swift`) dihapus supaya tidak ada dua tombol dengan arti berbeda (U135). Satu tombol membaca
  papan **dan** kuota. Halaman Papan/Kuota tetap punya pemuat 60 dtk sendiri untuk saat `watch` mati. Halaman Alat
  (U136) memindahkan `Compare again` ke baris judul halaman; toolbar tetap satu tombol.
- U134: selama `refresh(force:)` berjalan tombol diganti `ProgressView` (roda berputar) dan `refreshNow()` menolak
  klik kedua; lama tampil paling sedikit 0,6 dtk. Sesudahnya `refreshedNote` = `Checked <jam>` (kunci terjemahan
  yang sudah ada) tampil 2,5 dtk di atas isi jendela dan diumumkan lewat `AccessibilityNotification.Announcement`.
  Baris itu `accessibilityHidden` supaya tidak dibaca dua kali.

### 12.11 `subs` di kartu `hermes-chat` (v1.4.3 U141)

- Field opsional `subs` (bilangan bulat ≥1) di kartu `hermes-chat` (1.4.3), `hermes-kanban`, `omp`, dan `orca`
  (1.4.4). Tidak ada field = 0 sub-agent.
  App dan halaman 1.4.2 ke bawah mengabaikannya; `board.json` tetap `version` yang sama.
- Sumber: `state.db` profil yang sama, tabel `sessions` dengan `source = 'subagent'`, `ended_at IS NULL`, dan
  `parent_session_id` = id sesi kartu, yang punya pesan lebih baru dari `NOW - 600` di jendela 3000 pesan terbaru.
  Yang keluar hanya hitungan; judul dan isi sesi sub-agent tidak meninggalkan DB. Dibuka baca-saja (`sq`).
- 1.4.4 `hermes-kanban`: sesi `subagent` aktif (aturan di atas) yang induknya `source = 'kanban'`; id tugas dari
  pesan user pertama induk yang memuat `# Kanban task t_…` (`instr`, karena skill yang dimuat bisa mendahuluinya).
  Butuh kolom `messages.content`. `kanban.db` tidak disentuh untuk ini.
- 1.4.4 `omp`: berkas `*.jsonl` di `<berkas sesi tanpa .jsonl>/` (semua kedalaman, kecuali `changes.jsonl`),
  `mtime` < 10 mnt, baris terakhir bukan `stopReason` stop/aborted/error/length atau `customType: session_exit`.
  Hanya baris terakhir yang dibaca. Kartu `orca` (bukan done) menerima jumlah `subs` transkrip yang dibuang karena
  `_dir` sama.
- `state/board-worker.json`: allow-list kartu bertambah `subs`.
- Tidak ada tabel, berkas state, atau kunci config baru.
